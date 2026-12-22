// Compares small programs under tamxlc run and as wasm32 modules; needs the release tamxlc of seed/.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { buildModule, runModule } from './run.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const TAMXLC = path.join(REPO, 'seed', 'target', 'release', process.platform === 'win32' ? 'tamxlc.exe' : 'tamxlc');

const PROGRAMS = {
  narrow: `
proc kmain(u: u64) -> u64 in boot
    var a: u8 = 250
    a <- a + 10
    var b: i8 = 127
    b <- b + 1
    var c: i16 = -32767
    c <- c - 2
    var d: i32 = 2147483647
    d <- d + 1
    var e: u32 = 0
    e <- e - 1
    var f: u16 = 65535
    f <- f * 3
    var r: u64 = a as u64 + (b as i64 + 1000) as u64 + (c as i64 + 70000) as u64
    r <- r + (d as i64 + 3000000000) as u64 + e as u64 % 1000 + f as u64
    return r
end
`,
  arith: `
proc kmain(u: u64) -> u64 in boot
    var x: i64 = -17
    var y: i64 = 5
    var q = x / y
    var m = x % y
    var s = x >> 2
    var z: u64 = 0xF000000000000000
    var w = z >> 60
    var k: u64 = 1
    k <- k << 63
    var t: u64 = 0
    if x < y then t <- t + 1 end
    if z > 7 then t <- t + 2 end
    if (x as u64) > z then t <- t + 4 end
    return (q + 100) as u64 * 1000000 + (m + 100) as u64 * 10000 + (s + 100) as u64 * 10 + w + (k >> 60) + t * 7
end
`,
  floats: `
proc kmain(u: u64) -> u64 in boot
    var a: f64 = 1.5
    var b: f64 = -2.25
    var c = a * b + a / b - float.sqrt(10.0)
    var n: f64 = float.from_bits(0x7FF8000000000000)
    var r: u64 = float.bits(c) xor 0x123456789
    if n == n then r <- r + 1 end
    if n != n then r <- r + 2 end
    if n < a then r <- r + 4 end
    var big: f64 = 1e30
    r <- r + (big as u8) as u64 + ((big as i32) as i64 + 3000000000) as u64 + ((-big) as u16) as u64 + (n as i64) as u64
    var h: f32 = 3.75
    var g: f32 = h * 2.0 - 0.125
    r <- r + float.bits(g) as u64 + (g as f64 * 4.0) as u64 + (h as u64)
    var huge: u64 = 0xFFFFFFFFFFFFF001
    r <- r + float.bits(huge as f64) % 99991 + float.bits(huge as f32) as u64 % 99991
    var neg: i64 = -7
    r <- r + float.bits(neg as f64) % 1000 + (-2.5 as i64 + 10) as u64 + ((2.0e19) as u64 >> 40)
    r <- r + float.rounding()
    float.set_rounding(0)
    return r
end
`,
  unions: `
union Shape
    dot
    circle: u64
    square: u32
end
record Box
    tag: u8
    s: Shape
    be: u16be
    be4: u32be
end
static boxes: [Box; 3]
proc area(s: @Shape) -> u64
    match s
    case dot then
        return 1
    case circle(r) then
        return r * r * 3
    case square(a) then
        return a as u64 * a as u64
    end
    return 0
end
proc kmain(u: u64) -> u64 in boot
    boxes[0].s <- Shape.dot
    boxes[1].s <- Shape.circle(5)
    boxes[2].s <- Shape.square(7)
    boxes[1].be <- 0x1234
    boxes[2].be4 <- 0xA1B2C3D4
    var t: u64 = 0
    for i in 0 .. 3 do t <- t + area(&boxes[i].s) end
    if boxes[2].s is square then t <- t + 1000 end
    var raw: @u8 = trust @u8 &boxes[1].be
    var raw4: @u8 = trust @u8 &boxes[2].be4
    return t + raw[0] as u64 * 100000 + boxes[1].be as u64 + raw4[3] as u64 * 7 + boxes[2].be4 as u64 % 1000
end
`,
  flow: `
proc pick(v: u64) -> u64
    match v
    case 0 then
        return 10
    case 1, 2 then
        return 20
    case 3 ..= 9 then
        return 30
    case 10 .. 100 then
        return 40
    else
        return 50
    end
    return 0
end
static vals: [u64; 5] = [0, 2, 5, 50, 500]
proc kmain(u: u64) -> u64 in boot
    var t: u64 = 0
    for i in 0 ..= 12 by 3 do t <- t + i end
    for i in 1 .. 20 reverse do
        if i == 7 then continue end
        if i == 3 then break end
        t <- t + i * 100
    end
    outer: for a in 0 .. 5 do
        for b in 0 .. 5 do
            if b == 3 then continue outer end
            if a == 4 then break outer end
            t <- t + 1
        end
    end
    var n: u64 = 0
    while n < 1000 do
        n <- n + 7
        if n % 5 == 0 and n % 3 == 0 or n == 49 then t <- t + 10000 end
    end
    for k in 0 .. 5 do t <- t + pick(vals[k]) * 1000000 end
    return t
end
`,
  procs: `
static ops: [proc(u64, u64) -> u64; 3]
static pick: proc(u64, u64) -> u64 = mul
proc add(a: u64, b: u64) -> u64
    return a + b
end
proc mul(a: u64, b: u64) -> u64
    return a * b
end
proc sub(a: u64, b: u64) -> u64
    return a - b
end
proc ack(m: u64, n: u64) -> u64
    if m == 0 then return n + 1 end
    if n == 0 then return ack(m - 1, 1) end
    return ack(m - 1, ack(m, n - 1))
end
proc many(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64) -> u64
    var x = &a
    return x^ * 1000000 + b * 100000 + c * 10000 + d * 1000 + e * 100 + f * 10 + g
end
proc kmain(u: u64) -> u64 in boot
    ops[0] <- add
    ops[1] <- mul
    ops[2] <- sub
    var t: u64 = 0
    for i in 0 .. 3 do t <- t * 1000 + ops[i](20, 6) end
    var f = pick
    t <- t + f(3, 3)
    return t + ack(2, 3) * 1000000000 + many(1, 2, 3, 4, 5, 6, add(3, 4))
end
`,
  memory: `
static buf: [u8; 64]
static w: u64 shared
proc kmain(u: u64) -> u64 in boot
    for i in 0 .. 16 do buf[i] <- i as u8 + 1 end
    mem.copy(&buf[4], &buf[0], 12)
    mem.copy(&buf[20], &buf[22], 10)
    mem.set(&buf[40], 0xAB, 8)
    mem.copy(&buf[60], &buf[0], 0)
    var t: u64 = 0
    for i in 0 .. 64 do t <- t * 31 + buf[i] as u64 end
    atomic.store(&w, 5)
    var o = atomic.add(&w, 3)
    var s = atomic.swap(&w, 40)
    if atomic.cas(&w, 40, 41) then t <- t + 1 end
    if atomic.cas(&w, 40, 42) then t <- t + 2 end
    return t + o * 10 + s * 100 + atomic.load(&w) * 1000 + sys.call(5, 0, 0, 0)
end
`,
  arena: `
record Node
    v: u64
    next: nodes@Node
end
arena nodes : [Node; 8] in pass
arena words : [u32; 16] in pass
proc fill(k: u64) -> u64 in pass
    var t: u64 = 0
    for i in 0 .. 10 do
        n = arena.new(nodes)
        if n != 0 then
            n.v <- i + k
            t <- t + n.v + 1
        end
    end
    w = arena.new(words, 5)
    w[4] <- 7
    return t + arena.used(nodes) * 100 + arena.used(words) * 10000 + w[4] as u64
end
proc kmain(u: u64) -> u64 in boot
    var t: u64 = 0
    for k in 0 .. 3 do
        t <- t * 7 + fill(k)
        arena.reset(pass)
    end
    return t
end
`,
  strings: `
const WORDS: str = "hello, wasm"
proc count(s: str, c: u8) -> u64
    var n: u64 = 0
    for i in 0 .. s.len do
        if s.bytes[i] == c then n <- n + 1 end
    end
    return n
end
proc kmain(u: u64) -> u64 in boot
    sys.write(&WORDS.bytes[0], WORDS.len)
    return count(WORDS, 'l') * 100 + WORDS.len + count("aaa", 'a') * 1000
end
`,
};

let dir;
test.before(() => {
  dir = mkdtempSync(path.join(tmpdir(), 'tamx-wasm-test-'));
});
test.after(() => rmSync(dir, { recursive: true, force: true }));

function write(name, src) {
  const f = path.join(dir, `${name}.tmxl`);
  writeFileSync(f, src);
  return f;
}

function x86(file) {
  const r = spawnSync(TAMXLC, ['run', file], { cwd: REPO, encoding: 'utf8' });
  const m = /^result: (\d+)$/m.exec(r.stdout);
  if (!m) throw new Error(`tamxlc run ${path.basename(file)}: ${r.stderr}`);
  return BigInt(m[1]);
}

for (const [name, src] of Object.entries(PROGRAMS)) {
  test(`${name}: the same result as tamxlc run`, async () => {
    const f = write(name, src);
    const expected = x86(f);
    assert.equal(await runModule(buildModule([f])), expected);
    assert.equal(await runModule(buildModule([f], { stack: 64 })), expected);
  });
}

test('a failed index check reports as tamxlc run does', async () => {
  const f = write('index', 'static a: [u64; 4]\nproc kmain(u: u64) -> u64 in boot\n    var i: u64 = 6\n    return a[i]\nend\n');
  const r = spawnSync(TAMXLC, ['run', f], { cwd: REPO, encoding: 'utf8' });
  const expected = r.stderr.trim().split('\n').pop().replace(/^error: /, '');
  assert.match(expected, /^fault: index 6 out of range 4 at index\.tmxl:4$/);
  await assert.rejects(runModule(buildModule([f])), { message: expected });
});

test('the restricted build stops at the guard below the data', async () => {
  const f = write('null', 'record R\n    a: u64\n    b: u64\nend\nproc get(r: @R) -> u64\n    return r.b\nend\nproc kmain(u: u64) -> u64 in boot\n    return get(0)\nend\n');
  assert.equal(await runModule(buildModule([f])), 0n);
  await assert.rejects(runModule(buildModule([f], { restricted: true })), { message: 'fault: bounds at 0x8' });
});

test('a recursion without end stops at the stack', async () => {
  const f = write('deep', 'proc down(n: u64) -> u64\n    var pad: [u64; 32]\n    pad[n % 32] <- n\n    return down(n + 1) + pad[0]\nend\nproc kmain(u: u64) -> u64 in boot\n    return down(0)\nend\n');
  await assert.rejects(runModule(buildModule([f], { stack: 64 })), { message: /^fault: stack overflow at 0x/ });
});

test('wasm32 refuses what it cannot have, with the line', () => {
  const f = write('hlt', 'proc kmain(u: u64) -> u64 in boot\n    cpu.hlt()\n    return 0\nend\n');
  assert.throws(() => buildModule([f]), { message: /hlt\.tmxl:2: cpu\.hlt is not available on wasm32$/ });
  const g = write('flags', 'proc kmain(u: u64) -> u64 in boot\n    return float.flags()\nend\n');
  assert.throws(() => buildModule([g]), { message: /flags\.tmxl:2: float\.flags is not available on wasm32$/ });
});
