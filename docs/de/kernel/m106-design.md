# M106 – Bereiche und Fallunterscheidung

Die zweite Runde von Roadmap 9 ([roadmap9.md](../roadmap9.md)): `match`
nimmt Ganzzahlen und Bools mit Werten und Bereichen und zeigt, dass jeder
Wert genau einmal gedeckt ist, `..=` schreibt einen inklusiven Bereich,
und `for` bekommt `..=`, einen konstanten Schritt `by s` und `reverse`,
sicher gegen Überlauf. Beide Compiler ergeben dieselben Bytes; die
Editoren kennen das neue Token (ADR 0156).

## Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/lang/lexer.rs` | `..=` in `PUNCTS` vor `..` |
| `seed/src/lang/ast.rs` | `CaseItem { lo, hi, inclusive }` in `MatchArm.items`, `StmtKind::For { inclusive, step, reverse }` |
| `seed/src/lang/parser.rs` | `case_item`, `binding_of`, `eat_word` für `by` und `reverse` |
| `seed/src/lang/sema.rs` | `check_value_match`, `case_value`, `value_key`, `value_keys`, `show_value`, `union_of_subject`, der Schritt von `for`, `case_widths` |
| `seed/src/lang/codegen/mod.rs` | `gen_value_match`, das `for` mit Schritt und rückwärts, `for_range_test`, `for_range_step`, `case_eq` und `case_range` des Traits |
| `seed/src/lang/codegen/x86.rs`, `a64.rs` | die vier Operationen |
| `seed/src/lang/range_tests.rs`, `a64_tests.rs` | die Tests der Runde |
| `kernel/tamxl/token.tmxl`, `lexer.tmxl` | `P_RANGE_INCL` 41 |
| `kernel/tamxl/parser.tmxl` | `ps_eat_word`, `ps_case_item`, `ps_binding_item`, das neue `ps_match_arm` |
| `kernel/tamxl/ast.tmxl` | `N_RANGE` 62, `FLAG_INCLUSIVE`, `FLAG_REVERSE` |
| `kernel/tamxl/check.tmxl` | `ck_value_match`, `ck_case_value`, `ck_value_key`, `ck_key_min`, `ck_key_max`, `ck_items_cover`, `ck_diag_value`, `ck_union_of_subject`, der Schritt in `ck_stmt_for` |
| `kernel/tamxl/gen.tmxl`, `gen_emit.tmxl`, `gen_x86.tmxl`, `gen_a64.tmxl` | `gen_value_match`, `gen_stmt_range_for`, die vier Operationen als `ge_`, `gx_` und `ga_`; die Symboltabelle mit 32768 |
| `kernel/tamxl/source.tmxl` | der Quellpuffer mit 512 KiB je Datei, dem `check_test.tmxl` bei 256 KiB entwuchs |
| `kernel/tamxl/tests/` | `front_test`, `check_test`, `gen_test`, `gen_a64_test`, die Schnipsel in `gen_snippets.tmxl` |
| `lib/tamxl/lexer.tmxl`, `kernel/tests/edit_test.tmxl` | die Lexer-Kopie des Editors mit `..=` |
| `kernel/tests/lang/for_test.tmxl`, `match_test.tmxl` | die Merkmale von Ende zu Ende |
| `editors/vscode/` | `..=` im Lexer und in der Grammatik, `by` und `reverse` im Kopf eines `for`, zwei Schnipsel |

## Token und Knoten

`P_RANGE_INCL` ist 41, hinter den zusammengesetzten Zuweisungen;
`punct_lookup` probiert 31 bis 41 zuerst, also gewinnt `..=` vor `..` (3).
`PUNCTS` des Seeds stellt `..=` zu den anderen Zeichen aus drei Bytes.

| Knoten | Felder |
| --- | --- |
| `N_FOR` | `val` Namens-ID, `a` von, `b` bis, `c` Rumpfkopf, `e` Label, `cval` der Knoten des Schritts oder 0, `flags` `FLAG_INCLUSIVE` (256) und `FLAG_REVERSE` (512); der Prüfer legt den Platz des Zählers in `ref` und den der Grenze in `d` |
| `N_CASE` | `a` der erste Eintrag, über `next` verkettet, `b` Rumpfkopf, `cval` die Namens-ID der Bindung mit `FLAG_BINDS`; `val` bleibt 0 |
| `N_RANGE` (62) | `a` lo, `b` hi, `flags` `FLAG_INCLUSIVE` für `..=`; der Prüfer legt die Breite in `cval`, 0 für jeden Wert des Typs |

Ein Eintrag ist ein beliebiger Ausdruck; ein einzelner Eintrag
`Name(name)` wird zum `N_NAME` von `Name` mit der Bindung in `cval`, so
wie der Seed ihn zu `CaseItem { lo: Name }` mit `bind` macht. Das
`N_CALL`, aus dem er kam, bleibt ungenutzt in der Arena. Vor M106 stand
der erste Fallname in `val` und die übrigen in `a`; Union-`match` liest
jetzt jeden Namen aus `a`.

## Prüfer

`match` prüft sein Subjekt zuerst als Ausdruck. Ein Ganzzahl- oder
`bool`-Typ (durch einen Namen hindurch und ohne die Markierung) geht zum
Wert-`match`, alles andere zum Union-`match`, dessen Meldung für ein
falsches Subjekt jetzt „match needs a union, an integer, a bool or a
pointer to a union, found T“ lautet (`is` behält seine eigene).

Das Wert-`match`:

1. Ein Feld-, Index- oder Dereferenz-Subjekt durchläuft `check_access`;
   ein geheimes Subjekt ist „secret values cannot steer control flow“.
2. Der verborgene Platz `match.N` wird angelegt, wie bei einer Union.
3. Je Arm der Reihe nach: eine Bindung ist „a binding needs a union
   case“; jeder Eintrag und beide Enden eines Bereichs werden als Werte
   mit dem Typ des Subjekts als Hinweis geprüft, mit ihm verträglich, und
   gefaltet („expected a compile-time constant“). Ein Bereich, dessen
   erster Schlüssel über seinem letzten liegt, oder bei `..` auf ihm, ist
   „empty range 5 .. 5“. Die Breite eines Bereichs ist `top − lo + 1` in
   64 Bit, 0, wenn der Bereich jeden Wert hält. Dann der Rumpf des Arms.
4. Schlüssel ordnen die Werte: Der Schlüssel eines vorzeichenbehafteten
   Werts ist der Wert mit gekipptem Bit 63, jeder andere Wert ist sein
   eigener Schlüssel. Über alle Paare von Einträgen in Quellreihenfolge
   ist der größere erste Schlüssel zweier überlappender ein doppelter
   Wert; der kleinste wird am Arm des zweiten Eintrags gemeldet, der ihn
   hält.
5. Der kleinste fehlende Schlüssel ist der erste Schlüssel des Typs oder
   der Schlüssel hinter dem letzten eines Eintrags, wenn kein Eintrag ihn
   hält. Ohne `else` ist ein fehlender Wert „match does not cover 7“; mit
   `else` und keinem fehlenden „else is unreachable: every value is
   covered“; sonst der `else`-Block.

Beide Compiler gehen die Einträge in derselben Reihenfolge durch; der
Seed hält sie in einem Vektor, der Compiler in TamXL geht die Arme erneut
durch (`ck_items_cover`) und braucht so keine Tabelle.

`for` prüft einen Schritt nach dem Bereich: ein Wert mit dem Typ des
Zählers als Hinweis, mit ihm verträglich, gefaltet, nicht 0 und bei einem
vorzeichenbehafteten Zähler nicht negativ („for step must be a constant
above 0“). Für die Indexbeweise bekommt ein Zähler von `..= c` die Grenze
`c + 1`, außer `c` ist das größte `u64`.

## Abbildung

Das Wert-`match`:

```
gen_expr(subject); store_frame(hidden)
je Arm:   load_frame(hidden)
          je Eintrag: case_eq(v, body) | case_range(lo, width, body) | jump(body) für den ganzen Bereich
          jump(next); body: Block; jump(end); next:
else-Block; end:
```

Das `for` mit Schritt oder rückwärts (ohne `..=`, `by` und `reverse`
bleibt die alte Folge):

```
gen_expr(from) → low; gen_expr(to) → high      -- low/high: Zähler/Grenze, rückwärts Grenze/Zähler
for_range_test(low, high, signed, inclusive, end)
top: Rumpf; next: for_range_step(counter, limit, step, reverse, end); jump(top); end:
```

| Operation | x86-64 | AArch64 |
| --- | --- | --- |
| `case_eq` | `cmp rax, imm32` vorzeichenerweitert, sonst `mov rcx, imm64; cmp rax, rcx`; `je` | `cmp x0, #imm12` oder über x17; `b.eq` |
| `case_range` | `mov rcx, rax`, `sub rcx, lo` (rdx über 32 Bit), `cmp rcx, width` (rdx über 31 Bit), `jb` | `x16 = x0 − lo` (x0 selbst bei 0), `cmp` mit x17 über 12 Bit, `b.lo` |
| `for_range_test` | `mov rax, [low]; cmp rax, [high]`, `jge`/`jae` oder `jg`/`ja`, dann `dec qword [high]` bei `..` | `ldr x0`, `ldr x1`, `cmp`, `b.ge`/`b.hs` oder `b.gt`/`b.hi`, dann `sub x1, x1, #1; str x1` bei `..` |
| `for_range_step` | `mov rax, [bound]; sub rax, [counter]` (abwärts umgekehrt), `cmp rax, step` (rcx über 31 Bit), `jb end`, `add`/`sub qword [counter], step` | `ldr x0, ldr x1`, `sub x1`, `cmp x1, step`, `b.lo end`, `add`/`sub x0`, `str x0` |

Ein Rahmenplatz jenseits von ±256 Bytes geht auf AArch64 wie überall über
x16; `for_range_test` und `for_range_step` rechnen ihn für das Speichern
neu. Jede Operation beginnt in der einfachen Form (ADR 0145).

## Tests

- Seed: `range_tests.rs` (das Token, die Syntax und ihre Fehler, jede
  Ablehnung des Prüfers, Programme auf dem Host: `u8 ..= 255`, Schritte,
  die das Ende verfehlen, `u64` nahe der Spitze mit Schritten über 32
  Bit, `reverse` bis 0, die Extreme von `i64`, `continue` und `break` in
  jeder Form, Wert-`match` jeder Breite, Konstanten über 32 Bit, benannte
  Typen, Big-Endian-Felder, das Subjekt einmal, die eine Prüfung eines
  run-Programms) und `a64_tests.rs` (die AArch64-Folgen).
- Compiler in TamXL: `front_test` 3 (die 41 Zeichen), 20, 22 (die Liste
  der Einträge), `check_test` 3241–3244, 3362–3365, 3394, 3395,
  6201–6214 und 6301–6348 mit den Meldungen und Zeilen des Seeds,
  `gen_test` 5101–5112 und `gen_a64_test` 3053–3055.
- Schnipsel in `gen_snippets.tmxl`: `GC_FOR_RANGE_SRC` (jede Form von
  `for`, Schritte über 32 Bit, ein Rahmen über 256 Bytes, Indexbeweise),
  `GC_VALUE_MATCH_SRC` (jede Breite, Direktwerte um 12 und 32 Bit,
  `i64`-Extreme, `bool`, ein benannter Typ, ein Big-Endian-Feld, ein
  ganzer Bereich) und `GC_SANDBOX_MATCH_SRC`; die Bytes stammen vom
  Hilfswerkzeug aus M105.
- `kernel/tests/lang/for_test.tmxl` und `match_test.tmxl` laufen mit
  `tamxlc run`, in `arm-host-test`, in `dev-test` und in
  `cross-selfhost-test`.
- Code ohne die neuen Formen behält seine Bytes: Die Listings jedes
  Programms, jeder Kurs-, Reihen- und Host-Testdatei (einfach,
  eingeschränkt und aarch64) und die Abbilder der drei Manifeste sind mit
  dem neuen Seed gleich; die abweichenden Dateien binden eine geänderte
  Datei ein. Die Programme von `tamxos-apps` ergeben mit altem und neuem
  Seed dieselben Bytes.
