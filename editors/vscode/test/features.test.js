'use strict';
// Tests of the index, use resolution and the editor features on real files and probes next to them.

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { Index } = require('../lib/index');
const F = require('../lib/features');
const { read, repo, probe, find } = require('./helpers');

const labels = (items) => items.map((i) => i.label);

test('use resolution reaches files transitively, once each, in the compiler order', () => {
  const ix = new Index();
  const reach = ix.reachable(repo('kernel/shell.tmxl')).map((i) => path.relative(repo('kernel'), i.file).split(path.sep).join('/'));
  assert.equal(reach[0], 'shell.tmxl');
  assert.equal(reach[1], 'net/remote.tmxl');
  for (const f of ['net/net.tmxl', 'net/tcp.tmxl', 'ssh/random.tmxl', 'serial.tmxl', 'tamxl/run.tmxl']) assert.ok(reach.includes(f), f);
  assert.equal(new Set(reach).size, reach.length);
  const test1 = ix.reachable(repo('kernel/tests/pci_test.tmxl')).map((i) => path.basename(i.file));
  assert.deepEqual(test1, ['pci_test.tmxl', 'pci.tmxl', 'serial.tmxl', 'klog.tmxl', 'domain.tmxl', 'paging.tmxl', 'pmm.tmxl', 'boot_info.tmxl', 'page_flags.tmxl', 'arch.tmxl', 'fwstatus.tmxl']);
  assert.ok(ix.lookupValue(repo('kernel/tests/pci_test.tmxl'), 'pci_ecam_address').length === 1);
  assert.equal(ix.lookupValue(repo('kernel/tests/pci_test.tmxl'), 'pci_address').length, 0);
  assert.equal(ix.lookupValue(repo('kernel/tests/pci_test.tmxl'), 'shell_puts').length, 0);
});

test('a file whose uses reach no provider of the arch names gets the x86 one', () => {
  const ix = new Index();
  const x86 = repo('kernel', 'arch', 'x86', 'arch.tmxl');
  assert.equal(ix.provider(repo('kernel/fs.tmxl')), x86);
  assert.equal(ix.provider(repo('kernel/arch/x86/uart.tmxl')), x86);
  assert.equal(ix.provider(repo('kernel/smp.tmxl')), repo('kernel', 'arch', 'x86', 'kernel.tmxl'));
  assert.equal(ix.provider(repo('kernel/shell.tmxl')), repo('kernel', 'arch', 'x86', 'kernel.tmxl'));
  assert.equal(ix.provider(repo('kernel/tamxl/run.tmxl')), repo('kernel', 'arch', 'x86', 'kernel.tmxl'));
  assert.equal(ix.provider(repo('kernel/tamxl/gen.tmxl')), repo('kernel', 'arch', 'x86', 'arch.tmxl'));
  assert.deepEqual(ix.lookupValue(repo('kernel/tamxl/run.tmxl'), 'arch_run_call').map((d) => path.basename(d.file)), ['switch.tmxl']);
  assert.equal(ix.provider(repo('kernel/arch/x86/cores.tmxl')), null);
  assert.deepEqual(ix.lookupValue(repo('kernel/proc.tmxl'), 'arch_enter').map((d) => path.basename(d.file)), ['switch.tmxl']);
  assert.equal(ix.provider(repo('kernel/main.tmxl')), repo('kernel', 'arch', 'x86', 'root.tmxl'));
  assert.equal(ix.provider(repo('kernel/arch/x86/root.tmxl')), null);
  assert.deepEqual(ix.lookupValue(repo('kernel/main.tmxl'), 'arch_boot_cores').map((d) => path.basename(d.file)), ['boot.tmxl']);
  assert.equal(ix.provider(repo('kernel/tests/pci_test.tmxl')), null);
  assert.equal(ix.provider(repo('lib/sys.tmxl')), null);
  assert.deepEqual(ix.lookupValue(repo('kernel/fs.tmxl'), 'arch_ticks').map((d) => path.basename(d.file)), ['pit.tmxl']);
  assert.deepEqual(ix.lookupValue(repo('kernel/tests/pci_test.tmxl'), 'arch_ticks').map((d) => path.relative(repo('kernel'), d.file).split(path.sep).join('/')), ['arch/test/arch.tmxl']);
});

test('cycles and missing files are harmless; open documents join the index', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tamxl-index-'));
  try {
    fs.writeFileSync(path.join(dir, 'a.tmxl'), 'use "b.tmxl"\nuse "missing.tmxl"\nproc a_one() in any\nend\n');
    fs.writeFileSync(path.join(dir, 'b.tmxl'), 'use "a.tmxl"\nconst B_TWO: u64 = 2\n');
    const ix = new Index({ statInterval: 0 });
    const a = path.join(dir, 'a.tmxl');
    assert.deepEqual(ix.reachable(a).map((i) => path.basename(i.file)), ['a.tmxl', 'b.tmxl']);
    assert.equal(ix.lookupValue(a, 'B_TWO')[0].signature, 'const B_TWO: u64 = 2');
    ix.setOverlay(path.join(dir, 'other.tmxl'), 'static other_open : u8\n');
    assert.equal(ix.lookupValue(a, 'other_open').length, 1);
    ix.setOverlay(a, 'proc a_two() in any\nend\n');
    assert.equal(ix.lookupValue(a, 'a_one').length, 0);
    assert.equal(ix.lookupValue(a, 'a_two').length, 1);
    ix.clearOverlay(a);
    assert.equal(ix.lookupValue(a, 'a_one').length, 1);
    fs.writeFileSync(path.join(dir, 'b.tmxl'), 'const B_THREE: u64 = 3\n');
    fs.utimesSync(path.join(dir, 'b.tmxl'), new Date(), new Date(Date.now() + 5000));
    assert.equal(ix.lookupValue(a, 'B_THREE').length, 1);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('completion: record fields after a parameter, a static, a str and a binding from arena.new', () => {
  const ix = new Index();
  const shell = repo('kernel/shell.tmxl');
  const text = read('kernel/shell.tmxl');
  const pos = find(text, 's.write(&s.obuf[0], n)', 2);
  const fields = labels(F.complete(ix, shell, pos.line, pos.ch));
  assert.deepEqual(fields.slice(0, 4), ['write', 'obuf', 'olen', 'line']);
  const pos2 = find(text, 'text.len)', 5);
  assert.deepEqual(labels(F.complete(ix, shell, pos2.line, pos2.ch)), ['len', 'bytes']);

  const desk = repo('kernel/__probe_desktop.tmxl');
  const deskBase = read('kernel/desktop.tmxl');
  const p = probe(ix, desk, deskBase + '\nproc probe() in any\n    desk_screen.|\nend\n', deskBase.length);
  const deskFields = labels(F.complete(ix, desk, p.line, p.ch));
  assert.ok(deskFields.includes('w') && deskFields.includes('h'));

  const list = repo('docs/course/examples/__probe_list.tmxl');
  const src = read('docs/course/examples/16-list.tmxl').replace('    c.value <- v', '    c.|value <- v');
  const q = probe(ix, list, src);
  assert.deepEqual(labels(F.complete(ix, list, q.line, q.ch)), ['value', 'next']);
  const r = probe(ix, list, src.replace('c.|value', 'c.value').replace('return sum(head) * 100', 'return head.next.|'));
  assert.deepEqual(labels(F.complete(ix, list, r.line, r.ch)), ['value', 'next']);
});

test('completion: intrinsics, contexts, lifetimes, types, union cases and keywords', () => {
  const ix = new Index();
  const file = repo('docs/course/examples/__probe_forms.tmxl');
  const base = read('docs/course/examples/13-forms.tmxl') + '\narena scratch : [u8; 16] in work\n';
  const at = (snippet) => {
    const p = probe(ix, file, base + '\nproc probe(e: @Event) -> u64 in any\n' + snippet + '\nend\n', base.length);
    return F.complete(ix, file, p.line, p.ch);
  };
  assert.ok(labels(at('    cpu.|')).includes('rdtsc'));
  assert.deepEqual(labels(at('    mem.|')), ['copy', 'set']);
  assert.deepEqual(labels(at('    sys.|')), ['write']);
  assert.deepEqual(labels(at('    x = arena.|')), ['new', 'used', 'reset']);
  assert.match(at('    cpu.|').find((i) => i.label === 'wrmsr').detail, /^cpu\.wrmsr\(id: u32, value: u64\)$/);
  const ctx = labels(F.complete(ix, file, ...Object.values(probe(ix, file, base + '\nproc probe() in |\nend\n', base.length))));
  assert.deepEqual(ctx, ['boot', 'irq', 'thread', 'any', 'core', 'worker', 'work']);
  assert.deepEqual(labels(at('    atomic.|')), ['load', 'store', 'swap', 'add', 'cas']);
  const types = labels(at('    var x: |'));
  for (const t of ['u8', 'u64', 'i8', 'i16', 'u16be', 'bool', 'str', 'Event', 'mem@', 'mmio@', 'scratch@', 'secret']) assert.ok(types.includes(t), t);
  assert.deepEqual(labels(at('    log[0] <- Event.|')), ['Key', 'Click', 'Tick', 'Quit']);
  assert.deepEqual(labels(at('    if e is |')), ['Key', 'Click', 'Tick', 'Quit']);
  assert.deepEqual(labels(at('    match e\n    case |')), ['Key', 'Click', 'Tick', 'Quit']);
  const all = labels(at('    |'));
  for (const n of ['e', 'weight', 'kmain', 'log', 'Event', 'cpu', 'u64', 'return', 'match']) assert.ok(all.includes(n), n);
  assert.equal(all.indexOf('e'), 0, 'parameters come first');
  assert.deepEqual(at('    -- cpu.|'), []);
  assert.deepEqual(at('    x = "cpu.|"'), []);
});

test('completion: paths in a use line', () => {
  const ix = new Index();
  const file = repo('kernel/tests/__probe_use.tmxl');
  const p = probe(ix, file, 'use "../ne|"\n');
  const items = F.complete(ix, file, p.line, p.ch);
  const net = items.find((i) => i.label === 'net/');
  assert.ok(net);
  assert.deepEqual(net.range, { line: 0, start: 8, end: 10 });
  assert.ok(labels(items).includes('pci.tmxl'));
});

test('hover: signature and comment above, fields, locals, intrinsics, use paths', () => {
  const ix = new Index();
  const shell = repo('kernel/shell.tmxl');
  const text = read('kernel/shell.tmxl');
  const callLine = text.split('\n').findIndex((l) => l.trim() === 'shell_puts(s, text)');
  const ch = text.split('\n')[callLine].indexOf('shell_puts') + 3;
  const h = F.hover(ix, shell, callLine, ch);
  assert.equal(h.code, 'proc shell_puts(s: @Shell, text: str) in any');
  const discardUse = find(text, 'shell_discard', 0);
  const hd = F.hover(ix, shell, discardUse.line, discardUse.ch + 1);
  assert.equal(hd.code, 'proc shell_discard(p: @u8, n: u64) in any');
  assert.equal(hd.doc, 'Output hook that throws the bytes away and counts them in shell_dropped.');
  const w = find(text, 's.write(&s.obuf[0]', 3);
  assert.equal(F.hover(ix, shell, w.line, w.ch).code, 'write : proc(@u8, u64)');
  const nib = find(text, 'if nibble < 10', 4);
  assert.equal(F.hover(ix, shell, nib.line, nib.ch).code, 'nibble: u64');
  const decl = find(text, '    cwd_len     : u64', 5);
  assert.equal(F.hover(ix, shell, decl.line, decl.ch).code, 'cwd_len : u64');
  const rec = F.hover(ix, shell, find(text, 'record Shell', 8).line, 8);
  assert.match(rec.code, /^record Shell\n    write\s+: proc\(@u8, u64\)\n/);
  assert.match(rec.doc, /^One shell: output hook/);
  const useAt = find(text, 'use "pmm.tmxl"', 6);
  const use = F.hover(ix, shell, useAt.line, useAt.ch);
  assert.equal(use.code, 'use "pmm.tmxl"');
  assert.equal(use.doc, '`' + repo('kernel/pmm.tmxl') + '`');

  const file = repo('docs/course/examples/__probe_hover.tmxl');
  const p = probe(ix, file, 'proc kmain(u: u64) -> u64 in boot\n    return cpu.rd|tsc()\nend\n');
  const hi = F.hover(ix, file, p.line, p.ch);
  assert.equal(hi.code, 'cpu.rdtsc() -> u64');
  const ctx = F.hover(ix, file, 0, 'proc kmain(u: u64) -> u64 in bo'.length);
  assert.equal(ctx.code, 'in boot');
  assert.equal(F.hover(ix, file, 0, 'proc kmain(u: u'.length).code, 'u64');
});

test('definition: procedures in used files, fields, locals and use paths', () => {
  const ix = new Index();
  const testFile = repo('kernel/tests/pci_test.tmxl');
  const text = read('kernel/tests/pci_test.tmxl');
  const call = find(text, 'pci_ecam_address(0xB0000000, 1', 2);
  const [loc] = F.definition(ix, testFile, call.line, call.ch);
  assert.equal(loc.file, repo('kernel/pci.tmxl'));
  assert.match(read('kernel/pci.tmxl').split('\n')[loc.line], /^proc pci_ecam_address\(/);
  assert.deepEqual(F.definition(ix, testFile, 1, 8), [{ file: repo('kernel/pci.tmxl'), line: 0, col: 0, end: 0 }]);
  const shell = repo('kernel/shell.tmxl');
  const st = read('kernel/shell.tmxl');
  const w = find(st, 's.write(&s.obuf[0]', 3);
  const [field] = F.definition(ix, shell, w.line, w.ch);
  assert.match(st.split('\n')[field.line], /^\s+write\s+: proc/);
  const nib = find(st, 'if nibble < 10', 4);
  const [local] = F.definition(ix, shell, nib.line, nib.ch);
  assert.match(st.split('\n')[local.line], /^\s+nibble = /);
});

test('signature help: procedures, procedure-typed statics and fields, intrinsics', () => {
  const ix = new Index();
  const file = repo('kernel/__probe_sig.tmxl');
  const base = read('kernel/deskcore.tmxl') + '\nproc probe(s: @Shell) in thread\n';
  const sig = (snippet) => {
    const p = probe(ix, file, base + snippet + '\nend\n', base.length);
    return F.signatureHelp(ix, file, p.line, p.ch);
  };
  const a = sig('    shell_puts(s, |');
  assert.equal(a.signatures[0].label, 'shell_puts(s: @Shell, text: str) in any');
  assert.equal(a.activeParameter, 1);
  const [start, end] = a.signatures[0].params[1];
  assert.equal(a.signatures[0].label.slice(start, end), 'text: str');
  assert.equal(sig('    desktop_log(|').signatures[0].label, 'desktop_log(@u8, u64) in desk');
  const b = sig('    s.write(&s.line[0], |');
  assert.equal(b.signatures[0].label, 's.write(@u8, u64)');
  assert.equal(b.activeParameter, 1);
  assert.equal(sig('    mem.copy(&s.line[0], |').signatures[0].label, 'mem.copy(dst: @u8, src: @u8, n: u64)');
  const nested = sig('    shell_puts(s, shell_puts(|');
  assert.equal(nested.activeParameter, 0);
  assert.equal(sig('    shell_puts(s, "a")|'), null);
  const multi = sig('    shell_put_dec_width(s,\n        5, |');
  assert.equal(multi.activeParameter, 2);
});

test('signature help: arena.new offers both forms', () => {
  const ix = new Index();
  const file = repo('docs/course/examples/__probe_arena.tmxl');
  const p = probe(ix, file, read('docs/course/examples/16-list.tmxl') + '\nproc probe() in work\n    c = arena.new(cells, |\nend\n');
  const s = F.signatureHelp(ix, file, p.line, p.ch);
  assert.deepEqual(s.signatures.map((g) => g.label), ['arena.new(A: arena) -> A@T', 'arena.new(A: arena, n: integer) -> A@T']);
  assert.equal(s.activeSignature, 1);
});

test('the features never throw at positions spread over every source', () => {
  const { tmxlFiles } = require('./helpers');
  const ix = new Index();
  let calls = 0;
  for (const file of tmxlFiles('kernel', 'docs/course')) {
    const info = ix.info(file);
    const lines = info.text.split('\n');
    for (let l = file.length % 7; l < lines.length; l += 151) {
      for (const ch of [0, lines[l].length >> 1, lines[l].length]) {
        F.complete(ix, file, l, ch);
        F.hover(ix, file, l, ch);
        F.definition(ix, file, l, ch);
        F.signatureHelp(ix, file, l, ch);
        calls++;
      }
    }
    F.documentSymbols(info);
  }
  assert.ok(calls > 300);
});

test('document and workspace symbols', () => {
  const ix = new Index();
  const syms = F.documentSymbols(ix.info(repo('kernel/arch/x86/ctx.tmxl')));
  const frame = syms.find((s) => s.name === 'IrqFrame');
  assert.equal(frame.kind, 'struct');
  assert.equal(frame.children.length, 22);
  assert.ok(frame.range.startLine <= frame.selection.line && frame.selection.line <= frame.range.endLine);
  assert.equal(F.documentSymbols(ix.info(repo('kernel/irq.tmxl'))).find((s) => s.name === 'IRQ_BASE').kind, 'constant');
  ix.addKnown([repo('kernel/irq.tmxl'), repo('kernel/pci.tmxl')]);
  const ws = F.workspaceSymbols(ix, 'pciecam');
  assert.ok(ws.some((s) => s.name === 'pci_ecam_address' && s.container === 'pci.tmxl'));
});
