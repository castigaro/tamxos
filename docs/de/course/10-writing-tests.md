*Deutsche Fassung von [docs/course/10-writing-tests.md](../../course/10-writing-tests.md); das englische Original ist maßgeblich.*

# Lektion 10 – Tests schreiben

**Ziel:** ein Programm in ein Modul und einen Test aufteilen, den Test im Stil
des Kernels schreiben, ein fehlschlagendes Ergebnis lesen und die eigenen
Tests des Kernels auf dem Entwicklungsrechner und auf TamXOs ausführen.

Zur Erinnerung: Das Ergebnis eines Programms ist der Rückgabewert von
`proc kmain(u: u64) -> u64 in boot` (Lektion 1). Zeichenfolgen werden als
Zeiger und Länge übergeben (Lektion 5); Hooks lassen einen Test
Abhängigkeiten ersetzen (Lektion 9).

## Module und use

Ein Modul ist eine Datei ohne `kmain`, die andere Dateien mit einer Zeile wie
`use "10-wordcount.tmxl"` am Anfang verwenden:

- Der Pfad ist relativ zum Verzeichnis der Datei, die das `use` enthält; `..`
  steigt eine Ebene auf. Auf TamXOs funktionieren dieselben Pfade auf dem
  TamFS-Datenträger.
- Eine Datei wird nur einmal gelesen, egal wie oft sie verwendet wird, und
  Deklarationen dürfen sich dateiübergreifend in beliebiger Reihenfolge
  aufeinander beziehen.
- Alle globalen Namen – Konstanten, Statics, Prozeduren – teilen sich einen
  Namensraum über alle Dateien eines Programms. Eine zweite Deklaration eines
  Namens ist der Fehler `'X' is already defined at file:line`. Deshalb setzt
  jedes Kernel-Modul seinen Namen ein Präfix voran: `wc_words`, `pci_scan`,
  `tcp_output`.

Hier ist ein Modul mit drei Prozeduren:

```
-- Word statistics over bytes: separators, the number of words and the length of the longest word.

-- Space, tab, carriage return and line feed separate words.
proc wc_is_space(c: u8) -> bool in any
    return c == ' ' or c == '\t' or c == '\r' or c == '\n'
end

-- Number of words in the n bytes at p.
proc wc_words(p: @u8, n: u64) -> u64 in any
    var words: u64 = 0
    var inside = false
    for i in 0 .. n do
        if wc_is_space(p[i]) then
            inside <- false
        elif not inside then
            inside <- true
            words <- words + 1
        end
    end
    return words
end

-- Length of the longest word in the n bytes at p, 0 when there is none.
proc wc_longest(p: @u8, n: u64) -> u64 in any
    var best: u64 = 0
    var run: u64 = 0
    for i in 0 .. n do
        if wc_is_space(p[i]) then
            run <- 0
        else
            run <- run + 1
            if run > best then best <- run end
        end
    end
    return best
end
```

`tamxlc check` übersetzt eine Datei, ohne sie auszuführen, und `kmain` ist dort
optional:

```
cd seed
cargo run -q --release -- check ../docs/course/examples/10-wordcount.tmxl
```

```
checked: 3 procedures, 6 statics, text 614 bytes, 0 trust casts
```

## Ein Test im Stil des Kernels

Ein Host-Test ist ein Programm, das ein Modul ohne Hardware ausübt und über
sein Ergebnis berichtet:

- Er bindet das zu testende Modul mit `use` ein und deklariert
  `proc kmain(u: u64) -> u64 in boot`.
- Er gibt 0 zurück, wenn jede Prüfung besteht, und eine eigene Zahl ungleich
  null für die erste Prüfung, die fehlschlägt. Die Zahl sagt Ihnen, welche
  Prüfung Sie ansehen müssen.
- Prüfungen sind in nummerierte Schritte gruppiert, die jeweils mit einem
  einzeiligen Kommentar eingeleitet werden, der sagt, was geprüft wird.
- Kleine Helfer passen das Modul an bequeme Testeingaben an, etwa `words`
  unten, das einen `str` in einen Zeiger und eine Länge verwandelt.
- Er berührt nie Hardware. Stattdessen verwendet er statische Arenen,
  Ersatzmodule und Hooks.

```
-- Lesson 10: host test of 10-wordcount.tmxl in the kernel's style (result: 0).
use "10-wordcount.tmxl"

proc words(s: str) -> u64 in any
    return wc_words(&s.bytes[0], s.len)
end

proc kmain(u: u64) -> u64 in boot
    -- 1: the empty text and a text of separators have no words.
    if words("") != 0 then return 1 end
    if words(" \t\r\n ") != 0 then return 1 end

    -- 2: one word, with and without separators around it.
    if words("tamxos") != 1 or words("  tamxos  ") != 1 then return 2 end

    -- 3: several separators between words count once.
    if words("a  b\t\tc\r\nd") != 4 then return 3 end

    -- 4: the counter works on part of a buffer, given as a pointer and a length.
    t = "one two three"
    if wc_words(&t.bytes[0], 7) != 2 then return 4 end
    if wc_words(&t.bytes[4], 9) != 2 then return 4 end

    -- 5: the longest word, including one at the very end.
    if wc_longest(&t.bytes[0], t.len) != 5 then return 5 end
    return 0
end
```

```
cargo run -q --release -- run ../docs/course/examples/10-wordcount_test.tmxl
```

```
checked: 5 procedures, 6 statics, text 1224 bytes, 0 trust casts
result: 0
```

Im Kernel liegen Tests in einem Verzeichnis `tests/` neben dem Modul und sind
nach ihm benannt: `kernel/net/checksum.tmxl` wird von
`kernel/net/tests/checksum_test.tmxl` getestet, das mit
`use "../checksum.tmxl"` beginnt.

## Einen Fehlschlag lesen

Diese Datei enthält eine Prozedur mit einem Fehler und ihren Test:

```
-- Lesson 10: a module procedure with a bug and its test, which reports the failing check (result: 3).

-- Limits v to the range lo to hi.
proc clamp(v: u64, lo: u64, hi: u64) -> u64 in any
    if v < lo then return lo end
    if v > hi then return lo end
    return v
end

proc kmain(u: u64) -> u64 in boot
    -- 1: a value inside the range stays.
    if clamp(5, 1, 10) != 5 then return 1 end
    -- 2: a value below the range becomes lo.
    if clamp(0, 1, 10) != 1 then return 2 end
    -- 3: a value above the range becomes hi.
    if clamp(99, 1, 10) != 10 then return 3 end
    -- 4: the bounds themselves stay.
    if clamp(1, 1, 10) != 1 or clamp(10, 1, 10) != 10 then return 4 end
    return 0
end
```

```
checked: 2 procedures, 6 statics, text 554 bytes, 0 trust casts
result: 3
```

Das Ergebnis 3 weist auf Prüfung 3: Ein Wert oberhalb des Bereichs sollte zu
`hi` werden. Der Exit-Code von `tamxlc` ist ebenfalls 3, sodass ein Skript Erfolg
von Fehlschlag unterscheiden kann, ohne die Ausgabe zu lesen. Übung 10.2
verlangt von Ihnen, den Fehler zu beheben.

Wenn ein Schritt mehrere Prüfungen mit derselben Nummer enthält, wie Schritt 4
oben, sagt Ihnen ein Fehlschlag den Schritt; teilen Sie den Schritt auf, wenn
Sie mehr wissen müssen.

## Die Tests des Kernels ausführen

Auf dem Entwicklungsrechner, ein Test nach dem anderen:

```
cd seed
cargo run -q --release -- run ../kernel/net/tests/checksum_test.tmxl
```

```
checked: 5 procedures, 8 statics, text 1231 bytes, 0 trust casts
result: 0
```

Auf TamXOs führt die Shell dieselbe Datei mit dem eigenen Compiler aus:
`test kernel/net/tests/checksum_test.tmxl` (`test` führt die eigenen Tests des
Kernels ohne die Einschränkungen aus, die `run` Programmen auferlegt, siehe
Lektion 15, und ist daher nur für Admins wie `tam` gedacht). Das Skript
`scripts/dev-test.ps1`
lädt `tamxos.toml`, die Boot-Dateien, die Seite des Web-Clients und jede
`.tmxl` unter `kernel/` mit `scp` hoch, führt dann über SSH jede
`*_test.tmxl` unter einem Verzeichnis `tests/` aus und gibt eine Zeile pro
Test aus:

```
OK: sources uploaded
OK: kernel/crypto/tests/chacha_test.tmxl (N s)
...
OK: N tests passed on TamXOs in N s
```

`-Only <pattern>` wählt Tests aus (`-Only checksum_test.tmxl`) und `-SkipUpload`
verwendet die Dateien wieder, die bereits auf dem Datenträger liegen. Beim
Meilenstein M7 brauchten alle 34 Tests etwa 40 Sekunden, Upload und Logins
eingeschlossen; ein fehlschlagender Test gibt `FAIL:` mit der letzten Zeile
seiner Ausgabe aus, meist `result: N`.

Wie die Tests des Kernels Hardware vermeiden, zum Nachschlagen:

- `kernel/tests/desktop_test.tmxl` zeichnet in ein statisches Array, das es mit
  `trust mmio@u32 &pixels[0]` als Gerätespeicher betrachtet;
- `kernel/tests/pmm_stub.tmxl` ersetzt den Allokator für physische Frames;
- `kernel/tests/shell_test.tmxl` lenkt die Ausgabe der Shell und das
  Blockgerät auf RAM (Lektion 9).

## Zum Ausprobieren

- Lassen Sie Prüfung 5 von `10-wordcount_test.tmxl` den Wert 6 erwarten und
  sehen Sie das Ergebnis 5.
- Fügen Sie einen Schritt 6 hinzu, der `wc_words` an einem Text mit einem Tab
  ganz am Ende prüft.
- Benennen Sie `wc_words` im Modul in `words` um. Der Test hat bereits eine
  Prozedur dieses Namens, und der Fehler nennt beide Stellen:
  `'words' is already defined at 10-wordcount_test.tmxl:4`.

## Übungen

**10.1** Schreiben Sie einen Test für `wc_longest` aus
`examples/10-wordcount.tmxl`, in einer eigenen Datei in einem anderen
Verzeichnis (verwenden Sie `"../examples/10-wordcount.tmxl"` aus `solutions/`).
Prüfen Sie mindestens: keine Wörter, ein Wort, das längste Wort an erster,
mittlerer und letzter Stelle, und jedes Trennzeichen. Erwartetes Ergebnis: 0.

**10.2** Beheben Sie den Fehler in `10-buggy_test.tmxl` mit der kleinstmöglichen
Änderung. Der Test muss danach bestehen. Erwartetes Ergebnis: 0.

**10.3** Schreiben Sie ein Modul `10-bits.tmxl` mit `bits_count(v: u64) -> u64`
(die Anzahl der gesetzten Bits) und `bits_reverse8(b: u8) -> u8` (die Bits
eines Bytes in umgekehrter Reihenfolge) sowie einen Test, der es mit vier
nummerierten Schritten verwendet. Erwartetes Ergebnis: 0.

Lösungen: [Anhang](appendix-solutions.md#lektion-10).

Siehe auch: [tooling.md](../language/tooling.md#host-tests) ·
[style.md](../language/style.md#host-tests) ·
[declarations.md](../language/declarations.md#programmstruktur)
