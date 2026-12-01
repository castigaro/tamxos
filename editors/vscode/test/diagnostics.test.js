'use strict';
// Tests of the compiler-output parser, on fixed lines and on real output of tamxlc check for broken copies.

const test = require('node:test');
const assert = require('node:assert/strict');
const cp = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { Index } = require('../lib/index');
const D = require('../lib/diagnostics');
const { read, compilerPath } = require('./helpers');

const TAMXLC = compilerPath();

test('the output formats of the seed parse into file, line and message', () => {
  const out = [
    'error: C:/work/os/k/a.tmxl:2: expected \'then\', found end of line',
    'error: D:/x/lex.tmxl:line 7: bad number 0X1F',
    'error: D:/x/asm.tmxl:12 (asm proc run_call):3: unknown instruction \'movx\'',
    'error: cannot read C:/work/os/k\\sub/missing.tmxl: The system cannot find the file specified. (os error 2)',
    'error: D:/x/open.tmxl:asm proc without a closing \'end\' line',
    'error: give at least one .tmxl file',
    'checked: 1 procedures, 6 statics, text 53 bytes, 0 trust casts',
    'error: sub/lib.tmxl:4: unknown name \'y\'',
  ].join('\r\n');
  const cwd = path.resolve('/base');
  const e = D.parseCheckOutput(out, cwd);
  assert.equal(e.length, 7);
  assert.deepEqual(e[0], { file: path.resolve('C:/work/os/k/a.tmxl'), line: 2, message: "expected 'then', found end of line" });
  assert.deepEqual(e[1], { file: path.resolve('D:/x/lex.tmxl'), line: 7, message: 'bad number 0X1F' });
  assert.deepEqual(e[2], { file: path.resolve('D:/x/asm.tmxl'), line: 12, asmProc: 'run_call', asmLine: 3, message: "unknown instruction 'movx' (asm proc run_call)" });
  assert.equal(e[3].missing, path.resolve('C:/work/os/k/sub/missing.tmxl'));
  assert.match(e[3].message, /^cannot read C:\/work\/os\/k\\sub\/missing\.tmxl: /);
  assert.deepEqual(e[4], { file: path.resolve('D:/x/open.tmxl'), line: 0, noLine: true, message: "asm proc without a closing 'end' line" });
  assert.deepEqual(e[5], { file: null, line: 0, message: 'give at least one .tmxl file' });
  assert.equal(e[6].file, path.join(cwd, 'sub', 'lib.tmxl'));
});

test('lines after and inside asm bodies are placed as the compiler reports them', () => {
  const src = 'asm proc one() -> u64\n    mov rax, 1\n    ret\nend\n\nasm proc two() -> u64\n    mov rax, 2\n    movx rax\n    ret\nend\n\nproc kmain(u: u64) -> u64 in boot\n    return one() + zzz\nend\n';
  const file = path.resolve('/virtual/x.tmxl');
  const ix = new Index({ statInterval: 0 });
  ix.setOverlay(file, src);
  const out = ['error: ' + file + ":13: unknown name 'zzz'", 'error: ' + file + ":6 (asm proc two):2: unknown instruction 'movx'"].join('\n');
  const [after, inside] = D.parseCheckOutput(out, path.dirname(file)).map((e) => D.locate(e, { index: ix, root: file }));
  const lines = src.split('\n');
  assert.deepEqual([after.line, lines[after.line].slice(after.startCol, after.endCol)], [12, 'zzz']);
  assert.deepEqual([inside.line, lines[inside.line].slice(inside.startCol, inside.endCol)], [7, 'movx']);
});

test('a quoted name in the message selects the word on the line', () => {
  assert.deepEqual(D.rangeOnLine('    return y + yy', "unknown name 'yy'"), { startCol: 15, endCol: 17 });
  assert.deepEqual(D.rangeOnLine('    if u == 0   -- then', "expected 'then', found end of line"), { startCol: 4, endCol: 13 });
});

test('compiler candidates: the setting, the workspace folder, then the folders above the file', () => {
  const ws = path.resolve('/ws');
  const c = D.compilerCandidates({ folders: [ws], file: path.join(ws, 'docs', 'a.tmxl'), platform: 'win32' });
  assert.equal(c[0], path.join(ws, 'seed', 'target', 'release', 'tamxlc.exe'));
  assert.ok(c.includes(path.join(ws, 'docs', 'seed', 'target', 'release', 'tamxlc.exe')));
  assert.equal(new Set(c).size, c.length);
  assert.deepEqual(D.compilerCandidates({ setting: '${workspaceFolder}/bin/tamxlc', folders: [ws], platform: 'linux' }), [path.join(ws, 'bin', 'tamxlc')]);
  assert.deepEqual(D.compilerCandidates({ setting: 'tools/tamxlc', folders: [ws], platform: 'linux' }), [path.join(ws, 'tools', 'tamxlc')]);
});

function check(file) {
  const r = cp.spawnSync(TAMXLC, ['check', file], { cwd: path.dirname(file), encoding: 'utf8' });
  return { code: r.status, out: r.stderr + r.stdout };
}

function located(dir, root) {
  const ix = new Index({ statInterval: 0 });
  const { out } = check(root);
  return D.parseCheckOutput(out, dir).map((e) => D.locate(e, { index: ix, root }));
}

test('real tamxlc output on broken copies lands on the right file, line and word', { skip: !TAMXLC && 'tamxlc is not built' }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tamxl-check-'));
  const put = (name, text) => {
    const p = path.join(dir, name);
    fs.mkdirSync(path.dirname(p), { recursive: true });
    fs.writeFileSync(p, text);
    return p;
  };
  const lineOf = (text, needle) => text.split('\n').findIndex((l) => l.includes(needle));
  try {
    const good = put('good.tmxl', read('docs/course/examples/13-forms.tmxl'));
    assert.equal(check(good).code, 0);
    assert.deepEqual(located(dir, good), []);

    const forms = read('docs/course/examples/13-forms.tmxl').replace('return pos * 10', 'return pos * ten');
    const broken = put('forms.tmxl', forms);
    const [d] = located(dir, broken);
    assert.equal(d.file, broken);
    assert.equal(d.message, "unknown name 'ten'");
    assert.equal(d.line, lineOf(forms, 'pos * ten'));
    assert.equal(forms.split('\n')[d.line].slice(d.startCol, d.endCol), 'ten');

    const lib = put('sub/lib.tmxl', 'proc helper() -> u64 in any\n    return undefined_thing\nend\n');
    const main = put('main.tmxl', 'use "sub/lib.tmxl"\n\nproc kmain(u: u64) -> u64 in boot\n    return helper()\nend\n');
    const [u] = located(dir, main);
    assert.equal(path.resolve(u.file), lib);
    assert.equal(u.line, 1);

    const missing = put('missing.tmxl', '-- uses a file that is not there\nuse "sub/nothing.tmxl"\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n');
    const [m] = located(dir, missing);
    assert.equal(m.file, missing);
    assert.equal(m.line, 1);
    assert.deepEqual([m.startCol, m.endCol], [4, 22]);
    assert.match(m.message, /^cannot read /);

    const asmSrc = read('docs/course/examples/12-asm.tmxl') + '\nasm proc add_two(x: u64) -> u64\n    mov rax, [rsp + 8]\n    add rax, 2\n    ret\nend\n\nproc after() -> u64 in any\n    return missing_name\nend\n';
    const asmFile = put('asm.tmxl', asmSrc);
    const raw = D.parseCheckOutput(check(asmFile).out, dir)[0];
    assert.equal(raw.line, lineOf(asmSrc, 'missing_name') + 1, 'the seed reports the exact line after two asm bodies');
    const [a] = located(dir, asmFile);
    assert.equal(a.line, lineOf(asmSrc, 'missing_name'));

    const asmBad = asmSrc.replace('add rax, 2', 'addx rax, 2').replace('return missing_name', 'return add_two(1)');
    const asmBadFile = put('asmbad.tmxl', asmBad);
    const [b] = located(dir, asmBadFile);
    assert.equal(b.line, lineOf(asmBad, 'addx rax, 2'));
    assert.match(b.message, /unknown instruction 'addx' \(asm proc add_two\)/);
    assert.equal(asmBad.split('\n')[b.line].slice(b.startCol, b.endCol), 'addx');

    const lexBad = put('lex.tmxl', 'proc kmain(u: u64) -> u64 in boot\n    x = 0X1F\n    return x\nend\n');
    const [l] = located(dir, lexBad);
    assert.deepEqual([l.line, l.message], [1, 'bad number 0X1F']);

    const parseBad = put('parse.tmxl', 'proc kmain(u: u64) -> u64 in boot\n    if u == 0\n        return 1\n    end\n    return 0\nend\n');
    const [p] = located(dir, parseBad);
    assert.deepEqual([p.line, p.message], [1, "expected 'then', found end of line"]);

    const open = put('open.tmxl', 'proc kmain(u: u64) -> u64 in boot\n    return 0\nend\n\nasm proc one() -> u64\n    mov rax, 1\n    ret\n');
    const [o] = located(dir, open);
    assert.deepEqual([o.line, o.message], [4, "asm proc without a closing 'end' line"]);

    const eof = put('eof.tmxl', 'proc kmain(u: u64) -> u64 in boot\n    if u == 0 then\n        return 1\n\n');
    const [e] = located(dir, eof);
    assert.match(e.message, /end of file/);
    assert.ok(e.line <= 3);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
