# Intrinsics

Intrinsics are built-in operations written as calls in the namespaces `cpu`,
`mem`, `sys`, `atomic`, `float` and `arena`. They give TamXL code access to privileged
instructions, to fast block moves, to the program's output channel, to
words that threads share and to arenas without an `asm proc`. The compiler expands each one inline into a
fixed instruction sequence (`intrinsic` and `check_arena_call` in
`seed/src/lang/sema.rs`, `gen_intrinsic` and `gen_arena` in
`seed/src/lang/codegen.rs`).

## Rules

- An intrinsic is called as `cpu.name(args)`, `mem.name(args)`,
  `sys.name(args)`, `atomic.name(args)` or `arena.name(args)`. The names
  `cpu`, `mem`, `sys` and `atomic` mean the namespaces unless a local, a
  parameter or a static of that name hides them; a local `sys` of a record type with a procedure
  field `write` makes `sys.write(p, n)` an ordinary call through that
  field. `arena` is a keyword, so nothing hides it, and its intrinsics
  take the name of an arena or a lifetime as their first argument
  ([arena](#arena)).
- Arguments are checked like those of a procedure call: the count must
  match ("cpu.wrmsr takes 2 arguments, 1 given") and each argument must have
  the listed type exactly. A `frame@u8` argument is accepted for `@u8` and
  counted like any frame hand-over.
- The `cpu`, `mem` and `sys` intrinsics have no context; they may be
  called from `boot`, `irq`, `thread`, `any` and lifetime code alike. The
  `arena` intrinsics are bound to the contexts of their lifetime.
- Intrinsics are not values: `cpu.hlt` without parentheses is not a
  procedure value. An unknown name is "unknown intrinsic cpu.frob" or
  "unknown intrinsic arena.free".
- In the restricted mode of a run program
  ([checker.md](checker.md#restricted-mode)) every `cpu` intrinsic except
  `cpu.pause` is "cpu intrinsics are not allowed in a run program", at the
  line of the call. The rule comes before the name is looked up, so an
  unknown `cpu.frob` reports the restriction too. `mem.copy`, `mem.set`,
  `sys.write` and the `arena` intrinsics stay allowed.
- For a build that targets aarch64 (ADR 0119,
  [checker.md](checker.md#targets)) `cpu.lgdt`, `cpu.lidt`, `cpu.invlpg`,
  `cpu.cr2`, `cpu.cr3`, `cpu.set_cr3`, `cpu.rdtsc`, `cpu.rdmsr` and
  `cpu.wrmsr` are "cpu.rdmsr is x86-64 only; this build targets aarch64"
  with their name; `cpu.hlt`, `cpu.cli`, `cpu.sti` and `cpu.pause` exist
  on every target and are `wfi`, `msr daifset, #3`, `msr daifclr, #3`
  and `yield` there (ADR 0130).

## cpu

| Call | Signature | Expansion |
| --- | --- | --- |
| `cpu.hlt()` | `()` | `hlt` |
| `cpu.cli()` | `()` | `cli` |
| `cpu.sti()` | `()` | `sti` |
| `cpu.pause()` | `()` | `pause` |
| `cpu.lgdt(addr)` | `(addr: u64)` | `lgdt [rax]`; `addr` is the address of the 10-byte limit/base operand |
| `cpu.lidt(addr)` | `(addr: u64)` | `lidt [rax]` |
| `cpu.invlpg(addr)` | `(addr: u64)` | `invlpg [rax]`; flushes the TLB entry of the page containing `addr` |
| `cpu.cr2()` | `() -> u64` | `mov rax, cr2`; the faulting address after a page fault |
| `cpu.cr3()` | `() -> u64` | `mov rax, cr3` |
| `cpu.set_cr3(v)` | `(v: u64)` | `mov cr3, rax` |
| `cpu.rdtsc()` | `() -> u64` | `rdtsc`, then `edx:eax` combined into `rax` |
| `cpu.rdmsr(id)` | `(id: u32) -> u64` | `mov ecx, eax`, `rdmsr`, then `edx:eax` combined into `rax` |
| `cpu.wrmsr(id, value)` | `(id: u32, value: u64)` | `ecx` = `id`, `edx:eax` = `value`, `wrmsr` |

`cpu.wrmsr` evaluates `value` before `id`; every other intrinsic evaluates
its arguments left to right. The difference matters only when both
arguments have side effects.

The address parameters are `u64`, not pointers, so a static's address is
passed with `trust u64`:

```
proc gdt_init() in boot                       -- gdt.tmxl
    gdtr.limit <- (sizeof([u64; 3]) - 1) as u16
    gdtr.base <- trust u64 &gdt_table[0]
    cpu.lgdt(trust u64 &gdtr)
    gdt_reload_segments()
end
```

```
loop cpu.hlt() end                                             -- halt for good
while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end           -- spin politely
if f.vector == EXCEPTION_PAGE_FAULT then
    exception_field("cr2", cpu.cr2())
end
cpu.set_cr3(root)                                              -- arch/x86/mmu.tmxl
return cpu.rdtsc()                                             -- arch/x86/entropy.tmxl
```

## mem

| Call | Signature | Expansion |
| --- | --- | --- |
| `mem.copy(dst, src, n)` | `(dst: @u8, src: @u8, n: u64)` | `rdi` = `dst`, `rsi` = `src`, `rcx` = `n`, `rep movsb` |
| `mem.set(dst, value, n)` | `(dst: @u8, value: u8, n: u64)` | `rdi` = `dst`, `al` = `value`, `rcx` = `n`, `rep stosb` |

- Both copy forward byte by byte (the entry stubs clear the direction flag),
  so `mem.copy` is not safe when the ranges overlap and `dst` lies above
  `src`. On aarch64 both move eight bytes at a time and the rest by
  byte, forward; only overlapping ranges with `dst` less than eight
  bytes above `src` end differently (ADR 0130).
- The pointers are `@u8`. Arrays are passed as `&a[0]`, other pointer types
  are converted with `trust @u8`, and `str` data as `&s.bytes[0]`.

```
mem.copy(out, str_ptr(r), n)                                   -- tamxl/build.tmxl
mem.set(&install_buf[size], 0, sectors * BLK_SECTOR - size)    -- install.tmxl
mem.copy(&install_sector_buf[0], &INSTALL_MARKER.bytes[0], INSTALL_MARKER.len)
```

## sys

| Call | Signature | Expansion |
| --- | --- | --- |
| `sys.write(p, n)` | `(p: @u8, n: u64) -> u64` | an indirect call through the built-in static `sys_services` with `p` and `n` as arguments |
| `sys.call(n, p, b, c)` | `(n: u64, p: @T, b: u64, c: u64) -> u64` for any `@T` into memory | an indirect call through the built-in static `sys_call` with the four arguments |

`sys.write` hands the `n` bytes at `p` to the environment the program runs
in (ADR 0016). `sys.call` is the generic entry into the kernel's services
of a process (ADR 0049): `n` names the service, `p` points at a request
record or a buffer in the program's memory, `b` and `c` are two words; the
numbers, records and typed wrappers are in `lib/sys.tmxl`
(`use "/lib/sys.tmxl"`), so a new service needs no change to the
compilers. `p` takes any pointer into memory (`@T`, `frame@T`, an arena
pointer or `0`), not a `port@`, `mmio@` or `phys@` one. The two are the
only intrinsics that call code: the compiler emits the ordinary calling
convention ([codegen.md](codegen.md#calling-convention)) with the target
taken from the slot `sys_services` or `sys_call`
([declarations.md](declarations.md#built-in-statics)):

```
...                            -- p into rax
push rax
...                            -- n into rax
push rax
lea rax, [rip + sys_services]  -- 48 8D 05 rel32
mov rax, [rax]                 -- 48 8B 00
call rax                       -- FF D0
add rsp, 16                    -- 48 83 C4 10
```

The result is in `rax` like that of any call, and as after any call every
register but `rbp` and `rsp` may have changed. The compiler only emits the
call; what the slot points at is up to whoever loads the program:

- On TamXOs, `run` and `test` fill the slot with the address of the
  kernel's `run_write`. It passes on bytes that lie inside the program's
  own memory (the run buffer), at most 65536 per call, to the session's
  output, and returns their count; a range outside the run buffer is
  refused with 0. The output appears before the result line
  ([tooling.md](tooling.md#the-compiler-on-tamxos)).
- `tamxlc run` on the developer machine fills it with a three-byte thunk
  `xor eax, eax; ret`: the output is discarded and the result is 0.
- In a program nobody fills the slot for, the kernel itself among them,
  `sys_services` stays 0 and `sys.write` must not be called.

```
-- hello.tmxl: prints a line on TamXOs, nothing with tamxlc run; result 7.
const HELLO: str = "hello from TamXOs\n"

proc kmain(u: u64) -> u64 in boot
    sys.write(&HELLO.bytes[0], HELLO.len)
    return 7
end
```

## atomic

The atomic intrinsics (M51, ADR 0066) read and change a 64-bit word so
that every thread sees each change whole and in one order. They are how
threads use the statics they share
([types.md](types.md#the-context-worker)).

| Call | Type | Expansion |
| --- | --- | --- |
| `atomic.load(p)` | `T` | `mov rax, [rax]` |
| `atomic.store(p, v)` | no value | `xchg [rax], rdx` |
| `atomic.swap(p, v)` | `T`, the old value | `xchg [rax], rdx` |
| `atomic.add(p, v)` | `T`, the old value | `lock xadd [rax], rdx` |
| `atomic.cas(p, old, new)` | `bool`, true when the word held `old` and now holds `new` | `lock cmpxchg [rcx], rdx` with `old` in `rax`, then `sete al` |

- `p` is a `@T` or a `frame@T` pointer, and `T` a 64-bit integer type:
  `u64`, `i64` or a named type over one of them, not `secret`. Anything
  else is "atomic.add needs a pointer to a 64-bit integer, found @u32".
  The other arguments have the type `T` ("expected u64, found bool").
- The counts are fixed: "atomic.store takes 2 arguments, found 1"; an
  unknown name is "unknown intrinsic atomic.inc".
- Like `cpu`, `mem` and `sys`, the atomic intrinsics have no context.
- In a run program each one checks that the word lies in the program
  and on an 8-byte boundary; either failure is the bounds fault
  ([codegen.md](codegen.md#atomics)).
- On aarch64 a load is `ldar`, a store `stlr` with `dmb ish`, and swap,
  add and cas are `ldxr`/`stlxr` loops with `dmb ish`; they need the
  word on an 8-byte boundary. A check for aarch64 refuses `&place` off
  its boundary by the record offsets it sees ("atomic.add needs an
  8-byte aligned word on aarch64; this one lies at byte 13 of its
  record"), and a word behind a misaligned pointer faults at run time
  (ADR 0130).

```
static hits : u64 shared

proc count_hit() in any
    atomic.add(&hits, 1)
end
```

## arena

The arena intrinsics take elements from an arena, count them and empty a
lifetime (ADR 0020, [types.md](types.md#arenas-and-lifetimes)). `A` is
an arena `A : [T; N] in L` and `L` its lifetime.

| Call | Type | Allowed in | Effect |
| --- | --- | --- | --- |
| `arena.new(A)` | `A@T` | procedures `in L` | takes the next element, zeroed, and returns its address; 0 when the arena is full |
| `arena.new(A, n)` | `A@T` | procedures `in L` | takes `n` consecutive elements, zeroed, and returns the address of the first; 0 when fewer than `n` are left, and then nothing is taken |
| `arena.used(A)` | `u64` | procedures `in L` | the number of elements taken since the last reset |
| `arena.reset(L)` | no value | `thread` and `boot` procedures | zeroes every root of `L`, then sets the counter of every arena of `L` to 0 |

- The first argument is a name, not an expression: `arena.new(1)` is the
  parser's "expected a name, found number 1". It must name an arena for
  `new` and `used` ("unknown arena 'x'") and a lifetime for `reset`
  ("unknown lifetime 'x'").
- The count `n` may have any integer type, a named one included ("the
  count of arena.new must be an integer"); a secret count is "secret
  values cannot steer control flow", since the comparison with the free
  room is a branch. The comparison is unsigned on the whole word: a
  negative count is a huge one and gives 0, and `n` = 0 takes nothing
  and returns the address of element `arena.used(A)`.
- The argument counts are fixed: "arena.new takes 1 or 2 arguments, 3
  given", "arena.used takes 1 arguments, 2 given", "arena.reset takes 1
  arguments, 2 given".
- `arena.new` and `arena.used` are expressions and take postfix
  operators (`arena.new(nodes).value`); `arena.reset` stands alone as a
  statement, and as a value it is "a value is needed here, found unit".
- A new element is all zero bytes: integers 0, pointers null, a union
  its first case with a zero payload.
- Outside its contexts an intrinsic is "arena nodes can only be used in
  context compile" or "arena.reset can only be used in context thread or
  boot" ([checker.md](checker.md#arenas-and-lifetimes)); constants,
  static initializers and array lengths cannot use `new` or `used`.
- No interrupt protection: no interrupt handler can reach a lifetime, so
  `arena.new` reads and raises the counter without `cli`, and the reset
  needs no wait.

```
proc push(v: u64) -> bool in compile         -- types.md: Arenas and lifetimes
    n = arena.new(nodes)
    if n == 0 then return false end
    n.value <- v
    n.next <- first
    first <- n
    return true
end

proc command() -> u64 in thread
    arena.reset(compile)
    push(1)
    push(2)
    return sum_all()
end
```

The expansions are short and fixed: `arena.new` compares the count with
the free room, raises the counter and clears the new elements with
`rep stosb`, `arena.used` loads the counter, and `arena.reset` clears
each root with `rep stosb` and stores 0 into each counter. The exact
sequences are in [codegen.md](codegen.md#arenas).

## float

The floating-point intrinsics (M80, ADR 0111). They are allowed in every
program, also in restricted mode, and refused in a kernel build ("floating
point is only for programs").

| Call | Signature | Expansion |
| --- | --- | --- |
| `float.sqrt(x)` | `f64 -> f64`, `f32 -> f32`, a named floating-point type keeps its name | `sqrtsd`/`sqrtss`, correctly rounded |
| `float.bits(x)` | `f64 -> u64`, `f32 -> u32` | none: the pattern is the value |
| `float.from_bits(b)` | `u64 -> f64` | none |
| `float.from_bits32(b)` | `u32 -> f32` | none |
| `float.flags()` | `-> u64` | the exception flags of MXCSR: 1 invalid, 2 denormal, 4 divide by zero, 8 overflow, 16 underflow, 32 inexact |
| `float.clear_flags()` | | clears them |
| `float.rounding()` | `-> u64` | 0 to nearest, 1 down, 2 up, 3 toward zero |
| `float.set_rounding(m)` | `u64` | sets the mode (`m & 3`) |

- `float.sqrt` and `float.bits` take either format; their argument is
  checked without an expected type, so `float.sqrt(2.0)` is an `f64`.
  Other argument counts are "float.sqrt takes 1 arguments, 2 given".
- Constant arguments fold: `const S: f64 = float.sqrt(2.0)`,
  `const INF: f64 = float.from_bits(0x7FF0000000000000)`.
- The exceptions stay masked: a program cannot make an inexact or invalid
  operation trap. Every process and thread has its own MXCSR, so a
  rounding mode set in one does not reach another; `run` and `test` start
  with rounding to nearest and no flags. Constant folding always rounds
  to nearest, whatever mode a program sets.
- An unknown name is "unknown intrinsic float.frob".

## Deferred

`mul_wide` (the 128-bit product) and `add_carry` were planned with the
cryptography of M3 and do not exist; the integer intrinsics `int.*` of
M109 take their place, `int.mul_hi` and `int.carry` among them
([roadmap9.md](../roadmap9.md), ADR 0155).

See also: [codegen.md](codegen.md) · [expressions.md](expressions.md#calls) ·
[asm.md](asm.md) · [checker.md](checker.md#restricted-mode) ·
`docs/decisions/0016-safe-run.md` · `docs/decisions/0020-arenas.md`
