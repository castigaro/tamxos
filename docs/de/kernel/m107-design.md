# M107 – Die vorzeichenbehafteten Ganzzahlen i8 und i16

Die dritte Runde von Roadmap 9 ([roadmap9.md](../roadmap9.md)): `i8` und
`i16` sind vorzeichenbehaftete Ganzzahltypen mit allem, was `i32` kann,
in beiden Compilern Byte für Byte gleich und den Editoren bekannt
(ADR 0157). Kein Befehl und keine Emitter-Operation ist neu.

## Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/lang/types.rs` | `IntKind::I8` und `I16` hinter `U32Be`: `bytes`, `signed`, `name`, `from_name`, `normalize`, `fits_literal`, `INT_TYPES` |
| `seed/src/lang/sema.rs` | das Falten von Gleitkomma nach `i8` und `i16` in `convert_const` |
| `seed/src/lang/codegen/x86.rs`, `a64.rs` | die vorzeichenerweiternden Ladebefehle, das Normalisieren und die Grenzen der Umwandlung aus Gleitkomma |
| `seed/src/lang/small_ints_tests.rs`, `a64_tests.rs` | die Tests der Runde |
| `kernel/tamxl/types.tmxl` | `IK_I8` 9, `IK_I16` 10, `TY_ID_I8` 14, `TY_ID_I16` 15, `ik_type_id` und die `ik_*`-Prozeduren |
| `kernel/tamxl/check.tmxl` | die Typnamen und die Basen benannter Typen über `ik_type_id` |
| `kernel/tamxl/float.tmxl` | `SF_IK_I8`, `SF_IK_I16` und ihre Grenzen in `sf_int_max` und `sf_to_int` |
| `kernel/tamxl/gen_x86.tmxl`, `gen_a64.tmxl` | das Laden, das Normalisieren und die Umwandlung wie im Seed |
| `kernel/tamxl/tests/` | `front_test` 26, `check_test` 6401–6438, `gen_test` 5201–5212, `gen_a64_test` 3056–3058, drei Schnipsel in `gen_snippets.tmxl` |
| `lib/tamxl/lexer.tmxl`, `kernel/tests/edit_test.tmxl` | `tl_is_type_name` kennt `i8` (`i16` nahm es schon) |
| `kernel/tests/lang/small_ints_test.tmxl` | die Typen von Ende zu Ende |
| `editors/vscode/` | die Typnamen der Grammatik und die Hover-Texte von `i8` und `i16` |

## Arten und Typ-IDs

Der Seed hängt die beiden Arten an `IntKind` an, also wächst
`INT_TYPES`, das `plain()` nach der Art indiziert, auf zehn Einträge. Der
Compiler in TamXL hält bei den Arten die Reihenfolge des Seeds, `IK_I8` 9
und `IK_I16` 10. Vor dieser Runde war eine Art auch die ID ihres Typs,
und `TY_ID_BOOL` 9 bis `TY_ID_F64` 13 folgen auf die acht Arten. Die
neuen Typen bekommen die IDs danach:

| Art | ID |
| --- | --- |
| `IK_U8` 1 … `IK_U32BE` 8 | dieselbe Zahl |
| `IK_I8` 9 | `TY_ID_I8` 14 |
| `IK_I16` 10 | `TY_ID_I16` 15 |

`ty_reset` legt sie zuletzt an, und `ik_type_id` bildet eine Art auf ihre
ID ab, wo immer aus einer Art ein Typ wird: ein Typname in
`ck_resolve_type`, die Basis eines benannten Typs in `ck_collect_named`
(`nm_kinds` hält die ID der Basis) und die Sicht in Host-Reihenfolge
eines Big-Endian-Typs in `ty_view`.

## Prüfer

An den Regeln des Prüfers ist nichts neu; sie lesen die Art. `ik_signed`
macht Vergleiche, Division, Rest, `>>`, die Tests von `for` und die
Schlüssel eines Wert-`match` vorzeichenbehaftet. `ik_fits_literal` nimmt
0 bis 127 bzw. 32767 und die vorzeichenerweiterten negativen Muster,
`ik_normalize` schneidet einen gefalteten Wert ab und erweitert ihn mit
Vorzeichen, und `sf_to_int` sättigt eine gefaltete Umwandlung aus
Gleitkomma auf den vorzeichenbehafteten Bereich. Der Indexbeweis über den
Typ (`ck_index_proven`) kennt den größten Wert nur der Typen ohne
Vorzeichen, also behält ein Index vom Typ `i8` oder `i16` seine Prüfung.
Ein Record, eine Union oder ein benannter Typ namens `i8` oder `i16`
trifft über `ik_from_name` auf die Prüfung der eingebauten Typnamen.

## Code

| | x86-64 | AArch64 |
| --- | --- | --- |
| Laden `i8` | `movsx rax, byte [m]` | `ldrsb x, [m]` |
| Laden `i16` | `movsx rax, word [m]` | `ldrsh x, [m]` |
| Normalisieren | `movsx rax, al`, `movsx rax, ax` | `sxtb x, w`, `sxth x, w` |
| Speichern | `mov [rcx], al`, `mov [rcx], ax` | `strb`, `strh` |
| aus Gleitkomma | NaN 0, `jbe` unter -128.0 (-32768.0), `jae` ab 127.0 (32767.0), `cvttsd2si`, das Normalisieren | `fcvtzs`, Klemmen auf 127 und -128 (32767 und -32768), das Normalisieren |

Ein Local wird über seinen Rahmenplatz mit denselben Ladebefehlen gelesen
(`movsx rax, byte [rbp + d]`, auf AArch64 die unskalierte Form oder x16
jenseits von ±256 Bytes). Umwandlungen in Gleitkomma brauchen nichts
Neues: Der Wert ist in seinem Wort vorzeichenerweitert, also nehmen
`cvtsi2sd` und `scvtf` ihn als `i64`.

## Tests

- Seed: `small_ints_tests.rs` (Typnamen und ihre Ablehnungen, Literale,
  die Indexprüfung eines negativen Index, die Bytes des Ladens und
  Normalisierens, Überlauf, Division, Rest und Schieben mit Vorzeichen,
  die Umwandlungen in jede Richtung gefaltet und zur Laufzeit, Orte jeder
  Art in einem einfachen und einem run-Programm, die Deckung eines
  Wert-`match`) und `a64_tests.rs` (`ldrsb`, `ldrsh`, `sxtb`, `sxth` und
  das Klemmen).
- Compiler in TamXL: `front_test` 26 (die Namen als Typ und als Wert),
  `check_test` 6401–6438 mit den Meldungen und Zeilen des Seeds,
  gefalteten Konstanten und Vorbelegungen, `gen_test` 5201–5203 und
  `gen_a64_test` 3056–3058 (die Schnipsel `GC_SMALL_INTS_SRC`,
  `GC_SMALL_CONVERT_SRC` und `GC_SANDBOX_SMALL_INTS_SRC`, mit einem
  Rahmen über 256 Bytes und `mmio@`-Ladebefehlen) und die Läufe 5211 und
  5212.
- `kernel/tests/lang/small_ints_test.tmxl` läuft mit `tamxlc run`, in
  `arm-host-test`, in `dev-test` und in `cross-selfhost-test`.
- Code ohne die neuen Typen behält seine Bytes: Die Listings jedes
  Programms, jeder Kurs-, Reihen- und Host-Testdatei (einfach,
  eingeschränkt und aarch64) und die Abbilder der drei Manifeste sind mit
  dem neuen Seed gleich; die abweichenden Dateien binden eine geänderte
  Datei ein. Die Programme von `tamxos-apps` ergeben mit altem und neuem
  Seed dieselben Bytes.
