*Deutsche Fassung von [docs/course/08-constants-sizes-byte-order.md](../../course/08-constants-sizes-byte-order.md); das englische Original ist maßgeblich.*

# Lektion 8 – Konstanten, Größen und Byte-Reihenfolge

**Ziel:** feste Werte mit `const` benennen, Größen mit `sizeof` berechnen,
das Record-Layout mit `align` steuern und die Netzwerk-Byte-Reihenfolge mit
den Big-Endian-Ablagetypen lesen und schreiben – die Werkzeuge hinter jedem
Paket-Header im TamXOs-Netzwerk-Stack.

Zur Erinnerung: Das Ergebnis eines Programms ist der Rückgabewert von
`proc kmain(u: u64) -> u64 in boot` (Lektion 1). Records und Zeiger sind
Thema von Lektion 6, Arrays von Lektion 7.

## Konstanten

`const NAME: T = expr` benennt einen Wert, den der Compiler berechnet:

- Der Typ ist ein Werttyp: eine Ganzzahl, `bool`, ein Zeiger oder `str`.
- Der Wert ist ein *konstanter Ausdruck*: Literale, andere Konstanten,
  `sizeof`, Operatoren und `as` darüber. Konstanten dürfen auf später
  deklarierte Konstanten verweisen; ein Zyklus ist der Fehler
  `constant 'A' depends on itself`. Statics und Aufrufe sind nicht konstant.
- Eine Konstante belegt keinen Speicher; ihr Wert wird dort eingesetzt, wo
  sie verwendet wird. Der Checker faltet jeden Ausdruck, dessen Operanden
  konstant sind, zu einer einzigen Zahl, sodass `PAGE - 1` zur Laufzeit
  nichts kostet.
- Array-Längen, `align`-Angaben und Static-Initialisierer müssen konstante
  Ausdrücke sein, weshalb `[u8; POOL_SIZE]` funktioniert.

Namen von Konstanten werden `UPPER_SNAKE_CASE` geschrieben, im Kernel mit
einem Modulpräfix (`TCP_MSS`, `PCI_MAX_DEVICES`). Magische Zahlen werden zu
Konstanten.

## sizeof und align

`sizeof(T)` ist die Größe eines beliebigen Typs in Bytes, als
`u64`-Konstante: 1, 2, 4 oder 8 für Ganzzahlen und `bool`, 8 für Zeiger,
`str` und Prozedurtypen, `N * sizeof(T)` für `[T; N]` und das Ende des
letzten Feldes für einen Record. Records haben weder implizites Padding noch
Padding am Ende. `align N` in einer eigenen Zeile schiebt das nächste Feld
auf ein Vielfaches von `N`:

```
-- Lesson 8: constants, constant expressions, sizeof and align (result: 1118).
const KIB: u64 = 1024
const PAGE: u64 = 4 * KIB
const PAGE_MASK: u64 = PAGE - 1
const POOL_PAGES: u64 = 4
const POOL_SIZE: u64 = POOL_PAGES * PAGE

record Packed
    tag   : u8           -- offset 0
    len   : u64          -- offset 1
    flags : u16          -- offset 9; size 11
end

record Aligned
    tag   : u8           -- offset 0
    align 8
    len   : u64          -- offset 8
    flags : u16          -- offset 16; size 18
end

static pool : [u8; POOL_SIZE]

-- Rounds x up to the next multiple of PAGE.
proc page_up(x: u64) -> u64 in any
    return (x + PAGE_MASK) & ~PAGE_MASK
end

proc kmain(u: u64) -> u64 in boot
    if sizeof([u8; POOL_SIZE]) != 16384 then return 1 end
    if page_up(1) != PAGE or page_up(PAGE) != PAGE or page_up(5000) != 8192 then return 2 end
    if sizeof([Aligned; 3]) != 54 then return 3 end
    pool[POOL_SIZE - 1] <- 1
    return sizeof(Packed) * 100 + sizeof(Aligned)
end
```

`Packed` ist 1 + 8 + 2 = 11 Bytes groß. In `Aligned` verschiebt `align 8`
`len` von Offset 1 auf 8, sodass der Record 18 Bytes groß ist. `page_up`
verwendet den klassischen Maskentrick: Addiert man `PAGE - 1` und löscht die
niederwertigen Bits, rundet man auf ein Vielfaches einer Zweierpotenz auf.

## Netzwerk-Byte-Reihenfolge

Netzwerkprotokolle legen Zahlen aus mehreren Bytes im Big-Endian-Format ab:
das höchstwertige Byte zuerst. x86 legt sie im Little-Endian-Format ab.
TamXL hat dafür zwei Ablagetypen, `u16be` und `u32be`:

- Sie dürfen der Typ von Record-Feldern, Array-Elementen, Statics und
  Zeigerzielen sein – Ablage, nie Werte.
- Das Lesen liefert ein `u16` oder `u32` in der Reihenfolge des Prozessors;
  das Schreiben nimmt ein `u16` oder `u32` entgegen. Der Compiler vertauscht
  die Bytes unterwegs.
- Sie können weder Parameter, Ergebnisse noch Konstanten sein, und eine
  lokale Variable, die mit einem von ihnen und einem Wert deklariert wird,
  ist der Fehler
  `u16be and u32be are storage types; declare the local as u16 or u32`.

Ein Paket trifft als Bytes in einem Puffer ein. Um es als Header zu lesen,
betrachtet der Kernel den Puffer über einen Zeiger vom Typ des Headers. Das
ist eine Typänderung, die keine gewöhnliche Umwandlung erlaubt; sie braucht
daher `trust` (Lektion 6) – einen gezählten Cast an der Grenze, nach dem
jeder Feldzugriff typisiert ist:

```
-- Lesson 8: a packet header with big-endian fields, written field by field and read back as bytes (result: 53).
record UdpHeader
    src_port : u16be
    dst_port : u16be
    length   : u16be
    checksum : u16be
end

const UDP_HEADER_SIZE: u64 = sizeof(UdpHeader)

static packet : [u8; 64]
static reply : [u8; 8] = [0x00, 0x35, 0xC0, 0x01, 0x00, 0x0C, 0x00, 0x00]

-- Reads a 16-bit big-endian number from two bytes by hand.
proc read_be16(p: @u8) -> u16 in any
    return p[0] as u16 << 8 | p[1] as u16
end

proc kmain(u: u64) -> u64 in boot
    h = trust @UdpHeader &packet[0]      -- the one trust: view raw bytes as a header
    h.src_port <- 0xC001
    h.dst_port <- 53
    h.length <- (UDP_HEADER_SIZE + 4) as u16
    if packet[0] != 0xC0 or packet[1] != 0x01 then return 1 end     -- high byte first
    if packet[2] != 0 or packet[3] != 53 then return 2 end
    if read_be16(&packet[4]) != 12 then return 3 end
    r = trust @UdpHeader &reply[0]
    if r.dst_port != 0xC001 or r.length != 12 then return 4 end
    return r.src_port as u64
end
```

Die `checked:`-Zeile dieses Programms meldet `2 trust casts`. Nach den
Schreibzugriffen beginnt `packet` mit `C0 01 00 35 00 0C`: Port 0xC001,
Port 53 und Länge 12, höherwertiges Byte zuerst. `read_be16` zeigt, was der
Compiler für ein `u16be`-Feld tut, von Hand geschrieben:
`p[0] as u16 << 8 | p[1] as u16` (`as` bindet stärker als `<<`, das stärker
bindet als `|`). Die Bytes von `reply` werden über denselben Record-Typ
gelesen; ihr Quellport ist 0x0035 = 53.

## Zum Ausprobieren

- Fügen Sie `kind : u8` vor `len` in `Packed` ein und sagen Sie
  `sizeof(Packed)` voraus.
- Ändern Sie `dst_port : u16be` in `dst_port : u16` und sehen Sie, welche
  Prüfung zuerst fehlschlägt (es ist Prüfung 2: Die Bytes stehen jetzt mit dem
  niederwertigen Byte zuerst).
- Schreiben Sie `const BAD: u64 = 1 / 0` und lesen Sie die Meldung.

## Übungen

**8.1** Berechnen Sie von Hand und prüfen Sie dann mit `sizeof`: ein Record
`Entry` mit `kind : u8`, `id : u32`, `align 4`, `size : u16`,
`name : [u8; 3]`, `align 8` und `next : u64`. Geben Sie
`sizeof(Entry) + sizeof([Entry; 4])` zurück. Erwartetes Ergebnis: 120.

**8.2** Legen Sie die IPv4-Adresse 192.168.0.199 (0xC0A800C7) in einem
Record-Feld vom Typ `u32be` ab, betrachten Sie die Bytes des Records über ein
`@u8` (ein `trust`) und geben Sie das erste Byte plus das letzte Byte zurück.
Erwartetes Ergebnis: 391.

**8.3** Schreiben Sie `read_be32(p: @u8) -> u32` und
`write_be32(p: @u8, v: u32)` von Hand mit Verschiebungen, prüfen Sie beide
gegen einen Record mit einem `u32be`-Feld und geben Sie `read_be32` der Bytes
`00 01 00 02` zurück. Erwartetes Ergebnis: 65538.

Lösungen: [Anhang](appendix-solutions.md#lektion-8).

Siehe auch: [declarations.md](../language/declarations.md#const) ·
[expressions.md](../language/expressions.md#konstantenfaltung) ·
[types.md](../language/types.md#big-endian-ablage) ·
[types.md](../language/types.md#sizeof)
