'use strict';
// Tests of the lexer and the declaration parser on the repository's own TamXL sources.

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const { lex } = require('../lib/lexer');
const { parse, parseTypeText, typeToString, lineText, procAt } = require('../lib/parser');
const { read, repo, tmxlFiles } = require('./helpers');

const ALL = tmxlFiles('kernel', 'docs/course');

function parseFile(rel) {
  return parse(read(rel), repo(rel));
}

function decl(info, name) {
  const d = info.decls.find((x) => x.name === name);
  assert.ok(d, 'declaration ' + name);
  return d;
}

test('every declaration line of every source is parsed with its kind', () => {
  const patterns = {
    proc: /^\s*proc\s+[A-Za-z_]/,
    'asm proc': /^\s*asm\s+proc\b/,
    handler: /^\s*handler\s/,
    record: /^\s*record\s/,
    union: /^\s*union\s/,
    const: /^\s*const\s/,
    static: /^\s*static\s/,
    type: /^\s*type\s/,
    arena: /^\s*arena\s+[A-Za-z_]\w*\s*:/,
  };
  assert.ok(ALL.length > 150, 'found the sources');
  for (const file of ALL) {
    const text = fs.readFileSync(file, 'utf8');
    const info = parse(text, file);
    const lines = text.split('\n');
    const inAsm = (l) => info.asmBodies.some((a) => l >= a.startLine && l < a.endLine);
    for (const [kind, re] of Object.entries(patterns)) {
      const expected = lines.filter((l, k) => re.test(l) && !inAsm(k)).length;
      const got = info.decls.filter((d) => d.kind === kind).length;
      assert.equal(got, expected, path.relative(repo(), file) + ': ' + kind);
    }
    const uses = lines.filter((l) => /^\s*use\s+"/.test(l)).length;
    assert.equal(info.uses.length, uses, path.relative(repo(), file) + ': use');
    for (const d of info.decls) {
      assert.ok(!d.unterminated, path.relative(repo(), file) + ': ' + d.name + ' is closed');
      if (d.kind === 'proc' || d.kind === 'handler' || d.kind === 'asm proc' || d.kind === 'record' || d.kind === 'union') {
        assert.match(lineText(info, d.endLine), /\bend\s*(--.*)?$/, path.relative(repo(), file) + ': end of ' + d.name);
      }
    }
  }
});

test('shell.tmxl: record fields, constants, statics and procedures with their comments', () => {
  const info = parseFile('kernel/shell.tmxl');
  assert.ok(info.uses.some((u) => u.path === 'fb.tmxl'));
  assert.ok(info.uses.some((u) => u.path === 'net/net.tmxl'));
  const shell = decl(info, 'Shell');
  assert.equal(shell.kind, 'record');
  assert.deepEqual(shell.fields.slice(0, 3).map((f) => [f.name, f.typeText]), [['write', 'proc(@u8, u64)'], ['obuf', '[u8; 65536]'], ['olen', 'u64']]);
  assert.equal(shell.fields[0].type.k, 'proc');
  assert.match(shell.doc, /^One shell: output hook/);
  assert.equal(decl(info, 'SHELL_BANNER').signature, 'const SHELL_BANNER: str = "TamXOs shell. Type help."');
  assert.equal(decl(info, 'SHELL_REBOOT_TICKS').doc, 'Half a second at 100 ticks per second lets the answer reach SSH and the desktop before the reset.');
  const target = decl(info, 'shell_run_target');
  assert.equal(target.kind, 'static');
  assert.equal(target.typeText, '@Shell');
  assert.deepEqual(target.type, { k: 'ptr', space: 'mem', to: { k: 'name', name: 'Shell' } });
  const discard = decl(info, 'shell_discard');
  assert.equal(discard.signature, 'proc shell_discard(p: @u8, n: u64) in any');
  assert.equal(discard.doc, 'Output hook that throws the bytes away and counts them in shell_dropped.');
  const hex = decl(info, 'shell_put_hex_bytes');
  assert.deepEqual(hex.params.map((p) => p.name + ': ' + p.typeText), ['s: @Shell', 'v: u64', 'digits: u64']);
  assert.equal(hex.context, 'any');
  assert.deepEqual(hex.locals.map((l) => l.kind + ' ' + l.name), ['var count', 'for i', 'bind nibble']);
  assert.equal(procAt(info, hex.line + 3), hex);
});

test('desktop.tmxl: statics of record and procedure types', () => {
  const info = parseFile('kernel/desktop.tmxl');
  assert.equal(info.uses.length, 12);
  assert.equal(decl(info, 'desk_screen').typeText, 'Rect');
  const log = decl(info, 'desktop_log');
  assert.equal(log.type.k, 'proc');
  assert.equal(typeToString(log.type), 'proc(@u8, u64) in desk');
  assert.equal(log.value, 'desk_klog');
  assert.equal(typeToString(decl(info, 'desktop_ended_console').type), 'proc() in desk');
  assert.equal(typeToString(decl(info, 'desktop_user_admin').type), 'proc(u32) -> bool in desk');
  assert.equal(decl(info, 'desk_wins').typeText, '[Window; 32]');
});

test('ctx.tmxl: several fields on one line', () => {
  const frame = decl(parseFile('kernel/arch/x86/ctx.tmxl'), 'IrqFrame');
  assert.equal(frame.fields.length, 22);
  assert.deepEqual(frame.fields.slice(0, 4).map((f) => f.name), ['r15', 'r14', 'r13', 'r12']);
  assert.equal(frame.fields[21].name, 'ss');
});

test('course examples: unions, case bindings, arenas, asm procs', () => {
  const forms = parseFile('docs/course/examples/13-forms.tmxl');
  const ev = decl(forms, 'Event');
  assert.deepEqual(ev.cases.map((c) => [c.name, c.typeText, c.tag]), [['Key', 'u64', 0], ['Click', 'u64', 1], ['Tick', '', 2], ['Quit', '', 3]]);
  const weight = decl(forms, 'weight');
  assert.deepEqual(weight.locals.map((l) => [l.kind, l.name, l.caseName]), [['caseBind', 'code', 'Key'], ['caseBind', 'pos', 'Click']]);
  const kmain = decl(forms, 'kmain');
  assert.ok(kmain.locals.some((l) => l.kind === 'isBind' && l.name === 'pos' && l.caseName === 'Click'));
  assert.ok(kmain.locals.some((l) => l.kind === 'var' && l.name === 'sum' && l.typeText === 'u64'));

  const list = parseFile('docs/course/examples/16-list.tmxl');
  const cells = decl(list, 'cells');
  assert.equal(cells.kind, 'arena');
  assert.equal(cells.lifetime, 'work');
  assert.equal(cells.typeText, '[Cell; 8]');
  assert.equal(cells.doc, 'room for eight cells, emptied with the lifetime work');
  assert.deepEqual(decl(list, 'Cell').fields[1].type, { k: 'ptr', space: 'cells', to: { k: 'name', name: 'Cell' } });
  assert.equal(decl(list, 'push').signature, 'proc push(head: cells@Cell, v: u64) -> cells@Cell in work');

  const asm = parseFile('docs/course/examples/12-asm.tmxl');
  const one = decl(asm, 'add_one');
  assert.equal(one.kind, 'asm proc');
  assert.equal(one.signature, 'asm proc add_one(x: u64) -> u64 in any');
  assert.deepEqual([one.startLine, one.asm.startLine, one.asm.endLine, one.endLine], [3, 4, 6, 7]);
  assert.equal(decl(asm, 'kmain').line, 9);
});

test('exceptions.tmxl: handlers with vectors and an asm proc between them', () => {
  const info = parseFile('kernel/arch/x86/exceptions.tmxl');
  const handlers = info.decls.filter((d) => d.kind === 'handler');
  assert.equal(handlers.length, 32);
  assert.equal(handlers[0].vector, '0');
  assert.equal(handlers[14].name, 'exc_page_fault');
  assert.equal(handlers[14].vector, '14');
  assert.equal(handlers[14].context, 'irq');
  assert.match(lineText(info, handlers[14].line), /^handler exc_page_fault at 14/);
});

test('the lexer counts lines after asm bodies correctly and drops newlines inside parentheses', () => {
  const src = 'asm proc a()\n    ret\nend\nproc b(x: u64,\n       y: u64) -> u64\n    return (x +\n        y)\nend\n';
  const { toks, asmBodies } = lex(src);
  assert.deepEqual(asmBodies, [{ headerLine: 0, startLine: 1, endLine: 2, terminated: true }]);
  const b = toks.find((t) => t.v === 'b');
  assert.equal(b.line, 3);
  const nlLines = toks.filter((t) => t.t === 'nl' && t.v === '\n').map((t) => t.line);
  assert.deepEqual(nlLines, [0, 2, 4, 6, 7]);
  const info = parse(src, 'x.tmxl');
  assert.deepEqual(decl(info, 'b').params.map((p) => p.name), ['x', 'y']);
});

test('the lexer takes compound assignments as one token, xor= from the word, and leaves labels to the parser', () => {
  const src = 'a <<= b >>= c += d -= e *= f /= g %= h &= i |= j xor= k xor == l xor==m <- n << o <= p\nouter: loop break outer end\n';
  const puncts = lex(src).toks.filter((t) => t.t === 'punct' || t.t === 'kw').map((t) => t.v);
  assert.deepEqual(puncts, ['<<=', '>>=', '+=', '-=', '*=', '/=', '%=', '&=', '|=', 'xor=', 'xor', '==', 'xor', '==', '<-', '<<', '<=', ':', 'loop', 'break', 'end']);
  const x = lex('a xor= b').toks.find((t) => t.v === 'xor=');
  assert.equal(x.col, 2);
  assert.equal(x.end, 6);
  const info = parse('proc f(n: u64) -> u64\n    var t: u64 = 0\n    outer: for i in 0 .. n do\n        t += i\n        if t > 9 then break outer end\n    end\n    return t\nend\nproc g()\nend\n', 'x.tmxl');
  assert.equal(decl(info, 'f').endLine, 7);
  assert.deepEqual(decl(info, 'f').locals.map((l) => l.name), ['t', 'i']);
  assert.equal(decl(info, 'g').line, 8);
});

test('the lexer takes ..= as one token, and a for with by and reverse declares its counter', () => {
  const puncts = lex('a ..= b .. =c ..==d 0..=5').toks.filter((t) => t.t === 'punct').map((t) => t.v);
  assert.deepEqual(puncts, ['..=', '..', '=', '..=', '=', '..=']);
  const info = parse('proc f(n: u64) -> u64\n    var t: u64 = 0\n    for i in 0 ..= n by 2 reverse do\n        t += i\n    end\n    match t\n    case 0, 1 .. 9 then\n    else\n    end\n    return t\nend\n', 'x.tmxl');
  assert.equal(decl(info, 'f').endLine, 10);
  assert.deepEqual(decl(info, 'f').locals.map((l) => l.name), ['t', 'i']);
});

test('broken code: an unclosed procedure ends before the next declaration', () => {
  const info = parse('proc a() in any\n    if x then\n\nproc b() in any\nend\n', 'x.tmxl');
  const a = decl(info, 'a');
  assert.ok(a.unterminated);
  assert.equal(a.endLine, 2);
  assert.equal(decl(info, 'b').endLine, 4);
});

test('types parse from text and print back', () => {
  for (const t of ['@u8', 'mmio@u32', 'port@u16', '[u8; 256]', 'secret@u8', 'secret u64', 'proc(@u8, u64) -> u64 in irq', 'nodes@Node', '[[u8; 4]; 2]']) {
    assert.equal(typeToString(parseTypeText(t)), t);
  }
});
