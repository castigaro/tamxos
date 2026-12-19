# Roadmap 8 – TamXOs auf dem Raspberry Pi 400

[roadmap7.md](roadmap7.md) endet mit M83 und den Korrekturen bis 1.4.2.
TamXOs läuft auf PCs und in QEMU, immer auf x86-64. Diese Roadmap bringt
es auf eine zweite Maschine, den Raspberry Pi 400 (BCM2711, vier
Cortex-A72-Kerne, 4 GB): zuerst die Compiler, dann der Kernel auf ARM in
der Maschine `virt` von QEMU, dann die Geräte des Pi und zuletzt der
Selbstbau auf dem Pi. Hypervisor und Gäste bleiben x86 (ADR 0119); Ton
kommt über eine USB-Soundkarte auf den Pi (M95, ADR 0143). Der Raspberry
Pi 5 und ein Handy, die einmal auf den Pi 400 folgen sollten, entfallen
nach der Entscheidung des Nutzers vom 05.12.2026: Ein Pi 5 müsste erst
gekauft werden, und ein Handy bringt keinen Nutzen.

## M84 – Das Ziel in beiden Compilern, Version 1.5.0 (erreicht)

Ein Manifest nennt seine Maschine mit `[kernel] target`, `x86_64` als
Standard oder `aarch64`, und `tamxlc check` nimmt `--target`. Beide
Checker kennen das Ziel und weisen für aarch64 zurück, was nur x86-64
hat: `port@`, `guest@`, `asm proc`, `handler` und die `cpu`-Intrinsics
außer `hlt`, `cli`, `sti` und `pause`. Ein Build für aarch64 prüft seinen
Kernel und hört auf; kein Byte des x86-Codes ändert sich.

Test: `sema_tests.rs` und `build.rs` im Seed, `check_test` 52xx im
Compiler in TamXL; Stufe 1 auf `tamxos-next` mit `selfhost-test`.

Erreicht am 2026-12-01 (ADR 0119, `docs/kernel/m84-design.md`).

## M85 – Die Aufteilung des Kernels, nur x86, Version 1.6.0 (erreicht)

`kernel/arch/x86/` nimmt die Prozessor- und PC-Schicht auf
(Deskriptortabellen, Interrupts und APICs, Timer, Kerne, die FPU,
die Steuerung der MMU, die Gates, serial, PS/2, CMOS, ACPI, PCI-Ports,
Power, EFI-Laufzeit, fw_cfg), `kernel/virt/` den Hypervisor. Portable
Dateien rufen `arch_*`-Prozeduren beim Namen und binden nie eine Datei
unter `arch/` oder `virt/` per `use` ein; die Wurzeldatei eines Ziels
wählt seine Dateien. Jede portable Datei besteht `tamxlc check --target
aarch64`; die ganze Suite läuft, einmal auch unter SeaBIOS.

Vier Teilrunden, jede mit der ganzen Suite und dem Lenovo: M85a legt
die kleinen Dienste hinter `arch_*`-Namen (serielle Ausgabe, Ticks, die
Uhr, Zufall, das Kern-Wort), M85b meldet Interrupts über `irq_attach`
an statt über Handler der Treiber, M85c verschiebt die Prozessorschicht
unter `kernel/arch/x86/` mit einer Wurzeldatei je Ziel, Attrappen für
Host-Tests und einem Seed-Test über die `use`-Zeilen, M85d den
Hypervisor unter `kernel/virt/`.

Erreicht am 2026-12-03 mit 1.6.6: M85a (ADR 0120), M85b mit 1.6.1 (ADR 0121), M85c mit 1.6.2 bis 1.6.4 (ADR 0122 bis ADR 0124), M85d mit 1.6.5 und 1.6.6 (ADR 0125, ADR 0126); alle in `docs/kernel/m85-design.md`.

## M86 – Ein AArch64-Encoder und -Assembler in beiden Compilern, Version 1.7.0 (erreicht)

Ein Encoder für die Befehle, die der Codegenerator und der ARM-Code des
Kernels brauchen, ein Assembler-Dialekt neben dem für x86
(`docs/language/asm-a64.md`) und Byte-Tests in beiden Compilern, geprüft
gegen die Kodierungen des Architektur-Handbuchs und den Decoder von QEMU.

Zwei Teilrunden: M86a bringt den Encoder in beide Compiler und prüft
seine Wörter gegen den Decoder von QEMU im Container, M86b den
Assembler-Dialekt darauf und `asm proc` für aarch64.

Erreicht am 2026-12-03 mit 1.7.1: M86a mit 1.7.0 (ADR 0127), M86b (ADR 0128); beide in `docs/kernel/m86-design.md`.

## M87 – Der AArch64-Codegenerator (erreicht)

Der Codegenerator wird zu einer Absenkung und einem Emitter je Ziel. Der
AArch64-Emitter folgt Akkumulator und Stack des x86-Emitters, mit
Barrieren für `mmio@`, exklusiven Ladebefehlen für Atomics und
Cache-Pflege für Code, der zur Laufzeit entsteht. `tamxlc run --target
aarch64` lässt einen Host-Test in QEMU laufen, so wird jeder portable
Host-Test zum ARM-Test; der Compiler in TamXL erzeugt dieselben Bytes
(`gen_a64_test`, `cross-selfhost-test`).

Drei Teilrunden: M87a teilt beide Codegeneratoren in eine Absenkung und
einen x86-Emitter, ohne ein Byte zu ändern (ADR 0129), M87b bringt den
AArch64-Emitter des Seeds und `tamxlc run --target aarch64`, M87c
bringt den Emitter in den Compiler in TamXL.

Erreicht am 03.12.2026 mit 1.8.2: M87a mit 1.8.0 (ADR 0129), M87b mit 1.8.1 (ADR 0130), M87c (ADR 0131); alle in `docs/kernel/m87-design.md`.

## M88 – TamXOs startet auf ARM in QEMU (erreicht)

Ein Kern in der Maschine `virt` von QEMU: der Wechsel von EL2 nach EL1,
MMU und Caches mit dem Eintragsformat der Seitentabellen hinter Helfern
je Architektur in `paging.tmxl` und `winmap.tmxl`, Exception-Vektoren, der GIC, der Generic Timer, eine
serielle Konsole mit Shell, der Device Tree als `BootInfo`.

Drei Teilrunden: M88a bringt den Lader `boot/a64.asm`, den Boot-Stub
für AArch64, das Image von `tamxos-arm.toml` in beiden Compilern und
den Device Tree als `BootInfo` bis zur Rahmenverwaltung (ADR 0132);
M88b die MMU mit den eigenen Seitentabellen des Kernels; M88c die
Vektoren, den GIC, den Timer und die Shell.

Erreicht am 03.12.2026 mit 1.9.2: M88a mit 1.9.0 (ADR 0132), M88b mit 1.9.1 (ADR 0133), M88c (ADR 0134); alle in `docs/kernel/m88-design.md`. Die Shell von M88c ist eine eigene serielle Shell des ARM-Kernels; `main.tmxl` und die Shell des Kernels folgen mit M89.

## M89 – Prozesse und Kerne auf ARM (erreicht)

Programme in denselben Fenstern wie auf x86, die Dienst-Gates,
Kontextwechsel mit dem FP-Zustand, Seiten bei Bedarf, weitere Kerne über
PSCI; `main.tmxl` und die Shell des Kernels anstelle der seriellen Shell
von M88c.

Drei Teilrunden: M89a bringt den portablen Kernel mit `main.tmxl` und
der Shell des Kernels auf der seriellen Konsole (ADR 0135), M89b
Programme in EL1 auf SP_EL0, wie x86 sie in Ring 0 laufen lässt, mit den
Gates, dem FP-Zustand und Seiten bei Bedarf, einer RAM-Platte auf einer
Maschine ohne Platte und einer Anmeldung an der seriellen Konsole (ADR
0136), M89c weitere Kerne über PSCI.

Erreicht am 04.12.2026 mit 1.10.2: M89a mit 1.10.0 (ADR 0135), M89b mit 1.10.1 (ADR 0136), M89c (ADR 0137); alle in `docs/kernel/m89-design.md`.

## M90 – Geräte in QEMU und die Instanz `tamxos-arm` (erreicht)

PCIe aus dem Device Tree mit den vorhandenen Treibern für virtio und
xHCI, ein Framebuffer, Schlüssel über fw_cfg, Speicher für DMA; eine
dritte Instanz `tamxos-arm`, auf der die vorhandenen Testskripte laufen,
der Selbstbau auf ARM eingeschlossen.

M90a bringt PCIe aus dem Device Tree mit den BARs, die TamXOs vergibt,
MSIs über den GICv2m-Rahmen, fw_cfg für die Schlüssel und den
ramfb-Bildschirm. Die Instanz `tamxos-arm` zieht nach M96: Der erste
Start des Pi von seiner SD-Karte, das Ziel, das der Nutzer am 04.12.2026
gesetzt hat, braucht nichts davon.

Erreicht am 04.12.2026 mit 1.11.0: M90a (ADR 0138, `docs/kernel/m90-design.md`).

## M91 – Der Pi 400 startet (erreicht)

Die Werkzeuge der Schleife: die Firmware des Pi in fester Version,
`tamxlc sdcard`, eine Karte, die den EEPROM des Pi auf den Start über
TFTP umstellt, ein TFTP-Server und ein Skript für die serielle
Schnittstelle am Entwicklungs-PC. Auf dem Pi: GPIO und die serielle
Schnittstelle, der GIC-400, der Timer, die Mailbox der Firmware für
Speicher, Bildschirm und Takte, die Kerne, ein Neustart über den
Watchdog; Konsole und Desktop über HDMI.

Zwei Teilrunden, die Karte zuerst für das Ziel des Nutzers vom
04.12.2026: M91a startet den Pi von seiner SD-Karte mit der Firmware,
`tamxlc sdcard`, den Bussen des Device Tree, der Spin-Table, dem
Watchdog und dem Bildschirm der Firmware, getestet in QEMUs `raspi4b`;
M91b bringt die Schleife über das Netz, sobald die erste Karte auf dem
Pi lief.

Erreicht am 04.12.2026 mit 1.14.0: M91a mit 1.12.0 (ADR 0139), M91b (ADR 0141); beide in `docs/kernel/m91-design.md`. Auf dem echten Pi 400 startete die Karte TamXOs mit 1.13.1.

## M92 – Die SD-Karte als Platte (erreicht)

Der SD-Controller (EMMC2), TamFS in einer MBR-Partition vom Typ 0x7F,
die FAT-Bootpartition als `/boot`, Schlüssel aus einem Setup-Block, die
Passphrase über die serielle Konsole.

Erreicht am 04.12.2026 mit 1.13.0 (ADR 0140, `docs/kernel/m92-design.md`): Die Karte ist die unverschlüsselte Platte, der Setup-Block gibt tams Passwort und den Host-Schlüssel. Die Passphrase wird über die Tastatur von M93 getippt, mit der lokalen Abfrage, die ein PC hat; bis dahin bleibt eine Karte unverschlüsselt.

## M93 – PCIe und USB: die Tastatur (erreicht)

Der PCIe Root Complex, der USB-Controller VL805 mit dem vorhandenen
xHCI-Treiber, die eingebaute Tastatur, eine Maus und USB-Sticks; die
lokale Anmeldung.

Erreicht am 04.12.2026 mit 1.15.0 (ADR 0142, `docs/kernel/m93-design.md`): Auf dem echten Pi 400, über das Netz gestartet, kommt der Link mit Gen 2 x1, der VL805 erhält seine Firmware über die Mailbox, und der Nutzer meldete sich mit der eingebauten Tastatur und einer Maus von Logitech am Desktop an; ein USB-Stick wird gelistet und seine GPT gelesen. Ein Start mit eingestecktem TamXOs-Stick, vor dem jetzt die Karte Wurzel wird, ist nur durch `blkdev_test` geprüft.

## M94 – Ethernet (erreicht)

Der GENET-Controller und sein PHY: SSH, SFTP und der Web-Desktop,
Kernel-Updates über SFTP; der Pi kommt zu den Testskripten.

Erreicht am 04.12.2026 mit 1.16.0 (ADR 0144, `docs/kernel/m94-design.md`): Auf dem echten Pi 400 kommt GENET mit 1000 Mbit/s und einer Lease von DHCP, SSH meldet sich mit tams Schlüssel an, scp und sftp bewegen Dateien, der Web-Desktop kommt über HTTPS, und die Zeit kommt vom NTP des Gateways; `pi-net-test` prüft das. Ein Kernel geht über scp ins TamFS und mit `cp` nach `/boot`, da scp und sftp die Einhängungen noch nicht erreichen.

## M95 – Ton über USB (erreicht)

USB Audio Class (UAC1 und UAC2) mit isochronen Übertragungen im
xHCI-Treiber, hinter dem vorhandenen Mixer `lib/audio` und den Diensten
von `snd`: die kleine USB-Soundkarte des Nutzers am Pi 400 und an PCs,
geprüft mit QEMUs `usb-audio` in `snd-test` (ADR 0143).

Erreicht am 04.12.2026 mit 1.17.0 (ADR 0143, `docs/kernel/m95-design.md`): UAC1 bei 48 kHz Stereo über isochrones OUT, die Lautsprecher sind die von HD Audio oder der Karte; die Razer-Karte am Pi und QEMUs `usb-audio` spielen den Ton. UAC2 bleibt draußen, bis eine Karte es braucht. `tamxlc sdcard --timezone` kam mit. Mit 1.17.2 hält die Karte 160 ms auf einem isochronen Ring von 256 TRBs eingereiht, da 32 ms auf dem Pi leerliefen, während ein anderer Kern den Desktop zeichnete. Mit 1.17.3 hat der Event-Ring 256 Einträge, und die Karte meldet sich bei jedem achten TD, da 1000 Events je Sekunde den Ring mit 64 bei einem langen Warten der Hauptschleife überliefen und Tastatur und Maus stehen blieben.

## M96 – Der Pi baut sich selbst (erreicht)

Der Compiler in TamXOs baut das Image des Pi Byte für Byte wie der Seed,
die Programme des Desktops und TamX Invaders laufen, das Wort der README
zum X stimmt, und das Handbuch bekommt eine Seite für den Pi. Die
Instanz `tamxos-arm` aus M90 führt die Testskripte und den Selbstbau auf
ARM in QEMU aus. Ein Leistungsdurchgang des AArch64-Codegenerators,
je Bild gegen `tamxos-next` gemessen, macht TamX Invaders auf dem Pi
flüssig: Seit 1.15.1 bremst nicht mehr der Bildschirm, sondern das
eigene f64-Rendern des Spiels über den Stapel.

M96a am 05.12.2026 mit 1.17.0: Auf dem echten Pi 400 baut `selfhost-test` das x86-Image, den UEFI-Lader, das ARM-Image und das Image des Pi, jedes Byte für Byte wie der Seed, das des Pi in etwa 11 Sekunden; die README nennt den Pi. Der Leistungsdurchgang (M96b) und die Instanz `tamxos-arm` (M96c) folgen.

M96b am 05.12.2026 mit 1.17.1: Der AArch64-Emitter beider Compiler hält die Spitze der Maschine in Registern, ein f64 in d0 oder d1 (ADR 0145, [m96-design.md](kernel/m96-design.md)). Auf dem echten Pi braucht bei gleichen 600 MHz eine ganzzahlige Schleife mit 20 Millionen Runden 570 ms statt 750 ms und eine f64-Schleife 1300 ms statt 4770 ms; bei 1800 MHz 190 und 430 ms (`tamxos-next`: 170 und 260 ms). Mit 1.18.1 verlangt der Kernel von der Firmware des Pi den höchsten ARM-Takt, den sie sonst nach einem Start-Turbo auf 600 MHz hält; die ersten Zahlen von M96b hatten die beiden Takte verglichen.

Erreicht am 05.12.2026 mit M96c (ADR 0146, [m96-design.md](kernel/m96-design.md)): Die Instanz `tamxos-arm` führt den ARM-Kernel des Seeds in `qemu-system-aarch64` auf dem Heimserver nur aus, während Tests laufen; `smoke`, `ssh-test`, `sftp-test`, `dev-test`, `selfhost-test` und `cross-selfhost-test` bestehen dort, und sie baut jedes Image Byte für Byte wie der Seed.

## M97 – Images zum Herunterladen (1.19.0)

Fertige Images zum Herunterladen, die Raspberry Pi Imager, balenaEtcher,
Rufus oder `dd` schreiben: die Karte des Pi für die ganze Pi-4-Familie
(Pi 4 Model B und Pi 400; auf echter Hardware nur am Pi 400 getestet)
und der Live-Stick für PCs, ohne Schlüssel und ohne Passwort. Der
Nutzer entschied am 05.12.2026, dass der Pi kein Passwort hat, bis
jemand eines über die Shell setzt, und dass die Downloads die Firmware
des Pi mit ihrer Lizenz enthalten dürfen.

1.19.0 am 05.12.2026 (ADR 0147, [m97-design.md](kernel/m97-design.md)):
- Die leere TamFS-Partition einer markierten Karte wächst beim ersten
  Start bis zum Ende der Karte, und die GPT-Sicherung einer
  TamXOs-Platte zieht ans Ende des Mediums.
- Der Pi füllt seinen Zufallspool, und damit den beim ersten Start
  gezogenen Hostschlüssel, aus dem RNG200 des BCM2711.
- `scripts/release-assets.ps1` baut `tamxos-pi4-sd.zip`,
  `tamxos-pc-stick.zip`, die Werkzeuge für Windows und Linux, die
  VS-Code-Erweiterung und `SHA256SUMS`, deren Namen von Release zu
  Release bleiben.
- Die Anleitung für den Pi führt vom Download bis zum Zugang über das
  Netz.

1.19.1 am 05.12.2026: Ein Fenster, das im Vollbild schloss, etwa TamX Invaders nach F11, ließ seinen Platz als Vollbild markiert, und das nächste Fenster dort öffnete ohne Rahmen und Leiste; `desk_close` und jedes Öffnen eines Platzes löschen die Markierung nun ([m82-design.md](kernel/m82-design.md)).

## M98 – Die Systemlautstärke (1.20.0)

Ein Pegel von 0 bis 100 und eine Stummschaltung für alles, was die
Lautsprecher spielen, die von HD Audio und einer USB-Soundkarte, gesetzt
mit `volume` in der Shell und dem Lautsprecherknopf der Leiste und
gehalten in `/etc/volume`; der Web-Desktop und der Viewer behalten die
Lautstärke des Browsers (castigaro/tamxos#3).

1.20.0 am 06.12.2026 (ADR 0148, [m98-design.md](kernel/m98-design.md)):
Der Kernel skaliert die Samples der Lautsprecher in seinem Tonweg, mit
dem Quadrat des Pegels als Verstärkung; der Ton von `snd-test` spielt
bei 30 über beide Geräte.

## M99 – Kopfhörer (1.21.0)

Der HD-Audio-Treiber trieb nur seinen besten Pin, am Lenovo den
Lautsprecher, also blieben Kopfhörer in der Buchse stumm. Jetzt spielt
jeder Ausgang des Codecs, und Kopfhörer in einer Buchse, die einen
Stecker erkennt, schalten den Lautsprecher stumm.

1.21.0 (ADR 0149, [m99-design.md](kernel/m99-design.md)): bis zu vier
Ausgangs-Pins mit ihren Pfaden und Wandlern am einen Strom, die
Kopfhörerbuchse jede Viertelsekunde befragt, `snd` mit einer Zeile je
Ausgang und dem Zustand der Buchse.

## M100 – Ton ohne Verzögerung (1.22.0)

Der Ton eines Spiels kam auf dem Lenovo rund 360 ms nach dem Treffer,
und der Vorlauf der Viewer wuchs nach jedem Hänger. Die hintere
Line-Out-Buchse ließ den Lautsprecher weiterspielen.

1.22.0 (ADR 0151, [m100-design.md](kernel/m100-design.md)): Der
HD-Audio-Treiber füllt Stille nur etwa 21 ms voraus und löscht, was der
Link spielte, `snd` zeigt den niedrigsten Vorlauf und die längste
Poll-Lücke, der Mischer überspringt einen Teil, der zu spät käme, der
Web-Desktop und der Viewer halten höchstens 0,3 s, und ein Stecker in
einer Line-Out-Buchse schaltet den Lautsprecher stumm.

1.22.1: Die Schattenkopie des Bildschirms verliert keine 3 MiB mehr,
wenn der Desktop nach einem Viewer aus dem RAM zurückkommt; dort wird
keine genommen, und eine, die ein Wechsel des Bildschirms hinterließ,
wird wiederverwendet oder zurückgegeben
([m56a-design.md](kernel/m56a-design.md)).

## M101 – Ein ruhigerer Desktop (1.23.0)

Nach einem Neustart ließ der erste lokale Login ein Shell-Fenster über
den Symbolen offen, jede Verknüpfung öffnete ein Shell-Fenster, der
Mauszeiger flackerte über dem Fenster von TamX Puck, und das Verschieben
dieses Fensters ließ seinen Ton abreißen.

1.23.0 (ADR 0152, [m101-design.md](kernel/m101-design.md)): Tasten
werden eine halbe Sekunde nach einem lokalen Login verworfen,
Shell-Fenster öffnen in der Mitte, eine Verknüpfung, die ein `start` ist,
startet ihr Programm ohne Shell, das Zeichnen hebt den Zeiger nur für
seine eigenen Zeilen ab, und die Untergrenze des Tons wächst nach einem
Unterlauf.

## M102 – Der Bildschirmspeicher mit Write-Combining (1.24.0)

TamX Puck zeichnete ein Bild auf dem Lenovo in 6 bis 9 ms, brauchte aber
51 ms, um es in den Bildschirmspeicher zu kopieren, den die Firmware
ungepuffert einblendet: 16 Bilder pro Sekunde und Stockungen der
Hauptschleife, während der Desktop kopierte.

1.24.0 (ADR 0153, [m102-design.md](kernel/m102-design.md)): Eintrag 1
der PAT wird auf jedem Kern Write-Combining, und die Seiten des
Bildschirmspeichers bekommen PWT. TamX Puck läuft auf dem Lenovo jetzt
mit 62 bis 80 Bildern pro Sekunde, ein Bild in 4 ms kopiert.

1.24.1: Ein zweiter Start des Tons zählt die Position des Links, die
der letzte Strom hinterließ, nicht mehr als Unterlauf, eine Untergrenze,
die auf ihr Größtes wuchs, lässt den Ton wieder herein, und ein Fenster,
das verschoben wird, wird an seiner neuen Stelle allein gezeichnet,
sodass die Fenster darunter nicht mehr durchblitzen
([m101-design.md](kernel/m101-design.md)).

## M103 – Netzwerk-Dienste für Programme (1.25.0)

Programme erreichten das Netz nur über einen Linux-Gast, und TCP zur
eigenen Adresse der Maschine ging auf die Karte und verlor sich. Ein
Duell zweier Spiele auf zwei Rechnern und kleine Werkzeuge brauchen ein
eigenes TCP.

1.25.0 (ADR 0154, [m103-design.md](kernel/m103-design.md)): Neun
Dienste, 64 bis 72, geben Programmen TCP über IPv4 – horchen ab Port
1024, annehmen, verbinden, senden, empfangen, geordnet oder sofort
schließen, Zustand und Angaben eines Sockets, die Adresse der Maschine –
mit Handles des Programms, die sich an seinem Ende schließen. Nichts
wartet. Alle Programme zusammen halten höchstens sechs der 16
TCP-Plätze, und der Port eines Programms lässt eine Verbindung warten.
Ein Paket an die eigene Adresse oder an 127.0.0.1 geht durch eine
Warteschlange, die die Pumpe ausliefert, sodass zwei Prozesse auf einer
Maschine miteinander reden. `net` zeigt die Schleife und jeden Socket
eines Programms, `programs/pingpong.tmxl` ist das Beispiel, und die
Container leiten TCP 7300 weiter.

1.25.1: Das erste Programm des Pi hält den Kernel nicht mehr an. Nach
einem Start von der Karte steht der MAC von GENET noch im Reset, und
`genet_stop` las und schrieb sein Befehlsregister. Das ließ einen
Busfehler anstehen, bis der erste Kern in ein Programm sprang. Der MAC im
Reset bleibt jetzt unberührt, und der Selbsttest `serror` nimmt einen
anstehenden Busfehler beim Start ab und meldet ihn
([m94-design.md](kernel/m94-design.md),
[m89-design.md](kernel/m89-design.md)).

## Wie die Runden laufen

Wie in Roadmap 7: ein Meilenstein ist eine Runde und ein Pull Request,
zuerst ADR und Designseite, Host-Tests und Skripte, die Tests der Stufe
der Runde, die Doku in beiden Sprachen, dann der Merge und der Lenovo.
Ab M91 geht eine fertige Runde auch auf den Pi.

Die Sprachrunden M105 bis M124 folgen in [roadmap9.md](roadmap9.md).
