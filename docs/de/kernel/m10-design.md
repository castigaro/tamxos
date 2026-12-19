*Deutsche Fassung von [docs/kernel/m10-design.md](../../kernel/m10-design.md); das englische Original ist maßgeblich.*

# M10-Entwurf – Indextypen, Mehrfach-Fall-Arme und die is-Bindung

M10 fügt Seed und Port `type Name = IntType`, `case A, B then` und `if u is
Case(x) then` hinzu (ADR 0015), stellt die Indizes des Compilers auf benannte
Typen um und hält fest, was der Checker dabei gefunden hat. Seed und Port
müssen weiterhin dasselbe Image erzeugen; die Befehlssequenzen für die neuen
Formen werden hier festgelegt.

## Syntax

- Neues Schlüsselwort `type` (38 in `token.tmxl` des Ports).
- Deklaration, oberste Ebene: `type BlobIndex = u64`. Die rechte Seite muss
  ein Ganzzahltypname sein (`u8`..`u64`, `i32`, `i64`; nicht `bool`, kein
  Big-Endian-Ablagetyp, kein anderer benannter Typ: „a named type needs an
  integer base type“). Seed-AST: `TypeDecl { name, base: TypeExpr, line, file
  }` in `Program.types`; Port: `N_TYPE_DECL` (`val` Namens-Id, `a`
  Basistypknoten) in einer neuen Liste `prog_types`.
- Mehrfach-Fall-Arm: `case A, B then` – der Parser sammelt eine Liste von
  Fallnamen; eine Bindung `(x)` nach der Liste ist ein Parse-Fehler („a
  binding needs a single case“). Seed: `MatchArm.cases: Vec<String>` ersetzt
  `case`; Port: `N_CASE` erhält die zusätzlichen Namen als Liste von
  `N_NAME`-Knoten in `a` (erster zusätzlicher), `val` bleibt der erste Fall.
  Seit M106 steht jeder Eintrag, auch der erste, in `a`
  ([m106-design.md](m106-design.md#token-und-knoten)).
- Is-Bindung: In `parse_cast` darf auf `is Ident` ein `( Ident )` folgen;
  Seed `ExprKind::IsBind(Box<Expr>, String, String)`, Port `N_IS` mit `cval` =
  Id des gebundenen Namens und gesetztem Bit 8 in `flags` (`FLAG_BINDS`).

## Typen

- Seed: `Type::Named(usize)` indiziert `Checked.named: Vec<(String,
  IntKind)>`; `int_kind()` liefert die Basisart, `is_int` ist wahr,
  Hilfsfunktionen für `width`/`size`/`normalize` verwenden die Basisart,
  `display` gibt den Namen aus, die Gleichheit ist strukturell (also
  `Named(i) != Int(k)` und `Named(i) != Named(j)`). `Secret(Named(i))` ist
  erlaubt. Port: `TY_NAMED` mit `rec` = Index in eine Tabelle `nm_*`
  (`nm_add`, `nm_name`, `nm_kind`), und `ty_int_kind` schaut hindurch.
- Namen benannter Typen teilen sich den Typ-Namensraum („type 'X' is already
  defined“), werden vor Records und Unions gesammelt und dürfen überall
  stehen, wo ein Ganzzahltyp stehen darf: Felder, Statics (Initialisierer wie
  bei der Basisart), Parameter, Ergebnisse, Konstanten, Array-Längen (eine
  Konstante eines benannten Typs ist weiterhin eine Ganzzahlkonstante),
  Payloads, `secret`.

## Checker-Regeln (Texte wörtlich)

- Kompatibilität: `compatible(want, got)` ist für benannte Typen exakt; ein
  einfacher Ganzzahlwert der Basisart wird für einen benannten Typ nicht
  akzeptiert und umgekehrt („expected BlobIndex, found u64“ und die
  Umkehrung). Literale nehmen den erwarteten Typ an, wenn er ein benannter
  Typ ist (`fits_literal` mit der Basisart, die Meldung nennt die Basisart
  wie bisher). Binäre Operatoren verlangen wie zuvor, dass beide Operanden
  denselben Typ haben, ein benannter Typ mischt sich also nur mit sich selbst
  und mit Literalen; das Ergebnis behält den benannten Typ; Vergleiche
  ergeben `bool`.
- `as` wandelt zwischen einem benannten Typ und jedem Ganzzahltyp (in beide
  Richtungen), mit der üblichen Normalisierung der Basisart; `trust`
  ebenso. Das Falten über benannte Werte behält den benannten Typ.
- Indizierung: Ein Index eines benannten Typs ist eine Ganzzahl und wird
  akzeptiert. Shifts: Der Betrag darf wie bisher jeder Ganzzahltyp sein.
- `secret`: Ein `secret BlobIndex` verhält sich für die Secret-Regeln wie ein
  `secret u64` und für die Kompatibilität wie ein `BlobIndex`.
- Mehrfach-Fall-Arme: Jeder aufgeführte Fall muss existieren und darf im
  gesamten `match` nur einmal vorkommen (die bestehenden Texte); eine
  Bindung an einem Mehrfach-Fall-Arm weist der Parser ab; die Vollständigkeit
  zählt jeden aufgeführten Fall.
- Is-Bindung: `u is Case(x)` ist nur als gesamte Bedingung von `if` oder
  `elif` erlaubt („a binding on is is only allowed as the condition of if or
  elif“, gemeldet in der Zeile des `is`, für jede andere Position: `while`,
  verschachtelt in `and`/`not`, eine `=`-Bindung, ein Argument); der Fall muss
  einen Payload haben („case 'Empty' has no payload to bind“); `x` ist eine
  unveränderliche Lokale vom Payload-Typ, deklariert in einem Gültigkeitsbereich,
  der nur den Block des Arms umfasst (Slot am `IsBind`-Knoten vermerkt: im Seed
  `is_slots`, mit der Ausdrucks-Id als Schlüssel, im Port `ref`).

## Code-Generator (beide Compiler)

- Benannte Typen: unsichtbar; jedes `match` auf einen Typ verwendet die
  Basisart (`plain()`/`ty_plain` wird erweitert, sodass es neben `secret` auch
  den Namen abstreift: `plain()` so definieren, dass es für `Named` den
  Basisganzzahltyp liefert, und `Secret(Named(k))` → Basisart). Das Image
  eines Programms ändert sich durch benannte Typen nicht.
- Mehrfach-Fall-Arm mit den Fällen `A, B, ...` (zwei oder mehr): `mov rax,
  [rbp-S]`; für jeden Fall in Arm-Reihenfolge: `cmp qword [rax], imm32 tag`;
  `je body`; nach dem letzten: `jmp next`; `body:`; die Anweisungen des
  Arms; `jmp end`; `next:`. (Ein Arm mit einem Fall behält exakt die
  Sequenz von M9, sodass sich bestehende Bytes nicht ändern.) `je`/`jmp`
  verwenden wie jeder andere Sprung die 32-Bit-Formen.
- Is-Bindung als Bedingung von `if`/`elif`: Adresse des Subjekts in `rax`
  (Place → `gen_addr`, Zeiger → `gen_expr`); `cmp qword [rax], imm32 tag`;
  `jne next`; `mov rax, [rax+8]`; `mov [rbp-B], rax`; der Rumpf; `jmp end`;
  `next:` – das `test eax, eax; je next` einer einfachen Bedingung wird für
  die Bindungsform nicht ausgegeben.

## Tests

- Seed: Parser-Tests für die drei Formen und die Parse-Fehler; Sema-Tests für
  jede Regel (benannte Typen getrennt gehalten, Literale, die sich anpassen,
  `as` in beide Richtungen, `secret` über benannten Typen, die Fehler der
  Bindungsposition, die Mehrfach-Fall-Regeln); Host-Tests, die Programme mit
  benannten Typen ausführen (rechnen, vergleichen, umwandeln), deren Blob mit
  dem des Programms identisch ist, in dem die Namen durch die Basisart ersetzt
  sind, ein `match` mit Mehrfach-Fall-Armen und `if u is Case(x)` in `if` und
  `elif`; `cargo test` und der Kernel-Build.
- Port: `front_test.tmxl`, `check_test.tmxl`, `gen_test.tmxl` (Bytes vom Seed),
  Ausführungstests, die Differenzprüfung über den Kernel und alle Tests.
- Handbuch: `lexical.md` (Schlüsselwort), `grammar.md`, `types.md` (benannte
  Typen), `declarations.md` (`type`), `statements.md` (Mehrfach-Fall-Arme, die
  is-Bindung in `if`), `expressions.md` (`is` mit Bindung, `as` mit benannten
  Typen), `checker.md` (Regeln und Texte), `codegen.md` (Sequenzen); die
  deutschen Seiten folgen.

## Aufrufstellen (nachdem beide Compiler die Formen akzeptieren)

- Der in TamXL geschriebene Compiler: `type BlobIndex = u64`, `type
  ProcIndex = u64`, `type StaticIndex = u64`, `type TypeId = u64`, `type
  NodeId = u64` und `type NameId = u64` in den Modulen, denen sie gehören,
  wobei die Zugriffsprozeduren, die Tabellen und die Union-Payloads aus M9 sie
  verwenden; jede Meldung, die der Checker bei der Umstellung auslöst, wird
  protokolliert (Datei, Zeile, Text, ob es eine echte Verwechslung war oder
  eine Umwandlung, die `as` brauchte), wie in M8.
- Mehrfach-Fall-Arme dort, wo M9 leere Arme hinterließ (`Idle`, `Done`,
  `Failed` in `scp_feed`; `Zero` in `gen_layout_data`), und die is-Bindung
  dort, wo M9 einen Wächter `match`/`else return` benutzte (`scp_pump`).
- Kurslektion 14: `secret` und Indextypen, mit Beispielen und drei Übungen;
  der Kursindex und der Anhang des Handbuchs folgen.

## Umstellungsprotokoll

Der in TamXL geschriebene Compiler wurde umgestellt, nachdem beide Compiler
die drei Formen akzeptierten. Vorgehen wie in M8: Für jeden Typ ihn
deklarieren, den Tabellen, den Zugriffsprozeduren und den Union-Payloads aus
M9 den Typ geben (der erste Versuch), den Checker über jede Wurzel laufen
lassen (`gen.tmxl`, `build.tmxl`, `run.tmxl`, jeden Test unter
`kernel/tamxl/tests/`, `scp_test.tmxl`, `shell_test.tmxl`, `kernel/main.tmxl`), die
Meldung notieren, beheben, erneut laufen lassen. Der erste Fehler beendet eine
Übersetzung, daher kamen die Meldungen nacheinander. Reihenfolge: `BlobIndex`,
`ProcIndex`, `StaticIndex`, `TypeId`, dann `NodeId` und `NameId` auf einer
Arbeitskopie des Baums. Zeilennummern sind die der Datei zum Zeitpunkt der
Meldung. Zähler (`ck_blob_used`, `ty_used`, ...) und Schleifenvariablen bleiben
`u64`; ein aus ihnen berechneter Index trägt `as`.

### Wie weit jeder Typ ging

- `BlobIndex` (`check.tmxl`): der `Str`-Payload von `CkConstVal`, der
  `Blob`-Payload von `StaticInit`, `ck_set_blob`, `blob_ptr` und `blob_len`.
  `blob_count` bleibt eine `u64`-Anzahl. `gen.tmxl` verwendet den Typ dort, wo es
  die Tabelle liest (`gen_finish`), und beim `Blob`-Payload
  (`gen_layout_data`). Auch `gen_blob_of` zu typisieren, wurde versucht und
  zurückgenommen (Tabelle unten): Es liest den Blob-Index aus dem `cval` des
  Knotens und gibt ihn an den Fixup-Index weiter, beide `u64`, sodass der Typ
  dort nichts zu bewachen hatte.
- `ProcIndex` (`check.tmxl`): der `Proc`-Payload und jede `proc_*`-
  Zugriffsprozedur; in `gen.tmxl` `gen_proc`, `gen_asm_proc`, `gen_code_proc`,
  `gen_emit_stub`, `gen_emit_call` und das Static `g_cur`. `check_entry`
  behält `-> u64`: Es gibt den Index plus eins zurück, mit 0 für keinen, und
  diesen Wert als `ProcIndex` zu typisieren, würde genau den Off-by-one
  verbergen, den der Typ fangen soll; seine Dekoder in `gen.tmxl` und im Test
  schreiben `(entry - 1) as ProcIndex`. Innerhalb von `check.tmxl` werden die
  rohen Tabellen (`ck_procs[i]`) mit einfachem `u64` indiziert: Der Eigentümer
  einer Tabelle wird von ihrem Indextyp nicht eingeschränkt, nur ihre Clients.
- `StaticIndex` (`check.tmxl`): jede `static_*`-Zugriffsprozedur.
- `TypeId` (`types.tmxl`): die elf Konstanten `TY_ID_*`, `ty_intern` und jeder
  `ty_*`-Konstruktor und -Zugriff, `tylist_cons` und `tylist_ty`, `fld_ty`,
  `rec_add_field`, `un_case_ty`, `un_set_case` und `diag_type`; die
  Zugriffsprozeduren `static_ty`, `proc_sig`, `proc_param_ty` und
  `proc_local_ty` in `check.tmxl`; dann jede Prozedur in `check.tmxl` und `gen.tmxl`,
  die einen Typ nimmt oder zurückgibt (`ck_check_expr`, `ck_check_value`, alle
  `ck_expr_*`, `ck_compatible`, `gen_load`, `gen_store`, ...), das Static
  `ck_ret` und die Test-Helfer. Die Umstellung ist vollständig: Keine Typ-Id
  wird mehr in einem `u64` gehalten. Die Ablage bleibt, wie sie war – die
  `u32`-Felder von `AstNode`, `TypeRec`, `StaticOut`, `ProcOut`, `LocalOut` und
  der Listen- und Hash-Zellen –, sodass sich kein Record-Layout ändert; ihre
  Lesezugriffe sagen `as TypeId` statt `as u64`. Typlisten-Zellen und Record-,
  Union- und Namenstyp-Indizes bleiben `u64`.
- `NodeId` und `NameId`: gemessen, nicht übernommen (siehe unten).
- Die Shell: Keine der Zugriffsprozeduren, die `shell.tmxl` aufruft, änderte
  den Typ (`proc_count`, `static_count`, `ast_list_len`, `ast_total`, die
  Zähler `check_*` und die Größen `gen_*`), sie braucht also keinen Wrapper.

### Meldungen zu BlobIndex

| # | Ort | Meldung | Art | Lösung |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:1530` | `expected u64, found BlobIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | das Fixup-Indexfeld ist über die Symbolart polymorph (Blob als u64) |
| 2 | `gen.tmxl:1603` | `expected BlobIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über blob_count() zum Indizieren (i as BlobIndex) |
| 3 | `gen.tmxl:1605` | `expected BlobIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler (dieselbe Schleife) |
| 4 | `check.tmxl:201` | `expected u64, found BlobIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | im cval des Knotens gespeichert, einem u64, das gefaltete Konstanten und Blob-Indizes gemeinsam nutzen |
| 5 | `check.tmxl:618` | `expected BlobIndex, found u64` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | aus dem u64-cval in den Str-Payload zurückgelesen |
| 6 | `check.tmxl:895` | `expected BlobIndex, found u64` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | aus dem u64-cval in den Blob-Payload zurückgelesen |
| 7 | `check.tmxl:1867` | `expected BlobIndex, found u64` | `as`: aus einem Zähler berechneter Index | aus dem Zähler ck_blob_used berechneter Index |
| 8 | `check.tmxl:1899` | `expected BlobIndex, found u64` | `as`: aus einem Zähler berechneter Index | aus dem Zähler ck_blob_used berechneter Index (embed) |
| 9 | `check.tmxl:2798` | `expected u64, found BlobIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | static_init_ref gibt den Bytes-, Blob- oder Proc-Payload als ein u64 zurück (absichtliches Löschen, nur von den Tests benutzt) |
| 10 | `tests/check_test.tmxl:198` | `expected BlobIndex, found u64` | Signatur nachgezogen | Test-Helfer t_blob_is nimmt eine BlobIndex |
| 11 | `tests/check_test.tmxl:198` | `cannot compare BlobIndex with u64` | `as`: Index mit einer Anzahl verglichen | `i as u64 < blob_count()` |

Das zurückgenommene Folgeexperiment (`gen_blob_of -> BlobIndex`):

| # | Ort | Meldung | Art | Lösung |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:1050` | `expected BlobIndex, found u64` | `as`: gemeinsamer Sentinel | GEN_NONE ist ein Sentinel, den Labels, Unions, Stubs und Blobs gemeinsam nutzen |
| 2 | `gen.tmxl:1052` | `expected BlobIndex, found u64` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | aus dem u64-cval zurückgelesen |
| 3 | `gen.tmxl:1069` | `cannot compare BlobIndex with u64` | `as`: gemeinsamer Sentinel | wieder der gemeinsame Sentinel |
| 4 | `gen.tmxl:1070` | `expected u64, found BlobIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | das Fixup-Indexfeld ist über die Symbolart polymorph |

Alle vier Casts gingen mit der Signatur: Der Wert kommt aus dem `u64`-`cval`
und geht in den `u64`-Fixup-Index, ohne eine typisierte Zugriffsprozedur zu
treffen.

### Meldungen zu ProcIndex

| # | Ort | Meldung | Art | Lösung |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:364` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über proc_count() (gen_symbol_by_name) |
| 2 | `gen.tmxl:387` | `expected ProcIndex, found u64` | Signatur nachgezogen | gen_proc nimmt eine ProcIndex |
| 3 | `gen.tmxl:386` | `expected u64, found ProcIndex` | Signatur nachgezogen | das Static g_cur (aktuelle Prozedur) wird zu einer ProcIndex |
| 4 | `gen.tmxl:390` | `expected u64, found ProcIndex` | Signatur nachgezogen | gen_emit_stub nimmt eine ProcIndex |
| 5 | `gen.tmxl:394` | `expected u64, found ProcIndex` | Signatur nachgezogen | gen_asm_proc nimmt eine ProcIndex |
| 6 | `gen.tmxl:396` | `expected u64, found ProcIndex` | Signatur nachgezogen | gen_code_proc nimmt eine ProcIndex |
| 7 | `gen.tmxl:487` | `expected u64, found ProcIndex` | Signatur nachgezogen | gen_emit_call nimmt eine ProcIndex |
| 8 | `gen.tmxl:235` | `expected u64, found ProcIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | das Fixup-Indexfeld ist über die Symbolart polymorph |
| 9 | `gen.tmxl:333` | `expected ProcIndex, found u64` | `as`: Index plus eins dekodiert | check_entry() gibt Index + 1 zurück (0 = keiner), die Dekodierung ist die Umwandlungsstelle |
| 10 | `gen.tmxl:348` | `expected ProcIndex, found u64` | `as`: Index plus eins dekodiert | dieselbe Dekodierung im Host-Einstiegs-Stub |
| 11 | `gen.tmxl:1258` | `expected ProcIndex, found u64` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | aus dem ref des Knotens dekodiert (kind << 28 \| index), polymorph über die ref-Art |
| 12 | `gen.tmxl:1533` | `expected u64, found ProcIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | das Fixup-Indexfeld ist über die Symbolart polymorph (Proc-Payload) |
| 13 | `gen.tmxl:1537` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über proc_count() (Handler-Tabelle) |
| 14 | `gen.tmxl:1595` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über proc_count() (Symbole) |
| 15 | `gen.tmxl:1597` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | derselbe Schleifenzähler (Stub-Symbol) |
| 16 | `gen.tmxl:1671` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über proc_count() (gen_program) |
| 17 | `check.tmxl:907` | `expected ProcIndex, found u64` | `as`: Index plus eins dekodiert | aus CkName.proc_idx dekodiert, einem u32 mit Index + 1 |
| 18 | `check.tmxl:2801` | `expected u64, found ProcIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | static_init_ref löscht die Payload-Art (Proc) |
| 19 | `tests/check_test.tmxl:100` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | Test-Schleifenzähler über proc_count() |
| 20 | `tests/check_test.tmxl:141` | `expected ProcIndex, found u64` | Signatur nachgezogen | Test-Helfer t_proc gibt eine ProcIndex zurück |
| 21 | `tests/check_test.tmxl:100` | `expected ProcIndex, found u64` | `as`: aus einem Zähler berechneter Index | als Index zurückgegebener Test-Schleifenzähler |
| 22 | `tests/check_test.tmxl:102` | `expected ProcIndex, found u64` | `as`: gemeinsamer Sentinel | der Test-Sentinel T_NONE wird von Prozeduren, Statics und Records gemeinsam genutzt |
| 23 | `tests/check_test.tmxl:140` | `cannot compare ProcIndex with u64` | `as`: gemeinsamer Sentinel | gemeinsamer Sentinel verglichen |
| 24 | `tests/check_test.tmxl:202` | `expected ProcIndex, found u64` | Signatur nachgezogen | Test-Helfer t_local_is nimmt eine ProcIndex |
| 25 | `tests/check_test.tmxl:231` | `expected ProcIndex, found u64` | Signatur nachgezogen | Test-Helfer t_hidden_is nimmt eine ProcIndex |
| 26 | `tests/check_test.tmxl:306` | `expected ProcIndex, found u64` | `as`: Index plus eins dekodiert | Test dekodiert check_entry() (Index + 1) |
| 27 | `tests/check_test.tmxl:588` | `expected u64, found ProcIndex` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | Test vergleicht mit einem ref-Index, polymorph über die ref-Art |
| 28 | `tests/check_test.tmxl:1225` | `expected ProcIndex, found u64` | Signatur nachgezogen | Test-Helfer t_hidden_count nimmt eine ProcIndex |
| 29 | `tests/check_test.tmxl:1643` | `expected ProcIndex, found u64` | Signatur nachgezogen | Test-Helfer t_all_locals nimmt eine ProcIndex |

### Meldungen zu StaticIndex

| # | Ort | Meldung | Art | Lösung |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:369` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über static_count() (gen_symbol_by_name) |
| 2 | `gen.tmxl:802` | `expected StaticIndex, found u64` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | aus dem ref des Knotens dekodiert, polymorph über die ref-Art |
| 3 | `gen.tmxl:1084` | `expected StaticIndex, found u64` | `as`: Typ durch ein gemeinsames `u64`-Feld oder einen gemeinsamen Parameter gelöscht | ri = ref_index(r) bedient Lokale, Parameter, Statics und Prozeduren |
| 4 | `gen.tmxl:1519` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über static_count() (gen_layout_data) |
| 5 | `gen.tmxl:1528` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | derselbe Schleifenzähler |
| 6 | `gen.tmxl:1614` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | Schleifenzähler über static_count() (gen_finish) |
| 7 | `gen.tmxl:1617` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | derselbe Schleifenzähler |
| 8 | `gen.tmxl:1619` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | derselbe Schleifenzähler |
| 9 | `tests/check_test.tmxl:107` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | Test-Schleifenzähler über static_count() |
| 10 | `tests/check_test.tmxl:192` | `expected StaticIndex, found u64` | Signatur nachgezogen | Test-Helfer t_init_is nimmt eine StaticIndex |
| 11 | `tests/check_test.tmxl:192` | `cannot compare StaticIndex with u64` | `as`: gemeinsamer Sentinel | gemeinsamer Test-Sentinel T_NONE verglichen |
| 12 | `tests/check_test.tmxl:807` | `expected StaticIndex, found u64` | Signatur nachgezogen | Test-Helfer t_static gibt eine StaticIndex zurück |
| 13 | `tests/check_test.tmxl:107` | `expected StaticIndex, found u64` | `as`: aus einem Zähler berechneter Index | als Index zurückgegebener Test-Schleifenzähler |
| 14 | `tests/check_test.tmxl:109` | `expected StaticIndex, found u64` | `as`: gemeinsamer Sentinel | gemeinsamer Test-Sentinel |

### Meldungen zu TypeId

| # | Ort | Meldung | Art | Lösung |
| --- | --- | --- | --- | --- |
| 1 | `gen.tmxl:306` | `expected TypeId, found u64` | Signatur nachgezogen | gen_normalize(ty: TypeId) |
| 2 | `gen.tmxl:441` | `expected TypeId, found u64` | Signatur nachgezogen | check.tmxl-Zugriffsprozedur proc_local_ty -> TypeId |
| 3 | `gen.tmxl:510` | `expected u64, found TypeId` | Signatur nachgezogen | gen_local_ty -> TypeId |
| 4 | `gen.tmxl:541` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 5 | `gen.tmxl:547` | `expected TypeId, found u64` | Signatur nachgezogen | gen_storage_type -> TypeId |
| 6 | `gen.tmxl:554` | `expected u64, found TypeId` | Signatur nachgezogen | gen_store(space, ty: TypeId) |
| 7 | `gen.tmxl:713` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 8 | `gen.tmxl:736` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `st` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 9 | `gen.tmxl:802` | `expected TypeId, found u64` | Signatur nachgezogen | check.tmxl-Zugriffsprozedur static_ty -> TypeId |
| 10 | `gen.tmxl:804` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `own` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 11 | `gen.tmxl:808` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 12 | `gen.tmxl:830` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 13 | `gen.tmxl:838` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `pt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 14 | `gen.tmxl:851` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 15 | `gen.tmxl:858` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 16 | `gen.tmxl:865` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `pt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 17 | `gen.tmxl:873` | `expected TypeId, found u64` | Signatur nachgezogen | gen_int_kind(ty: TypeId) |
| 18 | `gen.tmxl:881` | `expected TypeId, found u64` | Signatur nachgezogen | gen_load(space, ty: TypeId) |
| 19 | `gen.tmxl:894` | `expected u64, found TypeId` | Signatur nachgezogen | gen_load_mem(base, disp, ty: TypeId) |
| 20 | `gen.tmxl:980` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 21 | `gen.tmxl:1011` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 22 | `gen.tmxl:1116` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `ty` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 23 | `gen.tmxl:1177` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `lt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 24 | `gen.tmxl:1219` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 25 | `check.tmxl:252` | `expected u64, found TypeId` | Signatur nachgezogen | Static ck_ret (Ergebnistyp der aktuellen Prozedur) : TypeId |
| 26 | `check.tmxl:478` | `expected TypeId, found u64` | Signatur nachgezogen | ck_resolve_type -> TypeId (nimmt einen Typknoten, gibt eine Typ-ID zurück) |
| 27 | `check.tmxl:620` | `expected u64, found TypeId` | Signatur nachgezogen | ck_check_value(e, expected: TypeId) -> TypeId |
| 28 | `check.tmxl:627` | `expected u64, found TypeId` | Signatur nachgezogen | ck_require_compatible(want: TypeId, got: TypeId, line) |
| 29 | `check.tmxl:688` | `expected u64, found TypeId` | Signatur nachgezogen | ck_size_of(ty: TypeId, line) |
| 30 | `check.tmxl:733` | `expected TypeId, found u64` | `as`: Ganzzahlart als Typ-ID benutzt | eine als ihre Typ-ID zurückgegebene Ganzzahlart; die vordefinierten Ganzzahltypen teilen ihre Nummern mit den Arten |
| 31 | `check.tmxl:849` | `expected u64, found TypeId` | Signatur nachgezogen | ck_static_init(i, s, ty: TypeId) |
| 32 | `check.tmxl:861` | `expected u64, found TypeId` | Signatur nachgezogen | ck_add_builtin_static(name, ty: TypeId, size) |
| 33 | `check.tmxl:888` | `expected u64, found TypeId` | Signatur nachgezogen | ck_init_array(i, line, ty: TypeId, e) |
| 34 | `check.tmxl:1040` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 35 | `check.tmxl:1069` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `p0` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 36 | `check.tmxl:1107` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `sig` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 37 | `check.tmxl:1227` | `expected u64, found TypeId` | Signatur nachgezogen | lokale Annotation var declared: TypeId |
| 38 | `check.tmxl:1243` | `expected u64, found TypeId` | Signatur nachgezogen | ck_require_storable(want: TypeId, got: TypeId, line) |
| 39 | `check.tmxl:1244` | `expected u64, found TypeId` | Signatur nachgezogen | lokale Annotation var final: TypeId |
| 40 | `check.tmxl:1253` | `expected u64, found TypeId` | Signatur nachgezogen | ck_declare_local(name, ty: TypeId, mutable, line) |
| 41 | `check.tmxl:1268` | `expected TypeId, found u64` | Signatur nachgezogen | ck_check_expr(e, expected: TypeId) -> TypeId |
| 42 | `check.tmxl:1273` | `expected u64, found TypeId` | Signatur nachgezogen | ck_check_access(space, ty: TypeId, line) |
| 43 | `check.tmxl:1278` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `pt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 44 | `check.tmxl:1330` | `expected u64, found TypeId` | Signatur nachgezogen | ck_record(e, t: TypeId) -> TypeId (der Setter des ty des Knotens) |
| 45 | `check.tmxl:1603` | `expected TypeId, found u64` | Signatur nachgezogen | ck_compatible(want: TypeId, got: TypeId) |
| 46 | `check.tmxl:1663` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 47 | `check.tmxl:1672` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 48 | `check.tmxl:1679` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `pt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 49 | `check.tmxl:1697` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 50 | `check.tmxl:1713` | `expected u64, found TypeId` | Signatur nachgezogen | ck_storage_type -> TypeId |
| 51 | `check.tmxl:1691` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 52 | `check.tmxl:1717` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `bt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 53 | `check.tmxl:1723` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `pt` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 54 | `check.tmxl:1803` | `expected u64, found TypeId` | Signatur nachgezogen | ck_expr_int(e, expected: TypeId) -> TypeId |
| 55 | `check.tmxl:1808` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_str -> TypeId |
| 56 | `check.tmxl:1809` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_embed -> TypeId |
| 57 | `check.tmxl:1810` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_name -> TypeId |
| 58 | `check.tmxl:1811` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_field -> TypeId |
| 59 | `check.tmxl:1812` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_index -> TypeId |
| 60 | `check.tmxl:1813` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_deref -> TypeId |
| 61 | `check.tmxl:1814` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_addr -> TypeId |
| 62 | `check.tmxl:1815` | `expected u64, found TypeId` | Signatur nachgezogen | ck_expr_unary(e, expected: TypeId) -> TypeId |
| 63 | `check.tmxl:1817` | `expected u64, found TypeId` | Signatur nachgezogen | ck_check_binary(e, expected: TypeId) -> TypeId |
| 64 | `check.tmxl:1821` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_cast -> TypeId |
| 65 | `check.tmxl:1822` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_trust -> TypeId |
| 66 | `check.tmxl:1826` | `expected TypeId, found u64` | Signatur nachgezogen | ck_check_call -> TypeId |
| 67 | `check.tmxl:1828` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_sizeof -> TypeId |
| 68 | `check.tmxl:1829` | `expected TypeId, found u64` | Signatur nachgezogen | ck_expr_is -> TypeId |
| 69 | `check.tmxl:1913` | `expected TypeId, found u64` | Signatur nachgezogen | ck_local_ty -> TypeId |
| 70 | `check.tmxl:324` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 71 | `check.tmxl:1918` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 72 | `check.tmxl:1930` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 73 | `check.tmxl:1943` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 74 | `check.tmxl:1949` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 75 | `check.tmxl:2213` | `expected u64, found TypeId` | Signatur nachgezogen | lokale Annotation var hint: TypeId |
| 76 | `check.tmxl:2352` | `expected u64, found TypeId` | Signatur nachgezogen | ck_binary_logical -> TypeId |
| 77 | `check.tmxl:2357` | `expected TypeId, found u64` | Signatur nachgezogen | ck_comparable(op, lt: TypeId, rt: TypeId) |
| 78 | `check.tmxl:2387` | `expected u64, found TypeId` | Signatur nachgezogen | lokale Annotation var hint: TypeId (binary) |
| 79 | `check.tmxl:2392` | `expected u64, found TypeId` | Signatur nachgezogen | lokale Annotation var lt: TypeId |
| 80 | `check.tmxl:2394` | `expected u64, found TypeId` | Signatur nachgezogen | lokale Annotation var rt: TypeId |
| 81 | `check.tmxl:2444` | `expected u64, found TypeId` | Signatur nachgezogen | ck_fold_binary(e, op, lt: TypeId, a, b, line) |
| 82 | `check.tmxl:2566` | `expected u64, found TypeId` | Signatur nachgezogen | ck_intrinsic_ret -> TypeId |
| 83 | `check.tmxl:2587` | `expected u64, found TypeId` | Signatur nachgezogen | ck_check_intrinsic -> TypeId |
| 84 | `check.tmxl:2621` | `expected TypeId, found u64` | Signatur nachgezogen | lokale Annotation var sig: TypeId (call) |
| 85 | `check.tmxl:2620` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 86 | `check.tmxl:2682` | `expected u64, found TypeId` | Signatur nachgezogen | ck_frame_to_mem(want: TypeId, got: TypeId) |
| 87 | `check.tmxl:2684` | `expected u64, found TypeId` | Signatur nachgezogen | ck_secret_to_plain(want: TypeId, got: TypeId) |
| 88 | `check.tmxl:2755` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `sig` bindet ein u32-Feld: sein `as u64` wurde zu `as TypeId` |
| 89 | `check.tmxl:2775` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 90 | `check.tmxl:2850` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 91 | `types.tmxl:141` | `expected u64, found TypeId` | `as`: ID gehasht | `ty_mix(h, x as u64)` |
| 92 | `types.tmxl:144` | `expected u64, found TypeId` | `as`: ID gehasht | `ty_mix(h, x as u64)` |
| 93 | `types.tmxl:167` | `expected TypeId, found u64` | `as`: aus einem Zähler berechneter Index | eine neue, aus dem Zähler ty_used berechnete ID |
| 94 | `types.tmxl:170` | `cannot compare u64 with TypeId` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 95 | `types.tmxl:170` | `cannot compare u64 with TypeId` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 96 | `types.tmxl:171` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | `id = ty_hash[slot] as TypeId` (die Hash-Tabelle hält IDs als u32) |
| 97 | `types.tmxl:234` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 98 | `types.tmxl:254` | `expected u64, found TypeId` | `as`: ID gehasht | `ty_mix(h, x as u64)` |
| 99 | `types.tmxl:273` | `cannot compare u64 with TypeId` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 100 | `types.tmxl:281` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 101 | `types.tmxl:311` | `expected TypeId, found u64` | `as`: Ganzzahlart als Typ-ID benutzt | ty_plain gibt die Basis-Ganzzahlart eines benannten Typs als dessen Typ-ID zurück |
| 102 | `types.tmxl:321` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 103 | `types.tmxl:341` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 104 | `types.tmxl:442` | `expected TypeId, found u64` | `as`: Ganzzahlart als Typ-ID benutzt | ty_view macht aus der Ganzzahlart in Host-Reihenfolge ihre Typ-ID (das `as` steht in Zeile 440) |
| 105 | `types.tmxl:647` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 106 | `types.tmxl:730` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Tabelleneintrags wurde zu `as TypeId` |
| 107 | `tests/check_test.tmxl:202` | `cannot compare TypeId with u64` | Signatur nachgezogen | Test-Helfer t_local_is(..., ty: TypeId, ...) |
| 108 | `tests/check_test.tmxl:309` | `cannot compare u64 with TypeId` | Signatur nachgezogen | Test-Helfer t_ty -> TypeId |
| 109 | `tests/check_test.tmxl:167` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 110 | `tests/check_test.tmxl:424` | `expected TypeId, found u64` | Signatur nachgezogen | check.tmxl-Zugriffsprozedur proc_sig -> TypeId |
| 111 | `check.tmxl:2826` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Felds wurde zu `as TypeId` |
| 112 | `tests/check_test.tmxl:568` | `cannot compare u64 with TypeId` | Signatur nachgezogen | check.tmxl-Zugriffsprozedur proc_param_ty -> TypeId |
| 113 | `check.tmxl:2838` | `expected TypeId, found u64` | `as` umgelenkt (kein neuer Cast) | das vorhandene `as u64` des u32-Tabelleneintrags wurde zu `as TypeId` |
| 114 | `tests/check_test.tmxl:1644` | `cannot compare TypeId with u64` | Signatur nachgezogen | Test-Helfer t_all_locals(p, ty: TypeId) |

### NodeId und NameId, auf einer Arbeitskopie gemessen

Beide wurden mit derselben Schleife auf einer Kopie des umgestellten Baums
versucht, die mechanischen Korrekturen von einem Skript angewendet; keiner
von beiden liegt im Repository.

- `NodeId` (`ast.tmxl`: `AstList.head` und `tail`, `ast_new`, `ast_node`,
  `ast_kind`, `ast_next`, `ast_list_append`, `ast_list_len`): Allein die
  Compiler-Module (`check.tmxl` 154, `parser.tmxl` 112, `gen.tmxl` 61, `types.tmxl` 2,
  `ast.tmxl` 2) lösten vor der ersten Testdatei 331 Meldungen aus: 125 umgelenkte
  `as u64` an Feldzugriffen, 90 Parameter und 37 Ergebnisse, die folgten, 13
  lokale Annotationen, 64 `as u64`, wo ein Knoten in die Operanden `a`, `b` und
  `c` von `ps_node` geht, die für manche Arten einen Knoten und für andere
  einen Space, einen Operator oder einen Kontext halten, eine als Ziffern
  formatierte Id (`ck_match_name`) und eine aus dem Zähler berechnete Id. Die
  Tests hatten mindestens 53 hinzugefügt, als der Lauf abgebrochen wurde;
  `front_test.tmxl` liest Operanden über `op_a` ... `op_e`, die Knoten und Zahlen
  gleichermaßen zurückgeben. Keine Meldung war eine echte Verwechslung.
- `NameId` (`strings.tmxl`: `name_find`, `name_intern`, `name_ptr`, `name_len`,
  `name_ref`, `name_is`): nach 106 Meldungen abgebrochen, in `check.tmxl` (80),
  `gen.tmxl` (13), `types.tmxl` (8), `strings.tmxl` (3) und `asm.tmxl` (2): 49 `as
  NameId` auf `val` und `cval` des Knotens, `u64`-Feldern, die Namen,
  Literalwerte, String-Refs, gefaltete Konstanten und Blob-Indizes gemeinsam
  nutzen, 31 Parameter und 9 Ergebnisse, die folgten, 14 umgelenkte
  Lesezugriffe, eine lokale Annotation und eine Id aus dem Zähler. Noch
  ausstehend waren die eigenen Token-Werte des Assemblers (42 Namensaufrufe in
  `asm.tmxl`), der Lexer, der Parser und 95 Namensaufrufe in den Tests. Keine
  Meldung war eine echte Verwechslung.

Eine Version dieser beiden, die nur die Grenzen betrifft, übersetzt nicht: Die
Knoten- und Namenszugriffe werden von fast jeder Prozedur des Parsers, des
Checkers und des Code-Generators aufgerufen, ihre Typen erreichen also alle,
und die gemeinsamen Knotenfelder löschen den Typ bei jedem Lesezugriff wieder.
Beide bleiben `u64`.

### Zahlen

| Typ | Meldungen | Echte Verwechslungen | Neue `as` | `as` umgelenkt | Signaturen, die folgten |
| --- | --- | --- | --- | --- | --- |
| `BlobIndex` | 11 | 0 | 10 | 0 | 1 |
| `ProcIndex` | 29 | 0 | 18 | 0 | 11 |
| `StaticIndex` | 14 | 0 | 12 | 0 | 2 |
| `TypeId` | 114 | 0 | 7 | 48 | 59 |
| übernommen insgesamt | 168 | 0 | 47 | 48 | 73 |
| `gen_blob_of` (zurückgenommen) | 4 | 0 | 4 | 0 | – |
| `NodeId` (Compiler-Module, nicht übernommen) | 331 | 0 | 66 | 125 | 140 |
| `NameId` (abgebrochen, letzte Meldung offen) | 106 | 0 | 50 | 14 | 41 |

Die 95 Casts der übernommenen Typen nach Ursache:

- 48 Umlenkungen: Ein `u32`-Ablagefeld wurde bereits mit `as u64` erweitert und
  sagt nun `as TypeId`; kein neuer Cast.
- 20 aus einem Zähler berechnete Indizes: die Schleifen über `proc_count()`,
  `static_count()` und `blob_count()` in `gen.tmxl` und den Test-Helfern (bis zu
  drei je Schleifenrumpf in `gen_finish`), `ck_blob_used - 1` und `ty_used`.
- 12 Typen, die ein gemeinsames `u64`-Feld oder ein gemeinsamer Parameter
  gelöscht hat: der Fixup-Index von `gen_add_fixup` und `gen_lea_rip` (ein Feld
  für Prozeduren, Stubs, Statics und Blobs), das `ref` des Knotens (`kind << 28
  | index`) und `cval` (gefaltete Konstante oder Blob-Index) sowie
  `static_init_ref`, das den `Bytes`-, `Blob`- oder `Proc`-Payload für die Tests
  als ein `u64` zurückgibt.
- 4 dekodierte Kodierungen Index plus eins: `check_entry` und
  `CkName.proc_idx`.
- 4 Verwendungen des Test-Sentinels `T_NONE`, das Prozeduren, Statics und
  Records gemeinsam nutzen.
- 3 als Typ-Ids benutzte Ganzzahlarten: Die vordefinierten Ganzzahltypen teilen
  ihre Nummern mit den Arten, und `ck_resolve_type`, `ty_plain` und `ty_view`
  verlassen sich darauf; der Kniff ist jetzt dort markiert, wo er benutzt wird.
- 3 gehashte Ids (`ty_mix(h, id as u64)`).
- 1 mit einer Anzahl verglichener Index (`i as u64 < blob_count()`).

### Lesbarkeit

- `TypeId` liest sich besser. Eine Checker-Prozedur zeigt jetzt, welche ihrer
  Zahlen ein Knoten und welche ein Typ ist (`ck_check_value(e: u64, expected:
  TypeId) -> TypeId`, `ck_resolve_type(t: u64, line: u64) -> TypeId`), die
  Casts sind fast alle Umlenkungen von Erweiterungen, die vorher schon da
  waren, und die drei Stellen, die eine Ganzzahlart in eine Typ-Id verwandeln,
  sind sichtbar.
- Die kleinen Tabellen gewinnen im Code, der sie benutzt, wenig: Die Schleifen
  von `gen.tmxl` tragen bei jedem Zugriffsaufruf `i as ProcIndex` oder `i as
  StaticIndex`. Wo ein `as` an einem Fixup, einem Ref oder `cval` steht,
  markiert es eine Stelle, an der die Art kodiert oder dekodiert wird, und dort
  sollte ein Leser hinsehen.
- `scp_feed`: Die drei leeren Arme `case Idle then`, `case Done then` und
  `case Failed then` wurden unter demselben Kommentar zu `case Idle, Done,
  Failed then` – ein Arm, eine Zeile.
- `scp_pump`: Der fünfzeilige Wächter (`var size: u64 = 0`, `match`, `case
  SourceData(total) then size <- total`, `else return`, `end`) wurde zu `if
  s.state is SourceData(size) then`; der Payload hat seinen Namen ohne
  veränderliche Kopie, um den Preis einer weiteren Einrückungsebene für den
  Rest der Prozedur.
- `gen_layout_data`: `Zero` ist der einzige leere Arm und teilt sich keinen
  Rumpf mit einem anderen Fall, er bleibt also, wie er ist.

### Verifikation

- Das Image, das nach den vier Typumstellungen und vor den Match-Formen gebaut
  wurde, ist byteidentisch mit dem zuvor gebauten (`kernel: 1312 procedures,
  486 statics, text 451631 bytes, blob 493024 bytes, bss 54759040 bytes, 70
  trust casts` beide Male): Die Namen erzeugen keinen Code.
- Mit den Match-Formen: `text 451586 bytes, blob 492976 bytes`, die
  Image-Größe unverändert (963 Kernel-Sektoren). Prozedur für Prozedur
  verglichen, Aufruf- und rip-relative Verschiebungen ignoriert, änderten sich
  nur `scp_feed` (1108 → 1095 Bytes) und `scp_pump` (670 → 638 Bytes); der Rest
  des Images unterscheidet sich nur durch die Verschiebung um 45 Bytes.
  `gen.tmxl` erzeugt denselben Code wie zuvor.
- Alle Tests geben `result: 0` aus; die Differenzprüfungen der
  Checker-Tabellen und des erzeugten Codes reproduzieren die Ausgabe des Seeds
  für `kernel/main.tmxl` und alle 40 Test-Wurzeln (jeweils 41 von 41).

### Bewertung

In diesem Code fanden eigene Indextypen keinen Fehler: 168 Meldungen für die
vier übernommenen Typen und über 400 für die zwei gemessenen, keine davon eine
echte Verwechslung. Der Compiler wurde seit M6b byteweise mit dem Seed
verglichen, Verwechslungen, die das Verhalten ändern, waren also schon
beseitigt; was die Typen hinzufügen, ist ein Wächter für künftige Änderungen,
und dieser Wächter funktioniert nur dort, wo ein Wert von einer typisierten
Zugriffsprozedur zur nächsten wandert. Er endet überall dort, wo der Wert durch
ein Feld läuft, das mehrere Arten hält – den Fixup-Index, `ref`, `cval`, `val`,
die Operanden `a` bis `e` –, und dieser Compiler leitet Knoten und Namen fast
vollständig über solche Felder.

`TypeId` hat seine Kosten verdient: 114 Meldungen, fast die Hälfte davon
umgelenkte Casts, und Signaturen, die jetzt sagen, was sie nehmen. Die drei
Tabellenindizes waren billig (54 Meldungen), bringen aber über die
Dokumentation der Zugriffsprozeduren hinaus wenig; die meisten ihrer Casts
stehen in Schleifen über Anzahlen. `NodeId` und `NameId` würden Hunderte
Änderungen ohne einen Fang kosten; sie bleiben `u64`, bis der Knoten-Record
getypte Operandenfelder statt der gemeinsamen `a` bis `e` und `val` erhält.
