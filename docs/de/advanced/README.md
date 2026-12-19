*Deutsche Fassung von [docs/advanced/README.md](../../advanced/README.md); das englische Original ist maßgeblich.*

# TamXL für Fortgeschrittene

Der [Kurs](../course/README.md) lehrt TamXL vom ersten Programm bis zu
Prozessen mit Fenstern und den Grenzen von Arrays. Diese Reihe macht
weiter, wo er endet, mit den Teilen der Sprache, die nicht in die ersten
Wochen gehören: Jede Lektion nimmt sich ein größeres Thema vor, das ein
Programm braucht, sobald es echte Arbeit leistet. Sie wächst, wenn TamXL
ein solches Thema dazubekommt.

Sie setzt den Kurs voraus oder dasselbe Wissen: Prozeduren und Kontexte,
Zeiger, Arrays, Prozedurwerte und Programme, die mit `start` laufen.

## Die Beispiele ausführen

Wie im Kurs ([README](../course/README.md#die-beispiele-ausführen)): Jedes
Beispiel ist eine vollständige Datei unter
[`examples/`](../../advanced/examples/), benannt `NN-<name>.tmxl` nach
seiner Lektion, deren erste Zeile mit dem erwarteten Ergebnis endet. Die
Programme binden `/lib/...` mit `use` ein, also starten Sie `tamxlc` auf
dem Entwicklungsrechner vom obersten Verzeichnis des Repositorys aus:

```
cargo run -q --release --manifest-path seed/Cargo.toml -- run --restricted docs/advanced/examples/01-halves.tmxl
```

Auf TamXOs laden Sie die Datei hoch und starten sie mit `start`; `ps`
zeigt das Ergebnis, sobald das Programm `done` ist, und `log <id>`, was
es ausgegeben hat:

```
scp -O -P 2222 docs/advanced/examples/01-halves.tmxl tam@<homeserver>:adv/01-halves.tmxl
ssh -p 2222 tam@<homeserver> "start adv/01-halves.tmxl"
```

Die Beispiele liefern auf beiden Maschinen dasselbe Ergebnis. `tamxlc`
führt sie auf einem Thread aus, weil dort jeder Dienst mit 0 antwortet;
sie sagen es, indem sie die Arbeit selbst tun, wenn kein Thread startet.

## Lektionen

| Lektion | Thema |
| --- | --- |
| [1 – Threads](01-threads.md) | `thread_start` und `thread_join`, der Kontext `worker` und worker-sichere Prozeduren, `shared` Statics und `atomic`, Sperren mit `guarded by` und `locked`, `par_for`, Kanäle, Fehler in Threads, was der Checker nicht sieht |
| [2 – Domains](02-domains.md) | `domain` und `enter`, Statics und Prozeduren einer Domain, Helfer, die in ihr sicher sind, zwei Domains in der Ordnung von `after`, Domains neben Sperren und Atomics, die eigenen Domains des Kernels |

Die Reihe ist vollständig. Spätere Sprachmerkmale haben keine eigene
Lektion; das Sprachhandbuch legt sie fest, darunter Gleitkommazahlen,
`f64` und `f32` mit [`lib/math.tmxl`](../../../lib/math.tmxl) (M80,
[types.md](../language/types.md#gleitkommazahlen),
[intrinsics.md](../language/intrinsics.md#float)), sowie die
zusammengesetzte Zuweisung wie `+=` und benannte Schleifen mit
`break name` und `continue name` (M105,
[statements.md](../language/statements.md#zusammengesetzte-zuweisung)),
und `match` auf Ganzzahlen und Bools mit Werten und Bereichen, `..=`
und `for` mit `by` und `reverse` (M106,
[statements.md](../language/statements.md#match-auf-ganzzahlen-und-bools)),
und die vorzeichenbehafteten `i8` und `i16` (M107,
[types.md](../language/types.md#ganzzahlen)).
Die Runden von [Roadmap 9](../roadmap9.md) bringen die übrigen.

## Übungen und Lösungen

Jede Lektion endet mit Übungen, nummeriert nach Lektion (Übung 1.2 ist
die zweite der Lektion 1). [appendix-solutions.md](appendix-solutions.md)
gibt jede Lösung mit einer kurzen Erklärung; dieselben Lösungen liegen
als Dateien unter [`solutions/`](../../advanced/solutions/), benannt
`NN-exercise-M.tmxl`.
