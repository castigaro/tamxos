# Roadmap 9 – TamXL complete

TamXL grew by need: a feature entered the seed when three call sites
asked for it. This roadmap gives the language what the common systems
languages (C, Rust, Go, Zig) offer programs, each feature complete, in
both compilers byte for byte the same, without giving up what is TamXL's
own: spaces, contexts, `secret` and no hidden allocation (ADR 0155). At
its end the manual's "Deferred" lists only what is left out on purpose,
with the reason. The rounds come after M103; from M108 on they rest
for now, together with the driver round M104 (see "Resting").

## M105 – Compound assignment and labelled loops (reached)

`+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `xor=`, `<<=` and `>>=` change a
place in one statement that evaluates the place once, with the rules of
`<-` for the target and of the operator for the operands. A label before
`while`, `loop` or `for` lets `break name` and `continue name` leave or
continue an outer loop. The rule of three call sites gives way to the
rule that features come complete (`CONTRIBUTING.md`, ADR 0155), and this
roadmap starts.

Reached on 2026-12-18 (ADR 0155, [m105-design.md](kernel/m105-design.md)).

## M106 – Ranges and integer match (reached)

`match` on integers and `bool` with values and ranges, `lo .. hi` and the
new `lo ..= hi`, with the checker proving that every value is covered
once; `for` with `..=`, a constant step `by s` and `reverse`, safe against
overflow, so `for i in 0 as u8 ..= 255` runs 256 times. New emitter
operations compare and jump on a value or a range. The symbol table of
the compiler in TamXL grows to 32768 entries and its source buffer to
512 KiB per file.

Reached on 2026-12-18 (ADR 0156, [m106-design.md](kernel/m106-design.md)).

## M107 – `i8` and `i16` (reached)

Two signed types with everything `i32` has: literals, signed division,
remainder and shift, wrap, conversions in all directions, named types,
fields, arrays, statics, payloads, pointer targets and loop counters. The
encoders know the loads already; no new instruction.

Reached on 2026-12-19 (ADR 0157, [m107-design.md](kernel/m107-design.md)).

1.28.1: the compiler in TamXL gets headroom before its tables run full:
786432 syntax-tree nodes (`desktop_test` filled 98.8 % of 524288), and
twice the procedures, statics, blobs, parameters and source files per
program, about 17 MiB more bss. The design page lists every table with
its peak use ([m6b-design.md](kernel/m6b-design.md)).

1.29.0: the seed gains the target `wasm32`. `tamxlc build --target
wasm32` writes a program as a WebAssembly module for a browser runtime,
the same TamXL and the same tests as on TamXOs; the target lives only in
the seed, and Node runs its tests (ADR 0158,
[wasm-design.md](kernel/wasm-design.md)).

## Resting

The milestones from M108 on rest for now, and so does the driver round
M104, which lets drivers be installed as programs. They are not dropped:
when they are needed, they come in five packages, worked through from
top to bottom, each package needing only the ones above it:

1. Safe and structured: M108, M116, M115 and M122.
2. Data as values: M111, M112, M113, M114 and M119.
3. Less repeated code: M117, M118, M120 and M121.
4. New hardware without a new kernel: M104.
5. Speed: M109, M110, M124 and M123.

The sections below describe each milestone as it is planned.

## M108 – The return check

A procedure with a result may not reach its end ("procedure 'f' can reach
its end without a return"). Every file of the repository gets the
`return` it lacks; programs of `tamxos-apps` that would break stop the
round before its merge.

## M109 – Integer intrinsics `int.*`

`int.mul_hi`, `int.carry`, `int.borrow`, `int.clz`, `int.ctz`,
`int.popcount`, `int.rotl`, `int.rotr`, `int.bswap` and the overflow
checks `int.add_overflows`, `int.sub_overflows` and `int.mul_overflows`,
for every integer type, constant-time for `secret` operands. The x86 and
AArch64 encoders and assemblers gain the instructions they need (`bsr`,
`bsf`, `rol`, `ror`, `cmovcc`, `adc`, `sbc`).

## M110 – The optimizer, first stage

x86 keeps the top of the machine in registers as AArch64 does, constant
right operands become immediates, conditions jump directly without a 0
or 1 in the accumulator, and integer `match` uses jump tables. Every
`mmio@` and `port@` access stays exactly once and in order. A program
`programs/bench.tmxl` measures before and after.

## M111 – Records, unions and arrays as values

Aggregates become parameters, results, bindings and whole assignments; a
call returns an aggregate through a result slot the caller provides.
Device registers are still copied field by field.

## M112 – Literals for aggregates, constants and initializers

Record literals with named fields, array literals and repetitions, union
literals with aggregate payloads, constants of aggregate type in
read-only data, and static initializers with nested literals.

## M113 – Slices

`space@[T]`: a pointer and a length, indexed with a check at run time,
cut from arrays, slices, pointers and strings with `x[lo .. hi]`, and
walked with `for x in s` and `for i, x in s`.

## M114 – Methods

`proc T.name(recv: R, …)` for records, unions and named types, called as
`x.name(args)` with the receiver taken by value or by address, and
`T.name` as a procedure value. No new code in the generator.

## M115 – Modules and `private`

`module name` puts a file's declarations into a namespace, `m.x`
reaches them from elsewhere, and `private` keeps a declaration inside
its module.

## M116 – `defer` and leaving `locked` and `enter` early

`defer` runs code when its block is left, in reverse order, also on
`return`, `break` and `continue`; `return`, `break` and `continue` may
then leave `locked` and `enter`, which give their lock back as a `defer`
would.

## M117 – Generics for procedures

`proc max[T: int](a: T, b: T) -> T`: type and constant parameters,
inferred from the arguments or written out, one copy of the procedure
per argument list, in an order both compilers share.

## M118 – Generics for records, unions and methods

`record Pair[A, B]`, `union Option[T]`, their methods and literals; a
layout per instance.

## M119 – Variadic parameters and `lib/fmt.tmxl`

A last parameter `args: ..T` takes any number of arguments as a slice,
union arguments are wrapped into the one fitting case, and
`lib/fmt.tmxl` formats text the way Rust's `format!` does.

## M120 – Nested procedures

A `proc` inside a procedure sees the locals and parameters around it;
its value is a `frame proc` that is passed down but never stored or
returned. No lambdas in expressions and no closures that escape.

## M121 – Operators for records and unions

Methods with fixed names (`op_add`, `op_sub`, `op_mul`, `op_div`,
`op_rem`, `op_neg`, `op_eq`, `op_cmp`) give records and unions the
arithmetic and comparison operators; the built-in types keep theirs.

## M122 – Arenas: nested lifetimes and memory at run time

`lifetime pass in compile` nests a lifetime in another, and an arena
without a length takes its memory at run time with `arena.give`.

## M123 – The optimizer, second stage: registers for locals

Scalar locals and parameters whose address is never taken live in
registers, saved around calls; the calling convention and every
`mmio@` and `port@` access stay as they are.

## M124 – Vectors of 128 bits

The types `f32x4`, `f64x2`, `i8x16`, `u8x16`, `i16x8`, `u16x8`, `i32x4`,
`u32x4`, `i64x2` and `u64x2` with their operators and the intrinsics
`vec.*`, through SSE2 on x86 and NEON on AArch64, for programs only;
the kernel stays without floating point and vectors.

## How the rounds run

As in roadmap 8: one milestone is one round, one branch and one pull
request, with the ADR and the design page first, then the seed, the
bytes of the new snippets, the compiler in TamXL, a host test under
`kernel/tests/lang/`, the editors and the docs in both languages. Every
round deploys with a bootstrap, runs tiers 1 and 2 and the whole suite,
publishes a new bootstrap release after its merge and goes to the Lenovo
and the Pi. The rounds run one after the other, since all of them change
the same files of both compilers. A package of the resting milestones
runs its milestones one after the other on one branch and comes as one
round with one version, the whole suite once at its end.

Bluetooth and gamepads follow in [roadmap10.md](roadmap10.md), from M125 on.
