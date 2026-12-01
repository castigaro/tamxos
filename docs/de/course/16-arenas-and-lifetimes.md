*Deutsche Fassung von [docs/course/16-arenas-and-lifetimes.md](../../course/16-arenas-and-lifetimes.md); das englische Original ist maßgeblich.*

# Lektion 16 – Arenen und Lebensdauern

**Ziel:** Records nach Bedarf aus einer Arena nehmen, die Arena als Ganzes
leeren, wenn ein Auftrag erledigt ist, und den Checker sicherstellen lassen,
dass kein Zeiger in sie das Leeren überlebt.

Zur Erinnerung: Der Kontext einer Prozedur sagt, wann sie laufen darf
(Lektion 3), der Space eines Zeigers, wo seine Bytes liegen (`@T`,
`frame@T`, Lektion 6), und Lektion 7 hielt einen Stack in einem statischen
Array mit einem Zähler. Arenen kamen mit dem Meilenstein M14 (ADR 0020): Der
Seed `tamxlc` akzeptiert sie, und auf TamXOs brauchen die Programme einen Kernel
aus M14-Quellen.

## Eine Tabelle mit Zähler

TamXL allokiert nie von selbst, und TamXOs hat keinen Heap. Code, der eine
wechselnde Zahl von Records braucht, hält sie in einem statischen Array mit
einem Füllzähler – dem Stack aus Lektion 7 oder den 262144 Syntaxknoten des
Compilers auf TamXOs –, nimmt das nächste freie Element, wenn er eines
braucht, und setzt den Zähler auf 0 zurück, wenn der ganze Auftrag erledigt
ist. Der Compiler tut das zu Beginn jedes Shell-Befehls. Das ist
Bump-Allokation: Ein Element zu nehmen kostet eine Addition, ein einzelnes
freizugeben ist unmöglich, und alle freizugeben kostet einen Store.

Die Gefahr liegt im Leeren. Ein Static, der nach dem Zurücksetzen des Zählers
auf 0 noch einen Zeiger auf ein Element hält, zeigt in die Daten des nächsten
Auftrags, und ein Interrupt-Handler, der die Tabelle durchläuft, während sie
geleert wird, sieht eine halbe alte und eine halbe neue Aufgabe. Bei einem
einfachen Array sieht der Checker keins von beidem: Der Zähler ist eine Zahl
wie jede andere. Eine Arena ist dieselbe Tabelle, so deklariert, dass der
Checker weiß, was sie ist.

## Eine erste Arena

```
-- Lesson 16: a linked list taken from an arena and summed by a helper in any (result: 15005).
record Cell
    value : u64
    next  : cells@Cell
end

arena cells : [Cell; 8] in work         -- room for eight cells, emptied with the lifetime work

-- Puts v in front of the list at head and returns the new head, or 0 when the arena is full.
proc push(head: cells@Cell, v: u64) -> cells@Cell in work
    c = arena.new(cells)
    if c == 0 then return 0 end
    c.value <- v
    c.next <- head
    return c
end

-- The sum of the values in the list at p.
proc sum(p: cells@Cell) -> u64 in any
    var s: u64 = 0
    var c = p
    while c != 0 do
        s <- s + c.value
        c <- c.next
    end
    return s
end

-- Builds a list of up to five cells; the result is its sum times 100 plus the cells taken.
proc build() -> u64 in work
    var head: cells@Cell = 0
    for i in 1 .. 6 do
        c = push(head, i * 10)
        if c == 0 then break end
        head <- c
    end
    if cells[0].value != 10 or head != &cells[arena.used(cells) - 1] then return 1 end
    return sum(head) * 100 + arena.used(cells)
end

proc kmain(u: u64) -> u64 in boot
    return build()
end
```

Die Liste enthält 50, 40, 30, 20 und 10, und fünf Zellen werden genommen:
15000 + 5 = 15005.

- `arena cells : [Cell; 8] in work` deklariert eine Arena: statischen Platz für
  acht `Cell` und einen Füllzähler, beide anfangs null. `work` ist ihre
  **Lebensdauer**. Die erste Arena, die eine Lebensdauer nennt, deklariert
  sie, und weitere Arenen dürfen zur selben gehören. Eine Lebensdauer steht
  dort, wo ein Kontext steht – `proc push(...) in work` – und ist einer: ein
  Kontext neben `boot`, `irq`, `thread` und `any`. `arena` ist seit M14 ein
  Schlüsselwort; verwenden Sie es nicht als Namen.
- `cells@Cell` ist ein Zeiger in die Arena. Der Name der Arena nimmt den Platz
  des Spaces ein, und der Zeiger verhält sich in jedem Ausdruck wie ein
  `@Cell`: `c.value`, `c^`, `c[i]`, `==`, `!=` und der Nullzeiger 0. Er ist
  aber ein eigener Typ: Ein `cells@Cell` ist weder ein `@Cell` noch ein
  Zeiger in eine andere Arena. Ein Record-Feld darf einen halten, wie es
  `next` tut.
- `arena.new(cells)` nimmt das nächste Element, genullt, und gibt seine
  Adresse zurück. `arena.new(cells, n)` nimmt `n` aufeinanderfolgende
  Elemente und gibt das erste zurück. Sind weniger übrig, ist das Ergebnis 0
  und nichts wird genommen. `arena.used(cells)` ist die Zahl der genommenen
  Elemente, ein `u64`.
- `cells[i]` ist ein Element wie bei einem statischen Array, und `&cells[i]`
  ist ein `cells@Cell`. `cells` allein ist kein Wert: `x = cells` ist „arena
  cells cannot be used as a value".

Ändern Sie die Arena in `[Cell; 4]`: Das fünfte `push` findet sie voll und
gibt 0 zurück, `build` behält die vier Zellen, die es hat, und das Ergebnis
ist 10004.

### Wer eine Arena berühren darf

Die Arena gehört zu ihrer Lebensdauer, und daraus folgen drei Regeln.

- Allokation, `arena.used` und `cells[i]` sind nur in Prozeduren `in work`
  erlaubt: „arena cells can only be used in context work".
- Ein Typ, der einen Zeiger in `work` hält – `cells@Cell` und `Cell` selbst,
  weil sein Feld `next` einen hält –, darf nur in Prozeduren `in work` und
  `in any` der Typ eines Parameters, eines Ergebnisses, einer lokalen
  Variablen oder eines Ausdrucks sein. Setzen Sie `var p: cells@Cell = 0` in
  `kmain`: „a pointer into lifetime work cannot be used in context boot".
  Darum gibt `build` eine Zahl zurück.
- Eine Prozedur `in work` darf Prozeduren `in work` und `in any` aufrufen, und
  Prozeduren `in boot` und `in thread` dürfen sie aufrufen. `irq`- und
  `any`-Prozeduren dürfen es nicht: Deklarieren Sie `build` als `in any`, und
  der Aufruf von `push` ist „cannot call 'push' (context work) from context
  any".

`sum` ist `in any`. Es nimmt eine Liste und durchläuft sie, kann aber nicht
allokieren und erreicht keine Liste, wenn ihm nicht eine `work`-Prozedur eine
reicht. Ein Zeigerziel zählt nicht als Halten: Ein `@Cell` hält keinen Zeiger
in `work`, auch wenn die `Cell`, auf die es zeigt, einen hält.

## Eine Arena leeren

`arena.reset(work)` leert alle Arenen der Lebensdauer `work` auf einmal: Die
Zähler gehen auf 0, und das nächste `arena.new` gibt denselben Speicher
wieder aus, genullt. Es ist eine Anweisung ohne Wert und nur in
`thread`- und `boot`-Prozeduren erlaubt („arena.reset can only be used in
context thread or boot").

Keine der beiden Prozedurarten kann einen Zeiger in eine Lebensdauer halten,
und keine Prozedur `in work` kann sie aufrufen. Wenn also eine
`thread`-Prozedur `work` zurücksetzt, sind alle Prozeduren zurückgekehrt, die
einen solchen Zeiger halten könnten. Seit M14 darf eine `boot`-Prozedur auch
eine `thread`-Prozedur aufrufen, sodass `kmain` den Auftrag starten kann.

### Wurzeln

Ein Static, dessen Typ einen Zeiger in eine Lebensdauer hält, ist eine
**Wurzel** (Root) dieser Lebensdauer: `static first : words@Word`, ein
statischer Record mit einem solchen Feld, ein Array solcher Zeiger. Eine
Wurzel behält Ergebnisse zwischen den Aufrufen eines Auftrags, ohne sie
herumzureichen, und drei Regeln machen das sicher:

- Sie wird nur in Prozeduren ihrer Lebensdauer genannt („static first holds
  pointers into lifetime command and can only be used in context command");
- sie bekommt keinen Initialisierer („a root of lifetime command takes no
  initializer");
- `arena.reset` nullt jede Wurzel der Lebensdauer vollständig, bevor es die
  Arenen leert, sodass die Wurzel nach einem Reset 0 ist und nie ein Zeiger
  in wiederverwendeten Speicher.

```
-- Lesson 16: three command lines split into words in two arenas that a thread procedure empties before each command (result: 104424226).
record Word
    bytes : text@u8                     -- the word's own copy of its bytes
    len   : u64
    next  : words@Word
end

arena words : [Word; 16] in command
arena text : [u8; 64] in command

static first : words@Word               -- a root: the words of the current command, the last one first

-- Puts a copy of the word s.bytes[from .. to] in front of the list; false when an arena is full.
proc add_word(s: str, from: u64, to: u64) -> bool in command
    n = to - from
    w = arena.new(words)
    b = arena.new(text, n)
    if w == 0 or b == 0 then return false end
    mem.copy(b, &s.bytes[from], n)
    w.bytes <- b
    w.len <- n
    w.next <- first
    first <- w
    return true
end

-- Splits s at spaces; false when an arena ran full.
proc split(s: str) -> bool in command
    var start: u64 = 0
    for i in 0 .. s.len + 1 do
        if i == s.len or s.bytes[i] == ' ' then
            if i > start then
                if not add_word(s, start, i) then return false end
            end
            start <- i + 1
        end
    end
    return true
end

-- The number of words in the list of the current command.
proc word_count() -> u64 in command
    var n: u64 = 0
    var w = first
    while w != 0 do
        n <- n + 1
        w <- w.next
    end
    return n
end

-- True when both arenas are empty and the root is cleared.
proc fresh() -> bool in command
    return first == 0 and arena.used(words) == 0 and arena.used(text) == 0
end

-- The bytes taken from the arena text.
proc text_used() -> u64 in command
    return arena.used(text)
end

-- Runs one command line: empties the lifetime, splits the line, returns words * 100 plus the bytes copied.
proc command_run(line: str) -> u64 in thread
    arena.reset(command)
    if not fresh() then return 999 end
    if not split(line) then return 0 end
    return word_count() * 100 + text_used()
end

proc kmain(u: u64) -> u64 in boot
    a = command_run("help")
    b = command_run("write notes.txt hello world")
    c = command_run("run   course/16-commands.tmxl")
    return a * 1000000 + b * 1000 + c
end
```

Das ist die Form des Compilers auf TamXOs im Kleinen: Eine
`thread`-Prozedur beginnt jeden Befehl mit einem Reset, und alles, was der
Befehl aufbaut, liegt in den Arenen einer Lebensdauer. `help` ist ein Wort
von 4 Bytes (104), die `write`-Zeile vier Wörter mit 24 Bytes (424), die
`run`-Zeile zwei Wörter mit 26 Bytes (226) – die zusätzlichen Leerzeichen
werden übersprungen.

- Beide Arenen gehören zu `command`, daher leert ein Reset beide, und `Word`
  darf Zeiger in beide halten: Ein Typ darf Zeiger in nur eine Lebensdauer
  halten, aber in beliebig viele ihrer Arenen.
- `command_run` kann die Wurzel und die Zähler nicht selbst lesen und fragt
  deshalb `fresh`, `word_count` und `text_used`, die `in command` laufen.
  Ersetzen Sie `text_used()` durch `arena.used(text)` in Zeile 67:

```
error: ../docs/course/examples/16-commands.tmxl:67: arena text can only be used in context command
```

Löschen Sie die Zeile `arena.reset(command)`, und der zweite Befehl findet
das Wort des ersten: `fresh` schlägt fehl, und das Ergebnis ist 104999999.
Löschen Sie auch die Prüfung von `fresh`, und die Wörter häufen sich – fünf
Wörter und 28 Bytes beim zweiten Befehl, sieben und 54 beim dritten:
104528754.

### Einen Zeiger an @T übergeben

`mem.copy(b, &s.bytes[from], n)` übergibt `b`, ein `text@u8`, wo `mem.copy`
ein `@u8` erwartet. Ein `A@T` an einen Parameter vom Typ `@T` zu übergeben ist
erlaubt – `mem.copy`, `sys.write` und Helfer wie die aus Lektion 15 nehmen ein
`@u8` und bedienen jede Lebensdauer –, aber der Aufgerufene sieht einen
einfachen Zeiger, den er in einem einfachen Static über den Reset hinaus
behalten könnte. Der Checker kann ihm dorthin nicht folgen und zählt deshalb
jedes solche Argument, wie er `frame@`-Zeiger zählt, die an `@T` übergeben
werden. `tamxlc build` und die Shell-Befehle `check` und `build` geben die Zahl
aus, wenn sie nicht 0 ist:

```
tamxos:/# check course/16-commands.tmxl
checked: 7 procedures, 11 statics, 0 trust casts
checker: 1 arena pointers handed to mem@ parameters
```

Die elf Statics sind die zwei je Arena (ihr Zähler und ihre Elemente), die
Wurzel und die sechs Built-ins. Nur Argumente zählen als Übergabe: Einen
Arena-Zeiger als `@T` zu speichern oder zurückzugeben ist ein Fehler.

## Was der Checker ablehnt

Jede Zeile unten ist eine Änderung an `16-commands.tmxl`:

| Änderung | Meldung |
| --- | --- |
| `if first != 0 then return 999 end` in `command_run` statt des Aufrufs von `fresh` | `static first holds pointers into lifetime command and can only be used in context command` |
| `arena.reset(command)` in `split` verschoben | `arena.reset can only be used in context thread or boot` |
| `static keep : @Word` und `keep <- w` in `add_word` | `expected @Word, found words@Word` |
| `static first : words@Word = 0` | `a root of lifetime command takes no initializer` |
| `var w: words@Word = 0` in `kmain` | `a pointer into lifetime command cannot be used in context boot` |
| `word_count` als `in any` deklariert | `static first holds pointers into lifetime command and can only be used in context command` |

Ein paar weitere gehören zu den Deklarationen. Eine Arena braucht mindestens
ein Element und kann keine `secret`-Elemente halten. Ein Typ hält höchstens
Zeiger in eine Lebensdauer: Mit `arena marks : [u64; 4] in session` ist ein
Record `Pair` mit den Feldern `w : words@Word` und `m : marks@u64` „type Pair
holds pointers into two lifetimes", und `arena cache : [Word; 4] in session`
ist „arena cache of lifetime session cannot hold pointers into lifetime
command". Lebensdauern verschachteln sich nicht: Eine Tabelle, die innerhalb
eines Befehls mehrmals geleert wird, bleibt ein einfaches Array mit Zähler.

## Warum irq- und any-Code draußen bleiben

Ein Interrupt kann jederzeit eintreffen – während `arena.new` zwischen Lesen
und Erhöhen des Zählers steht oder während eine `thread`-Prozedur die
Lebensdauer zurücksetzt. Könnte ein Handler allokieren, bräuchte der Zähler
ein Lock, und der Reset müsste auf den Handler warten. Die Regeln machen
beides überflüssig: Eine `irq`-Prozedur kann weder in eine Lebensdauer
aufrufen noch einen ihrer Zeiger halten, und da `any`-Prozeduren aus Handlern
aufgerufen werden dürfen, können auch sie nicht in eine Lebensdauer aufrufen.
Der Codegenerator erzeugt `arena.new` und `arena.reset` daher als einige
wenige einfache Befehle, ohne `cli` und ohne Prüfung zur Laufzeit.

Zusammengenommen kann ein Zeiger in `work` nur an drei Orten leben: in lokalen
Variablen von `work`- und `any`-Prozeduren, die alle zurückgekehrt sind, wenn
der Reset läuft, im Speicher der Arenen von `work`, den nach dem Reset
niemand erreichen kann, bis `arena.new` ihn wieder genullt ausgibt, und in den
Wurzeln von `work`, die der Reset nullt.

Arenen brauchen kein `trust` und sind im eingeschränkten Modus von `run`
erlaubt (Lektion 15); jeder Zugriff über einen Arena-Zeiger oder auf ein
Element bekommt dieselbe Grenzprüfung wie ein Zugriff über ein `@T` oder auf
ein Element eines statischen Arrays.

## Zum Ausprobieren

- Schreiben Sie in `16-list.tmxl` `a = build()` vor `return build()` in `kmain`.
  Die erste Liste behält ihre fünf Zellen, die zweite bekommt die drei, die
  übrig sind – 30, 20 und 10 –, und das Ergebnis ist 6008. Setzen Sie
  `arena.reset(work)` zwischen die beiden Aufrufe, und die zweite Liste
  beginnt wieder bei `cells[0]`: 15005.
- Fügen Sie in `16-commands.tmxl` einen Helfer `count_e(p: @u8, n: u64) -> u64 in
  any` hinzu, der die `e`-Bytes ab `p` zählt, und rufen Sie ihn in
  `word_count` für jedes Wort mit `count_e(w.bytes, w.len)` auf. Das `check`
  der Shell gibt jetzt 2 aus: Die Zahl zählt einmal je Argument im Quelltext,
  nicht einmal je Aufruf zur Laufzeit.

## Übungen

**16.1** Deklarieren Sie `arena nums : [u64; 10] in job` und schreiben Sie
`take(n: u64) -> u64 in job`, das mit einem `arena.new` `n` Zahlen nimmt,
prüft, dass jede 0 ist, sie mit 1 bis `n` füllt und `n` zurückgibt – oder 0,
wenn die Arena voll ist oder eine Zahl nicht 0 war –, und
`total() -> u64 in job`, die Summe aller bisher genommenen Zahlen. Nehmen Sie
in `kmain` 3, 4, 5 und 3 Zahlen, setzen Sie die Lebensdauer zurück und nehmen
Sie 9. Geben Sie die fünf Ergebnisse als fünf Dezimalziffern zurück, gefolgt
von `total()` als zwei weitere. Erwartetes Ergebnis: 3403945.

**16.2** Ein binärer Suchbaum aus Buchstaben: ein Record `Node` mit einem
`key : u8` und `left`- und `right`-Zeigern in die Arena
`nodes : [Node; 32] in tree` und seinem ersten Knoten in einer Wurzel
`static top : nodes@Node`. Schreiben Sie `insert(k: u8) -> bool in tree` (ein
Schlüssel, der schon im Baum ist, wird nicht noch einmal eingefügt; false,
wenn die Arena voll ist), `depth(n: nodes@Node) -> u64 in any` (die Zahl der
Ebenen, 0 für 0) und eine `thread`-Prozedur `load(w: str) -> u64`, die die
Lebensdauer leert, prüft, dass `top` 0 ist und kein Knoten genommen ist, die
Bytes von `w` der Reihe nach einfügt und die Tiefe mal 100 plus die
genommenen Knoten zurückgibt. Geben Sie die Ergebnisse für `"TamXL"`,
`"tamxos"` und `"arena"` als drei Dreiergruppen von Ziffern zurück.
Erwartetes Ergebnis: 405506404.

**16.3** Dieses Programm kompiliert nicht:

```
-- Exercise 16.3 as given: it does not compile.
record Entry
    name : names@u8
    len  : u64
    next : entries@Entry
end

arena entries : [Entry; 8] in table
arena names : [u8; 128] in table

static newest : entries@Entry = 0       -- the entry added last
static last_name : @u8                  -- the bytes of the name added last

-- Adds a copy of s to the table; false when it is full.
proc add(s: str) -> bool in table
    e = arena.new(entries)
    b = arena.new(names, s.len)
    if e == 0 or b == 0 then return false end
    mem.copy(b, &s.bytes[0], s.len)
    e.name <- b
    e.len <- s.len
    e.next <- newest
    newest <- e
    last_name <- b
    return true
end

-- The total length of all names in the table.
proc total() -> u64 in any
    var n: u64 = 0
    var e = newest
    while e != 0 do
        n <- n + e.len
        e <- e.next
    end
    return n
end

-- Empties the table.
proc clear() in table
    arena.reset(table)
end

proc kmain(u: u64) -> u64 in boot
    add("alpha")
    add("beta")
    a = total()
    clear()
    add("gamma")
    return a * 100 + total() + arena.used(entries)
end
```

Der Checker meldet jeweils einen Fehler. Notieren Sie jede Meldung und die
Regel dahinter und beheben Sie das Programm mit den kleinsten Änderungen, bis
es läuft; behalten Sie `last_name` und geben Sie ihm den Typ, den es braucht.
Erwartetes Ergebnis: 906.

Lösungen: [Anhang](appendix-solutions.md#lektion-16).

Siehe auch: [declarations.md](../language/declarations.md#arena) ·
[types.md](../language/types.md#arenen-und-lebensdauern) ·
[checker.md](../language/checker.md#arenen-und-lebensdauern) ·
[intrinsics.md](../language/intrinsics.md#arena) ·
[codegen.md](../language/codegen.md#arenen) ·
`docs/decisions/0020-arenas.md` · `docs/kernel/m14-design.md`
