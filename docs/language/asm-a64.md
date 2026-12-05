# The AArch64 assembler dialect

Both assemblers (`seed/src/asm/`, ported as `kernel/tamxl/asm.tmxl`)
take AArch64 source too, on top of the AArch64 encoder (`seed/src/a64/`,
`kernel/tamxl/a64.tmxl`, ADR 0127). The syntax follows Arm's assembler
syntax with TamXL's comments and literals. This page describes what
differs from the x86 dialect of [asm.md](asm.md): the operands, the
mnemonics, how names are read and how `asm proc` bodies are checked for
aarch64 (ADR 0128).

## Where it is used

| Input | Origin | External symbols |
| --- | --- | --- |
| `asm proc` body in a build for `aarch64` | 0, the start of the procedure | the program's procedures and statics |
| the aarch64 loader `[image] loader` (`boot/a64.asm`) | `[image] base` | none |

The checker of either compiler assembles every `asm proc` body when it
checks for `aarch64` (`tamxlc check --target aarch64`, a manifest with
`[kernel] target = "aarch64"`) and reports its errors; the bytes are
dropped in a check and placed by the code generator in a build (M87).
The seed offers the dialect as `asm::assemble_a64`, the compiler in
TamXL as `asm_assemble_a64`; both assemble the loader of an aarch64
image with it (M88a, ADR 0132).

## Assembly model

- As in the x86 dialect: two passes, labels as `origin + offset`, local
  labels after the last global one, a listing line per source line.
- Every instruction is one 32-bit word, little-endian; the first pass
  counts four bytes per instruction, the second encodes.
- Lines, comments (`--`), numbers, strings, `$`, `$$`, expressions and
  the directives `org`, `align`, `db`, `dw`, `dd`, `dq`, `times` and
  `equ` are those of [asm.md](asm.md). `bits` is "bits is an x86
  directive"; `rep` and `lock` are no prefixes here.
- `#` and `!` are punctuation of this dialect.

## Operands

| Operand | Syntax |
| --- | --- |
| general registers | `x0` … `x30`, `w0` … `w30`, `sp`, `wsp`, `xzr`, `wzr` |
| floating-point registers | `s0` … `s31`, `d0` … `d31`, `q0` … `q31` |
| immediate | `#expr`; `#0.0` is 0 for `fcmp` |
| shift | `lsl #n`, `lsr #n`, `asr #n`, `ror #n` after a register or an immediate |
| extend | `uxtb`, `uxth`, `uxtw`, `uxtx`, `sxtb`, `sxth`, `sxtw`, `sxtx`, each with an optional `#n` |
| memory | `[xn]`, `[xn, #off]`, `[xn, #off]!` (writeback before), `[xn], #off` (writeback after), `[xn, xm]`, `[xn, xm, lsl #n]`, `[xn, wm, uxtw #n]`, `[xn, wm, sxtw]`, `[xn, xm, sxtx]`; `sp` may be the base |
| target | a label or expression (`b .loop`, `bl helper`, `adr x0, table + 8`), or `#address` |
| condition | `eq`, `ne`, `hs` (`cs`), `lo` (`cc`), `mi`, `pl`, `vs`, `vc`, `hi`, `ls`, `ge`, `lt`, `gt`, `le`, `al`, `nv` |
| system register | a name (`sctlr_el1`, `currentel`, `cntpct_el0`, …) or `s<op0>_<op1>_c<n>_c<m>_<op2>` |
| PState field | `daifset`, `daifclr`, `spsel` |
| barrier option | `sy`, `st`, `ld`, `ish`, `ishst`, `ishld`, `nsh`, `nshst`, `nshld`, `osh`, `oshst`, `oshld`, or `#n` |
| operation | `vmalle1`, `vae1`, `alle2`, … of `tlbi`; `civac`, `zva`, … of `dc`; `iallu`, `ivau`, … of `ic`; `s1e1r`, … of `at` |

- Immediates need `#`: `mov x0, 5` is "immediates are written with '#'".
- The register names and the shift and extend names are reserved; a
  label cannot have them.
- Names are read by the mnemonic and the operand's position: the last
  operand of `csel`, `csinc`, `csinv` and `csneg`, the second of `cset`
  and `csetm` and the third of `cinc` and `cneg` are conditions; the
  second operand of `mrs` and the first of `msr` a system register (or
  a PState field for `msr`); the first operand of `dsb`, `dmb` and `isb`
  a barrier option; the first of `tlbi`, `dc`, `ic` and `at` an
  operation of that mnemonic. A name elsewhere is "unknown operand
  'x'".
- Targets are the first operand of `b`, `bl` and `b.<cond>`, the second
  of `cbz`, `cbnz`, `adr`, `adrp`, `ldr` and `ldrsw` (the literal form),
  the third of `tbz` and `tbnz`. A target is an address; the assembler
  turns it into the offset from the instruction, for `adrp` into the
  offset between the 4 KiB pages.
- System registers and the operations are written in lower case.

## Mnemonics

| Group | Mnemonics |
| --- | --- |
| arithmetic | `add` `adds` `sub` `subs` `cmp` `cmn` `neg` `negs` |
| moves | `mov` `movz` `movn` `movk` |
| logic | `and` `ands` `orr` `eor` `bic` `bics` `orn` `eon` `tst` `mvn` |
| shifts and bit fields | `lsl` `lsr` `asr` `ror` `ubfm` `sbfm` `ubfx` `sbfx` `ubfiz` `sbfiz` `uxtb` `uxth` `sxtb` `sxth` `sxtw` `extr` |
| addresses | `adr` `adrp` |
| multiply and divide | `madd` `msub` `mul` `smulh` `umulh` `udiv` `sdiv` |
| conditional select | `csel` `csinc` `csinv` `csneg` `cset` `csetm` `cinc` `cneg` |
| bits | `clz` `rbit` `rev` `rev16` `rev32` |
| loads and stores | `ldr` `str` `ldrb` `strb` `ldrh` `strh` `ldrsb` `ldrsh` `ldrsw` `ldur` `stur` `ldurb` `sturb` `ldurh` `sturh` `ldursb` `ldursh` `ldursw` `ldp` `stp` |
| exclusive and ordered | `ldxr` `stxr` `ldaxr` `stlxr` and their `b` and `h` forms, `ldar` `stlr` `ldarb` `stlrb` `ldarh` `stlrh` `clrex` |
| branches | `b` `bl` `b.<cond>` `cbz` `cbnz` `tbz` `tbnz` `br` `blr` `ret` |
| hints and barriers | `nop` `yield` `wfe` `wfi` `sev` `sevl` `isb` `dsb` `dmb` |
| exceptions and system | `svc` `hvc` `smc` `brk` `eret` `mrs` `msr` `tlbi` `dc` `ic` `at` |
| floating point | `fmov` `fadd` `fsub` `fmul` `fdiv` `fneg` `fabs` `fsqrt` `fcmp` `fcvt` `scvtf` `ucvtf` `fcvtzs` `fcvtzu` |

`b.cond` is `b.` with a condition, `b.cs` and `b.cc` included. The forms
the encoder chooses, its ranges and its refusals are on the design page
[m86-design.md](../kernel/m86-design.md).

```
start:
    mov x0, #0x10
.loop:
    subs x0, x0, #1
    b.ne .loop
    stp x29, x30, [sp, #-16]!
    mrs x1, currentel
    dsb ish
    ldp x29, x30, [sp], #16
    ret
```

## External symbols

In an `asm proc` body the names of the program's procedures and statics
are external symbols. A target may name one (`bl helper`, `b.eq done`,
`cbz x0, fail`, `adr x0, table + 8`, `adrp x0, table`, `ldr x1, value`),
and so may `dq` (`dq helper`); any other operand gives "external symbols
are only allowed as targets and in data". The assembler records a fixup
with the field the word holds (`B26`, `B19`, `B14`, `Adr`, `Adrp`) or,
for `dq`, an absolute value; the code generator of M87 resolves them.

## asm proc bodies for aarch64

The checker assembles the body after it has collected the procedures and
statics, at origin 0, for its errors. The code generator assembles it
again at its offset in the code, so `align` counts from the code's
start, the image's load address on a 4 KiB boundary (M88c, ADR 0134);
the vector table of `kernel/arch/a64/vectors.tmxl` needs `align 2048`.
A body follows the calling convention of compiled procedures
([codegen.md](codegen.md#aarch64)). Errors carry the line as in the x86
dialect: `file:L (asm proc name):N: message` in the seed, the line in
the file in the compiler in TamXL. `handler` stays x86-64 only; the
exception vectors of aarch64 are an `asm proc`. A body that names no
static and no procedure of the program, such as one that reads
CNTVCT_EL0 or drops the TLB, may be called from `core`, `worker` and
every domain, as the x86 code reaches `cpu` intrinsics (M89a, ADR
0135).

## Errors

Besides the messages of [asm.md](asm.md#errors) and those of the
encoder (after the instruction in the seed, after the mnemonic in the
compiler in TamXL):

| Message | Cause |
| --- | --- |
| `bits is an x86 directive` | `bits` in AArch64 source |
| `immediates are written with '#'` | a number without `#` |
| `unknown operand 'x'` | a name that is no register and not read as a condition, system register, barrier option or operation here |
| `unknown condition 'x'` | a condition operand that is none |
| `unknown system register 'x'` | neither a name nor `s3_0_c15_c2_0` |
| `unknown barrier option 'x'` / `barrier option out of range` | `dsb whenever`, `dsb #16` |
| `unknown operation 'x'` | not an operation of this mnemonic (`dc iallu`) |
| `lsl needs an amount` | a shift without `#n` |
| `external symbols are only allowed as targets and in data` | `add x0, x1, #counter` |
| `expected a base register, found …` | `[#8]`, `[counter]` |
| `expected '#' or an index register, found …` | `[x1, 8]` |
| `expected an extend, found 'x'` | `[x1, x2, lsr #3]` |
| `writeback needs an offset` | `[x1]!` |

See also: [asm.md](asm.md) · [checker.md](checker.md#targets) ·
[m86-design.md](../kernel/m86-design.md)
