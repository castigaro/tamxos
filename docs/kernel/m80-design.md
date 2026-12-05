# M80 – Floating point (0.74.0)

`f64` and `f32` for programs, both compilers alike, the kernel saving each
program's state, and `lib/math.tmxl`: the decision is ADR 0111; this page
is how it is built. The language is specified in the manual
([types.md](../language/types.md#floating-point),
[lexical.md](../language/lexical.md#floating-point-literals),
[expressions.md](../language/expressions.md#conversions-with-as),
[intrinsics.md](../language/intrinsics.md#float),
[codegen.md](../language/codegen.md#floating-point)).

## The seed

- `seed/src/lang/types.rs`: `FloatKind` (`F32`, `F64`), `Type::Float`,
  and `Base` (an `IntKind` or a `FloatKind`) for `Type::Named`;
  `float_kind`, `is_float`, `is_number`.
- `seed/src/lang/float.rs`: `literal` gives a `FloatLit` with both
  formats (`None` where it rounds to infinity). Decimal text goes through
  Rust's own `parse::<f64>` and `parse::<f32>`, which round correctly and
  straight into each format; hexadecimal text through `round_bits`, which
  rounds a 64-bit significand with a sticky bit to nearest-even, once,
  subnormals included.
- `seed/src/lang/lexer.rs`: `float_end` finds a literal (a point needs a
  digit after it, so `0 .. n` stays a range, an exponent a digit, a `0x`
  literal a point or `p`);
  `Tok::Float` carries the `FloatLit`, `ExprKind::Float` the same.
- `seed/src/lang/sema.rs`: literals take the expected floating-point type,
  integer literals in a floating-point context convert; `check_binary`,
  the unary minus, `as` and `check_float_call` know both formats; every
  constant folds with the processor's IEEE operations (`fold_float`,
  `convert_const`), so NaN results are those of SSE; `check_kernel`
  (`no_float`) is the manifest build's check.
- `seed/src/lang/codegen.rs`: `float_binary`, `float_neg`,
  `float_convert` and `gen_float` emit the sequences of codegen.md.
- `seed/src/x86`: the operand `Operand::Xmm` and 22 SSE and SSE2
  mnemonics (`movq`, `movd`, `addsd` … `sqrtss`, `ucomisd`, `ucomiss`, the
  six conversions, `ldmxcsr`, `stmxcsr`), also in the assembler
  (`xmm0` … `xmm15`).
- `seed/src/host.rs`: `run` saves the host's FPU state with `fxsave`
  around the program and restores it, since a program may change MXCSR
  and the Windows ABI keeps `xmm6` to `xmm15`.

## The compiler in TamXL

The same steps, byte for byte:

- `kernel/tamxl/float.tmxl`, without statics and in `any`: `fl_literal`
  converts a literal's text exactly (decimal through big integers of
  32-bit limbs, D × 10^E with long division and round-half-even, digits
  past the 800th only as a sticky bit; hexadecimal like the seed), and
  `sf_add`, `sf_sub`, `sf_mul`, `sf_div`, `sf_sqrt`, `sf_lt`, `sf_le`,
  `sf_eq`, `sf_from_int`, `sf_to_int`, `sf_convert` compute IEEE results
  in integers, with the NaN rules of SSE (the first NaN operand quieted,
  the default NaN for invalid operations).
- `types.tmxl`: `TY_FLOAT` 12 with the float kind in `int_kind`
  (`FK_F32` 1, `FK_F64` 2, the numbers of `FL_F32`, `FL_F64`), the ids
  `TY_ID_F32` 12 and `TY_ID_F64` 13; a named type keeps its base type's
  id in `nm_kinds`.
- `lexer.tmxl`: `lex_float_end`, `lex_float` (the cleaned text in the
  string arena, then 16 bytes: the `f64` bits and the `f32` bits with two
  overflow flags), `TOK_FLOAT` 10; `parser.tmxl`: `ps_float` makes
  `N_FLOAT` 18 (`val` the `f64` bits, `d` the `f32` bits, `e` the flags).
- `check.tmxl`: `ck_expr_float`, the cases of `ck_expr_int`,
  `ck_expr_unary`, `ck_expr_cast`, `ck_check_binary`, `ck_fold_float`,
  `ck_convert_const`, `ck_check_float_call` (`INTR_FSQRT` 26 to
  `INTR_FSET_ROUNDING` 35); `check_no_float`, set by `build.tmxl` around
  the kernel's check.
- `gen.tmxl`: `gen_float_binary`, `gen_float_neg`, `gen_float_convert`,
  `gen_float`; `x86.tmxl` and `asm.tmxl`: `OP_XMM`, `MN_MOVQ` 122 to
  `MN_STMXCSR` 143, `ASM_O_XMM`.

Both checkers fold constants, so every fold site of either needs a
floating-point branch, or the two compilers give different bytes.
Outside the compilers, the editor's lexer copy `lib/tamxl/lexer.tmxl`
has `TL_FLOAT`, and the VS Code extension colours the literals and
`float.*`.

## The kernel

- `kernel/arch/x86/fpu.tmxl`: `fpu_enable` clears CR0.EM and TS, sets MP, sets
  CR4.OSFXSR and OSXMMEXCPT and clears EFER.FFXSR; kmain calls it before
  `smp_init`, whose trampoline gives the cores the same CR0 and CR4
  (`smp_cr4() & 0x6B0`). `fpu_fresh` (since M85d `arch_fpu_fresh`) writes the fresh state (all zero but
  FCW 0x37F and MXCSR 0x1F80: exceptions masked, rounding to nearest);
  `fpu_load` (since M85d `arch_fpu_load`), `fpu_save` (since M85d `arch_fpu_save`) and their core forms are `fxrstor` and `fxsave`.
- `Process.fpu` (appended) points at the entry's area in a table of
  `slots × 512` bytes from `smp_room` (`proc_fpu_setup`); a program's
  start and a thread's start write the fresh state.
- `proc_poll` loads the area right before `proc_enter` (since M85c `arch_enter`) and saves it right
  after; `core_run` does the same around `core_enter` (since M85c `arch_core_enter`). Every way back of a
  program lands behind those calls, and no kernel code between them
  touches SSE: the kernel build refuses floating point, interrupt entries
  are kernel code, and the asm procedures use no SSE. A service of the
  first core that returns with `ret` stays inside that span.
- A guest's slice loads the guest's own state (`vmx_guest_load`); the
  program that ran on that core before has saved its state already.
- `run` and `test` load the fresh state before the program
  (`run_fpu_reset` → `fpu_reset` (since M85d `arch_fpu_reset`)), so they inherit no rounding mode.
- Host tests pass no area (`Process.fpu` 0) and switch nothing, except
  `proc_test`, which gives its entries areas and checks that two programs
  keep their rounding modes across yields.

## lib/math.tmxl

The library of programs, embedded in the kernel like `lib/thread.tmxl`
and served to `use "/lib/math.tmxl"`: constants, classification,
rounding and remainders, roots, powers, logarithms, the trigonometric and
hyperbolic functions, `fma` and the text conversions, for `f64` and with
`_f` for `f32` ([docs/guide/programs.md](../guide/programs.md)).

## Tests

- Seed: `seed/src/lang/float.rs` (literals, rounding), `float_tests.rs`
  (arithmetic against the processor, comparisons, conversions with
  saturation, folding, named types, statics, MXCSR, every error, the
  kernel's refusal), `x86/tests.rs` and `asm/tests.rs`.
- Compiler in TamXL: `float_test.tmxl` and `float2_test.tmxl` (the soft
  float and the literals against vectors from the hardware),
  `gen_test.tmxl` (the seed's bytes of six snippets and generated code
  that checks itself), `check_test.tmxl`, `front_test.tmxl`,
  `x86_test.tmxl`, `asm_test.tmxl`; `selfhost-test` compares only the
  kernel, which has no floating point, so the bytes of floating-point
  code rest on `gen_test`. When the code generator changes, its bytes
  are regenerated with a scratch tool over the seed library.
- Kernel: `proc_test` (the areas), `edit_test` (the editor's lexer),
  `math_test` (the library).
- Live: `threads-test` runs `programs/floats.tmxl` (sixteen threads add
  series under the four rounding modes on every core, yielding, and
  compare with the sums of one thread), `guest-test` runs it beside a
  Linux guest.
