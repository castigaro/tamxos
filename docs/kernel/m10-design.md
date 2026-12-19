# M10 design – index types, multi-case arms and the is-binding

M10 adds `type Name = IntType`, `case A, B then` and `if u is Case(x)
then` to the seed and the port (ADR 0015), converts the compiler's
indices to named types, and records what the checker found. The seed
and the port must keep producing the same image; the instruction
sequences for the new forms are fixed here.

## Syntax

- New keyword `type` (38 in the port's `token.tmxl`).
- Declaration, top level: `type BlobIndex = u64`. The right side must be
  an integer type name (`u8`..`u64`, `i32`, `i64`; not `bool`, not a
  big-endian storage type, not another named type: "a named type needs
  an integer base type"). Seed AST: `TypeDecl { name, base: TypeExpr,
  line, file }` in `Program.types`; port: `N_TYPE_DECL` (`val` name id,
  `a` base type node) in a new `prog_types` list.
- Multi-case arm: `case A, B then` – the parser collects a list of case
  names; a binding `(x)` after the list is a parse error ("a binding
  needs a single case"). Seed: `MatchArm.cases: Vec<String>` replaces
  `case`; port: `N_CASE` gets the extra names as a list of `N_NAME`
  nodes in `a` (first extra), `val` stays the first case. Since M106
  every item, the first included, is in `a`
  ([m106-design.md](m106-design.md#tokens-and-nodes)).
- Is-binding: in `parse_cast`, `is Ident` may be followed by `( Ident )`;
  seed `ExprKind::IsBind(Box<Expr>, String, String)`, port `N_IS` with
  `cval` = bound name id and `flags` bit 8 (`FLAG_BINDS`) set.

## Types

- Seed: `Type::Named(usize)` indexing `Checked.named: Vec<(String,
  IntKind)>`; `int_kind()` returns the base kind, `is_int` true,
  `width`/`size`/`normalize`-related helpers use the base kind, `display`
  prints the name, equality structural (so `Named(i) != Int(k)` and
  `Named(i) != Named(j)`). `Secret(Named(i))` is allowed. Port: `TY_NAMED`
  with `rec` = index into a `nm_*` table (`nm_add`, `nm_name`,
  `nm_kind`) and `ty_int_kind` looking through it.
- Named type names share the type namespace ("type 'X' is already
  defined"), are collected before records and unions, and may be used
  anywhere an integer type may: fields, statics (initializers like the
  base kind), parameters, results, constants, array lengths (a constant
  of a named type is still an integer constant), payloads, `secret`.

## Checker rules (texts verbatim)

- Compatibility: `compatible(want, got)` is exact for named types; a
  plain integer value of the base kind is not accepted for a named type
  and vice versa ("expected BlobIndex, found u64" and the reverse).
  Literals take the expected type when it is a named type
  (`fits_literal` with the base kind, the message names the base kind as
  today). Binary operators require both operands to have the same type
  as before, so a named type mixes only with itself and with literals;
  the result keeps the named type; comparisons give `bool`.
- `as` converts between a named type and any integer type (both
  directions), with the usual normalization of the base kind; `trust`
  likewise. Folding over named values keeps the named type.
- Indexing: an index of a named type is an integer and is accepted.
  Shifts: the amount may be any integer type as before.
- `secret`: a `secret BlobIndex` behaves like a `secret u64` for the
  secret rules and like a `BlobIndex` for compatibility.
- Multi-case arms: every listed case must exist and may appear once in
  the whole `match` (the existing texts); a binding on a multi-case arm
  is rejected by the parser; exhaustiveness counts every listed case.
- Is-binding: `u is Case(x)` is only allowed as the entire condition of
  `if` or `elif` ("a binding on is is only allowed as the condition of
  if or elif", reported at the `is` line, for any other position: `while`,
  nested inside `and`/`not`, a `=` binding, an argument); the case must
  have a payload ("case 'Empty' has no payload to bind"); `x` is an
  immutable local of the payload type declared in a scope that spans
  the arm's block only (slot recorded on the `IsBind` node: seed
  `is_slots` keyed by the expression id, port `ref`).

## Code generator (both compilers)

- Named types: invisible; every match on a type uses the base kind
  (`plain()`/`ty_plain` extended to strip the name as well as `secret`:
  define `plain()` so that it returns the base integer type for
  `Named`, and `Secret(Named(k))` → base kind). The image of a program is
  unchanged by named types.
- Multi-case arm with cases `A, B, ...` (two or more):
  `mov rax, [rbp-S]`; for each case in arm order: `cmp qword [rax],
  imm32 tag`; `je body`; after the last: `jmp next`; `body:`; the arm's
  statements; `jmp end`; `next:`. (A single-case arm keeps the M9
  sequence exactly, so existing bytes do not change.) `je`/`jmp` use the
  32-bit forms like every other jump.
- Is-binding as an `if`/`elif` condition: subject address into `rax`
  (place → `gen_addr`, pointer → `gen_expr`); `cmp qword [rax], imm32
  tag`; `jne next`; `mov rax, [rax+8]`; `mov [rbp-B], rax`; the body;
  `jmp end`; `next:` – the `test eax, eax; je next` of a plain condition
  is not emitted for the binding form.

## Tests

- Seed: parser tests for the three forms and the parse errors; sema
  tests for every rule (named types kept apart, literals adapting,
  `as` both ways, `secret` over named, the binding-position errors, the
  multi-case rules); host tests running programs with named types
  (compute, compare, convert) whose blob is identical to the program
  with the names replaced by the base type, a `match` with multi-case
  arms, and `if u is Case(x)` in `if` and `elif`; `cargo test` and the
  kernel build.
- Port: `front_test.tmxl`, `check_test.tmxl`, `gen_test.tmxl` (bytes from the
  seed), execution tests, the differential check over the kernel and
  all tests.
- Manual: `lexical.md` (keyword), `grammar.md`, `types.md` (named
  types), `declarations.md` (`type`), `statements.md` (multi-case arms,
  the is-binding in `if`), `expressions.md` (`is` with a binding, `as`
  with named types), `checker.md` (rules and texts), `codegen.md`
  (sequences); German pages follow.

## Call sites (after both compilers accept the forms)

- The compiler written in TamXL: `type BlobIndex = u64`, `type
  ProcIndex = u64`, `type StaticIndex = u64`, `type TypeId = u64`, `type
  NodeId = u64` and `type NameId = u64` in the modules that own them,
  with the accessors, the tables and the union payloads of M9 using them;
  every message the checker raises during the conversion is logged
  (file, line, text, whether it was a real mix-up or a conversion that
  needed `as`), as in M8.
- Multi-case arms where M9 left empty arms (`scp_feed`'s `Idle`, `Done`,
  `Failed`; `gen_layout_data`'s `Zero`), and the is-binding where M9
  used a `match`/`else return` guard (`scp_pump`).
- Course lesson 14: `secret` and index types, with examples and three
  exercises; the manual's course index and appendix follow.

## Conversion log

The compiler written in TamXL was converted after both compilers
accepted the three forms. Method, as in M8: for each type, declare it,
give the tables, the accessors and the M9 union payloads the type (the
first attempt), run the checker over every root (`gen.tmxl`, `build.tmxl`,
`run.tmxl`, every test under `kernel/tamxl/tests/`, `scp_test.tmxl`,
`shell_test.tmxl`, `kernel/main.tmxl`), note the message, fix it, run again.
The first error stops a compilation, so the messages came one at a time.
Order: `BlobIndex`, `ProcIndex`, `StaticIndex`, `TypeId`, then `NodeId`
and `NameId` on a scratch copy of the tree. Line numbers are those of the
file at the time of the message. Counters (`ck_blob_used`, `ty_used`, ...)
and loop variables stay `u64`; an index computed from them carries `as`.

### How far each type went

- `BlobIndex` (`check.tmxl`): the `Str` payload of `CkConstVal`, the `Blob`
  payload of `StaticInit`, `ck_set_blob`, `blob_ptr` and `blob_len`.
  `blob_count` stays a `u64` count. `gen.tmxl` uses the type where it reads
  the table (`gen_finish`) and the `Blob` payload (`gen_layout_data`).
  Typing `gen_blob_of` as well was tried and reverted (table below): it
  reads the blob index out of the node's `cval` and hands it to the fixup
  index, both `u64`, so the type had nothing to guard there.
- `ProcIndex` (`check.tmxl`): the `Proc` payload and every `proc_*`
  accessor; in `gen.tmxl` `gen_proc`, `gen_asm_proc`, `gen_code_proc`,
  `gen_emit_stub`, `gen_emit_call` and the static `g_cur`. `check_entry`
  keeps `-> u64`: it returns the index plus one with 0 for none, and
  typing that value as a `ProcIndex` would hide exactly the off-by-one
  the type should catch; its decoders in `gen.tmxl` and in the test write
  `(entry - 1) as ProcIndex`. Inside `check.tmxl` the raw tables
  (`ck_procs[i]`) are indexed with plain `u64`: the owner of a table is
  not constrained by its index type, only its clients are.
- `StaticIndex` (`check.tmxl`): every `static_*` accessor.
- `TypeId` (`types.tmxl`): the eleven `TY_ID_*` constants, `ty_intern` and
  every `ty_*` constructor and accessor, `tylist_cons` and `tylist_ty`,
  `fld_ty`, `rec_add_field`, `un_case_ty`, `un_set_case` and
  `diag_type`; the `check.tmxl` accessors `static_ty`, `proc_sig`,
  `proc_param_ty` and `proc_local_ty`; then every procedure of
  `check.tmxl` and `gen.tmxl` that takes or returns a type (`ck_check_expr`,
  `ck_check_value`, all `ck_expr_*`, `ck_compatible`, `gen_load`,
  `gen_store`, ...), the static `ck_ret` and the test helpers. The
  conversion is complete: no type id is held in a `u64` any more. Storage
  stays as it was – the `u32` fields of `AstNode`, `TypeRec`,
  `StaticOut`, `ProcOut`, `LocalOut` and of the list and hash cells – so
  no record layout changes; their reads say `as TypeId` instead of
  `as u64`. Type-list cells and record, union and named-type indices
  stay `u64`.
- `NodeId` and `NameId`: measured, not applied (see below).
- The shell: none of the accessors `shell.tmxl` calls changed type
  (`proc_count`, `static_count`, `ast_list_len`, `ast_total`, the
  `check_*` counters and the `gen_*` sizes), so it needs no wrapper.

### Messages for BlobIndex

| # | Place | Message | Kind | Resolution |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:1530` | `expected u64, found BlobIndex` | `as`: kind erased by a shared u64 field or parameter | fixup index field is polymorphic over the symbol kind (blob as u64) |
| 2 | `gen.tmxl:1603` | `expected BlobIndex, found u64` | `as`: index from a counter | loop counter over blob_count() to index (i as BlobIndex) |
| 3 | `gen.tmxl:1605` | `expected BlobIndex, found u64` | `as`: index from a counter | loop counter (same loop) |
| 4 | `check.tmxl:201` | `expected u64, found BlobIndex` | `as`: kind erased by a shared u64 field or parameter | stored into the node's cval, a u64 shared by folded constants and blob indices |
| 5 | `check.tmxl:618` | `expected BlobIndex, found u64` | `as`: kind erased by a shared u64 field or parameter | read back from the u64 cval into the Str payload |
| 6 | `check.tmxl:895` | `expected BlobIndex, found u64` | `as`: kind erased by a shared u64 field or parameter | read back from the u64 cval into the Blob payload |
| 7 | `check.tmxl:1867` | `expected BlobIndex, found u64` | `as`: index from a counter | index computed from the counter ck_blob_used |
| 8 | `check.tmxl:1899` | `expected BlobIndex, found u64` | `as`: index from a counter | index computed from the counter ck_blob_used (embed) |
| 9 | `check.tmxl:2798` | `expected u64, found BlobIndex` | `as`: kind erased by a shared u64 field or parameter | static_init_ref returns the Bytes, Blob or Proc payload as one u64 (deliberate erasure, used by the tests only) |
| 10 | `tests/check_test.tmxl:198` | `expected BlobIndex, found u64` | signature followed | test helper t_blob_is takes a BlobIndex |
| 11 | `tests/check_test.tmxl:198` | `cannot compare BlobIndex with u64` | `as`: index compared with a count | `i as u64 < blob_count()` |

The reverted follow-up (`gen_blob_of -> BlobIndex`):

| # | Place | Message | Kind | Resolution |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:1050` | `expected BlobIndex, found u64` | `as`: shared sentinel | GEN_NONE is one sentinel shared by labels, unions, stubs and blobs |
| 2 | `gen.tmxl:1052` | `expected BlobIndex, found u64` | `as`: kind erased by a shared u64 field or parameter | read back from the u64 cval |
| 3 | `gen.tmxl:1069` | `cannot compare BlobIndex with u64` | `as`: shared sentinel | the shared sentinel again |
| 4 | `gen.tmxl:1070` | `expected u64, found BlobIndex` | `as`: kind erased by a shared u64 field or parameter | fixup index field is polymorphic over the symbol kind |

All four casts went with the signature: the value comes from the `u64`
`cval` and goes into the `u64` fixup index without meeting a typed
accessor.

### Messages for ProcIndex

| # | Place | Message | Kind | Resolution |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:364` | `expected ProcIndex, found u64` | `as`: index from a counter | loop counter over proc_count() (gen_symbol_by_name) |
| 2 | `gen.tmxl:387` | `expected ProcIndex, found u64` | signature followed | gen_proc takes a ProcIndex |
| 3 | `gen.tmxl:386` | `expected u64, found ProcIndex` | signature followed | the static g_cur (current procedure) becomes a ProcIndex |
| 4 | `gen.tmxl:390` | `expected u64, found ProcIndex` | signature followed | gen_emit_stub takes a ProcIndex |
| 5 | `gen.tmxl:394` | `expected u64, found ProcIndex` | signature followed | gen_asm_proc takes a ProcIndex |
| 6 | `gen.tmxl:396` | `expected u64, found ProcIndex` | signature followed | gen_code_proc takes a ProcIndex |
| 7 | `gen.tmxl:487` | `expected u64, found ProcIndex` | signature followed | gen_emit_call takes a ProcIndex |
| 8 | `gen.tmxl:235` | `expected u64, found ProcIndex` | `as`: kind erased by a shared u64 field or parameter | fixup index field is polymorphic over the symbol kind |
| 9 | `gen.tmxl:333` | `expected ProcIndex, found u64` | `as`: index + 1 decoded | check_entry() returns index + 1 (0 = none), the decode is the conversion point |
| 10 | `gen.tmxl:348` | `expected ProcIndex, found u64` | `as`: index + 1 decoded | same decode in the host entry stub |
| 11 | `gen.tmxl:1258` | `expected ProcIndex, found u64` | `as`: kind erased by a shared u64 field or parameter | decoded from the node's ref (kind << 28 \| index), polymorphic over the ref kind |
| 12 | `gen.tmxl:1533` | `expected u64, found ProcIndex` | `as`: kind erased by a shared u64 field or parameter | fixup index field is polymorphic over the symbol kind (Proc payload) |
| 13 | `gen.tmxl:1537` | `expected ProcIndex, found u64` | `as`: index from a counter | loop counter over proc_count() (handler table) |
| 14 | `gen.tmxl:1595` | `expected ProcIndex, found u64` | `as`: index from a counter | loop counter over proc_count() (symbols) |
| 15 | `gen.tmxl:1597` | `expected ProcIndex, found u64` | `as`: index from a counter | same loop counter (stub symbol) |
| 16 | `gen.tmxl:1671` | `expected ProcIndex, found u64` | `as`: index from a counter | loop counter over proc_count() (gen_program) |
| 17 | `check.tmxl:907` | `expected ProcIndex, found u64` | `as`: index + 1 decoded | decoded from CkName.proc_idx, a u32 holding index + 1 |
| 18 | `check.tmxl:2801` | `expected u64, found ProcIndex` | `as`: kind erased by a shared u64 field or parameter | static_init_ref erases the payload kind (Proc) |
| 19 | `tests/check_test.tmxl:100` | `expected ProcIndex, found u64` | `as`: index from a counter | test loop counter over proc_count() |
| 20 | `tests/check_test.tmxl:141` | `expected ProcIndex, found u64` | signature followed | test helper t_proc returns a ProcIndex |
| 21 | `tests/check_test.tmxl:100` | `expected ProcIndex, found u64` | `as`: index from a counter | test loop counter returned as the index |
| 22 | `tests/check_test.tmxl:102` | `expected ProcIndex, found u64` | `as`: shared sentinel | the test sentinel T_NONE is shared by procs, statics and records |
| 23 | `tests/check_test.tmxl:140` | `cannot compare ProcIndex with u64` | `as`: shared sentinel | shared sentinel compared |
| 24 | `tests/check_test.tmxl:202` | `expected ProcIndex, found u64` | signature followed | test helper t_local_is takes a ProcIndex |
| 25 | `tests/check_test.tmxl:231` | `expected ProcIndex, found u64` | signature followed | test helper t_hidden_is takes a ProcIndex |
| 26 | `tests/check_test.tmxl:306` | `expected ProcIndex, found u64` | `as`: index + 1 decoded | test decodes check_entry() (index + 1) |
| 27 | `tests/check_test.tmxl:588` | `expected u64, found ProcIndex` | `as`: kind erased by a shared u64 field or parameter | test compares with a ref index, polymorphic over the ref kind |
| 28 | `tests/check_test.tmxl:1225` | `expected ProcIndex, found u64` | signature followed | test helper t_hidden_count takes a ProcIndex |
| 29 | `tests/check_test.tmxl:1643` | `expected ProcIndex, found u64` | signature followed | test helper t_all_locals takes a ProcIndex |

### Messages for StaticIndex

| # | Place | Message | Kind | Resolution |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:369` | `expected StaticIndex, found u64` | `as`: index from a counter | loop counter over static_count() (gen_symbol_by_name) |
| 2 | `gen.tmxl:802` | `expected StaticIndex, found u64` | `as`: kind erased by a shared u64 field or parameter | decoded from the node's ref, polymorphic over the ref kind |
| 3 | `gen.tmxl:1084` | `expected StaticIndex, found u64` | `as`: kind erased by a shared u64 field or parameter | ri = ref_index(r) serves locals, params, statics and procs |
| 4 | `gen.tmxl:1519` | `expected StaticIndex, found u64` | `as`: index from a counter | loop counter over static_count() (gen_layout_data) |
| 5 | `gen.tmxl:1528` | `expected StaticIndex, found u64` | `as`: index from a counter | same loop counter |
| 6 | `gen.tmxl:1614` | `expected StaticIndex, found u64` | `as`: index from a counter | loop counter over static_count() (gen_finish) |
| 7 | `gen.tmxl:1617` | `expected StaticIndex, found u64` | `as`: index from a counter | same loop counter |
| 8 | `gen.tmxl:1619` | `expected StaticIndex, found u64` | `as`: index from a counter | same loop counter |
| 9 | `tests/check_test.tmxl:107` | `expected StaticIndex, found u64` | `as`: index from a counter | test loop counter over static_count() |
| 10 | `tests/check_test.tmxl:192` | `expected StaticIndex, found u64` | signature followed | test helper t_init_is takes a StaticIndex |
| 11 | `tests/check_test.tmxl:192` | `cannot compare StaticIndex with u64` | `as`: shared sentinel | shared test sentinel T_NONE compared |
| 12 | `tests/check_test.tmxl:807` | `expected StaticIndex, found u64` | signature followed | test helper t_static returns a StaticIndex |
| 13 | `tests/check_test.tmxl:107` | `expected StaticIndex, found u64` | `as`: index from a counter | test loop counter returned as the index |
| 14 | `tests/check_test.tmxl:109` | `expected StaticIndex, found u64` | `as`: shared sentinel | shared test sentinel |

### Messages for TypeId

| # | Place | Message | Kind | Resolution |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:306` | `expected TypeId, found u64` | signature followed | gen_normalize(ty: TypeId) |
| 2 | `gen.tmxl:441` | `expected TypeId, found u64` | signature followed | check.tmxl accessor proc_local_ty -> TypeId |
| 3 | `gen.tmxl:510` | `expected u64, found TypeId` | signature followed | gen_local_ty -> TypeId |
| 4 | `gen.tmxl:541` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 5 | `gen.tmxl:547` | `expected TypeId, found u64` | signature followed | gen_storage_type -> TypeId |
| 6 | `gen.tmxl:554` | `expected u64, found TypeId` | signature followed | gen_store(space, ty: TypeId) |
| 7 | `gen.tmxl:713` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 8 | `gen.tmxl:736` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `st` binds a u32 field: its `as u64` became `as TypeId` |
| 9 | `gen.tmxl:802` | `expected TypeId, found u64` | signature followed | check.tmxl accessor static_ty -> TypeId |
| 10 | `gen.tmxl:804` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `own` binds a u32 field: its `as u64` became `as TypeId` |
| 11 | `gen.tmxl:808` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 12 | `gen.tmxl:830` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 13 | `gen.tmxl:838` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `pt` binds a u32 field: its `as u64` became `as TypeId` |
| 14 | `gen.tmxl:851` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 15 | `gen.tmxl:858` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 16 | `gen.tmxl:865` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `pt` binds a u32 field: its `as u64` became `as TypeId` |
| 17 | `gen.tmxl:873` | `expected TypeId, found u64` | signature followed | gen_int_kind(ty: TypeId) |
| 18 | `gen.tmxl:881` | `expected TypeId, found u64` | signature followed | gen_load(space, ty: TypeId) |
| 19 | `gen.tmxl:894` | `expected u64, found TypeId` | signature followed | gen_load_mem(base, disp, ty: TypeId) |
| 20 | `gen.tmxl:980` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 21 | `gen.tmxl:1011` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 22 | `gen.tmxl:1116` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `ty` binds a u32 field: its `as u64` became `as TypeId` |
| 23 | `gen.tmxl:1177` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `lt` binds a u32 field: its `as u64` became `as TypeId` |
| 24 | `gen.tmxl:1219` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 25 | `check.tmxl:252` | `expected u64, found TypeId` | signature followed | static ck_ret (result type of the current procedure) : TypeId |
| 26 | `check.tmxl:478` | `expected TypeId, found u64` | signature followed | ck_resolve_type -> TypeId (takes a type node, returns a type id) |
| 27 | `check.tmxl:620` | `expected u64, found TypeId` | signature followed | ck_check_value(e, expected: TypeId) -> TypeId |
| 28 | `check.tmxl:627` | `expected u64, found TypeId` | signature followed | ck_require_compatible(want: TypeId, got: TypeId, line) |
| 29 | `check.tmxl:688` | `expected u64, found TypeId` | signature followed | ck_size_of(ty: TypeId, line) |
| 30 | `check.tmxl:733` | `expected TypeId, found u64` | `as`: integer kind used as type id | an integer kind returned as its type id; the predefined integer types share their numbers with the kinds |
| 31 | `check.tmxl:849` | `expected u64, found TypeId` | signature followed | ck_static_init(i, s, ty: TypeId) |
| 32 | `check.tmxl:861` | `expected u64, found TypeId` | signature followed | ck_add_builtin_static(name, ty: TypeId, size) |
| 33 | `check.tmxl:888` | `expected u64, found TypeId` | signature followed | ck_init_array(i, line, ty: TypeId, e) |
| 34 | `check.tmxl:1040` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 35 | `check.tmxl:1069` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `p0` binds a u32 field: its `as u64` became `as TypeId` |
| 36 | `check.tmxl:1107` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `sig` binds a u32 field: its `as u64` became `as TypeId` |
| 37 | `check.tmxl:1227` | `expected u64, found TypeId` | signature followed | local annotation var declared: TypeId |
| 38 | `check.tmxl:1243` | `expected u64, found TypeId` | signature followed | ck_require_storable(want: TypeId, got: TypeId, line) |
| 39 | `check.tmxl:1244` | `expected u64, found TypeId` | signature followed | local annotation var final: TypeId |
| 40 | `check.tmxl:1253` | `expected u64, found TypeId` | signature followed | ck_declare_local(name, ty: TypeId, mutable, line) |
| 41 | `check.tmxl:1268` | `expected TypeId, found u64` | signature followed | ck_check_expr(e, expected: TypeId) -> TypeId |
| 42 | `check.tmxl:1273` | `expected u64, found TypeId` | signature followed | ck_check_access(space, ty: TypeId, line) |
| 43 | `check.tmxl:1278` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `pt` binds a u32 field: its `as u64` became `as TypeId` |
| 44 | `check.tmxl:1330` | `expected u64, found TypeId` | signature followed | ck_record(e, t: TypeId) -> TypeId (the setter of the node's ty) |
| 45 | `check.tmxl:1603` | `expected TypeId, found u64` | signature followed | ck_compatible(want: TypeId, got: TypeId) |
| 46 | `check.tmxl:1663` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 47 | `check.tmxl:1672` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 48 | `check.tmxl:1679` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `pt` binds a u32 field: its `as u64` became `as TypeId` |
| 49 | `check.tmxl:1697` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 50 | `check.tmxl:1713` | `expected u64, found TypeId` | signature followed | ck_storage_type -> TypeId |
| 51 | `check.tmxl:1691` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 52 | `check.tmxl:1717` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `bt` binds a u32 field: its `as u64` became `as TypeId` |
| 53 | `check.tmxl:1723` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `pt` binds a u32 field: its `as u64` became `as TypeId` |
| 54 | `check.tmxl:1803` | `expected u64, found TypeId` | signature followed | ck_expr_int(e, expected: TypeId) -> TypeId |
| 55 | `check.tmxl:1808` | `expected TypeId, found u64` | signature followed | ck_expr_str -> TypeId |
| 56 | `check.tmxl:1809` | `expected TypeId, found u64` | signature followed | ck_expr_embed -> TypeId |
| 57 | `check.tmxl:1810` | `expected TypeId, found u64` | signature followed | ck_expr_name -> TypeId |
| 58 | `check.tmxl:1811` | `expected TypeId, found u64` | signature followed | ck_expr_field -> TypeId |
| 59 | `check.tmxl:1812` | `expected TypeId, found u64` | signature followed | ck_expr_index -> TypeId |
| 60 | `check.tmxl:1813` | `expected TypeId, found u64` | signature followed | ck_expr_deref -> TypeId |
| 61 | `check.tmxl:1814` | `expected TypeId, found u64` | signature followed | ck_expr_addr -> TypeId |
| 62 | `check.tmxl:1815` | `expected u64, found TypeId` | signature followed | ck_expr_unary(e, expected: TypeId) -> TypeId |
| 63 | `check.tmxl:1817` | `expected u64, found TypeId` | signature followed | ck_check_binary(e, expected: TypeId) -> TypeId |
| 64 | `check.tmxl:1821` | `expected TypeId, found u64` | signature followed | ck_expr_cast -> TypeId |
| 65 | `check.tmxl:1822` | `expected TypeId, found u64` | signature followed | ck_expr_trust -> TypeId |
| 66 | `check.tmxl:1826` | `expected TypeId, found u64` | signature followed | ck_check_call -> TypeId |
| 67 | `check.tmxl:1828` | `expected TypeId, found u64` | signature followed | ck_expr_sizeof -> TypeId |
| 68 | `check.tmxl:1829` | `expected TypeId, found u64` | signature followed | ck_expr_is -> TypeId |
| 69 | `check.tmxl:1913` | `expected TypeId, found u64` | signature followed | ck_local_ty -> TypeId |
| 70 | `check.tmxl:324` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 71 | `check.tmxl:1918` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 72 | `check.tmxl:1930` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 73 | `check.tmxl:1943` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 74 | `check.tmxl:1949` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 75 | `check.tmxl:2213` | `expected u64, found TypeId` | signature followed | local annotation var hint: TypeId |
| 76 | `check.tmxl:2352` | `expected u64, found TypeId` | signature followed | ck_binary_logical -> TypeId |
| 77 | `check.tmxl:2357` | `expected TypeId, found u64` | signature followed | ck_comparable(op, lt: TypeId, rt: TypeId) |
| 78 | `check.tmxl:2387` | `expected u64, found TypeId` | signature followed | local annotation var hint: TypeId (binary) |
| 79 | `check.tmxl:2392` | `expected u64, found TypeId` | signature followed | local annotation var lt: TypeId |
| 80 | `check.tmxl:2394` | `expected u64, found TypeId` | signature followed | local annotation var rt: TypeId |
| 81 | `check.tmxl:2444` | `expected u64, found TypeId` | signature followed | ck_fold_binary(e, op, lt: TypeId, a, b, line) |
| 82 | `check.tmxl:2566` | `expected u64, found TypeId` | signature followed | ck_intrinsic_ret -> TypeId |
| 83 | `check.tmxl:2587` | `expected u64, found TypeId` | signature followed | ck_check_intrinsic -> TypeId |
| 84 | `check.tmxl:2621` | `expected TypeId, found u64` | signature followed | local annotation var sig: TypeId (call) |
| 85 | `check.tmxl:2620` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 86 | `check.tmxl:2682` | `expected u64, found TypeId` | signature followed | ck_frame_to_mem(want: TypeId, got: TypeId) |
| 87 | `check.tmxl:2684` | `expected u64, found TypeId` | signature followed | ck_secret_to_plain(want: TypeId, got: TypeId) |
| 88 | `check.tmxl:2755` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `sig` binds a u32 field: its `as u64` became `as TypeId` |
| 89 | `check.tmxl:2775` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 90 | `check.tmxl:2850` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 91 | `types.tmxl:141` | `expected u64, found TypeId` | `as`: id hashed | `ty_mix(h, x as u64)` |
| 92 | `types.tmxl:144` | `expected u64, found TypeId` | `as`: id hashed | `ty_mix(h, x as u64)` |
| 93 | `types.tmxl:167` | `expected TypeId, found u64` | `as`: index from a counter | a new id computed from the counter ty_used |
| 94 | `types.tmxl:170` | `cannot compare u64 with TypeId` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 95 | `types.tmxl:170` | `cannot compare u64 with TypeId` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 96 | `types.tmxl:171` | `expected TypeId, found u64` | `as` retargeted (no new cast) | `id = ty_hash[slot] as TypeId` (the hash table holds ids as u32) |
| 97 | `types.tmxl:234` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 98 | `types.tmxl:254` | `expected u64, found TypeId` | `as`: id hashed | `ty_mix(h, x as u64)` |
| 99 | `types.tmxl:273` | `cannot compare u64 with TypeId` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 100 | `types.tmxl:281` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 101 | `types.tmxl:311` | `expected TypeId, found u64` | `as`: integer kind used as type id | ty_plain returns the base integer kind of a named type as its type id |
| 102 | `types.tmxl:321` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 103 | `types.tmxl:341` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 104 | `types.tmxl:442` | `expected TypeId, found u64` | `as`: integer kind used as type id | ty_view turns the host-order integer kind into its type id (the `as` sits on line 440) |
| 105 | `types.tmxl:647` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 106 | `types.tmxl:730` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 table entry became `as TypeId` |
| 107 | `tests/check_test.tmxl:202` | `cannot compare TypeId with u64` | signature followed | test helper t_local_is(..., ty: TypeId, ...) |
| 108 | `tests/check_test.tmxl:309` | `cannot compare u64 with TypeId` | signature followed | test helper t_ty -> TypeId |
| 109 | `tests/check_test.tmxl:167` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 110 | `tests/check_test.tmxl:424` | `expected TypeId, found u64` | signature followed | check.tmxl accessor proc_sig -> TypeId |
| 111 | `check.tmxl:2826` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 field became `as TypeId` |
| 112 | `tests/check_test.tmxl:568` | `cannot compare u64 with TypeId` | signature followed | check.tmxl accessor proc_param_ty -> TypeId |
| 113 | `check.tmxl:2838` | `expected TypeId, found u64` | `as` retargeted (no new cast) | existing `as u64` of the u32 table entry became `as TypeId` |
| 114 | `tests/check_test.tmxl:1644` | `cannot compare TypeId with u64` | signature followed | test helper t_all_locals(p, ty: TypeId) |

### NodeId and NameId, measured on a scratch copy

Both were tried on a copy of the converted tree with the same loop, the
mechanical fixes applied by a script; neither is in the repository.

- `NodeId` (`ast.tmxl`: `AstList.head` and `tail`, `ast_new`, `ast_node`,
  `ast_kind`, `ast_next`, `ast_list_append`, `ast_list_len`): the
  compiler modules alone (`check.tmxl` 154, `parser.tmxl` 112, `gen.tmxl` 61,
  `types.tmxl` 2, `ast.tmxl` 2) raised 331 messages before the first test
  file: 125 `as u64` retargeted at field reads, 90 parameters and 37
  results that followed, 13 local annotations, 64 `as u64` where a node
  goes into `ps_node`'s operands `a`, `b` and `c`, which hold a node for
  some kinds and a space, an operator or a context for others, one id
  formatted as digits (`ck_match_name`) and one id computed from the
  counter. The tests had added at least 53 when the run was
  stopped; `front_test.tmxl` reads operands through `op_a` ... `op_e`,
  which return nodes and numbers alike. No message was a real mix-up.
- `NameId` (`strings.tmxl`: `name_find`, `name_intern`, `name_ptr`,
  `name_len`, `name_ref`, `name_is`): stopped after 106 messages in
  `check.tmxl` (80), `gen.tmxl` (13), `types.tmxl` (8), `strings.tmxl` (3) and
  `asm.tmxl` (2): 49 `as NameId` on the node's `val` and `cval`, `u64`
  fields shared by names, literal values, string refs, folded constants
  and blob indices, 31 parameters and 9 results that followed, 14
  retargeted reads, one local annotation and one id from the counter.
  Still ahead were the assembler's own token values (42 name calls in
  `asm.tmxl`), the lexer, the parser and 95 name calls in the tests. No
  message was a real mix-up.

A boundary-only version of these two does not compile: the node and
name accessors are called from nearly every procedure of the parser, the
checker and the code generator, so their types reach all of them, and
the shared node fields erase the type again at every read. Both stay
`u64`.

### Counts

| Type | Messages | Real mix-ups | New `as` | `as` retargeted | Signatures that followed |
| --- | --- | --- | --- | --- | --- |
| `BlobIndex` | 11 | 0 | 10 | 0 | 1 |
| `ProcIndex` | 29 | 0 | 18 | 0 | 11 |
| `StaticIndex` | 14 | 0 | 12 | 0 | 2 |
| `TypeId` | 114 | 0 | 7 | 48 | 59 |
| applied in total | 168 | 0 | 47 | 48 | 73 |
| `gen_blob_of` (reverted) | 4 | 0 | 4 | 0 | – |
| `NodeId` (compiler modules, not applied) | 331 | 0 | 66 | 125 | 140 |
| `NameId` (stopped, last message open) | 106 | 0 | 50 | 14 | 41 |

The 95 casts of the applied types, by cause:

- 48 retargets: a `u32` storage field was already widened with `as u64`
  and now says `as TypeId`; no new cast.
- 20 indices computed from a counter: the loops over `proc_count()`,
  `static_count()` and `blob_count()` in `gen.tmxl` and the test helpers
  (up to three per loop body in `gen_finish`), `ck_blob_used - 1` and
  `ty_used`.
- 12 kinds erased by a shared `u64` field or parameter: the fixup index
  of `gen_add_fixup` and `gen_lea_rip` (one field for procedures, stubs,
  statics and blobs), the node's `ref` (`kind << 28 | index`) and `cval`
  (folded constant or blob index), and `static_init_ref`, which returns
  the `Bytes`, `Blob` or `Proc` payload as one `u64` for the tests.
- 4 index-plus-one encodings decoded: `check_entry` and
  `CkName.proc_idx`.
- 4 uses of the test sentinel `T_NONE`, shared by procedures, statics and
  records.
- 3 integer kinds used as type ids: the predefined integer types share
  their numbers with the kinds, and `ck_resolve_type`, `ty_plain` and
  `ty_view` rely on it; the trick is now marked where it is used.
- 3 ids hashed (`ty_mix(h, id as u64)`).
- 1 index compared with a count (`i as u64 < blob_count()`).

### Readability

- `TypeId` reads better. A checker procedure now shows which of its
  numbers is a node and which a type (`ck_check_value(e: u64, expected:
  TypeId) -> TypeId`, `ck_resolve_type(t: u64, line: u64) -> TypeId`),
  the casts are almost all retargets of widenings that were there
  before, and the three places that turn an integer kind into a type id
  are visible.
- The small tables gain little in the code that uses them: the loops of
  `gen.tmxl` carry `i as ProcIndex` or `i as StaticIndex` at each accessor
  call. Where an `as` sits on a fixup, a ref or `cval`, it marks a place
  where the kind is encoded or decoded, which is where a reader should
  look.
- `scp_feed`: the three empty arms `case Idle then`, `case Done then` and
  `case Failed then` became `case Idle, Done, Failed then` under the same
  comment – one arm, one line.
- `scp_pump`: the five-line guard (`var size: u64 = 0`, `match`, `case
  SourceData(total) then size <- total`, `else return`, `end`) became
  `if s.state is SourceData(size) then`; the payload has its name without
  a mutable copy, at the cost of one more indentation level for the rest
  of the procedure.
- `gen_layout_data`: `Zero` is its only empty arm and shares no body with
  another case, so it stays as it is.

### Verification

- The image built after the four type conversions and before the match
  forms is byte-identical to the one built before (`kernel: 1312
  procedures, 486 statics, text 451631 bytes, blob 493024 bytes, bss
  54759040 bytes, 70 trust casts` both times): the names generate no
  code.
- With the match forms: `text 451586 bytes, blob 492976 bytes`, the image
  size unchanged (963 kernel sectors). Compared procedure by procedure,
  ignoring call and rip-relative displacements, only `scp_feed` (1108 →
  1095 bytes) and `scp_pump` (670 → 638 bytes) changed; the rest of the
  image differs only through the 45-byte shift. `gen.tmxl` generates the
  same code as before.
- All tests print `result: 0`; the differentials of checker tables and
  of generated code reproduce the seed's output for `kernel/main.tmxl` and
  all 40 test roots (41 of 41 each).

### Assessment

In this code distinct index types found no bug: 168 messages for the
four applied types and over 400 for the two measured ones, not one of
them a real mix-up. The compiler had been compared with the seed byte
for byte since M6b, so mix-ups that change behaviour were already gone;
what the types add is a guard for future changes, and that guard works
only where a value travels from one typed accessor to another. It stops
wherever the value passes through a field that holds several kinds – the
fixup index, `ref`, `cval`, `val`, the operands `a` to `e` – and this
compiler routes nodes and names almost entirely through such fields.

`TypeId` earned its cost: 114 messages, almost half of them retargeted
casts, and signatures that now say what they take. The three table
indices were cheap (54 messages) but buy little beyond documenting the
accessors; most of their casts sit in loops over counts. `NodeId` and
`NameId` would cost hundreds of edits for no catch; they stay `u64`
until the node record gets typed operand fields instead of the shared
`a` to `e` and `val`.
