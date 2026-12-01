*Deutsche Fassung von [docs/course/06-records-and-pointers.md](../../course/06-records-and-pointers.md); das englische Original ist maßgeblich.*

# Lektion 6 – Records und Zeiger

**Ziel:** Daten in Records bündeln, über Zeiger darauf zugreifen, mehrere
Werte über Ausgabeparameter zurückgeben und verstehen, warum ein
TamXL-Zeigertyp den *Space* benennt, in dem sein Ziel liegt.

Zur Erinnerung: Das Ergebnis eines Programms ist das, was
`proc kmain(u: u64) -> u64 in boot` zurückgibt (Lektion 1). Statics sind
globale Variablen (Lektion 3).

## Records

Ein Record listet benannte Felder auf:

```
-- Lesson 6: records in statics and locals, fields through pointers, procedures that take @R (result: 750).
record Rect
    x : u32
    y : u32
    w : u32
    h : u32
end

static screen : Rect

proc rect_area(r: @Rect) -> u64 in any
    return r.w as u64 * r.h as u64
end

proc rect_move(r: @Rect, dx: u32, dy: u32) in any
    r.x <- r.x + dx
    r.y <- r.y + dy
end

proc rect_contains(r: @Rect, px: u32, py: u32) -> bool in any
    return px >= r.x and px < r.x + r.w and py >= r.y and py < r.y + r.h
end

proc kmain(u: u64) -> u64 in boot
    screen.w <- 640
    screen.h <- 480
    if rect_area(&screen) != 307200 then return 1 end
    var win: Rect                 -- a local record starts zeroed
    win.w <- 30
    win.h <- 20
    rect_move(&win, 100, 50)      -- &win is a frame@Rect, handed to a @Rect parameter
    if not rect_contains(&win, 110, 60) then return 2 end
    if rect_contains(&win, 99, 60) then return 3 end
    return rect_area(&win) + win.x as u64 + win.y as u64
end
```

- Felder werden der Reihe nach ohne Padding angeordnet: `x` bei Offset 0, `y`
  bei 4, `w` bei 8, `h` bei 12; der Record ist 16 Bytes groß. Lektion 8 zeigt
  `align`.
- Records sind nie Werte. Sie leben in Statics (`screen`), in lokalen
  Variablen, die mit einem Record-Typ deklariert sind (`var win: Rect`,
  mit Nullen gefüllt), oder hinter Zeigern. Ein Record kann nicht übergeben,
  zurückgegeben, mit `=` gebunden oder als Ganzes zugewiesen werden
  (`records and arrays cannot be assigned as a whole`).
- Prozeduren nehmen einen Zeiger auf den Record, `r: @Rect`, und erreichen
  die Felder mit demselben Punkt: `r.w`. Auf einem Record-Place heißt es
  `screen.w` oder `win.w`.
- Die Felder sind `u32`, daher erweitert `r.w as u64 * r.h as u64` vor dem
  Multiplizieren – 640 × 480 würde noch in einen `u32` passen, aber die
  Gewohnheit vermeidet Überlauf dort, wo es nicht mehr passen würde.

## Zeiger

`@T` ist ein Zeiger auf ein `T` im gewöhnlichen Speicher. Die Operationen:

| Ausdruck | Bedeutung |
| --- | --- |
| `&place` | die Adresse einer lokalen Variablen, eines Parameters, Statics, Feldes, Elements oder einer Dereferenzierung |
| `p^` | der Wert, auf den `p` zeigt; `p^ <- v` speichert dorthin |
| `p.f` | Feld `f` des Records, auf den `p` zeigt |
| `p[i]` | das Element `i` Stellen nach `p^` (mit der Elementgröße skaliert) |
| `0` | der Nullzeiger, die einzige Ganzzahl, die in einer Prozedur zum Zeiger wird |
| `p == q`, `p != q` | Vergleich zweier Zeiger desselben Typs |

Es gibt keine Zeigerarithmetik mit `+` und keine Umwandlung zwischen Zeigern
und Ganzzahlen mit `as`. Ausgabeparameter sind der übliche Weg, mehr als
einen Wert zurückzugeben: Der Aufrufer übergibt die Adresse seiner Variablen,
der Aufgerufene speichert darüber.

```
-- Lesson 6: pointers to locals and statics, out-parameters, the null pointer and frame@ (result: 4722).
static counter : u64

proc swap(a: @u64, b: @u64) in any
    t = a^
    a^ <- b^
    b^ <- t
end

-- Divides a by b and writes quotient and remainder through out-parameters; false when b is 0.
proc divmod(a: u64, b: u64, q: @u64, r: @u64) -> bool in any
    if b == 0 then return false end
    q^ <- a / b
    r^ <- a % b
    return true
end

-- Adds one to the target; the null pointer 0 is ignored.
proc bump(p: @u64) in any
    if p == 0 then return end
    p^ <- p^ + 1
end

proc kmain(u: u64) -> u64 in boot
    var x: u64 = 1
    var y: u64 = 2
    swap(&x, &y)
    if x != 2 or y != 1 then return 1 end
    var q: u64 = 0
    var r: u64 = 0
    if not divmod(47, 10, &q, &r) then return 2 end
    if divmod(1, 0, &q, &r) then return 3 end
    bump(&counter)                -- &counter is a plain @u64: counter is a static
    bump(0)
    p = &x                        -- a frame@u64: usable here, never stored in a static
    p^ <- p^ * 10
    return q * 1000 + r * 100 + x + y + counter
end
```

## frame@: Zeiger auf lokale Variablen

`&x` einer lokalen Variablen oder eines Parameters hat den Typ `frame@u64`,
nicht `@u64`. Ein solcher Zeiger ist nur gültig, solange die Prozedur läuft,
und der Checker hält ihn darin: Er darf gebunden (`p = &x`), dereferenziert,
indiziert und an einen `@T`-Parameter übergeben werden (`swap(&x, &y)`), aber
nicht in einem Static, einem Feld oder über einen anderen Zeiger gespeichert
und nicht zurückgegeben werden. `&x` zurückzugeben ergibt
`a frame@ pointer to a local cannot be returned`. `&counter` des Statics
`counter` ist ein gewöhnlicher `@u64` und darf überallhin.

`tamxlc build` sowie `check` und `build` der Shell geben aus, wie viele
`frame@`-Zeiger an `@T`-Parameter übergeben wurden, sodass die Verwendung
dieser Ausnahme von Build zu Build sichtbar bleibt.

## Spaces: warum es port@ und mmio@ gibt

Der Teil vor dem `@` ist der *Space* des Zeigers. `@T` ist die Kurzform von
`mem@T`. Der Space sagt, wo die Bytes liegen, und damit, in welchen
Maschinencode ein Zugriff übersetzt wird:

| Typ | Space | Zugriff |
| --- | --- | --- |
| `@T` = `mem@T` | RAM | gewöhnliche Lade- und Speicherbefehle |
| `frame@T` | lokale Variablen und Parameter | wie `mem@`, darf aber die Prozedur nicht verlassen |
| `port@T` | x86-E/A-Ports | `in`- und `out`-Befehle mit der Breite von `T` |
| `mmio@T` | Geräteregister im Speicher | jeder Zugriff genau einmal und in Quelltextreihenfolge ausgegeben |
| `phys@T` | physische Adressen | gar kein Zugriff, bis abgebildet und umgewandelt |

Die Syntax ist für alle gleich – `com1[5]`, `fb[i] <- rgb` – und der Space
wählt den Befehl. Weil der Space Teil des Typs ist, kann eine Portnummer nie
versehentlich als RAM-Adresse verwendet werden: Ein `mmio@u32` ist kein
`@u32`, und kein Zeiger ist eine Ganzzahl.

```
-- Lesson 6: pointer types of the port and mmio spaces, declared but never used by this host program (result: 0).
const LSR_THR_EMPTY: u8 = 0x20

static com1 : port@u8 = 0x3F8        -- I/O port base of the first serial port
static fb : mmio@u32                 -- device memory; set at run time in the kernel

-- Writes one byte to the serial port: com1[5] becomes an in instruction, com1[0] an out instruction.
proc serial_putc(c: u8) in any
    while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
    com1[0] <- c
end

-- Sets one pixel: every mmio@ access is emitted once and in order.
proc fb_plot(stride: u64, x: u64, y: u64, rgb: u32) in any
    fb[y * stride + x] <- rgb
end

proc kmain(u: u64) -> u64 in boot
    return 0
end
```

Dieses Programm lässt sich übersetzen und gibt 0 zurück, aber `kmain` ruft
keine der beiden Prozeduren auf. Ein Programm, das mit `tamxlc run` oder dem
`run` der Shell ausgeführt wird, darf nie Hardware berühren: Auf dem
Entwicklungsrechner lösen `in` und `out` in einem normalen Prozess einen
Fehler aus, und auf TamXOs würde das Programm mit den echten Geräten des
laufenden Kernels sprechen. Die Treiber des Kernels verwenden diese Spaces;
Programme und Tests ersetzen die Hardware durch RAM (Lektion 9).

## trust

`trust T expr` deutet ein Wort als anderen Zeiger- oder Ganzzahltyp um: von
einer Zahl zu einem Zeiger, von einem Zeiger zu einer Zahl oder von einem
Space in einen anderen. Es ist der einzige Weg hinüber, wird für
gewöhnlichen Code nie gebraucht, und der Compiler zählt jede Verwendung – die
Zeile `checked:` endet mit `N trust casts`. Halten Sie es an dem Rand, wo
eine Adresse in die typisierte Welt eintritt, etwa bei einem Paketpuffer, der
als Header betrachtet wird (Lektion 8), und nirgends sonst.

## Zum Ausprobieren

- Deklarieren Sie `static keep : @u64` und schreiben Sie `keep <- &x` in
  `kmain` von `06-pointers.tmxl`. Lesen Sie die Meldung.
- Lassen Sie `divmod` den Nullzeiger für `r` akzeptieren, wenn der Aufrufer
  den Rest nicht will: Speichern Sie nur dann über `r`, wenn `r != 0`.
- Fügen Sie `Rect` ein Feld `color : u8` hinzu; das Programm gibt weiterhin
  750 zurück.

## Übungen

**6.1** Deklarieren Sie `record Time` mit den `u8`-Feldern `h`, `m` und `s`,
einem Static `now : Time`, `time_seconds(t: @Time) -> u64` und
`time_add(t: @Time, secs: u64)`, das über Mitternacht hinweg umläuft. Setzen
Sie `now` auf 23:59:30, addieren Sie 45 Sekunden und geben Sie
`time_seconds(&now)` zurück. Erwartetes Ergebnis: 15.

**6.2** Schreiben Sie `min_max3(a: u64, b: u64, c: u64, lo: @u64, hi: @u64)`,
das den kleinsten und den größten Wert über die beiden Ausgabeparameter
speichert. Rufen Sie es mit 42, 7 und 19 auf und geben Sie `hi * 100 + lo`
zurück. Erwartetes Ergebnis: 4207.

**6.3** Deklarieren Sie `record Node` mit `value : u64` und `next : @Node`,
drei statische Knoten mit den Werten 10, 20 und 30 und verketten Sie sie zur
Laufzeit. Durchlaufen Sie die Liste vom ersten Knoten bis zum Nullzeiger und
geben Sie die Summe der Werte plus die Anzahl der Knoten zurück. Erwartetes
Ergebnis: 63.

Lösungen: [Anhang](appendix-solutions.md#lektion-6).

Siehe auch: [types.md](../language/types.md#zeiger-und-spaces) ·
[types.md](../language/types.md#records) ·
[expressions.md](../language/expressions.md#places-zugriff-und-der-adressoperator) ·
[expressions.md](../language/expressions.md#trust)
