*Deutsche Fassung von [docs/course/01-first-program.md](../../course/01-first-program.md); das englische Original ist maßgeblich.*

# Lektion 1 – Das erste Programm

**Ziel:** ein vollständiges TamXL-Programm schreiben, es auf dem
Entwicklungsrechner und auf TamXOs ausführen und verstehen, warum seine
Ausgabe eine einzige Zahl ist.

## Ein Programm ist eine Prozedur namens kmain

Hier ist das kleinste vollständige Programm:

```
-- Lesson 1: the smallest complete program (result: 42).
proc kmain(u: u64) -> u64 in boot
    return 42
end
```

Zeile für Zeile:

- `-- ...` ist ein Kommentar; er reicht bis zum Zeilenende. Die erste Zeile
  jeder Datei in diesem Kurs sagt, was die Datei tut und welches Ergebnis
  sie liefert.
- `proc` deklariert eine Prozedur. `kmain` ist der Name, den der Compiler
  sucht: Dort beginnt das Programm.
- `(u: u64)` ist der eine Parameter, den `kmain` haben muss. `u64` ist eine
  vorzeichenlose 64-Bit-Ganzzahl. Der Runner übergibt immer 0; die Programme
  in diesem Kurs ignorieren ihn.
- `-> u64` besagt, dass `kmain` einen `u64` zurückgibt.
- `in boot` nennt den *Kontext* der Prozedur. `kmain` muss im Kontext `boot`
  laufen; Lektion 3 erklärt Kontexte.
- `return 42` beendet die Prozedur mit dem Wert 42, und `end` schließt sie.

Der Wert, den `kmain` zurückgibt, ist die Ausgabe des Programms. Der Runner
gibt ihn als `result: 42` aus. Aus einem solchen Programm heraus kann nichts
ausgegeben werden: TamXL hat keine Konsolenbibliothek, die Sprache
allokiert nie von selbst Speicher, und ein so ausgeführtes Programm darf
keine Hardware berühren. Daher berechnet jedes Programm der Lektionen 1 bis
11 eine Zahl. Das ist weniger einschränkend, als es klingt – Lektion 10
verwendet denselben Mechanismus für die Tests des Kernels, wo 0 bedeutet:
„jeder Check hat bestanden“.

## Auf dem Entwicklungsrechner ausführen

Vom Wurzelverzeichnis des Repositorys aus:

```
cd seed
cargo run -q --release -- run ../docs/course/examples/01-first-program.tmxl
```

```
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

`tamxlc run` parst die Datei, prüft sie, erzeugt x86-64-Maschinencode im
Speicher des eigenen Prozesses und ruft `kmain(0)` auf. Es kommen weder
Assembler noch Linker noch C-Bibliothek zum Einsatz. Die Zeile `checked:`
zählt, was übersetzt wurde: eine Prozedur (`kmain`), sechs Statics (der
Compiler fügt jedem Programm `handler_stubs`, `kernel_end`,
`sys_services`, `sys_low`, `sys_high` und `sys_trap` hinzu), 58 Bytes
Maschinencode und keine `trust`-Casts (Lektion 6). Auch der Exit-Code
von `tamxlc` ist das Ergebnis, begrenzt auf 100.

## Auf TamXOs ausführen

Der Kernel enthält einen eigenen, in TamXL geschriebenen Compiler, der
denselben Maschinencode erzeugt. Kopieren Sie die Datei auf die
TamXOs-Platte und führen Sie sie aus:

```
scp -O -P 2222 docs/course/examples/01-first-program.tmxl tam@<homeserver>:course/01-first-program.tmxl
ssh -p 2222 tam@<homeserver> "run course/01-first-program.tmxl"
```

```
TamXOs shell. Type help.
tamxos:/# run course/01-first-program.tmxl
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

Sie können sich auch mit `ssh -p 2222 tam@<homeserver>` anmelden und
`run course/01-first-program.tmxl` am Prompt `tamxos:/#` eintippen. Mit einer
eigenen Anmeldung ersetzen Sie `tam` durch Ihren Nutzernamen; die Pfade sind
dann relativ zu Ihrem Home.

Ein kurzes Programm braucht nicht einmal `scp`. Ein Block darf direkt vor
`end` enden, sodass ein ganzes Programm in eine Zeile passt, und der
Shell-Befehl `write` speichert den Rest seiner Zeile in einer Datei:

```
tamxos:/# write one.tmxl proc kmain(u: u64) -> u64 in boot return 6 * 7 end
wrote 50 bytes to one.tmxl
tamxos:/# run one.tmxl
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

Eine Shell-Zeile umfasst höchstens 256 Bytes.

## Kommentare, Literale und Zeilen

```
-- Lesson 1: comments, number literals and an expression over two lines (result: 1018).

-- The program starts in kmain; its result is the program's output.
proc kmain(u: u64) -> u64 in boot
    -- Decimal, hexadecimal and binary literals; _ separates digit groups.
    return (1_000 + 0x10
            + 0b10)
end
```

- Ganzzahlliterale sind dezimal (`1000`), hexadezimal (`0x10`) oder binär
  (`0b10`); `_` darf Ziffern gruppieren. `0x` und `0b` müssen kleingeschrieben
  sein.
- Ein Zeilenumbruch beendet eine Anweisung. In runden oder eckigen Klammern
  werden Zeilenumbrüche ignoriert; das ist die einzige Möglichkeit, einen
  Ausdruck in der nächsten Zeile fortzusetzen. Ohne die Klammern ist
  `return 1_000 + 0x10`, gefolgt von `+ 0b10` in der nächsten Zeile, ein
  Fehler.
- Leerzeilen und Kommentarzeilen dürfen überall stehen.

Das Ergebnis ist 1000 + 16 + 2 = 1018.

## Wenn etwas nicht stimmt

Der Compiler hält beim ersten Fehler an und gibt ihn als
`error: file:N: message` mit der Zeilennummer `N` aus. Drei Fehler, die Ihnen
früh begegnen werden:

| Fehler | Meldung |
| --- | --- |
| `in boot` nach `-> u64` weggelassen | `kmain must take one parameter and run in boot` |
| `return answer`, ohne dass `answer` deklariert ist | `unknown name 'answer'` |
| eine Zeile endet auf `+`, der Rest steht in der nächsten Zeile | `expected an expression, found end of line` |

Auf TamXOs gibt die Shell dieselbe Meldung `file:N: message` aus, ohne
`error: `. Alle Meldungen sind aufgeführt in [checker.md](../language/checker.md),
[grammar.md](../language/grammar.md#parserfehler) und
[lexical.md](../language/lexical.md#lexer-fehler).

## Zum Ausprobieren

- Ändern Sie 42 in 300. Die Ergebniszeile zeigt 300, der Exit-Code von `tamxlc`
  ist 100.
- Löschen Sie `in boot` und lesen Sie die Meldung.
- Ersetzen Sie `return 42` durch `return 6 *` mit `7` in der nächsten Zeile
  und lesen Sie die Meldung; setzen Sie dann Klammern um `6 * 7`, über beide
  Zeilen hinweg, und sehen Sie, dass es funktioniert.

## Übungen

**1.1** Schreiben Sie ein Programm, dessen Ergebnis die Anzahl der Sekunden
eines Tages ist. Erwartetes Ergebnis: 86400.

**1.2** Schreiben Sie ein einzeiliges Programm (es muss mit dem Shell-Befehl
`write` funktionieren), dessen Ergebnis die Anzahl der Minuten einer Woche
ist. Führen Sie es nach Möglichkeit auf TamXOs aus, sonst mit `tamxlc run`.
Erwartetes Ergebnis: 10080.

**1.3** Geben Sie die Summe aus dem Hexadezimalliteral `0xFF` und dem
Binärliteral `0b1010_1010` zurück. Erwartetes Ergebnis: 425.

Lösungen: [Anhang](appendix-solutions.md#lektion-1).

Siehe auch: [overview.md](../language/overview.md) ·
[tooling.md](../language/tooling.md) · [lexical.md](../language/lexical.md) ·
[declarations.md](../language/declarations.md#kmain)
