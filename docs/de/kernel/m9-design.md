*Deutsche Fassung von [docs/kernel/m9-design.md](../../kernel/m9-design.md); das englische Original ist maßgeblich.*

# M9-Entwurf – getaggte Unions, match und normalisierte Loads von Lokalen

M9 fügt Seed und Port `union`, `match` und `is` hinzu (ADR 0014) und
schließt die letzte Lücke bei schmalen Lokalen: Loads schmaler Lokale
erweitern auf 64 Bit wie Loads aus dem Speicher. Seed und Port müssen für
dieselben Quellen weiterhin dasselbe Image erzeugen; alles, was den erzeugten
Code ändert, ändert sich in beiden Compilern auf dieselbe Weise, mit den hier
festgelegten Befehlssequenzen.

## Syntax

- Neue Schlüsselwörter: `union` (34), `match` (35), `case` (36), `is` (37);
  der Port nummeriert sie in `token.tmxl` und `kw_text` nach `secret`.
- Deklaration, auf oberster Ebene wie ein Record:

  ```
  union Shape
      Circle : u64
      Rect   : @Pair
      Empty
  end
  ```

  Fallnamen sind Bezeichner, innerhalb der Union eindeutig; ein Fall hat ein
  optionales `: Type`. Seed-AST: `UnionDecl { name, cases: Vec<(String,
  Option<TypeExpr>)>, line, file }` in `Program.unions`; Port: `N_UNION`
  (`val` Namens-Id, `a` erstes `N_CASE_DECL`) mit `N_CASE_DECL` (`val`
  Namens-Id, `a` Payload-Typknoten oder 0), angehängt an eine neue Liste
  `prog_unions`.
- Literal: `Name.Case(expr)` oder `Name.Case`, wobei `Name` zu einer Union
  auflöst. Der Parser erzeugt es in `parse_postfix`: Ein `Field`, dessen
  Basis ein `Name` ist, wird nur vom Checker zu einem Union-Literal (der
  Parser kann es nicht wissen), der AST bleibt also `Field(Name, case)` und
  `Call(Field(Name, case), [expr])`; der Checker erkennt einen Basisnamen,
  der eine Union bezeichnet und nicht von einer lokalen Variable, einem
  Parameter oder einem Static verdeckt wird. (Port: dasselbe, auf `N_FIELD` /
  `N_CALL`.)
- `match`:

  ```
  match shape
  case Circle(r) then
      ...
  case Rect(p) then
      ...
  case Empty then
      ...
  else
      ...
  end
  ```

  Grammatik: `match` expr NEWLINE { `case` Ident [ `(` Ident `)` ] `then`
  block } [ `else` block ] `end`; mindestens ein `case`. Seed-AST:
  `StmtKind::Match { subject: Expr, arms: Vec<MatchArm>, otherwise:
  Option<Vec<Stmt>> }` mit `MatchArm { case: String, bind: Option<String>,
  body: Vec<Stmt>, line: u32 }`; Port: `N_MATCH` (`a` Subjekt, `b` erstes
  `N_CASE`, `c` Kopf des else-Rumpfs, `flags` `FLAG_HAS_ELSE`) und `N_CASE`
  (`val` Namens-Id des Falls, `cval` Namens-Id des gebundenen Namens oder 0,
  `b` Kopf des Rumpfs, `flags` Bit 8, wenn eine Bindung geschrieben wurde).
- `is`: `expr is Case` wird auf der Cast-Ebene geparst (`parse_cast`: nach
  einem unären Operanden `as Type` oder `is Ident`, wiederholbar wie `as`);
  Seed `ExprKind::Is(Box<Expr>, String)`, Port `N_IS` (`a` Ausdruck, `val`
  Namens-Id des Falls).

## Typen und Layout

- Seed: `Type::Union(usize)`, das `Checked.unions: Vec<UnionLayout { name,
  cases: Vec<(String, Option<Type>)>, size }>` indiziert; Port: `TY_UNION`
  mit `rec` = dem Union-Index in eine `un_*`-Tabelle in `types.tmxl` (`un_add`,
  `un_count`, `un_name`, `un_case_count`, `un_case_name(i, k)`,
  `un_case_ty(i, k)` (0 für keinen), `un_size`).
- `is_value` ist für Unions false; `size` ist 8 oder 16, wie das ADR sagt;
  Payload-Typen müssen Werttypen sein („union payloads must be value types;
  use a pointer“). Union-Namen teilen sich den Typ-Namensraum mit Records und
  den eingebauten Typen („type 'x' is already defined“).
- Eine Union wird vor der Verwendung wie ein Record angelegt; sie kann sich
  nicht selbst enthalten (Payloads sind Werte, also kann das nicht
  vorkommen; eine Zyklusprüfung ist nicht nötig).

## Checker-Regeln (Texte wörtlich)

- Literal: `Name.Case` / `Name.Case(e)` mit `Name` einer Union: Der Fall muss
  existieren („union 'Shape' has no case 'Square'“); ein Payload muss genau
  dann angegeben sein, wenn der Fall einen hat („case 'Circle' takes a
  payload“ / „case 'Empty' takes no payload“); der Payload wird mit dem Typ
  des Falls als erwartetem Typ geprüft und muss kompatibel sein. Das Literal
  hat den Typ `Union(i)` und ist nur als rechte Seite von `<-` erlaubt, deren
  Ziel ein Place dieses Union-Typs ist („a union value can only be assigned
  to a place of its type“); die `Assign`-Regel, die Nicht-Werttypen
  zurückweist, macht eine Ausnahme für ein Union-Literal rechts und einen
  Union-Place links. Ein Union-Literal zu binden (`=`/`var`) ist ein Fehler
  mit demselben Text. Ein Union-Literal ist nie eine Konstante.
- `match`: Das Subjekt muss ein Place vom Union-Typ oder ein Wert vom Typ
  `@Union`/`frame@Union` sein („match needs a union or a pointer to one,
  found T“); `phys@` wird wie andere Dereferenzierungen zurückgewiesen. Der
  Fall jedes Zweigs muss existieren („union 'Shape' has no case 'Square'“),
  einmal vorkommen („case 'Circle' is matched twice“) und nur binden, wenn
  der Fall einen Payload hat („case 'Empty' has no payload to bind“). Ohne
  `else` muss jeder Fall vorkommen („match does not cover case 'Rect'“, der
  erste fehlende Fall in Deklarationsreihenfolge wird genannt); mit `else`
  und allen abgedeckten Fällen ist das `else` ein Fehler („else is
  unreachable: every case is covered“). Der gebundene Name ist ein
  unveränderliches Lokal vom Typ des Payloads, deklariert im Block-Scope des
  Zweigs (`declare_local` wie bei `for`-Zählern, er bekommt also einen
  Slot); der Checker hält `bind_slots` für den Zweig fest (Seed:
  `arm_slots: HashMap<ExprId(arm line-keyed id), usize>`, geschlüsselt über
  eine frische Id je Zweig; Port: `ref` auf `N_CASE` = Slot). Das versteckte
  Lokal, das die Adresse des Subjekts hält, wird als `match.N` (N = Knoten-Id
  der Anweisung) vom Typ `u64` deklariert, der Slot an der `Match`-Anweisung
  festgehalten (Seed `match_slots`, Port `ref` auf `N_MATCH`).
- `is`: Der Operand muss ein Union-Place oder -Zeiger sein (derselbe Text wie
  bei `match` mit „is needs ...“); der Fall muss existieren; Typ `bool`; keine
  Konstante.
- Ein Feldzugriff `u.Case` außerhalb einer Literal-Position (nicht die Basis
  einer rechten Seite von `<-` oder eines Aufrufs) ist ein Fehler („payloads
  are read with match“).

## Code-Generator (beide Compiler, genaue Sequenzen)

- Zuweisung eines Union-Literals `place <- U.Case(e)`:
  1. `gen_addr(place)`; `push rax`.
  2. Mit Payload: `gen_expr(e)`; `pop rcx`; `mov [rcx+8], rax`. Ohne:
     `pop rcx`.
  3. `mov qword [rcx], imm32` mit dem Fall-Index (vorzeichenerweiterte Form
     `48 C7 01 xx xx xx xx`).
- `match`:
  1. Subjekt: ein Place → `gen_addr`; ein Zeiger → `gen_expr`. Dann `mov
     [rbp-S], rax` in den versteckten Slot S.
  2. Für jeden Zweig in Quelltextreihenfolge: Label `next`; `mov rax,
     [rbp-S]`; `cmp qword [rax], imm32 tag`; `jne next`; bei Bindung: `mov
     rax, [rax+8]`; `mov [rbp-B], rax` (Slot B der Bindung); Rumpf; `jmp
     end`; `next` binden.
  3. `else`-Rumpf, falls vorhanden; `end` binden. (Ein `match` ohne `else`
     hat nach dem `jne` des letzten Zweigs keinen Durchfall-Code außer
     `end`.)
- `is`: Subjekt wie bei `match` nach `rax`; `cmp qword [rax], imm32 tag`;
  `sete al`; `movzx eax, al`.
- Normalisierte Loads von Lokalen: In `gen_expr` verwendet für
  `NameRef::Local(i)` der Load den Typ des Lokals: `u8`/`bool` →
  `movzx eax, byte [rbp-x]`; `u16` → `movzx eax, word [rbp-x]`; `u32` →
  `mov eax, dword [rbp-x]`; `i32` → `movsxd rax, dword [rbp-x]`; alles
  Übrige (64 Bit, Zeiger, `str`, Prozedurwerte) → `mov rax, [rbp-x]`. Der
  `load()`-Helfer des Seeds mit `Mem::at_disp(RBP, off)` und dem einfachen
  Typ des Lokals ergibt genau diese Formen; Big-Endian-Lokale gibt es nicht.
  Parameter bleiben 64-Bit-Loads (sie werden vom Aufrufer normalisiert). Der
  Vollbreiten-Store aus M8 für `<-` auf Lokale bleibt.

## Tests

- Seed: Parser-Tests für die Deklaration, das Literal, `match` und `is`;
  Sema-Tests für jede obige Regel (akzeptiert und zurückgewiesen mit den
  wörtlichen Texten), einschließlich der Vollständigkeit mit und ohne
  `else`, des nicht erreichbaren `else`, der Platzierungsregel für Literale,
  der Bindungen und von `is`; Host-Tests, die ein Programm mit einer Union in
  einem Static und in einem Lokal (über `&`), einem `match` mit Bindungen und
  `else` und `is` ausführen, sowie den Fall des schmalen Lokals
  `var x: i32 = 5; p = &x; p^ <- -1; return (x == -1) as u64`, der 1 ergibt.
- Port: `front_test.tmxl` für die Schlüsselwörter und die Syntax,
  `check_test.tmxl`, das die Sema-Fälle spiegelt, `gen_test.tmxl` mit den
  erwarteten Bytes von Schnipseln für jedes neue Konstrukt, aus dem Seed neu
  erzeugt, Ausführungstests für dieselben Programme und die differenzielle
  Prüfung über den Kernel und alle Tests.
- Handbuch: `lexical.md` (Schlüsselwörter), `grammar.md`, `types.md`
  (Unions), `declarations.md` (`union`), `statements.md` (`match`),
  `expressions.md` (Literale, `is`), `checker.md` (Regeln und Texte),
  `codegen.md` (Layout, Sequenzen, normalisierte Loads von Lokalen; das
  bekannte Problem ist geschlossen), `overview.md` (Verzeichnis,
  Zurückgestellt); die deutschen Seiten folgen.

## Aufrufstellen (nachdem beide Compiler Unions akzeptieren)

Drei im in TamXL geschriebenen Compiler, ausgewählt, weil sie klein und in
sich geschlossen sind, umgestellt so, dass das vom Seed und vom Port gebaute
Kernel-Image identisch bleibt: die Konstantenwerte des Checkers (`int` mit
Typ und Wert / `str`-Blob), die Arten der Static-Initialisierer (`zero`,
`bytes(ref)`, `blob(index)`, `proc(index)`, `handler_table`, `kernel_end`)
und der scp-Sitzungszustand. Jede Umstellung ersetzt ein Art-Feld samt
Payload-Feldern durch eine Union und die `if`-Ketten durch `match`; die Tests
müssen weiter bestehen, und der Self-Host-Vergleich muss halten.
