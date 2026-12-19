*Deutsche Fassung von [docs/language/types.md](../../language/types.md); das englische Original ist maßgeblich.*

# Typen

Jeder TamXL-Wert ist ein 64-Bit-Maschinenwort. Typen legen fest, wie viele
Bytes ein Load oder Store bewegt, ob ein Load vorzeichenerweitert, welche
Operatoren gelten und was der Checker zulässt. Auf diesem herkömmlichen Kern
liegen drei Markierungen: der **Space** eines Zeigers (wo seine Bytes
liegen), der **Kontext** einer Prozedur (wann sie laufen darf) und das Label
**secret** eines Werts (ob die Laufzeit des Codes von ihm abhängen darf).
Arenen gesellen sich zu den ersten beiden: Eine Arena ist ein Space, und ihre
**Lebensdauer** ist ein Kontext. Diese Seite listet jeden Typ auf; die Regeln,
die sie verwenden, stehen in [checker.md](checker.md), der Maschinencode in
[codegen.md](codegen.md).

## Überblick

| Typ | Größe im Speicher | Werttyp | Anmerkungen |
| --- | --- | --- | --- |
| `u8` `u16` `u32` `u64` | 1, 2, 4, 8 | ja | Ganzzahlen ohne Vorzeichen |
| `i8` `i16` `i32` `i64` | 1, 2, 4, 8 | ja | Ganzzahlen mit Vorzeichen (Zweierkomplement) |
| `f32` `f64` | 4, 8 | ja | IEEE 754 binary32 und binary64 (ADR 0111); nur in Programmen |
| benannter Typ `N` | wie seine Basis | ja | `type N = u64` oder `type N = f64`: ein Typ, der sich nicht mit seiner Basis mischt |
| `bool` | 1 | ja | `false` = 0, `true` = 1 |
| `u16be` `u32be` | 2, 4 | nein | Big-Endian-Ablage, gelesen und geschrieben als `u16`/`u32` |
| `secret T` | wie `T` | ja | eine Ganzzahl oder `bool`, die weder Verzweigungen noch Indizes oder Divisionen steuern darf |
| `space@T` | 8 | ja | Zeiger in einen Space, siehe unten |
| `A@T` | 8 | ja | Zeiger in die Arena `A`, siehe [Arenen und Lebensdauern](#arenen-und-lebensdauern) |
| `secret@T` | 8 | ja | Zeiger auf `secret T`-Elemente im RAM, dasselbe wie `@secret T` |
| `str` | 8 | ja | Zeiger auf einen Byteblock mit vorangestellter Länge |
| `proc(...) -> R in ctx` | 8 | ja | Adresse einer Prozedur |
| Record `R` | Summe seiner Felder | nein | liegt nur im Speicher |
| Union `U` | 8, bei einem Fall mit Payload 16 | nein | ein Tag und ein Payload; liegt nur im Speicher |
| `[T; N]` | `N * sizeof(T)` | nein | liegt nur im Speicher |

**Werttypen** können in einer lokalen Variable gehalten, als Argument
übergeben, zurückgegeben, verglichen und in Ausdrücken verwendet werden.
Records, Unions, Arrays und die Big-Endian-Typen existieren nur im Speicher
(Statics, lokale Variablen mit einem solchen Typ, die Ziele von Zeigern) und
werden über Places wie `r.f`, `a[i]` oder `p^` erreicht.

Es gibt keinen `void`-Typ, den man schreiben könnte: Eine Prozedur ohne
`-> T` gibt nichts zurück, und einen solchen Aufruf als Wert zu verwenden
ist der Fehler „a value is needed here, found unit“.

## Ganzzahlen

- Ein Wert eines Ganzzahltyps wird normalisiert in seinem 64-Bit-Wort
  gehalten: `u8`, `u16` und `u32` sind nullerweitert, `i8`, `i16` und
  `i32` sind vorzeichenerweitert, `u64` und `i64` nutzen alle Bits.
- Arithmetik läuft in 64 Bit, und das Ergebnis wird auf den Operandentyp
  normalisiert, sodass jede Operation überläuft (wrap): `200 + 100` als `u8`
  ist 44.
- Beide Operanden eines arithmetischen, bitweisen oder Vergleichsoperators
  müssen denselben Typ haben; es gibt keine impliziten Erweiterungen.
  Konvertiert wird mit `as`
  ([expressions.md](expressions.md#konvertierungen-mit-as)). Shifts sind die
  Ausnahme: Die Shift-Weite darf jeden Ganzzahltyp haben.
- Bei `i8`, `i16`, `i32` und `i64` sind Vergleiche, `/`, `%` und `>>`
  vorzeichenbehaftet, bei den Typen ohne Vorzeichen sind sie vorzeichenlos.
- Literale haben keinen eigenen Typ; sie nehmen den Typ an, den der Kontext
  erwartet, und müssen hineinpassen („literal 300 does not fit u8“). Ohne
  erwarteten Typ ist ein Literal ein `u64`.
- `i8` hält -128 bis 127 und `i16` -32768 bis 32767 (M107, ADR 0157). Sie
  können alles, was `i32` kann: benannte Typen, `secret`, Felder, Arrays,
  Statics, Union-Payloads, Zeigerziele außer `port@`, `for`-Zähler und
  `match`. Ein Index vom Typ `i8` oder `i16` wird geprüft, da er negativ
  sein kann.

## Gleitkommazahlen

`f64` und `f32` (M80, ADR 0111) sind die Formate binary64 und binary32
von IEEE 754.

- Ein Wert wird als sein Bitmuster in seinem 64-Bit-Wort gehalten: `f64`
  nutzt alle 64 Bits, `f32` die unteren 32 mit Nullen darüber. Loads und
  Stores bewegen 8 und 4 Bytes; beide sind Werttypen und dürfen in
  Records, Arrays, Statics und hinter Zeigern stehen.
- `+`, `-`, `*` und `/` runden im Format der Operanden zum nächsten Wert,
  bei Gleichstand zum geraden: Eine `f32`-Operation rundet sofort auf
  `f32`, nie über `f64`. Subnormale Zahlen, vorzeichenbehaftete Nullen,
  Unendlichkeiten und NaNs verhalten sich, wie IEEE 754 es vorschreibt;
  eine ungültige Operation wie `0.0 / 0.0` ergibt das Standard-NaN des
  Prozessors, und ein NaN-Operand geht als stilles NaN hindurch.
- Vergleiche folgen IEEE 754: Ein NaN ist ungleich allem, sich selbst
  eingeschlossen, daher ist `x != x` für ein NaN wahr und jeder
  Ordnungsvergleich mit ihm falsch; `-0.0 == 0.0`.
- Beide Operanden müssen denselben Typ haben; `f32` und `f64` mischen
  sich nicht, eine Ganzzahl ebenso wenig, also `x + 1.0` oder `x * 2`
  (ein Literal), aber `x + n as f64` für eine Ganzzahl `n`.
- Auf Gleitkommazahlen gibt es kein `%`, keinen bitweisen Operator und
  keinen Shift, und ein Gleitkommawert ist kein Index, kein `for`-Zähler
  und kein `atomic`-Wort. Den Rest liefert `math_fmod` aus
  [`lib/math.tmxl`](../../../lib/math.tmxl).
- `float.sqrt`, `float.bits`, `float.from_bits` sowie die Flags und der
  Rundungsmodus von MXCSR sind Intrinsics
  ([intrinsics.md](intrinsics.md#float)).
- Ein Kernel-Build aus einem Manifest weist Gleitkomma zurück („floating
  point is only for programs“), sodass der Kernel und seine
  Interrupt-Einstiege die SSE-Register nie anfassen; jedes Programm darf
  es nutzen, auch im eingeschränkten Modus von `run` und `start`. Der
  Kernel hält einen FXSAVE-Bereich je Prozess und Thread, sodass jeder
  seine eigenen Register und seinen eigenen Rundungsmodus behält
  ([docs/kernel/m80-design.md](../kernel/m80-design.md)).
- `secret` gilt hier nicht: Gleitkomma-Instruktionen brauchen für manche
  Operanden länger, sodass ein Secret-Wert sich über die Laufzeit
  verriete.

```
type Meter = f64

proc hypot(x: Meter, y: Meter) -> Meter in any
    return float.sqrt(x as f64 * x as f64 + y as f64 * y as f64) as Meter
end
```

## Benannte Ganzzahltypen

`type BlobIndex = u64` deklariert einen eigenen Ganzzahltyp (ADR 0015). Er hat
Breite und Vorzeichen seines Basistyps und wird zu demselben Code übersetzt,
ist aber ein Typ für sich: ein `u64` ist kein `BlobIndex`, und ein `BlobIndex`
ist weder ein `u64` noch ein ebenfalls über `u64` deklarierter `ProcIndex`.
Die Unterscheidung wird dort erzwungen, wo getypte Werte aufeinandertreffen
(Parameter, Ergebnisse, Felder, Elemente, Operanden); das Indizieren eines
Arrays akzeptiert jede Ganzzahl, weil Arrays keinen Indextyp tragen.

```
type BlobIndex = u64
type ProcIndex = u64

static blob_lens : [u64; 64]

proc blob_len(b: BlobIndex) -> u64 in any
    return blob_lens[b]                -- a named type indexes like any integer
end

proc demo(p: ProcIndex, b: BlobIndex) -> u64 in any
    next = b + 1                       -- the literal adapts: next is a BlobIndex
    -- blob_len(p) is "expected BlobIndex, found ProcIndex"
    return blob_len(next) + blob_len(p as BlobIndex)
end
```

- Die Basis ist eine von `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`
  und `i64` oder, für einen benannten Gleitkommatyp, `f32` oder `f64`
  ([declarations.md](declarations.md#type)).
- Operatoren arbeiten zwischen zwei Werten desselben benannten Typs und
  zwischen einem benannten Wert und einem Literal; Ergebnisse von
  Arithmetik, bitweisen Operationen und Shifts behalten den benannten Typ,
  Vergleiche ergeben `bool`. Ein benannter Wert und ein Wert seines
  Basistyps mischen sich nicht („+ needs two integers of the same type, found
  BlobIndex and u64“, „expected u64, found BlobIndex“).
- `as` konvertiert zwischen einem benannten Typ und jedem Ganzzahltyp in
  beide Richtungen, `trust` ebenso; beide normalisieren auf den Basistyp.
- Literale nehmen einen benannten Typ an, wo er erwartet wird, und müssen in
  seinen Basistyp passen („literal 300 does not fit u8“ für einen Typ über
  `u8`).
- Ein benannter Typ darf überall stehen, wo ein Ganzzahltyp stehen darf:
  Felder, Array-Elemente, Statics mit Initialisierern, Parameter, Ergebnisse,
  Konstanten (eine Konstante eines benannten Typs ist weiterhin eine
  Ganzzahlkonstante und darf daher eine Array-Länge sein), Union-Payloads,
  Zeigerziele und `secret BlobIndex`. Ein benannter Wert darf ein Index, eine
  Shift-Weite und ein `for`-Zähler sein.
- Meldungen geben den Namen aus; `sizeof(BlobIndex)` ist `sizeof(u64)`.

Der Codegenerator sieht nur den Basistyp, daher übersetzt sich ein Programm zu
denselben Bytes wie dasselbe Programm, in dem jeder benannte Typ durch seine
Basis ersetzt ist.

Ein benannter Typ darf auch über `f32` oder `f64` stehen
(`type Meter = f64`); er folgt dann den Regeln der
[Gleitkommazahlen](#gleitkommazahlen) und mischt sich weder mit seiner
Basis noch mit einem anderen benannten Typ.

## bool

`bool` belegt ein Byte und enthält 0 oder 1. Bedingungen von `if`, `elif`
und `while` müssen `bool` sein; Ganzzahlen sind keine Wahrheitswerte
(`if n then` ist „condition must be bool, found u64“; man schreibt
`if n != 0 then`). `bool` unterstützt `and`, `or`, `not`, `==` und `!=`;
`b as u64` ergibt 0 oder 1. Außer einem Vergleich gibt es keine Konvertierung
von einer Ganzzahl nach `bool`.

## Zeiger und Spaces

Ein Zeigertyp wird `space@T` geschrieben; `@T` ist die Kurzform von `mem@T`.
Der Space ist Teil des Typs: Zeiger verschiedener Spaces konvertieren nie
ineinander oder in Ganzzahlen, außer über `trust`
([expressions.md](expressions.md#trust)), das der Compiler zählt.

| Space | Bedeutung | Zugriff |
| --- | --- | --- |
| `mem` | gewöhnliches RAM | `p^`, `p[i]`, `p.f` laden und speichern mit der Breite des Zieltyps |
| `port` | eine x86-I/O-Portnummer | `p[i]` und `p^` werden zu `in`/`out` auf Port `p + i * sizeof(T)`; `T` muss `u8`, `u16` oder `u32` sein |
| `mmio` | speicherabgebildete Geräteregister | wie `mem`; jeder Zugriff im Quelltext wird genau einmal und in Quelltextreihenfolge erzeugt |
| `phys` | eine physische Adresse | kann nicht dereferenziert, indiziert oder für Felder verwendet werden; abbilden und mit `trust` konvertieren |
| `frame` | die Adresse einer lokalen Variable oder eines Parameters | innerhalb der Prozedur wie `mem`, darf den Frame aber nicht verlassen (unten) |
| `guest` | eine Adresse im Speicher eines Gastes des Hypervisors | überhaupt kein Zugriff; `&p.f` und `&p[i]` ergeben Adressen, die eine Prozedur einmal liest ([unten](#guest-zeiger)) |
| ein Arena-Name | ein Element dieser Arena | wie `mem`, in Prozeduren der Lebensdauer der Arena ([unten](#arenen-und-lebensdauern)) |

```
static com1 : port@u8 = 0x3F8          -- arch/x86/uart.tmxl: COM1 base port

proc serial_putc(c: u8) in any
    while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end   -- in al, dx on 0x3FD
    com1[0] <- c                                            -- out dx, al on 0x3F8
end
```

```
static fb_base : mmio@u32                                      -- fb.tmxl
fb_init_raw(trust mmio@u32 info.fb_addr, info.fb_pitch, info.fb_width, info.fb_height)
fb_base[y * fb_stride + x] <- rgb
```

Die Indizierung eines `port@`-Zeigers wird wie bei jedem anderen Zeiger mit
der Elementgröße skaliert: Für `vio16 : port@u16` ist `vio16[6]` der Port
`base + 12`. Der Seed enthält keinen Optimierer, sodass in der Praxis jeder
Speicherzugriff einmal und in Reihenfolge erzeugt wird; `mmio@` hält fest,
dass das bei Gerätespeicher so bleiben muss.

Operationen auf Zeigern:

| Ausdruck | Typ | Bedeutung |
| --- | --- | --- |
| `p^` | `T` | der Wert, auf den `p` zeigt |
| `p[i]` | `T` | das Element bei `p + i * sizeof(T)`; `i` darf jeder Ganzzahltyp sein |
| `p.f` | Typ von `f` | Feld `f` des Records, auf den `p` zeigt (kein `^` nötig) |
| `&place` | `space@T` | Adresse eines Place; der Space stammt vom Place |
| `p == q`, `p != q` | `bool` | nur für zwei Zeiger desselben Typs |
| `0` | jeder Zeigertyp | der Nullzeiger; das einzige Ganzzahl-Literal, das innerhalb einer Prozedur zu einem Zeiger wird |

Es gibt keine Zeigerarithmetik mit `+`; `&p[i]` berechnet eine
Elementadresse, und `trust` konvertiert von und nach `u64`, wo
Adressarithmetik nötig ist. Das Indizieren über Zeiger wird vom Checker nie
auf Grenzen geprüft; mit `run` gestartete Programme werden zur Laufzeit
gegen ihren Speicher geprüft
([codegen.md](codegen.md#sandbox-prüfungen)).

### frame@-Zeiger

`&x` einer lokalen Variable oder eines Parameters hat den Typ `frame@T`. Ein
solcher Zeiger kann mit `=` gebunden, in einer `var`-Variable gehalten
(deklariert als `frame@T` oder abgeleitet), wie `@T` dereferenziert und
indiziert und dort übergeben werden, wo ein `@T`-Parameter erwartet wird;
der Compiler zählt diese Übergaben, und `tamxlc build` sowie die Shell-Befehle
`check` und `build` geben die Anzahl aus. Er kann nicht in ein Static, in
ein Record-Feld oder über einen anderen Zeiger gespeichert und nicht
zurückgegeben werden. `trust @T &x` ist der ausdrückliche Ausweg. `&` eines
Static, eines über einen Zeiger erreichten Feldes oder eines Elements eines
statischen Arrays behält den Space dieses Place, meist `@T`.

```
proc first(p: @u8) -> u8 in any
    return p^
end

proc sum_two() -> u8 in any
    var buf: [u8; 4]
    buf[1] <- 7
    q = &buf[1]                   -- frame@u8
    return first(q) + first(&buf[0])
end
```

`frame@T` darf auch im Typ einer lokalen Variable oder eines Parameters
geschrieben werden.

### guest@-Zeiger

`guest@T` ist die Adresse eines `T` im Speicher eines Gastes des
Hypervisors (ADR 0088), keine Adresse dieses Kernels: Nichts lädt oder
speichert hindurch. `p^`, `p.f`, `p[i]` und ein Store hindurch sind
„guest@ addresses cannot be dereferenced; read them through a
procedure“. Erlaubt ist die Adresse eines Feldes oder eines Elements,
`&d.addr`, `&t[i]`, `&r.ring[k]`, vom Typ `guest@F`, übergeben an eine
Prozedur, die den Wert einmal herauskopiert (das `guestmem.tmxl` des
Kernels: `gm_rd64(g, &d.addr, &v)`, `gm_copy_in(g, b, &buf[0], n)`) und
ihn dafür mit `trust` für den Gang durch die Seitentabellen des Gastes
umwandelt.

Eine `guest@`-Bindung wird einmal verwendet. Jedes Vorkommen ihres
Namens (als Argument, in `trust`, an einen anderen Namen gebunden)
verwendet sie ganz; `&p.f` verwendet das Feld `f`, `&p[2]` das Element
2, `&p[k]` mit jedem anderen Index jedes Element; eine zweite Verwendung
derselben Stelle oder einer Stelle innerhalb einer verwendeten ist
„guest@ pointer 'd' was already used; a place in the guest is read
once“. Verschiedene Felder und verschiedene konstante Indizes sind
verschiedene Stellen; die Operanden von `==` und `!=` verwenden nichts.
So wird ein Wert einmal aus dem Gast gelesen und danach als Kopie
benutzt: der klassische Double Fetch, ein Deskriptor geprüft und für die
Übertragung noch einmal gelesen, während der Gast ihn dazwischen ändert,
ist ein Compilerfehler.

Eine Verwendung in einer Schleife, die nach der Bindung betreten wurde,
ist „guest@ pointer 'd' is used in a loop it was bound outside; bind it
in the loop or index it with the loop's counter“, außer ein
`for`-Zähler jeder solchen Schleife indiziert den Pfad: `&t[i]` in `for
i in 0 .. n do` liest jedes Element einmal. Eine `var`-Bindung beginnt
mit jeder Zuweisung frisch, sodass eine Kette mit einem `var d:
guest@Desc` durchlaufen wird, das pro Deskriptor neu gebunden wird.

```
record Desc
    addr : u64
    len : u32
    flags : u16
    next : u16
end

proc rd64(p: guest@u64, v: @u64) -> bool in any    -- the one reader of a u64
    h = trust @u64 p                                -- the kernel walks the guest's pages here
    v^ <- h^
    return true
end

proc sum(t: guest@Desc, n: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. n do
        var a: u64 = 0
        if rd64(&t[i].addr, &a) then s <- s + a end  -- element i, once per round
    end
    return s
end
```

`guest@`-Zeiger leben nur in lokalen Variablen und Parametern: nicht in
Statics, Record-Feldern, Union-Payloads, Konstanten oder Arrays, nicht
hinter einem anderen Zeiger („guest@ pointers live only in locals and
parameters“), nicht zurückgegeben („a guest@ pointer cannot be
returned“), nicht außerhalb einer lokalen Variable abgelegt („a guest@
pointer cannot be stored outside a local; bind it with = or pass it as
an argument“); `&p` eines solchen ist „the address of a guest@ pointer
cannot be taken“; `mem.copy` und `sys.call` nehmen keinen; ein
`run`-Programm darf den Space nicht nennen („guest@ is not allowed in a
run program“). Ein `guest@`-Zeiger entsteht nur durch `trust guest@T`
aus einem `u64` (gezählt wie jedes `trust`) oder kommt als Parameter.
Der Codegenerator behandelt ihn als Adresse wie `mem@`; die Regeln
leben allein im Checker ([checker.md](checker.md#lesen-aus-dem-gast)).

## str

`str` ist ein Zeiger auf einen eingebauten Record, der in schreibgeschützten
Daten liegt:

```
record str          -- built in; not declarable
    len   : u64
    bytes : [u8; 0]  -- len bytes follow
end
```

- `s.len` ist die Länge in Bytes, `s.bytes[i]` das Byte bei `i` (ohne
  Bounds-Check). `s[i]` ist der Fehler
  „index the bytes of a str with s.bytes[i]“.
- `&s.bytes[0]` ist ein `@u8` auf das erste Byte, der übliche Weg, String-Daten
  an Prozeduren zu übergeben, die einen Zeiger und eine Länge nehmen.
- Die Daten sind nicht NUL-terminiert.
- `str`-Werte stammen aus String-Literalen, `embed` sowie `str`-Konstanten
  und -Statics. `trust` kann kein `str` erzeugen, aber `trust @u8 s` macht
  aus einem einen einfachen Zeiger (auf das Längenwort).
- `==` und `!=` vergleichen die Zeiger, nicht die Bytes. Zwei Literale mit
  demselben Text sind zwei verschiedene Blöcke.
- Der Checker hindert einen Store nach `s.bytes[i]` nicht; String-Daten sind
  nur zum Lesen gedacht.

```
proc serial_puts(s: str) in any          -- serial.tmxl
    for i in 0 .. s.len do
        serial_putc(s.bytes[i])
    end
end
```

## Records

Ein Record listet benannte Felder in Deklarationsreihenfolge auf. Es gibt
kein implizites Padding: Jedes Feld beginnt dort, wo das vorige endet, es sei
denn, ein vorangestelltes `align N` schiebt es auf das nächste Vielfache von
`N` (eine Zweierpotenz). Die Größe des Records ist das Ende seines letzten
Feldes; es gibt kein Padding am Ende.

```
record GdtPointer          -- gdt.tmxl: the 10-byte operand of lgdt
    limit : u16            -- offset 0
    base  : u64            -- offset 2
end
```

```
record Header
    tag : u8               -- offset 0
    align 8
    length : u64           -- offset 8
    flags : u16            -- offset 16; size 18
end
```

Felder dürfen jeden Typ mit einer Größe haben: Ganzzahlen, `bool`, die
Big-Endian-Typen, Zeiger, `str`, Prozedurtypen, andere Records (per Wert
eingebettet) und Arrays. Ein Record darf sich weder direkt noch über andere
Records selbst enthalten („record 'A' contains itself“).

Records sind nie Werte. Sie liegen in Statics, in lokalen Variablen, die mit
einem Record-Typ deklariert sind (auf dem Stack nullinitialisiert), oder
hinter Zeigern. Ein Record kann nicht übergeben, zurückgegeben, mit `=`
gebunden, als Ganzes zugewiesen oder mit einem Initialisierer versehen
werden; Prozeduren nehmen `@R`. Felder eines Record-Place werden direkt
erreicht (`gdtr.limit`, `rs[1].v[2]`), Felder über einen Zeiger mit
demselben Punkt (`d.bus` für `d: @PciDevice`).

## Unions

Eine Union ist eine getaggte Union: ein Wert, der genau einen von mehreren
benannten Fällen enthält, jeder mit einem optionalen Payload (ADR 0014).

```
union Shape
    Circle : u64          -- tag 0, payload u64
    Rect   : @Pair        -- tag 1, payload a pointer
    Empty                 -- tag 2, no payload
end
```

- Layout: das Tag, ein `u64` mit dem Index des Falls in
  Deklarationsreihenfolge, bei Offset 0 und der Payload bei Offset 8. Die
  Größe ist 8, wenn kein Fall einen Payload hat, sonst 16; ein Payload belegt
  immer ein ganzes Wort.
- Payloads sind Werttypen: Ganzzahlen, `bool`, Zeiger, `str`, Prozedurtypen
  und `secret`-Werte („union payloads must be value types; use a
  pointer“). Größere Daten werden über einen Zeiger-Payload erreicht, sodass
  eine Union zwei Wörter groß bleibt und sich nicht selbst enthalten kann.
- Wie ein Record liegt eine Union nur im Speicher: in Statics, in lokalen
  Variablen (nullinitialisiert, das ist der erste Fall mit Payload 0), in
  Record-Feldern, Array-Elementen und Zeigerzielen. Sie kann nicht
  übergeben, zurückgegeben, mit `=` gebunden, verglichen, als Ganzes
  zugewiesen oder mit einem Initialisierer versehen werden; Prozeduren
  nehmen `@U`.
- Ein Union-Place wird nur mit einem Union-Literal seiner Union
  beschrieben, `shape <- Shape.Circle(5)`, das den Payload und das Tag
  speichert; es gibt kein teilweises Schreiben
  ([expressions.md](expressions.md#union-literale)).
- Gelesen wird sie nur von `match`, das die Fälle benennt und den Payload
  bindet ([statements.md](statements.md#match)), von `s is Circle`, das das
  Tag prüft ([expressions.md](expressions.md#is)), und von
  `if s is Circle(r) then`, das das Tag prüft und den Payload für den Zweig
  bindet ([statements.md](statements.md#if)). `s.Circle` ist
  „payloads are read with match“.

`match` und `is` nehmen einen Union-Place oder einen `@U`-, `frame@U`- oder
Arena-`A@U`-Zeiger, sodass eine Prozedur, die `p: @Shape` erhält, direkt auf
`p` matcht.

## Arrays

`[T; N]` sind `N` Elemente des Typs `T`, hintereinander abgelegt mit einer
Schrittweite von `sizeof(T)`. `N` ist eine Konstante zur Übersetzungszeit
(ein Literal, eine Konstante oder ein konstanter Ausdruck wie
`TCP_RX_RING_SIZE`). Arrays liegen nur im Speicher: Statics, lokale
Variablen (nullinitialisiert), Record-Felder, Zeigerziele.

- `a[i]` indiziert mit jedem Ganzzahltyp. Ein konstanter Index hinter dem
  Ende ist ein Übersetzungsfehler („index N is out of range for [T; M]“);
  ein berechneter Index wird nicht gegen das Array geprüft, nur gegen den
  Run-Puffer in mit `run` gestarteten Programmen (Objektgrenzen sind auf
  Slices zurückgestellt).
- `&a[i]` ist die Adresse eines Elements; `&a[0]` ist die Art, ein Array an
  eine Prozedur zu übergeben, die `@T` nimmt.
- Ganzzahl-Arrays in Statics dürfen einen Initialisierer `[a, b, c]` haben;
  fehlende Einträge sind null ([declarations.md](declarations.md#static)).
- Arrays können nicht zugewiesen, verglichen oder als Werte übergeben werden.

## Prozedurtypen

`proc(T1, T2) -> R in ctx` ist der Typ einer Prozedurädresse; `-> R` und
`in ctx` sind optional, und der Kontext ist standardmäßig `any`. Eine
Prozedur ohne Aufruf zu nennen ergibt ihren Wert, und ein Wert eines
Prozedurtyps wird wie eine Prozedur aufgerufen:

```
proc tcp_random_unset() -> u32 in any          -- tcp.tmxl
    return 0
end

static tcp_random : proc() -> u32 = tcp_random_unset

-- net.tmxl later points the hook elsewhere: tcp_random <- net_random_u32
-- and tcp.tmxl calls it: iss = tcp_iss_next + tcp_random()
```

Ein Prozedurwert passt zu einem Prozedurtyp, wenn Parameter- und
Ergebnistypen gleich sind und sein Kontext `any` oder gleich dem Kontext im
Typ ist. Eine `in any`-Prozedur passt daher zu jedem Prozedurtyp mit der
richtigen Signatur, während eine `in irq`-Prozedur nur zu `proc(...) in irq`
passt. Ein Aufruf über einen Wert folgt der Kontextregel mit dem im Typ
geschriebenen Kontext. Prozedurwerte lassen sich nicht mit `trust`
konvertieren; `run.tmxl` patcht stattdessen ein Static mit Prozedurtyp über
`trust @u64 &run_entry`.

Record-Felder mit Prozedurtyp dienen als Hooks je Objekt:
`s.write(&s.line[s.cmd_start], s.cmd_len)` in `shell.tmxl` ruft das Feld
`write` einer `Shell` auf.

## Kontexte

Jede Prozedur hat einen Kontext, der sagt, wann sie läuft:

| Kontext | Bedeutung | Gesetzt durch |
| --- | --- | --- |
| `boot` | einthreadiger Startcode | `in boot`; `kmain` muss `in boot` sein |
| `irq` | Interrupt-Handler | jeder `handler`; `in irq` |
| `thread` | Code außerhalb von Systemstart und Interrupts; seit M14 der Weg des Kernels zu den Shell-Befehlen | `in thread` |
| `any` | Code, der in jedem Kontext sicher ist | Standard, wenn `in` fehlt |
| `core` | Code auf den anderen Kernen der Maschine (M37, [unten](#der-kontext-core)) | `in core` |
| `worker` | die Threads eines Programms (M51, [unten](#der-kontext-worker)) | `in worker` |
| eine Domain `d` | ein Teil, den immer nur ein Kern zugleich ausführt (M53, [unten](#domains)) | `in d`, für eine mit `domain d` deklarierte Domain |
| eine Lebensdauer `L` | Code, der auf den Arenen von `L` arbeitet | `in L`, für eine Lebensdauer, die eine Arena deklariert ([unten](#arenen-und-lebensdauern)) |

Die Regel: Eine Prozedur darf Prozeduren ihres eigenen Kontexts und
`in any`-Prozeduren aufrufen. Zusätzlich dürfen `boot`-Prozeduren
`thread`-Prozeduren aufrufen, und `boot`- und `thread`-Prozeduren dürfen die
Prozeduren jeder Lebensdauer aufrufen.

| Aufrufer \ Aufgerufene | `boot` | `irq` | `thread` | `any` | `core` | `worker` | `L` | Domain `d` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `boot` | ja | nein | ja | ja | nein | nein | ja | in `enter d` |
| `irq` | nein | ja | nein | ja | nein | nein | nein | nein |
| `thread` | nein | nein | ja | ja | nein | nein | ja | in `enter d` |
| `any` | nein | nein | nein | ja | nein | nein | nein | in `enter d` |
| `core` | nein | nein | nein | nur kernsichere | ja | nein | nein | in `enter d` |
| `worker` | nein | nein | nein | nur workersichere | nein | ja | nein | in `enter d` |
| `L` | nein | nein | nein | ja | nein | nein | ja; andere Lebensdauer: nein | in `enter d` |
| Domain `d` | nein | nein | nein | nur in `d` sichere | nein | nein | nein | ja |

Bibliothekscode, den Handler verwenden, muss also `in any` sein, und eine
`in any`-Prozedur kann nur andere `in any`-Prozeduren aufrufen. Aus `irq`- oder
`any`-Code erreicht nichts eine Lebensdauer. Die Intrinsics `cpu`, `mem` und
`sys` tragen keinen Kontext und können von überall aufgerufen werden; die
`arena`-Intrinsics folgen den Regeln ihrer Lebensdauer.

### Der Kontext `core`

Seit M37 führt der Kernel Programme auf den anderen Kernen der Maschine
aus, während alles andere beim ersten Kern bleibt (ADR 0052). Code, der auf
den anderen Kernen läuft, ist `in core`, und der Checker sorgt dafür, dass
er nur berührt, was der erste Kern mit ihm teilt:

- Ein Static, das `in core` deklariert ist – `static core_slots : [Core;
  8] in core` –, darf von `core`-Code benutzt werden; jedes andere Static
  gehört dem ersten Kern („static 'procs' is not in core and cannot be used
  in context core“). Code in jedem anderen Kontext darf die `in
  core`-Statics ebenfalls benutzen: Sie sind die Postfächer zwischen den
  Kernen.
- `core`-Code ruft `core`-Prozeduren und **kernsichere** `any`-Prozeduren
  auf. Eine `any`-Prozedur ist kernsicher, wenn sie kein Static außerhalb
  von `in core` benutzt, über keinen Prozedurwert aufruft, kein
  `sys`-Intrinsic benutzt, kein `asm proc` ist, dessen Rumpf ein Static
  oder eine Prozedur des Programms nennt, und nur kernsichere Prozeduren
  aufruft. Ein `asm proc`, dessen Rumpf keins von beiden nennt, ist wie
  ein Intrinsic sicher, auch für `worker` und die Domains (M89a, ADR
  0135). Der Checker ermittelt das über das ganze Programm,
  nachdem jeder Rumpf geprüft ist, und nennt den ersten Grund: „cannot call
  'lapic_write' (context any) from context core: it calls through a
  procedure value“.
- Ein Aufruf über einen Prozedurwert in `core`-Code braucht einen Typ `in
  core` („a call through a procedure value in context core needs a
  procedure type in core“); ein Static solchen Typs, das `core`-Code
  benutzen darf, schreibt sich `static hook : proc(u64) in core in core`,
  das erste `in` für den Typ, das zweite für das Static.
- Nur `core`-Code ruft `core`-Prozeduren auf; die Kerne erreichen sie über
  ihre eigenen Einsprünge, die `asm proc`s sind.
- `sys.write` und `sys.call` können in `core`-Code nicht benutzt werden.
- Der eingeschränkte Modus von `run` und `start` nimmt weder `in
  core`-Statics noch `core`-Prozeduren an.

Die Intrinsics `cpu` und `mem` und `trust` bleiben in `core`-Code erlaubt;
der Kontext begrenzt, welche Daten er erreicht, nicht, was er tun darf.

### Der Kontext `worker`

Seit M51 darf ein Programm Threads haben, die gleichzeitig auf den Kernen
der Maschine laufen (ADR 0066). Ein Thread beginnt in einer Prozedur `in
worker`, und der Checker macht einen Wettlauf um ein benanntes Static zu
einem Übersetzungsfehler:

- Ein als `shared` deklariertes Static – `static total : u64 shared` –
  wird in jedem Kontext nur über seine Adresse benutzt:
  `atomic.add(&total, 1)`, `atomic.load(&a[i])`. Es direkt zu lesen oder
  zu schreiben ist „shared static 'total' is used only through its
  address, as in atomic.add(&total, 1)“. Ein geteiltes Static kann kein
  Zeiger sein.
- Ein Static, das `guarded by` eine Sperre deklariert ist – `static count
  : u64 guarded by m`, wobei `m` ein geteiltes `u64` ist –, wird in jedem
  Kontext nur innerhalb von `locked m do ... end` benutzt („static 'count'
  is guarded by 'm' and can only be used inside locked m“). Sein Typ ist
  frei.
- `worker`-Code benutzt nur Statics, die geteilt oder bewacht sind
  („static 'plain' is neither shared nor guarded and cannot be used in
  context worker“); jeder andere Kontext darf sie auch benutzen.
- `worker`-Code ruft `worker`-Prozeduren und **workersichere**
  `any`-Prozeduren auf: solche, die kein Static außer geteilten und
  bewachten benutzen, über keinen Prozedurwert außer einem `in worker`
  aufrufen, keine `asm proc` sind, die ein Static oder eine Prozedur
  nennt, und nur workersichere Prozeduren aufrufen. Wie bei `core` rechnet der Checker das nach allen Rümpfen
  aus und nennt den ersten Grund: „cannot call 'touch' (context any) from
  context worker: it calls 'deeper', which is not worker-safe“.
  `sys`-Intrinsics sind erlaubt.
- Ein Aufruf über einen Prozedurwert in `worker`-Code braucht einen Typ
  `in worker` oder `in any`. Nur `worker`-Code ruft `worker`-Prozeduren
  auf; der Einsprung eines Threads geht als Wert vom Typ `proc(u64) -> u64
  in worker` an den Kernel ([lib/thread.tmxl](../../../lib/thread.tmxl)).

Die Regeln gelten für Statics, nicht für Zeiger: Daten, die zwei Threads
über einen Zeiger erreichen, sind Sache des Programms, ebenso eine Sperre,
die in verschiedener Reihenfolge zweimal genommen wird. Run-Programme
dürfen alles davon benutzen.

### Domains

Seit M53 kann ein Programm seine Statics auf Domains aufteilen (ADR 0069):
Eine Domain läuft immer nur auf einem Kern zugleich, ihr Code braucht innen
also keine Sperre, und der Prüfer macht jeden Weg hinein ausdrücklich.

- **Ihre Statics** – `static files : u64 in fs` – benutzt nur Code der
  Domain („static 'files' is in domain fs and can only be used there; enter
  fs first“), und der Code der Domain benutzt kein anderes einfaches Static
  („static 'plain' is not in domain fs and cannot be used there“). Geteilte
  Statics über ihre Adresse und bewachte innerhalb von `locked` bleiben
  überall benutzbar, ebenso eingefrorene, die nichts verändert (M53b,
  [declarations.md](declarations.md#static)).
- **Ihre Prozeduren** – `proc add_file() in fs` – werden nur aus der Domain
  aufgerufen: aus ihren eigenen Prozeduren oder innerhalb von `enter fs do
  ... end` ([statements.md](statements.md#enter)). Anderswo heißt es
  „cannot call 'add_file' (context fs) from context thread“.
- **`any`-Prozeduren** tragen mit, was sie erreichen: die Domains, deren
  Statics sie benutzen, und die Statics des ersten Kerns, also jedes
  einfache Static, `asm`-Prozeduren, die ein Static oder eine Prozedur
  nennen, und Aufrufe über Werte. Wie bei `core`
  überträgt der Prüfer das nach allen Rümpfen vom Aufgerufenen auf den
  Aufrufer, über die Aufrufe außerhalb von `enter`, und prüft jeden Aufruf
  aus einem anderen Kontext: Aus einer Domain darf eine `any`-Prozedur nur
  diese Domain erreichen („cannot call 'mid' (context any) from domain net:
  it calls 'peek', which is not safe in net“), von anderswo keine Domain
  („cannot call 'peek' (context any) outside domain fs: it uses the static
  'files'“).
- **Die Reihenfolge.** `domain net after fs` lässt Code von `net` in `fs`
  eintreten; eine `any`-Prozedur, die eine Domain betritt, trägt auch das
  mit („cannot call 'opens' (context any) from domain fs: it enters net,
  which does not come before fs“). Zwei Kerne warten deshalb nie
  aufeinander.
- **Werte.** Ein Aufruf über einen Prozedurwert in einer Domain braucht einen
  Typ dieser Domain („a call through a procedure value in domain fs needs a
  procedure type in fs“); eine `any`-Prozedur passt nicht in einen solchen
  Typ, nur eine der Domain, oder `trust`
  ([expressions.md](expressions.md#trust)).
- `sys`-Intrinsics bleiben erlaubt, da Dienste aus jedem Thread sicher sind;
  die Threads eines Programms halten gemeinsamen Zustand in einer Domain
  statt hinter einer eigenen Sperre.

Wie bei `worker` gelten die Regeln für Statics über ihren Namen, nicht für
Daten, die über einen in die Domain gereichten Zeiger erreicht werden. Der
Compiler des Kernels ist die Domain `compile` (M53), sein Dateisystem mit
den Platten die Domain `fs` (M53b), sein Netz mit den Karten und TLS die
Domain `net` (M53c); sein Desktop folgt.

## Arenen und Lebensdauern

Eine Arena ist statischer Speicher für die Elemente eines Typs plus einen
Füllzähler, und sie gehört zu einer **Lebensdauer** (ADR 0020).
`arena nodes : [Node; 64] in compile`
([declarations.md](declarations.md#arena)) deklariert die Arena `nodes` und,
als erste Arena, die sie nennt, die Lebensdauer `compile`. Eine Lebensdauer hat
keine eigene Deklaration: Sie ist die Menge der Arenen, die sie nennen, und
sie ist ein Kontext neben `boot`, `irq`, `thread` und `any`. Das Programm
beendet den Inhalt einer Lebensdauer mit `arena.reset`, nicht mit einem Block
des Quelltexts, und Lebensdauern verschachteln sich nicht.

```
record Node
    value : u64
    next  : nodes@Node
end

arena nodes : [Node; 64] in compile
arena bytes : [u8; 4096] in compile

static first : nodes@Node                    -- a root of compile

proc push(v: u64) -> bool in compile
    n = arena.new(nodes)                     -- a nodes@Node, zeroed, or 0 when the arena is full
    if n == 0 then return false end
    n.value <- v
    n.next <- first
    first <- n
    return true
end

proc total(p: nodes@Node) -> u64 in any      -- any may take the pointer, not allocate
    var s: u64 = 0
    var n = p
    while n != 0 do
        s <- s + n.value
        n <- n.next
    end
    return s
end

proc sum_all() -> u64 in compile
    return total(first)
end

proc command() -> u64 in thread
    arena.reset(compile)                     -- empties nodes and bytes and zeroes first
    push(1)
    push(2)
    return sum_all()
end
```

### Arena-Zeiger

- `A@T` zeigt auf ein `T` in der Arena `A`: Der Name der Arena nimmt den Platz
  des Spaces ein. `arena.new(A)` und `&A[i]` haben den Typ `A@T`, und `&p.f`
  für `p: A@T` hat den Typ `A@F` – der Space folgt dem Place, wie bei jedem
  Zeiger. `A[i]` ist ein Element wie das eines statischen Arrays
  ([intrinsics.md](intrinsics.md#arena)).
- Ein Arena-Zeiger verhält sich in jedem Ausdruck wie `@T`: `p^`, `p[i]`,
  `p.f`, `&`, `==` und `!=` zwischen zwei Zeigern desselben Typs, das Literal
  0, das Subjekt von `match` und der Operand von `is`.
- `A@T`, `B@T`, `@T` und `frame@T` sind vier verschiedene Typen („expected
  @Node, found nodes@Node“). Der eine Übergang ohne `trust` ist ein Argument:
  Ein `A@T`, das für einen `@T`-Parameter übergeben wird, ist erlaubt und wird
  gezählt, wie ein `frame@T`
  ([checker.md](checker.md#arenen-und-lebensdauern)).
- `trust` konvertiert Arena-Zeiger von und zu `u64` und den anderen Zeigertypen
  des RAM, nie von oder zu `phys@`, `mmio@` oder `port@`: Speicher, den ein
  Gerät beschreibt, bleibt statisch.

### Einen Zeiger in eine Lebensdauer halten

Ein Typ **hält einen Zeiger in** die Lebensdauer `L`, wenn er `A@T` für eine
Arena `A` von `L` ist oder ein Record, eine Union oder ein Array, dessen
Felder, Fall-Payloads oder Elemente einen als Wert halten. Zeigerziele und
Prozedurtypen zählen nicht: `@Node` und `proc(nodes@Node) in compile` halten
nichts, obwohl `Node` etwas hält. Ein Typ darf Zeiger in nur eine Lebensdauer
halten, und die Elemente einer Arena nur in die eigene Lebensdauer der Arena.
Ein Static, dessen Typ einen Zeiger in `L` hält, ist eine **Wurzel** von `L`.

### Die Lebensdauer als Kontext

- Nur Prozeduren `in L` dürfen Elemente aus den Arenen von `L` nehmen
  (`arena.new`), zählen (`arena.used`), erreichen (`A[i]`) und die Wurzeln von
  `L` nennen.
- Ein Parameter, ein Ergebnis, eine lokale Variable oder ein Ausdruck, dessen
  Typ einen Zeiger in `L` hält, darf nur in Prozeduren `in L` und `in any`
  vorkommen; der Typ innerhalb von `sizeof` ist ausgenommen.
- `arena.reset(L)` nullt die Wurzeln von `L` und leert seine Arenen; nur
  `thread`- und `boot`-Prozeduren dürfen es aufrufen.
- Eine Prozedur `in L` wird aus `L`, `boot` und `thread` aufgerufen (die
  Tabelle oben).

Zusammen garantieren die Regeln, dass kein Zeiger in `L` ein
`arena.reset(L)` außerhalb des Speichers überlebt, den der Reset
wiederverwendet
([checker.md](checker.md#warum-die-regeln-korrekt-sind)). Der erzeugte Code
trägt keine Prüfung zur Laufzeit ([codegen.md](codegen.md#arenen)).

## Big-Endian-Ablage

`u16be` und `u32be` beschreiben die Netzwerk-Bytereihenfolge im Speicher. Sie
dürfen der Typ von Record-Feldern, Array-Elementen, Statics und Zeigerzielen
sein. Ein Load liefert ein `u16` oder `u32` in Host-Reihenfolge, und ein
Store nimmt eines entgegen; der Compiler vertauscht die Bytes.

```
record TcpHeader           -- tcp.tmxl
    src_port : u16be
    dst_port : u16be
    seq      : u32be
    ack      : u32be
    data_off : u8
    flags    : u8
    window   : u16be
    checksum : u16be
    urgent   : u16be
end
```

`h.dst_port` (für `h: @TcpHeader`) hat den Typ `u16`, `h.seq <- n` nimmt ein
`u32`, und `&h.dst_port` hat den Typ `@u16be`. Die Big-Endian-Typen können
nicht Parameter, Ergebnisse oder Konstanten sein; eine mit einem von ihnen
und einem Anfangswert deklarierte lokale Variable ist der Fehler
„u16be and u32be are storage types; declare the local as u16 or u32“, und
`port@` kann nicht auf sie zeigen. (`var x: u16be` ohne Wert wird akzeptiert,
aber die lokale Variable lässt sich nicht lesen.)

## Secret-Werte

`secret T` markiert einen Ganzzahl- oder `bool`-Typ: `secret u8`,
`secret u64`, `secret bool`. Ein Secret-Wert wird wie ein Wert seines
einfachen Typs gehalten, übergeben, gespeichert und berechnet, und der
erzeugte Code ist derselbe; das Label sagt dem Checker, dass die Laufzeit
des Codes nicht vom Wert abhängen darf, was kryptografischer Code für
Schlüssel und davon abgeleitete Werte braucht (ADR 0013).

- `secret` gilt nur für die Ganzzahltypen, benannte Ganzzahltypen
  eingeschlossen, und `bool`; `secret str`,
  `secret` vor einem Record, Array, Zeiger oder Prozedurtyp und
  `secret secret u8` sind „secret applies to integer and bool types“.
- `secret@T` ist ein Zeiger auf Secret-Elemente im RAM: der Space `mem` mit
  dem Elementtyp `secret T`. `secret@u8` und `@secret u8` sind derselbe Typ,
  und Meldungen geben ihn als `secret@u8` aus. Andere Spaces tragen das
  Label im Element: `frame@secret u8`, `mmio@secret u32`. `secret@` kann
  nicht auf die Big-Endian-Typen zeigen („secret@ cannot hold big-endian
  types“).
- Arrays und Record-Felder dürfen Secret-Elemente haben: `[secret u8; 32]`,
  `k : secret u64`. Ein Load eines solchen Elements liefert ein `secret T`;
  `&` darauf liefert `secret@T`, bei einer lokalen Variable `frame@secret T`.
  `secret u16be` und `secret u32be` sind wie ihre einfachen Formen
  Ablagetypen und werden als `secret u16` und `secret u32` geladen.
- `secret u64` und `u64` sind verschiedene Typen. Ein einfacher Wert darf
  ohne Markierung dorthin, wo ein Secret-Wert erwartet wird – in eine
  Secret-Variable, ein Secret-Feld, -Static, -Parameter oder -Ergebnis. Die
  Gegenrichtung ist ein Fehler („expected u64, found secret u64“), abgesehen
  von den zwei gezählten Übergaben unten.
- Das Label folgt dem Wert: Ein Operator mit einem Secret-Operanden liefert
  ein Secret-Ergebnis, ein Vergleich liefert ein `secret bool`, `as` behält
  das Label, und `x = k + 1` leitet für `k: secret u64` den Typ
  `secret u64` ab.
- Literale sind nie secret; sie nehmen den einfachen Typ eines erwarteten
  Secret-Typs an. Konstanten dürfen secret sein
  (`const K: secret u64 = 5`), und die Konstantenfaltung behält das Label.
- Ein `secret BlobIndex` folgt den Secret-Regeln wie ein `secret u64` und den
  Verträglichkeitsregeln wie ein `BlobIndex`: Es geht als gezählter
  Secret-Store in einen einfachen `BlobIndex`-Place, nie in einen
  `u64`-Place.

Ein Secret-Wert darf nicht die Bedingung von `if`, `elif` oder `while`, ein
Operand von `and` oder `or`, eine Grenze von `for`, ein Index oder ein
Operand von `/` oder `%` sein; Shifts um einen Secret-Betrag sind erlaubt
(auf x86 konstante Zeit). Die Regeln und ihre Meldungen stehen in
[checker.md](checker.md#secret-werte). `trust T k` deklassifiziert einen
Secret-Wert ([expressions.md](expressions.md#trust)).

Zwei Übergaben sind erlaubt und werden gezählt: das Speichern eines
Secret-Werts an einen einfachen Ort (`var x: u8 = k`, `buf[i] <- k`) und das
Übergeben eines `secret@T`, wo ein `@T`-Parameter erwartet wird
(`mem.copy(&out[0], &key[0], 32)`). Der Speicher ist nicht der Ort, an dem
die Zeit verrät, und Krypto-Code schreibt seine Ergebnisse in gewöhnliche
Puffer. Das Label ist nominal: Es wirkt innerhalb einer Prozedur und über
typisierte Parameter und Ergebnisse, und es geht verloren, wenn ein
Secret-Wert in unmarkierten Speicher geschrieben und wieder gelesen wird.

```
static key : [secret u8; 32]

proc load32(p: secret@u8, i: u64) -> secret u32 in any
    return p[i] as u32 | (p[i + 1] as u32) << 8 | (p[i + 2] as u32) << 16 | (p[i + 3] as u32) << 24
end

proc ct_is_zero(d: secret u32) -> secret u32 in any     -- 1 when d is 0, without a branch
    return ((d | (0 - d)) >> 31) xor 1
end

proc tags_equal(a: @u8, b: secret@u8) -> bool in any
    var d: secret u32 = 0
    for i in 0 .. 16 do
        d <- d | (a[i] xor b[i]) as u32
    end
    return trust u32 ct_is_zero(d) == 1                 -- one declassification
end
```

## sizeof

`sizeof(T)` ist für jeden Typ eine `u64`-Konstante:

| Typ | `sizeof` |
| --- | --- |
| Ganzzahlen, `bool`, Big-Endian-Typen | ihre Breite (1, 2, 4 oder 8) |
| benannte Ganzzahltypen | die Breite des Basistyps |
| `secret T` | `sizeof(T)` |
| Zeiger, `str`, Prozedurtypen | 8 |
| Record | Ende des letzten Feldes |
| Union | 8 ohne Payloads, sonst 16 |
| `[T; N]` | `N * sizeof(T)` |

## Zurückgestellt

Generics und Slices als Werte sind noch nicht Teil der Sprache. Arenen (M14)
haben flache Lebensdauern: Eine Lebensdauer kann nicht in einer anderen leben.

Siehe auch: [expressions.md](expressions.md) · [declarations.md](declarations.md) ·
[checker.md](checker.md) · [codegen.md](codegen.md)
