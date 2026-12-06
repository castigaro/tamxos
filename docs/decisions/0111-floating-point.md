# ADR 0111 – Floating point

Status: accepted (0.74.0)

## Context

Since the first commit (M0, ADR 0002 and ADR 0005) generated code never
used floating-point or SSE registers. The rule kept the seed compiler
small and spared the kernel from saving that state at every interrupt and
switch. It was confirmed later by habit rather than decided again: the
calculator (M44) counts in millionths, the hypervisor (M59a) saves the FPU
state of guests only.

Sound (filters, reverb), graphics (smooth scaling), 3D games such as the
planned TamXInvader, ports of foreign code and scientific functions all
want real floating point. The user decided to add it completely and
ready for the future, at the level of C and Rust, in one round, instead of
the smallest part the next program needs. The rule of the project's
CONTRIBUTING.md that a feature enters the seed only when three call sites need
it does not apply to this round.

## Decision

- **Types.** `f64` and `f32`, IEEE 754 binary64 and binary32, as value
  types; named types over them (`type Meter = f64`). Every operation
  rounds in its own format, so `f32` arithmetic is single precision as in
  C and Rust on SSE.
- **Literals.** Decimal (`1.5`, `6.022e23`, `1e9`) and hexadecimal
  (`0x1.8p3`) forms, any number of digits, correctly rounded straight into
  the expected format.
- **Operators and conversions.** `+ - * /`, unary minus and the IEEE
  comparisons; `as` between every integer type and both formats and
  between the formats, rounding to nearest-even, and from floating point
  to integers truncating and saturating like Rust (NaN gives 0), so no
  conversion is undefined.
- **Constants fold** with IEEE arithmetic. The compiler in TamXL runs in
  the kernel, which executes no floating-point instruction, so it folds
  with integer code of its own (`kernel/tamxl/float.tmxl`); IEEE fixes
  every result, so both compilers emit the same bits.
- **Intrinsics** `float.sqrt`, `float.bits`, `float.from_bits`,
  `float.from_bits32` and the exception flags and rounding mode of MXCSR,
  the counterpart of C's `fenv.h`; exceptions stay masked.
- **Code.** The accumulator model stays: values live in `rax` and on the
  stack, and SSE2 is used only inside one operation, only `xmm0` and
  `xmm1`.
- **The kernel stays without floating point.** A kernel build from a
  manifest refuses it, so interrupt entries and kernel code never touch
  SSE and need not save it, as Linux and Windows keep their kernel code.
  The kernel switches SSE on for every core and gives every process and
  thread its own FXSAVE area, loaded before the entry runs and saved when
  it comes back.
- **`lib/math.tmxl`** at the level of C99's `math.h` for both formats,
  with text conversions, written from scratch.
- **Left out, with reasons:** `secret` floating point (floating-point
  instructions take data-dependent time), the x87 80-bit format and
  `f128` (no SSE form; Rust, Java and Go lack them too), and SIMD vectors,
  which are a language feature of their own.

## Consequences

- Programs compute with floating point at the speed of the processor,
  under preemption and on every core, beside guests.
- The rule "Novelty lives in the type checker, never in the code
  generator" stays in force; a new base type is the exception the user
  decided on. The rule of three call sites stands for future features.
- A kernel from before 0.74.0 compiles no program that uses floating
  point. The kernel's own sources use none and the assemblers knew
  `fxsave` and `fxrstor` since M59a, so an older kernel builds the new
  one.
- This replaces "no SSE ever" of ADR 0002 and "no floating point or SSE
  state exists to save" of ADR 0005; both stay valid for the kernel.
- The course gets no lesson for it: the course and the series for the
  advanced are complete, and the language manual specifies the feature.
