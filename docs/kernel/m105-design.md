# M105 – Compound assignment and labelled loops

The first round of roadmap 9 ([roadmap9.md](../roadmap9.md)): `+=` and
its nine siblings change a place in one statement that evaluates the
place once, and a label before `while`, `loop` or `for` lets `break` and
`continue` name the loop they leave. Both compilers give the same bytes;
the editors know the new tokens (ADR 0155).

## Files

| File | Holds |
| --- | --- |
| `seed/src/lang/lexer.rs` | `PUNCTS` with `<<=`, `>>=`, `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `\|=` before their prefixes; `xor=` from the word `xor` |
| `seed/src/lang/ast.rs` | `StmtKind::Assign { op: Option<BinOp> }`, `label` on `While`, `Loop` and `For`, `Break(Option<String>)`, `Continue(Option<String>)` |
| `seed/src/lang/parser.rs` | the label before a loop, the label after `break` and `continue` (`loop_target`), `compound_op` |
| `seed/src/lang/sema.rs` | `check_compound`, `binary_rule` (the operand rules of `check_binary`, shared), `fold_binary`, `loop_labels`, `check_loop_label`, `enter_loop`, `leave_loop` |
| `seed/src/lang/codegen/mod.rs` | `gen_compound`, the label in `loops`, `loop_target` |
| `seed/src/lang/assign_tests.rs`, `sandbox_tests.rs` | the tests of the round |
| `kernel/tamxl/token.tmxl` | `P_SHL_ASSIGN` 31 to `P_XOR_ASSIGN` 40, `P_FIRST_COMPOUND`, `punct_lookup` |
| `kernel/tamxl/lexer.tmxl` | `xor=` |
| `kernel/tamxl/parser.tmxl` | `ps_compound_op`, `ps_stmt_labelled`, labels after `break` and `continue` |
| `kernel/tamxl/ast.tmxl` | the meaning of `val` on `N_ASSIGN` and of `e` on the loops, `N_BREAK` and `N_CONTINUE` |
| `kernel/tamxl/check.tmxl` | `ck_stmt_compound`, `ck_binary_rule`, `ck_loop_label`, `ck_check_loop_label`, `ck_find_loop_label`, `ck_enter_loop` |
| `kernel/tamxl/gen.tmxl` | `gen_compound`, `g_loop_label`, `gen_loop_target` |
| `kernel/tamxl/tests/` | `front_test`, `check_test`, `gen_test`, `gen_a64_test`, the snippets in `gen_snippets.tmxl` |
| `lib/tamxl/lexer.tmxl`, `programs/edit/view.tmxl` | the editor's lexer copy with the new tokens; `xor=` coloured as a keyword |
| `kernel/tests/edit_test.tmxl`, `kernel/tests/lang/assign_test.tmxl` | the lexer copy against the compiler's lexer; the feature from end to end |
| `editors/vscode/lib/lexer.js`, `syntaxes/tamxl.tmLanguage.json` | the tokens; scopes for the compound operators, labels and `break name` |

## Tokens

| Number | Text | Number | Text |
| --- | --- | --- | --- |
| 31 `P_SHL_ASSIGN` | `<<=` | 36 `P_DIV_ASSIGN` | `/=` |
| 32 `P_SHR_ASSIGN` | `>>=` | 37 `P_REM_ASSIGN` | `%=` |
| 33 `P_ADD_ASSIGN` | `+=` | 38 `P_AND_ASSIGN` | `&=` |
| 34 `P_SUB_ASSIGN` | `-=` | 39 `P_OR_ASSIGN` | `\|=` |
| 35 `P_MUL_ASSIGN` | `*=` | 40 `P_XOR_ASSIGN` | `xor=` |

The numbers 1 to 30 keep their meaning; `punct_lookup` tries 31 to 40
first and then 1 to 30, which is the seed's longest match, since every
new mark is longer than the one it starts with. `xor=` never comes from
`punct_lookup`: the lexer turns the keyword `xor` into `P_XOR_ASSIGN`
when `=` follows directly and no second `=`. The seed's `PUNCTS` keeps
its order of attempts and puts the three-byte marks first. Before M105,
`a<<=b` lexed as `<<` and `=` (an error later); now it is one token,
which changed the lexer test of `front_test`.

## Nodes

`N_ASSIGN` holds the `BIN_*` of the operator in `val`, 0 for `<-`.
`N_WHILE`, `N_LOOP`, `N_FOR`, `N_BREAK` and `N_CONTINUE` hold the name id
of a label in `e`, 0 without one. The parser allocates no node for a
label; `ps_stmt_labelled` parses the loop and writes `e` afterwards.

## Checker

`t op= e`:

1. A name target is marked like the target of `<-` (`guest_skip`,
   `FLAG_GUEST_SKIP`).
2. The target is checked as an expression and must be a mutable place
   (`require_mutable_lvalue`); a record, array or union is "records and
   arrays cannot be assigned as a whole"; its space passes
   `check_access`.
3. The value is checked with the target's type as hint, or without one
   for `<<=` and `>>=`.
4. `binary_rule(op, target type, value type)` applies the operand rules
   of `t op e` at the statement's line and gives the result type.
5. `require_storable(target type, result)` stores the result; a secret
   result into a plain place counts as a secret store.

The messages are those of `<-` and of the binary operator; no message is
new. Labels: one entry per loop depth, the label's name or none (seed
`loop_labels`, TamXL `ck_loop_label` with 64 entries – the generator
refuses deeper nesting anyway). A loop's label is checked before its
condition or range: "loop label 'x' is already used by an enclosing
loop". `break x` and `continue x` look the label up from the inside out:
"unknown loop label 'x'". The loop they leave has the index `target`;
the innermost held lock or entered domain is left when it was taken at a
depth above `target`, which keeps the old rule for an unlabelled `break`
(taken at the current depth) and gives its messages.

## Lowering

`gen_compound`, with the emitters' existing operations:

```
gen_addr(t)
check_addr(width of t's storage type)   -- not for a local or static by name
push
load(space, storage type)               -- a local: load_frame(slot, its type)
push
gen_expr(e)
pop_left
binary(op, signed) + normalize(t's type) -- or float_binary(op, kind)
pop_second
store(space, storage type)              -- a local: the whole 64-bit slot
```

A big-endian field swaps on the load and on the store, a `mmio@` place is
loaded and stored once each, a `port@` place takes one `in` and one
`out`. The loop stack of the lowering carries each loop's label (seed
`loops`, TamXL `g_loop_label`); `break` and `continue` jump to the
labels of the innermost loop or of the enclosing one with that name.

## Tests

- Seed: `assign_tests.rs` (tokens, syntax, every refusal, programs on
  the host with wrap on `u8`, signed division, shifts by a `u8`, `f32`
  and `f64`, big-endian fields, `a[f()] += 1` calling `f` once, labels
  from `for`, `while` and `loop`), and in `sandbox_tests.rs` one address
  check for `q^ += 5` and none for a local or static by name.
- Compiler in TamXL: `front_test` 3 (40 marks, longest match, `xor=`) and
  25 (nodes, labels, parser errors), `check_test` 6001–6022 and
  6101–6111 with the seed's messages and lines, `gen_test` 5001–5013 and
  `gen_a64_test` 3048–3052.
- Snippets in `gen_snippets.tmxl`: `GC_COMPOUND_SRC` (every operator and
  width, statics, fields, elements, a named type), `GC_COMPOUND_FLOAT_SRC`,
  `GC_COMPOUND_PLACES_SRC` (big-endian, `mmio@`, `secret`),
  `GC_COMPOUND_PORTS_SRC` (x86 only, since aarch64 has no `port@`),
  `GC_LABELS_SRC` and `GC_SANDBOX_COMPOUND_SRC`. Their x86 bytes and meta
  hashes came from a scratch tool over the seed library, which prints
  the blob with runs of zero bytes as `z` and their count and hashes the
  layout as `gt_meta_hash` does; the AArch64 ones are what
  `dump_gen_snippets` writes. The scratch tool is not in the repository.
- `kernel/tests/lang/assign_test.tmxl`: every operator, the widths,
  signed operators, floating point, places behind pointers, an index with
  a call, big-endian fields, and every form of labelled `break` and
  `continue`, without any kernel file; it runs with `tamxlc run`, in
  `arm-host-test`, in `dev-test` and in `cross-selfhost-test`.
- `edit_test` 1: the lexer copy gives the compiler's tokens for the new
  marks. VS Code: `grammar.test.js` and `parser.test.js`.
- Code without the feature keeps its bytes: the listings of every
  program, course, series and host test file (plain, restricted and
  aarch64) and the kernel images of the three manifests are the same with
  the new seed.
