# Der Dateimanager

`Files` ist ein Programm von TamXOs (ADR 0050): zwei Fenster über den
Dateisystemen, die der Kernel erreicht, bedient mit den Tasten der
klassischen Zwei-Fenster-Manager oder mit der Maus. Es startet vom
zweiten Symbol des Desktops oder mit `start /programs/files/main.tmxl`
in einer Shell einer Desktop-Sitzung; ohne Sitzung bekommt es kein
Fenster und endet sofort.

## Das Fenster

Jedes Fenster zeigt ein Verzeichnis: seinen Pfad, die Zahl der
Einträge, den freien Platz seines Volumes und die Einträge,
Verzeichnisse zuerst. Das Fenster mit der Tastatur hat den orangen
Rahmen. Die Tastenleiste unten nennt die wichtigsten Tasten, die
Statuszeile zeigt den Filter und die letzte Meldung.

Das linke Fenster beginnt im Home, das rechte in der Wurzel. Die Wurzel
zeigt `boot`, solange die EFI-Systempartition eingehängt ist, und
`mnt`, solange dort etwas eingehängt ist; `/mnt` listet die Mounts.
Einträge tragen ihre Größe, `/` für ein Verzeichnis, `->` für einen
Link und `?` für alles andere; Größen, Eigentümer und Daten sind die
von TamFS, andere Volumes melden 0 für Eigentümer und Datum.

## Tasten

| Taste | Tut |
| --- | --- |
| Tab | wechselt das Fenster |
| Pfeil auf, Pfeil ab, Bild auf, Bild ab, Pos1, Ende | bewegen den Cursor |
| Enter | betritt ein Verzeichnis, startet den Betrachter auf einer Datei |
| Rücktaste | geht ins Verzeichnis darüber |
| Einfg, Leertaste | markiert den Eintrag und geht eins nach unten |
| F3 | startet den Betrachter auf der Datei unter dem Cursor: Text oder ein BMP-, PPM- oder PGM-Bild ([programs.md](programs.md)) |
| F4 | startet den Editor auf dem Eintrag unter dem Cursor ([editor.md](editor.md)) |
| F5 | kopiert die markierten Einträge, oder den unter dem Cursor, nach einer Rückfrage ins andere Fenster |
| F6 | verschiebt sie dorthin; stehen beide Fenster im selben Verzeichnis, benennt es den Eintrag unter dem Cursor um |
| F7 | legt ein Verzeichnis an, nachdem es nach dem Namen gefragt hat |
| F8 | löscht die markierten Einträge, oder den unter dem Cursor, nach einer Rückfrage |
| F10 | beendet das Programm |
| Strg+R | liest beide Fenster neu |
| Strg+S | wechselt die Sortierung: Name, Größe, Datum (Verzeichnisse immer zuerst) |
| Strg+M | fragt eine Maske: `*.tmxl`, `a*` oder ein Text, den der Name enthält; leer zeigt alles |
| Strg+P | die Eigenschaften: Art, Größe, Eigentümer, Rechte und Stempel; `chmod` und `chown` für den Eigentümer und Admins |
| Strg+D | vergleicht die Fenster und markiert, was dem anderen fehlt oder dort eine andere Größe hat |
| Strg+B | die Lesezeichen: `/`, `/boot`, das Home und jeder Mount |
| Strg+O | öffnet ein Shell-Fenster im Verzeichnis des Fensters |
| Buchstaben | Filter: die Liste behält die Namen, die mit dem Getippten beginnen; die Rücktaste nimmt einen Buchstaben zurück, Esc löscht |
| Esc | hält ein laufendes Kopieren, Verschieben oder Löschen an |

## Die Maus

Ein Klick gibt dem Fenster die Tastatur und wählt den Eintrag, ein
zweiter Klick auf denselben Eintrag binnen einer halben Sekunde öffnet
ihn. Der Knopf `..` rechts in der Pfadzeile eines Fensters geht in das
Verzeichnis darüber, wie die Rücktaste (0.41.2). Das Rad rollt das
Fenster unter dem Zeiger. Ein Druck auf einen
Eintrag und das Loslassen im anderen Fenster kopiert diesen Eintrag
dorthin, nach der Rückfrage. Die rechte Taste öffnet ein Menü mit
denselben Befehlen wie die Tasten. Die Beschriftungen der Tastenleiste
sind ebenfalls Knöpfe.

## Kopieren und Verschieben

Ein Kopieren oder Verschieben durchläuft Verzeichnisse und kopiert
Dateien in Stücken von 32 KiB; die Statuszeile zeigt die Datei und die
erledigten KiB, Esc hält zwischen zwei Stücken an und verwirft die halb
geschriebene Datei; eine Datei dieses Namens, die vorher da war, bleibt,
wie sie war. Ein Verschieben auf demselben Volume ist ein
Umbenennen; über Volumes hinweg ein Kopieren mit anschließendem
Löschen. Kopien gehen nach `/boot` und auf die Mounts ebenso wie von
dort, mit den Rechten, die die Volumes geben: `/mnt` ist für Admins,
ein schreibgeschützter Mount verweigert. Der erste Fehler hält das
Kopieren an und steht in der Statuszeile.

## Grenzen

- Ein Fenster je Programm. Der Maximieren-Knopf lässt es den Bildschirm
  unter der Statusleiste füllen, wie groß er auch ist (M46, M56b); die beiden
  Fenster teilen sich die Breite.
- Eine Liste fasst bis zu 1024 Einträge.
- Namen sind UTF-8; die Schrift zeigt ASCII und Latin-1 (M41), jedes
  andere Zeichen als `?`.
