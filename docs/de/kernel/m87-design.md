# M87 – Der AArch64-Codegenerator (1.8.0 bis 1.8.2)

*Deutsche Fassung von [docs/kernel/m87-design.md](../../kernel/m87-design.md); das englische Original ist maßgeblich.*

Die vierte Runde von [Roadmap 8](../roadmap8.md): Beide Compiler erzeugen
AArch64-Code. M87a teilt den Codegenerator in eine Absenkung und einen
x86-Emitter (ADR 0129), M87b bringt den AArch64-Emitter des Seeds und
lässt die portablen Host-Tests in QEMU laufen, M87c bringt den Emitter
in den Compiler in TamXL (ADR 0131). M87 ist mit 1.8.2 erreicht.

## M87a – Eine Absenkung und ein x86-Emitter (1.8.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/lang/codegen/mod.rs` | `generate`, `Output`, `EntryKind`, `Sym`, `Fixup`, den Trait `Emitter`, die Absenkung `Gen` und das Layout in `finish` |
| `seed/src/lang/codegen/x86.rs` | `X86`, den x86-64-Emitter: den Code, das Listing, die Fixups, die Labels und ihre Verweise, die Falle der Sandbox und die Blöcke der Indexstellen |
| `kernel/tamxl/gen.tmxl` | die Absenkung, die Labels, das Fallen-Label und die Indexstellen (`gen_trap_label`, `gen_index_site`), die Zeilentabelle und das Layout |
| `kernel/tamxl/gen_x86.tmxl` | die `ge_`-Prozeduren für x86-64 und ihre Helfer `gx_` (`gx_emit`, `gx_op_*`, `gx_lea_rip`, `gx_jcc`, die Blöcke der Prüfungen, die Gleitkomma-Bewegungen) |

### Die Schnittstelle

Die Absenkung steuert eine Stapelmaschine. Der Akkumulator hält den
aktuellen Wert, das zweite Register den rechten Operanden eines binären
Operators oder die Adresse, an die ein Speichern geht; `push` sichert
den Akkumulator, `pop_second` und `pop_left` holen ihn zurück.

| Gruppe | Operationen (Seed; TamXL mit `ge_`) |
| --- | --- |
| Labels | `new_label`, `bind` (in TamXL gemeinsam), `jump`, `branch_zero`, `branch_nonzero`, `resolve_labels` |
| Prozeduren | `entry_boot`, `entry_host`, `patch_entry`, `stub`, `asm_proc`, `prologue`, `epilogue`, `param_disp` |
| Werte | `imm`, `addr_sym`, `addr_frame`, `load_frame`, `store_frame`, `zero_frame`, `push`, `pop_second`, `pop_left`, `load`, `store`, `add_imm`, `scale`, `add_second` |
| Operatoren | `unary`, `normalize`, `binary`, `float_neg`, `float_binary`, `float_convert`, `float_sqrt`, `float_env` |
| Aufrufe | `call`, `call_value`, `drop_args`, `call_service` |
| Anweisungen | `for_test`, `for_step`, `branch_tag`, `is_tag`, `load_payload`, `store_payload`, `store_tag` |
| Prüfungen | `check_addr`, `check_index` |
| Intrinsics | `arena_used`, `arena_new`, `zero_static`, `zero_static_word`, `atomic_load`, `atomic_cas`, `atomic_rmw`, `cpu`, `copy_set` |

- Ein Stück, das eine Maschine mit einem Befehl erledigt und eine
  andere mit mehreren, ist eine Operation, sodass jeder Emitter seine
  eigene Folge wählt: `for_step` ist auf x86 `inc qword [rbp + d]`, der
  Tag-Test einer Union `cmp qword [rax], tag` mit einem Sprung.
- Die Absenkung hält die Reihenfolge der Auswertung: Operanden werden
  von links nach rechts ausgewertet und in dieser Reihenfolge gepusht,
  und jede Operation findet ihre Eingaben dort, wo die Tabelle oben es
  sagt; ein Emitter wertet nichts selbst aus.
- `param_disp` gehört dem Emitter, weil die Größe eines gepushten
  Arguments Sache der Maschine ist; die Offsets der Locals gehören der
  Absenkung.
- `epilogue` erzeugt den Rücksprung und danach die Blöcke, in die
  gescheiterte Prüfungen springen (die Falle der Sandbox, die Aufrufe
  der Indexstellen über `sys_index`); `resolve_labels` folgt ihm.

### Was blieb

- Fixups nennen ein Symbol (`Sym`, `GSYM_*`) und eine Art; das Layout
  löst sie auf, nachdem Blobs, Daten und bss platziert sind. Die Arten
  sind die von x86 (`Rel` mit dem Ende des Befehls, `Abs` mit einer
  Größe); M87b ergänzt die AArch64-Felder aus ADR 0127.
- Das Listing ist das des Seeds; die Zeilentabelle des Compilers in
  TamXL schreibt die Absenkung vor jeder Anweisung.

### Tests

Die Teilung ändert kein Byte. Vor und nach ihr waren `build/tamxos.img`,
`tamxos.efi`, `tamxos.lst` und `tamxos.map` des Seeds und die Listings
jedes Host-Tests, Programms und jeder Datei des Kurses und der Reihe
unter `tamxlc check --listing`, mit und ohne `--restricted`, gleich
(300 Dateien). `gen_test` vergleicht den Compiler in TamXL wie zuvor mit
den Bytes des Seeds, jeder Host-Test besteht, und `selfhost-test` baut
den Kernel auf TamXOs Byte für Byte.

## M87b – Der AArch64-Emitter des Seeds (1.8.1)

### Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/lang/codegen/a64.rs` | `A64`, den AArch64-Emitter des Traits `Emitter` |
| `seed/src/lang/codegen/mod.rs` | `generate_for` mit dem Ziel; die Fixups `A64(kind)` und `A64Lo12` |
| `seed/src/qemu.rs` | den Rahmen und `run`, das ein Programm in QEMUs Maschine `virt` laufen lässt |
| `seed/src/lang/sema.rs` | `word_offset` und die Regel für Atomics auf aarch64 |
| `seed/src/lang/a64_tests.rs` | die Folgen des Emitters und die aufgelösten `adrp` und `add` |
| `scripts/arm-host-test.ps1` | jeden portablen Host-Test auf aarch64, jedes Programm des Kurses und der Reihe auf beiden Zielen |
| `kernel/proc.tmxl`, `kernel/smp.tmxl` | `Process` und `Core` mit ihren schmalen Feldern zuletzt |

### Die Maschine

| Teil | AArch64 |
| --- | --- |
| Akkumulator, zweites Register | x0, x1; seit M96b bleibt die Spitze der Maschine zwischen Operationen in x0, x1, d0 und d1 ([m96-design.md](m96-design.md), ADR 0145) |
| Hilfsregister innerhalb einer Operation | x2 bis x7, x16, x17 |
| Frame-Zeiger, Link-Register | x29, x30 |
| Push, Pop | `str x0, [sp, #-16]!`, `ldr x1, [sp], #16`; jeder Platz 16 Bytes |
| Prolog | `stp x29, x30, [sp, #-16]!`, `mov x29, sp`, `sub sp, sp, #frame` |
| Epilog | `mov sp, x29`, `ldp x29, x30, [sp], #16`, `ret` |
| Parameter `i` von `n` | `[x29 + 16 + 16 × (n - 1 - i)]` |
| Aufruf, Aufruf eines Werts, Abräumen | `bl`, `blr x0`, `add sp, sp, #16 × n` |
| Adresse eines Symbols | `adrp x0, sym`, `add x0, x0, #lo12` |
| Sprung bei null | `cbz w0`, `cbnz w0` (die unteren 32 Bits, wie `test eax, eax`) |
| Vergleich | `cmp x0, x1`, `cset x0, cond` |
| Tag einer Union | `ldr x16, [x0]`, `cmp x16, #tag`, `b.eq` oder `b.ne` |

- Ein Frame-Platz innerhalb von ±256 Bytes um x29 wird direkt
  adressiert, sonst über x16 (`sub x16, x29, #1, lsl #12`, `sub x16,
  x16, #0x390`); ein Frame über 4095 Bytes braucht zwei `sub`, über
  16 MiB x17.
- Konstanten: `mov` allein, wenn `movz`, `movn` oder eine Bitmaske
  passt; sonst `movz` (oder `movn`, wenn mehr Stücke `0xFFFF` als null
  sind) und `movk` für jedes andere Stück.
- Laden nach Breite: `ldrb`, `ldrh`, `ldr w`, `ldrsw` für `i32`, `ldr x`;
  `rev16` und `rev` drehen `u16be` und `u32be`. Verengen ist `uxtb`,
  `uxth`, `mov w0, w0` und `sxtw`.
- Nullen (`var` eines Records oder Arrays, `arena.new`, `arena.reset`)
  sowie `mem.copy` und `mem.set` laufen acht Bytes auf einmal und dann
  byteweise.
- `cpu.hlt` ist `wfi`, `cpu.cli` `msr daifset, #3`, `cpu.sti` `msr
  daifclr, #3`, `cpu.pause` `yield`.

### Gleitkomma

- Werte wandern mit `fmov` zwischen x0, x1 und d0, d1 (s0, s1 für
  `f32`), seit M96b bleibt ein `f64` zwischen Operationen in d0 oder d1;
  `fadd`, `fsub`, `fmul`, `fdiv`, `fsqrt`, `fcvt` arbeiten darauf.
- Vergleiche sind `fcmp` und `cset` mit `eq`, `ne`, `mi`, `ls`, `gt` und
  `ge`; ein ungeordnetes Paar macht alle außer `!=` falsch, wie auf x86.
- `as` in eine ganze Zahl ist `fcvtzu` oder `fcvtzs` (abschneidend,
  sättigend, NaN als 0) und für `u8`, `u16`, `u32` und `i32` eine
  Klemme mit `csel`; aus einer ganzen Zahl ist es `scvtf`, für `u64`
  `ucvtf`.
- `float.flags` bildet IOC, IDC, DZC, OFC, UFC und IXC aus FPSR auf die
  Bits 1, 2, 4, 8, 16, 32 von MXCSR ab; `float.rounding` und
  `float.set_rounding` tauschen die Modi 1 (aufwärts) und 2 (abwärts)
  von FPCR mit 1 (abwärts) und 2 (aufwärts) von MXCSR;
  `float.clear_flags` löscht die kumulativen Bits von FPSR.

### Atomics und ihre Ausrichtung

| Aufruf | AArch64 |
| --- | --- |
| `atomic.load` | `ldar x0, [x0]` |
| `atomic.store` | `stlr x1, [x0]`, `dmb ish` |
| `atomic.swap` | `ldxr x2, [x0]`, `stlxr w4, x1, [x0]`, `cbnz w4` zurück, `dmb ish` |
| `atomic.add` | `ldxr x2, [x0]`, `add x3, x2, x1`, `stlxr w4, x3, [x0]`, `cbnz w4` zurück, `dmb ish` |
| `atomic.cas` | `ldxr x3, [x0]`, `cmp x3, x1`, `b.ne` zum Fehlschlag, `stlxr w4, x2, [x0]`, `cbnz w4` zurück, `dmb ish`; Fehlschlag: `clrex`, `dmb ish` |

- `ldar`, `ldxr` und `stlxr` lösen bei einem Wort neben seiner
  8-Byte-Grenze einen Fehler aus, und Records haben keine Polsterung.
  Eine Prüfung für aarch64 berechnet den Versatz des `&place`, den ein
  Atomic nimmt: Namen und Ziele von Zeigern beginnen auf einer Grenze,
  Felder addieren ihren Versatz, konstante Indizes den ihres Elements,
  andere Indizes nichts, wenn die Größe des Elements ein Vielfaches von 8
  ist. Jeder andere Versatz ergibt „atomic.load needs an 8-byte aligned
  word on aarch64; this one lies at byte 1 of its record“. Ein Wort
  hinter einem Zeiger auf ein schief liegendes Record löst den Fehler zur
  Laufzeit aus.
- Die Regel fand `Process` und `Core`: Ihre Felder vom Typ `bool` und
  `u32` folgen jetzt den Wörtern.

### Laufen in QEMU

| Adresse | Enthält |
| --- | --- |
| `0x40000000` | QEMUs Gerätebaum, 1 MiB |
| `0x40100000` | den Rahmen, seine Vektoren bei `+0x800`, seine Tabelle der Stufe 1 bei `+0x1000` |
| `0x40200000` | das Programm, sein bss, dann einen Stack von 8 MiB, dessen Spitze `sys_high` ist |
| `0x09000000` | den PL011-UART, Gerätespeicher |

- QEMU startet mit `-M virt -cpu cortex-a72 -m 2048 -nodefaults`, beide
  Dateien über `-device loader` und den UART in eine Datei; der Rahmen
  läuft in EL1.
- Er setzt CPACR_EL1 (FP und SIMD), MAIR_EL1 (Gerät nGnRnE, normal mit
  Write-back), TCR_EL1 (39-Bit-Adressen, Körnung 4 KiB), TTBR0_EL1 und
  SCTLR_EL1 (M, C, SA, I; A und WXN aus) und schreibt dann die Slots
  `sys_services` und `sys_call` (ein Stub, der 0 antwortet), `sys_trap`,
  `sys_index`, `sys_low` und `sys_high`.
- Er gibt `R` und das Ergebnis von kmain aus, `T` für eine gescheiterte
  Prüfung der Sandbox, `I` mit Datei, Zeile, Länge und Index einer
  gescheiterten Indexprüfung oder `E` mit ESR, ELR und FAR für eine
  Ausnahme, alles hexadezimal, und endet mit SYSTEM_OFF von PSCI (`hvc
  #0`). `tamxlc` macht aus der Zeile `result: N` oder einen Fehler:
  „fault: index 7 out of range 4 at idx.tmxl:5“, „fault: division by
  zero in div+0x20“.

### Tests

- `a64_tests.rs`: Frames und Aufrufe, Konstanten, große Frames,
  Barrieren für `mmio@`, Atomics, Division durch null, schmale und
  Big-Endian-Werte, die aufgelösten `adrp` und `add` und die Seitenregel;
  `sema_tests.rs` `aarch64_refuses_atomics_off_their_word`; `split_tests`
  erzeugt den portablen Kernel für aarch64.
- `scripts/arm-host-test.ps1`: 106 portable Host-Tests geben in QEMU
  `result: 0`, 15 weitere erreichen Code nur für x86; 212 Läufe der
  Programme des Kurses und der Reihe, mit und ohne `--restricted`, geben
  ihre Ergebnisse von x86.

## M87c – Der Emitter im Compiler in TamXL (1.8.2)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/tamxl/gen_emit.tmxl` | die 56 Weichen `ge_`, die nach `gen_target` `gx_` oder `ga_` aufrufen |
| `kernel/tamxl/gen_a64.tmxl` | den Port von `a64.rs`: die Operationen `ga_` und ihre Helfer |
| `kernel/tamxl/gen_x86.tmxl` | den x86-Emitter, seine Schnittstelle jetzt `gx_` |
| `kernel/tamxl/gen.tmxl` | `gen_target`, die Fixups `FIX_A64_BASE + kind` und `FIX_A64_LO12`, `gen_image_hash` |
| `kernel/tamxl/check.tmxl` | `ck_word_offset` und die Regel für Atomics auf aarch64 |
| `kernel/tamxl/tests/gen_snippets.tmxl` | die Schnipsel der Byte-Tests, gemeinsam für `gen_test` und `gen_a64_test` |
| `kernel/tamxl/tests/gen_a64_test.tmxl` | die AArch64-Bytes des Seeds für 46 Schnipsel und die Ablehnungen |
| `kernel/compiler.tmxl`, `kernel/shell.tmxl` | `compile_check_a64` und `check --target aarch64` |
| `scripts/cross-selfhost-test.ps1` | die Images jedes portablen Host-Tests auf TamXOs gegen die des Seeds |

### Der Port

- Registercodes stehen für Operanden: 0 bis 30 sind x-Register, `GA_SP`
  (31) und `GA_XZR` (32) der Stack-Zeiger und das Nullregister, `GA_W`
  (64) plus eine Nummer ein w-Register und `GA_WZR` das 32-Bit-
  Nullregister; `GA_S` (64) plus eine Nummer ist ein s-Register, eine
  Nummer allein ein d-Register. Helfer wie `ga_rrr`, `ga_rri`, `ga_rm`
  und `ga_ff` füllen `ga_ops` und rufen `a64_encode` bei `g_pos` auf.
- Ein Verweis auf ein Label hält die Position des Worts und die Feldart
  des Encoders in den Arrays, in denen x86 das Feld und das Ende des
  Befehls hält; `ga_resolve_labels` flickt mit `a64_patch`.
- `ga_frame` legt Basis und Versatz eines Frame-Platzes in `ga_mbase` und
  `ga_moff` ab, mit x16, wenn der Versatz ±256 Bytes verlässt.
- Die Weichen sind `in compile`, weil die AArch64-Seite es ist;
  `gen_short_jump` der Absenkung folgt.

### Tests

- `gen_a64_test`: Der Hilfsgenerator liest die Schnipsel aus
  `gen_snippets.tmxl`, lässt den ignorierten Seed-Test
  `dump_gen_snippets` sie für aarch64 erzeugen (Bytes und den Meta-Hash
  aus bss, Text, Relokationen und Symbolen) und schreibt `GA_*_HEX` und
  `GA_*_META`; sieben Schnipsel, die der Seed für aarch64 abweist (Ports,
  Handler, x86-Assembler, `cpu`-Intrinsics von x86 und der Boot-Einstieg),
  bleiben draußen. Alle 46 stimmten beim ersten Lauf; ein geändertes
  Register in `ga_pop_left` macht ihn rot (3001), ebenso ein falscher
  Meta-Hash (3007).
- `check_test` 5216 bis 5220: die Fälle des Seeds zur Ausrichtungsregel;
  ohne die Regel scheitert 5216.
- `check --target aarch64` gibt `checked for aarch64: N procedures, M
  statics, text T bytes, K trust casts, image H` aus, wie `tamxlc check
  --target aarch64`; H ist FNV über die Bytes des Blobs, dann bss- und
  Textgröße. Ein Abbild, das größer ist als der Kernel-Puffer des
  Builds mit 4 MiB, wird noch einmal in Rahmen aus `pmm` erzeugt
  (Besitzer `PMM_OWN_COMPILE`), doppelt so groß bis 64 MiB; die
  NTFS-Tests brauchen das, weil sie 3,8 MB Fixtures einbetten.
  `cross-selfhost-test` lädt den Baum über `dev-test` hoch und
  vergleicht die Zeile für jeden portablen Host-Test.
