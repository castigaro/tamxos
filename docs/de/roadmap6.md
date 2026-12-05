# Roadmap 6 – Ton, Bildschirm und Connector

[roadmap5.md](roadmap5.md) endet mit Version 0.60.0. TamXOs hat einen
eigenen Hypervisor, einen Debian-Gast mit Platte, Netz, vsock und
gemeinsamem Speicher, die IOMMU, die einem Gast ein echtes Gerät
übergibt, die GTX 1650, dort von NVIDIAs Treiber betrieben, ein
Sprachmodell und Videos mit Ton über den Connector und seinen Desktop
auf dem Handy. Diese Roadmap sammelt, was Roadmap 5 offen ließ und was
die Tage danach zeigten: den Ton der Videos, der auf dem Handy stockt,
die Konsole des Gasts auf dem Monitor und TamXOs' Desktop wieder
darauf, einen eigenen Soundtreiber für TamXOs, Video mit Spulen und
mehr als einem zur Zeit, längere Anfragen an den Gast und die Typen des
Connectors. Das Letzte ist die Forschungsfrage dieser Roadmap, wie der
Speicherraum `guest@` die von Roadmap 5 war; das Übrige ist, was der
tägliche Gebrauch verlangt.

Die Fakten, von denen sie ausgeht (10.11.2026): Drei Runden nach 0.60.0
gingen mit PR #177 ganz zurück, da sie auf dem Handy des Nutzers keinen
besseren Ton und ein schlechteres Bild brachten. Der Diff zeigte dann,
dass nur die dritte Seite und Kacheln berührte, also kamen die ersten
beiden am selben Tag zurück (M68); was die dritte fand, steht hier:

- 0.61.0 (PR #173) gab jedem Gast minimale ACPI-Tabellen – RSDP, RSDT,
  FACS, FADT, eine leere DSDT und eine MADT bei `0xE0000`, die
  PM1-Blöcke an den Ports `0x600` und `0x604`, `acpi=noirq` an die
  Kommandozeile gehängt (ADR 0098) –, mit
  denen der linux-Gast auf `tamxos-next` mit `ACPI: Interpreter
  enabled` und ohne ACPI-Fehler bootete, und der native Viewer spielte
  den Ton der Videos über winmms `waveOut`.
- PR #174 brachte die Konsole des gpu-Gasts auf den Monitor des Lenovo:
  busybox' `insmod` übergeht Worte `<Modul>.<Parameter>` auf der
  Kommandozeile des Kernels, also muss `/init` des Images jedem Modul
  seine Worte geben, und der Gast liest beide Anschlüsse der Karte als
  nicht verbunden, also erzwingt `video=HDMI-A-1:1920x1080@60e` auf der
  Zeile des gpu-Satzes den HDMI-Anschluss; `nvidia-drmdrmfb` erschien in
  `/proc/fb` und die Protokollzeilen des Gasts auf dem Monitor.
- 0.61.1 (PR #175) versuchte, den Ton auf dem Handy zu glätten. Eine
  Bildschirmaufnahme vom Handy im WLAN zeigte abwechselnd etwa 80 ms Ton
  und 100 ms Stille; Mono mit halber Rate, 600 ms voraus in Stücken von
  mindestens 100 ms, Kacheln zurückgehalten, solange Ton unbestätigt
  auf dem Socket wartet, und eine Seite, die 0,6 s hinterher startet,
  machten es auf dem Handy schlimmer, während Edges Handy-Emulation mit
  zwölffach gebremster CPU ohne Lücke spielte. Die Ursache ist nicht
  bekannt, und die Emulation ist kein Test dafür.

## M67 – Ton auf dem Handy (gestrichen)

Am 28.11.2026 vom Nutzer gestrichen: Das System genügt so, wie es ist.

Seit 0.60.0 erreicht der Ton eines Videos den Browser in Stücken über
den WebSocket neben den Kacheln und stockt auf dem Handy, während der
Testton in der Emulation ganz spielt. Die Runde misst, bevor sie etwas
ändert.

- Zuerst die Messung: Die Seite protokolliert, wann jedes Stück ankam,
  wie weit voraus es eingeplant war und jede Lücke, in die der
  Audiokontext lief, und der Kernel zählt, was auf dem Socket des
  Viewers wartet; beides auf dem Handy des Nutzers im WLAN gelesen, mit
  laufendem und mit angehaltenem Bild, und daneben in der Emulation.
- Die Lösung aus der Ursache: Die Schwankung des WLAN verlangt einen
  Puffer, der einmal spät beginnt und nie aufzuholen versucht; Kacheln,
  die den Ton verdrängen, verlangen Ton vor Kacheln oder eine eigene
  Verbindung; ein Browser, der die Seite drosselt oder den Audiokontext
  anhält, verlangt eine Behandlung auf der Seite. Was es auch ist,
  0.61.1 hat gezeigt, dass alle drei auf einmal zu raten nichts hilft.
- Das Bild bleibt wie in 0.60.0; das Timing der Kacheln ändert sich nur
  mit einer Messung, die die Kacheln als Ursache nennt.

Test: auf dem Handy des Nutzers im WLAN vor dem Merge; die Emulation
und `desktop-test` prüfen nur, dass sonst nichts zerbrach.

Stand der Runde: Die Messung ist gebaut (0.62.0, ADR 0099,
`docs/kernel/m67-design.md`). Das Lesen des Codes ergab den Verdacht:
Kacheln und Ton teilen sich je Viewer einen Ausgabepuffer von 16 KiB,
den die Kacheln in jeder Runde auffüllen, sodass ein Tonstück nur
hineinkommt, wenn 4 KiB frei sind und der Socket abfließt; auf einem
langsamen Link ist das ab und zu ein Schub, und die Seite startet nach
jedem Leerlauf 120 ms voraus neu, was zu abwechselnd 80 ms Ton und
100 ms Stille passt. `viewers` in der Shell zählt je Viewer, was
gesendet wurde und was auf Platz wartete, und wie viele Bytes das Handy
noch nicht bestätigt hat; die Taste `stats` der Seite zeigt Rate,
Vorlauf, Lücken und Leerläufe des Tons und die Rate der Kacheln über
dem Bild. Am Timing des Tons änderte sich nichts. Die Messung des
Nutzers auf dem Handy entscheidet die Lösung.

## M68 – Die Konsole des Gasts auf dem Monitor, Version 0.61.0 (erreicht)

Seit M63 wird der Monitor dunkel, wenn der gpu-Gast die Karte nimmt, da
NVIDIAs `nvidia_modeset` `video` braucht, das `wmi` braucht, und beide
ACPI-Tabellen, die der Gast nicht hat. 0.61.0 und PR #174 zeigten den
Weg; diese Runde geht ihn noch einmal, als eigene Runde.

- Die ACPI-Tabellen von 0.61.0 für jeden Gast (RSDP, RSDT, FACS, FADT,
  eine leere DSDT, eine MADT, die den lokalen APIC nennt; `acpi=noirq`
  hält Linux davon ab, sie nach dem Interrupt-Routing zu fragen, die
  MP-Tabelle und die 8259 bleiben, wie sie sind). ADR 0098 kehrt zurück.
- `/init` des gpu-Images gibt jedem Modul seine Worte von der
  Kommandozeile, und die Zeile des gpu-Satzes erzwingt den
  HDMI-Anschluss; warum der Gast beide Anschlüsse als nicht verbunden
  liest, wird angesehen, sobald die Konsole zu sehen ist.
- `vm start gpu` auf dem Lenovo endet mit der Konsole des Gasts auf dem
  Monitor, während dem Gast die Karte gehört; der Satz `linux` bootet
  wie zuvor.

Test: `vm-linux-test` und `guest-test` auf `tamxos-next` mit den
Tabellen im `dmesg` des Gasts; die Konsole auf dem Monitor des Lenovo,
die der Nutzer ansieht.

Erreicht am 10.11.2026 durch die Wiederherstellung von 0.61.2, dem
Baum von PR #173 und PR #174 (ADR 0098, `docs/kernel/m66-design.md`):
Die Rückkehr auf 0.60.0 hatte sie mit der Ton-Änderung des Handys
zurückgenommen, obwohl keine von beiden die Seite oder die Kacheln
berührt. Die Konsole auf dem Monitor des Lenovo sah der Nutzer mit PR
#174; die Tests sind die, die jene Runden auf `tamxos-next` ausführten.

## M69 – Der Desktop zurück auf dem Monitor, Version 0.66.0 und 0.67.0 (erreicht)

Der dritte Weg der Bildschirmfrage von M63: Während dem Gast die Karte
gehört, zeigt der Monitor wieder TamXOs' Desktop. Seit 0.50.0 läuft der
Desktop nach der Freigabe des Bildschirms im Speicher für die Viewer
weiter; diese Runde bringt dieses Bild über den Gast auf die Karte.

- TamXOs gibt dem gpu-Gast den freigegebenen Bildschirm als Share: die
  Seiten, in die `fb_release` zeichnet, nur lesbar eingeblendet, mit
  einem Kopf wie dem des Videorings (Größe, BGRA, ein Zähler je Änderung
  und das geänderte Rechteck) davor.
- Ein Viewer im Gast, neben `tamxd` auf dem DRM-Gerät der Konsole von
  M68, legt den Share in der Rate des Monitors auf den Framebuffer der
  Karte; `tamxd` startet ihn, wenn TamXOs darum bittet (ein Wort von
  `vm start` oder in `/vm/<name>/start`).
- Tastatur und Maus bleiben TamXOs' eigene über PS/2 und USB; der Gast
  zeigt nur. Der Web-Desktop und der native Viewer laufen weiter wie
  zuvor.
- `screen` nennt den Zustand (`released to a guest`, `shown by guest
  <id>`); endet der Gast, bleibt der Monitor bis zu einem Neustart
  dunkel, wie heute.

Test: auf dem Lenovo, da kein Emulator die Karte hat: Der Nutzer sieht
den Desktop auf dem Monitor, verschiebt ein Fenster und tippt hinein;
auf `tamxos-next` die Seite des Shares mit QEMUs übergebener VGA, in
`pass-test`.

Erreicht am 10.11.2026 (ADR 0103, `docs/kernel/m69-design.md`): Geht
die Anzeige an einen Gast, bittet `kernel/virt/screenshare.tmxl` dessen
Dienst mit einer `desktop`-Anfrage um eine Region des gemeinsamen
Speichers, kopiert die geänderten Kacheln des freigegebenen Bildschirms
hinein und zählt eine Generation hoch, und der Viewer des Dienstes legt
das geänderte Rechteck auf den Framebuffer des Gasts (`/dev/fb0`:
NVIDIAs auf dem Lenovo, QEMUs VGA über `bochs` auf `tamxos-next`),
zentriert, und bestätigt es; `screen` sagt `shown by guest <id> (<n>
frames)`. Tastatur und Maus bleiben TamXOs' eigene. `pass-test` 5b
sieht den Desktop auf `tamxos-next` ankommen; den Monitor des Lenovo
beobachtet der Nutzer.

0.67.0 (ADR 0104), nach dem ersten Blick des Nutzers auf den Monitor:
Der Desktop ist an einem Ort zugleich. Solange ein Browser oder Viewer
ihn hat, zeigt der Monitor den Anmeldebildschirm, von den eigenen
Malern des Desktops auf die Gerätefläche gezeichnet und von dort an den
Viewer des Gasts veröffentlicht; eine Anmeldung am Monitor meldet die
Viewer ab, die Anmeldung eines Viewers sperrt die Konsole, und der
Weggang des letzten Viewers nimmt die Form eines Handys mit. Die Form
eines Handys landet nicht mehr in einer Region der Gerätegröße: Die
Freigabe-Aufgabe bittet um eine Region der neuen Größe. Der
HD-Audio-Treiber fragt den ersten Befehl an den Codec noch einmal, wenn
er keine Antwort bekam (der Codec des Lenovo), und die Endzeile des
Players nennt, wohin der Ton ging.

## M70 – Ein eigener Soundtreiber für TamXOs, Version 0.65.0 (erreicht)

Die Lautsprecher des Lenovo hängen am HD-Audio-Controller des PCH, den
0.60.0 dem gpu-Gast übergibt, damit dessen ALSA den Ton der Videos
spielt. Ein eigener Treiber für TamXOs behält den Controller zu Hause,
spielt, was der Audiodienst von 0.60.0 trägt, und gibt dem Gast seine
zwei Geräte zurück.

- `kernel/snd/hda.tmxl`: CORB und RIRB des Controllers, ein
  Ausgabestrom über eine Buffer Descriptor List, die Widgets des Codecs
  vom Ausgabewandler bis zum Pin der Lautsprecher abgelaufen, 48 kHz
  Stereo 16 Bit, das Format des Tons im Videoring; gepollt wie die
  Platten- und Netzwerktreiber, MSI, wo es eins gibt.
- Der Dienst `audio` spielt neben den Viewern auf den Lautsprechern;
  `sound=lenovo` in `programs/video/` geht an den Treiber statt an das
  ALSA des Gasts, und der HD-Audio-Controller bleibt aus den
  `pci`-Worten des gpu-Satzes heraus.
- `snd` in der Shell: Controller, Codec, der Zustand des Stroms und die
  Lautstärke; `/etc/volume` hält den Pegel.

Test: QEMUs `intel-hda` mit `hda-output` auf `tamxos-next` (eine Datei
`/data/hda` für einen Start) für den Weg des Treibers und den Dienst, in
`guest-test` mit dem Ton von `test:<n>`; die Lautsprecher auf dem
Lenovo.

Erreicht am 10.11.2026 (ADR 0102, `docs/kernel/m70-design.md`):
`kernel/snd/hda.tmxl` treibt den HD-Audio-Controller, den der Start
findet, aus der Hauptschleife gepollt: der Ausgangsweg des Codecs von
seiner Funktionsgruppe zu einem Lautsprecher-, Line-Out- oder
Kopfhörer-Pin und dem Wandler dahinter, Strom 1 mit 48 kHz stereo über
einen zyklischen Puffer von 128 KiB, etwa 300 ms vor der Link-Position
gefüllt; der Audiodienst antwortet, welche Ziele spielen (die Viewer,
die Lautsprecher oder beide, im Start erbeten), `sound=lenovo` des
Players nimmt die Lautsprecher, wenn TamXOs sie hat, und sonst das
ALSA des Gasts, und ein Gast kann den Controller weiter nehmen, den
der Treiber wie die NVMe freigibt und zurückholt. `snd` zeigt ihn;
`scripts/snd-test.ps1` spielt den Testton durch QEMUs Controller auf
`tamxos-next`; die Lautsprecher des Lenovo, mit dem HD-Audio-Controller
aus den `pci`-Worten des gpu-Satzes genommen, probiert der Nutzer.
Weggelassen: eine Lautstärke und andere Raten als 48 kHz stereo.

## M71 – Video mit Spulen und mehr als einem zur Zeit, Version 0.64.0 (erreicht)

- Spulen: Ein Sprung beendet den Stream und öffnet einen an der neuen
  Stelle (`video <w> <h> [sound …] [from <Sekunden>] <source>`, ffmpegs
  `-ss`); das Programm kennt seine Stelle aus den gezeigten Bildern und
  der Rate, sodass die Pfeile 10 s springen und die Statuszeile die Zeit
  zeigt.
- Mehr als eins zur Zeit je Gast: Der Dienst legt die Ringe an Offsets im
  Share an und nennt den Offset im ersten Textrahmen, sodass zwei
  Spieler oder die Videoliste neben einem Spieler den Share des Gasts
  teilen; der Tonbereich geht mit seinem Ring.
- Größer als 1280x720: Das Programm nimmt bis 1920x1080 (`shm 32` für
  vier Plätze, `shm 64` für acht) und zeigt ein Bild, das nicht in sein
  Fenster passt, skaliert, ohne Gleitkommazahlen.
- Ein Lebenszeichen, während ffmpeg startet: alle 5 s ein Textrahmen vor
  dem ersten Bild wie während des Spielens, sodass ein langsamer Start
  auf einer großen Datei von einem hängenden zu unterscheiden ist und
  die 120 s des ersten Rahmens schrumpfen können.

Test: `guest-test` mit `test:<n>` auf `tamxos-next` für die Anordnung
der Ringe, einen Sprung und zwei Streams zugleich; zwei Kursvideos
nebeneinander und ein Sprung in einem auf dem Lenovo.

Erreicht am 10.11.2026 (ADR 0101, `docs/kernel/m71-design.md`): Der
Dienst bedient jede Verbindung in einem Kind und gibt jedem Video eine
Region des Shares aus der Tabelle des Elternprozesses, der Player
bittet um vier Bilder und nimmt den Offset der Region aus dem ersten
Textrahmen, Pfeil links, Pfeil rechts, Bild hoch und Bild runter
springen, indem der Stream an der neuen Stelle neu geöffnet wird
(`from <Sekunden>`, ffmpegs `-ss`; `from=<Sekunden>` als Argument),
Bilder gehen bis 1920x1080, und ein Rahmen `wait` vor ffprobe hält
einen langsamen Start am Leben. Auf `tamxos-next` laufen zwei Player
zugleich auf dem linux-Gast, einer ab der zweiten Sekunde; zwei
Kursvideos und ein Sprung auf dem Lenovo probiert der Nutzer.

## M72 – Längere Anfragen, Version 0.63.0 (erreicht)

Eine Anfrage an den Dienst des Gasts fasst 4092 Bytes, darum kürzt der
Chat sein Gespräch auf 4000 und schickt jeden Prompt mit einem
gekürzten Verlauf.

- Eine Anfrage als Rahmen: Der erste Rahmen nennt die Größe der ganzen
  Anfrage, der Dienst sammelt die Rahmen, bis er sie hat, und antwortet
  erst dann; `VM_ASK_MAX` bleibt die Größe eines Rahmens, die Anfrage
  wächst auf 64 KiB (`guest_open` schickt die Rahmen nacheinander und
  gibt dazwischen ab).
- Der Chat behält sein ganzes Gespräch (`CH_CAP` wächst, `BODY_CAP`
  mit) und zeigt `ctx` in Bytes und Nachrichten; das Kontextfenster
  eines Modells ist die einzige Grenze, die bleibt, genannt vom
  `error:`-Rahmen des Dienstes.
- Alternativ der Verlauf im Gast gehalten, als Gespräch, das der Dienst
  unter einer Kennung hält: nur angesehen, wenn die Rahmen nicht tragen.

Test: Host-Tests des Anfrageweges in `shell_test` und `proc_test`;
`guest-test` schickt eine Anfrage von 64 KiB, die der Dienst
zurückgibt; der Chat auf dem Lenovo mit einem langen Gespräch.

Erreicht am 10.11.2026 (ADR 0100, `docs/kernel/m72-design.md`): Die
Anfrage geht in Stücken hinaus, während sich der 4-KiB-Puffer der
vsock-Verbindung leert, sodass `VM_ASK_MAX`, der Dienst und
`lib/guest.tmxl` 65532 Bytes nehmen, und der Chat behält 32 KiB
Gespräch und schickt Rümpfe von 32000 Bytes; der Verlauf bleibt auf
TamXOs' Seite. `shell_test` 264 und `apps_test` 10 prüfen es auf dem
Host, `guest-test` schickt eine Anfrage von 16009 Bytes durch den neu
gebauten Dienst auf `tamxos-next`; den Chat mit einem langen Gespräch
auf dem Lenovo probiert der Nutzer. Der Bau fand und behob einen
älteren Fehler des vsock-Modells: Ein Paket über etwa 3700 Bytes
erreichte den Gast nie, da Linux Empfangspuffer unter 4 KiB bietet; ein
Paket wird jetzt auf den Puffer zugeschnitten, in den es geht, und `vm
vsock <id>` zeigt die Verbindungen eines Gasts.

## M73 – Die Typen des Connectors (gestrichen)

Am 28.11.2026 vom Nutzer gestrichen: Das System genügt so, wie es ist.

Die Forschungsfrage dieser Roadmap. Seit M61 kennt der Prüfer den
Speicher des Gasts als eigenen Raum: was der Host mit einer Gastadresse
tun darf, einmal gelesen, nie dereferenziert. Was das Protokoll sagt,
prüft nichts: welche Nachrichten über vsock und die Ringe gehen, wer
welches Feld schreibt (`head` des Videorings gehört dem Gast, `tail`
TamXOs), was ein Rahmen der Länge 0 bedeutet. Die Designseiten halten
es, und `tamxd.c` muss von Hand damit übereinstimmen.

- Die Frage: Wie viel vom Protokoll eines Gasts kann eine nominale
  Markierung beim Kompilieren prüfen – ein Record, dessen Felder ihren
  Schreiber nennen, sodass ein Programm kein Feld des Gasts schreiben
  und sein eigenes nicht zweimal lesen kann; ein Nachrichtentyp, der
  seine Richtung nennt, sodass ein Rahmen nur je von der Seite gesendet
  wird, der er gehört; die Seite des Dienstes gegen dieselbe Deklaration
  geprüft.
- Die Regeln gehen in den Prüfer beider Compiler, nie in den
  Codegenerator; der Videoring, sein Tonbereich und die Köpfe von vsock
  sind die drei Aufrufstellen, die eine Fähigkeit braucht.
- `programs/video/`, `lib/guest.tmxl` und die Gerätemodelle ziehen auf
  die Typen um, mit denselben Bytes und demselben Verhalten in
  `guest-test`; die Designseite hält fest, was die Markierungen fanden
  und was sie kosteten.

Test: Host-Tests angenommener und abgewiesener Programme in
`seed/src/lang/guest_tests.rs` und `check_test.tmxl`; `guest-test` auf
`tamxos-next` und das Video auf dem Lenovo unverändert.

## M74 – Ports in den Gast, Version 0.68.0 (erreicht)

Ein Dienst im Gast, aus dem LAN unter TamXOs' eigener Adresse
erreichbar: der Ollama-Server des gpu-Satzes für Open WebUI auf dem
Homeserver und dessen Cluster-Gateway, die den Lenovo unter
Port 11434 seiner Adresse erwarten, wie ihn der native Linux-Node geboten
hat. Der Gast behält keine eigene Adresse und bleibt geschlossen;
TamXOs leitet weiter.

- `vm start <name> … forward <Port>` (mehrere, `forward none`; auch in
  `/vm/<name>/start`, nur Admins) öffnet diesen TCP-Port auf TamXOs;
  jede Verbindung wird eine vsock-Verbindung zum Dienst des Gasts, der
  sie an `127.0.0.1:<Port>` im Gast weiterreicht (`tcp <Port>` als
  erste Anfrage); Bytes gehen in beide Richtungen unverändert, also
  auch HTTP mit Keep-Alive und gestreamten Antworten.
- Nicht ein Port: jeder Port jedes Gasts, vier je Gast, abgewiesen,
  solange TamXOs oder ein anderer Gast darauf lauscht; `vm` zeigt `fwd
  <Port> conns N`.
- Der Gast bekommt mehr vsock-Verbindungen (8), da der Viewer des
  Desktops, der Chat und ein Video ihre nehmen.

Test: `vmfwd_test` mit Attrappen beider Seiten, `vmargs_test`,
`shell_test`; auf `tamxos-next` leitet `guest-test` Port 6000 zum
TCP-Testmodus des Dienstes im Gast weiter und fragt ihn aus dem
Container über eine Abbildung, die QEMU für den Test über QMP bekommt.

Erreicht am 11.11.2026 (ADR 0105, `docs/kernel/m74-design.md`):
`kernel/virt/vmfwd.tmxl` verbindet jede auf einem weitergeleiteten Port
angenommene Verbindung mit einer vsock-Verbindung zum `tcp
<Port>`-Relais des Dienstes, liest vom Client nur, solange der Gast
mitkommt, und schließt jede Seite nach den letzten Bytes der anderen;
`guest-test` 5c fragt den TCP-Testmodus des Dienstes über die
Weiterleitung auf zwei Verbindungen zugleich. 0.68.1: Der erste Kern
weckt einen Gast, der eine Sekunde lang keinen Exit hatte, und
protokolliert den Timerzustand seines Kerns, nach einem Hänger des
gpu-Gasts auf dem Lenovo, dessen Ursache noch offen ist. 0.68.2: Die Modelle der gpu-Platte tragen
`num_gpu 99` selbst, da Clients über die Weiterleitung es nicht schicken.

## M75 – Die Anzeige des Monitors über den Gast standardmäßig aus (gestrichen)

Am 28.11.2026 vom Nutzer gestrichen: Das System genügt so, wie es ist.

Die Anzeige des Desktops über den Gast aus M69 bleibt, aber
standardmäßig aus: Ein Gast mit der Karte lässt dem Monitor seine
eigene Konsole, und Browser, nativer Viewer und SSH bedienen den
Desktop. Nur wenn beim Neustart jeder entfernte Weg aus ist
(`/etc/access` nennt weder `ssh` noch `web` noch `viewer`), schaltet
sich die Anzeige nach dem Neustart von selbst ein, damit eine Maschine
ohne Fernzugang einen Monitor behält. Ein Wort in `/vm/<name>/start`
(`monitor on`) verlangt sie auch so.

Test: `screenshare_test` für den Schalter, `pass-test` 5b mit dem Wort
an, und ein Start mit `/etc/access` auf `none` im Container.

## Offene Fragen

- **Bluetooth und WLAN-Karten**: Der Weg von M62 diente ihnen, wie er
  dem HD-Audio-Controller dient; vorerst nicht gebraucht.
- **Der Monitor nach dem Gast**: Nichts bringt die eigene Anzeige der
  Karte vor einem Neustart zurück, sobald der Bildschirm freigegeben
  war; M69 zeigt TamXOs stattdessen über den Gast, und die Rückkehr der
  Karte bleibt offen.

## Wie die Runden laufen

Wie in Roadmap 5: ein Meilenstein ist eine Runde und ein Pull Request,
mit ADR und Designseite zuerst, den Host-Tests und den Skripten auf
`tamxos-next`, den Tests der Stufe der Runde, der Doku in beiden
Sprachen, dann Merge und die Lenovos. Runden, die die Karte brauchen,
enden mit einem Live-Test auf dem großen Lenovo, den der Nutzer an
dessen Bildschirm verfolgt. Zwei Regeln kommen aus den Runden nach
0.60.0: Eine Runde ändert eine Sache, damit ein Fehlschlag nur diese
zurücknimmt, und eine Runde, die berührt, was das Handy zeigt oder
spielt, wird vor dem Merge auf dem Handy des Nutzers probiert, da die
Emulation es nicht vorhersagte. Der Baum steht wieder auf 0.61.2, darum
ist die nächste Runde, die Fähigkeiten hinzufügt, 0.62.0. Die
Reihenfolge ist die des Nutzers und ändert sich, sobald etwas anderes
wichtiger ist.

[roadmap7.md](roadmap7.md) geht ab M76 weiter: Installieren und Gäste
vom Stick.
