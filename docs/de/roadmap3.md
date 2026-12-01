*Deutsche Fassung von [docs/roadmap3.md](../roadmap3.md); das englische Original ist maßgeblich.*

# Roadmap 3 – lose Enden und die offenen Optionen

[roadmap2.md](roadmap2.md) endet mit Version 0.14.0: ein Desktop mit
Fenstern, Programme als Prozesse auf jedem Kern der Maschine, ein
Dateimanager und ein Editor. Sie hinterließ eine Liste von Optionen, die
kein Meilenstein aufgegriffen hat, darunter drei aus der ersten Roadmap,
und die letzten Runden ließen ein paar lose Enden zurück.

Diese Roadmap erledigt das, bevor Neues kommt: zuerst die losen Enden,
dann der Bildschirm und die Schrift, dann die Sprache, die Platte, die
Programme und das Host-Werkzeug. Die Regeln bleiben: Jeder Meilenstein
endet mit einem Stand, der auf `tamxos-next` bootet, seine Tests besteht,
in beiden Sprachen dokumentiert ist und nach dem Merge `tamxos` und den
Lenovo erreicht.

## Die Liste, sortiert

1. **Lose Enden von M36 und M37** – ein Kern, der in seinem eigenen Code
   einen Fault auslöst, bleibt bis zum nächsten Start tot; die Fuzz-Tests
   des Webservers und von SSH sind größer als eine Prozessregion und
   bleiben auf dem ersten Kern; der Schritt mit Edge ohne Oberfläche in
   `tls-test` scheitert auf dem Entwicklungsrechner; *ergänzt*:
   `/etc/timezone` hält nur einen festen Versatz, sodass die Uhr den
   Wechsel zur und von der Sommerzeit verpasst.
2. **Der Bildschirm von der Firmware** – jeder PC bekommt heute 1024×768;
   die Auflösung soll aus den GOP-Modi von UEFI oder den VBE-Modi des
   BIOS kommen.
3. *Ergänzt*: **Fernzugang nach Wahl** – Web-Desktop, Viewer und SSH
   lauschen auf jeder Maschine; eine frische Installation soll keinen davon
   öffnen, bis ihr Nutzer wählt, mit SSH als Empfehlung, und jeder soll sich
   aus der Shell umschalten lassen und über Neustarts erhalten bleiben.
4. **Umlaute** – eine Schrift mit den Latin-1-Zeichen, damit ä, ö, ü und
   ß in der Shell, den Fenstern und dem Editor erscheinen und sich auf der
   deutschen Belegung tippen lassen.
5. **Bereichsprüfungen in der Sprache** – heute wird ein Index nur gegen
   die Region des Programms geprüft, nicht gegen sein Array.
6. **Die Platte über SSH entsperren** – eine gesperrte Platte wartet auf
   die Passphrase aus der `.env` oder von der eigenen Tastatur der
   Maschine.
7. **Mehr Programme** – ein Betrachter für Bilder und Text, ein Rechner,
   eine Uhr.
8. **FUSE im Host-Werkzeug** – `tamfs` liest eine TamXOs-Platte unter
   Windows und Linux, kann sie aber nicht einhängen.

## M38 – Lose Enden, Version 0.15.0 (im Container erreicht)

- **Ein Kern kommt zurück**: Ein Kern, der in seinem eigenen Code einen
  Fault auslöste, wird in der nächsten Runde des ersten Kerns mit INIT und
  SIPI neu gestartet, sein Postfach geleert; das Boot-Log und `top` sagen,
  wie oft. Ein Kern, der dreimal einen Fault auslöst, bleibt aus.
- **Kernel-Tests auf einem Kern, alle**: `start -t` lädt einen Test, der
  größer als eine Prozessregion ist, in den Run-Puffer, den `test`
  benutzt, einen solchen Test auf einmal; die Fuzz-Tests des Webservers
  und von SSH laufen dann auf einem Kern wie der des Netzwerks.
- **`tls-test` in Edge**: herausfinden, warum Edge ohne Oberfläche die
  Seite vom Entwicklungsrechner aus nicht mehr über HTTPS lädt, und das
  Skript oder den Server reparieren, je nachdem, was falsch ist.

- **Zeitzonen mit Sommerzeit**: `timezone Europe/Berlin` nennt eine
  Zone; der Kernel kennt die Regeln der Zonen, die `timezone -l` listet
  (die der Europäischen Union mit den letzten Sonntagen im März und
  Oktober um 01:00 UTC, die der Vereinigten Staaten und die festen) und
  stellt selbst um; `date` und die Statusleiste zeigen das Kürzel der Zone
  (`CET`, `CEST`). Ein fester Versatz wie `+01:00` funktioniert weiter. Der
  Lenovo und beide Instanzen bekommen `Europe/Berlin`.

Test: ein Host-Test der Umstellung an beiden Kanten einiger Jahre;
`scripts/smp-test.ps1` mit einem über einen Test-Hook erzwungenen
Kernel-Fault auf einem Kern und dem Kern danach zurück; `dev-test` mit
allen drei Fuzz-Tests auf Kernen; `tls-test` grün.

Im Container erreicht (ADR 0053, `docs/kernel/m38-design.md`): Ein Kern,
der in seinem eigenen Code einen Fault auslöst, wird auf seinem alten
Stack neu gestartet, höchstens zweimal; `cores` listet die Kerne, und
`cores fault <n>` erzwingt für den Test einen Fault. `start -t` legt einen
Test, der nicht in eine Region passt, in den Run-Puffer, sodass alle drei
Fuzz-Tests auf einem Kern laufen. `tls-test` liest die Seite in Edge über
das DevTools-Protokoll, weil Edge 156 `--dump-dom` nicht mehr ausgibt.
`timezone Europe/Berlin` und 32 weitere Zonen stellen von selbst auf und
von Sommerzeit um; der Lenovo und beide Instanzen verwenden
`Europe/Berlin`.

## M39 – Der Bildschirm von der Firmware, Version 0.16.0 (im Container erreicht)

- **UEFI**: Der Loader listet die GOP-Modi und wählt den größten bis
  1920×1080 mit 32-Bit-Pixeln, sonst den aktuellen.
- **BIOS**: Stage 2 listet die VBE-Modi und wählt ebenso, sonst
  1024×768.
- **Der Desktop folgt**: Startbildschirm, Statusleiste, Fenster, Dialoge
  und Konsole nehmen ihre Größe aus der BootInfo; der Browser und der
  native Viewer bekommen die Größe in ihrer ersten Nachricht. `screen` in
  der Shell nennt den Modus und die angebotenen Modi.

Test: die Plattform- und UEFI-Tests mit einer größeren QEMU-Anzeige; der
eigene Bildschirm des Lenovo in seiner nativen Auflösung.

Im Container erreicht (ADR 0054, `docs/kernel/m39-design.md`): Beide Loader
listen jeden Modus mit 32-Bit-Pixeln von 640×480 bis 1920×1200 in der
BootInfo und setzen den größten (QEMU: 1920×1200 unter OVMF und SeaBIOS);
Kernel und beide Viewer folgten schon jeder Größe bis dahin. *Ergänzt*: In
dieser Größe ist der 8×8-Text klein, deshalb wählt `screen <B>x<H>` (Admins)
den Modus des nächsten Starts, gehalten in `/etc/screen` und in Stage 2 und
den Loader auf der ESP eingetragen, auch von jedem späteren `install`;
`screen auto` kehrt zum größten zurück.

## M40 – Fernzugang nach Wahl, Version 0.17.0 (im Container erreicht)

- **`/etc/access`** nennt die Zugänge, die lauschen: `ssh`, `web` (HTTP
  und HTTPS), `viewer` (5900) und `echo` (7, für Tests); `access` in der
  Shell zeigt sie, und `access <zugang> on|off` schaltet einen sofort um
  (Admins); bestehende Verbindungen bleiben.
- **Eine frische Maschine öffnet keinen**: Ein System ohne die Datei öffnet
  nur SSH, wenn es aus einer `.env` eingerichtet wurde (der Container) oder
  sein `tam` schon ein Passwort hat (vor M40 installiert), sonst nichts, und
  schreibt sofort `none`; der erste Start der Konsole fragt nach dem
  Passwort von tam, mit SSH als Empfehlung.
- **Der Container für die Entwicklung** hält SSH offen; Tests öffnen den
  Web-Desktop, den Viewer oder das Echo mit `scripts/access.ps1` und
  schließen sie wieder. Der Container `tamxos` ist weg; `tamxos-next` ist
  die Entwicklungsmaschine, und jede fertige Runde geht auf den Lenovo.

Im Container erreicht (ADR 0055, `docs/kernel/m40-design.md`): Die
Listener folgen `access_apply`, der erste Start der Konsole hat den Schritt
`remote access s w v`, und eine SSH-Sitzung, die SSH schließt, muss `force`
angeben.

## M41 – Umlaute, Version 0.18.0 (im Container erreicht)

- **Die Schrift** bekommt die Latin-1-Zeichen 160 bis 255, gezeichnet in
  denselben 8×8-Zellen; das Terminal des Kernels, die Fenster und das
  Toolkit zeichnen UTF-8 als diese Glyphen.
- **Tippen**: Die deutsche Belegung sendet ä, ö, ü, Ä, Ö, Ü und ß als
  UTF-8, die Konsole und beide Viewer ebenso; der Zeileneditor der Shell
  und der Editor bewegen sich über ein Zeichen, nicht ein Byte.
- **Dateien**: Namen und Inhalte behalten ihr UTF-8; `ls` und der
  Dateimanager zeigen es.
- *Ergänzt*: **größerer Text auf großen Bildschirmen** – ab einer Breite von
  1600 Pixeln zeichnet der Kernel jede Glyphe doppelt so groß (16×16-Zellen,
  Terminalzeilen von 20 Pixeln), sodass die native Auflösung lesbar bleibt;
  `screen` nennt den Maßstab.

Test: ein Host-Test der Schrift und des Zeileneditors; der Konsolentest
tippt einen Umlaut über QMP; der Editor speichert einen.

Im Container erreicht (ADR 0056, `docs/kernel/m41-design.md`): Text
bleibt UTF-8, und eine Zelle hält das Latin-1-Byte eines Zeichens, `?`
für alles darüber; auch `cat` reicht UTF-8 durch; das Euro-Zeichen, das
Latin-1 fehlt, wird nicht gesendet. Ab 1600 Pixeln wird jedes Pixel als
2×2 gezeichnet, Desktop und Viewer sehen also die halbe Größe.

## M42 – Bereichsprüfungen in der Sprache, Version 0.19.0 (im Container erreicht)

- **Der Checker beweist, was er kann**: Ein konstanter Index, eine
  `for`-Schleife über den eigenen Bereich des Arrays und ein Wert eines
  Indextyps unter der Länge brauchen keine Prüfung.
- **Alles andere wird geprüft**: Ein Index außerhalb des Arrays beendet
  ein Programm mit `fault: index <i> out of range <n>` und seiner Zeile; im
  Kernel hält er mit derselben Zeile auf der seriellen Schnittstelle an.
- **Beide Compiler** und das Sprachhandbuch; eine Kurslektion, da dies ein
  Sprachmerkmal ist, mit ihren Videos.

Test: Seed- und Host-Tests für die Beweise und die Prüfungen; die
Beispiele des Kurses behalten ihre Ergebnisse; Größe und Geschwindigkeit
des Kernels davor und danach.

Im Container erreicht (ADR 0057, `docs/kernel/m42-design.md`): etwa 2300
Prüfungen und 380 bewiesene Indizes im Kernel, der um 4,5 % wuchs und sich
so schnell baut wie zuvor; die Zeile nennt den Grundnamen der Datei, und
`&a[i]` darf direkt hinter das Ende zeigen. Lektion 18 des Kurses und
Episode 19 seiner Videos.

## M43 – Die Platte über SSH entsperren, Version 0.20.0 (im Container erreicht)

- Eine gesperrte Platte startet Netzwerk und SSH ohne Dateisystem; tams
  Schlüssel aus der `.env` darf sich an einer Shell anmelden, die nur
  `unlock`, das die Passphrase ohne Echo liest, und `poweroff` kennt.
- Nach dem Entsperren geht der Start weiter wie nach der lokalen
  Abfrage.

Test: `crypt-test` ohne die Passphrase in der ausgerollten `.env`, über
SSH entsperrt.

Im Container erreicht (ADR 0058, `docs/kernel/m43-design.md`):
`scripts/unlock-test.ps1` startet die verschlüsselte Platte von
`tamxos-next` einmal ohne die Passphrase und entsperrt sie über SSH. Der
Start wartet nicht, sondern läuft gesperrt weiter, und `unlock` in einer
beliebigen Shell beendet ihn aus der Hauptschleife. Das Entsperren eines PCs
ohne `.env` über SSH, das eigene Schlüssel außerhalb der verschlüsselten
Platte bräuchte, entfiel als nicht nötig: Die Platte des Lenovo ist
unverschlüsselt.

## M44 – Mehr Programme, Version 0.21.0 (erreicht)

- **Ein Betrachter** für Textdateien und Bilder (BMP und PPM), aus dem
  Dateimanager geöffnet.
- **Ein Rechner** mit Tasten und Maus.
- **Eine Uhr** mit Datum, der Zeitzone aus `/etc/timezone` und einer
  Stoppuhr.
- Jedes ein Programm unter `programs/`, eingebettet wie der Dateimanager
  und vom Desktop aus erreichbar.

Test: ein QMP-Skript je Programm nach Art von `files-test`.

Erreicht (ADR 0059, `docs/kernel/m44-design.md`): `View` liest bis zu
2,5 MiB und zeigt BMP (1 bis 32 Bit, ohne Kompression), PPM und PGM ins
Fenster eingepasst mit Zoom von 1/16 bis 8, alles andere als Text oder
Hex; F3, Enter und der Doppelklick des Dateimanagers starten ihn. `Calc`
rechnet in Millionsteln ohne Gleitkomma, zwölf Stellen vor dem Punkt, von
links nach rechts. `Clock` zeigt die Zeit, das Datum, die Zone mit ihrem
Versatz und eine Stoppuhr mit Runden. Alle drei sind eingebettet und
haben Desktop-Symbole; ein Skript, `scripts/apps-test.ps1`, bedient sie
über QMP und liest ihre Logs.

## M45 – FUSE im Host-Werkzeug (erreicht)

- `tamfs mount <platte> <verz>` spricht unter Linux das FUSE-Protokoll des
  Kernels auf `/dev/fuse` selbst, nur mit der Standardbibliothek wie der
  Rest des Werkzeugs, zuerst nur lesend; eine verschlüsselte Platte fragt
  nach ihrer Passphrase.
- Windows behält `tamfs ls`, `cat` und `get`.

Test: `scripts/tamfs-test.ps1` hängt die Kopie der Platte von
`tamxos-next` auf dem Heimserver ein und vergleicht Dateien.

Erreicht (ADR 0060, `docs/kernel/m45-design.md`): `tamfs <disk> mount
[--allow-other] <dir>` beantwortet die FUSE-Anfragen eines nur lesbaren
Dateisystems selbst; root hängt über `mount(2)` ein, jeder andere Nutzer
über `fusermount3`, das den Deskriptor von `/dev/fuse` übergibt. Eine
verschlüsselte Platte ohne Passphrase-Datei fragt im Terminal, auch
unter Windows. Der Test baut das Linux-Werkzeug unter Windows (Ziel
`x86_64-unknown-linux-musl`, `rust-lld`) und hängt die verschlüsselte
Kopie im Hilfscontainer als root und als normaler Nutzer ein, mit jeder
Prüfsumme, einem abgelehnten Schreiben und dem Ende nach dem Aushängen.
Mit M45 ist Roadmap 3 abgeschlossen.

## Nach Roadmap 3: M46 – Feinschliff vor den Grenzen, Version 0.22.0 (erreicht)

Was der Nutzer am Lenovo gefunden hat, bevor die Speichergrenzen der
Programme fallen (ADR 0061, `docs/kernel/m46-design.md`): Files und Edit
lassen sich maximieren (`sys_resizable`, `EV_RESIZE`, `sys_resize`);
Files zeichnet bei einer bloßen Bewegung des Zeigers nicht mehr neu; Tab
am Login wechselt zwischen Name und Passwort, die Maus klickt die Felder
und einen Knopf `log in`, und die Belegung bleibt die gespeicherte; der
leere Desktop hört auf Tab, die Pfeile, Enter, Leertaste und Esc; eine
USB-Tastatur, -Maus, ein Tablet oder Hub pausiert nach Fehlern und wird
erneut versucht, statt aufzuhören; `hostname` nennt die Maschine in der
Eingabeaufforderung, der Statusleiste und bei DHCP; `edit` und `view`
öffnen die Programme aus einer Shell.

[roadmap4.md](roadmap4.md) greift diese Grenzen auf: Speicher, Prozessoren,
Threads, den Scheduler, den Kernel auf allen Kernen und Swap.

## Wie die Runden laufen

Wie in Roadmap 2: Ein Meilenstein ist eine Runde und ein Pull Request,
mit ADR und Designseite zuerst, dem Host-Test und dem Skript auf
`tamxos-next`, der ganzen Suite vor dem PR, der Doku in beiden Sprachen,
dann Merge, `tamxos` und der Lenovo. Der Anteil des Nutzers: jede Runde
auf dem eigenen Bildschirm des Lenovo ausprobieren und die Reihenfolge
dieser Liste ändern, wann immer ein anderer Punkt wichtiger ist.
