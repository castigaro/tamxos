*Deutsche Fassung von [docs/course/README.md](../../course/README.md); das englische Original ist maßgeblich.*

# TamXL lernen – ein Kurs

Dieser Kurs vermittelt Schritt für Schritt TamXL, die Sprache, in der TamXOs
geschrieben ist (Dateien `.tmxl`):
von einem Programm, das eine einzige Zahl zurückgibt, bis zu einem Befehl,
den Sie dem TamXOs-Kernel hinzufügen und über SSH eintippen. Jede Lektion
erklärt einige Ideen, zeigt vollständige Programme, die Sie selbst
ausführen, und endet mit kleinen Übungen. Vollständige Lösungen stehen in
einem Anhang.

Der Kurs folgt dem Referenzhandbuch unter [`docs/language/`](../language/overview.md)
und verweist für Einzelheiten darauf. Wo der Kurs vereinfacht, hat das
Handbuch recht; wo Handbuch und Compiler einander widersprechen, hat der
Compiler recht.

## Was Sie brauchen

Eines von beiden, am besten beides:

- **Das Repository und Rust** auf Ihrem Rechner. Der Seed-Compiler `tamxlc`
  unter `seed/` benötigt Rust (nur die Standardbibliothek, keine Crates). Er
  übersetzt ein Programm und führt es im eigenen Prozess aus – ohne QEMU,
  ohne Container.
- **Ein laufendes TamXOs**, das Sie per SSH erreichen: Port 2222, als `tam`
  mit Ihrem öffentlichen Ed25519-Schlüssel in der `.env` der Installation
  (siehe `scripts/init-env.ps1` und [CONTRIBUTING.md](../CONTRIBUTING.md#secrets)) oder als
  Nutzer, den ein Admin für Sie angelegt hat
  ([das Benutzerhandbuch](../guide/login.md)). Der Kernel hat einen eigenen, in
  TamXL geschriebenen Compiler, und der Shell-Befehl `run`, der jedem Nutzer
  offensteht, verwendet ihn. Dateien gelangen mit `scp` oder `sftp` auf die
  TamXOs-Platte; die Beispiele verwenden `scp -O`, das klassische
  scp-Protokoll.

Lektion 12 ändert den Kernel selbst und braucht beides und dazu eine
Admin-Anmeldung wie `tam`: Nur Admins dürfen einen Kernel mit `install`
einspielen und TamXOs mit `reboot` neu starten.

## Die Beispiele ausführen

Jedes Beispiel ist eine vollständige Datei unter [`examples/`](../../course/examples/).
Ihre erste Zeile ist ein Kommentar, der mit dem erwarteten Ergebnis endet,
zum Beispiel `(result: 42)`.

Auf dem Entwicklungsrechner, vom Wurzelverzeichnis des Repositorys aus:

```
cd seed
cargo run -q --release -- run ../docs/course/examples/01-first-program.tmxl
```

```
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

Die erste Zeile ist die Zusammenfassung des Compilers, die zweite das
Ergebnis des Programms. Auch der Exit-Code von `tamxlc` ist das Ergebnis,
begrenzt auf 100; ein Ergebnis von 0 ergibt also den Exit-Code 0.

Auf TamXOs kopieren Sie die Datei auf die Platte und führen sie in der Shell
aus. Ersetzen Sie `<homeserver>` durch den Namen oder die Adresse des
Rechners, auf dem der Container läuft, und fügen Sie `-i <key file>` hinzu,
wenn Ihr Schlüssel nicht der Standardschlüssel ist:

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

Ein Befehl, den Sie `ssh` übergeben, läuft als eine Zeile in einer frischen
Shell, die danach endet; deshalb erscheinen das Banner und der Prompt. Pfade
auf TamXOs sind relativ zu Ihrem Home – `/` für `tam`, `/home/<name>` für
jeden anderen Nutzer –, und `scp` legt das Verzeichnis `course` an, wenn es
fehlt. Beispiele, die eine andere Datei mit `use` einbinden (Lektionen 10 und
11), brauchen diese Datei hochgeladen neben sich unter demselben relativen
Pfad. Die Programme der Lektion 17 binden `"/lib/sys.tmxl"` ein, das TamXOs
selbst bereitstellt; auf dem Entwicklungsrechner rufen Sie `tamxlc` dafür im
Wurzelverzeichnis des Repositorys auf, wie die Lektion zeigt.

## Lektionen

| Lektion | Thema |
| --- | --- |
| [1 – Das erste Programm](01-first-program.md) | `kmain`, der Ergebniswert, ein Programm auf beiden Rechnern ausführen, Fehlermeldungen |
| [2 – Ganzzahlen und Bindungen](02-integers-and-bindings.md) | Ganzzahltypen, `=`, `var` und `<-`, Arithmetik, Überlauf, `as`, Vorrang |
| [3 – Prozeduren](03-procedures.md) | Parameter, Ergebnisse, `return`, Statics, Kontexte |
| [4 – Kontrollfluss](04-control-flow.md) | `bool`, `if`, `while`, `loop`, `for`, `break`, `continue`, Rekursion |
| [5 – Strings und Bytes](05-strings-and-bytes.md) | `str`, Zeichen, statische Puffer, Zählen, Suchen und Parsen |
| [6 – Records und Zeiger](06-records-and-pointers.md) | Records, `&`, `@T`, `frame@`, Ausgabeparameter, die Spaces `port@` und `mmio@`, `trust` |
| [7 – Arrays](07-arrays.md) | `[T; N]`, Indizierung, Arrays übergeben, ein Stack und ein Ringpuffer |
| [8 – Konstanten, Größen und Byte-Reihenfolge](08-constants-sizes-byte-order.md) | `const`, Konstantenfaltung, `sizeof`, `align`, `u16be`/`u32be`, ein Paket-Header |
| [9 – Prozedurwerte und Hooks](09-procedure-values-and-hooks.md) | Prozedurtypen, Tabellen von Prozeduren, Hooks, die Tests ersetzen |
| [10 – Tests schreiben](10-writing-tests.md) | `use`, Module, der Teststil des Kernels, einen fehlschlagenden Check lesen |
| [11 – Projekt: ein Taschenrechner](11-project-calculator.md) | ein Tokenizer und ein Recursive-Descent-Auswerter für `"2 + 3 * (4 - 1)"` |
| [12 – Abschluss: ein Shell-Befehl](12-capstone-shell-command.md) | `calc` in der Kernel-Shell: testen, bauen und auf TamXOs installieren, über SSH verwenden |
| [13 – Tagged Unions und match](13-tagged-unions.md) | `union`, Union-Literale, `match` mit Bindungen und `else`, `is`, Unions in Statics, lokalen Variablen, Feldern und Arrays |
| [14 – Secret-Werte und Indextypen](14-secret-and-index-types.md) | `secret T` und `secret@T`, die Verwendungen, die der Checker ablehnt, `trust` als Deklassifizierung, ein Vergleich in konstanter Zeit, `type Name = u64` als eigene Indextypen |
| [15 – Ausgabe und Grenzen](15-output-and-limits.md) | `sys.write`, Zahlen und eine Tabelle ausgeben, was `run` bei einem Fault und einem Timeout meldet, der eingeschränkte Modus von `run` und seine Grenze, `test` für Kernel-Tests |
| [16 – Arenen und Lebensdauern](16-arenas-and-lifetimes.md) | `arena` und Lebensdauern, `A@T`, `arena.new`, `arena.used` und `A[i]`, eine volle Arena, `arena.reset` in `thread` und `boot`, Prozeduren `in L`, Wurzeln, die Übergabe an `@T`, was der Checker ablehnt |
| [17 – Programme und Fenster](17-programs-and-windows.md) | `start`, `ps`, `log` und `kill`, `lib/sys.tmxl` und seine Anfrage-Records, Dateien lesen und schreiben, ein Fenster mit Pixeln und Ereignissen, das Toolkit `lib/ui/` |
| [18 – Grenzen](18-bounds.md) | die Indexprüfung und ihre Zeile, was der Compiler beweist: ein `for`-Zähler, ein schmaler Typ, eine Maske oder ein Rest, die Adresse des Array-Endes, was ungeprüft bleibt |

Jede Lektion ist in sich abgeschlossen: Sie wiederholt, was sie aus früheren
Lektionen braucht, in einem Satz und verweist darauf zurück. Sie der
Reihenfolge nach zu lesen, ist dennoch der einfachste Weg.

Nach dem Kurs macht [TamXL für Fortgeschrittene](../advanced/README.md)
mit den größeren Themen weiter, die nicht für Anfänger sind, zuerst mit
Threads.

## Übungen und Lösungen

- Jede Lektion endet mit zwei oder drei Übungen, nummeriert nach Lektion
  (Übung 4.2 ist die zweite Übung von Lektion 4). Jede nennt, welches
  Ergebnis Ihr Programm liefern soll.
- [appendix-solutions.md](appendix-solutions.md) gibt jede Lösung vollständig
  mit einer kurzen Erklärung wieder.
- Dieselben Lösungen sind Dateien unter [`solutions/`](../../course/solutions/),
  benannt `NN-exercise-M.tmxl` (`04-exercise-2.tmxl`). Wie bei den Beispielen
  endet die erste Zeile jeder Datei mit ihrem erwarteten Ergebnis. Ein Modul,
  das eine Lösung verwendet, hat einen eigenen Namen (`10-bits.tmxl`) und kein
  erwartetes Ergebnis; prüfen Sie es mit `tamxlc check`.
- Die Lösungen von Lektion 12 verwenden die echte Kernel-Shell
  (`use "../../../kernel/shell.tmxl"`) mit den x86-Prozeduren hinter ihren
  `arch_*`-Namen, mit dem Wechsel und den Kernen, die die Shell erreicht
  (`use "../../../kernel/arch/x86/kernel.tmxl"`), und übersetzen
  daher die gesamte Shell mit dem Compiler und dem Netzwerk-Stack dahinter.

Versuchen Sie eine Übung, bevor Sie nachsehen; ein falsches Ergebnis oder
eine Fehlermeldung gehört zur Übung.

## Eine Anmerkung dazu, was Programme können

Die Programme der Lektionen 1 bis 11, 13, 14 und 16 geben nichts aus. TamXL hat
keine Konsolenbibliothek und allokiert nie von selbst, und ein Programm, das
mit `tamxlc run` oder dem `run` der Shell gestartet wird, darf keine Hardware
berühren. Seine einzige Ausgabe ist die Zahl, die `kmain` zurückgibt. Text
wird als Bytes behandelt – in `str`-Literalen und in statischen Puffern – und
vom Programm selbst geprüft. Lektion 12 zeigt, wie die Ausgabe des Kernels
zustande kommt: Die Shell schreibt über ihren Ausgabe-Hook in die
SSH-Verbindung. Seit M11 gibt ein Programm auf TamXOs mit `sys.write` aus
(Lektion 15); `tamxlc run` auf dem Entwicklungsrechner verwirft diese Ausgabe,
sodass ein Ergebnis nie von ihr abhängt. Lektion 17 geht weiter: Seit M34
ist ein mit `start` gestartetes Programm ein Prozess mit Dateien und einem
Fenster, und unter `tamxlc run` antwortet jeder Dienst mit 0; deshalb nennt
die erste Zeile jedes ihrer Beispiele beide Ergebnisse.

Ein Programm, das abstürzt – eine Dereferenzierung eines Nullzeigers, eine
Division durch null –, beendet auf dem Entwicklungsrechner `tamxlc`. Auf TamXOs
fängt `run` den Fault seit M11 ab und meldet ihn, stoppt eine Endlosschleife
nach 10 Sekunden, und der Kernel läuft weiter (Lektion 15). Ein Index hinter
einem Array hält das Programm mit seiner Stelle an (Lektion 18); ein Schreiben
über einen Zeiger kann den Kernel unter `test` weiterhin beschädigen; probieren
Sie riskanten Code daher zuerst auf dem Entwicklungsrechner aus.

Der Kurs beschreibt TamXL in Version 0, so wie beide Compiler sie während
des Meilensteins M14 akzeptieren. M8 fügte das Label `secret` für Werte in
kryptografischem Code hinzu und M10 benannte Ganzzahltypen (beides in Lektion
14); M9 fügte Tagged Unions mit `match` und `is` hinzu (Lektion 13); M11
fügte `sys.write` und den eingeschränkten Modus von `run` hinzu (Lektion 15);
M14 fügte Arenen mit Lebensdauern hinzu (Lektion 16). M34 bis M36 fügten
Prozesse, die Programmbibliothek und das Toolkit hinzu, aber kein
Sprachmerkmal; Lektion 17 nutzt sie mit der Sprache der früheren Lektionen.
`secret`, `union`,
`match`, `case`, `is`, `type` und `arena` sind Schlüsselwörter; verwenden Sie
sie nicht als Namen.
