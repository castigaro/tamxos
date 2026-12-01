*Deutsche Fassung von [docs/language/statements.md](../../language/statements.md); das englische Original ist maßgeblich.*

# Anweisungen

Ein Prozedurrumpf ist ein Block von Anweisungen, normalerweise eine pro
Zeile. TamXL kennt zwei Wege, eine lokale Variable einzuführen (`=` und
`var`), genau einen Weg, etwas zu ändern (`<-`), Aufrufe, `if`, `match`, drei
Schleifen, `break`, `continue` und `return`. Diese Seite beschreibt jede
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

`target <- expr` ist die einzige Anweisung, die Speicher verändert. Das Ziel
muss ein Place sein:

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

Es gibt keine zusammengesetzten Zuweisungen (`+=`) und keine
Inkrementoperatoren.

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

`match` liest eine Union. Das Subjekt ist ein Union-Place (`shape`,
`holder.kind`, `shapes[i]`, `p^`) oder ein `@U`-, `frame@U`- oder Arena-`A@U`-Zeiger;
alles andere ist „match needs a union or a pointer to one, found u64“. Das Subjekt
wird einmal ausgewertet. Dann werden die Zweige in Quelltextreihenfolge
probiert, und der erste, dessen Fall dem Tag entspricht, läuft; es gibt kein
Durchfallen.

- Jedes `case` benennt einen oder mehrere Fälle der Union des Subjekts
  („union 'Shape' has no case 'Square'“), und jeder Fall kommt im ganzen
  `match` höchstens einmal vor („case 'Circle' is matched twice“).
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

## while

```
while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
```

Die Bedingung ist ein `bool` und wird vor jedem Durchlauf ausgewertet.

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
aus (ein halboffener Bereich); bei `a >= b` läuft er überhaupt nicht.

- Der Typ des Zählers ist der Typ von `a`; `b` muss denselben Typ haben. Ein
  Literal `a` ist ein `u64`, bei einer `u32`-Grenze schreibt man den Bereich
  also `for i in 0 as u32 .. n do` (sonst „expected u64, found u32“).
- `a` und `b` werden einmal vor dem ersten Durchlauf ausgewertet; wird das
  verändert, woraus `b` berechnet wurde, ändert sich die Zahl der Durchläufe
  nicht.
- `i` ist im Rumpf unveränderlich und nur dort sichtbar.
- Die Schrittweite ist immer 1; es gibt keine umgekehrte oder
  schrittweise Form. Bei `i32`- und `i64`-Zählern ist der Endetest
  vorzeichenbehaftet.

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
nächsten Durchlauf (bei `for` wird zuerst der Zähler erhöht). Außerhalb einer
Schleife sind beide „break and continue need an enclosing loop“. Es gibt
keine Labels.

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

`defer`, `goto`, beschriftete Schleifen, zusammengesetzte Zuweisung und `++`
gibt es nicht; `defer` ist für v1 geplant.

Siehe auch: [grammar.md](grammar.md) · [expressions.md](expressions.md) ·
[checker.md](checker.md) · [codegen.md](codegen.md)
