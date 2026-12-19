# Der Editor

`Edit` ist ein Programm von TamXOs (ADR 0051), mit dem man
TamXL-Programme auf TamXOs selbst schreibt: ein Verzeichnis als Baum,
Dateien in Tabs mit den Farben der VS-Code-Erweiterung und darunter
eine Ansicht mit den Problemen einer Prüfung, der Debug-Konsole eines
Laufs und einem Terminal. Er startet vom dritten Symbol des Desktops,
mit F4 im Dateimanager auf dem Eintrag unter dem Cursor oder mit
`start /programs/edit/main.tmxl [<Datei oder Verzeichnis>]`, kürzer
`edit [<Datei>]`, in einer Shell einer Desktop-Sitzung; ohne Sitzung bekommt er kein Fenster und
endet sofort.

Mit einer Datei gestartet, öffnet der Editor deren Verzeichnis als
Baum und die Datei in einem Tab; mit einem Verzeichnis dieses
Verzeichnis; ohne Argument das Arbeitsverzeichnis (vom Symbol aus das
Home).

## Das Fenster

Oben die Werkzeugleiste: Save, Check, Run, Stop, Test, Find, Undo und
Redo, rechts das Verzeichnis des Baums. Links der Baum, rechts die Tabs
und der Text mit Zeilennummern. Darunter die Ansicht mit drei Tabs:
Problems, Debug console und Terminal. Ganz unten die Statuszeile: Zeile
und Spalte, `changed`, solange die Datei ungespeicherte Änderungen hat,
`running` mit der ID, solange ein gestartetes Programm läuft, und die
letzte Meldung.

Der Teil, der die Tasten bekommt, hat den orangen Rahmen oder Namen;
F4 gibt sie vom Baum an den Text an die Ansicht weiter, ein Klick
ebenso. Der Maximieren-Knopf lässt das Fenster den Bildschirm unter der
Statusleiste füllen, wie groß er auch ist (M46, M56b): Der Text bekommt die
zusätzlichen Zeilen und Spalten, die Ansicht behält ihre Höhe.

## Tasten

Überall:

| Taste | Tut |
| --- | --- |
| F4 | gibt die Tasten zwischen Baum, Text und Ansicht weiter |
| F5 | speichert und startet das Programm |
| Umschalt+F5 | hält das laufende Programm an |
| F6 | speichert und prüft das Programm |
| F7 | speichert und startet das Programm wie `test`, ohne die Einschränkung; für Admins |
| F9 | zeigt den nächsten Tab der Ansicht: Problems, Debug console, Terminal |
| F3, Umschalt+F3 | findet den zuletzt gesuchten Text, vorwärts oder rückwärts |
| F10 | beendet den Editor, fragt vorher, wenn Dateien Änderungen haben |
| Strg+S | speichert die Datei |
| Strg+W | schließt den Tab, fragt vorher, wenn er Änderungen hat |
| Strg+N | legt eine neue Datei im Verzeichnis des Baums an und öffnet sie |
| Strg+F | sucht einen Text; die Auswahl ist der Vorschlag |
| Strg+R | ersetzt: fragt den Text, dann den Ersatz; Next ersetzt die gefundene Stelle und sucht die nächste, All ersetzt jede Stelle als eine Änderung |
| Strg+G | geht zu einer Zeile |
| Esc | löscht die Probleme |

Im Text:

| Taste | Tut |
| --- | --- |
| Buchstaben, Ziffern, Zeichen | tippen; eine Auswahl wird ersetzt |
| Enter | eine neue Zeile mit der Einrückung der Zeile darüber |
| Tab, Umschalt+Tab | rücken um vier Leerzeichen ein und zurück: die Zeilen einer Auswahl oder die Stelle und Zeile des Cursors |
| Rücktaste, Entf | löschen vor und nach dem Cursor oder die Auswahl |
| Pfeile | bewegen; mit Umschalt wählen sie aus, mit Strg gehen Links und Rechts wortweise |
| Pos1 | zum ersten Nicht-Leerzeichen der Zeile, dann zu ihrem Anfang |
| Ende | zum Ende der Zeile |
| Bild auf, Bild ab | bewegen um eine Seite |
| Strg+Pos1, Strg+Ende | zum Anfang und Ende des Textes |
| Strg+Bild auf, Strg+Bild ab | der Tab davor und danach |
| Strg+Z, Strg+Y | rückgängig und wiederholen; eine Folge von Tippen wird in einem Schritt zurückgenommen |
| Strg+A | wählt alles aus |
| Strg+C, Strg+X, Strg+V | kopieren, ausschneiden und einfügen über die Zwischenablage |
| Strg+Einfg, Umschalt+Entf, Umschalt+Einfg | kopieren, ausschneiden und einfügen ebenso |

Im Baum:

| Taste | Tut |
| --- | --- |
| Pfeil auf, Pfeil ab, Bild auf, Bild ab, Pos1, Ende | bewegen |
| Enter | öffnet eine Datei in einem Tab, öffnet oder schließt ein Verzeichnis |
| Rechts, Links | öffnen und schließen ein Verzeichnis |
| Einfg | eine neue Datei |
| F2 | benennt den Eintrag um |
| Entf | löscht den Eintrag nach einer Rückfrage; ein Verzeichnis nur, wenn es leer ist |
| Strg+R | liest das Verzeichnis neu |

In der Ansicht: Enter auf Problems öffnet das erste Problem; die Pfeile
und Bild auf rollen die Probleme und die Konsole. Im Terminal geht
jede Taste an seine Shell, Umschalt+Bild auf und Umschalt+Bild ab
rollen seinen Verlauf, Umschalt+Einfg fügt ein, Esc gibt die Tasten an
den Text zurück.

## Die Maus

Ein Klick in den Text setzt den Cursor dorthin, Ziehen wählt aus, ein
Doppelklick wählt das Wort. Das Rad rollt den Text, den Baum oder die
Ansicht unter dem Zeiger. Die Scrollbar am rechten Rand des Texts zeigt,
wo die Ansicht in der Datei steht (0.41.0): Ein Klick über oder unter
ihren Schieber blättert um eine Seite, Ziehen am Schieber fährt durch
die Datei. Ein Klick auf einen Tab zeigt ihn, auf sein
`x` schließt ihn. Ein Klick im Baum wählt, ein Doppelklick öffnet; die
rechte Taste öffnet ein Menü: New file, New directory, Rename, Delete,
Refresh und Open a shell here. Ein Klick auf ein Problem öffnet es; die
Knöpfe der Werkzeugleiste tun, was ihre Tasten tun.

## Farben

Die Farben sind die des VS-Code-Themas „TamXOs Dark“, aus einer Kopie
des Compiler-Lexers unter `/lib/tamxl/lexer.tmxl`: Schlüsselwörter
orange, Kommentare grün, Strings und Zeichen gelb, Zahlen, `true` und
`false` blau, Typen hellblau (`u8` bis `u64`, `i8` bis `i64`, `bool`,
`str` und großgeschriebene Namen mit Kleinbuchstaben, etwa Records),
ein Name vor `(` hellorange, `sys`, `mem` und `cpu` grau, und was der
Compiler nicht lesen würde, rot. Der Rumpf einer `asm`-Prozedur ist
hellblau. Die aktuelle Zeile hat ein dunkles Band und eine orange
Nummer, die Klammer am Cursor und ihr Partner einen orangen Rahmen.

## Prüfen, Starten und Testen

Check, Run und Test speichern zuerst jeden geänderten Tab. Sie
arbeiten auf dem Programm, zu dem die aktive Datei gehört: der
`main.tmxl` ihres Verzeichnisses, wenn es eine gibt, sonst der Datei
selbst.

- **Check** lässt den Prüfer des Compilers wie im eingeschränkten Modus
  laufen und listet den ersten Fehler unter Problems, mit Datei und
  Zeile; die Zeile bekommt eine rote Marke und eine rote
  Unterstreichung. Eine Datei ohne `kmain` besteht, wenn sie stimmig
  ist, sodass sich eine Bibliotheksdatei allein prüfen lässt.
- **Run** startet das Programm als Prozess des Editor-Nutzers und zeigt
  die Debug-Konsole: `run <Pfad>`, was das Programm schreibt, und wie
  es endete, mit seinem Code, `stopped` oder `ended by a fault`. Ein
  Fehler setzt ein Problem an seine Zeile und öffnet es: die Zeile
  selbst bei einer Ausnahme, die Zeile der Prozedur bei einer
  Bereichsprüfung der Sandbox. Ein Programm, das sich nicht übersetzen
  lässt, zeigt seinen Fehler unter Problems.
- **Stop** beendet das laufende Programm.
- **Test** startet das Programm ohne die Einschränkung, wie `test` in
  der Shell; nur Admins dürfen das.

`ps` und `log <ID>` zeigen das gestartete Programm wie jedes andere;
das eigene Log des Editors nennt, was er gespeichert, geprüft und
gestartet hat.

## Das Terminal

Der Tab Terminal hält eine eigene Shell, als Nutzer des Editors in
seinem Arbeitsverzeichnis, gezeichnet vom selben Terminal, das die
Shell-Fenster des Desktops nutzen. `exit` startet eine neue; sie endet
mit dem Editor. Auf der ganzen Maschine gibt es zwei Terminals zugleich.

## Dateien

Der Editor behält die Zeilenenden einer Datei (0.41.1): Eine Datei mit
CR LF wird mit LF gezeigt, die Statuszeile sagt es, sie gilt bis zur
ersten Änderung als unverändert, und Strg+S schreibt wieder CR LF, für
jede Zeile, sobald eine Zeile es hatte.
Dateien auf `/boot` und den Mounts werden mit den Rechten gelesen und
geschrieben, die die Volumes geben, wie im Dateimanager. Auf der
TamXOs-Platte schreibt Strg+S die Datei zuerst als `<Name>.saving` und
setzt sie in einem Schritt an die Stelle der alten, mit deren Besitzer
und Modus; eine volle Platte oder ein Absturz beim Speichern lässt die
alte Datei also ganz.

## Grenzen

- Vier Tabs, jede Datei unter 4 GiB, soweit der Speicher reicht, den
  ein Programm nehmen darf (0.41.0; vorher bis 256 KiB); eine Datei, die
  nicht passt, wird mit `not enough memory for this file` abgewiesen.
  Eine Zeile über 1024 Bytes zeigt ihre ersten 1024.
- Der Verlauf hält je Tab die letzten 1024 Änderungen und 32 KiB ihrer
  Bytes; eine einzelne größere Änderung lässt sich nicht zurücknehmen,
  und die Statuszeile sagt es.
- Die Zwischenablage fasst 1 MiB (vor 0.41.0 4096 Bytes).
- Text ist UTF-8 (M41): Cursor, Rücktaste und Entf nehmen ein ganzes
  Zeichen, Spalten zählen Zeichen, und ein Zeichen jenseits von Latin-1
  erscheint als `?`.
- Eine Prüfung meldet einen Fehler, den ersten, wie der Compiler.
- Ein gestartetes Programm zugleich; seine Debug-Konsole behält die
  letzten 32 KiB.
- Tabs erscheinen als ein Leerzeichen; der Editor schreibt
  Leerzeichen.
