*Deutsche Fassung von [docs/course/07-arrays.md](../../course/07-arrays.md); das englische Original ist maßgeblich.*

# Lektion 7 – Arrays

**Ziel:** viele Werte in Arrays ablegen, an Prozeduren übergeben und zwei
Datenstrukturen bauen, die der Kernel überall verwendet: einen Stack und
einen Ringpuffer.

Zur Erinnerung: Das Ergebnis eines Programms ist der Rückgabewert von
`proc kmain(u: u64) -> u64 in boot` (Lektion 1). Records und Zeiger sind
Thema von Lektion 6: Eine Prozedur nimmt `@T` entgegen, erreicht Felder mit
`p.f` und Elemente mit `p[i]`.

## Array-Typen

`[T; N]` sind `N` Werte vom Typ `T`, direkt hintereinander abgelegt. `N`
muss eine Konstante zur Übersetzungszeit sein (ein Literal oder eine
Konstante, Lektion 8).

- **Statics** dürfen einen Initialisierer haben, wenn die Elemente
  Ganzzahlen sind:
  `static primes : [u64; 8] = [2, 3, 5, 7, 11, 13, 17, 19]`. Fehlende
  Einträge sind 0; ohne Initialisierer ist das ganze Array 0.
- **Lokale Variablen** werden ohne Wert deklariert und beginnen mit Nullen:
  `var squares: [u64; 10]`. Das Nullsetzen geschieht bei jeder Ausführung
  der `var`-Anweisung, auch in jeder Runde einer Schleife.
  `var b: [u8; 4] = ...` ergibt den Fehler
  `records and arrays cannot be initialized; declare them without a value`.
- `a[i]` liest und `a[i] <- v` schreibt Element `i`; der Index darf einen
  beliebigen Ganzzahltyp haben. Ein konstanter Index hinter dem Ende ist ein
  Übersetzungsfehler („index 8 is out of range for [u64; 8]“); ein berechneter
  wird geprüft, wenn das Programm läuft, und einer hinter dem Ende hält es mit
  `fault: index 8 out of range 8` und der Zeile an (Lektion 18).
- Arrays sind keine Werte: Sie lassen sich nicht als Ganzes zuweisen,
  vergleichen, übergeben oder zurückgeben. Eine Prozedur nimmt einen Zeiger
  auf das erste Element und eine Anzahl entgegen, `a: @u64, n: u64`, und der
  Aufrufer übergibt `&a[0]` – oder `&a[3]` für den Teil ab Element 3.
- Records dürfen Arrays enthalten, und Arrays dürfen Records aufnehmen.

```
-- Lesson 7: static and local arrays, indexing and passing an array as a pointer and a count (result: 5).
static primes : [u64; 8] = [2, 3, 5, 7, 11, 13, 17, 19]
static data : [u64; 8] = [4, 8, 15, 16, 23, 42, 7]    -- the missing last item is 0

proc sum(a: @u64, n: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. n do
        s <- s + a[i]
    end
    return s
end

-- Index of the largest of the n values at a (the first one on ties).
proc max_index(a: @u64, n: u64) -> u64 in any
    var best: u64 = 0
    for i in 1 .. n do
        if a[i] > a[best] then best <- i end
    end
    return best
end

proc kmain(u: u64) -> u64 in boot
    if sum(&primes[0], 8) != 77 then return 100 end
    if data[7] != 0 then return 101 end
    var squares: [u64; 10]        -- a local array starts zeroed
    for i in 0 .. 10 do
        squares[i] <- i * i
    end
    if sum(&squares[0], 10) != 285 then return 102 end
    if sum(&squares[3], 2) != 9 + 16 then return 103 end
    return max_index(&data[0], 8)
end
```

`max_index` liefert die Position von 42, also 5.

## Ein Stack

Ein Stack in einem Array fester Größe braucht das Array und einen Zähler. In
einen Record gepackt, funktioniert eine Prozedur für beliebig viele Stacks:

```
-- Lesson 7: a fixed-size stack in a record that refuses to overflow (result: 36).
const STACK_MAX: u64 = 8

record Stack
    items : [u64; STACK_MAX]
    count : u64
end

static st : Stack

-- Pushes v; false when the stack is full.
proc stack_push(s: @Stack, v: u64) -> bool in any
    if s.count == STACK_MAX then return false end
    s.items[s.count] <- v
    s.count <- s.count + 1
    return true
end

-- Pops the top value into out; false when the stack is empty.
proc stack_pop(s: @Stack, out: @u64) -> bool in any
    if s.count == 0 then return false end
    s.count <- s.count - 1
    out^ <- s.items[s.count]
    return true
end

proc kmain(u: u64) -> u64 in boot
    for v in 1 .. 9 do
        if not stack_push(&st, v) then return 100 end
    end
    if stack_push(&st, 9) then return 101 end
    var top: u64 = 0
    var total: u64 = 0
    if not stack_pop(&st, &top) or top != 8 then return 102 end
    total <- top
    while stack_pop(&st, &top) do
        total <- total + top
    end
    if st.count != 0 then return 103 end
    return total
end
```

`stack_push` gibt `false` zurück, statt über das Ende hinaus zu schreiben,
und `stack_pop` gibt bei einem leeren Stack `false` zurück und reicht den
Wert über einen Zeiger heraus. Das ist der Stil des Kernels: Eine Tabelle
ist ein statisches Array mit einem Zähler, und fehlender Platz wird gemeldet,
nie stillschweigend überschrieben. Die Schleife
`while stack_pop(&st, &top) do` verwendet das `bool`-Ergebnis als
Bedingung.

## Ein Ringpuffer

Ein Ringpuffer ist eine Warteschlange in einem Array fester Größe: Neue Bytes
kommen hinter dem neuesten hinein, alte Bytes vorn heraus, und beide
Positionen laufen am Ende des Arrays herum. Der Netzwerk-Stack des Kernels
hält empfangene TCP-Daten in einem solchen Ring.

```
-- Lesson 7: a ring buffer of bytes whose positions wrap around the end of the array (result: 2345).
const RING_SIZE: u64 = 4

record Ring
    data  : [u8; RING_SIZE]
    head  : u64       -- position of the oldest byte
    count : u64       -- number of bytes stored
end

static ring : Ring

-- Appends c behind the newest byte; false when the ring is full.
proc ring_put(r: @Ring, c: u8) -> bool in any
    if r.count == RING_SIZE then return false end
    r.data[(r.head + r.count) % RING_SIZE] <- c
    r.count <- r.count + 1
    return true
end

-- Removes the oldest byte into out; false when the ring is empty.
proc ring_get(r: @Ring, out: @u8) -> bool in any
    if r.count == 0 then return false end
    out^ <- r.data[r.head]
    r.head <- (r.head + 1) % RING_SIZE
    r.count <- r.count - 1
    return true
end

proc kmain(u: u64) -> u64 in boot
    r = &ring
    var c: u8 = 0
    if not ring_put(r, 1) or not ring_put(r, 2) or not ring_put(r, 3) then return 100 end
    if not ring_get(r, &c) or c != 1 then return 101 end
    if not ring_put(r, 4) or not ring_put(r, 5) then return 102 end
    if ring_put(r, 6) then return 103 end
    var digits: u64 = 0
    while ring_get(r, &c) do
        digits <- digits * 10 + c as u64
    end
    return digits
end
```

Der Ring fasst 4 Bytes. Nachdem 1, 2, 3 hineingelegt und 1 entnommen wurde,
passen 4 und 5 noch hinein – 5 landet in `data[0]`, denn `(1 + 3) % 4` ist
0 –, 6 dagegen nicht mehr. Die verbleibenden Bytes kommen als 2, 3, 4, 5
heraus, und das Ergebnis liest sie als Dezimalzahl 2345.

## Zum Ausprobieren

- Ändern Sie `data` in `07-arrays.tmxl` so, dass der größte Wert zuerst steht;
  `max_index` liefert dann 0.
- Legen Sie 8 Werte auf den Stack und entnehmen Sie 9-mal; das neunte
  `stack_pop` liefert `false`.
- Lassen Sie den Ring 8 Bytes fassen, indem Sie allein `RING_SIZE` ändern
  (die Array-Länge im Record folgt ihr), und finden Sie die Zeile von
  `kmain`, deren Erwartung nicht mehr zutrifft.

## Übungen

**7.1** Schreiben Sie `reverse(p: @u64, n: u64)`, das `n` Werte an Ort und
Stelle umkehrt, wenden Sie es auf das statische Array `[1, 2, 3, 4, 5]` an
und geben Sie die Elemente als eine Dezimalzahl gelesen zurück. Erwartetes
Ergebnis: 54321.

**7.2** Sortieren Sie das statische Array `[9, 4, 7, 1, 8, 2, 6, 3]` mit
Insertionsort (jedes Element nehmen und an jedem größeren vorbei nach links
schieben) und geben Sie die Elemente als eine Dezimalzahl gelesen zurück.
Erwartetes Ergebnis: 12346789.

**7.3** Prüfen Sie mit einem Stack aus Bytes Klammern:
`balanced(s: str) -> bool` ist wahr, wenn jede `(`, `[` und `{` in `s` in
der richtigen Reihenfolge von der passenden Klammer geschlossen wird; andere
Bytes werden ignoriert. Geben Sie zurück, wie viele der Zeichenfolgen
`"(a[b]{c})"`, `"([)]"`, `"(("` und `""` ausgewogen sind. Erwartetes
Ergebnis: 2.

Lösungen: [Anhang](appendix-solutions.md#lektion-7).

Siehe auch: [types.md](../language/types.md#arrays) ·
[declarations.md](../language/declarations.md#static) ·
[style.md](../language/style.md#speicher-statische-puffer)
