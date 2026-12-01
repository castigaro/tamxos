# Roadmap 2 – der Desktop, die Programme und die Kerne

[roadmap.md](roadmap.md) endet mit Version 0.7.0: TamXOs startet auf
einem PC neben Debian oder Windows, hat seinen eigenen Compiler,
Dateisysteme, SSH, einen Desktop mit einem Terminalfenster und einem
Login in der Statusleiste und einen einzigen Kern, der jeden Treiber aus
einer Schleife abfragt. `run` führt ein Programm höchstens zehn Sekunden
aus, während alles andere wartet.

Diese Roadmap macht daraus ein Desktop-System: einen Startbildschirm mit
Logo und Login-Dialog, Fenster mit den üblichen Knöpfen, Programme, die
als Prozesse in eigenen Fenstern laufen, einen Dateimanager, einen
Editor für TamXL-Programme und alle Kerne der Maschine. Die Regeln der
ersten Roadmap bleiben: Jeder Meilenstein endet mit einem Stand, der auf
`tamxos-next` startet, seine Tests besteht, in beiden Sprachen in der
Doku beschrieben ist und nach dem Merge `tamxos` und den Lenovo
erreicht.

## Die Ideen, sortiert

Die Liste unten ist die Wunschliste des Nutzers, gruppiert und in die
Reihenfolge gebracht, in der eins auf dem anderen aufbauen kann;
Ergänzungen sind mit *ergänzt* markiert.

1. **Shell und Statusleiste** – der Prompt zeigt das Verzeichnis; das
   Terminal scrollt zurück; die Uhrzeit steht in der Statusleiste; die
   Uptime zeigt Stunden und Minuten, `uptime -h` ebenso.
2. **Fenster** – minimieren, maximieren, schließen; mehrere Fenster;
   die Shell als Desktop-Symbol, gestartet, wenn sie gebraucht wird;
   eine Notshell auf Strg+Alt+F9; ein Ausschaltknopf neben der
   IP-Adresse mit Abmelden, Neustart und Herunterfahren.
3. **Startbildschirm und Login** – ein Logo, ein Startbildschirm in den
   Farben der Videos, Login und erste Einrichtung (Tastaturlayout,
   erstes Passwort) in einem Dialog darüber statt in der schmalen
   Zeile.
4. **Programme als Prozesse** – ein Programm hat sein eigenes Fenster;
   `ps` listet die Prozesse mit einer Id, `kill` beendet einen, `top`
   zeigt die Auslastung der Prozessoren, den Speicher und die
   Programme.
5. **Der Dateimanager** – zwei Spalten, Maus und Tastatur, links und
   rechts Laufwerke und Verzeichnisse, öffnen, verschieben, umbenennen
   und mehr.
6. **Der Editor** – ein Verzeichnis als Baum geöffnet, ein Tab je
   `.tmxl`-Datei, speichern, Syntax-Hervorhebung wie in der
   VS-Code-Erweiterung, Kopieren und Einfügen, Einrücken, ein Programm
   starten und testen, eine Shell im Editor, eine Debug-Konsole mit den
   Meldungen des Programms.
7. **Mehrere Kerne** – TamXOs nutzt alle Prozessorkerne; `top` zeigt
   jeden.

Die Kerne kommen mit Absicht zuletzt: Prozesse laufen zuerst in
Zeitscheiben auf einem Kern, die beiden Programme entstehen darauf, und
die Kerne übernehmen dann Arbeit, die es schon gibt. Die beiden
Programme sind TamXL-Programme auf der Platte, die TamXOs beim Start
selbst übersetzt, damit sie Prozesse wie die eigenen Programme des
Nutzers sind und der Editor ein Programm genauso startet wie der Desktop
den Dateimanager.

## M31 – Shell und Statusleiste, Version 0.8.0 (im Container erreicht)

Die kleinen Dinge, die die Shell angenehm machen, bevor der Desktop
seine Form ändert.

- **Der Prompt zeigt, wo man ist**: `tamxos:~$ ` zu Hause,
  `tamxos:/mnt/linux$ ` nach `cd`, und `#` statt `$` für einen Admin,
  wie unter Linux. Derselbe Prompt über SSH. Jeder Test, der auf
  `tamxos:/# ` wartet, lernt den neuen Prompt.
- **Scrollen**: Das Terminal behält 1000 Zeilen; Umschalt+Bild auf und
  Umschalt+Bild ab, das Mausrad über dem Fenster sowie Strg+Pos1 und
  Strg+Ende bewegen sich darin; neue Ausgabe springt ans Ende; eine
  schmale Marke am rechten Rand des Fensters zeigt, wo man ist. Der
  Browser-Client und der native Viewer reichen das Rad weiter
  (*ergänzt*: ihr Protokoll kennt noch kein Rad-Ereignis).
- **Die Uhr**: Die Statusleiste zeigt die Uhrzeit neben der Uptime, aus
  der CMOS-Uhr von M25c; `date` druckt Datum und Uhrzeit; `timezone
  +02:00` (Admins) setzt den Versatz in `/etc/timezone`, Standard UTC;
  keine Sommerzeitregeln, der Nutzer setzt den Versatz (*ergänzt*).
- **Die Uptime in Stunden und Minuten**: Die Statusleiste zeigt `up 3 h
  12 min` (`up 2 d 3 h` nach einem Tag); `uptime` behält seine Sekunden
  und `uptime -h` druckt dieselben Worte wie die Leiste.

Version 0.8.0. Test: `kernel/tests/shell_test.tmxl` für den Prompt und
`uptime -h`, `scripts/console-test.ps1` für das Scrollen und die Leiste.

Im Container erreicht (ADR 0046, `docs/kernel/m31-design.md`): Der
Prompt nennt das Verzeichnis mit `~` und `#`; `kernel/clock.tmxl`
liefert die Uptime in Worten, `date` und `timezone` mit
`/etc/timezone`, und die Statusleiste zeigt `up 3 h 12 min` neben
`HH:MM`; das Terminal behält 1000 Zeilen und blättert sie mit
Umschalt+Bild auf, Umschalt+Bild ab, Strg+Pos1, Strg+Ende und dem Rad
von der lokalen Tastatur und Maus (die PS/2-Maus im IntelliMouse-Modus,
die HID-Rad-Usage), vom Browser und vom nativen Viewer (eine Nachricht
`WHEEL` im Desktop-Protokoll), mit einer Marke am Fensterrand. Das
Blättern wird in `kernel/tests/desktop_test.tmxl` auf einem
RAM-Framebuffer geprüft.

## M32 – Fenster, Version 0.9.0 (im Container erreicht)

Der Desktop lernt, mehr als ein Fenster zu halten, damit Programme
später je eins bekommen.

- **Fensterrahmen**: eine Titelleiste mit dem Namen und drei Knöpfen:
  minimieren, maximieren (der ganze Bildschirm unter der Statusleiste,
  noch einmal stellt zurück) und schließen; verschieben an der
  Titelleiste, Größe ändern an Kanten und Ecken (der orange Griff
  bleibt); Alt+F4 schließt, Alt+Tab wechselt den Fokus; das Fenster mit
  dem Fokus hat die hellere Titelleiste.
- **Mehrere Fenster**: bis zu acht, mit einer Reihenfolge in der Tiefe;
  ein Klick holt ein Fenster nach vorn und gibt ihm die Tastatur.
  Minimierte Fenster erscheinen als Knöpfe in der Statusleiste; ein
  Klick holt sie zurück. Das Terminal wird eine Komponente mit eigenem
  Zustand, damit vier Shell-Fenster zugleich offen sein können, jedes
  mit eigener Shell.
- **Die Desktop-Fläche**: das Dunkelblau der Videos mit Symbolen am
  linken Rand – jetzt `Shell`, mit M35 und M36 `Files` und `Edit` –,
  geöffnet mit Doppelklick oder Enter nach den Pfeiltasten. Die Shell
  startet nicht mehr von selbst: Eine Sitzung beginnt mit dem leeren
  Desktop, und das letzte Fenster zu schließen behält die Sitzung.
- **Notshell**: Strg+Alt+F9 öffnet jederzeit, solange jemand angemeldet
  ist, ein Shell-Fenster über allem, auch wenn ein Programm die
  Tastatur hält oder jedes Fenster geschlossen ist; F12 zeigt weiter
  das Boot-Log.
- **Ausschaltknopf**: am rechten Ende der Statusleiste neben der
  IP-Adresse; sein Menü bietet Abmelden, Neustart und Herunterfahren;
  die letzten beiden nur für Admins, beide nach einem
  Bestätigungsdialog.
- **Dialoge** (*ergänzt*): ein modaler Dialog mit Titel, Text,
  Textfeldern und Knöpfen, vom Kernel gezeichnet, jetzt vom
  Ausschaltmenü genutzt und in M33 vom Login.

Version 0.9.0. Test: `kernel/tests/desktop_test.tmxl` für
Fensterreihenfolge, Treffer und Knöpfe auf einem RAM-Framebuffer;
`scripts/console-test.ps1` und `scripts/desktop-test.ps1` für die
Fenster, über QMP und den Browser gesteuert.

Im Container erreicht (ADR 0047, `docs/kernel/m32-design.md`): Das
Terminal ist eine Komponente (`kernel/term.tmxl`), und der Desktop hält
bis zu acht Fenster in Tiefenreihenfolge, neu gezeichnet über
Schadensrechtecke (`kernel/draw.tmxl`); Shell-Fenster haben je eine
Shell, öffnen sich mit Enter oder dem Symbol und versetzt, tragen
Minimieren, Maximieren und Schließen, und minimierte sitzen als Knöpfe
in der Leiste; Alt+Tab, Alt+F4 und Strg+Alt+F9 kommen aus den Scan-Codes
der Konsole (die Notshell auch aus Browser und nativem Viewer als
`ESC[20;7~`); Dialoge (`kernel/dialog.tmxl`) sind modale Fenster, und
das Menü des Ausschaltknopfs meldet ab, startet neu oder fährt nach
einer Bestätigung herunter, die letzten beiden für Admins. `exit`
schließt ein Fenster, die Sitzung läuft ohne eins weiter.

## M33 – Startbildschirm, Logo und Login, Version 0.10.0 (im Container erreicht)

- **Das Logo**: der Name `TamXOs` in der eigenen 8×8-Schrift des
  Kernels mit nur dem X in Orange, wie die Statusleiste ihn heute
  zeichnet – gewählt aus sechs Konzepten, die mit der Roadmap
  entstanden. Es ist ein String und eine Farbe, der Kernel braucht
  keine Bitmap; ein SVG aus den Glyphen-Bytes der Schrift ist die
  Vorlage für README, Doku und Videos, und ein späterer neuer Name
  ändert den String.
- **Der Startbildschirm**: Hintergrund `#1B2A41`, das Logo in der Mitte,
  darunter die Version, unten die Adresse der Maschine, wie in den
  Videos; er steht, solange niemand angemeldet ist, und kommt nach
  `logout` oder dem Ende der Sitzung zurück.
- **Der Login-Dialog** über dem Startbildschirm: Felder für Nutzer und
  Passwort, eine Layout-Auswahl `us`/`de` (die Wahl gilt für diese
  Tastatur; `keymap` behält den Standard), Enter meldet an, Esc leert,
  ein falsches Passwort wird im Dialog gesagt, `desktop in use` ebenso.
- **Die erste Einrichtung**: Auf einem Stick oder einer frischen
  Installation fragt der Dialog nach dem Tastaturlayout und dann
  zweimal nach tams Passwort, statt des Texts in der Leiste; er geht
  weiter zum Desktop.
- **Das Browser-Login** und der native Viewer übernehmen Logo und
  Farben (*ergänzt*).

Version 0.10.0. Test: `scripts/console-test.ps1` meldet sich durch den
Dialog an, `scripts/stick-test.ps1` setzt das erste Passwort darin,
`scripts/desktop-test.ps1` sieht die Seite mit dem Logo.

Im Container erreicht (ADR 0048, `docs/kernel/m33-design.md`): Das Logo
ist der Name in der Schrift des Kernels in vierfacher Größe mit dem X in
Orange, auch als `docs/assets/logo.svg` in der README und auf der
Anmeldeseite des Browsers; der Startbildschirm mit Logo, Version und
Adresse steht, solange niemand angemeldet ist, und Login und erster
Start der Konsole erscheinen als Dialog mit Feldern darauf
(`DLG_ROW_FIELD`), die Tastaturzeile wechselt `us`/`de` mit Tab oder
einem Klick für diese Anmeldung; läuft eine ferne Sitzung, bleibt die
lokale Anmeldung im Feld der Statusleiste.

## M34 – Programme als Prozesse, Version 0.11.0 (im Container erreicht)

Die größte Kernel-Änderung dieser Roadmap: Programme blockieren den
Kernel nicht mehr und werden Prozesse.

- **Ein Programm auf der Platte**: ein Verzeichnis mit `main.tmxl` und
  den Dateien, die es per `use` einbindet, oder eine einzelne Datei.
  `start <pfad>` übersetzt es mit dem Compiler von TamXOs im
  eingeschränkten Prüfmodus von `run` und führt es als Prozess aus;
  `run` bleibt für den Zehn-Sekunden-Fall.
- **Zeitscheiben**: Der APIC-Timer unterbricht ein laufendes Programm,
  sichert seine Register und kehrt in die Schleife des Kernels zurück,
  die die Treiber bedient und das nächste Programm fortsetzt; ein
  Programm hält die Maschine nie fest. Der Run-Bereich von 192 MiB wird
  ein Pool aus Regionen, eine je Prozess, mit eigenem Stack und
  Schutzseiten; die Härtung aus M29 macht den Code eines Programms
  ausführbar und seine Daten nicht.
- **Dienste**: Ein Programm erreicht den Kernel nur über `sys.*`:
  `sys.write` in sein Log, `sys.window` für ein Fenster gegebener Größe
  und mit Titel mit einem Pixelpuffer in der Region des Programms, den
  der Desktop kopiert, `sys.event` für Tasten, Maus, Größenänderung und
  Schließen, `sys.open`, `sys.read`, `sys.write_file`, `sys.list` und
  dergleichen auf den Dateisystemen mit den Rechten des Nutzers,
  `sys.time`, `sys.sleep`, `sys.exit` sowie `sys.spawn` und `sys.kill`
  für den Editor. Welcher Code was rufen darf, ist Sache des Typprüfers:
  Der Programmkontext erreicht `sys.*` und sonst nichts, und der
  Speicher des Kernels gelangt nie in die Region eines Programms, außer
  über die Puffer, die er herausgibt.
- **Die Shell**: `ps` (Id, Nutzer, Zustand, CPU-Anteil, Speicher,
  Name), `kill <id>`, `top` (aktualisiert sich bis `q`: Auslastung,
  belegter und freier RAM, die Prozesse), `log <id>` (die
  `sys.write`-Ausgabe des Programms und seine Fehler). Das Fenster
  eines Programms zu schließen schickt ihm das Schließ-Ereignis und
  beendet es nach einer Sekunde, wenn es nicht von selbst endet. Ein
  Fehler beendet nur das Programm und landet mit der Adresse in seinem
  Log.
- **Zwischenablage** (*ergänzt*): `sys.clip_put`/`sys.clip_get`, eine
  Zwischenablage für die Terminalfenster und die Programme.

Version 0.11.0. Test: `kernel/tests/proc_test.tmxl` (zwei Programme in
Zeitscheiben, ein Kill, ein Fehler in einem lässt das andere laufen);
`scripts/proc-test.ps1` startet Programme über SSH, prüft `ps`, `top`
und `kill` und eine Endlosschleife, die die Shell nicht anhält.

Im Container erreicht (ADR 0049, `docs/kernel/m34-design.md`): Die
oberen 48 MiB des Run-Bereichs sind acht Regionen von 6 MiB, `start`
übersetzt eine Datei oder die `main.tmxl` eines Verzeichnisses in eine
davon, und die Hauptschleife lässt die Prozesse in Scheiben von 20 ms
laufen, wobei der Timer den Frame eines unterbrochenen Prozesses sichert
und `iretq` ihn fortsetzt; ein Intrinsic `sys.call(n, p, b, c)` über den
Slot `sys_call` trägt jeden Dienst (exit, yield, sleep, time, window,
flush, event, die Dateiaufrufe mit den Rechten des Nutzers,
Zwischenablage, spawn, kill, args), gehüllt in `lib/sys.tmxl`, das der
Kernel einbettet; ein Prozess kann ein Fenster öffnen, das der Desktop
kopiert, mit Tasten, Maus, Rad, Fokus und Schließen als Ereignissen und
einem Kill eine Sekunde nach einem ignorierten Schließen; `ps`, `kill`,
`log`, `top` (aktualisiert bis `q`) und Umschalt+Einfg für die
Zwischenablage im Shell-Fenster; der Stacküberlauf eines Programms wird
noch nicht gefangen, `/boot` und `/mnt` warten auf den Dateimanager.

## M35 – Das Toolkit und der Dateimanager, Version 0.12.0 (im Container erreicht)

- **Das Toolkit**: eine Bibliothek aus TamXL-Quellen auf der Platte
  unter `/lib/ui/` (mit dem Kernel installiert): Fenster, Panel, Liste,
  Baum, Textfeld, Knopf, Menü, Dialog, Tabs, Textansicht,
  Terminalansicht, mit Tastatur- und Mausbehandlung und Fokus, gezeichnet
  in den Puffer des Programms mit der Schrift des Kernels.
- **Files**: zwei Spalten mit je einem Laufwerk und Verzeichnis (`/`,
  `/boot`, `/mnt/<name>`, Home), darüber je eine Pfadzeile und der
  freie Platz des Volumes; Tab wechselt die Spalte, Pfeile bewegen,
  Enter öffnet, Rücktaste geht nach oben, Einfg oder Leertaste
  markiert, F3 zeigt an (Text und Hex), F4 bearbeitet (öffnet den
  Editor aus M36), F5 kopiert, F6 verschiebt oder benennt um, F7 legt
  ein Verzeichnis an, F8 löscht nach Rückfrage, F10 beendet, Strg+R
  liest neu; die Maus klickt, doppelklickt, zieht zwischen den Spalten
  und öffnet mit der rechten Taste ein Menü; Kopien vieler Dateien
  zeigen ihren Fortschritt und lassen sich anhalten.
- *Ergänzt*: Tippen filtert die Liste, Sortieren nach Name, Größe oder
  Datum, eine Filtermaske wie `*.tmxl`, Eigenschaften mit Größe,
  Besitzer, Rechten und Daten und `chmod`/`chown` für Admins, ein
  Verzeichnisvergleich, der Unterschiede markiert, Lesezeichen für die
  Mounts, „Shell hier öffnen" und die Mounts von `mount` ohne die Shell
  erreichbar.

Version 0.12.0. Test: `kernel/tests/ui_test.tmxl` für das Toolkit auf
einem RAM-Puffer, `scripts/files-test.ps1` steuert das Programm über
QMP: kopieren, verschieben, umbenennen und löschen mit Prüfsummen vorher
und nachher.

Im Container erreicht (ADR 0050, `docs/kernel/m35-design.md`): Das
Toolkit lebt im Kernel als `lib/ui/` (`ui.tmxl`, `keys.tmxl`,
`widgets.tmxl`: ein Baukasten aus Records, die dem Programm gehören,
gezeichnet mit der Schrift des Kernels über `font`), der Dateimanager
als `programs/files/`, gestartet vom zweiten Symbol des Desktops oder
mit `start /programs/files/main.tmxl`; die Dienste `dir`,
`stream_begin/put/end`, `space`, `chmod`, `chown`, `open_shell` und
`cwd` kamen hinzu, und `read`, `stat`, `mkdir`, `remove` und `rename`
erreichen `/boot` und `/mnt`; Konsole und beide Viewer senden F1 bis
F11. Von den Ergänzungen sind der Filter, die Sortierungen, die Maske,
die Eigenschaften mit `chmod` und `chown`, der Vergleich, die
Lesezeichen und die Shell im Verzeichnis des Fensters da; eine
Terminal-Ansicht und Daten für andere Volumes nicht.

## M36 – Der Editor, Version 0.13.0 (im Container erreicht)

- **Edit**: öffnet ein Verzeichnis als Baum links und eine Datei je
  Tab; Bearbeiten mit Rückgängig und Wiederholen, Kopieren, Ausschneiden
  und Einfügen über die Zwischenablage, Tab und Umschalt+Tab rücken eine
  Auswahl ein, Enter behält die Einrückung, Suchen und Ersetzen, Gehe
  zu Zeile, Zeilennummern, Klammerpaare; Strg+S speichert mit
  LF-Zeilenenden; neue Datei, Umbenennen und Löschen im Baum.
- **Farben** wie in der VS-Code-Erweiterung: Schlüsselwörter orange,
  Kommentare grün, Strings, Zahlen, Typen; der Lexer ist der des
  Compilers, als Kopie unter `/lib/tamxl/`, die der Editor per `use`
  einbindet.
- **Prüfen, Starten und Testen**: Check lässt den Prüfer des Compilers
  über `sys.check` laufen und zeigt die Meldungen in einer
  Problemansicht mit unterstrichener Zeile; F5 startet das Programm über
  `sys.spawn` mit seinem Log in der Debug-Konsole (Ausgabe, Fehler mit
  der Zeile aus der Map); Stop beendet es; Test führt es mit den Rechten
  von `test` für Admins aus.
- **Eine Shell im Editor**: eine Terminalansicht, die über `sys.shell`
  mit einer eigenen Shell spricht, dieselbe Komponente, die der Desktop
  nutzt.
- *Ergänzt*: eine Lektion für den Kurs nur, wenn sich die Programm-API
  als etwas Lernenswertes erweist; der Nutzer entscheidet.

Version 0.13.0. Test: `scripts/edit-test.ps1` öffnet ein Programm,
ändert es, speichert, prüft mit und ohne Fehler, startet es und liest
die Debug-Konsole.

Im Container erreicht (ADR 0051, `docs/kernel/m36-design.md`): der
Editor lebt im Kernel als `programs/edit/`, gestartet vom dritten
Symbol des Desktops, mit F4 im Dateimanager oder mit `start
/programs/edit/main.tmxl [<Datei>]`; vier Tabs bis 256 KiB mit einem
Verlauf je Tab, die Farben aus `lib/tamxl/lexer.tmxl`, von einem Test
mit dem Lexer des Compilers abgeglichen. Die Dienste sind `spawn_with`
(mit `SPAWN_DEBUG` und `SPAWN_TEST`), `check`, `info`, `log`, `shell`
und `stay`; der Generator führt eine Zeilentabelle, sodass ein Fehler
seine Zeile nennt und eine Bereichsprüfung ihre Prozedur. Die
Terminal-Ansicht ist das `Term` des Desktops, in die Pixel des
Programms gezeichnet, mit einer Shell, die die Hauptschleife füttert.
Umschalt und Strg mit den Pfeilen und Umschalt+Tab kamen in die
Tastaturbelegung und beide Viewer. Die Prüfung meldet nur den ersten
Fehler. Der Kurs bekam Lektion 17, Programme und Fenster (`start`, die
Anfragen der Bibliothek, eine Datei, ein Fenster mit dem Toolkit), mit
Episode 18 der Videos.

## M37 – Mehrere Kerne, Version 0.14.0 (im Container erreicht)

- **Die Kerne starten**: Die MADT nennt sie (vier auf dem Lenovo); INIT
  und SIPI starten jeden mit einem Trampolin im eigenen Assembler des
  Projekts, mit eigenem Stack, GDT, IDT und APIC-Timer; das Boot-Log
  sagt `smp: 4 cpus`; der Container bekommt `TAMXOS_SMP` (`-smp`), der
  Lenovo seine vier Kerne; ein einzelner Kern oder einer, der nicht
  kommt, bleibt beim Ein-Kern-Scheduler aus M34.
- **Der Kernel auf dem ersten Kern, die Programme auf den anderen**:
  Jeder Treiber und der Desktop bleiben in der Schleife des ersten
  Kerns, sodass nichts im Kernel eine Sperre braucht; die anderen Kerne
  nehmen Prozesse aus einer Bereit-Warteschlange; ein Dienstaufruf wird
  eine Nachricht in einem Ring, den der erste Kern beantwortet, ein
  Interprozessor-Interrupt weckt die wartende Seite. Welche Daten ein
  Kern anfassen darf, ist wieder Sache des Typprüfers: ein Kontext für
  Code auf den anderen Kernen, der nur die Ringe erreicht.
- **`top`** zeigt die Auslastung jedes Kerns; `selftest: smp` lässt ein
  Programm auf jedem Kern laufen; die Fuzz-Tests aus M29 laufen auf
  einem Kern neben dem Kernel.

Version 0.14.0. Test: `scripts/smp-test.ps1` auf `tamxos-next` mit
`-smp 4`: Vier Programme mit je einer engen Schleife zeigen vier
beschäftigte Kerne in `top`, während Shell und Desktop antworten;
`kill` für jedes.

Im Container erreicht (ADR 0052, `docs/kernel/m37-design.md`): Das
Trampolin ist ein `asm proc` mit 16-, 32- und 64-Bit-Teilen, das nach
`0x8000` kopiert wird, und das Boot-Log sagt `smp: 4 cpus` unter UEFI und
SeaBIOS. Statt Ringen hat jeder Kern ein Postfach mit einem Eintrag
(`Core`), und es wandert der Prozess statt seiner Dienstaufrufe: Der erste
Kern gibt einen bereiten Prozess einem freien Kern, wenn sein nächster
Befehl sein eigener Code ist, und ein Dienstaufruf von einem Kern bringt
den Prozess über ein Tor zurück, sodass jeder Dienst weiter auf dem ersten
Kern läuft. Der Kontext `core` und Statics `in core` sind in beiden
Compilern, mit Kernsicherheit für die `any`-Prozeduren, die Kern-Code
aufruft. `top` zeigt die Last jedes Kerns, `ps` den Kern; `start -t`
startet einen Kernel-Test als Prozess, und `dev-test` führt den Fuzz-Test
des Netzwerks so auf einem Kern aus; die des Webservers und von SSH sind
größer als eine Prozessregion und bleiben bei `test` auf dem ersten Kern.

## Optionen danach

[roadmap3.md](roadmap3.md) greift sie auf, mit den losen Enden von M36 und
M37 zuerst.

- Die Auflösung des Bildschirms von der Firmware (GOP- und VBE-Modi)
  statt 1024×768 auf jedem PC.
- Eine Schrift mit den Latin-1-Zeichen, damit Umlaute in Shell und
  Editor erscheinen.
- Weitere Programme: ein Betrachter für Bilder und Text, ein
  Taschenrechner, eine Uhr.
- Die Optionen der ersten Roadmap: Grenzprüfungen in der Sprache, das
  Entsperren der Platte über SSH, FUSE auf dem Host-Werkzeug.

## Wie die Runden laufen

Ein Meilenstein ist eine Runde und ein Pull Request; M34 und M36 dürfen
zwei brauchen. Eine Runde:

1. ADR unter `docs/decisions/`, Designseite `docs/kernel/mNN-design.md`
   mit deutschem Gegenstück, der Plan darin vor dem Code.
2. Kernel und Programme, der Host-Test, das Skript auf `tamxos-next`;
   die ganze Suite auf `tamxos-next` vor dem PR.
3. Das Handbuch (`docs/guide/`), die Einführung, wo sich der Desktop
   ändert, der Meilenstein dieser Roadmap als erreicht markiert, beide
   Sprachen.
4. Merge, `scripts/deploy.ps1` auf `tamxos`, der selbst gebaute Kernel
   auf dem Lenovo, ein Blick auf dessen echten Bildschirm, Tastatur und
   Maus.

Der Anteil des Nutzers: jede Runde auf dem eigenen Bildschirm des
Lenovo ausprobieren. Die Versionen folgen der Regel in `CONTRIBUTING.md`:
Die mittlere Zahl steigt mit jeder Runde hier.
