*Deutsche Fassung von [docs/language/statements.md](../../language/statements.md); das englische Original ist maßgeblich.*

# Anweisungen

Ein Prozedurrumpf ist ein Block von Anweisungen, normalerweise eine pro
Zeile. TamXL kennt zwei Wege, eine lokale Variable einzuführen (`=` und
`var`), einen Weg, etwas zu ändern (`<-`, auch als zusammengesetzte
Zuweisung wie `+=`), Aufrufe, `if`, `match`, drei Schleifen, die ein
Label tragen dürfen, `break`, `continue` und `return`. Diese Seite beschreibt jede
Anweisung; die Syntax steht in [grammar.md](grammar.md#anweisungen).

## Blöcke und Geltungsbereiche

Der Rumpf einer Prozedur, jedes `if`-Zweigs, jedes `match`-Zweigs und jeder
Schleife ist ein Block. Jeder Block öffnet einen Geltungsbereich: Eine lokale Variable ist von
ihrer Deklaration bis zum Ende des Blocks sichtbar, der sie enthält. Die
Bindung eines `case Circle(r)`-Zweigs und eines `if s is Circle(r) then`-Zweigs
liegt in einem Geltungsbereich um den Block dieses Zweigs.

- Einen Namen im selben Block zweimal zu deklarieren ist „'x' is already
  defined in this block“. Ein innerer Block darf einen Namen erneut
  deklarieren; der innere verdeckt den äußeren, bis der innere Block endet.
- Lokale Variablen verdecken Parameter, Konstanten, Statics und Prozeduren
  desselben Namens.
- Jede lokale Variable bekommt für die gesamte Prozedur einen eigenen Slot im
  Stack-Frame; Slots werden nicht zwischen Blöcken geteilt.

```
proc kmain(u: u64) -> u64 in boot
    x = 1
    if x == 1 then
        x = 2                 -- a new x, visible to the end of this branch
    end
    return x                  -- 1
end
```

## Bindung mit =

`name = expr` bindet eine unveränderliche lokale Variable. Ihr Typ ist der
Typ des Ausdrucks; ein Ganzzahl-Literal ohne Kontext macht sie zu einem
`u64`.

```
nibble = (v >> (60 - i * 4)) & 0xF        -- serial.tmxl
d = &pci_devices[pci_device_count]        -- pci.tmxl: a @PciDevice
```

Eine Bindung kann nicht Ziel von `<-` sein („'nibble' was bound with '=' and
cannot change; declare it with var“). Die Bindungsform nimmt keine
Typangabe; man schreibt `x = 5 as u8` oder verwendet `var x: u8 = 5`. Der
Wert muss ein Werttyp sein, Records und Arrays lassen sich also nicht
binden.

## var

`var` deklariert eine veränderliche lokale Variable in einer von drei Formen:

| Form | Typ | Anfangswert |
| --- | --- | --- |
| `var name: T = expr` | `T` | `expr`, das den Typ `T` haben muss |
| `var name = expr` | Typ von `expr` | `expr` |
| `var name: T` | `T` | null |

```
var digits: [u8; 20]          -- serial.tmxl: 20 zero bytes on the stack
var n = v
var i: u64 = 20
```

- Eine lokale Variable mit Record-, Union- oder Array-Typ wird ohne Wert
  deklariert und mit Nullen gefüllt („records and arrays cannot be
  initialized; declare them without a value“). Eine genullte Union enthält
  ihren ersten Fall mit Payload 0.
- Das Nullen geschieht bei jeder Ausführung der Anweisung, ein `var` in einer
  Schleife beginnt also in jedem Durchlauf bei null.
- `u16be`- und `u32be`-Variablen sind mit Wert nicht erlaubt; man deklariert
  sie als `u16` oder `u32`.
- `<-` auf ein Lokal schreibt den ganzen 64-Bit-Slot, und ein Lesen eines
  Lokals erweitert vom Typ des Lokals aus, sodass ein schmales Lokal auch
  nach einem Speichern über einen `frame@`-Zeiger richtig zurückgelesen
  wird ([codegen.md](codegen.md#stack-frames)).

## Mutation mit <-

`target <- expr` und seine zusammengesetzten Formen
([unten](#zusammengesetzte-zuweisung)) sind die einzigen Anweisungen, die
Speicher verändern. Das Ziel muss ein Place sein:

| Ziel | Beispiel |
| --- | --- |
| eine `var`-Variable | `n <- n / 10` |
| ein Static | `pci_device_count <- pci_device_count + 1` |
| eine Dereferenzierung | `slot^ <- base` |
| ein Element über einen Zeiger, eines Arrays oder einer Arena | `digits[i] <- (n % 10) as u8 + '0'`, `nodes[i].value <- 0` |
| ein Feld über einen Zeiger oder eines Record-Place | `d.bus <- bus`, `gdtr.limit <- 23` |
| ein Union-Place, mit einem Union-Literal | `shape <- Shape.Circle(5)`, `p^ <- Shape.Empty` |

```
proc serial_put_dec(v: u64) in any       -- serial.tmxl
    var digits: [u8; 20]
    var n = v
    var i: u64 = 20
    loop
        i <- i - 1
        digits[i] <- (n % 10) as u8 + '0'
        n <- n / 10
        if n == 0 then break end
    end
    while i < 20 do
        serial_putc(digits[i])
        i <- i + 1
    end
end
```

Regeln:

- Der Wert muss den Typ des Ziels haben. Bei einem Big-Endian-Feld ist der
  Wert ein `u16` oder `u32`, und der Store vertauscht die Bytes.
- Parameter, `=`-Bindungen, Konstanten und Prozeduren lassen sich nicht
  zuweisen, und Records, Arrays und Unions nicht als Ganzes. Ein Union-Place
  nimmt nur ein Literal seiner eigenen Union, das den Payload und das Tag
  schreibt ([expressions.md](expressions.md#union-literale)).
- Ein Store über einen `port@`-Zeiger ist ein `out`-Befehl, einer über
  `phys@` wird abgelehnt, einer über `mmio@` wird genau wie geschrieben
  erzeugt.
- Ein `frame@`-Zeiger darf nur einer `var`-Variable zugewiesen werden, nie
  einem Static, einem Feld oder über einen Zeiger.
- Ein `guest@`-Zeiger darf nur einer `var`-Variable zugewiesen werden, die
  dann frisch beginnt ([types.md](types.md#guest-zeiger)); ein Store über
  einen `guest@`-Zeiger wird abgelehnt.
- Zuerst wird die Adresse des Ziels berechnet, dann der Wert, dann findet der
  Store statt.

## Zusammengesetzte Zuweisung

`target op= expr` (M105, ADR 0155) wirkt wie `target <- target op expr`,
nur wird der Place einmal ausgewertet: sein Index, ein Aufruf darin und
der Zeiger, über den er geht, werden ein einziges Mal ausgewertet.

| Operator | Bedeutung |
| --- | --- |
| `+=`, `-=`, `*=`, `/=`, `%=` | Arithmetik |
| `&=`, `\|=`, `xor=` | bitweise |
| `<<=`, `>>=` | Schieben |

```
x += 1
table[next_index()] *= 3       -- next_index läuft einmal
p.len |= 0x100                 -- ein Big-Endian-Feld: getauscht beim Laden und Speichern
```

- Die Reihenfolge ist: die Adresse des Ziels, das Laden des Ziels, der
  Wert, der Operator, das Kürzen auf die Breite des Ziels, der Store.
- Das Ziel folgt den Regeln von `<-`: eine `var`-Variable, ein Static
  oder ein Place hinter einem Zeiger, eines Arrays oder eines
  Record-Place; ein `guarded`-Static nur in `locked`, ein
  `shared`-Static nie direkt. Die Meldungen sind die von `<-`.
- Der Operator folgt den Regeln von `target op expr`: beide Seiten vom
  selben Ganzzahltyp (ein Schieben nimmt rechts jeden Ganzzahltyp),
  `+ - * /` auch auf `f32` und `f64`, eine `secret`-Seite macht das
  Ergebnis geheim, und Division durch oder von einem geheimen Wert wird
  abgelehnt. Ziele vom Typ `bool`, Zeiger, `str` und Aggregate bekommen
  die Meldung des Operators („+ needs two integers of the same type,
  found bool and bool“). Ein Literal rechts nimmt den Typ des Ziels an.
- Auf einem `mmio@`-Place ist es ein Laden und ein Speichern in dieser
  Reihenfolge, auf einem `port@`-Place ein `in` und ein `out`; ein
  Big-Endian-Feld tauscht seine Bytes bei beidem. In einem run-Programm
  wird die Adresse einmal geprüft.
- Ein schmaler Wert läuft um wie beim Operator: ein `u8` mit 100 hält
  nach `+= 200` den Wert 44.
- `xor=` ist ein Token: das Wort `xor`, direkt gefolgt von `=` und keinem
  zweiten `=` ([lexical.md](lexical.md#operatoren-und-satzzeichen)).

## Aufrufe

Ein Aufruf darf allein stehen; ein zurückgegebenes Ergebnis wird verworfen.
Kein anderer Ausdruck darf eine Anweisung sein („only calls can stand alone
as statements“).

```
serial_line("kernel: entered kmain")
cpu.lgdt(trust u64 &gdtr)
s.write(&s.line[s.cmd_start], s.cmd_len)
arena.reset(compile)
```

`arena.reset(L)` hat keinen Wert und ist immer eine Anweisung dieser Art, in
einer `thread`- oder `boot`-Prozedur ([intrinsics.md](intrinsics.md#arena)).

## if

```
if vendor == PCI_VENDOR_NONE then
    return false
elif d.header == 0 then
    bars <- 6
else
    bars <- 0
end
```

Jede Bedingung muss ein `bool` sein. Es dürfen beliebig viele `elif`-Zweige
und ein optionaler `else`-Zweig folgen; die ganze Anweisung endet mit einem
`end`. `then` steht in der Zeile seiner Bedingung. Kurzformen in einer Zeile
sind üblich: `if n == 0 then break end`,
`if hi < 10 then serial_putc('0') else serial_putc('a') end`.

Eine Bedingung `u is Case(x)` prüft das Tag einer Union und bindet den Payload
für den Zweig (ADR 0015):

```
proc size(s: @Shape) -> u64 in any
    if s is Circle(r) then
        return r * r              -- r: the u64 payload of Circle
    elif s is Rect(p) then
        return p.a * p.b          -- p: the @Pair payload of Rect
    end
    return 0
end
```

- Die Bindungsform muss die gesamte Bedingung von `if` oder `elif` sein
  (Klammern darum sind erlaubt). Überall sonst – die Bedingung von `while`, ein
  Operand von `and`, `or` oder `not`, eine Bindung, ein Argument, ein
  `return`-Wert – ist sie „a binding on is is only allowed as the condition of
  if or elif“, gemeldet in der Zeile von `is`.
- `u` ist wie bei `match` ein Union-Place oder ein `@U`-, `frame@U`- oder
  Arena-`A@U`-Zeiger ([expressions.md](expressions.md#is)), und der Fall muss
  existieren.
- Der Fall muss einen Payload haben („case 'Empty' has no payload to bind“);
  `x` ist eine unveränderliche lokale Variable vom Typ des Payloads, nur in
  diesem Zweig sichtbar, nicht in den folgenden `elif`-Bedingungen, deren
  Zweigen oder im `else`.

## match

```
proc area(s: @Shape) -> u64 in any
    match s
    case Circle(r) then
        return r * r
    case Rect(p) then
        return p.a * p.b
    case Empty then
        return 0
    end
    return 0
end
```

`match` liest eine Union oder eine Ganzzahl oder ein `bool`
([unten](#match-auf-ganzzahlen-und-bools)). Das Subjekt eines
Union-`match` ist ein Union-Place (`shape`, `holder.kind`, `shapes[i]`,
`p^`) oder ein `@U`-, `frame@U`- oder Arena-`A@U`-Zeiger; was weder das
noch eine Ganzzahl oder ein `bool` ist, ist „match needs a union, an
integer, a bool or a pointer to a union, found f64“. Das Subjekt wird
einmal ausgewertet. Dann werden die Zweige in Quelltextreihenfolge
probiert, und der erste, dessen Fall dem Tag entspricht, läuft; es gibt kein
Durchfallen.

- Jedes `case` benennt einen oder mehrere Fälle der Union des Subjekts
  („union 'Shape' has no case 'Square'“), und jeder Fall kommt im ganzen
  `match` höchstens einmal vor („case 'Circle' is matched twice“). Ein
  Eintrag, der kein Fallname ist, etwa eine Zahl oder ein Bereich, ist
  „expected a case name“.
- `case Neg, Nop then` führt einen Zweig für mehrere Fälle aus. Jeder
  aufgeführte Fall zählt für die Regeln zu Duplikaten und Vollständigkeit,
  und ein solcher Zweig kann nichts binden („a binding needs a single case“,
  ein Parse-Fehler).
- `case Circle(r)` bindet den Payload an `r`, eine unveränderliche lokale
  Variable vom Typ des Payloads, die nur in diesem Zweig sichtbar ist. Ein
  Fall ohne Payload kann nichts binden („case 'Empty' has no payload to
  bind“); einen Fall mit Payload darf man ungebunden lassen.
- Ohne `else` muss jeder Fall einen Zweig haben („match does not cover case
  'Rect'“, der erste fehlende Fall in Deklarationsreihenfolge wird genannt).
  Mit `else` läuft der `else`-Block für die Fälle ohne Zweig, und es ist ein
  Fehler, wenn es keine gibt („else is unreachable: every case is
  covered“).
- `then` steht in der Zeile seines `case`. Ein Zweig darf unmittelbar vor
  dem nächsten `case` enden, sodass einzeilige Zweige wie
  `case Empty then return 0` funktionieren, wie bei `if`.

Der Checker kann nicht erkennen, ob eine Prozedur aus jedem Zweig
zurückkehrt, also endet eine Prozedur mit Ergebnis weiterhin mit einem
`return` ([declarations.md](declarations.md#proc)).

## match auf Ganzzahlen und Bools

```
proc classify(c: u8) -> u64 in any
    match c
    case 'a' ..= 'z', 'A' ..= 'Z' then return 1
    case '0' ..= '9' then return 2
    case ' ', '\t' then return 3
    else return 0
    end
    return 0
end
```

`match` auf einem Wert eines Ganzzahltyps, eines benannten Ganzzahltyps
oder von `bool` (M106, ADR 0156) führt den ersten Zweig aus, von dessen
Einträgen einer den Wert hält. Ein Eintrag ist eine Konstante, `lo .. hi`
(von `lo` bis `hi - 1`) oder `lo ..= hi` (von `lo` bis `hi`); `..=` ist
ein Token ([lexical.md](lexical.md#operatoren-und-satzzeichen)).

- Das Subjekt wird einmal in einen verborgenen Platz des Rahmens
  ausgewertet; ein Big-Endian-Feld liest sich als sein `u16`- oder
  `u32`-Wert. Ein `secret`-Subjekt ist „secret values cannot steer
  control flow“.
- Jeder Eintrag und beide Enden eines Bereichs sind Konstanten zur
  Übersetzungszeit („expected a compile-time constant“) vom Typ des
  Subjekts; ein Literal nimmt diesen Typ an, eine Konstante eines
  benannten Typs muss von diesem benannten Typ sein („expected Small,
  found i32“).
- Ein Bereich hält mindestens einen Wert: `5 .. 5` und `6 ..= 5` sind
  „empty range 5 .. 5“ und „empty range 6 ..= 5“. Vorzeichenbehaftete
  Typen ordnen ihre Werte mit Vorzeichen: `-5 ..= -1` hält fünf Werte.
- Kein Wert darf zweimal getroffen werden, in einem Zweig oder in zweien
  („value 5 is matched twice“, mit dem kleinsten solchen Wert am Zweig
  seines zweiten Eintrags).
- Ohne `else` muss jeder Wert des Typs von einem Eintrag gehalten werden
  („match does not cover 7“, mit dem kleinsten fehlenden Wert, mit
  Vorzeichen bei einem vorzeichenbehafteten Typ, `true` oder `false` bei
  einem `bool`). Mit `else` läuft dessen Block für die Werte, die kein
  Eintrag hält, und es ist „else is unreachable: every value is covered“,
  wenn es keine gibt. So deckt `0 ..= 255` ein `u8` und decken `true`
  und `false` ein `bool`; ein `match` auf einem breiteren Typ endet
  meist mit `else`.
- Ein Zweig kann nichts binden: `case Some(v)` in einem solchen `match`
  ist „a binding needs a union case“.
- Die Zweige werden in Quelltextreihenfolge probiert, keiner fällt durch;
  die Einträge eines Zweigs werden in ihrer Reihenfolge verglichen. M110
  macht aus dichten `match` Sprungtabellen.

```
match level
case LOW ..= -1 then n <- 1          -- LOW: eine Konstante des benannten Typs Level
case 0 then n <- 2
case 1 ..= HIGH then n <- 3
else n <- 4
end
```

## while

```
while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
```

Die Bedingung ist ein `bool` und wird vor jedem Durchlauf ausgewertet. Wie
`loop` und `for` darf ein `while` ein Label tragen
([break und continue](#break-und-continue)).

## loop

`loop ... end` wiederholt seinen Rumpf, bis ein `break` oder ein `return`
ihn verlässt.

```
loop cpu.hlt() end
```

## for

```
for i in 0 .. s.len do
    serial_putc(s.bytes[i])
end
```

`for i in a .. b do ... end` führt den Rumpf für `i = a, a + 1, ..., b - 1`
aus (ein halboffener Bereich); bei `a >= b` läuft er überhaupt nicht. Drei
Zusätze ändern den Bereich und die Richtung (M106, ADR 0156):

| Form | Werte von `i` |
| --- | --- |
| `for i in a .. b` | `a, a + 1, …, b - 1` |
| `for i in a ..= b` | `a, a + 1, …, b` |
| `for i in a .. b by s` | `a, a + s, …`, solange unter `b` |
| `for i in a ..= b by s` | `a, a + s, …`, solange nicht über `b` |
| `for i in a .. b reverse` | `b - 1, b - 2, …, a` |
| `for i in a ..= b reverse` | `b, b - 1, …, a` |
| `for i in a ..= b by s reverse` | `b, b - s, …`, solange nicht unter `a` |

```
for c in 0 as u8 ..= 255 do          -- 256-mal: der Zähler läuft nie über
    table[c] <- c
end
for i in 0 ..= n by 2 reverse do     -- n, n - 2, ..., bis 0 oder 1
    s += i
end
```

- Der Typ des Zählers ist der Typ von `a`; `b` muss denselben Typ haben. Ein
  Literal `a` ist ein `u64`, bei einer `u32`-Grenze schreibt man den Bereich
  also `for i in 0 as u32 .. n do` (sonst „expected u64, found u32“).
- `a` und `b` werden einmal vor dem ersten Durchlauf ausgewertet; wird das
  verändert, woraus `b` berechnet wurde, ändert sich die Zahl der Durchläufe
  nicht.
- `i` ist im Rumpf unveränderlich und nur dort sichtbar.
- `by s` nimmt eine Konstante `s` über 0 vom Typ des Zählers („for step
  must be a constant above 0“); ohne sie ist der Schritt 1. `reverse`
  durchläuft denselben Bereich von oben nach unten.
- Der Bereich ist leer bei `a >= b` für `..` oder `a > b` für `..=`, also
  laufen `for i in 0 .. 0 reverse` und `for i in 1 ..= 0` nicht. Bei
  `i8`-, `i16`-, `i32`- und `i64`-Zählern vergleichen die Tests mit
  Vorzeichen.
- Der Zähler läuft nie über: Nach dem Rumpf endet die Schleife, wenn
  weniger als `s` Werte bis zum Ende des Bereichs übrig sind, also läuft
  `for c in 0 as u8 ..= 255` 256-mal, und eine `reverse`-Schleife endet
  bei `a`, auch bei 0 oder beim kleinsten `i64`.
- `by` und `reverse` sind nur hinter dem Ende des Bereichs Wörter; als
  Namen bleiben sie frei, auch als Ende des Bereichs
  (`for i in 0 .. by do`).

```
proc sum_below(n: u32) -> u64 in any
    var s: u64 = 0
    for i in 0 as u32 .. n do
        s <- s + i as u64
    end
    return s
end
```

## locked

```
static m : u64 shared
static count : u64 guarded by m

proc bump() in worker
    locked m do
        count <- count + 1
    end
end
```

`locked m do ... end` (M51) führt seinen Rumpf mit genommener Sperre `m`
aus: Es ruft vor dem Rumpf `lock_take(&m)` und danach `lock_give(&m)` auf,
Prozeduren, die [lib/thread.tmxl](../../../lib/thread.tmxl) mitbringt
(„locked needs the procedures lock_take and lock_give of
lib/thread.tmxl“). Darin dürfen die von `m` bewachten Statics benutzt
werden.

- `m` ist ein geteiltes Static vom Typ `u64` („locked needs a shared static
  of type u64, found 'x'“).
- Eine Sperre wird an einer Stelle nicht zweimal genommen („lock 'm' is
  already held here“); zwei verschiedene Sperren lassen sich schachteln.
- Der Rumpf kann nicht vorzeitig verlassen werden: `return` ist „return
  cannot leave locked m; the lock would stay taken“, und `break` oder
  `continue` einer Schleife um die Anweisung ist „break and continue
  cannot leave locked m“; Schleifen innerhalb des Rumpfs sind frei.
- `locked` ist nur am Anfang einer Anweisung, gefolgt von einem Namen, ein
  Wort und bleibt anderswo als Name frei.

## enter

```
domain fs
static files : u64 in fs

proc add_file() in fs
    files <- files + 1
end

proc cmd_touch() in thread
    enter fs do
        add_file()
    end
end
```

`enter d do ... end` (M53) führt seinen Rumpf in der Domain `d` aus: Es ruft
`domain_enter(&domain d)` vor dem Rumpf und `domain_leave(&domain d)` danach
auf („enter needs the procedures domain_enter and domain_leave“), und der
Prüfer prüft den Rumpf im Kontext `d` ([types.md](types.md#domains)). Die
Lokalen des umgebenden Codes bleiben benutzbar; Werte kommen über vorher
deklarierte `var`-Lokale heraus.

- `enter` steht in `boot`-, `thread`-, `core`-, `worker`- und `any`-Code,
  nie in `irq` („enter cannot be used in context irq“), und in einer Domain
  nur für eine Domain, die vor ihr kommt („domain fs cannot enter net, which
  does not come before it (domain fs after net)“).
- Eine Domain wird nicht zweimal betreten („domain fs is entered already
  here“).
- Der Rumpf kann nicht vorzeitig verlassen werden: „return cannot leave
  enter fs; the domain would stay taken“, ebenso für `break` und
  `continue`.
- `arena.reset` einer Lebensdauer, die eine Domain ist, steht direkt in
  einem `enter` von ihr aus `thread`, `boot` oder `core`.
- `enter` ist nur am Anfang einer Anweisung, gefolgt von einem Namen, ein
  Wort.

## break und continue

`break` verlässt die innerste umgebende Schleife, `continue` beginnt ihren
nächsten Durchlauf (bei `for` rückt zuerst der Zähler um seinen Schritt
weiter, und die Schleife endet, wenn der Bereich durchlaufen ist). Außerhalb einer
Schleife sind beide „break and continue need an enclosing loop“.

Ein Label vor `while`, `loop` oder `for` benennt die Schleife (M105);
`break name` und `continue name` verlassen oder fortsetzen dann diese
umgebende Schleife statt der innersten:

```
outer: for i in 0 .. rows do
    for j in 0 .. cols do
        if cell(i, j) == 0 then continue outer end
        if cell(i, j) == 9 then break outer end
    end
end
```

- Ein Label ist `name:` direkt vor `while`, `loop` oder `for` in derselben
  Zeile; vor etwas anderem ist es der Parserfehler „a label stands before
  while, loop or for“.
- Labels haben je Prozedur einen eigenen Namensraum: eine lokale
  Variable, ein Parameter oder eine Prozedur darf denselben Namen tragen.
- `break name` und `continue name` beziehen sich auf die umgebende
  Schleife dieses Namens („unknown loop label 'x'“); eine Schleife darf
  das Label einer Schleife um sie herum nicht wiederholen („loop label
  'x' is already used by an enclosing loop“), eine spätere Schleife darf
  das Label wieder nutzen.
- `locked` oder `enter` über ein Label zu verlassen wird wie ohne Label
  abgelehnt („break and continue cannot leave locked m; the lock would
  stay taken“).

## return

`return expr` gibt einen Wert aus einer Prozedur mit Ergebnis zurück;
`return` allein verlässt eine Prozedur ohne Ergebnis.

- Der Wert muss den deklarierten Ergebnistyp haben. Einen Wert aus einer
  Prozedur ohne Ergebnis zurückzugeben ist „this procedure returns nothing“;
  ein bloßes `return` in einer Prozedur mit Ergebnis ist „return needs a
  value here“.
- Ein `frame@`-Zeiger kann nicht zurückgegeben werden.
- Auf ein bloßes `return` muss ein Zeilenumbruch, `end` oder das Dateiende
  folgen. `if c then return else ... end` in einer Zeile lässt sich nicht
  parsen (der Parser versucht, `else` als Wert zu lesen); das `return` in eine
  eigene Zeile setzen oder die Zweige vertauschen.
- Der Checker verlangt am Ende einer Prozedur mit Ergebnis kein `return`
  ([declarations.md](declarations.md#proc)).

## Nicht in der Sprache

`goto`, `++` und `--` gibt es nicht: benannte Schleifen und später
`defer` decken ab, wofür `goto` dient, `--` beginnt einen Kommentar, und
`x += 1` ist derselbe Code wie ein Inkrement (ADR 0155). `defer` kommt mit
Roadmap 9 ([roadmap9.md](../roadmap9.md)).

Siehe auch: [grammar.md](grammar.md) · [expressions.md](expressions.md) ·
[checker.md](checker.md) · [codegen.md](codegen.md)
