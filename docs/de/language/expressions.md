*Deutsche Fassung von [docs/language/expressions.md](../../language/expressions.md); das englische Original ist maßgeblich.*

# Ausdrücke

Ein Ausdruck berechnet ein 64-Bit-Wort. Diese Seite behandelt Literale und
wie sie ihren Typ bekommen, Namen, jeden Operator, Places und den
Adressoperator, Aufrufe, Union-Literale und `is`, die Konvertierungen `as`
und `trust`, wie sich Secret-Werte fortpflanzen, `sizeof`, `embed` und die
Konstantenfaltung. Rangfolge und Assoziativität stehen in
[grammar.md](grammar.md#rangfolge-und-assoziativität).

## Auswertungsreihenfolge

Operanden werden von links nach rechts ausgewertet: der linke Operand eines
binären Operators vor dem rechten, die Argumente eines Aufrufs vom ersten bis
zum letzten. `and` und `or` werten den rechten Operanden nur aus, wenn der
linke das Ergebnis nicht entscheidet. Eine Mutation berechnet die Adresse des
Ziels vor dem Wert.

## Literale

| Literal | Typ |
| --- | --- |
| Ganzzahl (`42`, `0xFF`, `0b1010`) und Zeichen (`'a'`) | der erwartete Typ, sonst `u64` |
| Gleitkomma (`1.5`, `2e-3`, `0x1.8p3`) | der erwartete `f32`-, `f64`- oder benannte Gleitkommatyp, sonst `f64` |
| `true`, `false` | `bool` |
| String (`"text"`) | `str` |

Ein Ganzzahl-Literal nimmt den Typ an, den sein Kontext erwartet:

- der deklarierte Typ eines `var`, einer Konstante oder eines Statics;
- der Parametertyp, wenn es ein Argument ist, der Ergebnistyp nach `return`,
  der Zieltyp nach `<-`;
- der Typ des anderen Operanden eines binären Operators. Ist nur der linke
  Operand ein Literal, entscheidet der rechte, sodass `1 + a` mit `a: u8` eine
  `u8`-Addition ist;
- der durch unäres `-` und `~` durchgereichte erwartete Typ;
- der Elementtyp in einem Array-Initialisierer.

Ein benannter Ganzzahltyp ist ein erwarteter Typ wie jeder andere: Für
`b: BlobIndex` machen `b + 1` und `var c: BlobIndex = 5` die Literale zu
`BlobIndex`-Werten ([types.md](types.md#benannte-ganzzahltypen)). Die
Passung wird gegen den Basistyp geprüft.

Wo ein `secret T` erwartet wird, nimmt das Literal den einfachen Typ `T` an:
Literale sind nie secret, und ein einfacher Wert darf an einen Secret-Ort.

Das Literal muss in den erwarteten Typ passen: `u8` nimmt 0 bis 255, `u16` 0
bis 65535, `u32` 0 bis 4294967295, `i8` 0 bis 127, `i16` 0 bis 32767, `i32`
0 bis 2147483647, `u64` und `i64` jedes 64-Bit-Muster. Andernfalls ist es „literal 300 does not fit u8“.
Negative Werte sind das unäre Minus, angewandt auf ein Literal des erwarteten
Typs, was bei Typen ohne Vorzeichen überläuft:

```
var b: u8 = -1                  -- 255
var lim: i32 = -2147483647 - 1  -- the smallest i32; -2147483648 does not fit
var low: i8 = -127 - 1          -- the smallest i8, likewise
```

Wo ein Gleitkommatyp erwartet wird, wird ein Ganzzahl-Literal zum Wert
dieses Typs, zum nächsten Wert gerundet, bei Gleichstand zum geraden, wie
das Literal `16777217.0` in einem `f32`-Kontext: `x * 2` mit `x: f64`
multipliziert mit `2.0`. Ein Gleitkomma-Literal, wo eine Ganzzahl
erwartet wird, ist ein Typfehler („expected u64, found f64“). Ein
Gleitkomma-Literal muss in seinem Format endlich bleiben („literal does
not fit f32“).

Wo ein Zeiger erwartet wird, ist das Literal `0` der Nullzeiger. Andere
Ganzzahl-Literale werden nur in Static- und Konstanten-Initialisierern zu
Zeigern, als feste Adressen; innerhalb einer Prozedur ist das „integer
literals become pointers only in static and constant initializers; use
trust“.

## Namen

Ein Name in einem Ausdruck ist, in Suchreihenfolge, eine lokale Variable, ein
Parameter, eine Konstante (ihr Wert wird eingesetzt), ein Static (sein
aktueller Wert wird geladen) oder eine Prozedur (ihre Adresse, ein Wert mit
Prozedurtyp). Ein Static vom Typ `u16be` oder `u32be` wird als `u16` oder
`u32` gelesen.

## Arithmetische und bitweise Operatoren

| Operator | Operanden | Ergebnis | Anmerkungen |
| --- | --- | --- | --- |
| `a + b`, `a - b`, `a * b` | zwei Ganzzahlen desselben Typs | dieser Typ | läuft an der Breite des Typs über |
| `a / b`, `a % b` | zwei Ganzzahlen desselben Typs | dieser Typ | mit Vorzeichen für `i8` bis `i64` (schneidet zur Null hin ab, der Rest hat das Vorzeichen des Dividenden), sonst ohne Vorzeichen |
| `a & b`, `a \| b`, `a xor b` | zwei Ganzzahlen desselben Typs | dieser Typ | |
| `a << n`, `a >> n` | Ganzzahl `a`, Ganzzahl `n` beliebigen Typs | Typ von `a` | `>>` ist arithmetisch für `i8` bis `i64`, sonst logisch |
| `-a` | Ganzzahl | gleicher Typ | Zweierkomplement; läuft bei Typen ohne Vorzeichen über |
| `~a` | Ganzzahl | gleicher Typ | bitweises Komplement |
| `a + b`, `a - b`, `a * b`, `a / b` | zwei `f32` oder zwei `f64` (oder derselbe benannte Gleitkommatyp) | dieser Typ | IEEE 754, in diesem Format zum nächsten Wert gerundet, bei Gleichstand zum geraden |
| `-a` | `f32` oder `f64` | gleicher Typ | kippt das Vorzeichenbit, auch einer Null und eines NaN |

- Gemischte Typen sind ein Fehler („+ needs two integers of the same type,
  found u8 and u16“); eine Seite mit `as` konvertieren. Ein benannter
  Ganzzahltyp ist ein eigener Typ, also ist auch `b + n` für `b: BlobIndex` und
  `n: u64` „... found BlobIndex and u64“.
- Shifts arbeiten auf dem 64-Bit-Wort, und das Ergebnis wird auf den Typ
  gekürzt: Für `b: u8` ist `b << 8` gleich 0. Der Prozessor nimmt die
  Shift-Weite modulo 64.
- Eine Division durch null in einem konstanten Ausdruck ist „division by zero
  in constant“; zur Laufzeit löst sie den Divisionsfehler des Prozessors aus
  (Vektor 0), auf aarch64 das `brk #0xD1` des Codegenerators (ADR 0130).
- Ein Secret-Operand macht das Ergebnis secret (siehe
  [Secret-Werte](#secret-werte)); `/` und `%` weisen Secret-Operanden
  zurück.
- Gleitkomma kennt kein `%` („% needs integers; the remainder of
  floating-point values is math_fmod in /lib/math.tmxl“), keine bitweisen
  Operatoren („& needs integers, found f64“) und keine Shifts. Eine
  Division durch null ergibt eine Unendlichkeit oder ein NaN, wie
  IEEE 754 es vorschreibt, auch in Konstanten.

```
proc pci_address(bus: u8, dev: u8, func: u8, offset: u8) -> u32 in any   -- arch/x86/pcicfg.tmxl
    return 0x80000000 | (bus as u32) << 16 | ((dev & 0x1F) as u32) << 11 | ((func & 0x07) as u32) << 8 | (offset & 0xFC) as u32
end
```

## Vergleiche und Logik

| Operator | Operanden | Ergebnis |
| --- | --- | --- |
| `==` `!=` `<` `<=` `>` `>=` | zwei Ganzzahlen desselben Typs (vorzeichenbehafteter Vergleich für `i8` bis `i64`) | `bool` |
| `==` `!=` `<` `<=` `>` `>=` | zwei Gleitkommawerte desselben Typs (IEEE 754: ein NaN ist ungleich allem, Ordnungsvergleiche mit ihm sind falsch, `-0.0 == 0.0`) | `bool` |
| `==` `!=` | zwei `bool`s oder zwei Zeiger desselben Typs (auch `str`) | `bool` |
| `a and b`, `a or b` | zwei `bool`s | `bool`, Kurzschlussauswertung |
| `not a` | `bool` | `bool` |

Zeiger verschiedener Spaces oder Ziele lassen sich nicht vergleichen („cannot
compare @u8 with mmio@u8“), und Zeiger haben keine Ordnung (`<` auf Zeigern
wird abgelehnt). Der `str`-Vergleich vergleicht Adressen, nicht Text. Ein
Vergleich mit einem Secret-Operanden liefert ein `secret bool`, `not` behält
das Label, und `and` und `or` weisen Secret-Operanden zurück, weil sie
verzweigen.

```
fb_shadow_ok <- fb_width as u64 * fb_height as u64 <= 786432   -- fb.tmxl
if info.fb_addr == 0 or info.fb_bpp != 32 then return false end
```

## Places, Zugriff und der Adressoperator

Ein Place ist ein Ausdruck, der Speicher bezeichnet: eine lokale Variable, ein
Parameter, ein Static, eine Dereferenzierung `p^`, ein Element `a[i]` oder
`p[i]` oder ein Feld `r.f` oder `p.f`. Places können gelesen, mit `<-`
zugewiesen und ihre Adresse kann genommen werden.

| Ausdruck | Voraussetzung | Typ |
| --- | --- | --- |
| `p^` | `p` ein Zeiger, nicht `phys@` oder `guest@` | Zieltyp (Host-Reihenfolge bei Big-Endian-Zielen) |
| `x[i]` | `x` ein Zeiger (nicht `phys@`, noch `guest@` als Wert), ein Array oder eine Arena; `i` ein beliebiger Ganzzahltyp, nicht secret | Elementtyp |
| `x.f` | `x` ein Record-Place, ein Zeiger auf einen Record oder ein `str` | Feldtyp; bei einer Union „payloads are read with match“ |
| `&place` | ein Place | Zeiger auf den deklarierten Typ des Place |

Der Space von `&place` stammt vom Place:

| Place | Typ von `&place` |
| --- | --- |
| lokale Variable oder Parameter | `frame@T` |
| Static, Element oder Feld eines Statics | `@T` |
| Element einer Arena `A` oder ein Feld davon | `A@T` |
| über einen Zeiger `p` (`p^`, `p[i]`, `p.f`) | der Space von `p` |
| Feld oder Element eines lokalen Records oder Arrays | `frame@T` |

Ein `guest@`-Place wird nur so erreicht: `&p.f` und `&p[i]` eines
`guest@`-Zeigers ergeben `guest@T` und verwenden die Stelle einmal,
während `p^`, `p.f` und `p[i]` als Werte abgelehnt werden
([types.md](types.md#guest-zeiger)). Bei einem Big-Endian-Place behält
der Zeiger den Ablagetyp: `&h.seq` ist `@u32be`. Bei einem Place mit Secret-Element behält der Zeiger das Label:
`&key[0]` für `key: [secret u8; 32]` ist `secret@u8`. `&` auf etwas, das
kein Place ist, ist „& needs a place: a local, a static, a field, an element
or a dereference“.

```
d = &pci_devices[pci_device_count]       -- pci.tmxl
d.vendor <- vendor
slot = trust @u64 &run_entry             -- run.tmxl
slot^ <- base
```

## Aufrufe

`f(a, b)` ruft eine Prozedur mit Namen, einen Wert mit Prozedurtyp (eine
lokale Variable, einen Parameter, ein Static, ein Feld wie `s.write`) oder ein
Intrinsic (`cpu.hlt()`, siehe [intrinsics.md](intrinsics.md)) auf.

- Die Zahl der Argumente muss passen („call takes 2 arguments, 1 given“),
  und jedes Argument muss den Typ des Parameters haben; ein
  `frame@T`-Argument wird für einen `@T`-Parameter akzeptiert und gezählt,
  ebenso ein `secret@T`-Argument. Ein einfacher Wert darf für einen
  Secret-Parameter übergeben werden; ein Secret-Wert für einen einfachen
  Parameter ist „expected u64, found secret u64“.
- Der Kontext des Aufgerufenen muss `any` oder der Kontext des Aufrufers sein;
  ein `boot`-Aufrufer darf auch `thread` aufrufen, und `boot`- und
  `thread`-Aufrufer dürfen in eine Lebensdauer aufrufen
  ([types.md](types.md#kontexte); „cannot call 'sleepy' (context thread) from
  context irq“).
- Ein Arena-Zeiger `A@T`, der für einen `@T`-Parameter übergeben wird, wird
  akzeptiert und ebenfalls gezählt; als `@T` zugewiesen oder zurückgegeben ist
  er eine Typabweichung.
- `arena.new`, `arena.used` und `arena.reset` nehmen als erstes Argument den
  Namen einer Arena oder einer Lebensdauer ([intrinsics.md](intrinsics.md#arena)).
- Der Aufruf einer Prozedur ohne Ergebnis ist kein Wert.

## Union-Literale

`U.Case(e)` und `U.Case` schreiben einen Fall der Union `U`
([types.md](types.md#unions)); sie sind der einzige Weg, einem Union-Place
einen Wert zu geben:

```
shape <- Shape.Circle(5)          -- payload 5, tag 0
shape <- Shape.Rect(&pair)
holder.kind <- Shape.Empty        -- no payload, tag 2
p^ <- Shape.Circle(r + 1)         -- p: @Shape
```

- Ein Literal ist nur rechts von `<-` erlaubt, wenn das Ziel ein Place
  derselben Union ist. Überall sonst – mit `=` oder `var` gebunden,
  übergeben, zurückgegeben, in einem Initialisierer, einer Konstante, unter
  `&` oder einem Place eines anderen Typs zugewiesen – ist es „a union value
  can only be assigned to a place of its type“.
- Der Fall muss existieren („union 'Shape' has no case 'Square'“). Ein
  Payload wird genau dann geschrieben, wenn der Fall einen hat:
  `Shape.Circle` ist „case 'Circle' takes a payload“, `Shape.Empty(1)` ist
  „case 'Empty' takes no payload“. Der Payload erhält den Typ des Falls als
  erwarteten Typ und muss ihn haben.
- `U` ist nur dann die Union eines Literals, wenn keine lokale Variable, kein
  Parameter und kein Static dieses Namens sie verdeckt; dann ist `U.f` ein
  gewöhnlicher Feldzugriff.
- Zuerst wird die Adresse berechnet, dann der Payload, dann werden das
  Payload-Wort und das Tag gespeichert. Ein Literal ist nie eine Konstante.

Ein Feldzugriff auf eine Union, `shape.Circle`, ist „payloads are read with
match“: Der Payload wird nur gelesen, indem er in einem `match`-Zweig
gebunden wird.

## is

`expr is Case` ist `true`, wenn die Union den Fall enthält. Der Operand ist
ein Union-Place oder ein `@U`-, `frame@U`- oder Arena-`A@U`-Zeiger, wie bei
`match` („is needs a union or a pointer to one, found u64“), und der Fall muss
existieren. Das Ergebnis ist ein `bool` und nie eine Konstante. `is` bindet
wie `as`, also ist `s is Circle as u64` gleich `(s is Circle) as u64` und
`not s is Circle` gleich `(not s) is Circle`; man schreibt
`not (s is Circle)`.

```
if shape is Empty then return 0 end
```

`expr is Case(x)` bindet zusätzlich den Payload des Falls an `x`. Es ist nur
als gesamte Bedingung von `if` oder `elif` erlaubt
([statements.md](statements.md#if)); überall sonst ist es „a binding on is is
only allowed as the condition of if or elif“.

## Konvertierungen mit as

`expr as T` konvertiert eine Ganzzahl oder ein `bool` in den Ganzzahltyp `T`.
Das 64-Bit-Wort wird auf die Breite von `T` gekürzt und je nach `T` null- oder
vorzeichenerweitert:

| Ausdruck | Wert |
| --- | --- |
| `300 as u8` | 44 |
| `x as i32` mit `x: u64 = 0xFFFFFFFF` | -1 |
| `m as u64` mit `m: i32 = -1` | 0xFFFFFFFFFFFFFFFF |
| `m as u32` mit `m: i32 = -1` | 0xFFFFFFFF |
| `m as i8` mit `m: i32 = 200` | -56 |
| `b as i16` mit `b: i8 = -3` | -3 |
| `true as u8` | 1 |
| `(class_reg >> 24) as u8` | das oberste Byte eines `u32` |

Benannte Ganzzahltypen nehmen in beide Richtungen teil: `p as BlobIndex` für
`p: ProcIndex`, `b as u64` und `n as BlobIndex` für `n: u64` sind die
gewollten Konversionen zwischen einem benannten Typ und jedem Ganzzahltyp,
gekürzt und erweitert nach dem Basistyp.

`as` konvertiert außerdem zwischen den Ganzzahltypen und `f32` und `f64`
in beide Richtungen, zwischen `f32` und `f64` und in benannte
Gleitkommatypen und aus ihnen (ADR 0111):

| Konvertierung | Regel |
| --- | --- |
| Ganzzahl → `f64`/`f32` | zum nächsten Wert gerundet, bei Gleichstand zum geraden; ein `u64` ab 2^63 wird ohne Vorzeichen konvertiert |
| `f32` → `f64` | exakt |
| `f64` → `f32` | zum nächsten Wert gerundet, bei Gleichstand zum geraden, jenseits des größten `f32` zu Unendlich |
| `f64`/`f32` → Ganzzahl | zur Null hin abgeschnitten und gesättigt: unterhalb des Bereichs der kleinste Wert des Typs, oberhalb der größte, NaN ergibt 0 |

| Ausdruck | Wert |
| --- | --- |
| `-2.75 as i64` | -2 |
| `300.5 as u8` | 255 |
| `-300.5 as i8` | -128 |
| `-1.0 as u32` | 0 |
| `1e19 as u64` | 10000000000000000000 |
| `(0.0 / 0.0) as i32` | 0 |
| `16777217 as f32` | 16777216,0 |

`bool` konvertiert weder in Gleitkomma noch aus Gleitkomma („cannot
convert bool to f64 with as“), und eine Secret-Ganzzahl wird nicht zu
Gleitkomma („a secret value cannot become floating point“).

`as` konvertiert keine Zeiger („as only converts to integer and
floating-point types; use trust for pointers“) und erzeugt kein `bool`.
Es behält das Label eines Secret-Operanden (`k as u32` ist für
`k: secret u8` ein `secret u32`), und `x as secret u8` fügt es hinzu.

## trust

`trust T expr` deutet das Wort von `expr` als Typ `T` um. `T` muss ein Zeiger-
oder Ganzzahltyp sein, auch ein benannter; `expr` muss eine Ganzzahl oder ein
Zeiger (auch `str`) sein. Es ist der einzige Weg, einen Zeiger in einen anderen Space zu bringen,
zur Laufzeit aus einer Adresse einen Zeiger zu machen oder aus einem Zeiger
eine Zahl. Für ein ganzzahliges `T` wird das Wort wie bei `as` normalisiert.

```
gdtr.base <- trust u64 &gdt_table[0]                 -- gdt.tmxl
fb_init_raw(trust mmio@u32 info.fb_addr, ...)        -- fb.tmxl
return trust @u8 &x                                  -- lets a frame@ pointer escape
```

Ein Prozedurwert wird in dieselbe Signatur mit einem anderen Kontext
konvertiert (M53): `trust proc(@u8, u64) -> u64 in compile shell_read` gibt
den Leser des ersten Kerns an die Domain des Compilers und verbürgt, dass er
dort läuft („trust converts a procedure value only to the same signature,
not proc(u64)“).

Der Compiler zählt jedes `trust`, und jeder Build meldet die Zahl („N trust
casts“), sodass ihr Wachstum sichtbar ist. `trust` kann weder `bool` noch
Records konvertieren und kein `str` erzeugen. Es konvertiert
Arena-Zeiger von und zu Ganzzahlen und anderen RAM-Zeigern, aber nie zwischen
einem Arena-Zeiger und einem `phys@`-, `mmio@`- oder `port@`-Typ („trust
cannot convert between an arena pointer and phys@, mmio@ or port@“).

`trust` deklassifiziert auch: Mit einem Secret-Operanden hat `trust T k` den
einfachen Typ `T`, und der Build zählt es neben dem Trust-Cast als
deklassifizierten Wert („checker: N secret values declassified, ...“).
`trust` kann keinen Secret-Typ erzeugen, und ein `secret bool` wird über eine
Ganzzahl deklassifiziert:

```
return trust u32 ct_is_zero(d) == 1        -- d: secret u32
ok = trust u8 (equal as u8) == 1           -- equal: secret bool
```

## Secret-Werte

Ein Wert eines `secret T`-Typs ([types.md](types.md#secret-werte)) behält sein
Label durch jeden Ausdruck, der mit ihm rechnet:

| Ausdruck | Ergebnis bei einem Secret-Operanden |
| --- | --- |
| `a + b`, `a - b`, `a * b`, `a & b`, `a \| b`, `a xor b` | `secret T`; die Operanden werden nach ihren einfachen Typen abgeglichen |
| `a << n`, `a >> n` | `secret T`, wenn `a` oder `n` secret ist |
| `-a`, `~a`, `not a` | das Label von `a` |
| `==` `!=` `<` `<=` `>` `>=` | `secret bool` |
| `a as T` | `secret T` |
| `trust T a` | einfaches `T` (deklassifiziert, gezählt) |
| `p^`, `p[i]`, `p.f` mit einem Secret-Element | `secret T` |
| `&place` mit einem Secret-Element | `secret@T`, bei einem Lokal `frame@secret T` |
| Aufruf einer Prozedur mit Secret-Ergebnis | der deklarierte Ergebnistyp |

Zurückgewiesen bei Secret-Operanden: `a / b` und `a % b` („division by or of a
secret value is not constant-time“), `and` und `or` („secret values cannot
steer control flow“) und ein Secret-Index `x[k]` („secret values cannot
index memory“). Eine Bindung mit `=` behält das Label (`x = k + 1` ist für
`k: secret u64` ein `secret u64`); ein Store an einen einfachen Ort verliert
es und wird gezählt ([checker.md](checker.md#secret-werte)).

## sizeof

`sizeof(T)` ist die Größe des Typs `T` in Bytes als `u64`-Konstante
([types.md](types.md#sizeof)): `sizeof(E820Entry)`, `sizeof([u64; 3])`.

## embed

`embed "path"` ist ein `str` mit den Bytes einer Datei, zur Übersetzungszeit
gelesen. Der Pfad ist relativ zum Verzeichnis der Datei, die das `embed`
enthält, wie bei `use`. Meist ist es der Wert einer `str`-Konstante oder
eines Statics.

```
static remote_page : str = embed "../../clients/web/index.html"    -- net/remote.tmxl
static kex_host_seed : str = embed "../keys/host_seed.bin"         -- ssh/kex.tmxl
```

Unter TamXOs liest der Compiler der Shell eingebettete Dateien von der Platte
und greift auf die eigenen Kopien des laufenden Kernels zurück, wenn sie auf
der Platte fehlen.

## Array-Literale

`[a, b, c]` ist nur als Initialisierer eines Ganzzahl-Array-Statics erlaubt
([declarations.md](declarations.md#static)); überall sonst ist es „array
literals are only allowed as static initializers“.

## Konstantenfaltung

Der Checker berechnet jeden Ausdruck, dessen Operanden zur Übersetzungszeit
bekannt sind, und erzeugt ihn als einen einzigen Immediate:

- Literale, `true`, `false`, Konstanten und `sizeof(T)` sind konstant;
- unäres `-`, `~`, `not`, alle binären Operatoren, `as` und `trust`, auf
  Konstanten angewandt, sind konstant und werden im Operandentyp mit
  demselben Überlauf, derselben Vorzeichenbehandlung und Normalisierung wie
  zur Laufzeit berechnet;
- Vergleiche und `and`/`or` von Konstanten werden zu `true` oder `false`
  gefaltet;
- Gleitkomma-Konstanten werden mit IEEE-754-Arithmetik gefaltet, zum
  nächsten Wert gerundet, bei Gleichstand zum geraden, so wie der
  Prozessor zur Laufzeit mit dem voreingestellten Rundungsmodus rechnet:
  `const TAU: f64 = 2.0 * PI`, `const H: f32 = 1.0 / 3.0`, auch `as`,
  Vergleiche und `float.sqrt` von Konstanten. Der Compiler in TamXL
  faltet sie mit eigenem Ganzzahlcode (`kernel/tamxl/float.tmxl`) und
  erhält die Bits des Seeds;
- die Faltung behält das Label: `K * 2` für `const K: secret u64 = 5` ist die
  Konstante 10 vom Typ `secret u64`; sie behält auch einen benannten Typ.

Places, Aufrufe, String-Literale, `embed`, Union-Literale und `is` sind
nicht konstant; ebenso wenig `S.len` einer `str`-Konstante `S`. Konstante Ausdrücke sind für
konstante Werte, Array-Längen, `align`-Beträge, Handler-Vektoren und die
Initialisierer von Ganzzahl-, Gleitkomma-, `bool`- und Zeiger-Statics
erforderlich („expected a compile-time constant“, „static initializers
must be constants“). Ein konstanter Index wird im erzeugten Code zu
einem festen Offset.

```
const TCP_SEND_WINDOW: u64 = 8 * 1460
const K: u64 = (1 << 12) - 1
const T: bool = K > 4000 and not false
```

Siehe auch: [grammar.md](grammar.md) · [types.md](types.md) ·
[intrinsics.md](intrinsics.md) · [checker.md](checker.md)
