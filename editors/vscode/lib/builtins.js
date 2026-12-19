'use strict';
// Built-in names of TamXL: types, contexts, spaces and intrinsics, with short descriptions from docs/language/.

const { KEYWORDS } = require('./lexer');

const BUILTIN_TYPES = {
  u8: 'Unsigned 8-bit integer; 1 byte in memory.',
  u16: 'Unsigned 16-bit integer; 2 bytes in memory.',
  u32: 'Unsigned 32-bit integer; 4 bytes in memory.',
  u64: 'Unsigned 64-bit integer; 8 bytes. The default for counts, sizes, indices and literals without an expected type.',
  i8: "Signed 8-bit integer (two's complement), -128 to 127; 1 byte in memory, loads sign-extend.",
  i16: "Signed 16-bit integer (two's complement), -32768 to 32767; 2 bytes in memory, loads sign-extend.",
  i32: "Signed 32-bit integer (two's complement); comparisons, `/`, `%` and `>>` are signed.",
  i64: "Signed 64-bit integer (two's complement); comparisons, `/`, `%` and `>>` are signed.",
  bool: 'One byte holding `false` (0) or `true` (1); the type of conditions.',
  str: 'Pointer to a length-prefixed byte block in read-only data: `s.len` and `s.bytes[i]`, not NUL-terminated.',
  u16be: 'Big-endian 16-bit storage type for fields, elements and statics; loads as `u16`, stores take a `u16`.',
  u32be: 'Big-endian 32-bit storage type for fields, elements and statics; loads as `u32`, stores take a `u32`.',
  f32: 'IEEE 754 single precision, 4 bytes, about 7 decimal digits; every operation rounds to f32. Only in programs, not in the kernel.',
  f64: 'IEEE 754 double precision, 8 bytes, about 16 decimal digits; the type of a floating-point literal without an expected type. Only in programs, not in the kernel.',
};

const CONTEXTS = {
  boot: 'Single-threaded start-up code; `kmain` must be `in boot`. May call boot, thread, any and lifetime procedures.',
  irq: 'Interrupt handlers; every `handler` runs in irq. May call only irq and any procedures.',
  thread: 'Code outside start-up and interrupts. May call thread, any and lifetime procedures.',
  any: 'Code that is safe in every context; the default when `in` is omitted. May call only any procedures.',
  core: 'Code on the other cores. Uses only statics declared `in core` and calls core procedures and core-safe any procedures.',
  worker: "A thread's code. Uses only statics declared `shared` (through their address, with `atomic.*`) or `guarded by` a lock (inside `locked`), and calls worker procedures and worker-safe any procedures.",
};

const SPACES = {
  mem: 'Ordinary RAM; `@T` is short for `mem@T`.',
  port: 'An x86 I/O port number; `p[i]` and `p^` become `in`/`out`. The target must be `u8`, `u16` or `u32`.',
  mmio: 'Memory-mapped device registers; every access in the source is emitted exactly once and in order.',
  phys: 'A physical address; cannot be dereferenced, indexed or used for fields.',
  frame: 'The address of a local or parameter; it may not leave the frame.',
  guest: 'A guest-physical address; never dereferenced, read once through a procedure, held only by locals and parameters.',
};

const INTRINSIC_NAMESPACES = {
  cpu: 'Privileged processor instructions, expanded inline; only `cpu.pause` is allowed in a run program.',
  mem: 'Block moves with `rep movsb` and `rep stosb`.',
  sys: 'The output channel of the environment the program runs in.',
  arena: 'Take, count and empty the elements of arenas; bound to the contexts of their lifetime.',
  atomic: 'Atomic operations on 64-bit integers, seen alike by every thread; checked for range and alignment in a run program.',
  float: 'Floating point beyond the operators: the square root, bit patterns, the IEEE exception flags and the rounding mode in MXCSR.',
};

function intrinsic(ns, name, params, result, doc) {
  return { ns, name, params: params.map(([n, t]) => ({ name: n, typeText: t })), result, doc };
}

const INTRINSICS = [
  intrinsic('cpu', 'hlt', [], null, '`hlt`: waits for the next interrupt.'),
  intrinsic('cpu', 'cli', [], null, '`cli`: disables interrupts.'),
  intrinsic('cpu', 'sti', [], null, '`sti`: enables interrupts.'),
  intrinsic('cpu', 'pause', [], null, '`pause`: a spin-loop hint; the only cpu intrinsic allowed in a run program.'),
  intrinsic('cpu', 'lgdt', [['addr', 'u64']], null, '`lgdt [rax]`; `addr` is the address of the 10-byte limit/base operand.'),
  intrinsic('cpu', 'lidt', [['addr', 'u64']], null, '`lidt [rax]`.'),
  intrinsic('cpu', 'invlpg', [['addr', 'u64']], null, '`invlpg [rax]`; flushes the TLB entry of the page containing `addr`.'),
  intrinsic('cpu', 'cr2', [], 'u64', '`mov rax, cr2`; the faulting address after a page fault.'),
  intrinsic('cpu', 'cr3', [], 'u64', '`mov rax, cr3`.'),
  intrinsic('cpu', 'set_cr3', [['v', 'u64']], null, '`mov cr3, rax`.'),
  intrinsic('cpu', 'rdtsc', [], 'u64', '`rdtsc`, then `edx:eax` combined into `rax`.'),
  intrinsic('cpu', 'rdmsr', [['id', 'u32']], 'u64', '`mov ecx, eax`, `rdmsr`, then `edx:eax` combined into `rax`.'),
  intrinsic('cpu', 'wrmsr', [['id', 'u32'], ['value', 'u64']], null, '`ecx` = `id`, `edx:eax` = `value`, `wrmsr`; evaluates `value` before `id`.'),
  intrinsic('mem', 'copy', [['dst', '@u8'], ['src', '@u8'], ['n', 'u64']], null, '`rep movsb`: copies `n` bytes forward; not safe when the ranges overlap and `dst` lies above `src`.'),
  intrinsic('mem', 'set', [['dst', '@u8'], ['value', 'u8'], ['n', 'u64']], null, '`rep stosb`: fills `n` bytes with `value`.'),
  intrinsic('sys', 'write', [['p', '@u8'], ['n', 'u64']], 'u64', 'Hands the `n` bytes at `p` to the environment through `sys_services`: `run` and `test` on TamXOs print them and return their count, `tamxlc run` discards them and returns 0.'),
  intrinsic('atomic', 'load', [['p', '@T']], 'T', '`mov rax, [rax]`: reads the word at `p`; `T` is a 64-bit integer type.'),
  intrinsic('atomic', 'store', [['p', '@T'], ['v', 'T']], null, '`xchg [rax], rdx`: writes `v` to the word at `p`.'),
  intrinsic('atomic', 'swap', [['p', '@T'], ['v', 'T']], 'T', '`xchg [rax], rdx`: writes `v` and returns the old value.'),
  intrinsic('atomic', 'add', [['p', '@T'], ['v', 'T']], 'T', '`lock xadd [rax], rdx`: adds `v` and returns the old value.'),
  intrinsic('atomic', 'cas', [['p', '@T'], ['old', 'T'], ['new', 'T']], 'bool', '`lock cmpxchg [rcx], rdx`: writes `new` when the word holds `old`; true when it did.'),
  intrinsic('float', 'sqrt', [['x', 'F']], 'F', '`sqrtsd` or `sqrtss`: the correctly rounded square root of an f64 or f32 value.'),
  intrinsic('float', 'bits', [['x', 'F']], 'u64', 'The bit pattern of an f64 as u64, of an f32 as u32.'),
  intrinsic('float', 'from_bits', [['b', 'u64']], 'f64', 'The f64 with the bit pattern `b`.'),
  intrinsic('float', 'from_bits32', [['b', 'u32']], 'f32', 'The f32 with the bit pattern `b`.'),
  intrinsic('float', 'flags', [], 'u64', 'The IEEE exception flags in MXCSR: 1 invalid, 2 denormal, 4 divide by zero, 8 overflow, 16 underflow, 32 inexact.'),
  intrinsic('float', 'clear_flags', [], null, 'Clears the exception flags in MXCSR.'),
  intrinsic('float', 'rounding', [], 'u64', 'The rounding mode: 0 to nearest, 1 down, 2 up, 3 toward zero.'),
  intrinsic('float', 'set_rounding', [['m', 'u64']], null, 'Sets the rounding mode (0 to nearest, 1 down, 2 up, 3 toward zero); exceptions stay masked.'),
  intrinsic('arena', 'new', [['A', 'arena']], 'A@T', 'Takes the next element of arena `A`, zeroed, and returns its address; 0 when the arena is full. Only in procedures of the arena\'s lifetime.'),
  intrinsic('arena', 'new', [['A', 'arena'], ['n', 'integer']], 'A@T', 'Takes `n` consecutive zeroed elements and returns the address of the first; 0 when fewer than `n` are left.'),
  intrinsic('arena', 'used', [['A', 'arena']], 'u64', 'The number of elements taken from `A` since the last reset.'),
  intrinsic('arena', 'reset', [['L', 'lifetime']], null, 'Zeroes every root of lifetime `L` and empties its arenas; only in thread and boot procedures.'),
];

function intrinsicSignature(x) {
  return x.ns + '.' + x.name + '(' + x.params.map((p) => p.name + ': ' + p.typeText).join(', ') + ')' + (x.result ? ' -> ' + x.result : '');
}

const KEYWORD_DOCS = {
  use: 'Reads another file; the path is relative to the directory of this file.',
  proc: 'Declares a procedure: `proc name(params) -> T in ctx`.',
  asm: 'Starts an `asm proc` whose body is in the assembler dialect, up to a line holding only `end`.',
  handler: 'Declares an interrupt entry: `handler name at <vector> (f: @IrqFrame)`.',
  record: 'Declares a record of named fields without implicit padding.',
  union: 'Declares a tagged union of named cases with optional payloads.',
  type: 'Declares a distinct integer or floating-point type: `type Name = u64`, `type Meter = f64`.',
  const: 'Declares a constant: `const NAME: T = value`.',
  static: 'Declares a global variable: `static name : T [= value]`.',
  arena: 'Declares an arena `arena name : [T; N] in lifetime`, or starts an arena intrinsic.',
  var: 'Declares a mutable local: `var x: T = value`.',
  secret: 'Labels an integer or bool type whose value must not steer branches, indices or divisions.',
  trust: 'Converts between pointer spaces, integers and secret values; counted by the compiler.',
  sizeof: 'The size of a type in bytes, a u64 constant.',
  embed: 'Reads a file into a `str` constant or static at compile time.',
};

module.exports = {
  KEYWORDS, KEYWORD_DOCS, BUILTIN_TYPES, CONTEXTS, SPACES, INTRINSICS, INTRINSIC_NAMESPACES, intrinsicSignature,
};
