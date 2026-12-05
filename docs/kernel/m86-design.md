# M86 – An AArch64 encoder and assembler in both compilers (1.7.0 to 1.7.1)

The third round of [roadmap 8](../roadmap8.md): both compilers learn to
encode AArch64. M86a brings the encoder (ADR 0127), M86b the assembler
dialect on top of it (ADR 0128). M86 is reached with 1.7.1.

## M86a – The encoder (1.7.0)

### Files

| File | Holds |
| --- | --- |
| `seed/src/a64/types.rs` | `Reg`, `FReg`, `Cond`, `ShiftKind`, `ExtendKind`, `Index`, `Mem`, `PState`, `Operand`, `Mn`, the tables `SYSREGS` and `SYSOPS` and the barrier names |
| `seed/src/a64/encode.rs` | `encode`, `Encoded`, `RelKind`, `patch`, `bitmask` |
| `seed/src/a64/text.rs` | `text`, the instruction as the listing and errors write it |
| `seed/src/a64/tests.rs` | `canon`, the forms that decode under another name, the rejected forms, bitmasks, fields and names |
| `kernel/tamxl/a64.tmxl` | the port: `A64Operand`, `A64Encoded`, `a64_encode`, `a64_patch`, `a64_bitmask`, the name tables and lookups |
| `kernel/tamxl/tests/a64_test.tmxl` | every vector and rejected form of `tests.rs` |
| `scripts/a64-decode-test.ps1` | the check of `canon` against QEMU's decoder |
| `docker/Dockerfile` | `qemu-system-arm` beside `qemu-system-x86` |

### Operands

- A general register is a number with a width; number 31 is `sp` or
  `wsp` where the field means the stack pointer and `xzr` or `wzr` where
  it means zero. The encoder checks which one a field takes ("sp is not
  allowed here", "the zero register is not allowed here").
- Floating-point registers are `s`, `d` and `q`; arithmetic takes `s`
  and `d`, loads, stores and pairs take all three.
- A memory operand has an x base or `sp` and an offset (`[x1, #8]`),
  an offset with writeback before (`[sp, #-16]!`) or after
  (`[sp], #16`) the access, or an index register with an extend
  (`[x1, x2, lsl #3]`, `[x1, w2, sxtw #2]`); `lsl` is `uxtx` with an x
  index.
- A PC-relative operand is a byte offset from the instruction, for
  `adrp` the offset between the pages; the listing writes it `$+n`.
- System registers are op0:op1:CRn:CRm:op2 in 16 bits; 61 have names,
  every other one is written `s3_0_c15_c2_0`. The operations of `tlbi`,
  `dc`, `ic` and `at` are op1:CRn:CRm:op2 in 14 bits; 34 have names, and
  each knows whether it takes a register.

### Forms and choices

- `mov xd, #imm` takes `movz` when one 16-bit chunk is set, else `movn`
  when one chunk of the complement is set, else `orr` with a bitmask,
  else it fails ("immediate needs movz and movk"); the code generator
  builds wider constants from `movz` and `movk` itself.
- `mov` between registers is `orr` with the zero register, or `add
  #0` when `sp` takes part. `add` and `sub` with a register beside `sp`
  take the extended form with `uxtx` (`uxtw` for w registers).
- `add #imm` takes 0 to 4095, or a multiple of 4096 up to 4095 × 4096
  with `lsl #12`; there is no automatic `sub` for negative values.
- Logical immediates are rotated runs of ones in an element of 2, 4,
  8, 16, 32 or 64 bits (`bitmask`); 0 and all ones are none.
- `ldr` and `str` take the scaled 12-bit offset when the offset is a
  non-negative multiple of the access size below 4096 of them, else the
  unscaled 9-bit one (`ldur`, -256 to 255). `ldur` and its relatives
  take only the unscaled form.
- An index's shift is 0 or the log2 of the access size; for bytes an
  explicit `lsl #0` sets the S bit, as the usual assemblers do.
- Exclusive and acquire/release accesses take only a base register; the
  status register of `stxr` is a w register that differs from the
  others.
- `tbz` and `tbnz` take bits 0 to 31 with w registers and bits from 32
  only with x registers.

### Rules

- One word per instruction, little-endian; `encode` appends four bytes,
  `a64_encode` writes them at `out` when `cap` holds four.
- `RelKind` names the field of a PC-relative word: `B26` (`b`, `bl`),
  `B19` (`b.cond`, `cbz`, `cbnz`, `ldr` literal), `B14` (`tbz`, `tbnz`),
  `Adr`, `Adrp`. `patch` replaces the field and checks range and
  alignment as `encode` does.
- The seed's errors carry the instruction's text, the TamXL port's the
  mnemonic ("add: registers of different widths"); both use the same
  messages.
- `a64.tmxl` is a portable file: it uses only `strings.tmxl` and
  `diag.tmxl`, nothing in the kernel uses it yet, and the split test
  checks it for aarch64.

### Limits

- No LSE atomics, no SIMD beyond the scalar `s`, `d` and `q` forms
  above, no `fmov` with an immediate, no `bfm`, `bfi` and `bfxil`, no
  conditional compare; M87 adds what its emitter needs.
- No automatic negation of immediates and no literal pools.

### Tests

- `seed/src/a64/tests.rs`: `canonical_vectors` (260 words in the form
  QEMU prints them), `forms_that_decode_under_another_name` (35),
  `rejected_forms` (100), `bitmask_immediates`, `relative_fields`
  (fields and `patch`), `names_round_trip`.
- `kernel/tamxl/tests/a64_test.tmxl`: the same 395 vectors and rejected
  forms, written from `tests.rs` by a scratch tool, then bitmasks,
  fields, patching, lookups, errors and the output capacity.
- `scripts/a64-decode-test.ps1`: the seed dumps `canon`, QEMU's monitor
  disassembles the words in a stopped `virt` machine at `0x40200000`
  (its device tree lies at the start of RAM), and every line must match
  the encoder's text after case, spacing, number bases and branch
  targets are evened out. One wrong word fails the script; one wrong
  word or message fails either compiler's test.
- Tier 1 with the core set, since `docker/` changed.

## M86b – The assembler dialect (1.7.1)

The dialect is specified in [asm-a64.md](../language/asm-a64.md).

### Files

| File | Holds |
| --- | --- |
| `seed/src/asm/lexer.rs` | `#` and `!` as punctuation |
| `seed/src/asm/parser.rs` | `parse(tokens, a64)`, `parse_operand_a64`, `parse_mem_a64`, `is_modifier`, the AArch64 kinds of `OperandAst` |
| `seed/src/asm/mod.rs` | `assemble_a64`, `do_instr_a64`, `convert_a64`, `FixupKind::A64` |
| `seed/src/asm/tests_a64.rs` | the program, the operand forms, external symbols, errors, `roundtrip` |
| `seed/src/a64/types.rs` | `sysreg_parse` for names and the generic form |
| `seed/src/lang/sema.rs` | `assemble_a64_bodies` after `collect_statics` |
| `kernel/tamxl/asm.tmxl` | the port: `asm_assemble_a64`, `aspr_parse_operand_a64`, `aspr_parse_mem_a64`, `asm_convert_a64`, `asm_do_instr_a64`, `FIX_A64_BASE` |
| `kernel/tamxl/a64.tmxl` | `a64_sysreg_parse` |
| `kernel/tamxl/check.tmxl` | `ck_assemble_a64`, `ck_is_extern` after `ck_collect_statics` |
| `scripts/a64-decode-test.ps1` | the round trip of QEMU's text through the seed's assembler |

### Parsing and converting

- The parser runs in one of two modes; the AArch64 one reads `[`, `#`,
  registers, floating-point registers and shift or extend names itself
  and leaves any other operand as an expression. After `[xn]` a `, #`
  makes the operand post-indexed; `!` after `]` needs an offset.
- `convert_a64` (`asm_convert_a64`) gives an expression its meaning from
  the mnemonic and the position: a target (relative to the
  instruction, between pages for `adrp`, a fixup for an external
  symbol), a condition, a system register or PState field, a barrier
  option or an operation; a name anywhere else is an unknown operand, a
  number without `#` an error.
- Pass 1 converts too, so forward references to `equ` symbols and
  unknown names behave as in the x86 dialect, then counts four bytes;
  pass 2 encodes and records the fixup with the field the encoder
  reports.
- `#0.0` reaches the parser as the number 0 and the name `.0`; after
  `#` the parser drops that name.

### The checkers

- Both checkers assemble every `asm proc` body for aarch64 right after
  collecting procedures and statics, with their names as external
  symbols; the first error stops the check. The seed's message carries
  `file:L (asm proc name):N`, the TamXL port's the line in the file
  (`proc_line + diag_error_line`, as `gen_asm_proc` places x86 errors).
- The TamXL checker assembles into a buffer of 16 KiB that it then
  forgets; a run program refuses `asm proc` first, as before.

### Limits

- No `:lo12:` relocations and no literal pools; the forms of M87's
  emitter and its static addresses decide them.
- No AArch64 boot files yet; M88 brings the first and a directive or
  manifest entry for the dialect.
- System registers and operations are written in lower case.

### Tests

- `seed/src/asm/tests_a64.rs`: a program with labels, local labels, data,
  `align`, `dq` and `equ`; 72 operand forms against known words; nine
  external symbols with their fixups; 22 errors with their texts.
- `seed/src/lang/sema_tests.rs` `aarch64_assembles_asm_procs`: a body
  with a static, a call and a local label passes; an x86 body, an
  undefined symbol and an encoder error fail at their lines; x86 still
  accepts the x86 body.
- `kernel/tamxl/tests/asm_test.tmxl` 590 to 799: the same program, forms,
  fixups and errors, written from `tests_a64.rs` by a scratch tool.
- `kernel/tamxl/tests/check_test.tmxl` 5204, 5212 to 5215: the seed's
  cases; without the call of `ck_assemble_a64`, 5212 fails.
- `scripts/a64-decode-test.ps1`: QEMU's text of the 260 canonical words
  assembles back to the same words through `roundtrip`.
- The whole suite with the SeaBIOS start, as the last step of M86.
