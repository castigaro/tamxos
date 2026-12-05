# M80 – Gleitkommazahlen (0.74.0)

`f64` und `f32` für Programme, beide Compiler gleich, der Kernel sichert
den Zustand jedes Programms, und `lib/math.tmxl`: Die Entscheidung ist
ADR 0111; diese Seite beschreibt, wie es gebaut ist. Die Sprache legt
das Handbuch fest
([types.md](../language/types.md#gleitkommazahlen),
[lexical.md](../language/lexical.md#gleitkomma-literale),
[expressions.md](../language/expressions.md#konvertierungen-mit-as),
[intrinsics.md](../language/intrinsics.md#float),
[codegen.md](../language/codegen.md#gleitkommazahlen)).

## Der Seed

- `seed/src/lang/types.rs`: `FloatKind` (`F32`, `F64`), `Type::Float`
  und `Base` (ein `IntKind` oder ein `FloatKind`) für `Type::Named`;
  `float_kind`, `is_float`, `is_number`.
- `seed/src/lang/float.rs`: `literal` gibt ein `FloatLit` mit beiden
  Formaten (`None`, wo es zu Unendlich rundet). Dezimaler Text geht
  durch Rusts eigenes `parse::<f64>` und `parse::<f32>`, die korrekt und
  direkt in jedes Format runden; hexadezimaler Text durch `round_bits`,
  das einen 64-Bit-Signifikanden mit einem Sticky-Bit einmal zum
  nächsten Wert rundet, bei Gleichstand zum geraden, subnormale Zahlen
  eingeschlossen.
- `seed/src/lang/lexer.rs`: `float_end` findet ein Literal (ein Punkt
  braucht eine Ziffer dahinter, sodass `0 .. n` ein Bereich bleibt, ein
  Exponent eine Ziffer, ein
  `0x`-Literal einen Punkt oder `p`); `Tok::Float` trägt das `FloatLit`,
  `ExprKind::Float` ebenso.
- `seed/src/lang/sema.rs`: Literale nehmen den erwarteten Gleitkommatyp
  an, Ganzzahl-Literale in einem Gleitkomma-Kontext werden konvertiert;
  `check_binary`, das unäre Minus, `as` und `check_float_call` kennen
  beide Formate; jede Konstante wird mit den IEEE-Operationen des
  Prozessors gefaltet (`fold_float`, `convert_const`), sodass
  NaN-Ergebnisse die von SSE sind; `check_kernel` (`no_float`) ist die
  Prüfung des Builds aus einem Manifest.
- `seed/src/lang/codegen.rs`: `float_binary`, `float_neg`,
  `float_convert` und `gen_float` erzeugen die Sequenzen aus
  codegen.md.
- `seed/src/x86`: der Operand `Operand::Xmm` und 22 Mnemonics aus SSE
  und SSE2 (`movq`, `movd`, `addsd` … `sqrtss`, `ucomisd`, `ucomiss`, die
  sechs Konvertierungen, `ldmxcsr`, `stmxcsr`), auch im Assembler
  (`xmm0` … `xmm15`).
- `seed/src/host.rs`: `run` sichert den FPU-Zustand des Hosts mit
  `fxsave` rund um das Programm und stellt ihn danach wieder her, da ein
  Programm MXCSR ändern darf und die Windows-ABI `xmm6` bis `xmm15`
  erhält.

## Der Compiler in TamXL

Dieselben Schritte, Byte für Byte:

- `kernel/tamxl/float.tmxl`, ohne Statics und in `any`: `fl_literal`
  konvertiert den Text eines Literals exakt (dezimal über große
  Ganzzahlen aus 32-Bit-Limbs, D × 10^E mit langer Division und Rundung
  zum nächsten Wert, bei Gleichstand zum geraden, Ziffern nach der 800.
  nur als Sticky-Bit; hexadezimal wie der Seed), und `sf_add`, `sf_sub`,
  `sf_mul`, `sf_div`, `sf_sqrt`, `sf_lt`, `sf_le`, `sf_eq`,
  `sf_from_int`, `sf_to_int`, `sf_convert` berechnen IEEE-Ergebnisse in
  Ganzzahlen, mit den NaN-Regeln von SSE (der erste NaN-Operand als
  stilles NaN, das Standard-NaN bei ungültigen Operationen).
- `types.tmxl`: `TY_FLOAT` 12 mit der Gleitkommaart in `int_kind`
  (`FK_F32` 1, `FK_F64` 2, die Nummern von `FL_F32`, `FL_F64`), die Ids
  `TY_ID_F32` 12 und `TY_ID_F64` 13; ein benannter Typ behält die Id
  seines Basistyps in `nm_kinds`.
- `lexer.tmxl`: `lex_float_end`, `lex_float` (der bereinigte Text in der
  String-Arena, dann 16 Bytes: die `f64`-Bits und die `f32`-Bits mit
  zwei Überlauf-Flags), `TOK_FLOAT` 10; `parser.tmxl`: `ps_float` macht
  `N_FLOAT` 18 (`val` die `f64`-Bits, `d` die `f32`-Bits, `e` die
  Flags).
- `check.tmxl`: `ck_expr_float`, die Fälle von `ck_expr_int`,
  `ck_expr_unary`, `ck_expr_cast`, `ck_check_binary`, `ck_fold_float`,
  `ck_convert_const`, `ck_check_float_call` (`INTR_FSQRT` 26 bis
  `INTR_FSET_ROUNDING` 35); `check_no_float`, das `build.tmxl` rund um
  die Prüfung des Kernels setzt.
- `gen.tmxl`: `gen_float_binary`, `gen_float_neg`, `gen_float_convert`,
  `gen_float`; `x86.tmxl` und `asm.tmxl`: `OP_XMM`, `MN_MOVQ` 122 bis
  `MN_STMXCSR` 143, `ASM_O_XMM`.

Beide Prüfer falten Konstanten, also braucht jede Faltstelle in jedem
von beiden einen Zweig für Gleitkomma, sonst liefern die beiden Compiler
verschiedene Bytes. Außerhalb der Compiler hat die Kopie des Lexers für
den Editor, `lib/tamxl/lexer.tmxl`, `TL_FLOAT`, und die
VS-Code-Erweiterung färbt die Literale und `float.*`.

## Der Kernel

- `kernel/arch/x86/fpu.tmxl`: `fpu_enable` löscht CR0.EM und TS, setzt MP, setzt
  CR4.OSFXSR und OSXMMEXCPT und löscht EFER.FFXSR; kmain ruft es vor
  `smp_init` auf, dessen Trampolin den Kernen dasselbe CR0 und CR4 gibt
  (`smp_cr4() & 0x6B0`). `fpu_fresh` (seit M85d `arch_fpu_fresh`) schreibt den frischen Zustand
  (alles null außer FCW 0x37F und MXCSR 0x1F80: Ausnahmen maskiert,
  Rundung zum nächsten Wert); `fpu_load` (seit M85d `arch_fpu_load`), `fpu_save` (seit M85d `arch_fpu_save`) und ihre Formen für
  die Kerne sind `fxrstor` und `fxsave`.
- `Process.fpu` (angehängt) zeigt auf den Bereich des Eintrags in einer
  Tabelle von `slots × 512` Bytes aus `smp_room` (`proc_fpu_setup`); der
  Start eines Programms und der Start eines Threads schreiben den
  frischen Zustand.
- `proc_poll` lädt den Bereich direkt vor `proc_enter` (seit M85c `arch_enter`) und sichert ihn
  direkt danach; `core_run` tut dasselbe rund um `core_enter` (seit M85c `arch_core_enter`). Jeder
  Rückweg eines Programms landet hinter diesen Aufrufen, und kein
  Kernel-Code dazwischen fasst SSE an: Der Kernel-Build weist Gleitkomma
  zurück, Interrupt-Einstiege sind Kernel-Code, und die asm-Prozeduren
  nutzen kein SSE. Ein Dienst des ersten Kerns, der mit `ret`
  zurückkehrt, bleibt innerhalb dieser Spanne.
- Die Zeitscheibe eines Gasts lädt den eigenen Zustand des Gasts
  (`vmx_guest_load`); das Programm, das vorher auf diesem Kern lief, hat
  seinen Zustand schon gesichert.
- `run` und `test` laden den frischen Zustand vor dem Programm
  (`run_fpu_reset` → `fpu_reset` (seit M85d `arch_fpu_reset`)), sodass sie keinen Rundungsmodus
  erben.
- Host-Tests übergeben keinen Bereich (`Process.fpu` 0) und wechseln
  nichts, außer `proc_test`, das seinen Einträgen Bereiche gibt und
  prüft, dass zwei Programme ihre Rundungsmodi über Yields hinweg
  behalten.

## lib/math.tmxl

Die Bibliothek der Programme, wie `lib/thread.tmxl` in den Kernel
eingebettet und an `use "/lib/math.tmxl"` ausgeliefert: Konstanten,
Klassifizierung, Runden und Reste, Wurzeln, Potenzen, Logarithmen, die
trigonometrischen und hyperbolischen Funktionen, `fma` und die
Konvertierungen in Text und aus Text, für `f64` und mit `_f` für `f32`
([docs/guide/programs.md](../guide/programs.md)).

## Tests

- Seed: `seed/src/lang/float.rs` (Literale, Rundung), `float_tests.rs`
  (Arithmetik gegen den Prozessor, Vergleiche, Konvertierungen mit
  Sättigung, Faltung, benannte Typen, Statics, MXCSR, jeder Fehler, die
  Zurückweisung im Kernel-Build), `x86/tests.rs` und `asm/tests.rs`.
- Compiler in TamXL: `float_test.tmxl` und `float2_test.tmxl` (das
  Soft-Float und die Literale gegen Vektoren aus der Hardware),
  `gen_test.tmxl` (die Bytes des Seeds von sechs Schnipseln und
  erzeugter Code, der sich selbst prüft), `check_test.tmxl`,
  `front_test.tmxl`, `x86_test.tmxl`, `asm_test.tmxl`; `selfhost-test`
  vergleicht nur den Kernel, der kein Gleitkomma hat, also ruhen die
  Bytes von Gleitkomma-Code auf `gen_test`. Ändert sich der
  Codegenerator, werden diese Bytes mit einem Hilfswerkzeug über der
  Bibliothek des Seeds neu erzeugt.
- Kernel: `proc_test` (die Bereiche), `edit_test` (der Lexer des
  Editors), `math_test` (die Bibliothek).
- Live: `threads-test` führt `programs/floats.tmxl` aus (sechzehn
  Threads addieren Reihen unter den vier Rundungsmodi auf jedem Kern,
  mit Yields, und vergleichen mit den Summen eines einzelnen Threads),
  `guest-test` führt es neben einem Linux-Gast aus.
