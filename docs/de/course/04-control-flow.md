*Deutsche Fassung von [docs/course/04-control-flow.md](../../course/04-control-flow.md); das englische Original ist maßgeblich.*

# Lektion 4 – Kontrollfluss

**Ziel:** mit `if` Entscheidungen treffen, Arbeit mit `while`, `loop` und
`for` wiederholen, Schleifen vorzeitig verlassen und rekursive Prozeduren
schreiben.

Zur Erinnerung: Das Ergebnis eines Programms ist das, was
`proc kmain(u: u64) -> u64 in boot` zurückgibt (Lektion 1); Prozeduren,
Parameter und `return` behandelt Lektion 3.

## bool und Bedingungen

`bool` hat die Werte `true` und `false`. Vergleiche (`==`, `!=`, `<`, `<=`,
`>`, `>=`) liefern einen `bool`, und `and`, `or` und `not` verknüpfen sie.
`and` und `or` werten ihren rechten Operanden nur aus, wenn der linke das
Ergebnis nicht entscheidet; `j > 0 and a[j - 1] > v` liest also nie vor dem
Array `a`, wenn `j` gleich 0 ist (Arrays behandelt Lektion 7).

Bedingungen müssen `bool` sein. Eine Ganzzahl ist kein Wahrheitswert:
`if n then` ergibt `condition must be bool, found u64`; schreiben Sie
`if n != 0 then`. `b as u64` macht aus einem `bool` eine 0 oder 1.

## if, elif, else

`if condition then ... elif condition then ... else ... end`, mit beliebig
vielen `elif`-Zweigen und einem optionalen `else`. `then` steht in der Zeile
seiner Bedingung. Kurzformen passen in eine Zeile:
`if n == 0 then return 1 end`,
`if a > b then big <- a else big <- b end`.

Jeder Zweig ist ein Block mit eigenem Gültigkeitsbereich: `x = 2` in einem
Zweig erzeugt ein neues `x`, das das äußere bis zum Ende des Zweigs
verdeckt.

## Drei Schleifen

| Schleife | Form | Läuft |
| --- | --- | --- |
| `while` | `while condition do ... end` | solange die Bedingung gilt, vor jeder Runde geprüft |
| `loop` | `loop ... end` | bis ein `break` oder `return` sie verlässt |
| `for` | `for i in a .. b do ... end` | für `i = a, a + 1, ..., b - 1` |

`break` verlässt die innerste Schleife, `continue` beginnt ihre nächste Runde
(in einer `for`-Schleife rückt zuerst der Zähler vor). Ein Label vor einer
Schleife lässt `break` und `continue` eine äußere nennen
([statements.md](../language/statements.md#break-und-continue)).

Zu `for`:

- Der Bereich ist halboffen: `0 .. 3` läuft für 0, 1 und 2, und `5 .. 5` gar
  nicht.
- Der Zähler hat den Typ von `a`. Ein Literal als Start ist ein `u64`; bei
  einer `u32`-Grenze `n` schreiben Sie daher `for i in 0 as u32 .. n do`,
  sonst sagt der Compiler `expected u64, found u32`.
- `a` und `b` werden einmal vor der ersten Runde ausgewertet. Der Zähler kann
  im Rumpf nicht geändert werden. Die Schrittweite ist 1; `..=`, `by` und
  `reverse` geben ein inklusives Ende, einen anderen Schritt und den Weg
  nach unten ([statements.md](../language/statements.md#for)).

Dieses Beispiel berechnet dieselbe Summe dreimal:

```
-- Lesson 4: one sum computed with for, while and loop, using continue and break (result: 233168).

-- Sum of the numbers below limit that 3 or 5 divide.
proc sum_for(limit: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. limit do
        if i % 3 != 0 and i % 5 != 0 then continue end
        s <- s + i
    end
    return s
end

proc sum_while(limit: u64) -> u64 in any
    var s: u64 = 0
    var i: u64 = 0
    while i < limit do
        if i % 3 == 0 or i % 5 == 0 then
            s <- s + i
        end
        i <- i + 1
    end
    return s
end

proc sum_loop(limit: u64) -> u64 in any
    var s: u64 = 0
    var i: u64 = 0
    loop
        if i == limit then break end
        if i % 3 == 0 or i % 5 == 0 then s <- s + i end
        i <- i + 1
    end
    return s
end

proc kmain(u: u64) -> u64 in boot
    a = sum_for(1000)
    if a != sum_while(1000) or a != sum_loop(1000) then
        return 1
    end
    return a
end
```

## Vorzeitige Rückkehr und Rekursion

`return` darf überall stehen, auch innerhalb von Schleifen. Eine Prozedur
darf sich selbst aufrufen; es gibt keine andere Grenze als den Stack.

```
-- Lesson 4: prime numbers with while and early returns, and a recursive gcd (result: 25).
proc is_prime(n: u64) -> bool in any
    if n < 2 then return false end
    var d: u64 = 2
    while d * d <= n do
        if n % d == 0 then return false end
        d <- d + 1
    end
    return true
end

-- Greatest common divisor by Euclid's rule, written recursively.
proc gcd(a: u64, b: u64) -> u64 in any
    if b == 0 then return a end
    return gcd(b, a % b)
end

proc kmain(u: u64) -> u64 in boot
    if gcd(84, 36) != 12 then return 1000 end
    var count: u64 = 0
    for n in 0 .. 100 do
        if is_prime(n) then count <- count + 1 end
    end
    return count
end
```

`is_prime` hält beim ersten gefundenen Teiler an; `gcd` verwendet
gcd(a, b) = gcd(b, a mod b), bis `b` gleich 0 ist. Das Programm prüft zuerst
`gcd` und gibt 1000 zurück, wenn es falsch ist – eine Zahl, die keine
korrekte Primzahlanzahl haben kann –, und sonst die Anzahl der Primzahlen
unter 100.

Eine Syntaxfalle: Auf ein bloßes `return` (ohne Wert) muss ein Zeilenumbruch
oder `end` folgen. `if c then return else x <- 1 end` lässt sich nicht
parsen, weil der Parser versucht, `else` als den Wert zu lesen. Setzen Sie
das `return` in eine eigene Zeile.

## Zum Ausprobieren

- Ändern Sie in `04-loops.tmxl` `continue` in `break` und sagen Sie das
  Ergebnis voraus: `sum_for` hält nun bei `i = 1` an, und die Gegenprobe
  lässt das Programm 1 zurückgeben.
- Schreiben Sie in `04-primes.tmxl` `if count then` und lesen Sie die
  Meldung.
- Machen Sie `gcd` iterativ mit einer `while`-Schleife.

## Übungen

**4.1** Berechnen Sie die Fakultät von 10 zweimal: einmal mit einer
`for`-Schleife und einmal mit einer rekursiven Prozedur. Geben Sie 1 zurück,
wenn sie sich unterscheiden, sonst den Wert. Erwartetes Ergebnis: 3628800.

**4.2** Die Collatz-Regel ersetzt `n` durch `n / 2`, wenn `n` gerade ist, und
durch `3 * n + 1`, wenn es ungerade ist. Zählen Sie die Schritte von 27 bis 1
mit `loop` und `break`. Erwartetes Ergebnis: 111.

**4.3** Finden Sie die 100. Primzahl. Verwenden Sie `is_prime` aus dem
Beispiel, ein `loop`, `continue` und `break`. Erwartetes Ergebnis: 541.

Lösungen: [Anhang](appendix-solutions.md#lektion-4).

Siehe auch: [statements.md](../language/statements.md) ·
[types.md](../language/types.md#bool) ·
[expressions.md](../language/expressions.md#vergleiche-und-logik)
