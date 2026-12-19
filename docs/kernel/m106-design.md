# M106 – Ranges and case analysis

The second round of roadmap 9 ([roadmap9.md](../roadmap9.md)): `match`
takes integers and bools with values and ranges and proves that every
value is covered once, `..=` writes an inclusive range, and `for` gains
`..=`, a constant step `by s` and `reverse`, safe against overflow. Both
compilers give the same bytes; the editors know the new token (ADR 0156).

## Files

| File | Holds |
| --- | --- |
| `seed/src/lang/lexer.rs` | `..=` in `PUNCTS` before `..` |
| `seed/src/lang/ast.rs` | `CaseItem { lo, hi, inclusive }` in `MatchArm.items`, `StmtKind::For { inclusive, step, reverse }` |
| `seed/src/lang/parser.rs` | `case_item`, `binding_of`, `eat_word` for `by` and `reverse` |
| `seed/src/lang/sema.rs` | `check_value_match`, `case_value`, `value_key`, `value_keys`, `show_value`, `union_of_subject`, the step of `for`, `case_widths` |
| `seed/src/lang/codegen/mod.rs` | `gen_value_match`, the stepped and reverse `for`, the trait's `for_range_test`, `for_range_step`, `case_eq`, `case_range` |
| `seed/src/lang/codegen/x86.rs`, `a64.rs` | the four operations |
| `seed/src/lang/range_tests.rs`, `a64_tests.rs` | the tests of the round |
| `kernel/tamxl/token.tmxl`, `lexer.tmxl` | `P_RANGE_INCL` 41 |
| `kernel/tamxl/parser.tmxl` | `ps_eat_word`, `ps_case_item`, `ps_binding_item`, the new `ps_match_arm` |
| `kernel/tamxl/ast.tmxl` | `N_RANGE` 62, `FLAG_INCLUSIVE`, `FLAG_REVERSE` |
| `kernel/tamxl/check.tmxl` | `ck_value_match`, `ck_case_value`, `ck_value_key`, `ck_key_min`, `ck_key_max`, `ck_items_cover`, `ck_diag_value`, `ck_union_of_subject`, the step in `ck_stmt_for` |
| `kernel/tamxl/gen.tmxl`, `gen_emit.tmxl`, `gen_x86.tmxl`, `gen_a64.tmxl` | `gen_value_match`, `gen_stmt_range_for`, the four `ge_`, `gx_` and `ga_` operations; the symbol table of 32768 |
| `kernel/tamxl/source.tmxl` | the source buffer of 512 KiB per file, which `check_test.tmxl` outgrew at 256 KiB |
| `kernel/tamxl/tests/` | `front_test`, `check_test`, `gen_test`, `gen_a64_test`, the snippets in `gen_snippets.tmxl` |
| `lib/tamxl/lexer.tmxl`, `kernel/tests/edit_test.tmxl` | the editor's lexer copy with `..=` |
| `kernel/tests/lang/for_test.tmxl`, `match_test.tmxl` | the features from end to end |
| `editors/vscode/` | `..=` in the lexer and the grammar, `by` and `reverse` in a `for` header, two snippets |

## Tokens and nodes

`P_RANGE_INCL` is 41, after the compound assignments; `punct_lookup`
tries 31 to 41 first, so `..=` wins over `..` (3). The seed's `PUNCTS`
puts `..=` with the other three-byte marks.

| Node | Fields |
| --- | --- |
| `N_FOR` | `val` name id, `a` from, `b` to, `c` body head, `e` label, `cval` the step's node or 0, `flags` `FLAG_INCLUSIVE` (256) and `FLAG_REVERSE` (512); the checker puts the counter slot in `ref` and the limit slot in `d` |
| `N_CASE` | `a` the first item, chained by `next`, `b` body head, `cval` the bound name id with `FLAG_BINDS`; `val` stays 0 |
| `N_RANGE` (62) | `a` lo, `b` hi, `flags` `FLAG_INCLUSIVE` for `..=`; the checker puts the width into `cval`, 0 for every value of the type |

An item is any expression; a single item `Name(name)` becomes the
`N_NAME` of `Name` with the binding in `cval`, as the seed turns it into
`CaseItem { lo: Name }` with `bind`. The `N_CALL` it came from stays
unused in the arena. Before M106 the first case name stood in `val` and
the others in `a`; union matches now read every name from `a`.

## Checker

`match` checks its subject as an expression first. An integer or `bool`
type (through a name and without the label) goes to the value match;
anything else to the union match, whose message for a wrong subject now
reads "match needs a union, an integer, a bool or a pointer to a union,
found T" (`is` keeps its own).

The value match:

1. A field, index or dereference subject passes `check_access`; a secret
   subject is "secret values cannot steer control flow".
2. The hidden slot `match.N` is declared, as for a union.
3. Per arm in order: a binding is "a binding needs a union case"; every
   item and both ends of a range are checked as values with the subject's
   type as hint, compatible with it, and folded ("expected a
   compile-time constant"). A range whose first key lies above its last,
   or on it for `..`, is "empty range 5 .. 5". The width of a range is
   `top − lo + 1` in 64 bits, 0 when the range holds every value. Then
   the arm's body.
4. Keys order the values: a signed value's key is the value with bit 63
   flipped, every other value is its own key. Over all pairs of items in
   source order the larger first key of two that overlap is a duplicate;
   the smallest is reported at the arm of the second item that holds it.
5. The smallest missing key is the type's first key or the key after an
   item's last one, when no item holds it. Without `else` a missing value
   is "match does not cover 7"; with `else` and none missing it is "else
   is unreachable: every value is covered"; else the `else` block.

Both compilers walk the items in the same order; the seed keeps them in
a vector, the compiler in TamXL walks the arms again (`ck_items_cover`),
so it needs no table.

`for` checks a step after the range: a value with the counter's type as
hint, compatible with it, folded, not 0 and not negative for a signed
counter ("for step must be a constant above 0"). For the index proofs a
counter of `..= c` gets the bound `c + 1` unless `c` is the largest
`u64`.

## Lowering

The value match:

```
gen_expr(subject); store_frame(hidden)
per arm:  load_frame(hidden)
          per item: case_eq(v, body) | case_range(lo, width, body) | jump(body) for the whole range
          jump(next); body: block; jump(end); next:
else block; end:
```

The stepped or reverse `for` (without `..=`, `by` and `reverse` the old
sequence stays):

```
gen_expr(from) → low; gen_expr(to) → high      -- low/high: counter/limit, reverse limit/counter
for_range_test(low, high, signed, inclusive, end)
top: body; next: for_range_step(counter, limit, step, reverse, end); jump(top); end:
```

| Operation | x86-64 | AArch64 |
| --- | --- | --- |
| `case_eq` | `cmp rax, imm32` sign-extended, else `mov rcx, imm64; cmp rax, rcx`; `je` | `cmp x0, #imm12` or through x17; `b.eq` |
| `case_range` | `mov rcx, rax`, `sub rcx, lo` (rdx above 32 bits), `cmp rcx, width` (rdx above 31 bits), `jb` | `x16 = x0 − lo` (x0 itself for 0), `cmp` with x17 above 12 bits, `b.lo` |
| `for_range_test` | `mov rax, [low]; cmp rax, [high]`, `jge`/`jae` or `jg`/`ja`, then `dec qword [high]` for `..` | `ldr x0`, `ldr x1`, `cmp`, `b.ge`/`b.hs` or `b.gt`/`b.hi`, then `sub x1, x1, #1; str x1` for `..` |
| `for_range_step` | `mov rax, [bound]; sub rax, [counter]` (down the other way round), `cmp rax, step` (rcx above 31 bits), `jb end`, `add`/`sub qword [counter], step` | `ldr x0, ldr x1`, `sub x1`, `cmp x1, step`, `b.lo end`, `add`/`sub x0`, `str x0` |

A frame slot beyond ±256 bytes goes through x16 on AArch64 as
everywhere; `for_range_test` and `for_range_step` compute it again for
the store. Every operation starts from the plain shape (ADR 0145).

## Tests

- Seed: `range_tests.rs` (the token, the syntax and its errors, every
  refusal of the checker, programs on the host: `u8 ..= 255`, steps that
  miss the end, `u64` near the top with steps above 32 bits, `reverse`
  down to 0, the extremes of `i64`, `continue` and `break` in every form,
  value matches of every width, constants beyond 32 bits, named types,
  big-endian fields, the subject once, a run program's one check), and
  `a64_tests.rs` (the AArch64 sequences).
- Compiler in TamXL: `front_test` 3 (the 41 marks), 20, 22 (the item
  list), `check_test` 3241–3244, 3362–3365, 3394, 3395, 6201–6214 and
  6301–6348 with the seed's messages and lines, `gen_test` 5101–5112
  and `gen_a64_test` 3053–3055.
- Snippets in `gen_snippets.tmxl`: `GC_FOR_RANGE_SRC` (every form of
  `for`, steps above 32 bits, a frame beyond 256 bytes, index proofs),
  `GC_VALUE_MATCH_SRC` (every width, immediates around 12 and 32 bits,
  `i64` extremes, `bool`, a named type, a big-endian field, a whole
  range) and `GC_SANDBOX_MATCH_SRC`; the bytes come from the scratch tool
  of M105.
- `kernel/tests/lang/for_test.tmxl` and `match_test.tmxl` run with
  `tamxlc run`, in `arm-host-test`, in `dev-test` and in
  `cross-selfhost-test`.
- Code without the new forms keeps its bytes: the listings of every
  program, course, series and host test file (plain, restricted and
  aarch64) and the images of the three manifests are the same with the
  new seed; the files that differ include a changed file. The programs of
  `tamxos-apps` check to the same bytes with the old and the new seed.
