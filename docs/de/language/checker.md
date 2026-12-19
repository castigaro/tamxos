# Der Checker

*Deutsche Fassung von [docs/language/checker.md](../../language/checker.md); das englische Original ist maßgeblich.*

Der Checker (`seed/src/lang/sema.rs`, portiert als `kernel/tamxl/check.tmxl`)
löst Namen auf, berechnet Typen, Konstanten sowie Record- und Union-Layouts
und erzwingt die Regeln, die TamXL zu mehr als einem C-Dialekt machen:
Spaces, Kontexte, Veränderlichkeit, Werttypen, Literal-Zeiger,
Frame-Escapes, Secret-Werte, ein vollständiges `match`, eigene benannte
Ganzzahltypen und Arenen mit ihren Lebensdauern, und für von `run` gestartete
Programme ein eingeschränkter Modus ohne Hintertüren.
Die Neuerungen der Sprache leben hier, nie im Code-Generator (ADR 0001).
Diese Seite listet, was geprüft wird, was nicht, und jede Fehlermeldung.

## Wie berichtet wird

- Der erste Fehler beendet die Übersetzung. Er wird als `file:N: message`
  ausgegeben (`tamxlc` stellt `error: ` voran); die Shell auf TamXOs gibt vom
  Compiler in TamXL dasselbe `file:N: message` aus, der die Texte des Seeds
  nachbildet.
- Eine erfolgreiche Prüfung meldet ihre Zähler. `tamxlc check` und `tamxlc run`
  geben nur die Anzahl der `trust`-Umwandlungen aus („N trust casts“);
  `tamxlc build` und das `check` und `build` der Shell auf TamXOs geben, wenn
  sie nicht null ist, die Anzahl der an `@T`-Parameter übergebenen
  `frame@`-Zeiger („checker: N frame@ pointers handed to mem@ parameters“);
  wenn sie nicht null ist, die Anzahl der an `@T`-Parameter übergebenen
  Arena-Zeiger („checker: N arena pointers handed to mem@ parameters“); und
  wenn einer von ihnen nicht null
  ist, die Übergaben von Secret-Werten („checker: N secret values
  declassified, M secret stores, K secret pointers handed to plain
  pointers“). Sie machen den Einsatz von Escapes von Build zu Build
  sichtbar; ADR 0001 fragt, wie viel Korrektheit die Labels erzwingen, und
  diese Zähler sind das Maß, das der Build führt.

## Reihenfolge der Arbeit

1. Benannte Typen: die Namen und ihre Basistypen sammeln, Duplikate,
   Kollisionen mit eingebauten Typnamen und Basen, die keine
   Ganzzahl-Typnamen sind, zurückweisen.
2. Records: die Namen sammeln, Duplikate und Kollisionen mit eingebauten und
   benannten Typnamen zurückweisen.
3. Unions: die Namen im selben Namensraum sammeln, doppelte Fälle
   zurückweisen.
4. Globale Namen: Konstanten, Statics, Arenen, Lebensdauern, Prozeduren und
   die eingebauten Statics in einem Namensraum. Jede Arena reserviert ihre
   beiden Statics an ihrer Stelle, und die erste Arena, die eine Lebensdauer
   nennt, deklariert sie.
5. Konstanten: jede Konstante auswerten, Verweisen in beliebiger Reihenfolge
   folgend.
6. Record-Layouts: Feldoffsets und Größen; Records erkennen, die sich selbst
   enthalten.
7. Union-Layouts: die Payload-Typen in Deklarationsreihenfolge auflösen. Die
   Größe einer Union braucht keinen Payload-Typ (8, oder 16, wenn ein Fall
   einen deklariert), sodass Records, `sizeof` und Konstanten sie schon vor
   diesem Schritt verwenden dürfen.
8. Lebensdauern von Typen: Jeder Record und jede Union darf höchstens Zeiger
   in eine Lebensdauer halten.
9. Prozedursignaturen: Parameter- und Ergebnistypen, Kontexte,
   Handler-Vektoren; im eingeschränkten Modus werden `asm proc` und `handler`
   zuerst zurückgewiesen, Prozedur für Prozedur.
10. Statics und Arenen, in Deklarationsreihenfolge: Typen, Größen und
    Initialisierer, Elementzahl, Elementtyp und Lebensdauer jeder Arena und
    die Wurzeln jeder Lebensdauer; danach werden `handler_stubs`,
    `kernel_end`, `sys_services`, `sys_low`, `sys_high` und `sys_trap`
    hinzugefügt.
11. Prozedurrümpfe, in Deklarationsreihenfolge.
12. Kernsicherheit: die Aufrufe aus `core` an `any`-Prozeduren, sobald jeder
    Rumpf gesagt hat, welche Statics er benutzt und was er aufruft.
13. Der Einstieg: `kmain` muss existieren (wo verlangt), `in boot` sein und
    einen Parameter nehmen.

## Spaces

- Der Space eines Zeigers ist Teil seines Typs. Zeiger verschiedener Spaces
  sind verschiedene Typen („expected @u32, found mmio@u32“), und kein Zeiger
  wird in eine Ganzzahl oder aus einer Ganzzahl umgewandelt, außer durch
  `trust`.
- `phys@`-Zeiger können nicht dereferenziert, indiziert oder für Feldzugriffe
  verwendet werden („phys@ addresses cannot be dereferenced; map them
  first“).
- Zugriffe über `port@` müssen den Typ `u8`, `u16` oder `u32` haben („port@
  accesses must be u8, u16 or u32, found u64“); `port@` kann nicht auf
  `u16be` oder `u32be` zeigen.
- `&place` übernimmt den Space vom Place, sodass eine aus einem
  `mmio@`-Zeiger berechnete Adresse `mmio@` bleibt.
- `guest@`-Zeiger (ADR 0088) werden nie dereferenziert, und jede Bindung
  wird einmal verwendet; siehe [Lesen aus dem Gast](#lesen-aus-dem-gast).

## Kontexte

- Ein Aufruf ist erlaubt, wenn der Kontext des Aufgerufenen `any` ist, wenn er
  dem des Aufrufers entspricht, wenn der Aufgerufene `thread` und der
  Aufrufer `boot` ist und wenn der Aufgerufene eine Lebensdauer und der
  Aufrufer `boot` oder `thread` ist („cannot call 'sleepy' (context thread)
  from context irq“, „cannot call 'push' (context compile) from context
  any“):

| Aufrufer \ Aufgerufene | `boot` | `irq` | `thread` | `any` | Lebensdauer `L` |
| --- | --- | --- | --- | --- | --- |
| `boot` | ja | nein | ja | ja | ja |
| `irq` | nein | ja | nein | ja | nein |
| `thread` | nein | nein | ja | ja | ja |
| `any` | nein | nein | nein | ja | nein |
| Lebensdauer `L` | nein | nein | nein | ja | nur `L` selbst |

- Ein Prozedurwert trägt seinen Kontext in seinem Typ. Er passt zu einem
  Prozedurtyp mit derselben Signatur, wenn sein Kontext `any` oder gleich
  ist; Aufrufe darüber werden gegen den Kontext des Typs geprüft. Eine
  Prozedur `in L` passt nur zu `proc(...) in L` („expected proc(), found
  proc() in compile“).
- `core`-Code (M37) benutzt nur Statics, die `in core` deklariert sind, und
  ruft nur `core`-Prozeduren und kernsichere `any`-Prozeduren auf; die
  Kernsicherheit wird ermittelt, sobald jeder Rumpf geprüft ist, indem „nicht
  kernsicher“ von einer Prozedur auf ihre Aufrufer übertragen wird, bis sich
  nichts mehr ändert ([types.md](types.md#der-kontext-core)). `core` wird von
  nirgends sonst aufgerufen. Ein `asm proc` ist nicht kernsicher, wenn sein
  Rumpf ein Static oder eine Prozedur des Programms nennt, gefunden mit der
  Wortsuche der eingefrorenen Statics; eins, das keins von beiden nennt, ist
  kernsicher, workersicher und in jeder Domain sicher (M89a, ADR 0135).
- `worker`-Code (M51) benutzt nur `shared` oder `guarded by` eine Sperre
  deklarierte Statics und ruft nur `worker`-Prozeduren und workersichere
  `any`-Prozeduren auf, ausgerechnet wie die Kernsicherheit
  ([types.md](types.md#der-kontext-worker)); ein geteiltes Static wird in
  jedem Kontext nur unter `&` benutzt, ein bewachtes nur innerhalb von
  `locked` seiner Sperre. `worker` wird von nirgends sonst aufgerufen.
- Code einer Domain (M53) benutzt nur die Statics der Domain und geteilte und
  bewachte, ruft die Prozeduren der Domain und die in ihr sicheren
  `any`-Prozeduren auf und betritt nur Domains vor ihr; nichts anderes
  erreicht die Domain außer `enter` ([types.md](types.md#domains)). Was eine
  `any`-Prozedur erreicht und betritt, wird nach allen Rümpfen wie die
  Kernsicherheit ausgerechnet, über die Aufrufe außerhalb von `enter`.
- Ein eingefrorenes Static (M53b), dem nichts zuweist, dessen Adresse nur
  über die `.bytes` eines Strings genommen wird und das kein `asm` nennt,
  gilt als nichts erreichend und wird in jedem Kontext gelesen
  ([declarations.md](declarations.md#static)).
- Nach `in` muss ein anderer Name als `boot`, `irq`, `thread`, `any`, `core` und `worker` eine
  Lebensdauer oder eine Domain sein („unknown context 'x'“); eine Lebensdauer darf vor der
  Arena genannt werden, die sie deklariert.
- Handler laufen `in irq`; `kmain` muss `in boot` sein.
- Die Intrinsics `cpu`, `mem` und `sys` haben keinen Kontext und dürfen überall
  aufgerufen werden; die `arena`-Intrinsics folgen den Regeln unten.

## Veränderlichkeit

- `=` bindet ein unveränderliches Lokal; nur `var`-Lokale, Statics und über
  Zeiger oder Arrays erreichte Places können zugewiesen werden.
- Parameter sind unveränderlich.
- Records, Arrays und Unions können nicht als Ganzes zugewiesen werden; ein
  Union-Place nimmt nur ein Union-Literal seiner eigenen Union.
- Eine zusammengesetzte Zuweisung `t op= e` (M105) prüft ihr Ziel wie
  `<-` und ihre Operanden wie `t op e`: die Meldungen des Ziels sind die
  von `<-`, die des Operators die des binären Operators, in der Zeile der
  Anweisung. Ein geheimes Ergebnis, das in einen gewöhnlichen Place geht,
  zählt als geheimer Store, wie bei `t <- t op e`.

## Schleifen-Labels

- Ein Label benennt das `while`, `loop` oder `for`, vor dem es steht
  (M105); Labels haben je Prozedur einen eigenen Namensraum.
- Eine Schleife darf das Label einer Schleife um sie herum nicht
  wiederholen; das Label wird vor der Bedingung oder dem Bereich der
  Schleife geprüft.
- Der Schritt von `for` hinter `by` (M106) ist eine Konstante zur
  Übersetzungszeit vom Typ des Zählers über 0, geprüft nach dem Bereich.
  Ein Zähler, der nie unter 0 fällt und mit `..=` bei einer Konstante `c`
  endet, beweist einen Index unter `c + 1`, so wie einer, der mit `.. c`
  endet, ihn unter `c` beweist.
- `break name` und `continue name` brauchen eine umgebende Schleife
  dieses Namens. `locked` oder `enter` zu verlassen wird abgelehnt, wenn
  die benannte Schleife außerhalb davon liegt, mit den Meldungen eines
  `break` ohne Label.

## Werttypen

Parameter, Ergebnisse, Konstanten, Bindungen und Anfangswerte von `var`
müssen Werttypen haben: Ganzzahlen, `f32` und `f64`, `bool`, Zeiger, `str`
und Prozedurtypen.
Records, Unions, Arrays und die Big-Endian-Speichertypen werden dort
zurückgewiesen; sie leben im Speicher und werden über Places erreicht.
Auch Union-Payloads müssen Werttypen sein.

## Typen und Literale

- Typen müssen genau übereinstimmen. Es gibt keine impliziten Umwandlungen
  zwischen Ganzzahltypen, zwischen Ganzzahlen und `bool` oder zwischen
  Zeigertypen.
- Ganzzahlliterale passen sich dem erwarteten Typ an und müssen
  hineinpassen; in einem Gleitkomma-Kontext werden sie zum Wert dieses
  Typs.
- Gleitkommaliterale nehmen den erwarteten `f32`-, `f64`- oder benannten
  Gleitkommatyp an, sonst `f64`, und müssen darin endlich bleiben.
- Ein Kernel-Build aus einem Manifest (`tamxlc build`, `tamxlc stick`,
  das `build` der Shell) weist jeden Gleitkommatyp, jedes
  Gleitkommaliteral und jedes `float`-Intrinsic zurück: „floating point
  is only for programs“ (ADR 0111; `check_kernel` im Seed,
  `check_no_float` im Compiler in TamXL). `tamxlc check` und `run`,
  `start`, `run`, `test` und das `check` der Shell erlauben es, auch im
  eingeschränkten Modus.
- Ein Ganzzahlliteral wird nur in Static- und Konstanten-Initialisierern zu
  einem Zeiger; innerhalb von Prozeduren nur `0`. Im eingeschränkten Modus
  gilt das überall nur für `0`
  ([Eingeschränkter Modus](#eingeschränkter-modus)).
- Bedingungen müssen `bool` sein; nur Aufrufe dürfen allein als Anweisung
  stehen; `break` und `continue` brauchen eine Schleife; `return` muss zum
  Ergebnistyp passen.

## Benannte Ganzzahltypen

Ein benannter Typ (`type BlobIndex = u64`, ADR 0015) wird durch die
bestehenden Regeln von jedem anderen Typ getrennt gehalten; mehr ist nicht
nötig:

- Die Verträglichkeit ist exakt. Ein `u64`-Wert für einen `BlobIndex`-Place,
  -Parameter oder -Ergebnis ist „expected BlobIndex, found u64“, der
  umgekehrte Fall „expected u64, found BlobIndex“, und auch zwei benannte
  Typen über derselben Basis passen nicht zueinander.
- Die Prüfung findet dort statt, wo getypte Werte aufeinandertreffen:
  Parameter, Ergebnisse, Felder, Elemente, Operanden. Ein Array hat keinen
  Indextyp, daher akzeptiert `table[i]` einen Index jedes Ganzzahltyps, auch
  des falschen benannten; erst eine getypte Zugriffsprozedur um das Array
  (`blob_ptr(i: BlobIndex)`) macht die Verwechslung sichtbar.
- Literale nehmen einen erwarteten benannten Typ an; die Passung wird gegen
  den Basistyp geprüft, und die Meldung nennt den Basistyp („literal 300 does
  not fit u8“).
- Binäre Operatoren brauchen Operanden desselben Typs, also mischt sich ein
  benannter Wert nur mit seinem eigenen Typ und mit Literalen; das Ergebnis
  behält den benannten Typ, und Vergleiche ergeben `bool` („cannot compare
  BlobIndex with u64“).
- `as` konvertiert zwischen einem benannten Typ und jedem Ganzzahltyp in beide
  Richtungen, `trust` ebenso; die Konstantenfaltung normalisiert auf den
  Basistyp und behält den benannten Typ.
- Ein benannter Wert ist eine Ganzzahl: Er darf indizieren (außer er ist
  secret), eine Shift-Weite sein und einen `for`-Bereich seines eigenen Typs
  begrenzen.
- `secret BlobIndex` verhält sich bei den Secret-Regeln wie `secret u64` und
  bei der Verträglichkeit wie `BlobIndex`; ein Store in einen einfachen
  `BlobIndex`-Place ist ein gezählter Secret-Store, ein `u64`-Place nimmt ihn
  nicht an.

## Unions und match

- Ein Union-Literal `U.Case(e)` oder `U.Case` wird erkannt, wenn `U` eine
  Union benennt und keine lokale Variable, kein Parameter und kein Static
  dieses Namens sie verdeckt. Es ist nur als rechte Seite von `<-` erlaubt,
  wenn das Ziel ein Place derselben Union ist; überall sonst, einschließlich
  `=`, `var`, Initialisierern, Konstanten, Argumenten, `return`, `&` und
  einem Ziel eines anderen Typs, wird es zurückgewiesen, bevor sein Fall
  oder Payload betrachtet wird.
- Bei einem erlaubten Literal wird der Space des Ziels wie bei jedem Store
  geprüft (`port@` weist eine Union ab, `phys@` kann nicht dereferenziert
  werden), dann muss der Fall existieren, ein Payload muss genau dann
  angegeben sein, wenn der Fall einen hat, und der Payload muss den Typ des
  Falls haben (ein Secret-Wert für einen einfachen Payload ist ein
  Mismatch). Ein Fall, dessen Payload-Typ `frame@T` ist, darf nur in eine
  lokale Union geschrieben werden, wie bei jedem `frame@`-Store; ein Fall vom
  Typ `@T` nimmt `&local` gar nicht an („expected @T, found frame@T“).
- `s.Case` auf einem Union-Place oder -Zeiger wird zurückgewiesen: Payloads
  werden nur über `match` gelesen.
- Das Subjekt von `match` und der Operand von `is` ist ein Union-Place oder
  ein `@U`-, `frame@U`- oder Arena-`A@U`-Zeiger. Ein Place, der über `port@`
  erreicht wird, scheitert an der Zugriffsregel; ein `phys@`-Zeiger kann nicht
  dereferenziert werden; jeder andere Typ, darunter `mmio@U`, ist „is needs
  a union or a pointer to one, found T“, und bei `match`, das auch
  Ganzzahlen und Bools nimmt, „match needs a union, an integer, a bool or
  a pointer to a union, found T“.
- `match` deklariert ein verstecktes unveränderliches `u64`-Lokal `match.N`
  (N ist die Id der Anweisung), das die Adresse der Union hält und einen
  Slot bekommt. Ein Zweig benennt einen oder mehrere vorhandene Fälle, und
  jeder Fall kommt in höchstens einem Zweig vor; eine Bindung, nur bei einem
  Zweig mit einem einzigen Fall erlaubt (der Parser weist `case A, B(x)`
  zurück), ist ein unveränderliches Lokal vom Typ des Payloads in einem
  eigenen Geltungsbereich um den Block des Zweigs. Ohne `else` braucht jeder
  Fall einen Zweig; mit `else` muss mindestens ein Fall für ihn übrig
  bleiben. Jeder Fall, der in einem Mehrfach-Fall-Arm aufgeführt ist, zählt.
  Ein Eintrag, der kein einfacher Fallname ist, ist „expected a case
  name“.
- `match` auf einer Ganzzahl, einem benannten Ganzzahltyp oder einem
  `bool` (M106) prüft sein Subjekt als Wert (einen `port@`-Place nach der
  Zugriffsregel) und weist ein geheimes ab. Es legt denselben
  verborgenen Platz `match.N` an, der den Wert hält. Jeder Eintrag und
  beide Enden eines Bereichs sind Konstanten zur Übersetzungszeit vom Typ
  des Subjekts, ein Bereich hält mindestens einen Wert, kein Wert wird
  zweimal getroffen, und ohne `else` ist jeder Wert des Typs gedeckt; mit
  `else` bleibt ihm mindestens ein Wert. Die Werte ordnen sich wie ihr
  Typ, mit Vorzeichen bei `i8` bis `i64`. Der Prüfer hält die Breite
  jedes Bereichs fest, 0 für einen Bereich über den ganzen Typ. Eine
  Bindung wird abgewiesen.
- `is` ergibt ein `bool` und ist nie eine Konstante.
- `u is Case(x)` ist nur als gesamte Bedingung von `if` oder `elif` erlaubt;
  an jeder anderen Stelle (`while`, innerhalb von `and`, `or` oder `not`, eine
  Bindung, ein Argument, ein `return`, ein Initialisierer) wird es in der
  Zeile von `is` zurückgewiesen. Der Fall muss existieren und einen Payload
  haben; `x` ist ein unveränderliches Lokal vom Typ des Payloads in einem
  eigenen Geltungsbereich um den Block dieses Zweigs, und sein Slot wird an
  der Bedingung vermerkt.

## Arenen und Lebensdauern

Eine Arena `A : [T; N] in L` gehört zur Lebensdauer `L`, und die Lebensdauer
ist ein Kontext (ADR 0020, [types.md](types.md#arenen-und-lebensdauern)). Ein
Typ **hält einen Zeiger in L**, wenn er `A@T` für eine Arena `A` von `L` ist
oder ein Record, eine Union oder ein Array, dessen Felder, Fall-Payloads oder
Elemente einen als Wert halten. Zeigerziele und Prozedurtypen zählen nicht:
`@Node` und `proc(nodes@Node) in compile` halten nichts, auch wenn `Node`
etwas hält.

### Arena-Zeiger

- Nach `@` muss ein anderer Name als `mem`, `port`, `mmio`, `phys` und `frame`
  eine Arena sein („unknown space 'x'“); eine Lebensdauer ist kein Space.
- `A@T` verhält sich in jeder Form wie `@T`: `p^`, `p[i]`, `p.f`, `&`, `==` und
  `!=`, das Literal 0, das Subjekt von `match` und der Operand von `is`.
  `&p.f` hat den Typ `A@F`, `&A[i]` den Typ `A@T`.
- `A@T`, `B@T`, `@T` und `frame@T` sind vier verschiedene Typen. Ein `A@T`
  zuzuweisen, mit Typ zu binden, zu speichern oder zurückzugeben, wo ein `@T`
  erwartet wird, ist die gewöhnliche Typabweichung („expected @Node, found
  nodes@Node“), und ebenso der umgekehrte Fall.
- Die Übergabe: Ein `A@T`, das für einen Parameter vom Typ `@T` mit demselben
  `T` übergeben wird, ist erlaubt und wird als an einen `mem@`-Parameter
  übergebener Arena-Zeiger gezählt. Das gilt für Aufrufe von Prozeduren und
  Prozedurwerten und für die Intrinsics `mem.copy`, `mem.set`, `sys.write` und
  `sys.call`.
  Ein `@u64`-Parameter nimmt kein `nodes@Node` („expected @u64, found
  nodes@Node“).
- `trust` konvertiert Arena-Zeiger von und zu `u64`, `mem@`, `frame@` und
  Zeigern in andere Arenen, und einen `str` in einen, gezählt wie jedes
  `trust`. Zwischen einem Arena-Zeiger und einem `phys@`-, `mmio@`- oder
  `port@`-Typ wird es in beiden Richtungen verweigert („trust cannot convert
  between an arena pointer and phys@, mmio@ or port@“): Speicher, den ein
  Gerät beschreibt, bleibt statisch.
- Der Name einer Arena ist kein Wert: `x = A`, `&A`, `A.f`, `A^`, `A <- 0`,
  `A(1)` und ein Argument `A` sind „arena A cannot be used as a value“. Ein
  Lokal oder Parameter desselben Namens verdeckt die Arena wie immer.

### Die Regeln

1. **Aufrufe**: Eine Prozedur `in L` wird nur aus Prozeduren `L`, `boot` und
   `thread` aufgerufen und ruft nur Prozeduren `L` und `any` auf
   ([Kontexte](#kontexte)).
2. **Zeiger bleiben in L und any**: Ein Parameter, ein Ergebnis, ein Lokal
   (Bindungen von `match` und `is` eingeschlossen) oder ein beliebiger
   Ausdruck in einem Rumpf, dessen Typ einen Zeiger in `L` hält, ist nur in
   Prozeduren `in L` und `in any` erlaubt: „a pointer into lifetime compile
   cannot be used in context boot“, in der Zeile des innersten
   beanstandeten Ausdrucks. Der Typ innerhalb von `sizeof` ist ausgenommen,
   ebenso Konstanten, Static-Deklarationen und Array-Längen, die keinen
   Kontext haben. `match p` und `p is Leaf` für `p: @Item` gehen überall
   durch, weil ein `@Item` nichts hält; eine Payload zu binden, deren Typ
   einen Zeiger in `L` hält, tut das nicht.
3. **Arenen bleiben in L**: `arena.new(A)`, `arena.used(A)`, `A[i]` und
   `&A[i]` sind nur in Prozeduren `in L` erlaubt: „arena nodes can only be
   used in context compile“. In einer Konstanten, einem Static-Initialisierer
   oder einer Array-Länge scheitern sie immer so. `A[i]` wird dann wie ein
   Element eines statischen Arrays geprüft: „index 4 is out of range for
   [Node; 4]“ bei einem konstanten Index hinter dem Ende, „secret values
   cannot index memory“ bei einem geheimen.
4. **Wurzeln bleiben in L**: Ein Static, dessen Typ einen Zeiger in `L` hält,
   ist eine Wurzel von `L`. Es bekommt keinen Initialisierer („a root of
   lifetime compile takes no initializer“), und es zu nennen – lesen,
   schreiben, `&` – ist nur in Prozeduren `in L` erlaubt, nicht einmal `in
   any`: „static head holds pointers into lifetime compile and can only be
   used in context compile“.
5. **Reset in thread und boot**: `arena.reset(L)` ist nur in Prozeduren `in
   thread` und `in boot` erlaubt: „arena.reset can only be used in context
   thread or boot“.
6. **Eine Lebensdauer je Typ**: Ein Record oder eine Union darf Zeiger in nur
   eine Lebensdauer halten („type Two holds pointers into two lifetimes“, in
   der Zeile der Deklaration), und der Elementtyp einer Arena nur in die eigene
   Lebensdauer der Arena („arena bad of lifetime scratch cannot hold pointers
   into lifetime compile“).
7. **Deklarationen**: Eine Arena hat mindestens ein Element („arena z needs at
   least one element“) und keinen `secret`-Elementtyp auf oberster Ebene
   („arena z cannot hold secret elements“); Records mit `secret`-Feldern und
   Arrays aus `secret`-Elementen sind erlaubt. Arena- und Lebensdauer-Namen
   sind globale Namen („'nodes' is already defined at file:N“).

Der eingeschränkte Modus erlaubt Arenen: Sie brauchen kein `trust` und keinen
Hardware-Space, und die Sandbox-Prüfungen decken Zugriffe über Arena-Zeiger
und auf `A[i]` wie die über `@T` ab ([codegen.md](codegen.md#arenen)).

### Warum die Regeln korrekt sind

`arena.reset(L)` läuft in einer `thread`- oder `boot`-Prozedur. Diese können
nur `boot`- und `thread`-Prozeduren aufrufen, also ist jede Prozedur, die auf
dem Stack darunter aktiv ist, ebenfalls eine `boot`- oder `thread`-Prozedur,
und keine der beiden Arten darf einen Zeiger in `L` halten (Regel 2): Keine
Prozedur `in L` oder `in any`, die einen halten könnte, ist aktiv.
Interrupt-Handler spielen keine Rolle: `irq`-Code kann weder in eine
Lebensdauer aufrufen noch ihre Zeiger halten, also braucht die Allokation kein
Lock und der Reset kein Warten. Außerhalb von Lokalen kann ein Zeiger in `L`
nur im Speicher der Arenen von `L` (Regel 6) und in den Wurzeln von `L`
(Regel 4) gespeichert werden; der Reset nullt die Wurzeln, und die alten
Elemente sind nur über `arena.new` wieder erreichbar, das sie nullt. Zwei
Türen bleiben offen und werden gezählt: ein Arena-Zeiger, der an einen
`@T`-Parameter übergeben wird, den der Aufgerufene in einem einfachen Static
behalten könnte, und `trust`.

## Frame-Escapes

`&` eines Lokals oder eines Parameters hat den Typ `frame@T`. Der Checker
lässt zu, dass ein solcher Zeiger gebunden, in einem `var`-Lokal gehalten,
dereferenziert, indiziert und an einen `@T`-Parameter übergeben wird
(gezählt), und weist das Ablegen in einem Static, einem Feld oder über einen
Zeiger sowie die Rückgabe zurück. `trust @T` ist der ausdrückliche Ausweg.

## Lesen aus dem Gast

`guest@T` ([types.md](types.md#guest-zeiger), ADR 0088) ist die Adresse
eines `T` im Speicher eines Gastes. Der Checker hält den Speicher des
Gastes außer Reichweite und jedes Lesen einzeln:

- Kein Zugriff: `p^`, `p.f`, `p[i]` als Werte und Stores hindurch sind
  „guest@ addresses cannot be dereferenced; read them through a
  procedure“ (auch über `check_access`, sodass ein `guest@`-Place nie
  einen Load oder Store erreicht). Auf der Kette unter `&` ist ein Feld-
  oder Indexschritt mit `guest@`-Basis eine Adresse: `&p.f`, `&p[i]`,
  `&p.a[i].b` ergeben `guest@F`.
- Affine Bindungen: Je lokaler Variable und Parameter eines `guest@`-Typs
  merkt sich der Checker die Schleifentiefe der Bindung und die bisher
  verwendeten Pfade hinein. Ein Vorkommen des Namens verwendet die ganze
  Bindung (den leeren Pfad); `&p...` verwendet den Pfad aus Feldern,
  konstanten Indizes und „beliebigen“ Indizes von der Wurzel aus; die
  Operanden eines Vergleichs und das Ziel einer Zuweisung verwenden
  nichts. Zwei Pfade überlappen, außer sie unterscheiden sich an einem
  Schritt, an dem beide verschiedene Felder oder verschiedene konstante
  Indizes nennen; eine Überlappung ist „guest@ pointer 'p' was already
  used; a place in the guest is read once“. Eine neu zugewiesene `var`
  vergisst ihre Verwendungen und nimmt die aktuelle Schleifentiefe.
- Schleifen: Eine Verwendung in einer Schleifentiefe über der der
  Bindung braucht für jede Schleifenebene dazwischen einen Index im
  Pfad, der der Zähler des `for` auf dieser Ebene ist; sonst „guest@
  pointer 'p' is used in a loop it was bound outside; bind it in the loop
  or index it with the loop's counter“.
- Wo er lebt: Der Typ eines Statics, Record-Feldes, Union-Payloads, einer
  Konstante, eines Array-Elements, eines Zeigerziels oder
  Arena-Elements ist nie `guest@T` („guest@ pointers live only in locals
  and parameters“); eine Prozedur oder ein Prozedurtyp gibt keinen
  zurück („a guest@ pointer cannot be returned“); ein Store in etwas
  anderes als eine `var`-Variable ist „a guest@ pointer cannot be stored
  outside a local; bind it with = or pass it as an argument“; `&p` ist
  „the address of a guest@ pointer cannot be taken“; der
  Beliebig-Zeiger-Parameter von `sys.call` weist ihn zurück („expected a
  pointer into memory, found guest@u8“); der eingeschränkte Modus weist
  den Typ zurück („guest@ is not allowed in a run program“).
- Die Regel ist intraprozedural und flussunabhängig wie die Frame- und
  Secret-Regeln: Die Zweige eines `if` zählen als ein Pfad, sodass ein in
  beiden Zweigen gebrauchter Wert vor der Verzweigung gelesen wird.
  `trust guest@T` macht jedes Mal einen frischen Zeiger und wird wie
  jedes `trust` gezählt; die `trust`-Zahl des Builds ist das Maß dafür,
  wie viele Gastzeiger der Kernel macht.

Der Codegenerator ist unverändert: Ein `guest@`-Zeiger ist eine Adresse
wie `mem@`, und da nichts hindurch lädt oder speichert, gibt es keinen
Code für den Space. Beide Compiler geben dieselben Antworten; die
`guest_tests.rs` des Seeds und das selbst gehostete `check_test.tmxl`
enthalten die angenommenen und die abgelehnten Programme.

## Secret-Werte

`secret T` markiert Ganzzahl- und `bool`-Werte, deren Laufzeit nicht verraten
darf (ADR 0013, [types.md](types.md#secret-werte)). Der Checker verfolgt das
Label durch eine Prozedur und über typisierte Parameter und Ergebnisse:

- Arithmetische, bitweise, Shift- und Vergleichsoperatoren, unäres `-`, `~`
  und `not` sowie `as` liefern ein Secret-Ergebnis, wenn ein Operand secret
  ist; Vergleiche liefern `secret bool`. Die Operanden werden nach ihren
  einfachen Typen abgeglichen, sodass ein `secret u64` und ein `u64`
  addiert werden dürfen. `x as secret u8` versieht einen Wert mit dem Label.
- Ein Load von einem Ort, dessen Elementtyp `secret T` ist, liefert
  `secret T`; `&` auf einen solchen Ort liefert `secret@T` (bei einem Lokal
  `frame@secret T`).
- Ein einfacher Wert darf ohne Markierung in ein Secret-Lokal, -Feld,
  -Static, einen Secret-Parameter oder ein Secret-Ergebnis. Ein Secret-Wert
  für einen einfachen Parameter oder ein einfaches Ergebnis und eine
  Secret-Konstante für eine einfache Konstante ist der gewöhnliche
  Typfehler („expected u64, found secret u64“).
- Zeiger müssen genau passen: ein `@u8` für einen `secret@u8`-Parameter oder
  -Ort ist „expected secret@u8, found @u8“; `trust secret@u8 p` wandelt es
  um.
- Prozedurtypen vergleichen Parameter- und Ergebnistypen genau, sodass
  `proc(secret u64)` und `proc(u64)` nicht zueinander passen.

Zurückgewiesen, weil die Laufzeit des Codes vom Secret-Wert abhinge:

| Verwendung eines Secret-Werts | Meldung |
| --- | --- |
| Bedingung von `if`, `elif` oder `while` | `secret values cannot steer control flow` |
| Operand von `and` oder `or` (sie verzweigen) | `secret values cannot steer control flow` |
| Subjekt eines Wert-`match` (M106) | `secret values cannot steer control flow` |
| Anfang oder Ende eines `for`-Bereichs | `secret values cannot bound a loop` |
| Index von `a[i]` oder `p[i]` | `secret values cannot index memory` |
| Dividend oder Divisor von `/` oder `%` | `division by or of a secret value is not constant-time` |

Shifts um einen Secret-Betrag bleiben erlaubt (auf x86 konstante Zeit).

Erlaubt und gezählt:

- `trust T k` mit einem Secret-Operanden deklassifiziert ihn: Das Ergebnis
  ist einfach. Es zählt als Deklassifizierung und wie jedes `trust` als
  Trust-Cast.
- Das Zuweisen oder Binden eines Secret-Werts an einen einfachen Ort
  (`var x: u8 = k`, `x <- k`, `buf[i] <- k`, `p.f <- k`) zählt als
  Secret-Store; der von dort zurückgelesene Wert ist einfach. Das Binden mit
  `=` oder mit `var` ohne Typ behält stattdessen das Label.
- Das Übergeben eines `secret@T` für einen `@T`-Parameter, Intrinsics
  eingeschlossen, zählt als an einen einfachen Zeiger übergebener
  Secret-Zeiger; ein `frame@secret T` für einen `@T`-Parameter zählt als
  dieser und als an einen `mem@`-Parameter übergebener `frame@`-Zeiger.

## Konstanten, Layouts und Initialisierer

- Konstantenwerte, Array-Längen, `align`-Beträge und Handler-Vektoren müssen
  Konstanten zur Übersetzungszeit sein; Konstanten dürfen nicht von sich
  selbst oder von Statics abhängen.
- `align` muss eine Zweierpotenz sein; ein Record darf sich nicht selbst
  enthalten.
- Static-Initialisierer folgen der Tabelle in
  [declarations.md](declarations.md#static).
- Handler-Vektoren liegen zwischen 0 und 255, ein Handler je Vektor, und ein
  Handler nimmt genau einen Parameter, der auf einen Record zeigt.
- Ein konstanter Index in ein Array – ein Static, Lokal, Feld oder Element
  vom Typ `[T; N]` – muss unter `N` liegen: `a[4]` auf einem `[u8; 4]` ist
  „index 4 is out of range for [u8; 4]“ in der Zeile des Index, in beiden
  Modi und auch unter `&`. Der Index darf ein beliebiger konstanter Ausdruck
  sein (`a[K - 1]`). Ein Index über einen Zeiger und ein Index in ein
  Array der Länge null wie die `bytes` eines `str`, dem seine Daten
  folgen, haben keine Grenze.
- Ein variabler Index in ein Array wird als im Bereich bewiesen oder einer
  Prüfung zur Laufzeit überlassen (ADR 0057). Bewiesen ist er, wenn er ein
  `for`-Zähler ist, dessen Bereich bei einer Konstanten von höchstens `N`
  endet und nicht unter 0 beginnen kann (ein vorzeichenloser Zähler oder
  ein konstanter Anfang von mindestens 0), im Rumpf dieser Schleife; wenn
  der größte Wert seines Typs unter `N` liegt (ein `u8` in ein Array von
  256 oder mehr, ein `u16` in eines von 65536 oder mehr); und wenn er
  `e & C` mit einer Konstanten `C` unter `N` oder `e % C` mit einer
  Konstanten `C` von 1 bis `N` ist, beide vorzeichenlos. Jeder andere
  Index erhält eine Prüfung, die das Programm bei einem Index von `N` oder
  mehr mit `fault: index <i> out of range <n> at <file>:<line>` beendet
  ([codegen.md](codegen.md#indexprüfungen)); unter `&` darf der Index auch
  `N` sein, die Adresse direkt hinter dem letzten Element. `tamxlc build`
  gibt aus, wie viele Indizes es prüft und beweist.

## Eingeschränkter Modus

`run` auf TamXOs führt ein Programm im Kernel aus, in Ring 0, ohne
MMU-Schutz zwischen beiden, sodass der Checker die Sandbox ist (ADR 0016).
Er prüft ein solches Programm im eingeschränkten Modus:
`check_with(prog, dir, require_entry, true)` im Seed, das vor
`check_program` gesetzte Static `check_restricted` im Compiler in TamXL.
`tamxlc check --restricted` und `tamxlc run --restricted` wenden denselben Modus
auf dem Entwicklungsrechner an
([tooling.md](tooling.md#tamxlc-auf-dem-entwicklungsrechner)). Jede andere
Verwendung des Checkers – `tamxlc build`, `tamxlc check` und `tamxlc run` ohne das
Flag sowie `check`, `build` und `test` der Shell – ist uneingeschränkt.

Im eingeschränkten Modus sind sieben Konstrukte Fehler, und seit M37 ein
achtes: `in core` an einem Static oder einer Prozedur ist „core is not
allowed in a run program“ (ein `asm proc` meldet zuerst die Asm-Regel):

| Konstrukt | Meldung | Zeile |
| --- | --- | --- |
| `trust T e`, auch in Konstanten und Initialisierern | `trust is not allowed in a run program` | die Zeile von `trust` |
| ein Zeigertyp `port@T`, `mmio@T` oder `phys@T`, wo immer ein Typ aufgelöst wird | `port@, mmio@ and phys@ are not allowed in a run program` | die Zeile der Verwendung des Typs |
| `asm proc` | `asm procedures are not allowed in a run program` | die Zeile von `asm proc` |
| `handler` | `handlers are not allowed in a run program` | die Zeile von `handler` |
| ein `cpu`-Intrinsic außer `cpu.pause` | `cpu intrinsics are not allowed in a run program` | die Zeile des Aufrufs |
| ein Name, der zu `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap`, `sys_call` oder `sys_index` aufgelöst wird: gelesen, geschrieben oder unter `&` | `the built-in statics are not available in a run program` | die Zeile des Namens |
| ein anderes Ganzzahl-Literal als 0, wo ein Zeiger erwartet wird, auch in Static- und Konstanten-Initialisierern | `integer literals cannot become pointers in a run program` | die Zeile des Literals |

- Jede Regel sitzt dort, wo ihr Konstrukt geprüft wird, und kommt vor den
  übrigen Regeln dieses Konstrukts. `trust` wird zurückgewiesen, bevor sein
  Zieltyp aufgelöst wird, sodass `trust bool x` die Einschränkung meldet und
  nicht „trust converts to pointer or integer types“, und `trust port@u8 x`
  meldet `trust`. Ein Hardware-Zeigertyp wird vor seinem Zieltyp
  zurückgewiesen, sodass `port@u16be` den Space meldet, nicht die
  Big-Endian-Regel, und `port@Missing` nicht den unbekannten Typ. `asm proc`
  und `handler` werden am Anfang der Signatur der Prozedur zurückgewiesen,
  vor Parametertypen und Vektor. Ein `cpu`-Aufruf wird zurückgewiesen,
  sobald der Namensraum erkannt ist, vor seinem Namen und seinen
  Argumenten. Ein eingebautes Static wird zurückgewiesen, sobald der Name zu
  ihm aufgelöst wird, vor der Regel für Statics in Konstanten; ein Lokal
  oder Parameter desselben Namens verdeckt es wie immer. Ein Literal wird
  dort zurückgewiesen, wo es zum Zeiger würde, vor der Regel, die das nur in
  Initialisierern erlaubt, sodass `p == 0x1000` die Einschränkung meldet.
  `0` bleibt der Null-Zeiger.
- Ein Typ wird aufgelöst für Statics, Konstanten, Parameter, Ergebnisse,
  getypte Bindungen, Record-Felder, Union-Payloads, Prozedurtypen,
  Zeigerziele, `as`, `trust` und `sizeof`. Bei Feldern und Payloads ist die
  Zeile die des Records oder der Union, wie bei jedem Layoutfehler.
- Der Checker behält seine Arbeitsreihenfolge: Gemeldet wird das erste
  eingeschränkte Konstrukt in dieser Reihenfolge, und ein Programm kann an
  einem gewöhnlichen Fehler scheitern, bevor es eines erreicht.
- Erlaubt: die Zeiger `@T`, `frame@T` und `secret@T`, `mem.copy`, `mem.set`,
  `sys.write`, `sys.call`, `cpu.pause`, `embed` und `secret`-Werte. Ein Lokal,
  Parameter oder Static namens `cpu` verdeckt den Namensraum wie immer,
  seine Felder sind also keine Intrinsics.
- Ohne die eingebauten Statics kann ein Programm die Slots, über die
  `sys.write` und die Sandbox-Prüfungen laufen, nicht benennen und hält
  keine absolute Adresse als einfache Zahl; ohne Literal-Zeiger und `trust`
  stammt jeder Zeiger, den es hält, von `&`, von einem String oder von
  einem Zeiger, den es erhalten hat.

Der eingeschränkte Modus nimmt Privilegien weg – Instruktionen und Spaces,
die Hardware erreichen, und jede Möglichkeit, einen Zeiger zu fälschen –,
aber der Checker begrenzt den Speicher nicht. Das ist Sache des
Code-Generators: Ein für `run` übersetztes Programm wird im Sandbox-Modus
erzeugt, der jeden Zugriff über einen Place, `mem.copy` und `mem.set` zur
Laufzeit gegen den Run-Puffer prüft
([codegen.md](codegen.md#sandbox-prüfungen), ADR 0017). Diese Prüfungen
begrenzen Speicher, nicht Objekte: Ein Index, der innerhalb des Run-Puffers
auf ein anderes eigenes Objekt des Programms trifft, wird nicht erkannt. Da
zu diesen Objekten die Steuerdaten des Programms gehören (die Grenz-Slots,
Rücksprungadressen, sein Code), kann ein Programm, das darauf angelegt ist,
ausbrechen; der Modus schützt vor Fehlern, nicht vor einem feindlichen
Autor (ADR 0017).

## Ziele

Ein Build zielt auf x86-64, solange sein Manifest kein anderes
`[kernel] target` nennt und `tamxlc check` kein `--target` bekommt
(ADR 0119); `aarch64` ist das zweite, für den Raspberry Pi 400 der
[Roadmap 8](../roadmap8.md). Der Checker kennt das Ziel
(`check_for(prog, dir, require_entry, restricted, target)` im Seed, das
Static `check_target` im Compiler in TamXL, gesetzt wie
`check_restricted`) und weist zurück, was nur x86-64 hat: Typen `port@`
und `guest@`, `handler`, bis es die Vektoren für aarch64 gibt, und jedes
`cpu`-Intrinsic außer `cpu.hlt`, `cpu.cli`, `cpu.sti` und `cpu.pause`,
die jedes Ziel hat. Für aarch64 assembliert der Checker jeden
`asm proc`-Rumpf im Dialekt aus [asm-a64.md](asm-a64.md) direkt nach dem
Sammeln der Prozeduren und Statics und meldet seinen ersten Fehler in
dessen Zeile (ADR 0128). Eine Regel des eingeschränkten Modus meldet
sich zuerst. Für aarch64 muss der `&place` eines Atomics nach den
Versätzen der Records, die der Checker sieht, auf einer 8-Byte-Grenze
liegen, weil die exklusiven Ladebefehle von AArch64 sonst einen Fehler
auslösen (ADR 0130, ADR 0131). Beide Compiler erzeugen AArch64-Code: der
Seed ab M87b für `tamxlc check` und `run`, der Compiler in TamXL ab M87c
für `check --target aarch64` der Shell; ab M88a bauen beide das
aarch64-Image eines Manifests (ADR 0132).

## Was der Checker nicht prüft

Der Checker ist bewusst klein. Er erkennt nicht:

- Indizierung außerhalb der Grenzen über einen Zeiger (ein Index in ein
  Array wird beim Übersetzen oder zur Laufzeit geprüft; eingeschränkte
  Programme erhalten zusätzlich die Bereichsprüfungen der Sandbox bei
  jedem Zugriff) oder Dereferenzierung von Null-Zeigern;
- eine Prozedur mit Ergebnis, die ihr Ende ohne `return` erreichen kann;
- Schreibzugriffe über einen Zeiger auf eine `=`-Bindung (`p = &x` und dann
  `p^ <- 6` ändert `x`) oder in die Bytes eines `str`;
- nebenläufigen Zugriff auf Statics aus verschiedenen Kontexten;
- was eine Prozedur mit einem Arena-Zeiger tut, den sie als `@T`-Argument
  erhalten hat, oder mit einem per `trust` konvertierten: Beide werden
  gezählt, nicht verfolgt;
- alles innerhalb von `asm proc`-Rümpfen; nur Aufrufe darauf werden gegen
  ihre Köpfe geprüft;
- Ganzzahlüberlauf, der per Definition umläuft, und Division durch null zur
  Laufzeit;
- ungenutzte Namen, unerreichbaren Code oder ein ohne Wert deklariertes
  `var x: u16be` (akzeptiert, aber nicht lesbar);
- die Laufzeit eines Secret-Werts, nachdem er an einen einfachen Ort
  gespeichert und zurückgelesen wurde, von Code, der das Label `secret` nicht
  verwendet, und von `asm proc`-Rümpfen.

## Fehlermeldungen

Allen Meldungen wird `file:N: ` vorangestellt, sofern nicht anders vermerkt.

### Namen und Deklarationen

| Meldung | Ursache |
| --- | --- |
| `'X' is already defined at file:N` | eine zweite Konstante, ein zweites Static, eine zweite Arena, eine zweite Lebensdauer oder eine zweite Prozedur namens `X` (Eingebaute melden `<builtin>:0`) |
| `type 'R' is already defined` | ein benannter Typ, ein Record oder eine Union, die wie ein eingebauter Typ oder ein anderer benannter Typ, Record oder eine andere Union heißt |
| `a named type needs an integer or floating-point base type` | `type B = T` mit einem `T`, das nicht `u8` ... `u64`, `i8` ... `i64`, `f32` oder `f64` ist |
| `duplicate field 'f' in record 'R'` | zwei Felder mit einem Namen |
| `duplicate case 'A' in union 'U'` | zwei Fälle mit einem Namen (gemeldet in der Zeile der Union) |
| `union payloads must be value types; use a pointer` | ein Record-, Array-, Union- oder Big-Endian-Payload (in der Zeile der Union) |
| `duplicate parameter 'x'` | zwei Parameter mit einem Namen |
| `'x' is already defined in this block` | ein zweites Lokal desselben Namens in einem Block |
| `unknown name 'x'` | kein Lokal, Parameter, keine Konstante, kein Static und keine Prozedur `x` |
| `unknown type 'T'` | kein eingebauter Typ, kein benannter Typ, kein Record und keine Union `T` |
| `unknown space 'x'` | `x@T`, wo `x` weder ein eingebauter Space noch eine Arena ist |
| `unknown context 'x'` | `in x`, wo `x` weder ein eingebauter Kontext noch eine Lebensdauer noch eine Domain ist |
| `record 'R' contains itself` | ein Record, der sich direkt oder indirekt selbst einbettet |
| `align must be a power of two` | `align 0` oder `align 6` |
| `kmain must take one parameter and run in boot` | falsche `kmain`-Signatur |
| `no kmain procedure` | (ohne Präfix) `kmain` fehlt, wo es verlangt wird |

### Konstanten und Statics

| Meldung | Ursache |
| --- | --- |
| `constant 'A' depends on itself` | ein Zyklus zwischen Konstanten |
| `constants must have a value type` | eine Record- oder Array-Konstante |
| `str constants need a string literal or an embed` | ein anderer Ausdruck für eine `str`-Konstante |
| `the value of constant 'A' is not a compile-time constant` | z. B. ein Prozedurname oder ein Aufruf |
| `static 'x' cannot be used in a constant` | ein Static in einer Konstante, Array-Länge, einem Vektor oder Static-Initialisierer |
| `expected an integer constant` | etwas Nicht-Ganzzahliges, wo eine ganzzahlige Konstante verlangt ist |
| `expected a compile-time constant` | ein Laufzeitwert in einer Array-Länge, einem `align` oder Vektor |
| `division by zero in constant` | `/ 0` oder `% 0` in einem konstanten Ausdruck |
| `static initializers must be constants` | ein nicht konstanter Initialisierer eines Ganzzahl-, `bool`- oder Zeiger-Statics |
| `array statics are initialized with [a, b, c]` | ein Array-Static mit anderem Initialisierer |
| `only integer arrays can have initializers` | ein Initialisierer für ein Array aus Records, Zeigern oder `bool` |
| `initializer has 3 items, the array holds 2` | zu viele Elemente |
| `array initializers must be constants` | ein nicht konstantes Element |
| `records cannot have initializers` | `static r: R = ...` |
| `expected U, found u64` | `static u: U = 0` für eine Union `U`: Unions haben keinen Initialisierer, ein Literal ergibt den Platzierungstext |
| `str statics are initialized with a string literal or embed` | ein anderer Ausdruck für ein `str`-Static |
| `procedure statics are initialized with a procedure name` | ein anderer Ausdruck für ein Static vom Prozedurtyp |
| `array too large` | (ohne Präfix) ein Array, dessen Größe 64 Bit überläuft |

### Prozeduren und Handler

| Meldung | Ursache |
| --- | --- |
| `parameter 'r' must have a value type; pass records by pointer` | ein Record-, Union-, Array- oder Big-Endian-Parameter |
| `procedures can only return value types` | ein Record- oder Array-Ergebnis |
| `handler vectors range from 0 to 255` | Vektor außerhalb des Bereichs |
| `vector 3 already has a handler` | zwei Handler für einen Vektor |
| `a handler takes exactly one parameter: a pointer to the frame record` | falsche Handler-Parameter |
| `cannot call 'f' (context irq) from context boot` | Kontextregel, auch `cannot call 'push' (context compile) from context any`; bei einem Aufruf über einen Wert: `cannot call this procedure (...)` |
| `cannot call 'touch' (context any) from context core: it uses the static 'procs'` | ein Aufruf aus `core` an eine `any`-Prozedur, die nicht kernsicher ist; der Grund kann auch `it calls through a procedure value`, `it uses sys.write`, `it is an asm procedure` (eins, dessen Rumpf ein Static oder eine Prozedur nennt) oder `it calls 'x', which is not core-safe` sein |
| `static 'procs' is not in core and cannot be used in context core` | ein Static ohne `in core` in `core`-Code |
| `a call through a procedure value in context core needs a procedure type in core` | ein Aufruf über einen Wert, dessen Typ nicht `in core` ist |
| `sys.write cannot be used in context core` | ein `sys`-Intrinsic in `core`-Code |
| `only core or a domain may follow the in of a static` | `static x : u64 in boot` |
| `unknown domain 'disk'` | ein Static oder `enter`, das keine Domain nennt |
| `static 'files' is in domain fs and can only be used there; enter fs first` | ein Static einer Domain außerhalb von ihr |
| `static 'plain' is not in domain fs and cannot be used there` | ein einfaches Static im Code einer Domain |
| `cannot call 'peek' (context any) outside domain fs: it uses the static 'files'` | eine `any`-Prozedur, die eine Domain erreicht, von außerhalb aufgerufen; auch `it calls 'x', which needs domain fs` |
| `cannot call 'mid' (context any) from domain net: it calls 'peek', which is not safe in net` | eine `any`-Prozedur, die eine andere Domain oder die Statics des ersten Kerns erreicht, aus einer Domain aufgerufen; auch `it uses the static 'x'`, `it is an asm procedure`, `it calls through a procedure value` |
| `cannot call 'opens' (context any) from domain fs: it enters net, which does not come before fs` | eine `any`-Prozedur, die eine Domain gegen die Reihenfolge betritt |
| `a call through a procedure value in domain fs needs a procedure type in fs` | ein Aufruf über einen Wert eines anderen Kontexts in einer Domain |
| `the order of the domains has a cycle through 'a'` | `domain a after b` mit `domain b after a` |
| `unknown domain 'zz' after after` | ein Name nach `after`, der keine Domain ist |
| `domain 'fs' is already declared` | zwei Deklarationen einer Domain |
| `'thread' is a built-in context, not a domain` | `domain thread` |
| `cannot call 'touch' (context any) from context worker: it calls 'deeper', which is not worker-safe` | ein Aufruf aus `worker` an eine `any`-Prozedur, die nicht workersicher ist; auch `it uses the static 'x'`, `it calls through a procedure value`, `it is an asm procedure` |
| `static 'plain' is neither shared nor guarded and cannot be used in context worker` | ein gewöhnliches Static in `worker`-Code |
| `a call through a procedure value in context worker needs a procedure type in worker or any` | ein Aufruf über einen Wert eines anderen Kontexts |
| `shared static 'w' is used only through its address, as in atomic.add(&w, 1)` | ein geteiltes Static direkt gelesen oder geschrieben |
| `shared static 'p' cannot be a pointer; share what it points to` | `static p : @u64 shared` |
| `static 'g' is guarded by 'm' and can only be used inside locked m` | ein bewachtes Static außerhalb seiner Sperre |
| `static 'h' is guarded by 'x', which must be a shared static of type u64` | ein Wächter, der kein geteiltes `u64` ist |
| `atomic.add needs a pointer to a 64-bit integer, found @u32` | eine atomare Operation auf etwas anderem als einem 64-Bit-Ganzzahlwort |
| `atomic.store takes 2 arguments, found 1` | Argumentzahl einer atomaren Operation |
| `unknown intrinsic atomic.inc` | eine atomare Operation, die es nicht gibt |
| `call takes 2 arguments, 1 given` | Argumentanzahl; bei Intrinsics ersetzt der Name `call`: `cpu.wrmsr takes 2 arguments, 1 given` |
| `unknown intrinsic cpu.frob` | ein `cpu.`-, `mem.`-, `sys.`- oder `arena.`-Aufruf, der kein Intrinsic ist |
| `u64 cannot be called` | Aufruf von etwas, das keine Prozedur ist |

### Anweisungen

| Meldung | Ursache |
| --- | --- |
| `u16be and u32be are storage types; declare the local as u16 or u32` | Big-Endian-Lokal mit Wert |
| `records and arrays cannot be initialized; declare them without a value` | `var buf: [u8; 4] = ...` |
| `records and arrays cannot be assigned as a whole` | `a <- b` für Records, Arrays oder Unions |
| `'x' was bound with '=' and cannot change; declare it with var` | `<-` auf eine `=`-Bindung, einen `for`-Zähler, eine `match`-Bindung oder eine `is`-Bindung (alle unveränderlich) |
| `parameter 'a' cannot be assigned` | `<-` auf einen Parameter |
| `'X' is not assignable` | `<-` oder eine zusammengesetzte Zuweisung auf eine Konstante oder Prozedur |
| `locked needs a shared static of type u64, found 'x'` | `locked` über etwas anderem |
| `lock 'm' is already held here` | `locked m` innerhalb von `locked m` |
| `return cannot leave locked m; the lock would stay taken` | `return` innerhalb von `locked` |
| `break and continue cannot leave locked m; the lock would stay taken` | `break` oder `continue` einer Schleife um `locked` |
| `locked needs the procedures lock_take and lock_give of lib/thread.tmxl` | `locked` ohne die beiden Prozeduren |
| `enter needs the procedures domain_enter and domain_leave` | `enter` ohne die beiden Prozeduren |
| `enter cannot be used in context irq` | `enter` in einem Handler |
| `domain fs is entered already here` | `enter fs` innerhalb von `fs` |
| `domain fs cannot enter net, which does not come before it (domain fs after net)` | `enter` gegen die Reihenfolge |
| `return cannot leave enter fs; the domain would stay taken` | `return` innerhalb von `enter`; ebenso für `break` und `continue` |
| `not an assignable place` | `<-` auf einen Ausdruck, der kein Place ist |
| `condition must be bool, found u64` | `if`, `elif` oder `while` mit einer Bedingung, die nicht `bool` ist |
| `secret values cannot steer control flow` | `if`, `elif` oder `while` mit einer Secret-Bedingung, oder ein Wert-`match` mit einem Secret-Subjekt |
| `for ranges must be integers` | ein nicht ganzzahliger Bereichsanfang |
| `secret values cannot bound a loop` | ein Secret-Anfang oder -Ende eines `for`-Bereichs |
| `for step must be a constant above 0` | `by s` mit einem Schritt, der keine Konstante ist, 0 oder negativ (M106) |
| `break and continue need an enclosing loop` | `break` oder `continue` außerhalb einer Schleife |
| `unknown loop label 'x'` | `break x` oder `continue x` ohne umgebende Schleife dieses Labels (M105) |
| `loop label 'x' is already used by an enclosing loop` | eine benannte Schleife in einer Schleife mit demselben Label (in der Zeile der inneren Schleife) |
| `this procedure returns nothing` | `return x` ohne deklariertes Ergebnis |
| `return needs a value here` | nacktes `return` bei deklariertem Ergebnis |
| `only calls can stand alone as statements` | eine Ausdrucksanweisung, die kein Aufruf ist |
| `match needs a union, an integer, a bool or a pointer to a union, found f64` | ein `match`-Subjekt, das weder Union-Place noch `@U`, `frame@U` oder `A@U` ist, keine Ganzzahl und kein `bool` (M106) |
| `expected a case name` | ein Eintrag eines Union-`match`, der kein einfacher Fallname ist, etwa eine Zahl oder ein Bereich (in der Zeile des Zweigs) |
| `union 'Shape' has no case 'Square'` | ein `case`-Zweig (in dessen Zeile, auch für einen Fall eines Mehrfach-Fall-Arms), ein Literal oder ein `is`, das einen unbekannten Fall benennt |
| `case 'Circle' is matched twice` | ein Fall, der in einem `match` ein zweites Mal genannt wird, in einem anderen oder im selben Zweig (in dessen Zeile) |
| `case 'Empty' has no payload to bind` | `case Empty(e)` (in der Zeile des Zweigs) oder `if u is Empty(e)` (in der Zeile von `is`) für einen Fall ohne Payload |
| `a binding on is is only allowed as the condition of if or elif` | `u is Case(x)` an jeder anderen Stelle als der gesamten Bedingung von `if` oder `elif` (in der Zeile von `is`) |
| `match does not cover case 'Rect'` | ein `match` ohne `else`, dem ein Fall fehlt; der erste fehlende in Deklarationsreihenfolge wird genannt (in der `match`-Zeile) |
| `else is unreachable: every case is covered` | ein `match`, dessen Zweige jeden Fall abdecken und das ein `else` hat (in der `match`-Zeile) |
| `expected a compile-time constant` | ein Eintrag eines Wert-`match`, der keine Konstante ist, etwa ein Lokal |
| `empty range 5 .. 5` | ein Bereich eines Wert-`match` ohne Wert, `5 .. 5` oder `6 ..= 5` (in der Zeile des Zweigs) |
| `value 5 is matched twice` | ein Wert, den zwei Einträge eines Wert-`match` halten, der kleinste solche Wert (am Zweig des zweiten Eintrags) |
| `match does not cover 7` | ein Wert-`match` ohne `else`, dem ein Wert fehlt; der kleinste fehlende, mit Vorzeichen bei einem vorzeichenbehafteten Typ, `true` oder `false` bei einem `bool` (in der `match`-Zeile) |
| `else is unreachable: every value is covered` | ein Wert-`match`, dessen Einträge jeden Wert decken und das ein `else` hat (in der `match`-Zeile) |
| `a binding needs a union case` | `case A(x)` in einem Wert-`match` (in der Zeile des Zweigs) |

### Ausdrücke und Typen

| Meldung | Ursache |
| --- | --- |
| `expected @u8, found frame@u8` | Typkonflikt (beliebiges Typpaar) |
| `a value is needed here, found [u8; 4]` | ein Record, eine Union, ein Array, Big-Endian-Typ oder `unit`, wo ein Wert gebraucht wird |
| `literal 300 does not fit u8` | Literal außerhalb des Bereichs des erwarteten Typs |
| `integer literals become pointers only in static and constant initializers; use trust` | ein Literal ungleich null als Zeiger in einer Prozedur |
| `+ needs two integers of the same type, found u8 and u16` | Operanden von Arithmetik oder Bitoperation unterscheiden sich, auch `f32` mit `f64` oder zwei benannte Gleitkommatypen |
| `% needs integers; the remainder of floating-point values is math_fmod in /lib/math.tmxl` | `%` auf Gleitkomma |
| `& needs integers, found f64` | ein bitweiser Operator auf Gleitkomma |
| `literal does not fit f64` | ein Gleitkommaliteral, das in seinem Format zu Unendlich rundet |
| `cannot convert bool to f64 with as` | `as` zwischen `bool` und Gleitkomma |
| `a secret value cannot become floating point` | `as` von einer Secret-Ganzzahl zu Gleitkomma |
| `port@ cannot hold floating-point types` | `port@f32` oder `port@f64` |
| `float.sqrt needs a floating-point value, found u64` | `float.sqrt` oder `float.bits` eines Werts, der kein Gleitkommawert ist |
| `floating point is only for programs` | Gleitkomma in einem Kernel-Build aus einem Manifest |
| `shifts need integer operands` | `<<`/`>>` auf Nicht-Ganzzahlen |
| `cannot compare bool with u64` | Vergleich verschiedener Typen, Ordnungsvergleich von `bool` oder Zeigern |
| `and needs bool operands` | `and`/`or` auf Operanden, die nicht `bool` sind |
| `secret values cannot steer control flow` | `and`/`or` mit einem Secret-Operanden |
| `division by or of a secret value is not constant-time` | `/` oder `%` mit einem Secret-Operanden |
| `not needs a bool` | `not` auf etwas, das nicht `bool` ist |
| `unary operator needs an integer` | `-` oder `~` auf einer Nicht-Ganzzahl |
| `as only converts to integer and floating-point types; use trust for pointers` | `as` mit einem Ziel, das weder eine Ganzzahl noch ein Gleitkommatyp ist |
| `cannot convert @u8 with as` | `as` auf einen Zeiger oder eine andere Nicht-Ganzzahl |
| `trust converts to pointer or integer types` | `trust` nach `bool`, `str`, einen Record, einen `secret`-Typ ... |
| `trust cannot convert proc() -> u64` | `trust` eines Prozedurwerts oder eines `bool` |
| `phys@ addresses cannot be dereferenced; map them first` | `^`, `[ ]` oder `.` auf einem `phys@`-Zeiger |
| `port@ accesses must be u8, u16 or u32, found u64` | falsche Breite oder vorzeichenbehafteter Typ über `port@` |
| `port@ cannot hold big-endian types` | `port@u16be` |
| `secret applies to integer and bool types` | `secret` vor einem Zeiger, Record, Array, `str`, Prozedurtyp oder einem weiteren `secret` |
| `secret@ cannot hold big-endian types` | `secret@u16be` |
| `u64 has no fields` | `.f` auf etwas, das kein Record, Record-Zeiger oder `str` ist |
| `record 'R' has no field 'z'` | unbekanntes Feld |
| `index must be an integer` | ein nicht ganzzahliger Index |
| `secret values cannot index memory` | ein Secret-Index |
| `index the bytes of a str with s.bytes[i]` | `s[i]` auf einem `str` |
| `u64 cannot be indexed` | `[ ]` auf etwas, das weder Zeiger noch Array ist |
| `index 4 is out of range for [u8; 4]` | ein konstanter Index von mindestens `N` in ein Array `[T; N]`, `N` > 0 (in der Zeile des Index) |
| `u64 cannot be dereferenced` | `^` auf einem Nicht-Zeiger |
| `& needs a place: a local, a static, a field, an element or a dereference` | `&` eines Werts |
| `a frame@ pointer to a local cannot be stored outside the frame; bind it with = or pass it as an argument` | Frame-Escape durch Ablegen |
| `a frame@ pointer to a local cannot be returned` | Frame-Escape durch `return` |
| `guest@ addresses cannot be dereferenced; read them through a procedure` | `p^`, `p.f`, `p[i]` als Wert oder ein Store über einen `guest@`-Zeiger |
| `guest@ pointer 'd' was already used; a place in the guest is read once` | eine zweite Verwendung einer `guest@`-Bindung oder einer verwendeten Stelle darin |
| `guest@ pointer 'd' is used in a loop it was bound outside; bind it in the loop or index it with the loop's counter` | eine Verwendung in einer Schleife ohne deren `for`-Zähler im Pfad |
| `guest@ pointers live only in locals and parameters` | ein Static, Feld, Payload, eine Konstante, ein Array-Element oder Zeigerziel vom Typ `guest@T` |
| `a guest@ pointer cannot be returned` | ein Ergebnistyp `guest@T` |
| `a guest@ pointer cannot be stored outside a local; bind it with = or pass it as an argument` | ein `guest@`-Zeiger, abgelegt in einem Static, einem Feld oder über einen Zeiger |
| `the address of a guest@ pointer cannot be taken` | `&p` einer `guest@`-Bindung |
| `array literals are only allowed as static initializers` | `[a, b]` in einer Prozedur |
| `a union value can only be assigned to a place of its type` | ein Union-Literal an anderer Stelle als rechts von `<-` auf einen Place seiner Union |
| `case 'Circle' takes a payload` | `Shape.Circle`, `Shape.Circle()` oder mehr als ein Payload für einen Fall mit Payload |
| `case 'Empty' takes no payload` | `Shape.Empty(x)` oder `Shape.Empty()` für einen Fall ohne Payload |
| `payloads are read with match` | `.Case` auf einem Union-Place oder einem Zeiger auf eine Union |
| `is needs a union or a pointer to one, found u64` | ein `is`-Operand, der weder Union-Place noch `@U`, `frame@U` oder `A@U` ist |
| `cannot embed path: reason` | die Datei eines `embed` kann nicht gelesen werden |

### Arenen und Lebensdauern

| Meldung | Ursache |
| --- | --- |
| `arena z needs at least one element` | eine Arena `[T; 0]` |
| `arena z cannot hold secret elements` | eine Arena, deren Elementtyp `secret T` ist |
| `arena bad of lifetime scratch cannot hold pointers into lifetime compile` | ein Elementtyp, der Zeiger in eine andere Lebensdauer hält |
| `type Two holds pointers into two lifetimes` | ein Record oder eine Union mit Zeigern in zwei Lebensdauern (in ihrer Zeile) |
| `a root of lifetime compile takes no initializer` | ein Static, das Zeiger in eine Lebensdauer hält, mit `=` |
| `a pointer into lifetime compile cannot be used in context boot` | ein Parameter, ein Ergebnis, ein Lokal oder ein Ausdruck, der einen solchen Zeiger hält, außerhalb von `in compile` und `in any` |
| `arena nodes can only be used in context compile` | `arena.new`, `arena.used` oder `nodes[i]` außerhalb von `in compile`, auch in Konstanten, Initialisierern und Array-Längen |
| `static head holds pointers into lifetime compile and can only be used in context compile` | eine Wurzel, die außerhalb von `in compile` genannt wird |
| `arena.reset can only be used in context thread or boot` | `arena.reset` in jedem anderen Kontext; für eine Lebensdauer, die eine Domain ist, `..., or in enter of its domain from there` |
| `arena nodes cannot be used as a value` | ein Arena-Name als Wert, unter `&`, `.`, `^`, `<-` oder als Aufgerufener |
| `unknown arena 'x'` | `arena.new` oder `arena.used` mit einem Namen, der keine Arena ist |
| `unknown lifetime 'x'` | `arena.reset` mit einem Namen, der keine Lebensdauer ist |
| `arena.new takes 1 or 2 arguments, 3 given` | eine falsche Argumentzahl; `arena.used` und `arena.reset` sagen `takes 1 arguments` |
| `the count of arena.new must be an integer` | eine Anzahl eines anderen Typs |
| `secret values cannot steer control flow` | eine geheime Anzahl für `arena.new` |
| `trust cannot convert between an arena pointer and phys@, mmio@ or port@` | `trust` zwischen einem Arena-Zeiger und einem Geräte-Space, in beiden Richtungen |

### Eingeschränkter Modus

Nur mit dem Flag für den eingeschränkten Modus
([Eingeschränkter Modus](#eingeschränkter-modus)).

| Meldung | Ursache |
| --- | --- |
| `trust is not allowed in a run program` | eine `trust`-Umwandlung (in der Zeile von `trust`) |
| `port@, mmio@ and phys@ are not allowed in a run program` | ein Zeigertyp eines Hardware-Space (in der Zeile der Verwendung des Typs) |
| `asm procedures are not allowed in a run program` | ein `asm proc` (in seiner Zeile) |
| `handlers are not allowed in a run program` | ein `handler` (in seiner Zeile) |
| `cpu intrinsics are not allowed in a run program` | ein `cpu.`-Aufruf außer `cpu.pause`, auch ein unbekannter (in der Zeile des Aufrufs) |
| `the built-in statics are not available in a run program` | ein Name, der zu `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap`, `sys_call` oder `sys_index` aufgelöst wird (in der Zeile des Namens) |
| `integer literals cannot become pointers in a run program` | ein Ganzzahl-Literal ungleich null, wo ein Zeiger erwartet wird, Initialisierer eingeschlossen (in der Zeile des Literals) |

### Ziele

Nur für ein anderes Ziel als x86-64 ([Ziele](#ziele)).

| Meldung | Ursache |
| --- | --- |
| `port@ is x86-64 only; this build targets aarch64` | ein Typ `port@` (in der Zeile seiner Verwendung) |
| `guest@ is x86-64 only; this build targets aarch64` | ein Typ `guest@` (in der Zeile seiner Verwendung) |
| `handlers are x86-64 only; this build targets aarch64` | ein `handler` (in seiner Zeile) |
| `atomic.add needs an 8-byte aligned word on aarch64; this one lies at byte 13 of its record` | ein Atomic auf `&place` neben seiner 8-Byte-Grenze, für aarch64 |
| `cpu.rdmsr is x86-64 only; this build targets aarch64` | `cpu.lgdt`, `cpu.lidt`, `cpu.invlpg`, `cpu.cr2`, `cpu.cr3`, `cpu.set_cr3`, `cpu.rdtsc`, `cpu.rdmsr` oder `cpu.wrmsr`, jeweils mit seinem Namen (in der Zeile des Aufrufs) |

Siehe auch: [types.md](types.md) · [declarations.md](declarations.md) ·
[statements.md](statements.md) · [expressions.md](expressions.md)
