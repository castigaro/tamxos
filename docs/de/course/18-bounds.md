*Deutsche Fassung von [docs/course/18-bounds.md](../../course/18-bounds.md); das englische Original ist maßgeblich.*

# Lektion 18 – Grenzen

**Ziel:** sehen, wie ein Index in ein Array darin bleibt: was der Compiler
von selbst beweist, die Prüfung, die er hinzufügt, wo er es nicht kann,
die Zeile, die eine fehlgeschlagene Prüfung ausgibt, und wie man einen
Index schreibt, den der Compiler beweist.

Zur Erinnerung: Lektion 7 hat Arrays deklariert und gezeigt, dass ein
konstanter Index hinter dem Ende ein Übersetzungsfehler ist; Lektion 15
hat die Sandbox von `run` gezeigt, die jeden Zugriff im Speicher des
Programms hält, aber nicht in seinem Array. Indexprüfungen kamen mit dem
Meilenstein M42 (ADR 0057): Der Seed `tamxlc` hat sie, und auf TamXOs
brauchen die Programme einen Kernel aus den Quellen von M42.

## Die Prüfung

Ein berechneter Index in ein Array wird geprüft, wenn das Programm läuft:

```
-- Lesson 18: a table of squares filled by a loop the compiler proves and read at a number from outside, which it checks (result: 49).
const SIZE: u64 = 10
static squares : [u64; SIZE]

proc fill() in any
    for i in 0 .. SIZE do
        squares[i] <- i * i
    end
end

proc square(n: u64) -> u64 in any
    return squares[n]
end

proc kmain(u: u64) -> u64 in boot
    fill()
    return square(7)
end
```

Das Ergebnis ist 7 × 7 = 49. Fragen Sie nun nach `square(12)`:

```
error: fault: index 12 out of range 10 at 18-squares.tmxl:12
```

Das Programm endet beim ersten Index, der nicht passt, und die Zeile sagt,
welcher Index, wie lang das Array ist und wo: die Datei und die Zeile von
`squares[n]`. Auf TamXOs gibt `run 18-squares.tmxl` dieselbe Zeile
anstelle von `result:` aus, und ein mit `start` gestartetes Programm endet
mit ihr in seinem `log`; `ps` zeigt `index`. Nichts wird hinter das Array
geschrieben – vor M42 las `square(12)`, welches Static auch immer hinter
`squares` lag.

- Ein Index von `-1` in einem vorzeichenbehafteten Typ ist für die Prüfung
  eine sehr große Zahl: Er schlägt genauso fehl.
- Ein Zeiger hat keine Länge, `p[i]` mit `p: @u64` bleibt also ungeprüft,
  und ebenso `s.bytes[i]` eines `str` (Lektion 5). Unter `run` hält die
  Sandbox aus Lektion 15 einen solchen Zugriff weiterhin im Speicher des
  Programms.

## Was der Compiler beweist

Die Prüfung kostet zwei Befehle, und wo der Compiler sehen kann, dass ein
Index passt, lässt er sie weg. Er beweist einen Index in vier Fällen.

**Ein `for`-Zähler über den Bereich des Arrays.** In `fill` läuft `i` von
0 bis `SIZE - 1`: Die Schleife endet bei einer Konstanten, die nicht
größer als das Array ist, und der Zähler kann nicht negativ sein.
`squares[i]` braucht keine Prüfung. Ein Ende, das eine Variable ist, eine
Konstante größer als das Array oder `i + 1` statt `i` bekommen die Prüfung
wieder.

**Ein schmaler Typ.** Ein `u8` ist nie über 255, er passt also in jedes
Array von 256 oder mehr:

```
-- Lesson 18: counts the bytes of a text in a table of 256, indexed by the byte itself, which the compiler proves (result: 3021).
static seen : [u64; 256]

proc count(s: str) in any
    for i in 0 .. s.len do
        b = s.bytes[i]
        seen[b] <- seen[b] + 1
    end
end

proc kmain(u: u64) -> u64 in boot
    count("hello world")
    return seen[108] * 1000 + seen[111] * 10 + seen[32]
end
```

„hello world“ hat drei `l` (108), zwei `o` (111) und ein Leerzeichen (32):
3021. `b` ist ein `u8`, und beide `seen[b]` kommen ohne Prüfung aus. Die
Schleife über `s.len` hat ein variables Ende; sie liest `s.bytes[i]`, das
ohnehin keine Grenze hat.

**Eine Maske oder ein Rest.** `x & 7` ist höchstens 7, `x % 8` ebenso:

```
-- Lesson 18: a ring of eight values that keeps the newest, indexed through a mask the compiler proves (result: 680).
const RING: u64 = 8
static ring : [u64; RING]
static count : u64

proc put(v: u64) in any
    ring[count & (RING - 1)] <- v
    count <- count + 1
end

proc sum() -> u64 in any
    var s: u64 = 0
    for i in 0 .. RING do s <- s + ring[i] end
    return s
end

proc kmain(u: u64) -> u64 in boot
    for k in 1 .. 13 do put(k * 10) end
    return sum()
end
```

Zwölf Werte gehen hinein, der Ring behält die letzten acht, 50 bis 120:
680. Die Maske `RING - 1` ist eine Konstante unter 8, `ring[...]` ist also
bewiesen; die Maske braucht einen vorzeichenlosen Wert und wirkt nur bei
einer Zweierpotenz als Rest. `count % RING` wäre ebenfalls bewiesen, für
jedes `RING`.

**Eine Konstante.** `squares[3]` wird beim Übersetzen geprüft, wie in
Lektion 7.

`tamxlc build` sagt, wie viele Indizes eines ganzen Kernels es prüft und
wie viele es beweist:

```
checker: 2313 index checks, 378 indexes proven in range
```

Die Beweise sehen nur auf den Index. `square(n)` kann nicht wissen, dass
jeder Aufrufer ein kleines `n` übergibt, und ein zwei Zeilen vorher
berechneter Wert ist einfach ein Wert – der Compiler verfolgt keine
Zuweisungen.

## Das Ende eines Arrays

`&a[i]` ist eine Adresse, kein Zugriff. Es darf `i` auch gleich der Länge
nehmen: Die Adresse direkt hinter dem letzten Element ist das Ende eines
Bereichs, wie in `mem.set(&buf[n], 0, 16 - n)` für ein `n` von 0 bis 16,
das den Rest von `buf` löscht und nichts, wenn `n` 16 ist. Ein Laden, ein
Speichern oder `&a[i].field` brauchen `i` weiterhin unter der Länge.

## Zum Ausprobieren

- Ändern Sie `square(7)` in `square(10)`: 10 ist der erste Index, der
  nicht in ein Array von 10 passt.
- Schreiben Sie in `18-ring.tmxl` `count % RING` statt der Maske: ebenfalls
  bewiesen, und das Ergebnis bleibt 680. Machen Sie `RING` zu 6: Die Maske
  `RING - 1`, also 5, liefert nun die falschen Plätze und 380, der Rest die
  letzten sechs Werte und 570. Beide bleiben im Array; nur einer ist
  richtig.
- Schreiben Sie `for i in 0 .. SIZE + 1` in `fill`: Das Ende der Schleife
  ist größer als das Array, und die elfte Runde scheitert mit `index 10 out
  of range 10`.
- Starten Sie das fehlschlagende Programm auf TamXOs mit `start` und lesen
  Sie `ps` und `log <id>`.

## Übungen

1. Dieses Programm summiert die Noten von zehn Schülern, aber es läuft
   nicht. Speichern Sie es als `18-marks.tmxl`, führen Sie es aus und
   beheben Sie den Fehler mit Hilfe der Zeile, die es ausgibt. Erwartetes
   Ergebnis: 45.

   ```
   const N: u64 = 10
   static marks : [u64; N]

   proc kmain(u: u64) -> u64 in boot
       var i: u64 = 0
       while i <= N do
           marks[i] <- i
           i <- i + 1
       end
       var s: u64 = 0
       for k in 0 .. N do s <- s + marks[k] end
       return s
   end
   ```

2. Zählen Sie die Schlüssel 0 bis 99 in einer Tabelle von sechzehn Fächern,
   einen Schlüssel im Fach seines Werts modulo 16, und geben Sie die Zahl
   in Fach 3 zurück, mit einem Index, den der Compiler beweist. Erwartetes
   Ergebnis: 7.
3. Zählen Sie die verschiedenen Bytes des Textes `"Programs keep their
   bounds"` mit einer Tabelle von 256 `bool`, indiziert mit jedem Byte, und
   geben Sie zurück, wie viele Einträge gesetzt sind. Erwartetes Ergebnis:
   18.

Lösungen: [Anhang](appendix-solutions.md#lektion-18).

Siehe auch: [checker.md](../language/checker.md#konstanten-layouts-und-initialisierer) ·
[codegen.md](../language/codegen.md#indexprüfungen) ·
[tooling.md](../language/tooling.md#der-compiler-auf-tamxos) ·
`docs/decisions/0057-index-checks.md` · `docs/kernel/m42-design.md`
