*Deutsche Fassung von [docs/kernel/m6b-design.md](../../kernel/m6b-design.md); das englische Original ist maßgeblich.*

# M6b-Entwurf – der TamXL-Compiler in TamXL

Der Compiler, der auf TamXOs läuft, ist eine Portierung des Rust-Seeds unter
`seed/`: dieselbe Sprache, dieselben Prüfungen, dieselbe Code-Erzeugung und am
Ende dieselben Bytes für dieselben Quellen. Er liegt unter `kernel/tamxl/` und
ist Teil des Kernel-Images; die Shell treibt ihn über das Dateisystem aus M6a.
Es gelten die Grundregeln aus `docs/de/kernel/m1-design.md` (Englisch, keine
Ausgabe außerhalb von `_print`-Prozeduren, Host-Tests, statische Puffer).
Host-Tests laufen mit `cargo run --release -- run <test.tmxl>` aus `seed/`.

## Runden

1. Frontend und Encoder (der Vertrag dieses Dokuments): gemeinsame Arenen,
   Lexer, Parser, x86-Encoder, Quell-Lader, Pfade in TamFS und rekursives scp,
   damit der Kernel-Baum auf die Platte kopiert werden kann. Sichtbares
   Ergebnis: Der Shell-Befehl `parse <file>` liest einen Baum von der Platte
   und meldet, was er geparst hat.
2. Checker: Namen, Typen, Spaces, Kontexte, Konstanten, Record-Layouts.
3. Code-Generator, Assembler, Image-Writer und Manifest: `build
   tamxos.toml` auf TamXOs schreibt `tamxos.img` auf die Platte.
4. Selbst-Hosting-Beweis: Das auf TamXOs gebaute Image stimmt Byte für Byte mit
   dem Image des Seeds überein und bootet im Container; später installiert der
   Kernel seinen eigenen Build auf der Boot-Platte.

## Portierungsregeln

- Die Struktur des Seeds Prozedur für Prozedur spiegeln (`lexer.rs` →
  `lexer.tmxl`, `parser.rs` → `parser.tmxl`, ...), mit denselben Fehlermeldungen,
  wo sie für Nutzer sichtbar sind, damit die Portierung gegen das Original
  geprüft werden kann und der abschließende Image-Vergleich eine Chance hat.
- Kein Heap, keine implizite Allokation: Jede Datenstruktur ist eine statische
  Arena, die über einen Index adressiert wird. 0 bedeutet überall „keins“; IDs
  sind 1-basiert, oder die Arena reserviert Slot 0.
- Fehler laufen über `diag.tmxl`: Der erste Fehler gewinnt; Prozeduren liefern
  nach dem Festhalten `false` (oder 0), Aufrufer reichen es weiter. Meldungen
  werden aus Teilen zusammengesetzt (`diag_begin`, `diag_text`, `diag_name`,
  `diag_dec`, `diag_end`).
- Der Compiler gibt nie aus; die Shell gibt die Diagnose aus.
- Host-Tests nutzen Schnipsel in `str`-Literalen und ganze Module über
  `embed "../../<file>.tmxl"` (Pfade sind relativ zur Testdatei).

## Gemeinsame Module (lead, erledigt)

- `strings.tmxl`: Byte-Arena `str_arena` (2 MiB) mit Referenzen `offset <<
  32 | len` (`str_add`, `str_ptr`, `str_len`, `str_equal`, inkrementell
  `str_mark`/`str_add_byte`/`str_since`) und Namens-Interning
  (`name_intern(p, n) -> id`, `name_find`, `name_ptr`, `name_len`,
  `name_is(id, "text")`), IDs 1-basiert, 0 = keins, 32768 Namen.
- `diag.tmxl`: `diag_reset`, `diag_ok`, `diag_begin(file, line)`,
  `diag_text`/`diag_bytes`/`diag_name`/`diag_ref`/`diag_dec`/`diag_byte`,
  `diag_end() -> false`, `diag_error(file, line, "text") -> false`,
  `diag_message`/`diag_message_len`, `diag_has("text")` für Tests.
- `token.tmxl`: Token-Arten `TOK_*`, Schlüsselwörter `KW_*` und Satzzeichen
  `P_*`, nummeriert in der Reihenfolge des Seeds, `kw_text`, `punct_text`,
  `kw_lookup(p, n)`, `punct_lookup(p, avail)` (erster Treffer in
  Tabellenreihenfolge = längster Treffer), `record Token { kind, line, val }`,
  die Arena `tok_arena` (131072 Token) mit `tok_reset`, `tok_push(kind, line,
  val) -> bool`, `tok_at(i) -> @Token`, `tok_count`.
- `ast.tmxl`: Knotenarten `N_*`/`T_*`, Operatoren `UN_*`/`BIN_*`, Spaces
  `SP_*`, Kontexte `CTX_*`, `record AstNode`, die Arena `ast_nodes` (786432
  Knoten, Slot 0 reserviert), `ast_new(kind, line, file) -> id`,
  `ast_node(id) -> @AstNode`, `ast_kind`, `ast_next`, Listen `AstList` mit
  `ast_list_clear`/`ast_list_append`/`ast_list_len` und die Programmlisten
  `prog_uses`, `prog_records`, `prog_consts`, `prog_statics`, `prog_procs`
  (Anfügereihenfolge = Quellreihenfolge, Dateien in Ladereihenfolge).

### Token-Werte

| Art | `val` |
| --- | --- |
| `TOK_IDENT` | Namens-ID |
| `TOK_INT`, `TOK_CHAR` | der Wert |
| `TOK_STR`, `TOK_ASM` | Stringreferenz in die Arena (Escapes dekodiert; der asm-Rumpf ist der Rohtext der Zeilen bis zur schließenden `end`-Zeile, jede gefolgt von `\n`) |
| `TOK_KW` | `KW_*` |
| `TOK_PUNCT` | `P_*` |
| `TOK_NEWLINE`, `TOK_EOF` | 0 |

### Knoten-Operanden

`ty`, `ref` und `cval` bleiben 0, bis der Checker sie füllt (Runde 2). Listen
sind über `next` verkettet; ein Knoten steht in höchstens einer Liste.

| Art | Operanden |
| --- | --- |
| `N_INT` | `val` Wert |
| `N_BOOL` | `val` 0 oder 1 |
| `N_STR` | `val` Stringreferenz |
| `N_NAME` | `val` Namens-ID |
| `N_FIELD` | `a` Ausdruck, `val` Feldnamens-ID |
| `N_INDEX` | `a` Basis, `b` Index |
| `N_DEREF`, `N_ADDR` | `a` Ausdruck |
| `N_UNARY` | `a` Operand, `b` `UN_*` |
| `N_BINARY` | `a` links, `b` rechts, `c` `BIN_*` |
| `N_CAST` | `a` Ausdruck, `b` Typknoten |
| `N_TRUST` | `a` Typknoten, `b` Ausdruck |
| `N_CALL` | `a` Aufgerufener, `b` erstes Argument |
| `N_SIZEOF` | `a` Typknoten |
| `N_EMBED` | `val` Pfad-Stringreferenz |
| `N_ARRAYLIT` | `a` erstes Element |
| `N_BIND` | `val` Namens-ID, `a` Typknoten oder 0, `b` Wert oder 0, `flags` `FLAG_MUTABLE` für `var` |
| `N_ASSIGN` | `a` Ziel, `b` Wert, `val` das `BIN_*` einer zusammengesetzten Zuweisung wie `+=`, 0 für `<-` (M105) |
| `N_IF` | `a` erster `N_ARM`, `b` Kopf des else-Rumpfs, `flags` `FLAG_HAS_ELSE` |
| `N_ARM` | `a` Bedingung, `b` Rumpfkopf |
| `N_WHILE` | `a` Bedingung, `b` Rumpfkopf, `e` die Namens-ID des Labels oder 0 (M105) |
| `N_LOOP` | `a` Rumpfkopf, `e` die Namens-ID des Labels oder 0 |
| `N_FOR` | `val` Namens-ID, `a` von, `b` bis, `c` Rumpfkopf, `e` die Namens-ID des Labels oder 0, `cval` der Knoten des Schritts oder 0, `flags` `FLAG_INCLUSIVE` und `FLAG_REVERSE` (M106) |
| `N_RANGE` | ein Eintrag `lo .. hi` eines `case`: `a` lo, `b` hi, `flags` `FLAG_INCLUSIVE` für `..=`, `cval` die Breite, die der Prüfer berechnet (M106) |
| `N_LOCKED` | `val` Namens-ID der Sperre, `a` der Aufruf `lock_take(&sperre)`, `b` Rumpfkopf, `c` der Aufruf `lock_give(&sperre)` (M51) |
| `N_BREAK`, `N_CONTINUE` | `e` die Namens-ID des Labels, das sie nennen, 0 für die innerste Schleife (M105) |
| `N_RETURN` | `a` Ausdruck oder 0 |
| `N_EXPR` | `a` Ausdruck |
| `T_NAME` | `val` Namens-ID |
| `T_PTR` | `a` `SP_*`, `b` Elementtyp; bei einem Space-Namen außer den eingebauten (M14) ist `a` `SP_NAMED` und `val` die Namens-ID, bis der Checker ihn zu `SP_ARENA` + dem Index der Arena auflöst |
| `T_ARRAY` | `a` Elementtyp, `b` Anzahl-Ausdruck |
| `T_PROC` | `a` erster Parametertyp, `b` Rückgabetyp oder 0, `c` `CTX_*`, oder `CTX_LIFE` + die Namens-ID einer Lebensdauer (M14) |
| `N_USE` | `val` Pfad-Stringreferenz |
| `N_PARAM` | `val` Namens-ID, `a` Typ |
| `N_FIELD_DECL` | `val` Namens-ID, `a` Typ, `b` align-Ausdruck oder 0 |
| `N_RECORD` | `val` Namens-ID, `a` erstes Feld |
| `N_STATIC` | `val` Namens-ID, `a` Typ, `b` Init-Ausdruck oder 0, `c` 1 für `in core` und 2 für `shared`, `d` die Namens-ID der Sperre von `guarded by` |
| `N_ARENA` | `val` Namens-ID, `a` Typ, `b` Namens-ID der Lebensdauer; in Quellreihenfolge in `prog_statics` gehalten (M14) |
| `N_CONST` | `val` Namens-ID, `a` Typ, `b` Wertausdruck |
| `N_PROC` | `val` Namens-ID, `a` erster `N_PARAM`, `b` Rückgabetyp oder 0, `c` Rumpfkopf, oder bei `asm`-Prozeduren ein `N_STR`-Knoten mit dem Rumpf, `d` `CTX_*` oder `CTX_LIFE` + die Namens-ID einer Lebensdauer (M14), `e` Vektor-Ausdruck oder 0 (Handler), `flags` `FLAG_ASM` |

Ein Zeichenliteral wird zu `N_INT`. Zeilennummern sind die des Seeds
(`Expr.line`, `Stmt.line`, Deklarationszeilen). `file` ist der Index, den der
Lader der Quelldatei zuweist.

## Lexer (`kernel/tamxl/lexer.tmxl`, agent A)

```
proc lex_file(src: @u8, len: u64, file: u64) -> bool in any
```

Portierung von `seed/src/lang/lexer.rs` mit `parse_number` und `read_quoted`
aus `seed/src/asm/lexer.rs`: setzt die Token-Arena zurück, füllt sie und endet
mit `TOK_NEWLINE` und `TOK_EOF`. Zeilenumbrüche innerhalb von runden und
eckigen Klammern werden verworfen (`depth`), Kommentare beginnen mit `--`, ein
`asm`-Schlüsselwort am Zeilenanfang schaltet auf die Rohaufnahme des Rumpfs bis
zu einer Zeile um, die genau `end` lautet (dann `TOK_NEWLINE`, `TOK_ASM`,
`TOK_KW KW_END`, `TOK_NEWLINE`, mit der Zeilenzählung des Seeds). Zahlen:
dezimal, `0x`, `0b`, `_`-Trenner, Überlauf ist „bad number“. Fehler nutzen die
Texte des Seeds („bad number <text>“, „unexpected character <c>“, „character
literal must hold one byte“, „unterminated literal“, „unknown escape“, „asm
proc without a closing 'end' line“) mit der Zeile.

## Parser (`kernel/tamxl/parser.tmxl`, agent A)

```
proc parse_file(file: u64) -> bool in any
```

Portierung von `seed/src/lang/parser.rs` über der Token-Arena: leert zuerst
`prog_uses` (der Lader liest danach die `use`-Liste dieser Datei) und hängt
Records, Konstanten, Statics und Prozeduren in Quellreihenfolge an die
Programmlisten an. Rangfolge und Assoziativität genau wie beim Seed (`or`,
`and`, Vergleiche, `+ -`, `* / % << >> & | xor`, `as`, unär, postfix, Atome),
einschließlich der Anweisungstrennung durch Zeilenumbrüche und der
`describe`-Texte in den Fehlern „expected ..., found ...“.

### Test (`kernel/tamxl/tests/front_test.tmxl`)

Lexer: ein Schnipsel, das jede Token-Art abdeckt, Schlüsselwörter gegenüber
Bezeichnern, alle 40 Satzzeichen (längsten Treffer für `->`, `<-`, `..`, `<<`,
`<=` und seit M105 `<<=`, `>>=`, die übrigen zusammengesetzten Zuweisungen
und `xor=` prüfen), Zahlen in allen Formen, Escapes `\n \r \t \0 \\ \' \" \xNN`, ein
Kommentar, ein asm-Prozedurrumpf, Zeilenumbrüche in Klammern und die
Fehlerfälle. Parser: kleine Programme bauen und den Baum ablaufen (Arten,
Operanden, Listenlängen, Rangfolge wie `a & m == 0` → `BIN_EQ(BIN_BITAND(a,
m), 0)` und `not a and b`); die Fehlerfälle; dann echte Module parsen, die mit
`embed "../../net/tcp.tmxl"` und `embed "../../ssh/ssh.tmxl"` eingebettet sind, und
die Anzahl von Prozeduren, Statics, Records und Konstanten gegen die Zahlen aus
den Dateien prüfen.

## x86-Encoder (`kernel/tamxl/x86.tmxl`, agent C)

Portierung von `seed/src/x86/types.rs` und `encode.rs`: Modi `MODE_16`,
`MODE_32`, `MODE_64`; Breiten `W8`, `W16`, `W32`, `W64`; Register nach Code
0..15 mit Breite und dem `high`-Flag (ah, ch, dh, bh); Segmentregister;
Steuerregister; Bedingungen `CC_*` in Hardware-Reihenfolge; Mnemonics `MN_*`,
nummeriert wie das `Mn`-Enum, mit `MN_JCC_BASE + cc` und `MN_SETCC_BASE + cc`
für die bedingten Familien.

```
record X86Operand ... end            -- one flat record: kind OP_REG/OP_MEM/OP_IMM/OP_REL/OP_FAR/OP_SREG/OP_CR and every field the seed's Operand/Mem/Imm carry
record X86Encoded len: u64 disp_pos: u64 disp_size: u64 imm_pos: u64 imm_size: u64 rel_pos: u64 rel_size: u64 end
proc x86_encode(mode: u64, mn: u64, ops: @X86Operand, count: u64, out: @u8, cap: u64, enc: @X86Encoded) -> bool in any
proc x86_mn_lookup(p: @u8, n: u64) -> u64 in any     -- 0 when unknown; "iretq"/"iretd", "retfq", "sal", j<cc>, set<cc> as in the seed
proc x86_reg_lookup(p: @u8, n: u64, op: @X86Operand) -> bool in any
proc x86_cc_lookup(p: @u8, n: u64) -> u64 in any     -- CC_NONE when unknown
```

Hilfskonstruktoren (`x86_op_reg(op, code, width)`, `x86_op_mem(op, base,
disp)`, `x86_op_rip(op, disp)`, `x86_op_imm(op, value)`, ...) halten den
Code-Generator lesbar. Fehler laufen mit den Texten des Seeds über `diag`.
Test `kernel/tamxl/tests/x86_test.tmxl`: die Vektoren aus
`seed/src/x86/tests.rs` (alle, einschließlich der rsp/r12-SIB- und
rbp/r13-Displacement-Fälle, 16-Bit-Adressierung, Far Jumps, REX für
spl..dil, `movzx`/`movsx`/`movsxd`, Shifts um `cl` und Immediates, `in`/`out`,
`rep movsb`/`rep stosq`, `lgdt`/`lidt`, `mov cr`, `rdmsr`/`wrmsr`,
`rdtsc`, `cpuid`, `iretq`) sowie die Feldpositionen von `disp`, `imm` und
`rel`.

## Quell-Lader (`kernel/tamxl/source.tmxl`, lead)

```
static src_read : proc(@u8, u64, @u8, u64) -> u64 = src_read_unset   -- (name, len, buf, cap) → bytes, SRC_NONE when absent
proc src_reset() in any
proc src_load_program(root: @u8, len: u64) -> bool in any   -- loads the root and everything it uses, once each, in the seed's order
proc src_file_count() -> u64 in any
proc src_file_name(index: u64) -> u64 in any                -- string reference
```

Pfade sind TamFS-Namen mit `/`; `use`-Pfade werden an das Verzeichnis der
verwendenden Datei angehängt und normalisiert (`.`- und `..`-Segmente). Die
Reihenfolge von `load_program` in `seed/src/build.rs` bleibt erhalten: ein
Stack, mit den Wurzeln in umgekehrter Reihenfolge besetzt, wobei die
`use`-Einträge einer Datei nach ihrem Parsen in umgekehrter Reihenfolge
hinaufgelegt werden, sodass Dateien in Tiefensuche-Quellreihenfolge geparst
werden. Auf TamXOs liest `src_read` über `fs_read`; der Host-Test liefert
eingebettete Dateien.

## Pfade in TamFS und rekursives scp (agent D)

- `fs.tmxl`: Namen dürfen `/` als Trennzeichen enthalten (nicht an erster oder
  letzter Stelle, nicht doppelt); alles andere wie bisher. Die Shell-Befehle
  brauchen keine Änderung.
- `scp.tmxl`: Die Senke behandelt mehrere Dateien je Sitzung und
  Verzeichnissätze: `D<mode> 0 <name>\n` legt `<name>/` auf ein Präfix, `E\n`
  nimmt es wieder herunter, `C`-Zeilen legen `<prefix><name>` an, und die
  Sitzung endet erst, wenn der Client schließt (der lead beendet den Kanal bei
  EOF). Das Ziel der Kommandozeile benennt die Datei bei einer
  Einzeldatei-Sitzung ohne `-r`/`-d`; mit `-r`/`-d` oder wenn das Ziel leer,
  `.` oder `~` ist, stammen die Namen aus den `C`-Zeilen, mit dem Ziel (ohne
  `.`/`~`, mit einem abschließenden `/`) als erstem Präfix. Die Quelle behält
  einen vollen Pfad mit `/` (nur ein führendes `./` oder `/` entfällt).
- `scripts/storage-test.ps1`: zusätzlich `scp -O -r kernel tam@host:` für den
  gesamten Kernel-Baum, dann zeigt `ls` `kernel/net/tcp.tmxl` und `cat
  kernel/main.tmxl` zeigt die `kmain`-Zeile; `scp -O tam@host:kernel/main.tmxl`
  lädt sie identisch wieder herunter.

## Kapazitäten und Spitzenlast

Jede Tabelle des Compilers ist ein Static oder eine Arena der Domain
`compile` und liegt damit im bss: Das Kernel-Image wächst dadurch nicht,
wohl aber das bss des Kernels und jedes Host-Tests, der den Kernel
einbindet. Die Spitze ist die größte Belegung über alle Host-Tests,
Programme, Beispiele des Kurses und der Reihe, die Programme von
`tamxos-apps` und die drei Manifeste, jedes für x86-64 und AArch64
geprüft und erzeugt, normal und eingeschränkt (gemessen am 23.12.2026).
Eine Runde, die eine Tabelle über 70 % bringt, vergrößert sie, bevor sie
voll läuft, und rollt mit einem Bootstrap aus (CONTRIBUTING, „Feste
Tabellen des selbst gehosteten Compilers“).

| Tabelle | Wo | Kapazität | Spitze | Gesetzt von |
| --- | --- | --- | --- | --- |
| Namen | `strings.tmxl` `name_table`; `ck_names` und `asm_name_sym` haben einen Platz je Name | 32768 | 19455 (59 %) | `tamxos.toml` |
| String-Arena | `strings.tmxl` `str_arena` | 2 MiB | 437359 B (21 %) | `shell_test` |
| Token je Datei | `token.tmxl` `tok_arena` | 131072 | 48662 (37 %) | `kernel/shell.tmxl` |
| Quellbytes je Datei | `source.tmxl` `src_buffer` | 512 KiB | 268723 B (51 %) | `check_test.tmxl` selbst |
| Quelldateien je Programm | `source.tmxl` `src_files` | 512 | 253 (49 %) | `tamxos.toml` |
| `use`-Zeilen je Datei, Dateien in der Warteschlange | `driver.tmxl` | 256, 512 | 40, 106 | `tamxos-arm.toml` |
| Knoten, je 64 B | `ast.tmxl` `ast_nodes` | 786432 | 548142 (69.7 %) | `desktop_test` |
| Typen, Typlisten | `types.tmxl` | 65536, 65536 | 2881, 1586 | `proc_test`, `fuzz_web_test` |
| Records, Felder | `types.tmxl` | 1024, 16384 | 254, 2460 | `tamxos.toml` |
| Unions, Fälle, benannte Typen, Arenen, Lebensdauern | `types.tmxl` | 1024, 16384, 1024, 256, 64 | 5, 23, 4, 35, 1 | der Kurs |
| Prozeduren | `check.tmxl` `ck_procs` und seine Tabellen je Prozedur, `gen.tmxl` `GEN_PROC_CAP` | 16384 | 6966 (43 %) | `tamxos.toml` |
| Statics | `check.tmxl` `ck_statics`, `gen.tmxl` `GEN_STATIC_CAP` | 8192 | 3155 (39 %) | `tamxos.toml` |
| Blobs | `check.tmxl` `ck_blob_off`, `gen.tmxl` `GEN_BLOB_CAP` | 16384 | 7224 (44 %) | `shell_test` |
| Parameter | `check.tmxl` `ck_param_names` | 32768 | 11958 (36 %) | `proc_test` |
| Lokale | `check.tmxl` `ck_locals` | 65536 | 16066 (25 %) | `desktop_test` |
| Blob-Arena | `check.tmxl` `blob_arena` | 8 MiB | 3835344 B (46 %) | `ntfs_test` |
| Aufrufe über Namen | `check.tmxl` `CK_CORE_EDGES` | 131072 | 31027 (24 %) | `shell_test` |
| Aufrufe aus `core`, aus `worker` | `check.tmxl` `CK_CORE_PENDING` | 4096 | 88, 20 | der Kurs, der Chat |
| Einträge der Gültigkeitsbereiche | `check.tmxl` `CK_SCOPE_CAP` | 4096 | 114 | `desktop_test` |
| AArch64-Code einer asm-Prozedur | `check.tmxl` `CK_ASM_CAP` | 16 KiB | 4360 B | `tamxos-arm.toml` |
| Fixups | `gen.tmxl` `g_fix` | 131072 | 84390 (64 %) | `tamxos-arm.toml` |
| Relokationen | `gen.tmxl` `g_reloc_pos` | 65536 | 513 | `tamxos.toml` |
| Symbole | `gen.tmxl` `g_sym_name` | 32768 | 17386 (53 %) | `shell_test` |
| Zeileneinträge | `gen.tmxl` `GEN_LINES_CAP` | 32768 | 77147 gewünscht | `shell_test` |
| Labels, Sprünge je Prozedur | `gen.tmxl` `GEN_LABEL_CAP`, `GEN_LREF_CAP` | 16384, 32768 | 2641, 3963 | `t_main` von `desktop_test` |
| Indexprüfungen, Lokale je Prozedur | `gen.tmxl` `GEN_INDEX_CAP`, `GEN_LOCAL_CAP` | 4096, 4096 | 89, 179 | `t_main` von `desktop_test`, `kmain` von `math_test` |
| verschachtelte Schleifen | `gen.tmxl` `GEN_LOOP_CAP`, `check.tmxl` `CK_LOOP_CAP` | 64 | 4 | der Kurs |
| Token, Zeilen, Symbole, Fixups eines asm-Rumpfs | `asm.tmxl` | 65536, 8192, 4096, 4096 | 6726, 1209, 289, 6 | `boot/uefi.asm` |
| Kernel-Blob | `build.tmxl` `BUILD_KERNEL_CAP` | 4 MiB | 3868720 B (92 %) | `tamxos.toml` |
| Image und `tamxos.efi` | `build.tmxl` `BUILD_IMAGE_CAP` | 4 MiB + 128 KiB | 3890688 B (90 %) | `tamxos.toml` |
| Stage 2, Lader | `build.tmxl` | 64 KiB, 64 KiB | 4096 B, 12288 B | `tamxos.toml`, `tamxos-arm.toml` |

- Die Zeilentabelle ist die einzige weiche Grenze: `gen_line_note` hört
  bei ihrer Kapazität auf zu füllen, es fehlen also nur die
  Debug-Zeilen danach. Host-Tests und die Lösungen von Lektion 12 gehen
  darüber hinaus; Programme, die `start` ausführt, bleiben weit darunter
  (TamX Puck 5606), und `proc_dbg` in `kernel/proc.tmxl` hält dieselben
  32768.
- Der x86-Kernel stößt vor dem Kernel-Puffer an die BIOS-Boot-Partition:
  In beiden Compilern enden Stage 2 und der Kernel vor der Marke in
  Sektor 8191, der Kernel darf also 8149 Sektoren belegen und belegt
  7557. Der Puffer begrenzt nur den ARM-Kernel (3644624 Bytes).
- Jedes MiB der Tabellen ist ein MiB bss in jedem Host-Test, der den
  Kernel einbindet: `proc_test` braucht 163 MiB der 256 MiB, die `test`
  zuerst nimmt (`RUN_TEST_MAX`), passt also nie in die 128 MiB des
  ersten Rückfalls; der größte auf AArch64, `serterm_test`, braucht
  118 MiB.
- Kleine Tabellen begrenzen ein Konstrukt, nicht das Programm: die 256
  Bytes der Diagnose, 64 `guest@`-Bindungen, 16 gehaltene Locks, 63
  Domains, 256 Grenzen verschachtelter `for`, 256 Manifest-Einträge.
- Die Spitzen stammen aus einem Hilfswerkzeug auf der Seed-Bibliothek,
  das eine Kopie des Compilers mit Zählern laufen lässt (nie im
  Repository).

## Runde 2 – Checker, Assembler, Manifest und Image-Writer

### Typen und Records (`kernel/tamxl/types.tmxl`, agent A)

Typen sind interniert: Strukturell gleiche Typen teilen sich eine ID, sodass
Typgleichheit ID-Gleichheit ist. Vordefinierte IDs: `TY_ID_U8` = 1, `TY_ID_U16`,
`TY_ID_U32`, `TY_ID_U64`, `TY_ID_I32`, `TY_ID_I64`, `TY_ID_U16BE`,
`TY_ID_U32BE` = 8, `TY_ID_BOOL` = 9, `TY_ID_STR` = 10, `TY_ID_UNIT` = 11;
`TY_ID_I8` = 14 und `TY_ID_I16` = 15 folgen auf `TY_ID_F64` (M107), und
`ik_type_id` bildet eine Ganzzahlart auf ihre ID ab.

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

Records: `rec_add(name_id, decl_node) -> index` (0-basiert; Index 0 ist der
eingebaute `str`-Record `{ len: u64, bytes: [u8; 0] }`), `rec_count`,
`rec_name`, `rec_decl`, `rec_size`, `rec_state` (0 offen, 1 in Arbeit,
2 ausgelegt), `rec_set_size`, `rec_set_state`, `rec_fields(index)` → Kopf der
Feldzellen mit `fld_name`, `fld_ty`, `fld_offset`, `fld_next`, und
`rec_add_field(index, name_id, ty, offset)`. `ty_size` eines Records nutzt
`rec_size`; der Checker legt Records aus, bevor er fragt.

### Checker (`kernel/tamxl/check.tmxl`, agent A)

Portierung von `seed/src/lang/sema.rs` über der Knoten-Arena:

```
static embed_read : proc(@u8, u64, @u8, u64) -> u64 = embed_read_unset   -- (path, len, buf, cap) → bytes or SRC_NONE; the path is already joined to the file's directory
proc check_program(require_entry: bool) -> bool in any
```

Ausgaben (alle mit Zugriffsprozeduren, 0-basierte Indizes wie beim Seed):

- Statics `static_count`, `static_name(i)`, `static_ty(i)`,
  `static_size(i)`, `static_init_kind(i)` (`INIT_ZERO`, `INIT_BYTES`,
  `INIT_BLOB`, `INIT_PROC`, `INIT_HANDLER_TABLE`, `INIT_KERNEL_END`),
  `static_init_ref(i)` (eine Referenz in die Blob-Arena für `INIT_BYTES`, ein
  Blob-Index für `INIT_BLOB`, ein Prozedurindex für `INIT_PROC`). Die beiden
  Built-ins `handler_stubs` und `kernel_end` werden zuletzt angehängt, wie beim
  Seed.
- Prozeduren `proc_count`, `proc_name(i)`, `proc_sig(i)` (eine `TY_PROC`-ID),
  `proc_param_count(i)`, `proc_param_name(i, k)`, `proc_local_count(i)`,
  `proc_local_name(i, k)`, `proc_local_ty(i, k)`, `proc_local_mutable(i,
  k)` (Lokale in Deklarationsreihenfolge, `for`-Schleifen fügen `name` und
  `name.limit` hinzu), `proc_body(i)` (Kopf der Anweisungsliste, 0 bei asm),
  `proc_is_asm(i)`, `proc_asm_body(i)` (Stringreferenz), `proc_file(i)`,
  `proc_line(i)`, `proc_vector(i)` (`PROC_NO_VECTOR` = 256, wenn keiner),
  `proc_decl(i)` (der `N_PROC`-Knoten).
- Blobs `blob_count`, `blob_ptr(i)`, `blob_len(i)` in einer Blob-Arena
  (8 MiB): Stringliterale und eingebettete Dateien in der Reihenfolge des
  ersten Auftretens, genau wie der Seed sie ablegt.
- `check_trust_count()`, `check_frame_escapes()`, `check_entry()` (Prozedurindex
  von `kmain` plus eins, 0 wenn nicht vorhanden).
- Knotenannotationen: `ty` = Typ-ID jedes geprüften Ausdrucks; `ref` =
  `REF_LOCAL << 28 | slot`, `REF_PARAM << 28 | i`, `REF_STATIC << 28 | i`,
  `REF_CONST << 28`, `REF_PROC << 28 | i` an Namen, `REF_INTRINSIC << 28 |
  INTR_*` an Intrinsic-Aufrufen (`INTR_HLT` .. `INTR_SET` in der Reihenfolge
  der `intrinsic`-Tabelle des Seeds), der Lokal-Slot an `N_BIND`, der
  Zähler-Slot an `N_FOR` mit dem Limit-Slot in `d`; `cval` mit dem
  `flags`-Bit `FLAG_CONST` (2) für gefaltete Konstanten und `cval` mit
  `FLAG_BLOB` (4) für den Blob-Index von String- und embed-Knoten und von Namen,
  die `str`-Konstanten bezeichnen.

Der Checker durchläuft die Phasen des Seeds in der Reihenfolge des Seeds:
`collect_records`, `collect_names`, `collect_consts` (mit Zykluserkennung),
`ensure_layout` für jeden Record, `collect_procs` (Handler-Vektoren 0..255,
eindeutig, ein Zeigerparameter), `collect_statics` (Initialisierer wie in
`static_init`), dann `check_proc` für jede Prozedur, dann die `kmain`-Regel.
Die Fehlertexte sind die des Seeds; die Darstellung von Typen in Meldungen
folgt `Type::display`. Scopes sind ein Stack aus Einträgen (Namens-ID,
Lokal-Slot) mit Blockmarken; `const_u64` und `ensure_const` werten außerhalb
jedes Prozedur-Scopes aus. Ganzzahlliterale werden nur außerhalb von
Prozeduren (`in_proc`) zu Zeigern, 0 ist überall null. `embed` liest über
`embed_read`, wobei der Pfad per `src_join` an das Verzeichnis der aktuellen
Datei angehängt wird.

### Checker-Test (`kernel/tamxl/tests/check_test.tmxl`)

Schnipsel, die über `lex_file`/`parse_file` gelext und geparst werden; seit
M14 führt ein `thread`-Helfer zwischen den Programmen `arena.reset(compile)`
und die übrigen Resets aus (`compile_begin` tut dasselbe für die Shell).
Positive Fälle prüfen die Annotationen: Typen von Namen, Feldern, Index- und
Deref-Ausdrücken, Zeiger-Spaces, gefaltete Konstanten (alle binären Operatoren,
vorzeichenbehaftete Division und Shifts, `as`-Normalisierung, `sizeof`),
Record-Layouts (Offsets, `align`, Größen, verschachtelte Records und Arrays,
der `str`-Record), statische Initialisierer (Null, Ganzzahl-Bytes,
Big-Endian-Bytes, Arrays mit Auffüllung auf die deklarierte Länge,
`str`-Blobs, Prozedurzeiger, `handler_stubs` und `kernel_end`), Lokale einer
Prozedur einschließlich `for`-Limits, Intrinsics, gezählte Frame-Ausbrüche,
gezähltes trust, der `kmain`-Einstieg. Negative Fälle: jede Fehlermeldung aus
`seed/src/lang/sema_tests.rs` (alle portieren) sowie die, die nur in `sema.rs`
erreichbar sind (Space-Unstimmigkeit, Kontextverletzung, Port-Breite,
`phys@`-Dereferenzierung, gespeicherter oder zurückgegebener frame@,
doppelte Namen, zyklische Konstanten und Records, fehlerhafte
Handler-Signatur, `break` außerhalb von Schleifen, Nicht-bool-Bedingung,
Literalüberlauf, unbekanntes Intrinsic, Argumentanzahlen). Ein differenzieller
Vergleich gegen den Seed über die Kerneldateien (ein Wegwerf-Rust-Werkzeug, das
das `Checked` des Seeds hasht, und ein TamXL-Programm, das die Tabellen der
Portierung hasht) wird dringend empfohlen, wie schon beim Frontend.

### Assembler (`kernel/tamxl/asm.tmxl`, agent C)

Portierung von `seed/src/asm/lexer.rs`, `parser.rs` und `mod.rs` auf `x86.tmxl`:

```
static asm_is_extern : proc(@u8, u64) -> bool = asm_is_extern_unset   -- symbol names the code generator resolves (procs and statics)
proc asm_assemble(src: @u8, len: u64, file: u64, mode: u64, org: i64, out: @u8, cap: u64) -> bool in any
proc asm_out_len() -> u64, asm_symbol_count(), asm_symbol_name(i) -> name id, asm_symbol_value(i) -> i64
proc asm_fixup_count(), asm_fixup_pos(i), asm_fixup_kind(i) (FIX_REL with asm_fixup_end(i), FIX_ABS with asm_fixup_size(i)), asm_fixup_symbol(i) -> name id, asm_fixup_addend(i) -> i64
```

Derselbe Dialekt (`bits`, `org`, `db`..`dq`, `times`, `equ`, `align`, Labels,
lokale Labels, Ausdrücke, `extern`-Verweise über den Hook), dieselben zwei
Durchläufe, dieselben Fehlertexte mit Zeilennummern über `diag`. Test
`kernel/tamxl/tests/asm_test.tmxl`: die Programme aus
`seed/src/asm/tests.rs`, jeder Fehlerfall sowie `boot/stage1.asm` und
`boot/stage2.asm`, eingebettet und bei 0x7C00 und 0x7E00 assembliert, wobei
ihre Bytes mit der Ausgabe des Seeds verglichen werden (`tamxlc build --no-kernel`
schreibt sie in das Image; die erwarteten Bytes werden als Literale im Test
abgelegt).

### Manifest und Image-Writer (`kernel/tamxl/manifest.tmxl`, `kernel/tamxl/image.tmxl`, agent D)

Portierung von `seed/src/manifest.rs` (die TOML-Teilmenge: `[section]`, `key =
"string"`, `key = 123` / `0x..`, `key = ["a", "b"]`, Schlüssel in
Anführungszeichen, Kommentare) und `seed/src/image/mod.rs`:

```
proc manifest_parse(text: @u8, len: u64) -> bool in any
proc manifest_string(section: str, key: str, ref: @u64) -> bool in any     -- string reference
proc manifest_int(section: str, key: str, value: @u64) -> bool in any
proc manifest_int_or(section: str, key: str, default: u64) -> u64 in any
proc manifest_list_count(section: str, key: str) -> u64 in any, manifest_list_item(section: str, key: str, i: u64) -> u64 (string reference)
proc manifest_pair_count(section: str) -> u64, manifest_pair_key(section: str, i: u64) -> u64, manifest_pair_value(section: str, i: u64) -> u64
proc image_build(stage1: @u8, stage1_len: u64, stage2: @u8, stage2_len: u64, stage2_sectors: u64, kernel: @u8, kernel_len: u64, out: @u8, cap: u64) -> u64 in any   -- bytes written, 0 on error
```

Die Tests portieren die Manifest- und Image-Tests des Seeds und parsen die
echte `tamxos.toml` (eingebettet).

## Runde 3 – Code-Generator und Build-Treiber

### Code-Generator (`kernel/tamxl/gen.tmxl`, agent A)

Portierung von `seed/src/lang/codegen.rs` über den Tabellen und
Knotenannotationen des Checkers, Ausgabe über `x86_encode` in den Puffer des
Aufrufers:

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

Dieselbe Struktur wie beim Seed: der `Gen`-Zustand (Codeposition, Fixups,
Prozedur- und Stub-Offsets, Labels und Label-Verweise je Prozedur,
Lokal-Offsets, Parameteranzahl, Schleifen-Stack, Epilog-Label), `emit`,
`emit_rip`, `emit_call`, `new_label`/`bind`/`jmp`/`jcc`/`resolve_labels`,
`mov_imm`, `normalize`, `emit_entry` (beide Einstiegsarten, Byte für Byte),
`gen_proc` (asm-Prozeduren über `asm_assemble` im 64-Bit-Modus bei org 0, wobei
`asm_is_extern` für Prozedur- und Static-Namen antwortet, Fixups mit
addierter Basis übernommen; Fehler an Datei und Zeile der Prozedur plus der
rumpfrelativen Zeile verortet), `emit_stub` (die Fehlercode-Vektoren 8, 10, 11,
12, 13, 14, 17, 21, 29, 30), `symbol_by_name`, `param_mem`/`local_mem`,
`gen_block`, `gen_stmt` (jede Anweisung, die `for`-Schleife mit dem
vorzeichenbehafteten oder vorzeichenlosen Vergleich), `storage_type`,
`local_type`, `space_of`, `load` (Port-Breiten, Big-Endian-`xchg`/`bswap`,
`movsxd` für i32), `store`, `gen_addr` (Faltung konstanter Indizes),
`gen_expr` (zuerst gefaltete Konstanten, Blobs, Namen, Places, unär, Cast- und
trust-Normalisierung), `gen_binary` (Kurzschluss-Logik, `cqo`/`idiv` für
vorzeichenbehaftet, `sar` für vorzeichenbehaftete Shifts, die
Bedingungscodes), `gen_call`, `gen_intrinsic` (alle fünfzehn) und `finish`
(Blob-Layout: Text, 8-Byte-Ausrichtung, Blobs mit je einem 8-Byte-Längenpräfix,
Statics mit Bytes-, Blob-, Prozedur-, Handler-Tabellen- und
kernel_end-Initialisierern, 16-Byte-Ausrichtung, bss mit 8-Byte-Ausrichtung je
Static, der Stack nach einer 16-Byte-Ausrichtung, Symbole, Fixup-Auflösung mit
„32-bit absolute fixup out of range“, `patch_entry_bss_count` mit „bss too
large“). Kein Listing.

Die Kapazitäten stehen in der Tabelle unter [Kapazitäten und Spitzenlast](#kapazitäten-und-spitzenlast).

### Code-Generator-Test (`kernel/tamxl/tests/gen_test.tmxl`)

Zwei Arten von Prüfungen: (1) Bytevergleich mit dem Seed: Schnipsel, die mit
`ENTRY_HOST` kompiliert werden und deren erwartete Bytes vom Seed stammen (ein
Wegwerf-Rust-Werkzeug auf der Seed-Bibliothek, das `Output.blob` für ein
Schnipsel ausgibt; die Bytes werden als `str`-Literale abgelegt), mit
Abdeckung von Einstiegs-Stub, einer Prozedur mit Lokalen und Parametern, jeder
Anweisungsart, jedem binären Operator vorzeichenbehaftet und vorzeichenlos,
Laden und Speichern jeder Breite und jedes Space (Port, mmio, Big-Endian),
Aufrufen über Namen und Zeiger, Intrinsics, String-Blobs, statischen
Initialisierern jeder Art, einem Handler-Stub mit und ohne Fehlercode und
einer asm-Prozedur mit extern-Verweis; (2) Ausführung: Der Host-Harness bildet
das bss des Tests ausführbar ab, sodass ein mit `ENTRY_HOST` in einen
statischen Puffer kompiliertes Schnipsel im selben Prozess laufen kann: die
Relokationen mit der Adresse des Puffers anwenden (`trust u64 &buf[0]`), den
Pufferanfang per `trust` auf `proc() -> u64` casten und aufrufen; den
zurückgegebenen Wert für Arithmetik, Schleifen, Records, Arrays, Aufrufe,
String-Länge, `for` mit vorzeichenbehaftetem Bereich und verschachtelte
Prozedurzeiger prüfen. Ein differenzieller Vergleich über den Kernel (Hash des
Blobs und der Symbole des Seeds gegen die der Portierung) wird dringend
empfohlen, wie in den früheren Runden.

### Build-Treiber (`kernel/tamxl/build.tmxl`, lead) und der Shell-Befehl `build`

```
static build_write : proc(@u8, u64, @u8, u64) -> bool = build_write_unset   -- (name, len, data, n): writes a file, replacing it
proc build_run(manifest: @u8, len: u64) -> bool in any
proc build_image_len(), build_kernel_len(), build_kernel_sectors(), build_text_size(), build_bss_size()
```

`build_run` spiegelt `run_build`/`compile_kernel` in `seed/src/build.rs` ohne
den `[generated]`-Schritt (eingebettete Dateien kommen über `embed_read`): liest
das Manifest über `src_read`, assembliert Stage 1 bei 0x7C00 und Stage 2 bei
0x7E00 im 16-Bit-Modus (Fixups sind ein Fehler: „boot code cannot reference
external symbols“), lädt, prüft und erzeugt den Kernel (`load_address`,
`stack_size`, `sources`, `ENTRY_BOOT`), baut das Image mit `image_build` und
schreibt es unter dem Namen `image.out` des Manifests über `build_write`.
Statische Puffer: 4 MiB für den Kernel-Blob, 4 MiB und 128 KiB für das Image. Der
Shell-Befehl `build <manifest>` gibt die zwei Berichtszeilen des Seeds aus
(`kernel: N procedures, M statics, text T bytes, blob B bytes, bss S bytes, K
trust casts` und `wrote <name> (<bytes> bytes: stage1 512, stage2 <n> sectors,
kernel <k> sectors)`).

### Selbst-Hosting-Test (`scripts/selfhost-test.ps1`, lead)

Lädt `tamxos.toml`, `boot/*.asm` und den `.tmxl`-Baum mit `scp -O -r` hoch,
führt `build tamxos.toml` auf TamXOs aus, lädt `tamxos.img` herunter und
vergleicht es Byte für Byte mit `build/tamxos.img` aus dem lokalen Seed-Build
desselben Baums mit derselben `.env`.

## Hinweise aus späteren Runden

- M87a (1.8.0, ADR 0129): Der Codegenerator ist eine Absenkung in
  `kernel/tamxl/gen.tmxl` und ein x86-Emitter in
  `kernel/tamxl/gen_x86.tmxl`, wie der des Seeds in
  `seed/src/lang/codegen/` ([m87-design.md](m87-design.md)).
- M87c (1.8.2, ADR 0131): `gen_emit.tmxl` wählt nach `gen_target`
  zwischen dem x86-Emitter (`gx_`, `gen_x86.tmxl`) und dem
  AArch64-Emitter (`ga_`, `gen_a64.tmxl`).
