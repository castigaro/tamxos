# M9 design – tagged unions, match, and normalized local loads

M9 adds `union`, `match` and `is` to the seed and the port (ADR 0014) and
closes the last narrow-local gap: loads of narrow locals extend to 64
bits like loads from memory. The seed and the port must keep producing
the same image for the same sources; everything that changes generated
code changes in both compilers in the same way, with the instruction
sequences fixed here.

## Syntax

- New keywords: `union` (34), `match` (35), `case` (36), `is` (37); the
  port numbers them after `secret` in `token.tmxl` and `kw_text`.
- Declaration, at top level like a record:

  ```
  union Shape
      Circle : u64
      Rect   : @Pair
      Empty
  end
  ```

  Case names are identifiers, unique within the union; a case has an
  optional `: Type`. Seed AST: `UnionDecl { name, cases: Vec<(String,
  Option<TypeExpr>)>, line, file }` in `Program.unions`; port: `N_UNION`
  (`val` name id, `a` first `N_CASE_DECL`) with `N_CASE_DECL` (`val` name
  id, `a` payload type node or 0), appended to a new `prog_unions` list.
- Literal: `Name.Case(expr)` or `Name.Case` where `Name` resolves to a
  union. The parser produces it in `parse_postfix`: a `Field` whose base
  is a `Name` is turned into a union literal only by the checker (the
  parser cannot know), so the AST stays `Field(Name, case)` and
  `Call(Field(Name, case), [expr])`; the checker recognizes a base name
  that denotes a union and is not shadowed by a local, parameter or
  static. (Port: the same, on `N_FIELD` / `N_CALL`.)
- `match`:

  ```
  match shape
  case Circle(r) then
      ...
  case Rect(p) then
      ...
  case Empty then
      ...
  else
      ...
  end
  ```

  Grammar: `match` expr NEWLINE { `case` Ident [ `(` Ident `)` ] `then`
  block } [ `else` block ] `end`; at least one `case`. Seed AST:
  `StmtKind::Match { subject: Expr, arms: Vec<MatchArm>, otherwise:
  Option<Vec<Stmt>> }` with `MatchArm { case: String, bind: Option<String>,
  body: Vec<Stmt>, line: u32 }`; port: `N_MATCH` (`a` subject, `b` first
  `N_CASE`, `c` else body head, `flags` `FLAG_HAS_ELSE`) and `N_CASE`
  (`val` case name id, `cval` bound name id or 0, `b` body head, `flags`
  bit 8 when a binding was written).
- `is`: `expr is Case` parses at the cast level (`parse_cast`: after a
  unary operand, `as Type` or `is Ident`, repeatable like `as`); seed
  `ExprKind::Is(Box<Expr>, String)`, port `N_IS` (`a` expr, `val` case
  name id).

## Types and layout

- Seed: `Type::Union(usize)` indexing `Checked.unions: Vec<UnionLayout {
  name, cases: Vec<(String, Option<Type>)>, size }>`; port: `TY_UNION`
  with `rec` = the union index into a `un_*` table in `types.tmxl` (`un_add`,
  `un_count`, `un_name`, `un_case_count`, `un_case_name(i, k)`,
  `un_case_ty(i, k)` (0 for none), `un_size`).
- `is_value` is false for unions; `size` is 8 or 16 as the ADR says;
  payload types must be value types ("union payloads must be value
  types; use a pointer"). Union names share the type namespace with
  records and the built-in types ("type 'x' is already defined").
- A union is laid out before use like a record; it cannot contain itself
  (payloads are values, so this cannot happen; no cycle check needed).

## Checker rules (texts verbatim)

- Literal: `Name.Case` / `Name.Case(e)` with `Name` a union: the case must
  exist ("union 'Shape' has no case 'Square'"); a payload must be given
  exactly when the case has one ("case 'Circle' takes a payload" / "case
  'Empty' takes no payload"); the payload is checked with the case's
  type as the expected type and must be compatible. The literal has type
  `Union(i)` and is only allowed as the right side of `<-` whose target
  is a place of that union type ("a union value can only be assigned to
  a place of its type"); the `Assign` rule that rejects non-value types
  makes an exception for a union literal on the right and a union place
  on the left. Binding (`=`/`var`) a union literal is an error with the
  same text. A union literal is never a constant.
- `match`: the subject must be a place of union type or a value of type
  `@Union`/`frame@Union` ("match needs a union or a pointer to one, found
  T"); `phys@` is rejected like other dereferences. Each arm's case must
  exist ("union 'Shape' has no case 'Square'"), appear once ("case
  'Circle' is matched twice"), and bind only when the case has a payload
  ("case 'Empty' has no payload to bind"). Without `else` every case
  must appear ("match does not cover case 'Rect'", naming the first
  missing case in declaration order); with `else` and all cases covered
  the `else` is an error ("else is unreachable: every case is covered").
  The bound name is an immutable local of the payload type, declared in
  the arm's block scope (`declare_local` as for `for` counters, so it
  gets a slot); the checker records `bind_slots` for the arm (seed:
  `arm_slots: HashMap<ExprId(arm line-keyed id), usize>` keyed by a fresh
  id per arm; port: `ref` on `N_CASE` = slot). The hidden local that
  holds the subject's address is declared as `match.N` (N = the
  statement's node id) of type `u64`, slot recorded on the `Match`
  statement (seed `match_slots`, port `ref` on `N_MATCH`).
- `is`: the operand must be a union place or pointer (same text as
  `match` with "is needs ..."); the case must exist; type `bool`; not a
  constant.
- Field access `u.Case` outside a literal position (not the base of a
  `<-` right side or a call) is an error ("payloads are read with
  match").

## Code generator (both compilers, exact sequences)

- Union literal assignment `place <- U.Case(e)`:
  1. `gen_addr(place)`; `push rax`.
  2. With payload: `gen_expr(e)`; `pop rcx`; `mov [rcx+8], rax`.
     Without: `pop rcx`.
  3. `mov qword [rcx], imm32` with the case index (sign-extended form
     `48 C7 01 xx xx xx xx`).
- `match`: 
  1. Subject: a place → `gen_addr`; a pointer → `gen_expr`. Then `mov
     [rbp-S], rax` into the hidden slot S.
  2. For each arm in source order: label `next`; `mov rax, [rbp-S]`;
     `cmp qword [rax], imm32 tag`; `jne next`; if bound: `mov rax,
     [rax+8]`; `mov [rbp-B], rax` (slot B of the binding); body; `jmp
     end`; bind `next`.
  3. `else` body if present; bind `end`. (A `match` without `else` has
     no fall-through code after the last arm's `jne` other than `end`.)
- `is`: subject as in `match` into `rax`; `cmp qword [rax], imm32 tag`;
  `sete al`; `movzx eax, al`.
- Normalized local loads: in `gen_expr` for `NameRef::Local(i)` the load
  uses the local's type: `u8`/`bool` → `movzx eax, byte [rbp-x]`; `u16` →
  `movzx eax, word [rbp-x]`; `u32` → `mov eax, dword [rbp-x]`; `i32` →
  `movsxd rax, dword [rbp-x]`; everything else (64-bit, pointers,
  `str`, proc values) → `mov rax, [rbp-x]`. The seed's `load()` helper
  with `Mem::at_disp(RBP, off)` and the local's plain type gives exactly
  these forms; big-endian locals do not exist. Parameters stay 64-bit
  loads (they are normalized by the caller). The M8 full-width store for
  `<-` to locals stays.

## Tests

- Seed: parser tests for the declaration, literal, `match` and `is`;
  sema tests for every rule above (accepted and rejected with the verbatim
  texts), including exhaustiveness with and without `else`, the
  unreachable `else`, the literal placement rule, bindings, `is`; host
  tests that run a program with a union in a static and in a local
  (through `&`), a `match` with bindings and `else`, `is`, and the
  narrow-local case `var x: i32 = 5; p = &x; p^ <- -1; return (x == -1)
  as u64` giving 1.
- Port: `front_test.tmxl` for the keywords and the syntax, `check_test.tmxl`
  mirroring the sema cases, `gen_test.tmxl` with the expected bytes of
  snippets for each new construct regenerated from the seed, execution
  tests for the same programs, and the differential check over the
  kernel and all tests.
- Manual: `lexical.md` (keywords), `grammar.md`, `types.md` (unions),
  `declarations.md` (`union`), `statements.md` (`match`),
  `expressions.md` (literals, `is`), `checker.md` (rules and texts),
  `codegen.md` (layout, sequences, normalized local loads; the known
  issue is closed), `overview.md` (index, Deferred); German pages follow.

## Call sites (after both compilers accept unions)

Three in the compiler written in TamXL, chosen for being small and
self-contained, converted so that the kernel image built by the seed and
by the port stays identical: the checker's constant values (`int` with
type and value / `str` blob), the static initializer kinds (`zero`,
`bytes(ref)`, `blob(index)`, `proc(index)`, `handler_table`,
`kernel_end`), and the scp session state. Each conversion replaces a
kind field plus payload fields by a union and the `if` chains by `match`;
the tests must keep passing and the self-host comparison must hold.
