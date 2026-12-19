# M107 – The signed integers i8 and i16

The third round of roadmap 9 ([roadmap9.md](../roadmap9.md)): `i8` and
`i16` are signed integer types with everything `i32` has, in both
compilers byte for byte the same and known to the editors (ADR 0157).
No instruction and no emitter operation is new.

## Files

| File | Holds |
| --- | --- |
| `seed/src/lang/types.rs` | `IntKind::I8` and `I16` after `U32Be`: `bytes`, `signed`, `name`, `from_name`, `normalize`, `fits_literal`, `INT_TYPES` |
| `seed/src/lang/sema.rs` | the folding of floating point into `i8` and `i16` in `convert_const` |
| `seed/src/lang/codegen/x86.rs`, `a64.rs` | the sign-extending loads, the normalize and the bounds of the conversion from floating point |
| `seed/src/lang/small_ints_tests.rs`, `a64_tests.rs` | the tests of the round |
| `kernel/tamxl/types.tmxl` | `IK_I8` 9, `IK_I16` 10, `TY_ID_I8` 14, `TY_ID_I16` 15, `ik_type_id` and the `ik_*` procedures |
| `kernel/tamxl/check.tmxl` | the type names and the bases of named types through `ik_type_id` |
| `kernel/tamxl/float.tmxl` | `SF_IK_I8`, `SF_IK_I16` and their bounds in `sf_int_max` and `sf_to_int` |
| `kernel/tamxl/gen_x86.tmxl`, `gen_a64.tmxl` | the loads, the normalize and the conversion as in the seed |
| `kernel/tamxl/tests/` | `front_test` 26, `check_test` 6401–6438, `gen_test` 5201–5212, `gen_a64_test` 3056–3058, three snippets in `gen_snippets.tmxl` |
| `lib/tamxl/lexer.tmxl`, `kernel/tests/edit_test.tmxl` | `tl_is_type_name` knows `i8` (it took `i16` already) |
| `kernel/tests/lang/small_ints_test.tmxl` | the types from end to end |
| `editors/vscode/` | the grammar's type names and the hover texts of `i8` and `i16` |

## Kinds and type ids

The seed appends the two kinds to `IntKind`, so `INT_TYPES`, which
`plain()` indexes by kind, grows to ten entries. The compiler in TamXL
keeps the seed's order in its kinds, `IK_I8` 9 and `IK_I16` 10. Before
this round a kind was also the id of its type, and `TY_ID_BOOL` 9 to
`TY_ID_F64` 13 follow the eight kinds. The new types take the ids after
them:

| Kind | Id |
| --- | --- |
| `IK_U8` 1 … `IK_U32BE` 8 | the same number |
| `IK_I8` 9 | `TY_ID_I8` 14 |
| `IK_I16` 10 | `TY_ID_I16` 15 |

`ty_reset` interns them last, and `ik_type_id` maps a kind to its id
wherever a kind becomes a type: a type name in `ck_resolve_type`, the
base of a named type in `ck_collect_named` (`nm_kinds` holds the base's
id) and the host-order view of a big-endian type in `ty_view`.

## Checker

Nothing in the checker's rules is new; they read the kind. `ik_signed`
makes comparisons, division, remainder, `>>`, the tests of `for` and the
keys of a value `match` signed. `ik_fits_literal` takes 0 to 127 or
32767 and the sign-extended negative patterns, `ik_normalize` cuts and
sign-extends a folded value, and `sf_to_int` saturates a folded
conversion from floating point to the signed range. The index proof by
type (`ck_index_proven`) knows the largest value only of the unsigned
types, so an `i8` or `i16` index keeps its check. A record, union or
named type named `i8` or `i16` meets the check for built-in type names
through `ik_from_name`.

## Code

| | x86-64 | AArch64 |
| --- | --- | --- |
| load `i8` | `movsx rax, byte [m]` | `ldrsb x, [m]` |
| load `i16` | `movsx rax, word [m]` | `ldrsh x, [m]` |
| normalize | `movsx rax, al`, `movsx rax, ax` | `sxtb x, w`, `sxth x, w` |
| store | `mov [rcx], al`, `mov [rcx], ax` | `strb`, `strh` |
| from floating point | NaN 0, `jbe` below -128.0 (-32768.0), `jae` from 127.0 (32767.0), `cvttsd2si`, the normalize | `fcvtzs`, clamps to 127 and -128 (32767 and -32768), the normalize |

A local is read through its frame slot with the same loads
(`movsx rax, byte [rbp + d]`, on AArch64 the unscaled form or x16 beyond
±256 bytes). Conversions into floating point need nothing new: the
value is sign-extended in its word, so `cvtsi2sd` and `scvtf` take it as
an `i64`.

## Tests

- Seed: `small_ints_tests.rs` (type names and their refusals, literals,
  the index check of a negative index, the bytes of the loads and the
  normalize, wrapping, signed division, remainder and shifts, the
  conversions in every direction folded and at run time, places of every
  kind in a plain and a run program, coverage of a value `match`), and
  `a64_tests.rs` (`ldrsb`, `ldrsh`, `sxtb`, `sxth` and the clamp).
- Compiler in TamXL: `front_test` 26 (the names as type and value),
  `check_test` 6401–6438 with the seed's messages and lines, folded
  constants and initializers, `gen_test` 5201–5203 and `gen_a64_test`
  3056–3058 (the snippets `GC_SMALL_INTS_SRC`, `GC_SMALL_CONVERT_SRC`
  and `GC_SANDBOX_SMALL_INTS_SRC`, with a frame beyond 256 bytes and
  `mmio@` loads), and the runs 5211 and 5212.
- `kernel/tests/lang/small_ints_test.tmxl` runs with `tamxlc run`, in
  `arm-host-test`, in `dev-test` and in `cross-selfhost-test`.
- Code without the new types keeps its bytes: the listings of every
  program, course, series and host test file (plain, restricted and
  aarch64) and the images of the three manifests are the same with the
  new seed; the files that differ include a changed file. The programs
  of `tamxos-apps` check to the same bytes with the old and the new
  seed.
