# Der Assembler-Dialekt

*Deutsche Fassung von [docs/language/asm.md](../../language/asm.md); das englische Original ist maßgeblich.*

TamXOs hat einen eigenen Assembler (`seed/src/asm/`, portiert als
`kernel/tamxl/asm.tmxl`) auf einem eigenen x86-Encoder (`seed/src/x86/`). Er
assembliert den Boot-Code (`boot/stage1.asm`, `boot/stage2.asm`) und die
Rümpfe von `asm proc`-Deklarationen. Die Syntax ist der Intel-Syntax von
NASM nahe, mit den Kommentaren und Literalen von TamXL. Diese Seite
beschreibt Zeilen, Labels, Direktiven, Ausdrücke, Operanden, die Mnemonics
und wie `asm proc`-Rümpfe mit dem Rest des Programms verbunden sind; der
AArch64-Dialekt auf demselben Assembler steht in [asm-a64.md](asm-a64.md).

## Wo er verwendet wird

| Eingabe | Modus am Anfang | Origin | Externe Symbole |
| --- | --- | --- | --- |
| `boot/stage1.asm` | 16 Bit | `0x7C00` | keine; jeder Name muss in der Datei definiert sein |
| `boot/stage2.asm` | 16 Bit | `0x7E00` | keine |
| `asm proc`-Rumpf | 64 Bit | 0, der Anfang der Prozedur | die Prozeduren und Statics des Programms |

`bits` kann den Modus innerhalb einer Datei wechseln; Stage 2 geht von 16
über 32 auf 64 Bit.

## Assemblierungsmodell

- Zwei Durchläufe über den Quelltext: Der erste vermisst jede Zeile, der
  zweite gibt Bytes aus. Ein Label ist `origin + offset` der Stelle, die es
  markiert.
- Instruktionsgrößen hängen nie von Label-Werten ab: Ein Operand, der sich auf
  ein Label bezieht, wird immer in voller Größe kodiert, und jedes `jmp`,
  `jcc` und `call` zu einem Label benutzt eine 32-Bit-Verschiebung (16 Bit
  im 16-Bit-Modus). Es gibt keine kurzen Sprünge.
- Für jede Quellzeile wird eine Listing-Zeile geschrieben: Adresse, bis zu
  acht Bytes in Hex und der Quelltext. `tamxlc build` sammelt sie in
  `build/tamxos.lst`.

## Zeilen

Eine Zeile enthält beliebig viele Labels, gefolgt von höchstens einem
Element: einer Direktive, einer Datendefinition oder einer Instruktion. `--`
beginnt einen Kommentar bis zum Zeilenende, wie in TamXL.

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

- Bezeichner bestehen aus Buchstaben, Ziffern, `_` und `.` und beginnen nicht
  mit einer Ziffer: `start`, `.loop`, `start.loop`.
- Zahlen werden wie in TamXL geschrieben: dezimal, `0x`-hexadezimal,
  `0b`-binär, mit `_` als Trenner. Ein Zeichenliteral `'A'` ist die Zahl 65.
- Strings `"..."` sind in `db` erlaubt und benutzen die Escapes von TamXL
  ([lexical.md](lexical.md#escape-sequenzen)).
- `$` ist die Adresse der aktuellen Zeile, `$$` der Origin der Sektion (der
  vom Build oder vom letzten `org` gesetzte Wert).
- Satzzeichen: `<< >> + - * / % & | ^ ~ ( ) [ ] , :`. Im Assembler ist `^`
  das exklusive Oder.

## Labels und Symbole

- `name:` definiert ein globales Label; es wird zugleich das Präfix für
  lokale Labels.
- `.name:` definiert ein lokales Label, dessen voller Name `global.name` für
  das letzte globale Label darüber lautet (`start.loop`). Ein Verweis auf
  `.name` wird gegen dasselbe globale Label aufgelöst, sodass sich lokale
  Namen unter verschiedenen globalen wiederholen können.
- Labels dürfen vor ihrer Definition verwendet werden, in Instruktionen und
  in Daten.
- Ein zweimal definiertes Label ergibt „duplicate label 'x'“.
- In einem `asm proc`-Rumpf sind alle Labels privat für diesen Rumpf. Ohne
  globales Label im Rumpf behalten lokale Labels ihren nackten Namen
  (`.next`).

## Direktiven

| Direktive | Wirkung |
| --- | --- |
| `bits 16`, `bits 32`, `bits 64` | wählt den Kodierungsmodus für die folgenden Zeilen |
| `org expr` | setzt den Origin: die Adresse des aktuellen Offsets wird `expr` |
| `align n` | füllt mit Nullbytes, bis die Adresse ein Vielfaches von `n` ist |
| `db items`, `dw items`, `dd items`, `dq items` | gibt Little-Endian-Werte zu 1, 2, 4 oder 8 Byte aus; Strings nur mit `db` |
| `times n item` | wiederholt ein Element (Daten oder eine Instruktion) `n`-mal |
| `name equ expr` | definiert ein konstantes Symbol |

- `org`, `bits`, `align` und die Anzahl von `times` brauchen Werte, die
  bekannt sind, wenn die Zeile erreicht wird („this value must be known here;
  forward references are not allowed“).
- Ein `equ`-Symbol muss vor seiner ersten Verwendung definiert sein und einen
  bekannten Wert haben; es darf kein anderes Symbol verdecken.
- Datenwerte müssen in ihre Größe passen: `db` nimmt -128 bis 255, `dw` -32768
  bis 65535, `dd` den vorzeichenbehafteten und vorzeichenlosen 32-Bit-Bereich
  („value 300 does not fit in 1 bytes“).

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

## Ausdrücke

Ausdrücke werden in vorzeichenbehafteter 64-Bit-Arithmetik ausgewertet.
Vorrang von niedrig nach hoch, alle binären Operatoren linksassoziativ:

| Stufe | Operatoren |
| --- | --- |
| 1 | `\|` |
| 2 | `^` |
| 3 | `&` |
| 4 | `<<` `>>` (logische Verschiebung) |
| 5 | `+` `-` |
| 6 | `*` `/` `%` |
| 7 | unär `-` `~` `+` |

Operanden sind Zahlen, Symbole, `$`, `$$` und eingeklammerte Ausdrücke. Der
Vorrang folgt C, nicht TamXL: `PD0 + 0x1000 | 3` ist
`(PD0 + 0x1000) | 3`. Ein externes Symbol (eine Prozedur oder ein Static des
Programms in einem `asm proc`) darf nur durch `+` und `-` mit einer Konstante
kombiniert werden, als `symbol + k` oder `symbol - k`.

## Operanden

| Operand | Syntax |
| --- | --- |
| 64-Bit-Register | `rax rcx rdx rbx rsp rbp rsi rdi r8` ... `r15` |
| 32-Bit-Register | `eax ecx edx ebx esp ebp esi edi r8d` ... `r15d` |
| 16-Bit-Register | `ax cx dx bx sp bp si di r8w` ... `r15w` |
| 8-Bit-Register | `al cl dl bl ah ch dh bh spl bpl sil dil r8b` ... `r15b` |
| Segmentregister | `es cs ss ds fs gs` |
| Steuerregister | `cr0` ... `cr4` |
| Immediate | ein beliebiger Ausdruck |
| Speicher | `[base + index * scale + disp]`, jeder Teil optional; `scale` ist 1, 2, 4 oder 8 und darf auch zuerst stehen (`4 * rcx`) |
| RIP-relativ | `[rip + label]`, `[rip + static + 8]` |
| Größe | `byte`, `word`, `dword`, `qword` vor einem Speicheroperanden |
| Far-Zeiger | `seg:offset` für `jmp`; `jmp dword 0x08:pm_start` benutzt im 16-Bit-Modus einen 32-Bit-Offset |

Das Größen-Schlüsselwort ist nötig, wenn kein Register die Operandengröße
festlegt: `mov dword [BOOT_INFO + 12], 0`. Die Register `r8`–`r15` und
`spl`–`dil` brauchen den 64-Bit-Modus. `ah`–`bh` lassen sich nicht mit einem
REX-Präfix kombinieren.

## Mnemonics

| Gruppe | Mnemonics |
| --- | --- |
| Datenbewegung | `mov` (einschließlich Segment- und Steuerregister) `movzx` `movsx` `movsxd` `lea` `xchg` (Register oder ein Register mit Speicher) `push` `pop` |
| Arithmetik und Logik | `add` `adc` `sub` `sbb` `and` `or` `xor` `cmp` `test` `inc` `dec` `neg` `not` |
| Multiplikation und Division | `mul` `imul` (ein, zwei oder drei Operanden) `div` `idiv` `cwd` `cdq` `cqo` |
| Verschiebungen | `shl` (Alias `sal`) `shr` `sar`; Zähler `cl` oder ein Immediate 0–63 |
| Byte-Reihenfolge | `bswap` (32- oder 64-Bit-Register) |
| Kontrollübergabe | `jmp` `call` `ret` (optional mit Immediate) `jcc` `retf` (Alias `retfq`) `jmpf` `iret` (Aliase `iretq`, `iretd`) `int` `int3` |
| Bedingungen | `setcc` auf einem Byte-Operanden |
| Strings | `movsb` `stosb` `lodsb` `rep movsb` `rep stosb` `rep movsq` `rep stosq` |
| E/A | `in` `out` (Port in `dx` oder ein Immediate 0–255; Akkumulator `al`/`ax`/`eax`) |
| Atomares | `cmpxchg` `xadd` (Register oder Speicher, dann ein Register) `mfence`; das Präfix `lock` vor `add` `or` `and` `sub` `xor` `inc` `dec` `not` `neg` `cmpxchg` `xadd` |
| System | `hlt` `cli` `sti` `cld` `std` `pause` `nop` `lgdt` `lidt` `invlpg` `rdmsr` `wrmsr` `cpuid` `rdtsc` |
| Virtualisierung (nur im 64-Bit-Modus) | `vmxon` `vmptrld` `vmclear` (ein Qword im Speicher) `vmread` (Register oder Speicher, dann das Register des Felds) `vmwrite` (das Register des Felds, dann Register oder Speicher), alle 64 Bit; `invept` (ein 64-Bit-Register, dann Speicher) `vmlaunch` `vmresume` `vmxoff` `vmcall` |
| FPU-Zustand | `fxsave` `fxrstor` (512 Bytes im Speicher, ohne Größe geschrieben, auf 16 Bytes ausgerichtet) |

Bedingungscodes für `jcc` und `setcc`: `o no b c nae ae nb nc e z ne nz be
na a nbe s ns p pe np po l nge ge nl le ng g nle`, wie in `jz`, `jnc`,
`setge`.

Modusabhängige Kodierungen: Im 64-Bit-Modus ist `iret` gleich `iretq` und
`retf` gleich `retfq`; ein direktes Far-`jmp seg:offset` gibt es nur im 16-
und 32-Bit-Modus („direct far jumps are not available in 64-bit mode“). `rep`
wird nur vor den vier oben aufgeführten String-Instruktionen akzeptiert,
`lock` nur vor den elf oben aufgeführten Instruktionen und nur mit einem
Speicherziel („lock needs a memory destination“), wie in
`lock cmpxchg [rdi], rcx`.

## asm proc-Rümpfe

Ein `asm proc`-Rumpf wird im 64-Bit-Modus bei Origin 0 assembliert und dort
in den Text gelegt, wo ihn die Deklaration der Prozedur hinstellt.

- Die Namen aller Prozeduren und Statics des Programms sind externe Symbole.
  Der Code-Generator trägt die Verweise nach dem Layout ein: `call name` und
  `jmp name` (relativ), `[rip + name]` (RIP-relativ) sowie `dq name` oder
  `mov rax, name` (eine absolute 64-Bit-Adresse, aus der Ladeadresse
  berechnet und vom Host-Runner umgesetzt). Konstanten und Lokale sind nicht
  sichtbar; für Zahlen `equ` benutzen.
- Die Aufrufkonvention ist die der übersetzten Prozeduren: Argumente auf dem
  Stack (beim Einsprung das letzte bei `[rsp + 8]`, das erste bei
  `[rsp + 8 * n]`), Ergebnis in `rax`, `rbp` und `rsp` erhalten, `ret` ohne
  die Argumente zu entfernen
  ([codegen.md](codegen.md#aufrufkonvention)).
- Fehler in einem Rumpf werden als `file:L (asm proc name):N: message`
  gemeldet, wobei `L` die Zeile des Kopfes und `N` die Zeile im Rumpf ist,
  ab 1 gezählt.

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

Die asm procs des Kernels liegen unter `kernel/arch/x86/` und bis M85d in
den Dateien des Hypervisors; darunter `gdt_reload_segments` in `gdt.tmxl`
(lädt die Segmentregister und `cs` mit einem Far-Return neu),
`trigger_breakpoint` in `exceptions.tmxl` (ein `int3` für den Selbsttest),
`arch_run_call` in `switch.tmxl` (wechselt auf den Stack eines Programms,
sichert den Rückkehrkontext, zu dem ein Fault zurückläuft, und ruft das
Programm auf) und `run_trap` daneben (hält eine Grenzverletzung fest und
läuft zu diesem Kontext zurück).

## Fehler

Assembler-Fehler nennen die Zeile (`file:N: message` bei Boot-Dateien).
Typische Meldungen:

| Meldung | Ursache |
| --- | --- |
| `unknown instruction 'movx'` | nicht in der Mnemonic-Tabelle |
| `unsupported operand combination` | der Encoder hat keine Form für diese Operanden |
| `operand size mismatch: byte versus dword` | ein Größen-Schlüsselwort und ein Register widersprechen sich |
| `immediate 300 does not fit a byte operand` | Immediate zu groß für die Operandengröße |
| `a size keyword must be followed by a memory operand` | `dword 5` |
| `undefined symbol 'x'` | ein Name, der weder Label noch `equ` noch externes Symbol ist |
| `duplicate label 'x'` / `duplicate symbol 'x'` | ein zweimal definiertes Label oder `equ` |
| `'X' must be defined before use` | ein `equ`-Symbol, das oberhalb seiner Definition verwendet wird |
| `this value must be known here; forward references are not allowed` | ein Vorwärtsverweis in `org`, `bits`, `align` oder `times` |
| `external symbols only allow + and -` | z. B. `counter * 2` |
| `value 300 does not fit in 1 bytes` | Datenwert zu groß |
| `strings are only allowed with db` | ein String in `dw`, `dd` oder `dq` |
| `jump target ... out of range` | ein Sprung über den Verschiebungsbereich hinaus |
| `register r8 needs 64-bit mode` | ein 64-Bit- oder erweitertes Register in 16- oder 32-Bit-Code |

Siehe auch: [declarations.md](declarations.md#asm-proc) ·
[codegen.md](codegen.md) · [lexical.md](lexical.md#asm-proc-rümpfe) ·
`docs/boot/protocol.md`
