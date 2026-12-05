# The assembler dialect

TamXOs has its own assembler (`seed/src/asm/`, ported as
`kernel/tamxl/asm.tmxl`) on top of its own x86 encoder (`seed/src/x86/`). It
assembles the boot code (`boot/stage1.asm`, `boot/stage2.asm`) and the
bodies of `asm proc` declarations. The syntax is close to NASM's Intel
syntax, with TamXL's comments and literals. This page describes lines,
labels, directives, expressions, operands, the mnemonics and how `asm proc`
bodies connect to the rest of the program; the AArch64 dialect on the same
assembler is in [asm-a64.md](asm-a64.md).

## Where it is used

| Input | Mode at start | Origin | External symbols |
| --- | --- | --- | --- |
| `boot/stage1.asm` | 16-bit | `0x7C00` | none; every name must be defined in the file |
| `boot/stage2.asm` | 16-bit | `0x7E00` | none |
| `asm proc` body | 64-bit | 0, the start of the procedure | the program's procedures and statics |

`bits` may switch the mode inside a file; stage 2 goes from 16 to 32 to
64 bits.

## Assembly model

- Two passes over the source: the first measures every line, the second
  emits bytes. A label is `origin + offset` of the place it marks.
- Instruction sizes never depend on label values: an operand that refers to
  a label is always encoded at full size, and every `jmp`, `jcc` and `call`
  to a label uses a 32-bit displacement (16-bit in 16-bit mode). There are
  no short jumps.
- A listing line is written for every source line: address, up to eight
  bytes in hex and the source text. `tamxlc build` collects it in
  `build/tamxos.lst`.

## Lines

A line holds any number of labels followed by at most one item: a
directive, a data definition or an instruction. `--` starts a comment that
runs to the end of the line, as in TamXL.

```
start:
    cli
    xor ax, ax
.next:
    lodsb
    or al, al
    jz .halt
msg_fail: db "TamXOs: stage 2 read failed", 0
```

## Tokens

- Identifiers consist of letters, digits, `_` and `.`, and do not start
  with a digit: `start`, `.loop`, `start.loop`.
- Numbers are written as in TamXL: decimal, `0x` hex, `0b` binary, with
  `_` separators. A character literal `'A'` is the number 65.
- Strings `"..."` are allowed in `db` and use TamXL's escapes
  ([lexical.md](lexical.md#escape-sequences)).
- `$` is the address of the current line, `$$` the origin of the section
  (the value set by the build or the last `org`).
- Punctuation: `<< >> + - * / % & | ^ ~ ( ) [ ] , :`. In the assembler `^`
  is exclusive or.

## Labels and symbols

- `name:` defines a global label; it also becomes the prefix for local
  labels.
- `.name:` defines a local label whose full name is `global.name` for the
  last global label above it (`start.loop`). A reference to `.name`
  resolves against the same global label, so local names can repeat under
  different globals.
- Labels may be used before they are defined, in instructions and in data.
- Defining a label twice is "duplicate label 'x'".
- In an `asm proc` body all labels are private to that body. Without a
  global label in the body, local labels keep their bare name (`.next`).

## Directives

| Directive | Effect |
| --- | --- |
| `bits 16`, `bits 32`, `bits 64` | selects the encoding mode for the following lines |
| `org expr` | sets the origin: the address of the current offset becomes `expr` |
| `align n` | pads with zero bytes until the address is a multiple of `n` |
| `db items`, `dw items`, `dd items`, `dq items` | emits 1-, 2-, 4- or 8-byte little-endian values; strings only with `db` |
| `times n item` | repeats one item (data or an instruction) `n` times |
| `name equ expr` | defines a constant symbol |

- `org`, `bits`, `align` and the count of `times` need values that are known
  when the line is reached ("this value must be known here; forward
  references are not allowed").
- An `equ` symbol must be defined before its first use and have a known
  value; it may not shadow another symbol.
- Data values must fit their size: `db` takes -128 to 255, `dw` -32768 to
  65535, `dd` the signed and unsigned 32-bit range ("value 300 does not fit
  in 1 bytes").

```
STAGE2_LOAD equ 0x7E00
align 4
dap:
    db 0x10
    db 0
times 0x1F8 - ($ - $$) db 0
kernel_sectors: dd 0
dw 0xAA55
```

## Expressions

Expressions are evaluated in 64-bit signed arithmetic. Precedence from
lowest to highest, all binary operators left-associative:

| Level | Operators |
| --- | --- |
| 1 | `\|` |
| 2 | `^` |
| 3 | `&` |
| 4 | `<<` `>>` (logical shift) |
| 5 | `+` `-` |
| 6 | `*` `/` `%` |
| 7 | unary `-` `~` `+` |

Operands are numbers, symbols, `$`, `$$` and parenthesized expressions. The
precedence follows C, not TamXL: `PD0 + 0x1000 | 3` is
`(PD0 + 0x1000) | 3`. An external symbol (a procedure or static of the
program in an `asm proc`) may only be combined with a constant by `+` and
`-`, as `symbol + k` or `symbol - k`.

## Operands

| Operand | Syntax |
| --- | --- |
| 64-bit registers | `rax rcx rdx rbx rsp rbp rsi rdi r8` ... `r15` |
| 32-bit registers | `eax ecx edx ebx esp ebp esi edi r8d` ... `r15d` |
| 16-bit registers | `ax cx dx bx sp bp si di r8w` ... `r15w` |
| 8-bit registers | `al cl dl bl ah ch dh bh spl bpl sil dil r8b` ... `r15b` |
| segment registers | `es cs ss ds fs gs` |
| control registers | `cr0` ... `cr4` |
| immediate | any expression |
| memory | `[base + index * scale + disp]`, any part optional; `scale` is 1, 2, 4 or 8 and may also be written first (`4 * rcx`) |
| RIP-relative | `[rip + label]`, `[rip + static + 8]` |
| size | `byte`, `word`, `dword`, `qword` before a memory operand |
| far pointer | `seg:offset` for `jmp`; `jmp dword 0x08:pm_start` uses a 32-bit offset in 16-bit mode |

The size keyword is needed when no register fixes the operand size:
`mov dword [BOOT_INFO + 12], 0`. Registers `r8`–`r15` and `spl`–`dil` need
64-bit mode. `ah`–`bh` cannot be combined with a REX prefix.

## Mnemonics

| Group | Mnemonics |
| --- | --- |
| data movement | `mov` (including segment and control registers) `movzx` `movsx` `movsxd` `lea` `xchg` (registers or a register with memory) `push` `pop` |
| arithmetic and logic | `add` `adc` `sub` `sbb` `and` `or` `xor` `cmp` `test` `inc` `dec` `neg` `not` |
| multiply and divide | `mul` `imul` (one, two or three operands) `div` `idiv` `cwd` `cdq` `cqo` |
| shifts | `shl` (alias `sal`) `shr` `sar`; count `cl` or an immediate 0–63 |
| byte order | `bswap` (32- or 64-bit register) |
| control transfer | `jmp` `call` `ret` (optionally with an immediate) `jcc` `retf` (alias `retfq`) `jmpf` `iret` (aliases `iretq`, `iretd`) `int` `int3` |
| conditions | `setcc` on a byte operand |
| strings | `movsb` `stosb` `lodsb` `rep movsb` `rep stosb` `rep movsq` `rep stosq` |
| I/O | `in` `out` (port in `dx` or an immediate 0–255; accumulator `al`/`ax`/`eax`) |
| atomics | `cmpxchg` `xadd` (register or memory, then a register) `mfence`; the prefix `lock` before `add` `or` `and` `sub` `xor` `inc` `dec` `not` `neg` `cmpxchg` `xadd` |
| system | `hlt` `cli` `sti` `cld` `std` `pause` `nop` `lgdt` `lidt` `invlpg` `rdmsr` `wrmsr` `cpuid` `rdtsc` |
| virtualization (64-bit mode only) | `vmxon` `vmptrld` `vmclear` (a qword in memory) `vmread` (register or memory, then the field's register) `vmwrite` (the field's register, then a register or memory), all 64-bit; `invept` (a 64-bit register, then memory) `vmlaunch` `vmresume` `vmxoff` `vmcall` |
| FPU state | `fxsave` `fxrstor` (512 bytes in memory, written without a size, 16-byte aligned) |

Condition codes for `jcc` and `setcc`: `o no b c nae ae nb nc e z ne nz be
na a nbe s ns p pe np po l nge ge nl le ng g nle`, as in `jz`, `jnc`,
`setge`.

Mode-dependent encodings: in 64-bit mode `iret` is `iretq` and `retf` is
`retfq`; a direct far `jmp seg:offset` exists only in 16- and 32-bit mode
("direct far jumps are not available in 64-bit mode"). `rep` is accepted
only before the four string instructions listed above, `lock` only before
the eleven instructions listed above and only with a memory destination
("lock needs a memory destination"), as in `lock cmpxchg [rdi], rcx`.

## asm proc bodies

An `asm proc` body is assembled in 64-bit mode at origin 0 and placed in
the text where the procedure's declaration puts it.

- The names of all procedures and statics of the program are external
  symbols. The code generator patches the references after layout:
  `call name` and `jmp name` (relative), `[rip + name]` (RIP-relative), and
  `dq name` or `mov rax, name` (an absolute 64-bit address computed from the
  load address and relocated by the host runner). Constants and locals are
  not visible; use `equ` for numbers.
- The calling convention is the one of compiled procedures: arguments on
  the stack (last at `[rsp + 8]`, first at `[rsp + 8 * n]` on entry), result
  in `rax`, `rbp` and `rsp` preserved, `ret` without popping the arguments
  ([codegen.md](codegen.md#calling-convention)).
- Errors in a body are reported as `file:L (asm proc name):N: message`,
  where `L` is the line of the header and `N` the line within the body,
  counting from 1.

```
static counter: u64 = 10

proc double(v: u64) -> u64 in any
    return v * 2
end

-- Returns (a - b + counter) * 2, calling back into TamXL.
asm proc sub_add(a: u64, b: u64) -> u64
STEP equ 1
    mov rax, [rsp + 16]       -- a
    sub rax, [rsp + 8]        -- b
    add rax, [rip + counter]
    push rax
    call double
    add rsp, 8
    jmp .done
    times 3 nop
.done:
    add rax, STEP - 1
    ret
end
```

The kernel's asm procs live under `kernel/arch/x86/` and, until M85d, in
the hypervisor's files; among them `gdt_reload_segments` in `gdt.tmxl`
(reloads the segment registers and `cs` with a far return),
`trigger_breakpoint` in `exceptions.tmxl` (an `int3` for the self-test),
`arch_run_call` in `switch.tmxl` (switches to a program's stack, saves the
return context that a fault unwinds to, and calls the program) and
`run_trap` next to it (records a bounds fault and unwinds to that
context).

## Errors

Assembler errors name the line (`file:N: message` for boot files). Typical
messages:

| Message | Cause |
| --- | --- |
| `unknown instruction 'movx'` | not in the mnemonic table |
| `unsupported operand combination` | the encoder has no form for these operands |
| `operand size mismatch: byte versus dword` | a size keyword or register disagrees |
| `immediate 300 does not fit a byte operand` | immediate too large for the operand size |
| `a size keyword must be followed by a memory operand` | `dword 5` |
| `undefined symbol 'x'` | a name that is neither a label, an `equ` nor an external symbol |
| `duplicate label 'x'` / `duplicate symbol 'x'` | a label or `equ` defined twice |
| `'X' must be defined before use` | an `equ` symbol used above its definition |
| `this value must be known here; forward references are not allowed` | a forward reference in `org`, `bits`, `align` or `times` |
| `external symbols only allow + and -` | e.g. `counter * 2` |
| `value 300 does not fit in 1 bytes` | data value too large |
| `strings are only allowed with db` | a string in `dw`, `dd` or `dq` |
| `jump target ... out of range` | a branch beyond the displacement range |
| `register r8 needs 64-bit mode` | a 64-bit or extended register in 16- or 32-bit code |

See also: [declarations.md](declarations.md#asm-proc) ·
[codegen.md](codegen.md) · [lexical.md](lexical.md#asm-proc-bodies) ·
`docs/boot/protocol.md`
