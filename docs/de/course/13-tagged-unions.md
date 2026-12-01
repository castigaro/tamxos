*Deutsche Fassung von [docs/course/13-tagged-unions.md](../../course/13-tagged-unions.md); das englische Original ist maßgeblich.*

# Lektion 13 – Tagged Unions und match

**Ziel:** eine Art-Nummer samt Feldern, die nur manchmal etwas bedeuten,
durch eine `union` ersetzen, sie mit einem Literal schreiben, mit `match` und
`is` lesen und den Compiler jedes `match` finden lassen, das einen Fall
vergisst.

Zur Erinnerung: Das Ergebnis eines Programms ist der Rückgabewert von
`proc kmain(u: u64) -> u64 in boot` (Lektion 1); Records und Zeiger stehen in
Lektion 6, Arrays in Lektion 7. Unions kamen mit dem Meilenstein M9 (ADR
0014): Der Seed `tamxlc` akzeptiert sie, und auf TamXOs brauchen die Programme
einen aus M9-Quellen gebauten Kernel.

## Eine Art und ihre Felder

Lektion 11 hält ein Token in zwei Feldern von `Calc`: `tok : u64` enthält
eine der Arten `CALC_END` ... `CALC_BAD`, und `num : i64` bedeutet nur dann
etwas, wenn `tok` gleich `CALC_NUM` ist. Der Kernel tut dasselbe an vielen
Stellen – statische Initialisierer, die scp-Sitzung, TCP-Verbindungen –, und
der Compiler sieht nur Ganzzahlen. Nichts verhindert `tok <- 42` oder ein
Lesen von `num` nach einem `CALC_PLUS`-Token, und eine `if`-Kette, die eine
Art vergisst, läuft kommentarlos durch; als Übung 11.1 `CALC_PERCENT`
hinzufügte, war es Ihre Aufgabe, jede Kette zu finden. Eine Tagged Union hält
die Art und ihren Payload an einer Stelle, und der Checker weiß, welcher
Payload zu welcher Art gehört.

## Eine erste Union

```
-- Lesson 13: input events as a union in a static array, applied to a cursor with match (result: 3722).
union Event
    Key  : u8                     -- tag 0: a key was pressed
    Move : i64                    -- tag 1: the cursor moved by dx
    Tick                          -- tag 2: a timer tick
    Quit                          -- tag 3: stop reading events
end

record Cursor
    x     : i64
    keys  : u64
    ticks : u64
    last  : u8
end

static events : [Event; 8]
static cur : Cursor

-- Applies one event to the cursor; false for Quit, which ends the loop.
proc cursor_apply(c: @Cursor, e: @Event) -> bool in any
    match e
    case Key(k) then
        c.keys <- c.keys + 1
        c.last <- k
    case Move(dx) then c.x <- c.x + dx
    case Tick then c.ticks <- c.ticks + 1
    case Quit then return false
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    events[0] <- Event.Move(40)
    events[1] <- Event.Key('j')
    events[2] <- Event.Tick
    events[3] <- Event.Move(-3)
    events[4] <- Event.Key('k')
    events[5] <- Event.Tick
    events[6] <- Event.Quit
    events[7] <- Event.Key('x')       -- never applied: Quit comes first
    var n: u64 = 0
    while n < 8 and cursor_apply(&cur, &events[n]) do n <- n + 1 end
    if n != 6 or cur.last != 'k' then return 1 end
    return cur.x as u64 * 100 + cur.keys * 10 + cur.ticks
end
```

Der Cursor bewegt sich um 40 und -3 auf 37, sieht zwei Tasten und zwei Ticks
und hält bei `Quit` in Element 6 an: 3700 + 20 + 2 = 3722.

### Deklarieren

- Ein Fall ist ein Name mit einem optionalen `: type` für seinen Payload.
  Fallnamen sind je Union eindeutig und brauchen daher kein Modulpräfix.
- Der Tag, der Index des Falls in Deklarationsreihenfolge, ist ein `u64` bei
  Offset 0, der Payload ein Wort bei Offset 8 (auch für ein `u8`):
  `sizeof(Event)` ist 16. Eine Union ohne Payloads besteht nur aus dem Tag,
  8 Bytes.
- Ein Payload ist ein Werttyp (Ganzzahl, `bool`, Zeiger, `str`, Prozedur);
  ein Record ergibt „union payloads must be value types; use a pointer“.
- Wie ein Record lebt eine Union nur im Speicher und kann nicht als Ganzes
  übergeben, zurückgegeben, mit `=` gebunden, verglichen oder zugewiesen
  werden; Prozeduren nehmen `@Event`. Ein Static oder ein `var e: Event`
  beginnt mit Nullen, das ist der erste Fall mit einem Payload von null, hier
  `Key(0)`.

### Schreiben

`events[0] <- Event.Move(40)` ist ein Union-Literal: die Union, der Fall und
der Payload; `Event.Tick` hat keinen. Ein Literal ist die einzige Möglichkeit,
einer Union einen Wert zu geben, und es speichert Payload und Tag zusammen.
Im Folgenden ist `ev` ein beliebiger Platz vom Typ `Event`.

- Ein Literal darf nur rechts von `<-` zu einem Platz derselben Union stehen.
  `e = Event.Tick` oder ein Literal als Argument oder nach `return` ergibt
  „a union value can only be assigned to a place of its type“; `ev <- other`
  ergibt „records and arrays cannot be assigned as a whole“.
- `Event.Key` ergibt „case 'Key' takes a payload“, `Event.Tick(1)` „case
  'Tick' takes no payload“, `Event.Jump` „union 'Event' has no case 'Jump'“
  und `Event.Key(300)` „literal 300 does not fit u8“.

### Lesen mit match und is

- `match e` nimmt einen Union-Platz (`ev`, `events[i]`, `c.tok`, `p^`) oder
  einen Zeiger darauf, etwa `e: @Event`. Der erste Zweig, dessen Fall dem Tag
  entspricht, läuft; es gibt kein Durchfallen.
- `case Key(k)` bindet den Payload an `k`, eine unveränderliche lokale
  Variable vom Typ des Payloads (hier `u8`, für `dx` `i64`), die nur in ihrem
  Zweig existiert. Sie ist eine Kopie, der Zweig darf also die Union
  überschreiben, die er prüft.
- Ein Fall ohne Payload kann nichts binden (`case Tick(t)` ergibt „case
  'Tick' has no payload to bind“); ein Fall mit Payload darf ihn ungebunden
  lassen. Ein zweiter Zweig für einen Fall ergibt „case 'Key' is matched
  twice“. Eine Prozedur mit Ergebnis endet weiterhin mit einem `return`: Der
  Checker kann nicht erkennen, ob jeder Zweig zurückkehrt.
- `ev is Quit` ist ein `bool`, der den Tag prüft, mit denselben Operanden wie
  `match`. Es bindet wie `as`, enger als `not`: `not ev is Quit` ist
  `(not ev) is Quit`, „a value is needed here, found Event“; schreiben Sie
  `not (ev is Quit)`. Eine solche Prüfung für einen Payload gibt es nicht:
  `ev.Key` ergibt „payloads are read with match“.

### Jeder Fall, sonst

Ohne `else` muss ein `match` jeden Fall nennen. Löschen Sie die Zeile des
`Tick`-Zweigs und führen Sie die Datei erneut aus:

```
error: ../docs/course/examples/13-events.tmxl:21: match does not cover case 'Tick'
```

Zeile 21 ist das `match`, und der erste fehlende Fall wird genannt. Das ist
die Prüfung, die den `if`-Ketten fehlte: Ein neuer Fall wie `Resize : u64`
stoppt den Build an jedem `match` ohne `else`, bis er behandelt ist.

`else` nimmt die Fälle ohne Zweig (`limit_allows` unten); sind keine übrig,
ergibt es „else is unreachable: every case is covered“. Ein später
hinzugefügter Fall landet stillschweigend in `else`; heben Sie sich `else`
also für „alles Übrige“ auf.

## Wo Unions leben

```
-- Lesson 13: a union with a pointer payload in record fields of an array, a local union passed with &, is and else (result: 224).
record Range
    lo : u64
    hi : u64
end

union Limit
    Free                          -- tag 0: any value; a zeroed Limit holds this case
    Max    : u64                  -- tag 1: at most this value
    Within : @Range               -- tag 2: a range is two words, so the payload points to one
end

record Setting
    name  : str
    limit : Limit                 -- tag at offset 8, payload at offset 16
end

static settings : [Setting; 3]
static ports : Range

-- True when the limit allows the value.
proc limit_allows(l: @Limit, v: u64) -> bool in any
    match l
    case Max(m) then return v <= m
    case Within(r) then return v >= r.lo and v <= r.hi
    else return true
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    ports.lo <- 1024
    ports.hi <- 65535
    settings[0].name <- "volume"
    settings[0].limit <- Limit.Max(11)
    settings[1].name <- "port"
    settings[1].limit <- Limit.Within(&ports)
    settings[2].name <- "title"               -- its limit stays zeroed: Free
    if not (settings[2].limit is Free) then return 1 end
    var allowed: u64 = 0
    for i in 0 .. 3 do
        if limit_allows(&settings[i].limit, 2222) then allowed <- allowed + 1 end
    end
    var probe: Limit                          -- a local union starts zeroed too
    probe <- Limit.Max(2000)
    if limit_allows(&probe, 2222) then return 2 end
    return allowed * 100 + sizeof(Setting)
end
```

Der Port und der Titel erlauben 2222, die Lautstärke nicht; ein `Setting`
besteht aus einem `str` und einem `Limit`, 24 Bytes: 200 + 24 = 224.

- **Felder und Arrays.** `settings[i].limit` ist ein Platz wie jeder andere,
  und `&settings[i].limit` ist das `@Limit`, das `limit_allows` nimmt.
- **Lokale Variablen.** `match probe` und `probe is Max` arbeiten auf der
  lokalen Variable selbst; eine Prozedur erhält `&probe`, ein `frame@Limit`
  für einen `@Limit`-Parameter.
- **Ausgabeparameter.** Eine Union kann nicht zurückgegeben werden; eine
  Prozedur, die eine füllt, nimmt daher `out: @Limit` und schreibt
  `out^ <- Limit.Max(5)` (Lektion 6).
- **Payloads, die größer als ein Wort sind.** Ein Bereich braucht zwei Wörter,
  ein Payload hat eines, also speichert `Within : @Range` einen Zeiger, und
  `case Within(r)` bindet ihn. Der Bereich muss so lange leben wie die Union –
  `ports` ist ein Static. Für ein lokales `var mine: Range` ist `&mine` ein
  `frame@Range`, und `Limit.Within(&mine)` ergibt „expected @Range, found
  frame@Range“. Hinter einem Zeiger darf eine Union auf sich selbst
  verweisen: `Neg : @Expr` in Übung 13.1.

## Zwei kürzere Formen

Seit M10 können Fälle mit gleichem Rumpf in einem Zweig stehen, `case Tick,
Quit then`; ein solcher Zweig kann keinen Payload binden, weil die Payloads
verschieden sein könnten. Und wo geradliniger Code einen Payload braucht,
bindet `if log[1] is Click(pos) then ... end` ihn für den Zweig (auch in
`elif`); die Bindungsform ist nur als vollständige Bedingung von `if` oder
`elif` erlaubt. `examples/13-forms.tmxl` benutzt beide:

```ml
-- Lesson 13: several cases in one arm and the is-binding (result: 337).
union Event
    Key   : u64
    Click : u64
    Tick
    Quit
end

static log : [Event; 4]

-- Tick and Quit share a body; a multi-case arm cannot bind a payload.
proc weight(e: @Event) -> u64 in any
    match e
    case Key(code) then
        return code
    case Click(pos) then
        return pos * 10
    case Tick, Quit then
        return 1
    end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    log[0] <- Event.Key(5)
    log[1] <- Event.Click(30)
    log[2] <- Event.Tick
    log[3] <- Event.Quit
    var sum: u64 = 0
    for i in 0 .. 4 do
        sum <- sum + weight(&log[i])
    end
    -- The binding form takes one payload out without a match.
    if log[1] is Click(pos) then
        sum <- sum + pos
    end
    return sum
end
```

Die Gewichte sind 5, 300, 1 und 1, dazu kommen die 30, die mit der Bindung
herausgenommen werden: 337.

## Zum Ausprobieren

- Löschen Sie in `13-events.tmxl` die Zeile `events[6] <- Event.Quit`. Das
  Ergebnis ist 1: Das Element bleibt mit Nullen belegt, das ist `Key(0)`,
  nicht `Quit`.
- Fügen Sie in `13-limits.tmxl` über dem `else` `case Free then return true`
  hinzu und löschen Sie dann die `else`-Zeile.
- Vertauschen Sie `Free` und `Max` in `Limit`. Die Literale nennen ihre Fälle
  und funktionieren weiter, aber das mit Nullen belegte Limit des Titels
  bedeutet jetzt `Max(0)`: Ergebnis 1.

## Übungen

**13.1** Deklarieren Sie `union Expr` mit `Num : i64`, `Add`, `Sub` und `Mul`
mit dem Payload `@Bin` sowie `Neg : @Expr`, wobei `record Bin` die Operanden
`l` und `r` vom Typ `Expr` enthält. Schreiben Sie `eval(e: @Expr) -> i64` mit
einem einzigen `match`, das sich selbst aufruft, bauen Sie
`(7 + 3) * -(4 - 10) - 18` in Statics und geben Sie seinen Wert zurück.
Erwartetes Ergebnis: 42.

**13.2** Ein Türschloss mit dem Code 4-7-2: `union Lock` mit `Locked : u64`
(bisher richtige Ziffern), `Open : u64` (Ticks, bis es wieder abschließt) und
`Alarm`, in `record Door` mit Zählern für Öffnungen und Fehler.
`door_step(d: @Door, c: u8)` nimmt eine Ziffer als Taste und `.` als Tick.
Eine verschlossene Tür öffnet sich nach der dritten richtigen Ziffer für 3
Ticks; eine falsche Ziffer ist ein Fehler und beginnt von vorn, der dritte
Fehler löst den Alarm aus. Eine offene Tür ignoriert Tasten, der Alarm
alles. Geben Sie `"472...13472.9"` in eine frische Tür ein und geben Sie
`openings * 100 + mistakes * 10 + ticks left` zurück (0, wenn sie nicht
offen ist); prüfen Sie, dass `"123472"` in `Alarm` endet. Erwartetes
Ergebnis: 222.

**13.3** Geben Sie dem Taschenrechner aus Lektion 11 Union-Tokens: `union
CalcTok` und ein Feld `tok : CalcTok` ersetzen die Konstanten `CALC_END`
... `CALC_BAD` und die Felder `tok` und `num`, `calc_factor` wird zu einem
`match`, und die Operatorprüfungen verwenden `is`. Das vollständige Programm
gibt den Wert von `"(1 + 2) * -(3 - 17)"` zurück und weist weiterhin
`"(1 + 2"`, `"1 / 0"` und `"2 $ 3"` ab. Erwartetes Ergebnis: 42.

Lösungen: [Anhang](appendix-solutions.md#lektion-13).

Siehe auch: [types.md](../language/types.md#unions) ·
[statements.md](../language/statements.md#match) ·
[expressions.md](../language/expressions.md#union-literale) ·
[checker.md](../language/checker.md#unions-und-match) ·
`docs/decisions/0014-tagged-unions.md`
