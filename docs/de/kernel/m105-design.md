# M105 – Zusammengesetzte Zuweisung und benannte Schleifen

Die erste Runde von Roadmap 9 ([roadmap9.md](../roadmap9.md)): `+=` und
seine neun Geschwister ändern einen Place in einer Anweisung, die den
Place einmal auswertet, und ein Label vor `while`, `loop` oder `for` lässt
`break` und `continue` die Schleife nennen, die sie verlassen. Beide
Compiler ergeben dieselben Bytes; die Editoren kennen die neuen Token
(ADR 0155).

## Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/lang/lexer.rs` | `PUNCTS` mit `<<=`, `>>=`, `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `\|=` vor ihren Präfixen; `xor=` aus dem Wort `xor` |
| `seed/src/lang/ast.rs` | `StmtKind::Assign { op: Option<BinOp> }`, `label` an `While`, `Loop` und `For`, `Break(Option<String>)`, `Continue(Option<String>)` |
| `seed/src/lang/parser.rs` | das Label vor einer Schleife, das Label nach `break` und `continue` (`loop_target`), `compound_op` |
| `seed/src/lang/sema.rs` | `check_compound`, `binary_rule` (die Operandenregeln von `check_binary`, gemeinsam genutzt), `fold_binary`, `loop_labels`, `check_loop_label`, `enter_loop`, `leave_loop` |
| `seed/src/lang/codegen/mod.rs` | `gen_compound`, das Label in `loops`, `loop_target` |
| `seed/src/lang/assign_tests.rs`, `sandbox_tests.rs` | die Tests der Runde |
| `kernel/tamxl/token.tmxl` | `P_SHL_ASSIGN` 31 bis `P_XOR_ASSIGN` 40, `P_FIRST_COMPOUND`, `punct_lookup` |
| `kernel/tamxl/lexer.tmxl` | `xor=` |
| `kernel/tamxl/parser.tmxl` | `ps_compound_op`, `ps_stmt_labelled`, Labels nach `break` und `continue` |
| `kernel/tamxl/ast.tmxl` | die Bedeutung von `val` an `N_ASSIGN` und von `e` an den Schleifen, `N_BREAK` und `N_CONTINUE` |
| `kernel/tamxl/check.tmxl` | `ck_stmt_compound`, `ck_binary_rule`, `ck_loop_label`, `ck_check_loop_label`, `ck_find_loop_label`, `ck_enter_loop` |
| `kernel/tamxl/gen.tmxl` | `gen_compound`, `g_loop_label`, `gen_loop_target` |
| `kernel/tamxl/tests/` | `front_test`, `check_test`, `gen_test`, `gen_a64_test`, die Schnipsel in `gen_snippets.tmxl` |
| `lib/tamxl/lexer.tmxl`, `programs/edit/view.tmxl` | die Lexer-Kopie des Editors mit den neuen Token; `xor=` als Schlüsselwort gefärbt |
| `kernel/tests/edit_test.tmxl`, `kernel/tests/lang/assign_test.tmxl` | die Lexer-Kopie gegen den Lexer des Compilers; das Merkmal von Ende zu Ende |
| `editors/vscode/lib/lexer.js`, `syntaxes/tamxl.tmLanguage.json` | die Token; Scopes für die zusammengesetzten Operatoren, Labels und `break name` |

## Token

| Nummer | Text | Nummer | Text |
| --- | --- | --- | --- |
| 31 `P_SHL_ASSIGN` | `<<=` | 36 `P_DIV_ASSIGN` | `/=` |
| 32 `P_SHR_ASSIGN` | `>>=` | 37 `P_REM_ASSIGN` | `%=` |
| 33 `P_ADD_ASSIGN` | `+=` | 38 `P_AND_ASSIGN` | `&=` |
| 34 `P_SUB_ASSIGN` | `-=` | 39 `P_OR_ASSIGN` | `\|=` |
| 35 `P_MUL_ASSIGN` | `*=` | 40 `P_XOR_ASSIGN` | `xor=` |

Die Nummern 1 bis 30 behalten ihre Bedeutung; `punct_lookup` versucht
zuerst 31 bis 40 und dann 1 bis 30, was der längste Treffer des Seeds
ist, denn jedes neue Zeichen ist länger als das, mit dem es beginnt.
`xor=` kommt nie aus `punct_lookup`: Der Lexer macht aus dem
Schlüsselwort `xor` ein `P_XOR_ASSIGN`, wenn `=` direkt folgt und kein
zweites `=`. `PUNCTS` des Seeds behält seine Reihenfolge der Versuche und
stellt die Zeichen aus drei Bytes an den Anfang. Vor M105 wurde `a<<=b`
zu `<<` und `=` (ein späterer Fehler); jetzt ist es ein Token, was den
Lexer-Test von `front_test` änderte.

## Knoten

`N_ASSIGN` hält das `BIN_*` des Operators in `val`, 0 für `<-`.
`N_WHILE`, `N_LOOP`, `N_FOR`, `N_BREAK` und `N_CONTINUE` halten die
Namens-ID eines Labels in `e`, 0 ohne Label. Der Parser legt für ein
Label keinen Knoten an; `ps_stmt_labelled` parst die Schleife und
schreibt `e` danach.

## Prüfer

`t op= e`:

1. Ein Name als Ziel wird markiert wie das Ziel von `<-` (`guest_skip`,
   `FLAG_GUEST_SKIP`).
2. Das Ziel wird als Ausdruck geprüft und muss ein veränderlicher Place
   sein (`require_mutable_lvalue`); ein Record, Array oder eine Union ist
   „records and arrays cannot be assigned as a whole“; sein Space
   besteht `check_access`.
3. Der Wert wird mit dem Typ des Ziels als Hinweis geprüft, bei `<<=` und
   `>>=` ohne.
4. `binary_rule(op, Typ des Ziels, Typ des Werts)` wendet die
   Operandenregeln von `t op e` in der Zeile der Anweisung an und liefert
   den Ergebnistyp.
5. `require_storable(Typ des Ziels, Ergebnis)` speichert das Ergebnis;
   ein geheimes Ergebnis in einem gewöhnlichen Place zählt als geheimer
   Store.

Die Meldungen sind die von `<-` und des binären Operators; keine Meldung
ist neu. Labels: ein Eintrag je Schleifentiefe, der Name des Labels oder
keiner (Seed `loop_labels`, TamXL `ck_loop_label` mit 64 Einträgen – der
Generator lehnt tiefere Verschachtelung ohnehin ab). Das Label einer
Schleife wird vor ihrer Bedingung oder ihrem Bereich geprüft: „loop label
'x' is already used by an enclosing loop“. `break x` und `continue x`
suchen das Label von innen nach außen: „unknown loop label 'x'“. Die
Schleife, die sie verlassen, hat den Index `target`; die innerste
gehaltene Sperre oder betretene Domain wird verlassen, wenn sie in einer
Tiefe über `target` genommen wurde. Das hält die alte Regel für ein
`break` ohne Label (genommen in der aktuellen Tiefe) und gibt ihre
Meldungen.

## Abbildung

`gen_compound`, mit den vorhandenen Operationen der Emitter:

```
gen_addr(t)
check_addr(width of t's storage type)   -- not for a local or static by name
push
load(space, storage type)               -- a local: load_frame(slot, its type)
push
gen_expr(e)
pop_left
binary(op, signed) + normalize(t's type) -- or float_binary(op, kind)
pop_second
store(space, storage type)              -- a local: the whole 64-bit slot
```

Ein Big-Endian-Feld tauscht beim Laden und beim Speichern, ein
`mmio@`-Place wird je einmal geladen und gespeichert, ein `port@`-Place
nimmt ein `in` und ein `out`. Der Schleifenstapel der Abbildung trägt das
Label jeder Schleife (Seed `loops`, TamXL `g_loop_label`); `break` und
`continue` springen zu den Marken der innersten Schleife oder der
umgebenden mit diesem Namen.

## Tests

- Seed: `assign_tests.rs` (Token, Syntax, jede Ablehnung, Programme auf
  dem Wirt mit Umlauf auf `u8`, Division mit Vorzeichen, Schieben um ein
  `u8`, `f32` und `f64`, Big-Endian-Felder, `a[f()] += 1` ruft `f` einmal,
  Labels aus `for`, `while` und `loop`), und in `sandbox_tests.rs` eine
  Adressprüfung für `q^ += 5` und keine für eine lokale Variable oder
  einen Static mit Namen.
- Compiler in TamXL: `front_test` 3 (40 Zeichen, längster Treffer, `xor=`)
  und 25 (Knoten, Labels, Parserfehler), `check_test` 6001–6022 und
  6101–6111 mit den Meldungen und Zeilen des Seeds, `gen_test` 5001–5013
  und `gen_a64_test` 3048–3052.
- Schnipsel in `gen_snippets.tmxl`: `GC_COMPOUND_SRC` (jeder Operator und
  jede Breite, Statics, Felder, Elemente, ein benannter Typ),
  `GC_COMPOUND_FLOAT_SRC`, `GC_COMPOUND_PLACES_SRC` (Big-Endian, `mmio@`,
  `secret`), `GC_COMPOUND_PORTS_SRC` (nur x86, da aarch64 kein `port@`
  hat), `GC_LABELS_SRC` und `GC_SANDBOX_COMPOUND_SRC`. Ihre x86-Bytes und
  Meta-Hashes kamen aus einem Hilfswerkzeug über die Seed-Bibliothek, das
  den Blob mit Läufen von Null-Bytes als `z` und ihrer Anzahl ausgibt und
  das Layout hasht wie `gt_meta_hash`; die AArch64-Bytes sind, was
  `dump_gen_snippets` schreibt. Das Hilfswerkzeug liegt nicht im
  Repository.
- `kernel/tests/lang/assign_test.tmxl`: jeder Operator, die Breiten,
  Operatoren mit Vorzeichen, Gleitkomma, Places hinter Zeigern, ein Index
  mit Aufruf, Big-Endian-Felder und jede Form von `break` und `continue`
  mit Label, ohne Kerneldatei; er läuft mit `tamxlc run`, in
  `arm-host-test`, in `dev-test` und in `cross-selfhost-test`.
- `edit_test` 1: die Lexer-Kopie liefert für die neuen Zeichen die Token
  des Compilers. VS Code: `grammar.test.js` und `parser.test.js`.
- Code ohne das Merkmal behält seine Bytes: Die Listings jeder Programm-,
  Kurs-, Reihen- und Host-Test-Datei (normal, eingeschränkt und aarch64)
  und die Kernel-Images der drei Manifeste sind mit dem neuen Seed
  gleich.
