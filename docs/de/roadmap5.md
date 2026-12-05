# Roadmap 5 – fremde Treiber in einem Gast

[roadmap4.md](roadmap4.md) endet mit Version 0.40.0, die Editor-Runden
danach mit 0.41.2. TamXOs steuert seine Platten, Netzwerkkarten, USB
und den Bildschirm, den die Firmware eingerichtet hat, mit eigenen
Treibern. Alles darüber hinaus – die Rechen- und Videoeinheiten der
GPU, Soundchips aller Art, WLAN-Karten – braucht Treiber, die Hersteller
für Linux oder Windows schreiben, oft mit signierter Firmware, die nur
diese Treiber laden dürfen. Sie für TamXOs neu zu schreiben ist außer
Reichweite, und sie in TamXOs zu laden beendete „alles von Grund auf".

Diese Roadmap geht einen dritten Weg, in der Forschung als
Treiber-Domäne bekannt: TamXOs bekommt einen eigenen Hypervisor und
betreibt ein minimales Linux als Gast, dem es ein echtes Gerät
übergibt, zuerst die GeForce GTX 1650 des großen Lenovo. Im Gast läuft
der Treiber des Herstellers unverändert; TamXOs-Programme erreichen ihn
über einen Connector, einen typisierten Kanal zwischen TamXOs und dem
Gast. Der fremde Code bleibt im Gast, hinter dem Hypervisor und der
IOMMU, und TamXOs selbst bleibt sein eigenes (ADR 0081).

Mehr als eine Kopie von Qubes oder Xen macht daraus die Sprache: Die
Grenze zwischen TamXOs und einem Gast ist die Stelle, an der
Hypervisoren brechen, weil ein Gast gemeinsamen Speicher ändern kann,
während der Wirt ihn liest. TamXL benennt schon, wohin ein Zeiger zeigt
(`mem@`, `mmio@`, `phys@`); der Speicher des Gasts wird ein eigener
Raum, und der Prüfer entscheidet, was der Wirt damit tun darf. Die
Forschungsfrage aus Roadmap 1 – wie viel Korrektheit nominale Labels
fast umsonst bringen – bekommt ein neues Feld.

Die Fakten, von denen das ausgeht (29.10.2026): Der i5-4570 des
Heimservers hat VT-x mit EPT und erlaubt verschachtelte Virtualisierung
(`kvm_intel nested=Y`), der Hypervisor lässt sich also in
`tamxos-next` bauen und testen. Der große Lenovo (M710t) hat die GTX
1650 (`10de:1f82`) als einziges Anzeigegerät und einen Intel-HD-Audio-
Controller (`8086:a2f0`); ob er VT-d hat und seine Intel-Grafik
zuschalten kann, ist noch offen. Die Notizen vom 25.10.2026 zur GPU
(außerhalb des Repositorys) halten fest, was die Karte braucht: Ihre
Rechen- und Videoeinheiten starten nur mit NVIDIAs signierter
GSP-Firmware, die der Linux-Treiber lädt.

## M57 – Was die Maschinen können, Version 0.42.0 (erreicht)

- `kernel/virt/virt.tmxl`: VT-x, EPT, unrestricted guest und die
  VMX-Fähigkeits-MSRs beim Start gelesen und geloggt (`virt: vmx …
  ept …`).
- Die ACPI-Tabelle DMAR gelesen: die IOMMU-Einheiten, ihre Register, die
  Geräte, die jede abdeckt, reservierte Speicherbereiche (`virt: iommu
  …`).
- `virt` in der Shell listet beides; die PCI-Liste nennt, welche Geräte
  einem Gast übergeben werden könnten (ihre IOMMU-Gruppe).
- Das Firmware-Setup des Lenovo auf VT-d und die Intel-Grafik geprüft;
  das Ergebnis kommt in diese Roadmap.

Test: die Startzeilen auf `tamxos-next` (QEMU mit `-cpu host` und einer
nachgebildeten `intel-iommu`) und auf beiden Lenovos.

Erreicht (ADR 0082, `docs/kernel/m57-design.md`): `virt` und das
Startprotokoll nennen beides. `tamxos-next` hat VT-x mit EPT, VPID und
uneingeschränkten Gästen und mit `/data/iommu` eine Einheit für alle
seine Geräte. Der große Lenovo hat dieselben VT-x-Fähigkeiten (VMCS von
1024 Bytes); nachdem VT-d in seiner Firmware eingeschaltet war, zeigte er
eine Einheit für alle Geräte mit Interrupt-Remapping, Warteschlange und
Durchreichen, einen reservierten Bereich für den USB-Controller und die
GTX 1650 mit ihrem HDMI-Audioteil hinter dem Root-Port `00:01.0`. Seine
Firmware bietet auch die Intel-Grafik (IGD) als Anzeige an, der erste
Weg, den M63 ausprobiert. Der Mini-PC war ausgeschaltet und blieb in
dieser Runde außen vor.

## M58 – Ein Hypervisor-Kern, Version 0.43.0 (erreicht)

- VMX auf jedem Kern, der einen Gast betreibt (`VMXON`-Bereich, eine
  VMCS je virtueller CPU); beide Assembler lernen `vmxon`, `vmxoff`,
  `vmlaunch`, `vmresume`, `vmread`, `vmwrite`, `vmptrld`, `vmclear`,
  `invept`.
- EPT: der physische Speicher des Gasts aus Frames eines neuen
  Besitzers `guest`, angerechnet wie der eines Programms, nie
  ausgelagert.
- VM-Austritte: `CPUID`, `HLT`, Port-Zugriffe, EPT-Verletzungen für
  nachgebildete Geräte, externe Interrupts; ein Gast ist ein planbarer
  Eintrag wie ein Thread, also führt ihn der Scheduler aus M52 auf
  einem Kern aus.
- Ein erster Gast: ein paar hundert Bytes, die über eine nachgebildete
  serielle Schnittstelle schreiben und anhalten.

Test: Host-Tests der VMCS-Anordnung und der EPT-Tabellen; ein Skript auf
`tamxos-next` (verschachtelt) startet den kleinen Gast und liest seine
Ausgabe.

Erreicht (ADR 0083, `docs/kernel/m58-design.md`): `vm hello` startet
den ersten Gast auf `tamxos-next`, einen eingeplanten Eintrag, den ein
Kern jenseits des ersten in Zeitscheiben unter VMX ausführt, mit
EPT-Tabellen über Frames des Besitzers `guest`; er schreibt `hello from
the guest` über die nachgebildete serielle Schnittstelle in sein
Protokoll, führt `cpuid` aus und hält als `done 0` an, sein Speicher
kommt zurück, und `ps`, `log` und `kill` behandeln ihn wie ein
Programm. Der erste Kern tritt nie in den VMX-Betrieb ein, und jede
Zeitscheibe endet mit `vmclear`, sodass ein Gast zwischen Kernen
wandern kann. Ausgelassen: eine MSR-Bitmap (jedes `rdmsr` und `wrmsr`
beendet den Gast), nachgebildete Geräte jenseits der seriellen Ausgabe
(eine EPT-Verletzung beendet den Gast), `vm kill` oder `vm stop` (`kill
<id>` geht), EPT-Seiten jenseits von 4 KiB, mehr als eine virtuelle
CPU, Interrupts in den Gast.

## M59 – Ein Linux-Gast startet, Versionen 0.44.0 und 0.45.0 (erreicht)

- Direkter Start nach dem Linux-Boot-Protokoll: `bzImage` und eine
  initramfs von TamFS, `boot_params` mit der Speicherkarte, keine
  Firmware im Gast.
- Die Geräte, die ein Kernel zum Starten braucht: eine serielle
  16550-Schnittstelle, ein APIC je virtueller CPU und ein I/O-APIC, ein
  Timer, minimale ACPI-Tabellen (MADT, FADT), die TamXOs erzeugt.
- `vm start <Name>` und `vm stop`, die serielle Konsole eines Gasts in
  einem Shell-Fenster.
- Das Gast-Image (ein kleines Arch oder Debian mit Kernel und
  initramfs) entsteht in einem Hilfscontainer aus `docker/guest/`.

Test: Der Gast startet auf `tamxos-next` bis zur Shell; TamXOs
beantwortet währenddessen weiter SSH und den Desktop.

M59a erreicht (0.44.0, ADR 0084, `docs/kernel/m59a-design.md`): `vm
start linux` lädt Debians Kernel 6.12 und eine Busybox-initramfs aus
`/vm/linux/` nach dem 32-Bit-Boot-Protokoll von Linux, mit einer
MP-Tabelle und ohne Firmware; der Kernel entpackt sich, wechselt in den
Long Mode, schaltet auf den x2APIC um, den der Hypervisor über
MSR-Austritte bedient, liest seine TSC-Frequenz aus CPUID, schaltet
seine Konsole auf der nachgebildeten 16550 ein und erreicht nach weniger als 1,5 s
Gastzeit `Run /init as init process`, während SSH durchgehend
antwortet. `vm output` zeigt die Konsole des Gasts, `vm stop` beendet
einen Gast, der Hilfscontainer in `docker/guest/` baut das Image, und
`scripts/vm-linux-test.ps1` prüft es auf `tamxos-next`. M59b schuldet
noch Interrupts in den Gast (ein `hlt` beendet ihn weiterhin, sodass er
dort als `done 0` endet und der Nutzerraum nach dem FIFO stockt), den
Timer, die serielle Eingabe und `vm console` in einem Shell-Fenster,
ACPI-Tabellen (MADT, FADT) statt `noapic` und den Gast bis zur Shell.

M59b erreicht (0.45.0, ADR 0085, `docs/kernel/m59b-design.md`): Der
Gast startet in etwa 10 s bis zum Busybox-Prompt `~ # `. Interrupts erreichen ihn über das
Interruptions-Feld des Eintritts und Interrupt-Window-Exiting, aus einem
Modell des lokalen APIC (sein Timer im One-Shot-, periodischen und
TSC-Deadline-Modus auf dem TSC, Self-IPIs) und des Paars von 8259 im
Virtual-Wire-Modus über LINT0; die 16550 löst ihre Empfangs- und
Sender-Interrupts aus, sodass die Ausgabe des Nutzerraums fließt; ein
`hlt` bei eingeschalteten Interrupts ist ein Warten (`halt` in `ps`, 0 %
CPU), das der erste Kern beendet, wenn der Timer des Gasts fällig ist
oder Eingabe ankam; die CMOS-Uhr nennt die Uhrzeit. `vm send <id>
<Text>` tippt eine Zeile in den Gast, `vm console <id>` zeigt seine
Konsole in der Shell bis Strg+], und der Gast beantwortet `uname -a`,
`date` und `cat /proc/interrupts`; `scripts/vm-linux-test.ps1` prüft
es auf `tamxos-next`. Die ACPI-Tabellen (MADT, FADT) bleiben
aufgeschoben: Die MP-Tabelle und `noapic` tragen den Gast ohne
I/O-APIC, und die virtio-Geräte von M60 kommen über PCI mit MSI-X, das
keins von beiden braucht; sie kommen, wenn ein Gast sie braucht.

## M60 – virtio für den Gast, Versionen 0.46.0 und 0.47.0 (erreicht)

- Eine PCI-Host-Bridge für den Gast und die Geräteseite von virtio:
  `virtio-blk` (ein Plattenabbild auf TamFS), `virtio-net` (über den
  Netzwerkstapel von TamXOs), `virtio-console`.
- Die Platte des Gasts bleibt erhalten; sein Netz erreicht das LAN über
  TamXOs.

Test: Der Gast installiert ein Paket über das Netz, schreibt seine
Platte und findet die Dateien nach einem Neustart wieder.

M60 läuft wie M59 in zwei Runden: M60a (0.46.0) bringt den PCI-Bus,
`virtio-blk` und `virtio-console`, M60b (0.47.0) `virtio-net`.

M60a erreicht (0.46.0, ADR 0086, `docs/kernel/m60a-design.md`): Der
Gast findet eine Host-Bridge und seine virtio-Geräte über den
PCI-Konfigurationsmechanismus 1 ohne ACPI-Tabellen. Die Geräte sprechen
die Legacy-Schnittstelle von virtio-pci über Port-Zugriffe, sodass
keine Instruktion dekodiert werden muss; die MSI-X-Tabelle jedes Geräts
ist eine Seite Gastspeicher, die der Hypervisor liest, wenn das Gerät
auslöst, mit INTx an den 8259 als Rückfall. `vm disk <Name> <MiB>`
legt ein dünn besetztes Abbild `/vm/<Name>/disk` auf TamFS an, das `vm
start` als `/dev/vda` anhängt; seine Anfragen laufen im Austritt der
Benachrichtigung auf dem Kern des Gasts mit den Rechten seines
Besitzers. Der Gast formatiert die Platte, hängt sie ein, schreibt eine
Datei und findet sie nach `vm stop` und einem neuen `vm start` wieder;
`/dev/hvc0` schreibt neben der seriellen Schnittstelle in den
Konsolenring des Gasts, `/proc/interrupts` nennt die virtio-Geräte, und
`scripts/vm-linux-test.ps1` prüft es auf `tamxos-next`.

M60b erreicht (0.47.0, ADR 0087, `docs/kernel/m60b-design.md`): Der
Gast hat eine virtio-net-Karte `eth0` mit eigener MAC-Adresse, über
eine Brücke an die Netzwerkkarte von TamXOs angeschlossen: Seine Frames
gehen unverändert hinaus, und die Frames für seine MAC, dazu jeder
Broadcast und Multicast, erreichen ihn über einen Ring je Gast, den die
Netzwerkpumpe füllt und das Gerätemodell leert, wobei ein haltender
Gast geweckt wird. Die Karte ist im Promiscuous-Modus, solange ein Gast
läuft, über eine neue Operation des Treibervertrags (die
Steuerwarteschlange von virtio-net, RCTL der e1000 und der igb,
AcceptAllPhys der Realtek), und `net` zeigt es. Der Gast macht sein
eigenes DHCP mit `udhcpc` von busybox, holt die Release-Datei von
trixie und Debians Paket `hello` von `deb.debian.org` auf seine Platte,
entpackt es dort und führt es aus, und findet es nach `vm stop` und
einem neuen `vm start` wieder; `scripts/vm-linux-test.ps1` prüft es auf
`tamxos-next`. Als Nächstes kommt M63.

## M61 – Der Connector, Version 0.48.0 (erreicht)

- `virtio-vsock` für Nachrichten und gemeinsamer Speicher für große
  Daten zwischen TamXOs und dem Gast.
- Der Speicher des Gasts ist ein eigener Raum in TamXL (`guest@T`): Der
  Prüfer erlaubt, aus ihm zu kopieren und einen Wert einmal zu lesen,
  nie aber einen Zeiger des Gasts zu benutzen oder dieselbe Stelle
  zweimal zu lesen; der klassische Double-Fetch-Fehler wird damit ein
  Kompilierfehler. Der Entwurf ist die erste Frage der Runde; seine
  Regeln gehören in den Prüfer, nicht in den Codegenerator.
- `lib/guest.tmxl`: Ein Programm fragt einen Dienst im Gast und bekommt
  eine Antwort oder eine genaue Absage; ein kleiner Dienst im Gast-Image
  antwortet.

Test: Host-Tests der neuen Prüfungen (angenommene und abgewiesene
Programme); ein Programm auf `tamxos-next` fragt den Gast und bekommt
auch unter Last Antworten.

## M62 – Geräte übergeben, Version 0.49.0 (erreicht)

- Die IOMMU aus M57 eingerichtet: Seitentabellen je Gast, die Frames
  des Gasts für die DMA des Geräts abgebildet, Interrupt-Remapping,
  damit die MSIs des Geräts die virtuelle CPU des Gasts erreichen.
- Ein Gerät verlässt TamXOs (sein Treiber hält an, `pci` nennt den
  Gast) und kommt zurück, wenn der Gast endet.
- Zuerst mit einer Netzwerkkarte hinter QEMUs nachgebildeter IOMMU auf
  `tamxos-next`, dann auf dem Lenovo.

Test: Ein Skript übergibt dem Gast eine `e1000e`, deren Verkehr dann
sein eigener Linux-Treiber trägt; nach dem Ende des Gasts übernimmt
TamXOs' Treiber sie wieder.

## M63 – Die GTX 1650 im Gast, Version 0.50.0 (erreicht)

- Die Karte auf dem großen Lenovo an den Gast übergeben; NVIDIAs
  Linux-Treiber und seine GSP-Firmware laden im Gast, `nvidia-smi`
  antwortet über den Connector.
- Der Bildschirm: Die Karte ist TamXOs' einzige Anzeige. Die Runde
  probiert in dieser Reihenfolge die Intel-Grafik des Lenovo, TamXOs
  ohne eigenen Bildschirm (SSH und die Viewer) und den Gast, der
  TamXOs' Bilder zeigt, die TamXOs in gemeinsamen Speicher zeichnet.
  Welcher Weg bleibt, entscheidet, was funktioniert, und eine bessere
  Idee ist willkommen.

Test: live auf dem Lenovo, da kein Emulator diese Karte hat.

Stand der Runde: Der Bildschirm nahm den zweiten Weg. Die Firmware des
Lenovo betreibt ein Videogerät; ist die Intel-Grafik gewählt, schaltet
sie den Steckplatz der Karte ab, der erste Weg ist auf dieser Firmware
also verschlossen, und die Einstellung bleibt auf Auto mit der Karte als
Boot-Anzeige. `kmain` beansprucht jetzt nur die Anzeigefunktion, deren
BAR den Framebuffer der Firmware hält, und `vm start` darf sie nennen:
TamXOs kopiert dann sein Bild ins RAM und gibt die Karte frei, der
Desktop läuft dort für den Web-Desktop und den nativen Viewer weiter,
der Monitor soll die Konsole des Gasts über NVIDIAs DRM-Treiber
zeigen (seine Module brauchen noch ACPI-Tabellen im Gast, also bleibt
er vorerst dunkel), und der lokale Bildschirm bleibt bis zu einem
Neustart dunkel. Die Übergabe
lernte, was die Karte braucht: ein Fenster von `0xC0000000` bis
`0xE0000000` mit den BARs größtes zuerst für ihr BAR von 256 MiB, einen
Schatten ihres Erweiterungs-ROMs, beim Anhängen genommen, für das
Video-BIOS, und einen Vektor des Wirts je Gerät neben ihrer
Audiofunktion. Ein zweites Gast-Image `gpu` trägt NVIDIAs offenes
Kernelmodul 550 mit der GSP-Firmware für Turing und `nvidia-smi`.
Erreicht am 07.11.2026: `nvidia-smi` über den Connector nennt die GTX
1650 mit 4096 MiB in zwei Starts in Folge, sobald der Hypervisor die
PAT des Gasts ehrte (der DMA-Selbsttest des GSP hatte eine Seite
gelesen, die der Gast uncached abbildete).
`scripts/pass-test.ps1` prüft die Freigabe mit QEMUs VGA und das ROM
unter SeaBIOS auf `tamxos-next`; Entwurfsseite
`docs/kernel/m63-design.md`, ADR 0090.

Erreicht für M64a am 07.11.2026: Auf dem Lenovo holen `llm.tmxl` und
`vm stream` die Antworten von `qwen2.5:0.5b` von der Karte über den
Connector, Token für Token; Designseite `docs/kernel/m64a-design.md`,
ADR 0091.

## M64 – Erste Anwendungen, Versionen 0.51.0 und 0.52.0 (erreicht)

- Sprachmodelle: Ein TamXOs-Programm schickt eine Anfrage über den
  Connector an einen Modellserver im Gast und zeigt die Antwort, während
  sie entsteht.
- Video: Der Gast dekodiert mit der Videoeinheit der Karte, die Bilder
  kommen über gemeinsamen Speicher in ein TamXOs-Fenster; damit laufen
  die Kursvideos in TamXOs.

Test: beides auf dem Lenovo; die Teile ohne Karte auf `tamxos-next`.

M64 läuft wie M59 in zwei Runden: M64a (0.51.0) bringt die
Sprachmodelle, M64b (0.52.0) das Video.

Stand der Runde: M64a ist gebaut (ADR 0091,
`docs/kernel/m64a-design.md`). Der Connector lernte Streams: Eine
vsock-Verbindung zum Dienst des Gasts bleibt offen, die Anfrage geht als
ein Rahmen hinaus, der Dienst antwortet mit Rahmen, sobald er sie hat,
und endet mit einem Rahmen der Länge 0; der erste Rahmen darf 120 s
dauern, während ein Modell lädt, spätere je 30 s. Programme erreichen
Streams über die Dienste 54 bis 57 (`guest_open`, `guest_read`,
`guest_close` und `guest_find`, ein Gast an seinem Namen) und
`lib/guest.tmxl` mit `guest_http`; die Shell gibt einen mit `vm stream
<id> <request>` aus. Der Befehl `http` des Dienstes reicht eine Anfrage
an einen Port im Gast weiter und schickt den Status und jede Zeile des
Rumpfs der Antwort als Rahmen, sodass der Kernel nichts von HTTP oder
JSON weiß. Das gpu-Image bekam `libcuda` und den PTX-Compiler des
Treibers 550 und ein Platten-Image `/vm/gpu/disk` mit Ollama v0.40.15
und dem Modell `qwen2.5:0.5b`, das `/init` des Gasts einhängt und
startet. Gäste wachsen bis 16 GiB, ihr RAM über 3 GiB geht bei 4 GiB
weiter, und Platten bis 64 GiB. `programs/llm.tmxl` schreibt eine
gestreamte Antwort in sein Protokoll, `programs/chat/` zeigt sie in
einem Fenster. Auf `tamxos-next` prüft `guest-test` den Stream-Weg mit
dem Testbefehl `stream <n> <ms>` des Dienstes, ein Programm, das einen
Stream liest, und `llm.tmxl`, das den Gast an seinem Namen findet; das
Modell selbst und ein Gast über 3 GiB laufen nur auf dem Lenovo, dessen
Ergebnis die Sitzung einträgt.

Stand der Runde: M64b ist gebaut (ADR 0092,
`docs/kernel/m64b-design.md`). Die Bilder passen nicht in die Rahmen
eines Streams, also gehen sie durch einen Ring im gemeinsamen Speicher
des Gasts: ein Kopf in der ersten Seite (Größe, Format BGRA, Bildrate,
Plätze, `head` vom Gast geschrieben, `tail` von TamXOs) und bis zu 64
Plätze von je einem Bild. `vm start` nimmt die Größe des Shares als
Wort `shm <MiB>`, eine Zweierpotenz von 1 bis 64, damit BAR2 genau
passt. Die Anfrage `video <w> <h> <source>` des Dienstes startet ffmpeg
mit `-hwaccel cuda`, wenn die Karte da ist, sonst in Software, skaliert
auf die erbetene Größe und füllt den Ring, während der Stream nur kurze
Textrahmen trägt: den ersten mit Größe, Rate und Plätzen, alle 5 s `at
<Bild>` gegen die Leerlaufgrenze des Streams, zuletzt `end <Bilder>`
oder den Fehler; `test:<n>` erzeugt Testbilder ohne ffmpeg. Das
gpu-Platten-Image bekam ffmpeg und ffprobe aus Debian, die initramfs
`libnvcuvid` des Treibers. `programs/video/` prüft den Kopf des Rings
einmal gegen die echte Größe des Shares, nimmt jedes fällige Bild mit
einer Kopie in der Bildrate des Videos heraus, verwirft die verspäteten
und zeigt sie in einem Fenster mit einer Statuszeile oder spielt über
SSH blind. Auf `tamxos-next` spielt `guest-test` 60 Testbilder in etwa
zwei Sekunden; das Dekodieren auf der Karte und ein Kursvideo laufen
nur auf dem Lenovo, dessen Ergebnis die Sitzung einträgt.

Erreicht für M64b am 08.11.2026: Auf dem Lenovo spielt das erste
Kursvideo über die Karte in `programs/video/` (`video 1280x720 30/1
17797 9 cuda`, ein Clip von 60 s mit 1801 gezeigten und 0 verworfenen
Bildern); Designseite `docs/kernel/m64b-design.md`, ADR 0092. Roadmap 5
ist vollständig.

Mit M64b ist Roadmap 5 vollständig; die Seite
[guests.md](guide/guests.md) des Benutzerhandbuchs geht alles der
Reihe nach durch. TamXOs bekam einen eigenen
Hypervisor, von den wenigen Bytes des ersten Gasts bis zu einem
Debian-Kernel mit Shell, virtio-Platte, Netz, vsock und gemeinsamem
Speicher, die IOMMU, die einem Gast ein echtes Gerät übergibt, die GTX
1650, dort von NVIDIAs Treiber betrieben, und zwei Anwendungen davon
über den Connector: ein Sprachmodell und Video. Was die offenen Fragen
unten übrig lassen, gehört Roadmap 6 ([roadmap6.md](roadmap6.md)): Ton,
die Konsole des Gasts auf dem Monitor und die ACPI-Tabellen, die sie
braucht, die Typen des Connectors, längere Anfragen und Video mit
Spulen und mehr als einem zur Zeit.

## M65 – Komfort, Versionen 0.54.0 und 0.55.0

Eine Runde nach der Roadmap, aus den Wünschen des Nutzers, sobald die
Gäste auf dem Lenovo liefen: was den täglichen Gebrauch erleichtert,
keine neue Fähigkeit der Gäste.

- Gast-Vorgaben: `vm start gpu` startet den Satz des Lenovo wie die
  lange Zeile, da `/vm/<name>/start` die Worte hält und `vm default` sie
  schreibt (0.54.0).
- Ein Verlauf, der die Sitzung überdauert: `~/.history` mit den letzten
  200 Zeilen, `history` und `history clear` (0.54.0).
- Die Zwischenablage mit dem Browser: mit der Maus in einem
  Shell-Fenster gewählter Text und was Programme kopieren, erreichen
  die Zwischenablage des Browsers, ein Einfügen im Browser das
  oberste Fenster (0.54.0).
- Das Handy: Die Seite öffnet die Tastatur des Handys und bietet die
  Tasten, die ihr fehlen (0.55.0).
- Eigene Verknüpfungen des Nutzers auf dem Desktop, jede ein Befehl in
  einem neuen Shell-Fenster (0.55.0).

Erreicht für 0.54.0 am 08.11.2026: ADR 0094, Designseite
`docs/kernel/m65-design.md`; die Tests von Desktop, Konsole, Viewern,
Gästen und Shell auf `tamxos-next`. Erreicht für 0.55.0 am
08.11.2026: ADR 0095, Designseite `docs/kernel/m65b-design.md`; das
Handy vom Nutzer probiert.

## M66 – Der Handy-Modus, Version 0.58.0

Eine Runde nach der Roadmap, aus dem Wunsch des Nutzers, den Desktop
auf dem Handy wie die eigenen Apps des Handys zu benutzen. Von zwei
Wegen, einem eigenen zweiten Desktop für das Handy und einem
Handy-Modus des einen Desktops, wählte der Nutzer den Handy-Modus.

- Die Seite auf einem Handy schickt nach der Anmeldung ihre Größe, und
  der Desktop nimmt im Speicher die Form des Handys an; ein Browser mit
  Maus oder `screen phone off` gibt ihn dem Monitor zurück.
- Auf einem Handy füllt jedes Fenster den Bildschirm; die Programme
  ordnen sich für kleine und sich drehende Fenster an.
- Eine Fensterliste in der Leiste wechselt zwischen den Fenstern und
  beendet sie, auch auf dem Monitor.
- Die Platte des gpu-Gasts trägt `qwen2.5:3b` und `llama3.2:3b` neben
  den drei Modellen von vorher.

Erreicht für 0.58.0 am 09.11.2026: ADR 0096, Designseite
`docs/kernel/m66-design.md`; die Tests des Desktops auf `tamxos-next`
und die Seite in der Handy-Emulation von Edge. 0.59.0 brachte am
09.11.2026 die Videoliste `programs/videos/`, die die Videos eines
Gasts mit einem Tipp spielt, und behob die Treppe in der Antwort eines
Gasts in der Shell. 0.60.0 gab den Videos Ton im Browser und aus den
Lautsprechern des Lenovo (ADR 0097), mit einem dritten an einen Gast
übergebenen Gerät. 0.61.0 brachte den Ton in den nativen Viewer und gab
jedem Gast minimale ACPI-Tabellen (ADR 0098), sodass die Konsole des
gpu-Gasts den Monitor erreicht.

## Offene Fragen

- **Der Bildschirm** (M63): Seit 0.50.0 gibt TamXOs seinen Bildschirm
  dem Gast, der die Karte nimmt, und läuft für die Viewer im Speicher
  weiter, bis zu einem Neustart. Was bleibt, ist der dritte Weg: Der
  Gast zeigt TamXOs' Bilder, die TamXOs in gemeinsamen Speicher
  zeichnet, sodass der Monitor wieder TamXOs' Desktop zeigt, während
  dem Gast die Karte gehört; er baut auf der Konsole des Gasts auf der
  Karte auf und bleibt einer späteren Runde überlassen.
- **Ton**: der HD-Audio-Controller geht seit M62 an einen Gast (0.49.1
  auf dem Lenovo, der Realtek-Codec als Soundkarte des Gasts); derselbe
  Weg diente auch Bluetooth und WLAN-Karten. Ein eigener Treiber für
  TamXOs bleibt offen und ebenso der Ton eines Videos (M64b): Die
  Kursvideos spielen ohne ihre AAC-Spur. Der Gast könnte ihn neben den
  Bildern auf dem übergebenen Controller abspielen oder ihn durch einen
  zweiten Ring an einen Treiber von TamXOs zurückschicken.
- **Video** (M64b): ein Video zur Zeit je Gast, kein Spulen, höchstens
  1280x720 im Programm und kein Lebenszeichen, während ffmpeg startet.
- **Die Typen des Connectors**: ob sich mehr vom Protokoll eines Gasts
  als der Speicherraum – Nachrichtenformate, wer was senden darf – beim
  Kompilieren prüfen lässt.
- **Längere Anfragen** (M64a): Eine Anfrage an den Dienst des Gasts fasst
  4092 Bytes, genug für einen Prompt, aber nicht für einen langen
  Gesprächsverlauf, darum schickt der Chat jeden Prompt allein. Eine
  Anfrage als Stream von Rahmen oder der Verlauf im Gast gehalten würde
  die Grenze aufheben.

## Wie die Runden laufen

Wie in Roadmap 4: ein Meilenstein ist eine Runde und ein Pull Request,
mit ADR und Design-Seite zuerst, den Host-Tests und den Skripten auf
`tamxos-next`, den Tests der Stufe der Runde, der Doku in beiden
Sprachen, dann Merge und die Lenovos. Runden, die die Karte brauchen,
enden mit einem Live-Test auf dem großen Lenovo, den der Benutzer an
dessen Bildschirm verfolgt. Die Reihenfolge ändert sich, sobald etwas
anderes wichtiger ist.

[roadmap6.md](roadmap6.md) setzt mit Ton, Bildschirm und Connector fort.
