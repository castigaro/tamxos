# M6b design – the TamXL compiler in TamXL

The compiler that runs on TamXOs is a port of the Rust seed under `seed/`:
same language, same checks, same code generation, and in the end the same
bytes for the same sources. It lives under `kernel/tamxl/` and is part of
the kernel image; the shell drives it over the file system of M6a. The
ground rules of `docs/kernel/m1-design.md` apply (English, no printing
outside `_print` procedures, host tests, static buffers). Host tests run
with `cargo run --release -- run <test.tmxl>` from `seed/`.

## Rounds

1. Front end and encoder (this document's contract): shared arenas, lexer,
   parser, x86 encoder, source loader, paths in TamFS and recursive scp so
   that the kernel tree can be copied to the disk. Visible result: the
   shell command `parse <file>` reads a tree from the disk and reports what
   it parsed.
2. Checker: names, types, spaces, contexts, constants, record layouts.
3. Code generator, assembler, image writer and manifest: `build
   tamxos.toml` on TamXOs writes `tamxos.img` to the disk.
4. Self-hosting proof: the image built on TamXOs matches the seed's image
   byte for byte and boots in the container; later the kernel installs its
   own build on the boot disk.

## Porting rules

- Mirror the seed's structure procedure by procedure (`lexer.rs` →
  `lexer.tmxl`, `parser.rs` → `parser.tmxl`, ...), with the same error messages
  where they are user-visible, so that the port can be reviewed against
  the original and the final image comparison has a chance.
- No heap, no implicit allocation: every data structure is a static arena
  addressed by index. 0 means "none" everywhere; ids are 1-based or the
  arena reserves slot 0.
- Errors go through `diag.tmxl`: the first error wins; procedures return
  `false` (or 0) after recording it, callers propagate. Messages are built
  from pieces (`diag_begin`, `diag_text`, `diag_name`, `diag_dec`,
  `diag_end`).
- The compiler never prints; the shell prints the diagnostic.
- Host tests use snippets in `str` literals and whole modules through
  `embed "../../<file>.tmxl"` (paths are relative to the test file).

## Shared modules (lead, done)

- `strings.tmxl`: byte arena `str_arena` (2 MiB) with references `offset <<
  32 | len` (`str_add`, `str_ptr`, `str_len`, `str_equal`, incremental
  `str_mark`/`str_add_byte`/`str_since`), and name interning
  (`name_intern(p, n) -> id`, `name_find`, `name_ptr`, `name_len`,
  `name_is(id, "text")`), ids 1-based, 0 = none, 32768 names.
- `diag.tmxl`: `diag_reset`, `diag_ok`, `diag_begin(file, line)`,
  `diag_text`/`diag_bytes`/`diag_name`/`diag_ref`/`diag_dec`/`diag_byte`,
  `diag_end() -> false`, `diag_error(file, line, "text") -> false`,
  `diag_message`/`diag_message_len`, `diag_has("text")` for tests.
- `token.tmxl`: token kinds `TOK_*`, keywords `KW_*` and punctuation `P_*`
  numbered in the seed's order, `kw_text`, `punct_text`, `kw_lookup(p, n)`,
  `punct_lookup(p, avail)` (first match in table order = longest match),
  `record Token { kind, line, val }`, the arena `tok_arena` (131072
  tokens) with `tok_reset`, `tok_push(kind, line, val) -> bool`,
  `tok_at(i) -> @Token`, `tok_count`.
- `ast.tmxl`: node kinds `N_*`/`T_*`, operators `UN_*`/`BIN_*`, spaces
  `SP_*`, contexts `CTX_*`, `record AstNode`, the arena `ast_nodes`
  (786432 nodes, slot 0 reserved), `ast_new(kind, line, file) -> id`,
  `ast_node(id) -> @AstNode`, `ast_kind`, `ast_next`, lists `AstList`
  with `ast_list_clear`/`ast_list_append`/`ast_list_len`, and the program
  lists `prog_uses`, `prog_records`, `prog_consts`, `prog_statics`,
  `prog_procs` (append order = source order, files in load order).

### Token values

| kind | `val` |
| --- | --- |
| `TOK_IDENT` | name id |
| `TOK_INT`, `TOK_CHAR` | the value |
| `TOK_STR`, `TOK_ASM` | string reference into the arena (escapes decoded; the asm body is the raw text of the lines up to the closing `end` line, each followed by `\n`) |
| `TOK_KW` | `KW_*` |
| `TOK_PUNCT` | `P_*` |
| `TOK_NEWLINE`, `TOK_EOF` | 0 |

### Node operands

`ty`, `ref` and `cval` stay 0 until the checker fills them (round 2).
Lists are linked through `next`; a node is in at most one list.

| kind | operands |
| --- | --- |
| `N_INT` | `val` value |
| `N_BOOL` | `val` 0 or 1 |
| `N_STR` | `val` string reference |
| `N_NAME` | `val` name id |
| `N_FIELD` | `a` expr, `val` field name id |
| `N_INDEX` | `a` base, `b` index |
| `N_DEREF`, `N_ADDR` | `a` expr |
| `N_UNARY` | `a` operand, `b` `UN_*` |
| `N_BINARY` | `a` left, `b` right, `c` `BIN_*` |
| `N_CAST` | `a` expr, `b` type node |
| `N_TRUST` | `a` type node, `b` expr |
| `N_CALL` | `a` callee, `b` first argument |
| `N_SIZEOF` | `a` type node |
| `N_EMBED` | `val` path string reference |
| `N_ARRAYLIT` | `a` first item |
| `N_BIND` | `val` name id, `a` type node or 0, `b` value or 0, `flags` `FLAG_MUTABLE` for `var` |
| `N_ASSIGN` | `a` target, `b` value, `val` the `BIN_*` of a compound assignment such as `+=`, 0 for `<-` (M105) |
| `N_IF` | `a` first `N_ARM`, `b` else body head, `flags` `FLAG_HAS_ELSE` |
| `N_ARM` | `a` condition, `b` body head |
| `N_WHILE` | `a` condition, `b` body head, `e` the label's name id or 0 (M105) |
| `N_LOOP` | `a` body head, `e` the label's name id or 0 |
| `N_FOR` | `val` name id, `a` from, `b` to, `c` body head, `e` the label's name id or 0, `cval` the step's node or 0, `flags` `FLAG_INCLUSIVE` and `FLAG_REVERSE` (M106) |
| `N_RANGE` | an item `lo .. hi` of a `case`: `a` lo, `b` hi, `flags` `FLAG_INCLUSIVE` for `..=`, `cval` the width the checker computes (M106) |
| `N_LOCKED` | `val` the lock's name id, `a` the call `lock_take(&lock)`, `b` body head, `c` the call `lock_give(&lock)` (M51) |
| `N_BREAK`, `N_CONTINUE` | `e` the name id of the label they name, 0 for the innermost loop (M105) |
| `N_RETURN` | `a` expr or 0 |
| `N_EXPR` | `a` expr |
| `T_NAME` | `val` name id |
| `T_PTR` | `a` `SP_*`, `b` element type; for a space name other than the built-in ones (M14) `a` is `SP_NAMED` and `val` the name id, until the checker resolves it to `SP_ARENA` + the arena's index |
| `T_ARRAY` | `a` element type, `b` count expr |
| `T_PROC` | `a` first parameter type, `b` return type or 0, `c` `CTX_*`, or `CTX_LIFE` + the name id of a lifetime (M14) |
| `N_USE` | `val` path string reference |
| `N_PARAM` | `val` name id, `a` type |
| `N_FIELD_DECL` | `val` name id, `a` type, `b` align expr or 0 |
| `N_RECORD` | `val` name id, `a` first field |
| `N_STATIC` | `val` name id, `a` type, `b` init expr or 0, `c` 1 for `in core` and 2 for `shared`, `d` the name id of the lock of `guarded by` |
| `N_ARENA` | `val` name id, `a` type, `b` lifetime name id; kept in `prog_statics` in source order (M14) |
| `N_CONST` | `val` name id, `a` type, `b` value expr |
| `N_PROC` | `val` name id, `a` first `N_PARAM`, `b` return type or 0, `c` body head, or for `asm` procs an `N_STR` node with the body, `d` `CTX_*` or `CTX_LIFE` + the name id of a lifetime (M14), `e` vector expr or 0 (handlers), `flags` `FLAG_ASM` |

A character literal becomes `N_INT`. Line numbers are those of the seed
(`Expr.line`, `Stmt.line`, decl lines). `file` is the index the loader
assigns to the source file.

## Lexer (`kernel/tamxl/lexer.tmxl`, agent A)

```
proc lex_file(src: @u8, len: u64, file: u64) -> bool in any
```

Port of `seed/src/lang/lexer.rs` with `parse_number` and `read_quoted`
from `seed/src/asm/lexer.rs`: resets the token arena, fills it, ends with
`TOK_NEWLINE` and `TOK_EOF`. Newlines inside parentheses and brackets are
dropped (`depth`), comments start with `--`, an `asm` keyword at the start
of a line switches to the raw capture of the body up to a line that is
exactly `end` (then `TOK_NEWLINE`, `TOK_ASM`, `TOK_KW KW_END`,
`TOK_NEWLINE`, with the seed's line accounting). Numbers: decimal, `0x`,
`0b`, `_` separators, overflow is "bad number". Errors use the seed's
texts ("bad number <text>", "unexpected character <c>", "character literal
must hold one byte", "unterminated literal", "unknown escape", "asm proc
without a closing 'end' line") with the line.

## Parser (`kernel/tamxl/parser.tmxl`, agent A)

```
proc parse_file(file: u64) -> bool in any
```

Port of `seed/src/lang/parser.rs` over the token arena: clears `prog_uses`
first (the loader reads this file's `use` list afterwards) and appends
records, consts, statics and procs to the program lists in source order.
Precedence and associativity exactly as the seed (`or`, `and`,
comparisons, `+ -`, `* / % << >> & | xor`, `as`, unary, postfix, atoms),
including statement separation by newlines and the `describe` texts in
"expected ..., found ..." errors.

### Test (`kernel/tamxl/tests/front_test.tmxl`)

Lexer: a snippet covering every token kind, keywords versus identifiers,
all 40 puncts (check longest match for `->`, `<-`, `..`, `<<`, `<=`, and
since M105 `<<=`, `>>=`, the other compound assignments and `xor=`),
numbers in all forms, escapes `\n \r \t \0 \\ \' \" \xNN`, a comment, an
asm proc body, parenthesized newlines, and the error cases. Parser: build
small programs and walk the tree (kinds, operands, list lengths,
precedence such as `a & m == 0` → `BIN_EQ(BIN_BITAND(a, m), 0)` and `not a
and b`); the error cases; then parse real modules embedded with
`embed "../../net/tcp.tmxl"` and `embed "../../ssh/ssh.tmxl"` and check the
counts of procs, statics, records and consts against the numbers from the
files.

## x86 encoder (`kernel/tamxl/x86.tmxl`, agent C)

Port of `seed/src/x86/types.rs` and `encode.rs`: modes `MODE_16`,
`MODE_32`, `MODE_64`; widths `W8`, `W16`, `W32`, `W64`; registers by code
0..15 with width and the `high` flag (ah, ch, dh, bh); segment registers;
control registers; conditions `CC_*` in the hardware order; mnemonics
`MN_*` numbered like the `Mn` enum, with `MN_JCC_BASE + cc` and
`MN_SETCC_BASE + cc` for the conditional families.

```
record X86Operand ... end            -- one flat record: kind OP_REG/OP_MEM/OP_IMM/OP_REL/OP_FAR/OP_SREG/OP_CR and every field the seed's Operand/Mem/Imm carry
record X86Encoded len: u64 disp_pos: u64 disp_size: u64 imm_pos: u64 imm_size: u64 rel_pos: u64 rel_size: u64 end
proc x86_encode(mode: u64, mn: u64, ops: @X86Operand, count: u64, out: @u8, cap: u64, enc: @X86Encoded) -> bool in any
proc x86_mn_lookup(p: @u8, n: u64) -> u64 in any     -- 0 when unknown; "iretq"/"iretd", "retfq", "sal", j<cc>, set<cc> as in the seed
proc x86_reg_lookup(p: @u8, n: u64, op: @X86Operand) -> bool in any
proc x86_cc_lookup(p: @u8, n: u64) -> u64 in any     -- CC_NONE when unknown
```

Helper constructors (`x86_op_reg(op, code, width)`, `x86_op_mem(op, base,
disp)`, `x86_op_rip(op, disp)`, `x86_op_imm(op, value)`, ...) keep the
code generator readable. Errors go through `diag` with the seed's texts.
Test `kernel/tamxl/tests/x86_test.tmxl`: the vectors of
`seed/src/x86/tests.rs` (all of them, including the rsp/r12 SIB and
rbp/r13 displacement cases, 16-bit addressing, far jumps, REX for
spl..dil, `movzx`/`movsx`/`movsxd`, shifts by `cl` and immediates, `in`/`out`,
`rep movsb`/`rep stosq`, `lgdt`/`lidt`, `mov cr`, `rdmsr`/`wrmsr`,
`rdtsc`, `cpuid`, `iretq`) plus the field positions of `disp`, `imm` and
`rel`.

## Source loader (`kernel/tamxl/source.tmxl`, lead)

```
static src_read : proc(@u8, u64, @u8, u64) -> u64 = src_read_unset   -- (name, len, buf, cap) → bytes, SRC_NONE when absent
proc src_reset() in any
proc src_load_program(root: @u8, len: u64) -> bool in any   -- loads the root and everything it uses, once each, in the seed's order
proc src_file_count() -> u64 in any
proc src_file_name(index: u64) -> u64 in any                -- string reference
```

Paths are TamFS names with `/`; `use` paths are joined to the using
file's directory and normalized (`.` and `..` segments). The order of
`load_program` in `seed/src/build.rs` is kept: a stack seeded with the
roots in reverse, a file's uses pushed in reverse order after parsing it,
so files parse in depth-first source order. On TamXOs `src_read` reads
through `fs_read`; the host test provides embedded files.

## Paths in TamFS and recursive scp (agent D)

- `fs.tmxl`: names may contain `/` as a separator (not first, not last,
  not doubled); everything else as before. The shell commands need no
  change.
- `scp.tmxl`: the sink handles several files per session and directory
  records: `D<mode> 0 <name>\n` pushes `<name>/` onto a prefix, `E\n` pops
  it, `C` lines create `<prefix><name>` and the session only ends when the
  client closes (the lead ends the channel on EOF). The command-line target
  names the file for a single-file session without `-r`/`-d`; with
  `-r`/`-d`, or when the target is empty, `.` or `~`, the names come from
  the `C` lines with the target (without `.`/`~`, with a trailing `/`) as
  the first prefix. The source keeps a full path with `/` (only a leading
  `./` or `/` is dropped).
- `scripts/storage-test.ps1`: additionally `scp -O -r kernel tam@host:`
  the whole kernel tree, then `ls` shows `kernel/net/tcp.tmxl` and `cat
  kernel/main.tmxl` shows the `kmain` line; `scp -O tam@host:kernel/main.tmxl`
  downloads it back identical.

## Capacities and peak use

Every table of the compiler is a static or an arena of the domain
`compile`, so it lies in the bss: the kernel image does not grow by it,
but the bss of the kernel and of every host test that includes the
kernel does. The peak is the largest use over every host test, program,
course and series example, the programs of `tamxos-apps` and the three
manifests, each checked and generated for x86-64 and AArch64, plain and
restricted (measured on 2026-12-23). A round that brings a table above
70 % raises it before it runs full and deploys with a bootstrap
(CONTRIBUTING, "Fixed tables of the self-hosted compiler").

| Table | Where | Capacity | Peak | Set by |
| --- | --- | --- | --- | --- |
| names | `strings.tmxl` `name_table`; `ck_names` and `asm_name_sym` have a slot per name | 32768 | 19455 (59 %) | `tamxos.toml` |
| string arena | `strings.tmxl` `str_arena` | 2 MiB | 437359 B (21 %) | `shell_test` |
| tokens per file | `token.tmxl` `tok_arena` | 131072 | 48662 (37 %) | `kernel/shell.tmxl` |
| source bytes per file | `source.tmxl` `src_buffer` | 512 KiB | 268723 B (51 %) | `check_test.tmxl` itself |
| source files per program | `source.tmxl` `src_files` | 512 | 253 (49 %) | `tamxos.toml` |
| use lines per file, files queued | `driver.tmxl` | 256, 512 | 40, 106 | `tamxos-arm.toml` |
| nodes, 64 B each | `ast.tmxl` `ast_nodes` | 786432 | 548142 (69.7 %) | `desktop_test` |
| types, type lists | `types.tmxl` | 65536, 65536 | 2881, 1586 | `proc_test`, `fuzz_web_test` |
| records, fields | `types.tmxl` | 1024, 16384 | 254, 2460 | `tamxos.toml` |
| unions, cases, named types, arenas, lifetimes | `types.tmxl` | 1024, 16384, 1024, 256, 64 | 5, 23, 4, 35, 1 | the course |
| procedures | `check.tmxl` `ck_procs` and its tables per procedure, `gen.tmxl` `GEN_PROC_CAP` | 16384 | 6966 (43 %) | `tamxos.toml` |
| statics | `check.tmxl` `ck_statics`, `gen.tmxl` `GEN_STATIC_CAP` | 8192 | 3155 (39 %) | `tamxos.toml` |
| blobs | `check.tmxl` `ck_blob_off`, `gen.tmxl` `GEN_BLOB_CAP` | 16384 | 7224 (44 %) | `shell_test` |
| parameters | `check.tmxl` `ck_param_names` | 32768 | 11958 (36 %) | `proc_test` |
| locals | `check.tmxl` `ck_locals` | 65536 | 16066 (25 %) | `desktop_test` |
| blob arena | `check.tmxl` `blob_arena` | 8 MiB | 3835344 B (46 %) | `ntfs_test` |
| calls by name | `check.tmxl` `CK_CORE_EDGES` | 131072 | 31027 (24 %) | `shell_test` |
| calls from core, from worker | `check.tmxl` `CK_CORE_PENDING` | 4096 | 88, 20 | the course, the chat |
| scope entries | `check.tmxl` `CK_SCOPE_CAP` | 4096 | 114 | `desktop_test` |
| AArch64 code of an asm procedure | `check.tmxl` `CK_ASM_CAP` | 16 KiB | 4360 B | `tamxos-arm.toml` |
| fixups | `gen.tmxl` `g_fix` | 131072 | 84390 (64 %) | `tamxos-arm.toml` |
| relocations | `gen.tmxl` `g_reloc_pos` | 65536 | 513 | `tamxos.toml` |
| symbols | `gen.tmxl` `g_sym_name` | 32768 | 17386 (53 %) | `shell_test` |
| line entries | `gen.tmxl` `GEN_LINES_CAP` | 32768 | 77147 wanted | `shell_test` |
| labels, jumps per procedure | `gen.tmxl` `GEN_LABEL_CAP`, `GEN_LREF_CAP` | 16384, 32768 | 2641, 3963 | `t_main` of `desktop_test` |
| index checks, locals per procedure | `gen.tmxl` `GEN_INDEX_CAP`, `GEN_LOCAL_CAP` | 4096, 4096 | 89, 179 | `t_main` of `desktop_test`, `kmain` of `math_test` |
| nested loops | `gen.tmxl` `GEN_LOOP_CAP`, `check.tmxl` `CK_LOOP_CAP` | 64 | 4 | the course |
| tokens, lines, symbols, fixups of one asm body | `asm.tmxl` | 65536, 8192, 4096, 4096 | 6726, 1209, 289, 6 | `boot/uefi.asm` |
| kernel blob | `build.tmxl` `BUILD_KERNEL_CAP` | 4 MiB | 3868720 B (92 %) | `tamxos.toml` |
| image and `tamxos.efi` | `build.tmxl` `BUILD_IMAGE_CAP` | 4 MiB + 128 KiB | 3890688 B (90 %) | `tamxos.toml` |
| stage 2, loader | `build.tmxl` | 64 KiB, 64 KiB | 4096 B, 12288 B | `tamxos.toml`, `tamxos-arm.toml` |

- The line table is the one soft limit: `gen_line_note` stops filling at
  its capacity, so only the debug lines after it are missing. Host tests
  and the solutions of lesson 12 go beyond it; programs that `start`
  runs stay far below (TamX Puck 5606), and `proc_dbg` in
  `kernel/proc.tmxl` keeps the same 32768.
- The x86 kernel meets the BIOS boot partition before the kernel buffer:
  in both compilers stage 2 and the kernel end before the marker in
  sector 8191, so the kernel may take 8149 sectors and takes 7557. The
  buffer limits only the ARM kernel (3644624 bytes).
- Each MiB of the tables is a MiB of bss in every host test that includes
  the kernel: `proc_test` needs 163 MiB of the 256 MiB area `test` takes
  first (`RUN_TEST_MAX`), so it never fits the 128 MiB of the first
  fallback; the largest on AArch64, `serterm_test`, needs 118 MiB.
- Small tables bound one construct, not the program: the diagnostic's
  256 bytes, 64 `guest@` bindings, 16 locks held, 63 domains, 256 nested
  `for` bounds, 256 manifest entries.
- The peaks come from a scratch harness on the seed library that runs a
  copy of the compiler with counters (never in the repository).

## Round 2 – checker, assembler, manifest and image writer

### Types and records (`kernel/tamxl/types.tmxl`, agent A)

Types are interned: structurally equal types share one id, so type
equality is id equality. Predefined ids: `TY_ID_U8` = 1, `TY_ID_U16`,
`TY_ID_U32`, `TY_ID_U64`, `TY_ID_I32`, `TY_ID_I64`, `TY_ID_U16BE`,
`TY_ID_U32BE` = 8, `TY_ID_BOOL` = 9, `TY_ID_STR` = 10, `TY_ID_UNIT` = 11;
`TY_ID_I8` = 14 and `TY_ID_I16` = 15 follow `TY_ID_F64` (M107), and
`ik_type_id` maps an integer kind to its id.

```
const TY_INT, TY_BOOL, TY_PTR, TY_STR, TY_RECORD, TY_ARRAY, TY_PROC, TY_UNIT
const IK_U8 = 1 .. IK_I64 = 6, IK_U16BE = 7, IK_U32BE = 8, IK_I8 = 9, IK_I16 = 10   -- IntKind in the seed's order
record TypeRec kind: u32 int_kind: u32 space: u32 rec: u32 elem: u32 ctx: u32 params: u32 ret: u32 count: u64 end
proc ty_reset() in compile                             -- re-takes slot 0 after arena.reset(compile) (M14)
proc ty_ptr(space: u64, elem: u64) -> u64, ty_array(elem: u64, count: u64) -> u64, ty_record(rec: u64) -> u64, ty_proc(params: u64, ret: u64, ctx: u64) -> u64
proc tylist_cons(ty: u64, next: u64) -> u64           -- interned list cell, 0 = empty; tylist_ty(cell), tylist_next(cell), tylist_len(head)
proc ty_kind(id), ty_int_kind(id), ty_space(id), ty_elem(id), ty_count(id), ty_rec(id), ty_ctx(id), ty_params(id), ty_ret(id)
proc ty_is_value(id) -> bool, ty_view(id) -> u64, ty_is_big_endian(id), ty_is_int(id), ty_is_ptr(id), ty_width(id) -> u64, ty_size(id) -> u64
proc ik_bytes(ik), ik_signed(ik), ik_is_big_endian(ik), ik_view(ik), ik_from_name(name_id) -> u64 (0 when none), ik_normalize(ik, v), ik_fits_literal(ik, v) -> bool, ik_name(ik) -> str
proc diag_type(id) in any                              -- appends the seed's display form to the diagnostic
```

Records: `rec_add(name_id, decl_node) -> index` (0-based; index 0 is the
built-in `str` record `{ len: u64, bytes: [u8; 0] }`), `rec_count`,
`rec_name`, `rec_decl`, `rec_size`, `rec_state` (0 open, 1 in progress,
2 laid out), `rec_set_size`, `rec_set_state`, `rec_fields(index)` → head
of field cells with `fld_name`, `fld_ty`, `fld_offset`, `fld_next`, and
`rec_add_field(index, name_id, ty, offset)`. `ty_size` of a record uses
`rec_size`; the checker lays records out before asking.

### Checker (`kernel/tamxl/check.tmxl`, agent A)

Port of `seed/src/lang/sema.rs` over the node arena:

```
static embed_read : proc(@u8, u64, @u8, u64) -> u64 = embed_read_unset   -- (path, len, buf, cap) → bytes or SRC_NONE; the path is already joined to the file's directory
proc check_program(require_entry: bool) -> bool in any
```

Outputs (all with accessors, 0-based indices like the seed):

- Statics `static_count`, `static_name(i)`, `static_ty(i)`,
  `static_size(i)`, `static_init_kind(i)` (`INIT_ZERO`, `INIT_BYTES`,
  `INIT_BLOB`, `INIT_PROC`, `INIT_HANDLER_TABLE`, `INIT_KERNEL_END`),
  `static_init_ref(i)` (a reference into the blob arena for `INIT_BYTES`,
  a blob index for `INIT_BLOB`, a proc index for `INIT_PROC`). The two
  built-ins `handler_stubs` and `kernel_end` are appended last, as in the
  seed.
- Procs `proc_count`, `proc_name(i)`, `proc_sig(i)` (a `TY_PROC` id),
  `proc_param_count(i)`, `proc_param_name(i, k)`, `proc_local_count(i)`,
  `proc_local_name(i, k)`, `proc_local_ty(i, k)`, `proc_local_mutable(i,
  k)` (locals in declaration order, `for` loops add `name` and
  `name.limit`), `proc_body(i)` (statement list head, 0 for asm),
  `proc_is_asm(i)`, `proc_asm_body(i)` (string reference), `proc_file(i)`,
  `proc_line(i)`, `proc_vector(i)` (`PROC_NO_VECTOR` = 256 when none),
  `proc_decl(i)` (the `N_PROC` node).
- Blobs `blob_count`, `blob_ptr(i)`, `blob_len(i)` in one blob arena
  (8 MiB): string literals and embedded files in first-seen order, exactly
  as the seed pushes them.
- `check_trust_count()`, `check_frame_escapes()`, `check_entry()` (proc
  index of `kmain` plus one, 0 when absent).
- Node annotations: `ty` = type id of every checked expression; `ref` =
  `REF_LOCAL << 28 | slot`, `REF_PARAM << 28 | i`, `REF_STATIC << 28 | i`,
  `REF_CONST << 28`, `REF_PROC << 28 | i` on names, `REF_INTRINSIC << 28 |
  INTR_*` on intrinsic calls (`INTR_HLT` .. `INTR_SET` in the order of the
  seed's `intrinsic` table), the local slot on `N_BIND`, the counter slot on
  `N_FOR` with the limit slot in `d`; `cval` with `flags` bit `FLAG_CONST`
  (2) for folded constants and `cval` with `FLAG_BLOB` (4) for the blob
  index of string and embed nodes and of names that denote `str`
  constants.

The checker runs the seed's phases in the seed's order: `collect_records`,
`collect_names`, `collect_consts` (with cycle detection), `ensure_layout`
for every record, `collect_procs` (handler vectors 0..255, unique, one
pointer parameter), `collect_statics` (initializers as in `static_init`),
then `check_proc` for every proc, then the `kmain` rule. Error texts are
the seed's; the display of types in messages follows `Type::display`.
Scopes are a stack of (name id, local slot) entries with block marks;
`const_u64` and `ensure_const` evaluate outside any procedure scope.
Integer literals become pointers only outside procedures (`in_proc`), 0 is
null anywhere. `embed` reads through `embed_read` with the path joined to
the current file's directory by `src_join`.

### Checker test (`kernel/tamxl/tests/check_test.tmxl`)

Snippets lexed and parsed through `lex_file`/`parse_file`; since M14 a
`thread` helper runs `arena.reset(compile)` and the plain resets between
programs (`compile_begin` does the same for the shell). Positive
cases inspect the annotations: types of names, fields, index and deref
expressions, pointer spaces, folded constants (all binary operators,
signed division and shifts, `as` normalization, `sizeof`), record layouts
(offsets, `align`, sizes, nested records and arrays, the `str` record),
static initializers (zero, integer bytes, big-endian bytes, arrays with
padding to the declared length, `str` blobs, procedure pointers,
`handler_stubs` and `kernel_end`), locals of a procedure including `for`
limits, intrinsics, frame escapes counted, trust counted, the `kmain`
entry. Negative cases: every error message of `seed/src/lang/sema_tests.rs`
(port all of them) plus the ones only reachable in `sema.rs` (space
mismatch, context violation, port width, `phys@` dereference, frame@
stored or returned, duplicate names, cyclic constants and records, bad
handler signature, `break` outside loops, non-bool condition, literal
overflow, unknown intrinsic, argument counts). A differential check
against the seed over the kernel files (a scratch Rust tool hashing the
seed's `Checked` and a TamXL program hashing the port's tables) is
strongly recommended, as it was for the front end.

### Assembler (`kernel/tamxl/asm.tmxl`, agent C)

Port of `seed/src/asm/lexer.rs`, `parser.rs` and `mod.rs` on `x86.tmxl`:

```
static asm_is_extern : proc(@u8, u64) -> bool = asm_is_extern_unset   -- symbol names the code generator resolves (procs and statics)
proc asm_assemble(src: @u8, len: u64, file: u64, mode: u64, org: i64, out: @u8, cap: u64) -> bool in any
proc asm_out_len() -> u64, asm_symbol_count(), asm_symbol_name(i) -> name id, asm_symbol_value(i) -> i64
proc asm_fixup_count(), asm_fixup_pos(i), asm_fixup_kind(i) (FIX_REL with asm_fixup_end(i), FIX_ABS with asm_fixup_size(i)), asm_fixup_symbol(i) -> name id, asm_fixup_addend(i) -> i64
```

Same dialect (`bits`, `org`, `db`..`dq`, `times`, `equ`, `align`, labels,
local labels, expressions, `extern` references through the hook), same
two passes, same error texts with line numbers through `diag`. Test
`kernel/tamxl/tests/asm_test.tmxl`: the programs of `seed/src/asm/tests.rs`,
every error case, and `boot/stage1.asm` and `boot/stage2.asm` embedded and
assembled at 0x7C00 and 0x7E00 with their bytes compared against the
seed's output (`tamxlc build --no-kernel` writes them into the image; store
the expected bytes in the test as literals).

### Manifest and image writer (`kernel/tamxl/manifest.tmxl`, `kernel/tamxl/image.tmxl`, agent D)

Port of `seed/src/manifest.rs` (the TOML subset: `[section]`, `key =
"string"`, `key = 123` / `0x..`, `key = ["a", "b"]`, quoted keys,
comments) and `seed/src/image/mod.rs`:

```
proc manifest_parse(text: @u8, len: u64) -> bool in any
proc manifest_string(section: str, key: str, ref: @u64) -> bool in any     -- string reference
proc manifest_int(section: str, key: str, value: @u64) -> bool in any
proc manifest_int_or(section: str, key: str, default: u64) -> u64 in any
proc manifest_list_count(section: str, key: str) -> u64 in any, manifest_list_item(section: str, key: str, i: u64) -> u64 (string reference)
proc manifest_pair_count(section: str) -> u64, manifest_pair_key(section: str, i: u64) -> u64, manifest_pair_value(section: str, i: u64) -> u64
proc image_build(stage1: @u8, stage1_len: u64, stage2: @u8, stage2_len: u64, stage2_sectors: u64, kernel: @u8, kernel_len: u64, out: @u8, cap: u64) -> u64 in any   -- bytes written, 0 on error
```

Tests port the seed's manifest and image tests and parse the real
`tamxos.toml` (embedded).

## Round 3 – code generator and build driver

### Code generator (`kernel/tamxl/gen.tmxl`, agent A)

Port of `seed/src/lang/codegen.rs` over the checker's tables and node
annotations, emitting through `x86_encode` into the caller's buffer:

```
const ENTRY_BOOT: u64 = 0, ENTRY_HOST: u64 = 1
proc gen_program(load_address: u64, stack_size: u64, entry: u64, out: @u8, cap: u64) -> bool in any
proc gen_blob_len() -> u64 in any          -- text, rodata and data; bss follows in memory
proc gen_text_size() -> u64 in any
proc gen_bss_size() -> u64 in any
proc gen_reloc_count() -> u64 in any       -- absolute 64-bit fields: (position in the blob, target offset from the blob start)
proc gen_reloc_pos(i: u64) -> u64 in any
proc gen_reloc_target(i: u64) -> u64 in any
proc gen_symbol_count() -> u64, gen_symbol_name(i) -> u64 (string reference), gen_symbol_value(i) -> u64   -- sorted by value like the seed: procs, "name.stub", "blob.N", statics, "bss_start", "stack_top"
```

Same structure as the seed: the `Gen` state (code position, fixups,
proc and stub offsets, labels and label references per procedure, local
offsets, parameter count, loop stack, epilogue label), `emit`, `emit_rip`,
`emit_call`, `new_label`/`bind`/`jmp`/`jcc`/`resolve_labels`, `mov_imm`,
`normalize`, `emit_entry` (both entry kinds, byte for byte), `gen_proc`
(asm procedures through `asm_assemble` in 64-bit mode at org 0 with
`asm_is_extern` answering for proc and static names, fixups carried over
with the base added; errors located at the proc's file and line plus the
body-relative line), `emit_stub` (the error-code vectors 8, 10, 11, 12,
13, 14, 17, 21, 29, 30), `symbol_by_name`, `param_mem`/`local_mem`,
`gen_block`, `gen_stmt` (every statement, the `for` loop with the signed
or unsigned compare), `storage_type`, `local_type`, `space_of`, `load`
(port widths, big-endian `xchg`/`bswap`, `movsxd` for i32), `store`,
`gen_addr` (constant index folding), `gen_expr` (folded constants first,
blobs, names, places, unary, cast and trust normalization), `gen_binary`
(short-circuit logic, `cqo`/`idiv` for signed, `sar` for signed shifts,
the condition codes), `gen_call`, `gen_intrinsic` (all fifteen), and
`finish` (blob layout: text, 8-byte alignment, blobs with an 8-byte
length prefix each, statics with bytes, blob, proc, handler table and
kernel_end initializers, 16-byte alignment, bss with 8-byte alignment per
static, the stack after a 16-byte alignment, symbols, fixup resolution
with "32-bit absolute fixup out of range", `patch_entry_bss_count` with
"bss too large"). No listing.

The capacities are in the table of [Capacities and peak use](#capacities-and-peak-use).

### Code generator test (`kernel/tamxl/tests/gen_test.tmxl`)

Two kinds of checks: (1) byte comparison with the seed: snippets compiled
with `ENTRY_HOST` whose expected bytes come from the seed (a scratch Rust
tool on the seed library that prints `Output.blob` for a snippet; store
the bytes as `str` literals), covering the entry stub, a procedure with
locals and parameters, every statement kind, every binary operator signed
and unsigned, loads and stores of every width and space (port, mmio,
big-endian), calls through names and pointers, intrinsics, string blobs,
static initializers of every kind, a handler stub with and without an
error code, and an asm proc with an extern reference; (2) execution: the
host harness maps the test's bss executable, so a snippet compiled with
`ENTRY_HOST` into a static buffer can be run in-process: apply the
relocations with the buffer's address (`trust u64 &buf[0]`), cast the
buffer start to `proc() -> u64` with `trust` and call it; check the
returned value for arithmetic, loops, records, arrays, calls, string
length, `for` with a signed range, and nested procedure pointers. A
differential check over the kernel (hash of the seed's blob and symbols
against the port's) is strongly recommended, as in the earlier rounds.

### Build driver (`kernel/tamxl/build.tmxl`, lead) and the shell command `build`

```
static build_write : proc(@u8, u64, @u8, u64) -> bool = build_write_unset   -- (name, len, data, n): writes a file, replacing it
proc build_run(manifest: @u8, len: u64) -> bool in any
proc build_image_len(), build_kernel_len(), build_kernel_sectors(), build_text_size(), build_bss_size()
```

`build_run` mirrors `run_build`/`compile_kernel` in `seed/src/build.rs`
without the `[generated]` step (embedded files come through `embed_read`):
reads the manifest through `src_read`, assembles stage 1 at 0x7C00 and
stage 2 at 0x7E00 in 16-bit mode (fixups are an error: "boot code cannot
reference external symbols"), loads, checks and generates the kernel
(`load_address`, `stack_size`, `sources`, `ENTRY_BOOT`), builds the image
with `image_build` and writes it under the manifest's `image.out` name
through `build_write`. Static buffers: 4 MiB for the kernel blob, 4 MiB
and 128 KiB for the image. The shell command `build <manifest>` prints the seed's
two report lines (`kernel: N procedures, M statics, text T bytes, blob B
bytes, bss S bytes, K trust casts` and `wrote <name> (<bytes> bytes: stage1
512, stage2 <n> sectors, kernel <k> sectors)`).

### Self-hosting test (`scripts/selfhost-test.ps1`, lead)

Uploads `tamxos.toml`, `boot/*.asm` and the `.tmxl` tree with `scp -O -r`,
runs `build tamxos.toml` on TamXOs, downloads `tamxos.img` and compares it
byte for byte with `build/tamxos.img` from the local seed build of the
same tree with the same `.env`.

## Notes from later rounds

- M87a (1.8.0, ADR 0129): the code generator is a lowering in
  `kernel/tamxl/gen.tmxl` and an x86 emitter in
  `kernel/tamxl/gen_x86.tmxl`, as the seed's is in
  `seed/src/lang/codegen/` ([m87-design.md](m87-design.md)).
- M87c (1.8.2, ADR 0131): `gen_emit.tmxl` switches between the x86
  emitter (`gx_`, `gen_x86.tmxl`) and the AArch64 one (`ga_`,
  `gen_a64.tmxl`) by `gen_target`.
