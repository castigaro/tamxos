'use strict';
// Tests of the grammar, the theme, the snippets and the manifest: regexes, includes, and tokens of real sources.

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const { parse } = require('../lib/parser');
const { TextMate } = require('./textmate');
const { EXT, read, tmxlFiles } = require('./helpers');

const json = (rel) => JSON.parse(fs.readFileSync(path.join(EXT, rel), 'utf8'));
const grammar = json('syntaxes/tamxl.tmLanguage.json');
const tm = new TextMate(grammar);

function allRules(node, out = []) {
  if (Array.isArray(node)) node.forEach((n) => allRules(n, out));
  else if (node && typeof node === 'object') {
    for (const key of ['match', 'begin', 'end']) if (typeof node[key] === 'string') out.push({ key, src: node[key] });
    for (const v of Object.values(node)) if (v && typeof v === 'object') allRules(v, out);
  }
  return out;
}

test('every grammar regex compiles in JavaScript and avoids constructs that differ in Oniguruma', () => {
  const rules = allRules(grammar);
  assert.ok(rules.length > 60);
  const banned = [
    [/\\[AzZGhHKRX]/, 'Oniguruma-only escape'],
    [/\(\?>/, 'atomic group'],
    [/\(\?[imx-]+[:)]/, 'inline flags'],
    [/\\p\{/, 'Unicode property'],
    [/[*+?}][+]/, 'possessive quantifier'],
    [/\(\?<[A-Za-z]/, 'named group'],
    [/\\k</, 'named back reference'],
    [/\[\[:/, 'POSIX bracket'],
    [/\(\?~/, 'absent operator'],
  ];
  for (const { key, src } of rules) {
    assert.doesNotThrow(() => new RegExp(src, 'dg'), key + ': ' + src);
    assert.doesNotThrow(() => new RegExp(src, 'u'), 'strict escapes in ' + src);
    for (const [re, what] of banned) assert.ok(!re.test(src.replace(/\\\\/g, '')), what + ' in ' + src);
    for (const lb of src.matchAll(/\(\?<[=!]((?:[^()\\]|\\.)*)\)/g)) assert.ok(!/[*+?{]/.test(lb[1]), 'variable-length lookbehind in ' + src);
  }
});

test('every include of the grammar names a repository entry', () => {
  const walk = (node) => {
    if (Array.isArray(node)) return node.forEach(walk);
    if (!node || typeof node !== 'object') return;
    if (node.include && node.include.startsWith('#')) assert.ok(grammar.repository[node.include.slice(1)], node.include);
    Object.values(node).forEach(walk);
  };
  walk(grammar);
  assert.equal(grammar.scopeName, 'source.tamxl');
});

function scopesOf(text, needle, nth = 0, offset = 0) {
  const r = tm.tokenize(text);
  let seen = 0;
  for (const l of r.lines) {
    let k = -1;
    while ((k = l.text.indexOf(needle, k + 1)) >= 0) {
      if (seen++ === nth) return { scopes: l.scopes[k + offset], depth: l.depth };
    }
  }
  throw new Error('not found: ' + needle);
}

function has(text, needle, scope, nth = 0, offset = 0) {
  const s = scopesOf(text, needle, nth, offset).scopes;
  assert.ok(s.includes(scope), needle + ' should have ' + scope + ', has ' + JSON.stringify(s));
}

function lacks(text, needle, scope, nth = 0, offset = 0) {
  const s = scopesOf(text, needle, nth, offset).scopes;
  assert.ok(!s.includes(scope), needle + ' should not have ' + scope + ', has ' + JSON.stringify(s));
}

test('every source tokenizes and closes its blocks: records, unions and asm bodies end where the parser ends them', () => {
  for (const file of tmxlFiles('kernel', 'docs/course')) {
    const text = fs.readFileSync(file, 'utf8');
    const r = tm.tokenize(text);
    assert.equal(r.stack.length, 1, path.basename(file) + ' leaves a block open');
    const info = parse(text, file);
    for (const d of info.decls) {
      assert.equal(r.lines[d.startLine].depth, 1, path.basename(file) + ': ' + d.name + ' starts inside a block');
      if (['proc', 'handler', 'asm proc'].includes(d.kind)) {
        const s = r.lines[d.line].scopes[d.col];
        const want = d.kind === 'handler' ? 'entity.name.function.handler.tamxl' : 'entity.name.function.tamxl';
        assert.ok(s.includes(want), path.basename(file) + ': ' + d.name + ' has ' + JSON.stringify(s));
      }
    }
  }
});

test('asm proc bodies: mnemonics, registers, labels, and TamXL again after end', () => {
  const src = read('docs/course/examples/12-asm.tmxl');
  has(src, 'asm proc add_one', 'storage.type.asm.tamxl');
  has(src, 'an asm proc', 'comment.line.double-dash.tamxl');
  has(src, 'add_one(x', 'entity.name.function.tamxl');
  has(src, 'in any', 'storage.modifier.context.tamxl', 0, 3);
  has(src, 'mov rax', 'keyword.mnemonic.asm.tamxl');
  has(src, 'mov rax', 'meta.embedded.block.asm.tamxl');
  has(src, 'rax, [rsp', 'variable.language.register.asm.tamxl');
  has(src, '8]', 'constant.numeric.decimal.tamxl');
  has(src, 'end', 'keyword.control.end.tamxl', 0);
  lacks(src, 'end', 'meta.embedded.block.asm.tamxl', 0);
  has(src, 'proc kmain', 'storage.type.function.tamxl');
  lacks(src, 'proc kmain', 'meta.asm-proc.tamxl');
  const sw = read('kernel/arch/x86/switch.tmxl');
  has(sw, '.recover:', 'entity.name.label.tamxl');
  has(sw, 'qword [rcx]', 'storage.type.size.asm.tamxl');
  has(sw, 'arch_gate_run_trap', 'entity.name.function.tamxl');
});

test('compound assignments and loop labels', () => {
  const src = 'proc f(p: @u64) in any\n    outer: for i in 0 .. 9 do\n        x += 1\n        p^ <<= 2\n        a xor= b\n        c = a xor b\n        d = a xor==b\n        if x then break outer end\n        if y then continue end\n        if z then break end\n    end\n    spin: loop\n        continue spin\n    end\nend\n';
  has(src, 'outer:', 'entity.name.label.tamxl');
  has(src, 'outer:', 'punctuation.separator.label.tamxl', 0, 5);
  lacks(src, 'for i', 'entity.name.type.tamxl');
  has(src, 'for i', 'keyword.control.loop.tamxl');
  has(src, '+=', 'keyword.operator.assignment.compound.tamxl');
  has(src, '<<=', 'keyword.operator.assignment.compound.tamxl');
  has(src, '<<=', 'keyword.operator.assignment.compound.tamxl', 0, 2);
  has(src, 'xor=', 'keyword.operator.assignment.compound.tamxl');
  has(src, 'xor b', 'keyword.operator.word.tamxl');
  has(src, 'xor==', 'keyword.operator.word.tamxl');
  has(src, 'xor==', 'keyword.operator.comparison.tamxl', 0, 3);
  has(src, 'break outer', 'keyword.control.tamxl');
  has(src, 'outer end', 'entity.name.label.tamxl');
  has(src, 'outer end', 'keyword.control.tamxl', 0, 6);
  has(src, 'break end', 'keyword.control.tamxl', 0, 6);
  lacks(src, 'break end', 'entity.name.label.tamxl', 0, 6);
  has(src, 'continue end', 'keyword.control.tamxl', 0, 9);
  has(src, 'spin:', 'entity.name.label.tamxl');
  has(src, 'continue spin', 'entity.name.label.tamxl', 0, 9);
});

test('inclusive ranges, by and reverse, and the words as names', () => {
  const src = 'proc f(n: u64, by: u64) in any\n    for i in 0 ..= n by 2 reverse do\n    end\n    for j in 0 .. 9 reverse do\n    end\n    for k in 0 .. by do\n    end\n    dy = by - 1\n    match n\n    case 1, 3 ..= 5 then\n    end\nend\n';
  has(src, '..=', 'keyword.operator.range.tamxl');
  has(src, '..=', 'keyword.operator.range.tamxl', 0, 2);
  has(src, 'by 2', 'keyword.control.loop.tamxl');
  has(src, 'reverse do', 'keyword.control.loop.tamxl');
  has(src, 'reverse do', 'keyword.control.loop.tamxl', 1);
  lacks(src, 'by do', 'keyword.control.loop.tamxl');
  lacks(src, 'by - 1', 'keyword.control.loop.tamxl');
  has(src, '3 ..= 5', 'keyword.operator.range.tamxl', 0, 2);
});

test('i8 and i16 are built-in types', () => {
  const src = 'proc f(a: i8, q: @i16) -> i16 in any\n    var i9: u8 = 0\n    var x: i16 = q^ + a as i16\n    return x\nend\n';
  has(src, 'i8,', 'support.type.primitive.tamxl');
  has(src, 'i16)', 'support.type.primitive.tamxl');
  has(src, 'i16 in', 'support.type.primitive.tamxl');
  has(src, 'i16 =', 'support.type.primitive.tamxl');
  lacks(src, 'i9', 'support.type.primitive.tamxl');
});

test('literals, comments and escapes', () => {
  const src = 'static com1 : port@u8 = 0x3F8   -- COM1\nconst M: u64 = 0b1010 + 1_000_000\nproc f() in any\n    shell_puts(s, "\\x1b[2J\\q")\n    c = \'\\n\'\n    x = 0X1F\n    a = b--c\nend\n';
  has(src, '0x3F8', 'constant.numeric.hex.tamxl');
  has(src, '0b1010', 'constant.numeric.binary.tamxl');
  has(src, '1_000_000', 'constant.numeric.decimal.tamxl');
  has(src, '0X1F', 'invalid.illegal.numeric.tamxl');
  const fsrc = 'proc f() -> f64\n    x: f32 = 1.5e-3\n    return 0x1.8p3 + 2E10 + 7.25 + 1_000.5\nend\n';
  has(fsrc, '1.5e-3', 'constant.numeric.float.tamxl');
  has(fsrc, '0x1.8p3', 'constant.numeric.float.hex.tamxl');
  has(fsrc, '2E10', 'constant.numeric.float.tamxl');
  has(fsrc, '7.25', 'constant.numeric.float.tamxl');
  has(fsrc, '1_000.5', 'constant.numeric.float.tamxl');
  has(fsrc, 'f32', 'support.type.primitive.tamxl');
  has(fsrc, 'f64', 'support.type.primitive.tamxl');
  has(src, '-- COM1', 'comment.line.double-dash.tamxl');
  has(src, '\\x1b', 'constant.character.escape.tamxl');
  has(src, '\\q', 'invalid.illegal.escape.tamxl');
  has(src, '[2J', 'string.quoted.double.tamxl');
  has(src, "'\\n'", 'string.quoted.single.tamxl');
  has(src, '--c', 'comment.line.double-dash.tamxl');
  has(src, 'com1', 'variable.other.static.tamxl');
  has(src, 'port@', 'storage.modifier.space.tamxl');
  has(src, 'u8 =', 'support.type.primitive.tamxl');
});

test('types, pointers, spaces, contexts and lifetimes', () => {
  const list = read('docs/course/examples/16-list.tmxl');
  has(list, 'cells@Cell', 'storage.modifier.space.arena.tamxl');
  has(list, 'cells@Cell', 'keyword.operator.pointer.tamxl', 0, 5);
  has(list, 'cells@Cell', 'entity.name.type.tamxl', 0, 6);
  has(list, 'in work', 'storage.modifier.lifetime.tamxl', 0, 3);
  has(list, 'arena.new', 'keyword.other.arena.tamxl');
  has(list, 'arena.new', 'support.function.intrinsic.tamxl', 0, 6);
  has(list, 'arena cells', 'storage.type.arena.tamxl');
  has(list, 'record Cell', 'entity.name.type.record.tamxl', 0, 7);
  has(list, 'value : u64', 'variable.other.member.tamxl');
  has(list, 'value : u64', 'meta.record.tamxl');
  has(list, 'for i in', 'keyword.control.loop.tamxl');
  has(list, 'for i in', 'keyword.control.in.tamxl', 0, 6);
  has(list, '1 .. 6', 'keyword.operator.range.tamxl', 0, 2);
  has(list, 'c.value <- v', 'keyword.operator.assignment.mutation.tamxl', 0, 8);
  has(list, ') -> u64', 'keyword.operator.arrow.tamxl', 0, 2);
  has(list, 'in boot', 'storage.modifier.context.tamxl', 0, 3);
  const src = 'static key : [secret u8; 32]\nproc f(p: secret@u8, m: mmio@u32, q: @Node) -> u64 in irq\n    loop cpu.hlt() end\n    return p^ + sizeof(Node) + x as u64\nend\nhandler pit_tick at 32 (f: @IrqFrame)\nend\n';
  has(src, 'secret u8', 'storage.modifier.secret.tamxl');
  has(src, 'secret@u8', 'storage.modifier.secret.tamxl');
  has(src, 'secret@u8', 'keyword.operator.pointer.tamxl', 0, 6);
  has(src, 'mmio@', 'storage.modifier.space.tamxl');
  has(src, '@Node', 'entity.name.type.tamxl', 0, 1);
  has(src, 'p:', 'variable.parameter.tamxl');
  has(src, 'in irq', 'storage.modifier.context.tamxl', 0, 3);
  has(src, 'cpu.hlt', 'support.class.intrinsic.tamxl');
  has(src, 'cpu.hlt', 'support.function.intrinsic.tamxl', 0, 4);
  has(src, 'p^', 'keyword.operator.dereference.tamxl', 0, 1);
  has(src, 'sizeof(Node', 'entity.name.type.tamxl', 0, 7);
  has(src, 'as u64', 'keyword.operator.word.tamxl');
  has(src, 'handler pit_tick', 'storage.type.handler.tamxl');
  has(src, 'pit_tick', 'entity.name.function.handler.tamxl');
  has(src, 'at 32', 'keyword.other.at.tamxl');
});

test('unions, cases and union literals', () => {
  const src = read('docs/course/examples/13-forms.tmxl');
  has(src, 'Key   : u64', 'variable.other.enummember.tamxl');
  has(src, 'Key   : u64', 'meta.union.tamxl');
  has(src, 'Key   : u64', 'support.type.primitive.tamxl', 0, 8);
  has(src, '    Tick\n'.trim(), 'variable.other.enummember.tamxl');
  has(src, 'case Key', 'variable.other.enummember.tamxl', 0, 5);
  has(src, 'case Tick, Quit', 'variable.other.enummember.tamxl', 0, 11);
  has(src, 'Event.Key(5)', 'entity.name.type.tamxl');
  has(src, 'Event.Key(5)', 'variable.other.enummember.tamxl', 0, 6);
  has(src, 'is Click', 'variable.other.enummember.tamxl', 0, 3);
  has(src, 'weight(&log', 'entity.name.function.call.tamxl');
  has(src, 'match e', 'keyword.control.tamxl');
  has('static ok : bool = true\n', 'true', 'constant.language.boolean.tamxl');
});

test('declaration names are found the way the parser finds them in shell.tmxl', () => {
  const text = read('kernel/shell.tmxl');
  const r = tm.tokenize(text);
  let names = 0;
  for (const l of r.lines) {
    for (let i = 0; i < l.scopes.length; i++) {
      const s = l.scopes[i];
      const prev = l.scopes[i - 1];
      if (s.includes('entity.name.function.tamxl') && !(prev && prev.includes('entity.name.function.tamxl'))) names++;
    }
  }
  assert.equal(names, parse(text, 'shell.tmxl').decls.filter((d) => d.kind === 'proc').length);
});

test('the theme has the colours of the course videos and the TamXOs desktop', () => {
  const theme = json('themes/tamxos-dark-color-theme.json');
  assert.equal(theme.type, 'dark');
  const c = theme.colors;
  assert.equal(c['editor.background'], '#000000');
  assert.equal(c['editor.foreground'], '#E0E0E0');
  assert.equal(c['activityBar.background'], '#0F1A2B');
  assert.equal(c['sideBar.background'], '#1B2A41');
  assert.equal(c['editorGroup.border'], '#4A5F80');
  assert.equal(c['editor.selectionBackground'], '#2A3A55');
  assert.match(c['editor.lineHighlightBorder'], /^#FF8800/);
  const colour = (scope) => {
    const hits = theme.tokenColors.filter((t) => [].concat(t.scope || []).includes(scope));
    assert.ok(hits.length, 'a rule for ' + scope);
    return hits[hits.length - 1].settings.foreground;
  };
  assert.equal(colour('keyword'), '#FF8800');
  assert.equal(colour('storage.modifier.context.tamxl'), '#FF8800');
  assert.equal(colour('comment'), '#7F9F7F');
  assert.equal(colour('constant.numeric'), '#8FC3FF');
  assert.equal(colour('string'), '#E6C07B');
  for (const t of theme.tokenColors) {
    for (const v of Object.values(t.settings)) if (/^#/.test(v)) assert.match(v, /^#[0-9A-F]{6}([0-9A-F]{2})?$/, t.name);
  }
  for (const v of Object.values(c)) assert.match(v, /^#[0-9A-F]{6}([0-9A-F]{2})?$/);
});

test('manifest, language configuration and snippets', () => {
  const pkg = json('package.json');
  assert.equal(pkg.publisher, 'tamxos');
  assert.equal(pkg.name, 'tamxl');
  assert.deepEqual(pkg.activationEvents, ['onLanguage:tamxl']);
  for (const p of [pkg.main, ...pkg.contributes.grammars.map((g) => g.path), ...pkg.contributes.themes.map((t) => t.path),
    ...pkg.contributes.snippets.map((s) => s.path), ...pkg.contributes.languages.map((l) => l.configuration)]) {
    assert.ok(fs.existsSync(path.join(EXT, p)), p);
  }
  assert.ok(!pkg.dependencies && !pkg.devDependencies, 'no npm dependencies');
  const conf = json('language-configuration.json');
  assert.equal(conf.comments.lineComment, '--');
  const inc = new RegExp(conf.indentationRules.increaseIndentPattern);
  const dec = new RegExp(conf.indentationRules.decreaseIndentPattern);
  for (const l of ['proc kmain(u: u64) -> u64 in boot', 'asm proc add_one(x: u64) -> u64', 'handler pit_tick at 32 (f: @IrqFrame)', 'record Shell',
    'union Event', '    if n == 0 then', '    elif x then  -- the end of it', '    else', '    while i < n do', '    for i in 0 .. n do', '    loop', '    match e', '    case Key(code) then']) {
    assert.ok(inc.test(l), 'indents after ' + l);
  }
  for (const l of ['    if n == 0 then break end', '    loop cpu.hlt() end', 'proc kmain(u: u64) -> u64 in boot return 7 end', '    x = 5', '    static_value <- 1', 'record P x : u64 end']) {
    assert.ok(!inc.test(l), 'no indent after ' + l);
  }
  for (const l of ['end', '    elif a then', '    else', 'case X then']) assert.ok(dec.test(l), 'outdents ' + l);
  assert.ok(!dec.test('    ending <- 1'));
  const snippets = json('snippets/tamxl.json');
  for (const p of ['kmain', 'proc', 'record', 'if', 'while', 'for', 'loop', 'match', 'test']) {
    assert.ok(Object.values(snippets).some((s) => s.prefix === p), 'snippet ' + p);
  }
  assert.match(snippets['Host test'].body.join('\n'), /return 1 end[\s\S]*return 0/);
});
