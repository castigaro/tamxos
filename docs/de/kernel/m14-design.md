*Deutsche Fassung von [docs/kernel/m14-design.md](../../kernel/m14-design.md); das englische Original ist maßgeblich.*

# M14-Entwurf – Arenen

M14 fügt beiden Compilern Arenen mit Lebensdauern hinzu (ADR 0020) und
stellt die eigenen Tabellen des Compilers um. Diese Seite ist der Vertrag
zwischen dem Seed (Agent A), dem Port (Agent B), der Umstellung des
Kernels (Agent C) und der Dokumentation (Agent D).

## Syntax (A und B)

- Neues Schlüsselwort `arena`, das 39., nach `type`.
- Deklaration auf oberster Ebene: `arena NAME : [T; N] in L`. `N` ist ein
  konstanter Ausdruck von mindestens 1; `T` ist jeder Typ mit einer Größe
  außer einem `secret`-Typ. `L` ist ein Bezeichner außer `boot`, `irq`,
  `thread` und `any`; die erste Arena, die `L` nennt, deklariert die
  Lebensdauer. Arena-Namen und Lebensdauer-Namen sind globale Namen wie
  Statics und Prozeduren (ein Konflikt ist der übliche Fehler „already
  declared“).
- Typen: `NAME@T`, wobei `NAME` eine Arena ist. Der Parser nimmt in einem
  Typ jeden Bezeichner vor `@` an; `mem`, `port`, `mmio`, `phys` und
  `frame` bleiben die eingebauten Spaces, jeder andere Name muss eine
  Arena sein („unknown space 'x'“).
- Kontexte: Nach `in` (Prozeduren und Prozedurtypen) wird neben `boot`,
  `irq`, `thread` und `any` ein Lebensdauer-Name angenommen; jeder andere
  Name ist „unknown context 'x'“. Lebensdauern dürfen vor der Arena
  benutzt werden, die sie deklariert.
- Intrinsics, geschrieben wie `cpu.` und `mem.`: `arena.new(A)` und
  `arena.new(A, n)` sind Ausdrücke vom Typ `A@T`; `arena.used(A)` ist ein
  `u64`; `arena.reset(L)` ist ein Aufruf auf Anweisungsebene ohne Wert.
  `A` muss eine Arena nennen, `L` eine Lebensdauer; `n` darf jeden
  Ganzzahltyp haben.
- Places: `A[i]` ist ein Element wie das eines statischen Arrays (jeder
  ganzzahlige Index); `&A[i]` hat den Typ `A@T`, `&A[i].f` den Typ `A@F`.
  Ein Arena-Name ist für sich allein kein Wert.

## Prüfer (A und B)

Ein Typ **hält einen Zeiger in L**, wenn er `A@T` für eine Arena `A` von
`L` ist oder ein Record, eine Union oder ein Array, dessen Felder,
Fall-Payloads oder Elemente einen halten. Zeigerziele und Prozedurtypen
zählen nicht.

1. Arena-Zeiger verhalten sich in jeder Form wie `@T`: `p^`, `p[i]`,
   `p.f`, `&`, `==`/`!=`, das Literal `0`, Operanden von `match` und
   `is`, Argumente von `mem.copy` und `mem.set`. `A@T`, `B@T`, `@T` und
   `frame@T` sind vier verschiedene Typen.
2. Ein `A@T` an einen Parameter vom Typ `@T` zu übergeben ist erlaubt und
   wird wie die Übergabe von `frame@` gezählt; `tamxlc build` gibt nach
   der `frame@`-Zeile
   `checker: N arena pointers handed to mem@ parameters` aus, wenn
   N > 0 ist, und die Shell-Befehle `check` und `build` geben denselben
   Satz aus.
3. `trust` konvertiert Arena-Zeiger von und zu `u64` und anderen
   `mem`-Zeigern (gezählt wie jedes `trust`); zwischen einem Arena-Zeiger
   und einem `phys@`-, `mmio@`- oder `port@`-Typ wird es in beiden
   Richtungen verweigert:
   „trust cannot convert between an arena pointer and phys@, mmio@ or port@“.
4. Aufrufe: `callable_from(callee, caller)` ist wahr, wenn der Aufgerufene
   `any` ist, wenn beide Kontexte gleich sind, wenn der Aufgerufene
   `thread` und der Aufrufer `boot` ist oder wenn der Aufgerufene eine
   Lebensdauer und der Aufrufer `boot` oder `thread` ist. Es gilt die
   vorhandene Meldung („cannot call 'f' (context compile) from context
   any“).
5. Ein Parameter, ein Ergebnis, ein Lokal oder ein Ausdruck, dessen Typ
   einen Zeiger in `L` hält, ist nur in Prozeduren `in L` und `in any`
   erlaubt:
   „a pointer into lifetime L cannot be used in context C“.
   `sizeof(T)` ist ausgenommen.
6. `arena.new`, `arena.used` und `A[i]` sind nur in Prozeduren `in L` für
   die Lebensdauer der Arena erlaubt:
   „arena A can only be used in context L“.
7. Ein Static, dessen Typ einen Zeiger in `L` hält, ist eine **Wurzel**
   von `L`. Es bekommt keinen Initialisierer („a root of lifetime L takes
   no initializer“) und darf nur in Prozeduren `in L` genannt werden:
   „static s holds pointers into lifetime L and can only be used in context L“.
8. `arena.reset(L)` ist nur in `thread`- und `boot`-Prozeduren erlaubt:
   „arena.reset can only be used in context thread or boot“.
9. Ein Typ darf Zeiger in höchstens eine Lebensdauer halten und der
   Elementtyp einer Arena nur in die eigene Lebensdauer der Arena:
   „type T holds pointers into two lifetimes“ und
   „arena A of lifetime L cannot hold pointers into lifetime M“
   (geprüft, wo der Record, die Union, die Arena oder das Static
   deklariert wird).
10. Der eingeschränkte Modus (`run`) erlaubt Arenen; Zugriffe über
    Arena-Zeiger bekommen die Sandbox-Prüfungen von `mem@`-Zugriffen.

Der Seed legt den genauen Wortlaut aller weiteren Meldungen fest, die er
braucht (eine als Wert benutzte Arena, eine Nicht-Arena an `arena.new`,
eine Nicht-Lebensdauer an `arena.reset`, eine Deklaration, die kein Array
ist), und meldet sie; der Port benutzt denselben Text.

## Code-Generierung (A legt die Sequenzen fest, B übernimmt sie)

- Layout: Eine Arena belegt an ihrer Deklarationsstelle zwei
  nullgefüllte Statics, den Zähler `A.used` (`u64`) und danach die
  Elemente `A` (`[T; N]`), jedes platziert wie jedes nullgefüllte Static.
  Die Map führt beide Namen.
- `arena.new(A, n)`: Ist `n <= N - used`, ist das Ergebnis die Adresse des
  Elements `used`, der Zähler wächst um `n`, und die `n * sizeof(T)` Bytes
  werden mit `rep stosb` genullt; sonst ist das Ergebnis 0, und der Zähler
  bleibt. `arena.new(A)` ist dasselbe mit `n = 1`. Kein Schutz gegen
  Interrupts: Kein Interrupt-Handler kann eine Arena erreichen (ADR 0020).
- `arena.used(A)` lädt den Zähler.
- `arena.reset(L)` nullt jede Wurzel von `L` vollständig, in der
  Reihenfolge der Statics, und setzt dann den Zähler jeder Arena von `L`
  auf 0, in Deklarationsreihenfolge.
- Der Agent des Seeds meldet die genauen Befehlssequenzen als nummerierte
  Interpretationen; der Port bildet sie Byte für Byte nach.

## Tests

- A: Lexer- und Parser-Tests für jede Form, Prüfer-Tests für jede Regel
  und Meldung oben, Host-Tests (Allokation, eine volle Arena, die 0
  liefert, genullter Speicher nach einem Reset, vom Reset geleerte
  Wurzeln, `&A[i]`, an `@T` übergebene Arena-Zeiger, eine Arena in einem
  eingeschränkten Programm im Stil von `run`) und die Code-Bytes der drei
  Sequenzen.
- B: dieselben Regeln in `kernel/tamxl/tests/check_test.tmxl`, der Code in
  `gen_test.tmxl` und der Differenzvergleich gegen den Seed über die neuen
  Testprogramme (`gdiff.py` aus dem Scratchpad vergleicht mit `genref`
  eine ganze Wurzel; frühere Runden benutzten es für `kernel/main.tmxl`).

## Umstellung des Kernels (Agent C, nach A und B)

- Lebensdauer `compile`. Jede Tabelle des Compilers, die nur zu Beginn
  eines Shell-Befehls geleert wird (String-Bytes, Namen, Knoten des
  Syntaxbaums, Quelltexte und Dateien, Blobs, Tabellen des Prüfers,
  Typen, …), wird eine Arena von `compile`; die handgeschriebenen Zähler
  und ihre Resets entfallen. Tabellen, die innerhalb eines Befehls geleert
  werden (je Datei, je Prozedur, je Zeile), bleiben einfache Arrays; der
  Bericht führt beide Gruppen mit Begründungen auf.
- Eine `thread`-Prozedur in `kernel/tamxl/build.tmxl` beginnt jeden Befehl
  des Compilers: `arena.reset(compile)` plus die Resets der einfachen
  Tabellen. Die Shell-Befehle `parse`, `check`, `build`, `run` und `test`
  rufen sie zuerst auf. Die Prozeduren des Compilers wechseln von `in any`
  zu `in compile`, wo die Regeln es verlangen; Prozeduren, die als Werte
  von `in any`-Prozedurtypen benutzt oder aus `irq`-Code erreicht werden,
  bleiben `any`.
- Der Weg von der Hauptschleife zur Shell wird `thread`: die Prozeduren
  der Shell-Befehle, die Zeilenbehandlung der Shell, der Code der
  SSH-Sitzung und der Code des Desktop-Terminals, die dorthin führen, mit
  den Prozedurtypen, über die sie aufgerufen werden. `kmain` bleibt `boot`
  und ruft sie auf.
- Die Host-Tests unter `kernel/tamxl/tests/` ziehen nach: Hilfsprozeduren,
  die den Compiler zurücksetzen, werden `thread`-Prozeduren und sehen sich
  Ergebnisse über `compile`-Prozeduren an.
- Bericht: neu gelabelte Prozeduren je Kontext, umgestellte und behaltene
  Tabellen, hinzugefügte oder entfernte `trust`, jede Zurückweisung, die
  der Prüfer während der Umstellung auslöste, und ob sie eine echte Flucht
  war, geänderte Zeilen, Image-Größe und Zeiten der Host-Tests vorher und
  nachher. `front_test.tmxl` hat Deklarationszahlen von `tcp.tmxl` und
  `ssh.tmxl` fest eingetragen; bei Bedarf anpassen.
- Beide Compiler müssen den umgestellten Kernel Byte für Byte gleich
  bauen.

## Dokumentation (Agent D)

Handbuch: `declarations.md` (Arena), `types.md` (Arena-Zeiger,
Lebensdauern; der Satz, dass Arenen nicht Teil der Sprache sind,
entfällt), `checker.md` (Regeln und Meldungen), `codegen.md` (Layout und
Sequenzen), `intrinsics.md` (`arena.`), `grammar.md`, `lexical.md`
(Schlüsselwort 39), `overview.md`, `tooling.md` (die neue Zählzeile).
Kurs: Lektion 16 „Arenen und Lebensdauern“ mit Beispielen und Übungen,
deren Lösungen in den Anhang gehen, wobei jedes Beispiel mit seinem
angegebenen Ergebnis kompiliert. Deutsche Seiten unter `docs/de/` für all
das.

## Lead

Deployt, führt die Server-Suite aus, misst, schreibt den Roadmap-Eintrag
mit der Antwort auf die Forschungsfrage und die deutsche Roadmap.
