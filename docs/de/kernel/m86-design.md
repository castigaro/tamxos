# M86 – Ein AArch64-Encoder und -Assembler in beiden Compilern (1.7.0 bis 1.7.1)

Die dritte Runde der [Roadmap 8](../roadmap8.md): Beide Compiler lernen,
AArch64 zu kodieren. M86a bringt den Encoder (ADR 0127), M86b den
Assembler-Dialekt darauf (ADR 0128). M86 ist mit 1.7.1 erreicht.

## M86a – Der Encoder (1.7.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/a64/types.rs` | `Reg`, `FReg`, `Cond`, `ShiftKind`, `ExtendKind`, `Index`, `Mem`, `PState`, `Operand`, `Mn`, die Tabellen `SYSREGS` und `SYSOPS` und die Barrieren-Namen |
| `seed/src/a64/encode.rs` | `encode`, `Encoded`, `RelKind`, `patch`, `bitmask` |
| `seed/src/a64/text.rs` | `text`, der Befehl, wie Listing und Fehler ihn schreiben |
| `seed/src/a64/tests.rs` | `canon`, die Formen, die unter anderem Namen dekodieren, die abgewiesenen Formen, Bitmasken, Felder und Namen |
| `kernel/tamxl/a64.tmxl` | die Portierung: `A64Operand`, `A64Encoded`, `a64_encode`, `a64_patch`, `a64_bitmask`, die Namenstabellen und Nachschlagefunktionen |
| `kernel/tamxl/tests/a64_test.tmxl` | jeder Vektor und jede abgewiesene Form aus `tests.rs` |
| `scripts/a64-decode-test.ps1` | die Prüfung von `canon` gegen den Decoder von QEMU |
| `docker/Dockerfile` | `qemu-system-arm` neben `qemu-system-x86` |

### Operanden

- Ein Allzweckregister ist eine Nummer mit einer Breite; Nummer 31 ist
  `sp` oder `wsp`, wo das Feld den Stapelzeiger meint, und `xzr` oder
  `wzr`, wo es null meint. Der Encoder prüft, welches ein Feld nimmt
  („sp is not allowed here“, „the zero register is not allowed here“).
- Gleitkommaregister sind `s`, `d` und `q`; Arithmetik nimmt `s` und
  `d`, Laden, Speichern und Paare nehmen alle drei.
- Ein Speicheroperand hat eine x-Basis oder `sp` und einen Versatz
  (`[x1, #8]`), einen Versatz mit Rückschreiben vor (`[sp, #-16]!`) oder
  nach (`[sp], #16`) dem Zugriff oder ein Indexregister mit Erweiterung
  (`[x1, x2, lsl #3]`, `[x1, w2, sxtw #2]`); `lsl` ist `uxtx` mit einem
  x-Index.
- Ein PC-relativer Operand ist ein Byteversatz vom Befehl aus, bei
  `adrp` der Versatz zwischen den Seiten; das Listing schreibt ihn `$+n`.
- Systemregister sind op0:op1:CRn:CRm:op2 in 16 Bit; 61 haben Namen,
  jedes andere schreibt sich `s3_0_c15_c2_0`. Die Operationen von
  `tlbi`, `dc`, `ic` und `at` sind op1:CRn:CRm:op2 in 14 Bit; 34 haben
  Namen, und jede weiß, ob sie ein Register nimmt.

### Formen und Entscheidungen

- `mov xd, #imm` nimmt `movz`, wenn ein 16-Bit-Stück gesetzt ist, sonst
  `movn`, wenn ein Stück des Komplements gesetzt ist, sonst `orr` mit
  einer Bitmaske, sonst scheitert es („immediate needs movz and movk“);
  breitere Konstanten baut der Codegenerator selbst aus `movz` und
  `movk`.
- `mov` zwischen Registern ist `orr` mit dem Nullregister oder `add
  #0`, wenn `sp` beteiligt ist. `add` und `sub` mit einem Register neben
  `sp` nehmen die erweiterte Form mit `uxtx` (`uxtw` bei w-Registern).
- `add #imm` nimmt 0 bis 4095 oder ein Vielfaches von 4096 bis
  4095 × 4096 mit `lsl #12`; ein automatisches `sub` für negative Werte
  gibt es nicht.
- Logische Direktwerte sind rotierte Folgen von Einsen in einem Element
  von 2, 4, 8, 16, 32 oder 64 Bit (`bitmask`); 0 und lauter Einsen sind
  keine.
- `ldr` und `str` nehmen den skalierten 12-Bit-Versatz, wenn der Versatz
  ein nicht negatives Vielfaches der Zugriffsgröße unter 4096 davon ist,
  sonst den unskalierten 9-Bit-Versatz (`ldur`, -256 bis 255). `ldur`
  und seine Verwandten nehmen nur die unskalierte Form.
- Die Verschiebung eines Index ist 0 oder der Zweierlogarithmus der
  Zugriffsgröße; bei Bytes setzt ein ausdrückliches `lsl #0` das S-Bit,
  wie es die üblichen Assembler tun.
- Exklusive und Acquire/Release-Zugriffe nehmen nur ein Basisregister;
  das Statusregister von `stxr` ist ein w-Register, das sich von den
  anderen unterscheidet.
- `tbz` und `tbnz` nehmen die Bits 0 bis 31 mit w-Registern und Bits ab
  32 nur mit x-Registern.

### Regeln

- Ein Wort je Befehl, Little Endian; `encode` hängt vier Bytes an,
  `a64_encode` schreibt sie nach `out`, wenn `cap` vier fasst.
- `RelKind` benennt das Feld eines PC-relativen Worts: `B26` (`b`,
  `bl`), `B19` (`b.cond`, `cbz`, `cbnz`, `ldr` mit Literal), `B14`
  (`tbz`, `tbnz`), `Adr`, `Adrp`. `patch` ersetzt das Feld und prüft
  Reichweite und Ausrichtung wie `encode`.
- Die Fehler des Seeds tragen den Text des Befehls, die der Portierung
  in TamXL die Mnemonik („add: registers of different widths“); beide
  benutzen dieselben Meldungen.
- `a64.tmxl` ist eine portable Datei: Sie benutzt nur `strings.tmxl` und
  `diag.tmxl`, nichts im Kernel benutzt sie bisher, und der Split-Test
  prüft sie für aarch64.

### Grenzen

- Keine LSE-Atomics, kein SIMD über die skalaren `s`-, `d`- und
  `q`-Formen oben hinaus, kein `fmov` mit Direktwert, kein `bfm`, `bfi`
  und `bfxil`, kein bedingtes Vergleichen; M87 ergänzt, was sein Emitter
  braucht.
- Kein automatisches Negieren von Direktwerten und keine Literal-Pools.

### Tests

- `seed/src/a64/tests.rs`: `canonical_vectors` (260 Wörter in der Form,
  in der QEMU sie ausgibt), `forms_that_decode_under_another_name` (35),
  `rejected_forms` (100), `bitmask_immediates`, `relative_fields` (Felder
  und `patch`), `names_round_trip`.
- `kernel/tamxl/tests/a64_test.tmxl`: dieselben 395 Vektoren und
  abgewiesenen Formen, von einem Hilfswerkzeug aus `tests.rs`
  geschrieben, dann Bitmasken, Felder, Patchen, Nachschlagen, Fehler und
  die Kapazität der Ausgabe.
- `scripts/a64-decode-test.ps1`: Der Seed gibt `canon` aus, der Monitor
  von QEMU disassembliert die Wörter in einer angehaltenen
  `virt`-Maschine bei `0x40200000` (ihr Gerätebaum liegt am Anfang des
  RAM), und jede Zeile muss nach Angleichen von Groß- und
  Kleinschreibung, Leerraum, Zahlenbasen und Sprungzielen dem Text des
  Encoders gleichen. Ein falsches Wort lässt das Skript scheitern; ein
  falsches Wort oder eine falsche Meldung lässt den Test jedes der
  beiden Compiler scheitern.
- Stufe 1 mit dem Kernsatz, weil sich `docker/` geändert hat.

## M86b – Der Assembler-Dialekt (1.7.1)

Der Dialekt ist in [asm-a64.md](../language/asm-a64.md) beschrieben.

### Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/asm/lexer.rs` | `#` und `!` als Satzzeichen |
| `seed/src/asm/parser.rs` | `parse(tokens, a64)`, `parse_operand_a64`, `parse_mem_a64`, `is_modifier`, die AArch64-Arten von `OperandAst` |
| `seed/src/asm/mod.rs` | `assemble_a64`, `do_instr_a64`, `convert_a64`, `FixupKind::A64` |
| `seed/src/asm/tests_a64.rs` | das Programm, die Operandenformen, externe Symbole, Fehler, `roundtrip` |
| `seed/src/a64/types.rs` | `sysreg_parse` für Namen und die generische Form |
| `seed/src/lang/sema.rs` | `assemble_a64_bodies` nach `collect_statics` |
| `kernel/tamxl/asm.tmxl` | die Portierung: `asm_assemble_a64`, `aspr_parse_operand_a64`, `aspr_parse_mem_a64`, `asm_convert_a64`, `asm_do_instr_a64`, `FIX_A64_BASE` |
| `kernel/tamxl/a64.tmxl` | `a64_sysreg_parse` |
| `kernel/tamxl/check.tmxl` | `ck_assemble_a64`, `ck_is_extern` nach `ck_collect_statics` |
| `scripts/a64-decode-test.ps1` | der Rückweg von QEMUs Text durch den Assembler des Seeds |

### Parsen und Umsetzen

- Der Parser läuft in einem von zwei Modi; der für AArch64 liest `[`,
  `#`, Register, Gleitkommaregister und Namen von Verschiebungen und
  Erweiterungen selbst und lässt jeden anderen Operanden als Ausdruck
  stehen. Nach `[xn]` macht ein `, #` den Operanden nachindiziert; `!`
  nach `]` braucht einen Versatz.
- `convert_a64` (`asm_convert_a64`) gibt einem Ausdruck seine Bedeutung
  nach Mnemonik und Position: ein Ziel (relativ zum Befehl, zwischen
  Seiten bei `adrp`, ein Fixup bei einem externen Symbol), eine
  Bedingung, ein Systemregister oder PState-Feld, eine Barrieren-Option
  oder eine Operation; ein Name anderswo ist ein unbekannter Operand,
  eine Zahl ohne `#` ein Fehler.
- Auch Durchlauf 1 setzt um, damit Vorwärtsverweise auf `equ`-Symbole
  und unbekannte Namen sich wie im x86-Dialekt verhalten, und zählt dann
  vier Bytes; Durchlauf 2 kodiert und hält den Fixup mit dem Feld fest,
  das der Encoder meldet.
- `#0.0` erreicht den Parser als Zahl 0 und Name `.0`; nach `#` wirft der
  Parser diesen Namen weg.

### Die Checker

- Beide Checker assemblieren jeden `asm proc`-Rumpf für aarch64 direkt
  nach dem Sammeln der Prozeduren und Statics, mit deren Namen als
  externen Symbolen; der erste Fehler beendet die Prüfung. Die Meldung
  des Seeds trägt `file:L (asm proc name):N`, die der Portierung in
  TamXL die Zeile in der Datei (`proc_line + diag_error_line`, wie
  `gen_asm_proc` x86-Fehler setzt).
- Der Checker in TamXL assembliert in einen Puffer von 16 KiB, den er
  danach vergisst; ein Run-Programm weist `asm proc` wie bisher zuerst
  zurück.

### Grenzen

- Keine `:lo12:`-Relokationen und keine Literal-Pools; darüber
  entscheiden die Formen des Emitters von M87 und seine Adressen der
  Statics.
- Noch keine AArch64-Boot-Dateien; M88 bringt die erste und eine
  Direktive oder einen Manifest-Eintrag für den Dialekt.
- Systemregister und Operationen werden klein geschrieben.

### Tests

- `seed/src/asm/tests_a64.rs`: ein Programm mit Labels, lokalen Labels,
  Daten, `align`, `dq` und `equ`; 72 Operandenformen gegen bekannte
  Wörter; neun externe Symbole mit ihren Fixups; 22 Fehler mit ihren
  Texten.
- `seed/src/lang/sema_tests.rs` `aarch64_assembles_asm_procs`: ein Rumpf
  mit einem Static, einem Aufruf und einem lokalen Label geht durch; ein
  x86-Rumpf, ein undefiniertes Symbol und ein Encoder-Fehler scheitern
  in ihren Zeilen; x86 nimmt den x86-Rumpf weiter an.
- `kernel/tamxl/tests/asm_test.tmxl` 590 bis 799: dasselbe Programm,
  dieselben Formen, Fixups und Fehler, von einem Hilfswerkzeug aus
  `tests_a64.rs` geschrieben.
- `kernel/tamxl/tests/check_test.tmxl` 5204, 5212 bis 5215: die Fälle des
  Seeds; ohne den Aufruf von `ck_assemble_a64` scheitert 5212.
- `scripts/a64-decode-test.ps1`: QEMUs Text der 260 kanonischen Wörter
  ergibt über `roundtrip` dieselben Wörter.
- Die ganze Suite mit dem SeaBIOS-Start, als letzter Schritt von M86.
