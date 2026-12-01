*Deutsche Fassung von [docs/course/03-procedures.md](../../course/03-procedures.md); das englische Original ist maßgeblich.*

# Lektion 3 – Prozeduren

**Ziel:** ein Programm in Prozeduren mit Parametern und Ergebnissen zerlegen,
Zustand in Statics halten und die eine Regel über Kontexte verstehen.

Ein Programm ist eine Datei, deren Einstieg `proc kmain(u: u64) -> u64 in boot`
ist; sein Ergebnis ist das, was `kmain` zurückgibt (Lektion 1). Werte werden
mit `=` gebunden, Variablen mit `var` deklariert und mit `<-` geändert
(Lektion 2).

## Prozeduren deklarieren und aufrufen

Eine Prozedur wird als `proc name(a: T, b: U) -> R in ctx` geschrieben,
gefolgt von ihren Anweisungen in den nächsten Zeilen und `end`. Ein Aufruf
ist `name(x, y)`.

- Parameter werden als `name: type` geschrieben. Im Rumpf verhalten sie sich
  wie `=`-Bindungen: Sie können nicht geändert werden
  (`parameter 'x' cannot be assigned`). Kopieren Sie einen in ein `var`,
  wenn Sie das brauchen.
- `-> T` deklariert den Ergebnistyp; `return expr` verlässt die Prozedur mit
  einem Wert dieses Typs.
- Eine Prozedur ohne `-> T` gibt nichts zurück. Ihr Aufruf steht als
  Anweisung allein; sie als Wert zu verwenden, ergibt
  `a value is needed here, found unit`. Ein bloßes `return` verlässt eine
  solche Prozedur vorzeitig.
- Prozeduren dürfen in beliebiger Reihenfolge und in jeder Datei des
  Programms deklariert werden; `kmain` darf eine Prozedur aufrufen, die erst
  später kommt. Sie dürfen sich selbst aufrufen (Lektion 4). Es gibt weder
  Überladung noch Standardargumente.

```
-- Lesson 3: procedures with parameters and results, declared in any order (result: 5224).
proc kmain(u: u64) -> u64 in boot
    return box_surface(2, 3, 4) * 100 + box_volume(2, 3, 4)
end

proc area(w: u64, h: u64) -> u64 in any
    return w * h
end

-- Surface of a box: two of each of its three different faces.
proc box_surface(w: u64, h: u64, d: u64) -> u64 in any
    return 2 * (area(w, h) + area(h, d) + area(w, d))
end

proc box_volume(w: u64, h: u64, d: u64) -> u64 in any
    return area(w, h) * d
end
```

Die Oberfläche ist 2 × (6 + 12 + 8) = 52 und das Volumen 24, das Ergebnis
also 5224.

Eine Falle: Der Compiler prüft nicht, dass eine Prozedur mit Ergebnis auf
jedem Pfad zurückkehrt. Wer am Ende herausfällt, gibt zurück, was zufällig im
Ergebnisregister steht. Beenden Sie jede solche Prozedur mit einem `return`.

## Statics

Eine Prozedur ohne Ergebnis verrichtet ihre Arbeit, indem sie etwas ändert,
das den Aufruf überdauert. Das einfachste solche Ding ist ein *Static*, eine
globale Variable, auf oberster Ebene deklariert als `static calls : u64`. Ein
Static ohne Initialisierer beginnt bei null; `static limit : u64 = 10`
beginnt bei 10. Jede Prozedur kann es lesen und mit `<-` ändern. Statics sind
die Art, wie TamXOs-Module ihren Zustand halten – hinter dem Rücken des
Programmierers findet keine Heap-Allokation statt.

```
-- Lesson 3: procedures without a result change a static; boot code may call boot and any code (result: 13).
static calls : u64
static weight : u64

proc count_call() in any
    calls <- calls + 1
end

proc add_weight(w: u64) in any
    count_call()
    weight <- weight + w
end

-- Start-up work: only boot code may call it.
proc setup() in boot
    add_weight(5)
end

proc kmain(u: u64) -> u64 in boot
    setup()
    add_weight(3)
    add_weight(2)
    return weight + calls
end
```

`setup` addiert 5, `kmain` addiert 3 und 2, und `count_call` läuft dreimal:
10 + 3 = 13.

## Kontexte

Jede Prozedur hat einen Kontext, der sagt, wann sie laufen darf:

| Kontext | Bedeutung |
| --- | --- |
| `boot` | Startcode; `kmain` muss `in boot` sein |
| `irq` | Interrupt-Handler |
| `thread` | Thread-Code; seit M14 der Weg des Kernels zu den Shell-Befehlen |
| `any` | Code, der überall sicher ist; der Standard, wenn `in` fehlt |

Die Regel: **Eine Prozedur darf Prozeduren ihres eigenen Kontexts und
`in any`-Prozeduren aufrufen.** `kmain` (boot) darf `setup`
(boot) und `add_weight` (any) aufrufen; `add_weight` darf `count_call` (any)
aufrufen, aber nicht `setup`. Der Checker erzwingt das – ein Aufruf einer
`in boot`-Prozedur aus einer `in any`-Prozedur ergibt
`cannot call 'setup' (context boot) from context any`. Im Kernel verhindert
das, dass Interrupt-Handler (`in irq`) Startcode erreichen. Für Ihre eigenen
Programme heißt das: Schreiben Sie Hilfsprozeduren `in any`, wie es der
Kernel tut, und schreiben Sie es aus, obwohl es der Standard ist.

Seit M14 hat die Regel zwei Ergänzungen, und sonst ist nichts erlaubt: Eine
`boot`-Prozedur darf auch `thread`-Prozeduren aufrufen, und die Lebensdauer
einer Arena ist ein eigener Kontext, in den `boot`- und `thread`-Prozeduren
aufrufen dürfen (Lektion 16). M37 brachte den Kontext `core` für den Code des
Kernels auf den anderen Kernen der Maschine; nichts im Kurs braucht ihn, und
[types.md](../language/types.md#der-kontext-core) erklärt ihn.

## Zum Ausprobieren

- Rufen Sie in `03-statics.tmxl` `setup()` aus `add_weight` auf und lesen Sie
  die Meldung.
- Geben Sie `area` einen dritten Parameter, lassen Sie aber die Aufrufe
  unverändert; die Meldung lautet `call takes 3 arguments, 2 given`.
- Entfernen Sie `return` aus `box_volume`. Das Programm lässt sich weiterhin
  übersetzen – und sein Ergebnis wird unvorhersehbar.

## Übungen

**3.1** Schreiben Sie `cube(x: u64) -> u64` und
`sum_of_cubes(a: u64, b: u64) -> u64`, das `cube` zweimal aufruft, und geben
Sie `sum_of_cubes(3, 4)` zurück. Erwartetes Ergebnis: 91.

**3.2** Dieses Programm lässt sich nicht übersetzen. Lesen Sie die Meldung,
beheben Sie das Programm mit der kleinstmöglichen Änderung und führen Sie es
aus. Erwartetes Ergebnis: 20.

```
-- Exercise 3.2 as given: it does not compile.
proc double(x: u64) -> u64 in boot
    return x * 2
end

proc quadruple(x: u64) -> u64
    return double(double(x))
end

proc kmain(u: u64) -> u64 in boot
    return quadruple(5)
end
```

**3.3** Halten Sie einen Kontostand in einem Static. Schreiben Sie
`deposit(amount: u64)` und `withdraw(amount: u64)`, beide ohne Ergebnis,
zahlen Sie dann 100 und 50 ein, heben Sie 30 ab, zahlen Sie 5 ein und geben
Sie den Kontostand zurück. Erwartetes Ergebnis: 125.

Lösungen: [Anhang](appendix-solutions.md#lektion-3).

Siehe auch: [declarations.md](../language/declarations.md#proc) ·
[types.md](../language/types.md#kontexte) ·
[statements.md](../language/statements.md#return)
