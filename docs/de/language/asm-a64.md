# Der AArch64-Assembler-Dialekt

*Deutsche Fassung von [docs/language/asm-a64.md](../../language/asm-a64.md); das englische Original ist maßgeblich.*

Beide Assembler (`seed/src/asm/`, portiert als `kernel/tamxl/asm.tmxl`)
nehmen auch AArch64-Quelltext, auf dem AArch64-Encoder (`seed/src/a64/`,
`kernel/tamxl/a64.tmxl`, ADR 0127). Die Syntax folgt der
Assembler-Syntax von Arm mit den Kommentaren und Literalen von TamXL.
Diese Seite beschreibt, was sich vom x86-Dialekt aus [asm.md](asm.md)
unterscheidet: die Operanden, die Mnemonics, wie Namen gelesen werden
und wie `asm proc`-Rümpfe für aarch64 geprüft werden (ADR 0128).

## Wo er benutzt wird

| Eingabe | Ursprung | Externe Symbole |
| --- | --- | --- |
| Rumpf eines `asm proc` in einem Build für `aarch64` | 0, der Anfang der Prozedur | die Prozeduren und Statics des Programms |
| der aarch64-Lader `[image] loader` (`boot/a64.asm`) | `[image] base` | keine |

Der Checker jedes der beiden Compiler assembliert jeden `asm proc`-Rumpf,
wenn er für `aarch64` prüft (`tamxlc check --target aarch64`, ein
Manifest mit `[kernel] target = "aarch64"`), und meldet seine Fehler;
die Bytes verfallen in einer Prüfung, und in einem Build setzt sie der
Codegenerator ein (M87). Der Seed bietet den Dialekt als
`asm::assemble_a64`, der Compiler in TamXL als `asm_assemble_a64`;
beide assemblieren damit den Lader eines aarch64-Image (M88a, ADR 0132).

## Assemblier-Modell

- Wie im x86-Dialekt: zwei Durchläufe, Labels als `Ursprung + Versatz`,
  lokale Labels nach dem letzten globalen, eine Listing-Zeile je
  Quellzeile.
- Jeder Befehl ist ein 32-Bit-Wort, Little Endian; der erste Durchlauf
  zählt vier Bytes je Befehl, der zweite kodiert.
- Zeilen, Kommentare (`--`), Zahlen, Zeichenketten, `$`, `$$`, Ausdrücke
  und die Direktiven `org`, `align`, `db`, `dw`, `dd`, `dq`, `times` und
  `equ` sind die aus [asm.md](asm.md). `bits` ergibt „bits is an x86
  directive“; `rep` und `lock` sind hier keine Präfixe.
- `#` und `!` sind Satzzeichen dieses Dialekts.

## Operanden

| Operand | Syntax |
| --- | --- |
| Allzweckregister | `x0` … `x30`, `w0` … `w30`, `sp`, `wsp`, `xzr`, `wzr` |
| Gleitkommaregister | `s0` … `s31`, `d0` … `d31`, `q0` … `q31` |
| Direktwert | `#Ausdruck`; `#0.0` ist 0 für `fcmp` |
| Verschiebung | `lsl #n`, `lsr #n`, `asr #n`, `ror #n` nach einem Register oder Direktwert |
| Erweiterung | `uxtb`, `uxth`, `uxtw`, `uxtx`, `sxtb`, `sxth`, `sxtw`, `sxtx`, jeweils mit optionalem `#n` |
| Speicher | `[xn]`, `[xn, #off]`, `[xn, #off]!` (Rückschreiben davor), `[xn], #off` (Rückschreiben danach), `[xn, xm]`, `[xn, xm, lsl #n]`, `[xn, wm, uxtw #n]`, `[xn, wm, sxtw]`, `[xn, xm, sxtx]`; `sp` darf die Basis sein |
| Ziel | ein Label oder Ausdruck (`b .loop`, `bl helper`, `adr x0, table + 8`) oder `#Adresse` |
| Bedingung | `eq`, `ne`, `hs` (`cs`), `lo` (`cc`), `mi`, `pl`, `vs`, `vc`, `hi`, `ls`, `ge`, `lt`, `gt`, `le`, `al`, `nv` |
| Systemregister | ein Name (`sctlr_el1`, `currentel`, `cntpct_el0`, …) oder `s<op0>_<op1>_c<n>_c<m>_<op2>` |
| PState-Feld | `daifset`, `daifclr`, `spsel` |
| Barrieren-Option | `sy`, `st`, `ld`, `ish`, `ishst`, `ishld`, `nsh`, `nshst`, `nshld`, `osh`, `oshst`, `oshld` oder `#n` |
| Operation | `vmalle1`, `vae1`, `alle2`, … von `tlbi`; `civac`, `zva`, … von `dc`; `iallu`, `ivau`, … von `ic`; `s1e1r`, … von `at` |

- Direktwerte brauchen `#`: `mov x0, 5` ergibt „immediates are written
  with '#'“.
- Die Registernamen und die Namen der Verschiebungen und Erweiterungen
  sind reserviert; ein Label kann sie nicht tragen.
- Namen werden nach Mnemonik und Position des Operanden gelesen: Der
  letzte Operand von `csel`, `csinc`, `csinv` und `csneg`, der zweite von
  `cset` und `csetm` und der dritte von `cinc` und `cneg` sind
  Bedingungen; der zweite Operand von `mrs` und der erste von `msr` ein
  Systemregister (bei `msr` auch ein PState-Feld); der erste Operand von
  `dsb`, `dmb` und `isb` eine Barrieren-Option; der erste von `tlbi`,
  `dc`, `ic` und `at` eine Operation dieser Mnemonik. Ein Name anderswo
  ergibt „unknown operand 'x'“.
- Ziele sind der erste Operand von `b`, `bl` und `b.<cond>`, der zweite
  von `cbz`, `cbnz`, `adr`, `adrp`, `ldr` und `ldrsw` (die Form mit
  Literal), der dritte von `tbz` und `tbnz`. Ein Ziel ist eine Adresse;
  der Assembler macht daraus den Versatz vom Befehl aus, bei `adrp` den
  Versatz zwischen den 4-KiB-Seiten.
- Systemregister und Operationen werden klein geschrieben.

## Mnemonics

| Gruppe | Mnemonics |
| --- | --- |
| Arithmetik | `add` `adds` `sub` `subs` `cmp` `cmn` `neg` `negs` |
| Bewegen | `mov` `movz` `movn` `movk` |
| Logik | `and` `ands` `orr` `eor` `bic` `bics` `orn` `eon` `tst` `mvn` |
| Verschiebungen und Bitfelder | `lsl` `lsr` `asr` `ror` `ubfm` `sbfm` `ubfx` `sbfx` `ubfiz` `sbfiz` `uxtb` `uxth` `sxtb` `sxth` `sxtw` `extr` |
| Adressen | `adr` `adrp` |
| Multiplizieren und Dividieren | `madd` `msub` `mul` `smulh` `umulh` `udiv` `sdiv` |
| Bedingte Auswahl | `csel` `csinc` `csinv` `csneg` `cset` `csetm` `cinc` `cneg` |
| Bits | `clz` `rbit` `rev` `rev16` `rev32` |
| Laden und Speichern | `ldr` `str` `ldrb` `strb` `ldrh` `strh` `ldrsb` `ldrsh` `ldrsw` `ldur` `stur` `ldurb` `sturb` `ldurh` `sturh` `ldursb` `ldursh` `ldursw` `ldp` `stp` |
| Exklusiv und geordnet | `ldxr` `stxr` `ldaxr` `stlxr` und ihre Formen mit `b` und `h`, `ldar` `stlr` `ldarb` `stlrb` `ldarh` `stlrh` `clrex` |
| Sprünge | `b` `bl` `b.<cond>` `cbz` `cbnz` `tbz` `tbnz` `br` `blr` `ret` |
| Hinweise und Barrieren | `nop` `yield` `wfe` `wfi` `sev` `sevl` `isb` `dsb` `dmb` |
| Ausnahmen und System | `svc` `hvc` `smc` `brk` `eret` `mrs` `msr` `tlbi` `dc` `ic` `at` |
| Gleitkomma | `fmov` `fadd` `fsub` `fmul` `fdiv` `fneg` `fabs` `fsqrt` `fcmp` `fcvt` `scvtf` `ucvtf` `fcvtzs` `fcvtzu` |

`b.cond` ist `b.` mit einer Bedingung, `b.cs` und `b.cc` eingeschlossen.
Welche Formen der Encoder wählt, seine Reichweiten und was er abweist,
steht auf der Designseite [m86-design.md](../kernel/m86-design.md).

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

## Externe Symbole

In einem `asm proc`-Rumpf sind die Namen der Prozeduren und Statics des
Programms externe Symbole. Ein Ziel darf eines nennen (`bl helper`,
`b.eq done`, `cbz x0, fail`, `adr x0, table + 8`, `adrp x0, table`,
`ldr x1, value`), ebenso `dq` (`dq helper`); jeder andere Operand ergibt
„external symbols are only allowed as targets and in data“. Der
Assembler hält einen Fixup mit dem Feld des Worts fest (`B26`, `B19`,
`B14`, `Adr`, `Adrp`) oder, bei `dq`, einen absoluten Wert; der
Codegenerator von M87 löst sie auf.

## asm proc-Rümpfe für aarch64

Der Checker assembliert den Rumpf, nachdem er die Prozeduren und Statics
gesammelt hat, beim Ursprung 0, für seine Fehler. Der Codegenerator
assembliert ihn noch einmal an seinem Versatz im Code, also zählt
`align` vom Anfang des Codes, der Ladeadresse des Image auf einer
4-KiB-Grenze (M88c, ADR 0134); die Vektortabelle von
`kernel/arch/a64/vectors.tmxl` braucht `align 2048`. Ein Rumpf folgt
der Aufrufkonvention übersetzter Prozeduren
([codegen.md](codegen.md#aarch64)). Fehler tragen die Zeile wie im
x86-Dialekt: `file:L (asm proc name):N: message` im Seed, die Zeile in
der Datei im Compiler in TamXL. `handler` bleibt nur für x86-64; die
Ausnahmevektoren von aarch64 sind ein `asm proc`. Ein Rumpf, der kein
Static und keine Prozedur des Programms nennt, etwa einer, der CNTVCT_EL0
liest oder den TLB leert, darf aus `core`, `worker` und jeder Domain
gerufen werden, so wie der x86-Code `cpu`-Intrinsics erreicht (M89a, ADR
0135).

## Fehler

Neben den Meldungen aus [asm.md](asm.md#fehler) und denen des Encoders
(nach dem Befehl im Seed, nach der Mnemonik im Compiler in TamXL):

| Meldung | Ursache |
| --- | --- |
| `bits is an x86 directive` | `bits` in AArch64-Quelltext |
| `immediates are written with '#'` | eine Zahl ohne `#` |
| `unknown operand 'x'` | ein Name, der kein Register ist und hier nicht als Bedingung, Systemregister, Barrieren-Option oder Operation gelesen wird |
| `unknown condition 'x'` | ein Bedingungs-Operand, der keine ist |
| `unknown system register 'x'` | weder ein Name noch `s3_0_c15_c2_0` |
| `unknown barrier option 'x'` / `barrier option out of range` | `dsb whenever`, `dsb #16` |
| `unknown operation 'x'` | keine Operation dieser Mnemonik (`dc iallu`) |
| `lsl needs an amount` | eine Verschiebung ohne `#n` |
| `external symbols are only allowed as targets and in data` | `add x0, x1, #counter` |
| `expected a base register, found …` | `[#8]`, `[counter]` |
| `expected '#' or an index register, found …` | `[x1, 8]` |
| `expected an extend, found 'x'` | `[x1, x2, lsr #3]` |
| `writeback needs an offset` | `[x1]!` |

Siehe auch: [asm.md](asm.md) · [checker.md](checker.md#ziele) ·
[m86-design.md](../kernel/m86-design.md)
