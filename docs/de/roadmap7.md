# Roadmap 7 – Installieren und Gäste vom Stick

[roadmap6.md](roadmap6.md) endet mit M75. TamXOs installiert sich von
seinem Live-Stick, betreibt Gäste mit einer echten Grafikkarte, einem
Sprachmodell und Videos und leitet den Dienst eines Gasts ins LAN
weiter. Was fehlt, ist ein Zugang für jemanden, der es nicht selbst
geschrieben hat: Heute braucht eine Installation vom Stick
Shell-Befehle aus den Anleitungen, und ein Gast-Set wird mit Docker
gebaut und per SSH kopiert. Diese Roadmap macht den Stick zum ganzen
Paket: ein Symbol auf seinem Desktop, das TamXOs auf dem PC davor
installiert, und Gast-Sets auf dem Stick, die das installierte System
übernimmt.

## M76a – Geführte Installation vom Stick, Version 0.69.0 (erreicht)

Ein Symbol „Install“ auf dem Desktop des Live-Sticks startet ein
kleines Programm, das ohne die Doku durch die Installation führt:

- die Sprache (Deutsch oder Englisch) und die Tastatur;
- ein Blick auf diesen PC: UEFI oder BIOS, Kerne und Arbeitsspeicher,
  ob VT-x bereit oder in der Firmware aus ist, ob VT-d an ist, die
  Grafikkarte, jeweils mit der BIOS-Einstellung, die fehlt; TamXOs
  installiert sich so oder so, denn der Hypervisor gehört zum Kernel;
- die Platte mit Größe, Modell und Inhalt (leer, Windows, Linux,
  TamXOs);
- die ganze Platte oder neben Windows oder Linux auf einem UEFI-PC:
  eine freie Lücke, sonst die größte NTFS- oder ext-Partition, um so
  viel verkleinert, wie man wählt; BitLocker, der Schnellstart von
  Windows und ein ruhendes Linux werden in klaren Worten genannt, ein
  BIOS-PC neben Linux verweist auf die Anleitung;
- der Besitzer mit Passwort, die Verschlüsselung und SSH;
- eine Zusammenfassung mit einem Haken zum Bestätigen, dann der
  Fortschritt und ein Neustart.

Das Programm bedient die Shell-Befehle des Sticks in einem
unsichtbaren Shell-Bereich. Eine Installation vom Stick kopiert nur
die Partitionen von TamXOs, so bleibt eine Partition mit Gast-Sets auf
dem Stick.

Test: `setup_test`, `parts_test`, `shell_test`, `proc_test`,
`desktop_test` und `apps_test` auf dem Host; `installer-test` auf
`tamxos-next` installiert vom emulierten Stick per QMP auf die
NVMe-Testplatte; danach wird der Lenovo von einem echten Stick neu
eingerichtet.

Erreicht am 2026-11-15 (ADR 0106, `docs/kernel/m76-design.md`, PR
#189): `installer-test` geht die Seiten des Installers mit Tasten über
QMP bis zur NVMe-Testplatte durch, die mit dem Besitzer als Admin
startet; der Weg neben einem anderen System blieb live ungetestet, da
kein PC mit Windows oder Linux zur Hand ist, und sind die Befehle der
Anleitungen.

## M76b – Gäste vom Stick, Version 0.70.0 (erreicht)

Der Stick trägt fertige Gast-Sets auf einer exFAT-Partition
`TAMXGUEST`, die `write-stick.ps1 -GuestsFrom <Ordner>` im freien
Platz des Sticks anlegt. Ein zweites Programm, „Gäste übernehmen“, auf
dem installierten System findet den Stick, zeigt seine Sets mit einer
kurzen Beschreibung aus einer Datei `about` in jedem, prüft die
Grafikkarte, die ein Set braucht, gegen die dieses PCs und kopiert die
gewählten Sets nach `/vm/<name>/`, die Startwörter mit den Geräten
dieses PCs ausgefüllt. Ein Set, dessen Karte nicht passt, verweist auf
die Anleitung, wie man auf einem anderen PC eines für die vorhandene
Karte baut.

Test: `installer-test` mit einer Partition mit Gast-Sets, die das
kleine linux-Set hält, das das installierte System übernimmt und
startet.

Erreicht am 2026-11-15 (ADR 0107, die zweite Hälfte von
`docs/kernel/m76-design.md`): Das Stick-Image bekommt eine Partition
`TAMXGUEST` mit dem linux-Set, das davon installierte nvme0 startet,
QMP steckt den Stick ein, Guests kopiert das Set nach `/vm/linux` mit
`vm default linux 512`, und der Gast bootet bis zu seinem init.

## M77 – Rohtasten, Version 0.71.0 (erreicht)

Eine Runde nach den Wünschen des Nutzers neben der Roadmap: Programme
bekommen Tasten als Bytes beim Drücken, womit ein Spiel oder sonst
etwas, das auf eine gehaltene Taste reagiert, nichts anfangen kann. Ein
Programmfenster, das danach fragt, bekommt jetzt den Scancode jeder
Taste mit Drücken und Loslassen, auch Strg, Umschalt und Alt allein,
von der eigenen Tastatur und von beiden Viewern.

Test: `keymap_test`, `desktop_test` und `remote_test` auf dem Host und
der Unit-Test des nativen Viewers; `apps-test` hält über QMP Tasten für
das Beispielprogramm `keys.tmxl`.

Erreicht am 2026-11-29 (ADR 0108, `docs/kernel/m77-design.md`): Ein
Spiel mit gehaltenen Tasten lief auf dem Lenovo an seiner eigenen
Tastatur.

## M78 – Ein Tonbaukasten für Programme, Version 0.72.0 (erreicht)

Eine Runde nach den Wünschen des Nutzers: `lib/audio` gibt Programmen,
was ein Spiel oder ein Musikspieler neben `sys_audio_put` braucht.
`mix.tmxl` mischt bis zu 16 Stimmen aus 8- oder 16-Bit-Samples mit
eigener Verstärkung und Tonhöhe zu 48 kHz Stereo, der Uhr voraus;
`opl.tmxl` ist ein FM-Synthesizer nach Art des OPL2-Chips, neun Kanäle
aus zwei Operatoren, über dessen Register gesteuert, damit Musik und
Instrumentbänke für diesen Chip spielen. `programs/fm.tmxl` spielt ihn
von der Tastatur.

Test: `audio_test` auf dem Host; `apps-test` spielt über QMP Noten auf
`fm.tmxl`.

Erreicht am 2026-11-29 (ADR 0109, `docs/kernel/m78-design.md`).

## M79 – Die Rohmaus, Version 0.73.0 (erreicht)

Eine Runde nach den Wünschen des Nutzers: die Maus für ein Programm, wie
M77 ihm die Tasten gab. Ein Programmfenster, das die Maus nimmt,
bekommt ihren Weg und ihre Tasten, solange es oben liegt, unbegrenzt
vom Bildschirm, und der Zeiger des Desktops verschwindet; ein anderes
Fenster oben gibt ihn zurück. Die Webseite sperrt dafür den Zeiger des
Browsers, der native Viewer hält seinen Cursor in seinem Fenster.

Test: `desktop_test` und `remote_test` auf dem Host und der Unit-Test
des nativen Viewers; `apps-test` bewegt und klickt über QMP die Maus für
`mouse.tmxl`.

Erreicht am 2026-11-29 (ADR 0110, `docs/kernel/m79-design.md`).

## M80 – Gleitkommazahlen, Version 0.74.0 (erreicht)

Eine Runde nach den Wünschen des Nutzers, in einem Zug vollständig:
`f64` und `f32` wie in C und Rust, mit benannten Gleitkommatypen,
dezimalen und hexadezimalen Literalen, Arithmetik und Vergleichen nach
IEEE, sättigenden Konvertierungen, Konstanten, die in beiden Compilern
gleich gefaltet werden, den Flags und dem Rundungsmodus von MXCSR und
`lib/math.tmxl` auf dem Stand von `math.h` aus C99. Der Kernel selbst
bleibt ohne Gleitkomma; er schaltet SSE ein und hält einen
FXSAVE-Bereich je Prozess und Thread. Die Runde bereitet TamXInvader
vor, ein 3D-Spiel, das als Nächstes geplant ist.

Test: `cargo test`, die Tests der Compiler mit den Bytes des Seeds, das
Soft-Float gegen Vektoren aus der Hardware, `math_test`, `proc_test` für
die Bereiche; auf `tamxos-next` `programs/floats.tmxl` in `threads-test`
und neben einem Gast in `guest-test`, und die ganze Suite.

Erreicht am 2026-11-29 (ADR 0111, `docs/kernel/m80-design.md`).

## Die Namen TamXOs, TamXL und TamFS, Version 1.0.0 (erreicht)

Vor der ersten Veröffentlichung bekommen das System, seine Sprache und
sein Dateisystem die Namen, die sie behalten, und jede Kennung auf
Platten, in der Firmware und im Speicher ändert sich mit ihnen; ein
Kernel dieser Version liest keine Platte eines früheren Builds, und
Rechner werden von einem neuen Stick aus neu eingerichtet. Die Version
wird 1.0.0.

Test: jeder Test der Stufen 1 bis 3 auf einer frischen Platte von
`tamxos-next`, ein Start über SeaBIOS, `uefi-test` und der Lenovo, neu
eingerichtet vom Stick.

Erreicht am 2026-11-29 (ADR 0112).

## Längere Namen für Verknüpfungen, Version 1.0.1 (erreicht)

Eine Korrektur: Der Name einer Verknüpfung war auf acht Buchstaben,
Ziffern, `-` oder `_` begrenzt, eine Grenze, nach der niemand gefragt
hatte. Ein Name hat jetzt bis zu 32 Zeichen, mit Leerzeichen in
doppelten Anführungszeichen, `~/.shortcuts` trennt Name und Befehl
durch einen Tabulator, und die Beschriftung des Symbols nimmt zwei
Zeilen zu acht Zeichen, sodass ein Spiel als „TamX Invaders“ kommen
kann.

Test: `shell_test` 263, `desktop_test` 63, `deskcore_test` 10; auf
`tamxos-next` Stufe 1 mit `desktop-test`, `console-test`,
`files-test`, `edit-test` und `apps-test`.

Erreicht am 2026-11-29 (ADR 0095, ergänzt).

## M81 – Verknüpfungen wie auf anderen Desktops, Version 1.1.0 (erreicht)

Die Verknüpfungen des Desktops, wie andere Desktops sie haben: ein Bild
von bis zu 30 × 30 Pixeln statt des Buchstabens, angelegt, geändert und
gelöscht mit der rechten Maustaste und einem Formular, jedes Symbol in
eine Zelle eines Rasters gezogen, dessen Plätze in `~/.desktop`
bleiben, Entf auf einer gewählten Verknüpfung nach einer Frage, und 32
Verknüpfungen statt acht. Shell und Desktop teilen den Code der Datei.

Test: shell_test 263, desktop_test 63e und 67; auf `tamxos-next`
Stufe 1, `desktop-test`, `console-test`, `files-test`, `edit-test`,
`apps-test`, `native-test`, `usb-test` und `desk-load-test`.

Erreicht am 2026-11-29 (ADR 0113, `docs/kernel/m81-design.md`).

## Nur, was ein Betriebssystem braucht, Version 1.2.0 (erreicht)

TamXOs liefert nur seine Grundfunktionen. Der Gast-Satz der Grafikkarte
mit Ollama und ffmpeg, der Chat mit `llm.tmxl`, der Videoplayer und die
Videoliste ziehen als Pakete in das Repository `tamxos-apps`, jedes mit
einer Seite, die sagt, was es braucht und wie man es installiert.
`docker/guest/` baut nur noch den kleinen Linux-Gast `linux`, der als
andere Hälfte der Verbindung und Gast der Tests bleibt; das Programm
Guests bleibt. `snd-test` spielt das neue `programs/tone.tmxl` über den
Mischer statt eines Videos, und der Hypervisor bleibt zu den Gästen
kompatibel, die es gibt.

Test: `apps_test`, `shell_test` 263, `desktop_test` 63; auf
`tamxos-next` Stufe 1 mit `guest-test`, `vm-linux-test`, `pass-test`,
`snd-test`, `apps-test`, `desktop-test`, `console-test` und
`installer-test`.

Erreicht am 2026-11-30 (ADR 0114).

## Das Logo der Anmeldeseite, Version 1.2.1 (erreicht)

Eine Korrektur: Die Anmeldeseite des Web-Desktops zeichnete als ersten
Buchstaben ihres Logos noch ein J, denn die Umbenennung von 1.0.0
änderte nur seine Beschriftung. Die eingebettete Kopie in
`clients/web/index.html` hält jetzt dieselben Pixel wie
`docs/assets/logo.svg`.

Test: Stufe 1 auf `tamxos-next` mit `desktop-test` und `tls-test`.

Erreicht am 2026-12-01 (ADR 0048).

## M82 – Vollbild, eine Zeilenkopie und wo die Sitzung gezeigt wird, Version 1.3.0 (erreicht)

Für TamX Invaders (tamxos-apps): Ein Programmfenster mit veränderbarer
Größe kann ohne Rahmen und Statusleiste den ganzen Bildschirm
bedecken (`SYS_FULLSCREEN`, das Spiel fragt auf F11), der Desktop
kopiert die Pixel eines Fensters zeilenweise über das neue `fb_row`,
und `SYS_PLACE` sagt einem Programm, ob die Sitzung auf dem eigenen
Bildschirm der Maschine, bei Viewern oder im Handy-Modus läuft, sodass
es seinen Ton dorthin schicken kann.

Test: `fb_row_test`, `desktop_test` 64, 65 und 82; auf `tamxos-next`
Stufe 1 mit `desktop-test`, `console-test`, `files-test`, `edit-test`,
`apps-test`, `native-test`, `usb-test`, `desk-load-test` und
`pass-test`.

Erreicht am 2026-12-01 (ADR 0116, `docs/kernel/m82-design.md`).

## M83 – Finger für Programme, Version 1.4.0 (erreicht)

Damit TamX Invaders auf einem Handy spielbar wird: Ein Programm nimmt
mit `SYS_TOUCH_RAW` die Finger des Web-Desktops und bekommt für jeden
Finger `EV_TOUCH`, die Seite schickt `TOUCH`, solange der Server
`TOUCH_WANTED` sagt, und im Vollbild zählen Drücken und
Zeiger-Ereignisse ab dem Bild statt ab einer Titelleiste, die das
Fenster nicht mehr hat.

Test: `desktop_test` 83, `remote_test` 4e; auf `tamxos-next` Stufe 1
mit `desktop-test` (mit `programs/fingers.tmxl`), `console-test`,
`files-test`, `edit-test`, `apps-test`, `native-test`, `tls-test` und
`pass-test`.

Erreicht am 2026-12-01 (ADR 0117, `docs/kernel/m83-design.md`).

## Kacheln im Bündel für den Web-Desktop, Version 1.4.1 (erreicht)

Eine Korrektur: Auf einem Handy hinkte der Web-Desktop den Fingern bis
zu einer Sekunde hinterher, denn jede geänderte Kachel kam als eigene
Nachricht, und der Browser behandelt jede Nachricht als eigene Aufgabe.
Der Server schickt einem WebSocket-Viewer die Kacheln einer Runde nun
in einer `TILES`-Nachricht, und die Seite zeichnet einmal je
Animationsbild.

Test: `remote_test` 17; auf `tamxos-next` Stufe 1 mit `desktop-test`,
`tls-test` und `native-test`.

Erreicht am 2026-12-01 (ADR 0118, `docs/kernel/m67-design.md`).

## Die Tastenleiste für Programme mit Rohtasten, Version 1.4.2 (erreicht)

Eine Korrektur: Die Tasten der Leiste des Web-Desktops schickten nur
Tastenbytes, so dass ein Spiel mit Rohtasten keine davon bekam und TamX
Invaders auf einem Handy F11 für das Vollbild nicht erreichte. Jede
Taste schickt nun auch ihren Tastencode, und F11 kommt zu den F-Tasten.

Test: von Hand in der Handy-Emulation von Edge; auf `tamxos-next`
Stufe 1 mit `desktop-test` und `tls-test`.

Erreicht am 2026-12-01 (`docs/kernel/m83-design.md`).

## Wie die Runden laufen

Wie in Roadmap 6: Ein Meilenstein ist eine Runde und ein Pull Request,
mit ADR und Design-Seite zuerst, den Host-Tests und den Skripten auf
`tamxos-next`, den Tests der Stufe der Runde, der Doku in beiden
Sprachen, dann Merge und Lenovo. Die Reihenfolge bestimmt der Nutzer.

[roadmap8.md](roadmap8.md) geht ab M84 weiter: TamXOs auf dem Raspberry
Pi 400.
