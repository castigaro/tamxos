# Gäste und die Grafikkarte

TamXOs hat seit Roadmap 5 einen eigenen Hypervisor
([roadmap5.md](../roadmap5.md)). Er führt ein kleines Linux als Gast
aus, übergibt dem Gast ein echtes Gerät wie die GeForce GTX 1650 des
großen Lenovo und lässt Programme von TamXOs nutzen, was der Treiber
des Herstellers im Gast kann: eine Frage mit einem Sprachmodell
beantworten, ein Video dekodieren. Der fremde Treiber kommt nie nach
TamXOs; er bleibt im Gast, hinter dem Hypervisor und der IOMMU. TamXOs
bringt den kleinen Linux-Gast `linux` mit; der Satz für die
Grafikkarte, GPU, und die Programme, die ihn nutzen, Chat und Video,
sind Pakete des Repositorys `tamxos-apps`, jedes mit einer Seite, die
sagt, was es braucht und wie man es installiert. Diese Seite geht den
Teil des Systems der Reihe nach durch, von den Dateien des Gasts bis zu
einem übergebenen Gerät. Die Befehle selbst stehen in
[shell.md](shell.md) (`vm`, `pci`, `virt`, `iommu`, `screen`); die
Designseiten
`docs/kernel/m57-design.md` bis `m64b-design.md` und die ADRs 0081 bis
0092 sagen, warum.

## Was die Maschine braucht

Ein Gast braucht VT-x mit EPT und uneingeschränkten Gästen und einen
zweiten Prozessorkern, da der erste Kern nie Code eines Gasts ausführt.
`virt` zeigt, was der Prozessor bietet (`vmx: yes, ept yes …`), und `vm`
antwortet `vmx: ready`, wenn Gäste laufen können. Ein Gerät zu übergeben
braucht zusätzlich VT-d: `virt` listet die Einheiten der IOMMU, und
`iommu` zeigt sie mit ihren Domänen. Beide Lenovos haben es; im
Container `tamxos-next` laufen Gäste verschachtelt in KVM, und ein Start
mit `/data/iommu` gibt ihm für die Tests eine IOMMU.

## Die Dateien des Gasts

Ein Gast startet aus `/vm/<name>/`: `kernel` (Debians Kernel als
`bzImage`), `initrd` (eine busybox-initramfs mit dem Dienst `tamxd`, der
TamXOs antwortet) und `cmdline` und die freiwillige `disk`. Der Helfer in
`docker/guest/` baut den Satz `linux` auf einer Maschine mit Docker:

```
docker build -t tamxos-guest docker/guest
docker run --rm -v /tmp/tamxos-guest:/out tamxos-guest /make-guest.sh
```

Der Lauf schreibt den Satz nach `/tmp/tamxos-guest/`: einen Kernel mit
den Treibern für die Platte, die Netzwerkkarte und den vsock des Gasts,
die Treiber für e1000e, NVMe und HD Audio für übergebene Geräte, den
Dienst und die Datei `about`. Andere Sätze entstehen genauso aus ihrem
eigenen Ordner: Der Satz GPU des Repositorys `tamxos-apps` fügt NVIDIAs
Treiber, Ollama und ffmpeg und ein Platten-Image hinzu. Ein Satz kommt
mit `scp -O` in sein Verzeichnis auf TamXOs:

```
ssh tam@<host> "mkdir vm"
ssh tam@<host> "mkdir vm/linux"
scp -O kernel initrd cmdline tam@<host>:vm/linux/
```

Das Platten-Image braucht über scp eine Weile (die 2,6 GB dauerten auf
dem Lenovo etwa 17 Minuten). Ein eigener Gast bekommt mit `vm disk
<name> <MiB>` eine leere Platte (bis 64 GiB); der Gast formatiert sie
selbst, etwa mit `mke2fs /dev/vda` in der busybox-Shell.

### Gast-Sets auf dem Stick

Seit 0.70.0 kann ein Set auf dem TamXOs-Stick mitreisen (M76b). Lege
die Sets in einem Ordner als `vm\<name>\` mit ihren Dateien ab, dazu
die Datei `about`, die `make-guest.sh` daneben schreibt, und was sonst
mit soll, etwa `videos\`, und schreibe den Stick damit:

```
pwsh -File scripts\write-stick.ps1 -GuestsFrom D:\tamxos-guests
```

Nach dem Image legt das Skript im freien Platz des Sticks eine
exFAT-Partition `TAMXGUEST` an und kopiert den Ordner darauf. Eine
Installation vom Stick lässt diese Partition in Ruhe. Ein vom Stick
installiertes System zeigt auf seinem Desktop das Symbol Guests: Mit
eingestecktem Stick zeigt es die Sets mit ihren Beschreibungen, prüft
die Grafikkarte, die ein Set nennt, gegen die dieses PCs, kopiert die
gewählten Sets nach `/vm/` und schreibt ihre Startwörter mit der Karte
dieses PCs (`vm default`), sodass nur noch `vm start <name>` bleibt.
Ist Guests fertig oder wird es geschlossen, hängt es den Stick aus, der
dann abgezogen werden darf; einen von Hand eingehängten Stick gibt
`umount <name>` frei.
Ist die Virtualisierung im BIOS aus, sagt es, welche Einstellung
fehlt; das Kopieren geht trotzdem.

Die Datei `about` ist schlichter Text, eine Angabe pro Zeile:

```
title de Sprachmodelle und Videos auf der Grafikkarte
title en Language models and videos on the graphics card
text de Ollama mit fünf Modellen …
text en Ollama with five models …
ram 4096
needs vtd
gpu 10de:1e00-1fff 10de:2180-21ff
start 4096 pci @gpu pci @gpu-audio shm 32 forward 11434
```

`gpu` nennt die Karten, zu denen das Set passt, als Hersteller- und
Geräte-ID oder Bereiche davon; `@gpu` und `@gpu-audio` in `start`
stehen für die Karte dieses PCs und ihre Sound-Funktion. Ein Set ohne
`gpu` läuft auf jedem PC mit VT-x.

### Ein Set für eine Grafikkarte

Ein Set, das im Gast eine Grafikkarte betreibt, trägt den Treiber und
die Firmware des Herstellers und nennt in seiner Datei `about` die
Karten, zu denen es passt. Der Satz GPU des Repositorys `tamxos-apps`
passt zu NVIDIAs Karten der Turing-Generation (GTX 16xx, RTX 20xx);
seine Seite sagt, was für eine andere Karte zu ändern ist. AMD- und
Intel-Karten brauchen eigene Treiber im Gast; ein solches Set hat noch
niemand gebaut.

## Einen Gast starten

```
tamxos:/# vm start linux
started 8 vm linux
tamxos:/# vm output 8
…
TamXOs guest ready
~ #
tamxos:/# vm send 8 uname -a
tamxos:/# vm output 8 200
~ # uname -a
Linux (none) 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC … x86_64 GNU/Linux
~ #
tamxos:/# vm stop 8
stopped 8
```

`vm start <name> [<MiB>]` startet den Kernel aus `/vm/<name>/` mit so
viel Speicher (256 MiB ohne Angabe, 64 bis 16384; über 3 GiB setzt sich
das RAM des Gasts ab 4 GiB fort). Der Gast ist ein Prozess des Nutzers:
`ps` zeigt ihn als `vm <name>` auf einem Kern nach dem ersten, `kill
<id>` beendet ihn wie `vm stop <id>`. Seine serielle Konsole geht in
einen Ring, den `vm output <id> [<bytes>]` zeigt; `vm send <id> <text>`
tippt eine Zeile hinein, und `vm console <id>` folgt ihr live bis
Strg+]. Linux bootet in etwa zehn Sekunden bis zum busybox-Prompt und
wartet dann in `hlt`, ein untätiger Gast kostet also keine
Prozessorzeit (`ps` zeigt `halt`).

Jeder Linux-Gast hat eine Platte (`/vm/<name>/disk`, wenn es sie gibt,
als `/dev/vda`), eine Netzwerkkarte mit einer MAC `02:54:58:…`, die das
Netz erreicht, in dem TamXOs hängt (der Gast macht sein eigenes DHCP:
`udhcpc -i eth0 -n -q`), einen vsock für die Verbindung und ohne Angabe
einen gemeinsamen Speicher von 4 MiB. `vm` listet jeden Gast mit allem:

```
tamxos:/# vm
vmx: ready
guest 0 pid 8 running  linux exits 4183 irq 912 disk 64M blk 310/42 net 02:54:58:12:34:57 rx 812 tx 455 vsock 0 rx 24 tx 18 shm 4M id 513 262668K con 21345
```

`vm start … shm <MiB>` setzt den gemeinsamen Speicher auf 1, 2, 4, 8,
16, 32 oder 64 MiB; ein Video in 1280x720 braucht `shm 8` oder mehr
(siehe unten). Bis zu vier Gäste laufen gleichzeitig.

Ein Satz, der immer gleich startet, behält seine Worte (M65): `vm
default <Name> <Worte>` schreibt alles, was auf den Namen folgen
würde, Speicher, Geräte und Share, nach `/vm/<Name>/start`, und `vm
start <Name>` nimmt sie von dort. Ein auf der Zeile genanntes Wort
geht vor dem der Datei: `vm start gpu 2048` ändert nur den Speicher,
`vm start gpu pci none` startet den Satz ohne seine Geräte. `vm
default <Name>` zeigt die Worte, `vm default <Name> none` vergisst sie.

```
tamxos:/# vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32
/vm/gpu/start: 4096 pci 01:00.0 pci 01:00.1 shm 32
tamxos:/# vm start gpu
started 1 vm gpu
```

## Ein Port in den Gast

Ein Dienst im Gast kann unter TamXOs' eigener Adresse antworten (M74,
[shell.md](shell.md#vm-hello--start-name-mib-pci-bdfnone-shm-mib-forward-portnone-default-name-wortenone--stop-id--output-id-bytes--send-id-text--console-id--disk-name-mib--ask-id-text--stream-id-request--vsock-id)):
`forward <Port>` unter den Startworten öffnet diesen TCP-Port auf
TamXOs, solange der Gast läuft, und jede Verbindung geht über den Dienst
des Gasts an denselben Port unter `127.0.0.1` des Gasts, Bytes in beide
Richtungen unverändert. Der Gast behält keine eigene Adresse und bleibt
für das LAN geschlossen; TamXOs lauscht, darum weist ein Port, den
TamXOs selbst benutzt, den Start ab (`vm: port <n> is taken`). Das
Ollama des gpu-Satzes, das im Gast auf localhost 11434 lauscht, wird so
zu Port 11434 an der Adresse des Lenovo für Open WebUI auf dem Homeserver
und dessen Cluster-Gateway, wie sie der native Linux-Node geboten hat:

```
tamxos:/# vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32 forward 11434
/vm/gpu/start: 4096 pci 01:00.0 pci 01:00.1 shm 32 forward 11434
tamxos:/# vm start gpu
started 1 vm gpu
tamxos:/# vm
guest 0 pid 1 halt     linux … shm 32M id 256 fwd 11434 conns 2 pci 01:00.0,01:00.1 …
```

Bis zu vier Ports je Gast, nur für Admins; die Weiterleitungen enden
mit dem Gast, und ein Client, der sich vor dem Start des Dienstes
verbindet, wird wieder geschlossen. Die Antwort bleibt, was der Dienst
sendet, also gehen HTTP mit Keep-Alive und gestreamte Antworten durch.

## Mit dem Gast reden: die Verbindung

Der Dienst `tamxd` im Gast lauscht am vsock. `vm ask <id> <text>`
schickt eine Anfrage und gibt die Antwort aus; Programme tun dasselbe
über `lib/guest.tmxl` (`programs/ask.tmxl` zeigt, wie):

```
tamxos:/# vm ask 7 uname
Linux (none) 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC … x86_64 GNU/Linux
tamxos:/# vm ask 7 run free -m
              total        used        free      shared  buff/cache   available
Mem:            231          30         188           0          12         195
```

Der Dienst kennt `uname`, `date`, `run <command>` (die Ausgabe des
Befehls, bis 60000 Bytes, innerhalb von 2 s), `sum` und `fill` auf dem
gemeinsamen Speicher und die Stream-Anfragen `stream <n> <ms>`, `http
<METHOD> <port> <path>`, `video <w> <h> [sound <s>] [from <Sekunden>]
[region <Bytes>] <source>` und, für den Kernel, `desktop <w> <h>
[region <Bytes>]` (M69). Ein Stream hält
die Verbindung offen und schickt Rahmen, sobald er sie hat, die `vm
stream <id> <request>` Zeile für Zeile bis zum Ende ausgibt; der erste
Rahmen darf bis zu zwei Minuten dauern (ein Modell lädt), spätere 30 s.
Seit 0.64.0 bedient der Dienst jede Verbindung in einem eigenen Kind,
sodass ein `vm ask` antwortet, während ein Stream läuft; davor bediente
er eine Verbindung auf einmal, und der zweite Frager bekam `vm:
timeout`. Anfragen fassen bis zu 65532 Bytes (seit 0.63.0; davor 4092),
Rahmen bis zu 64 KiB.

## Ein Gerät übergeben

`pci` listet jedes PCI-Gerät mit seinem Besitzer: `tamxos` für einen
der Treiber von TamXOs, `free` oder `guest <n>`. `vm start <name>
[<MiB>] pci <bdf>` übergibt dem Gast ein freies Gerät, bis zu drei je
Gast (vor 0.60.0 zwei): Der Gast findet es an seinem eigenen PCI-Bus und betreibt es mit
seinem eigenen Treiber, sein DMA geht durch die IOMMU mit den
Seitentabellen des Gasts, seine Interrupts erreichen den Gast als MSI.
Endet der Gast, wird das Gerät zurückgesetzt und ist wieder frei. Das
Gerät muss `free` sein, mit einer Ausnahme: Ein NVMe-Controller von
TamXOs, dessen Platten weder die Wurzel noch einen Mount tragen, lässt
los, solange der Gast läuft, und kommt danach zurück (`disks` lässt
seinen Namensraum so lange weg).

```
tamxos:/# pci
00:1f.3 8086:a2f0 class 04/03 free
01:00.0 10de:1f82 class 03/00 tamxos
01:00.1 10de:10fa class 04/03 free
tamxos:/# vm start gpu 4096 pci 01:00.0 pci 01:00.1
started 1 vm gpu
tamxos:/# iommu
unit 0 at 0xfed90000 translation on, caching mode no, domains: host pass-through 23 devices, guest 0 01:00.0 01:00.1
faults: none
```

Auch die Grafikkarte, auf der TamXOs zeichnet, darf gehen (0.50.0):
TamXOs gibt dann seinen Bildschirm frei, der Desktop läuft im Speicher
weiter, der Web-Desktop und der native Viewer zeigen ihn weiter
(`screen` endet mit `released to a guest`). Seit 0.61.0 hat der Gast
ACPI-Tabellen, also laden NVIDIAs DRM-Module, und der Gast des gpu-Sets
hat den Monitor; seit M69 zeigt sein Dienst dort wieder TamXOs' Desktop
(`screen` ergänzt `shown by guest <id>`), oder den Anmeldebildschirm,
solange ein Browser den Desktop hat (0.67.0,
[desktop.md](desktop.md#ein-ort-zugleich)); nach dem Gast bringt ein
Neustart von TamXOs TamXOs' eigenes Bild zurück.

## Die Grafikkarte: ein Modell und ein Video

Auf dem großen Lenovo startet der Satz GPU des Repositorys
`tamxos-apps` mit der Karte, ihrer Audio-Funktion und dem Modellserver
Ollama auf seiner Platte; sein Dienst reicht die Anfrage `http` an
Ollama auf Port 11434 weiter, und `vm stream` gibt die Antwort aus,
während sie fließt:

```
tamxos:/# vm start gpu 4096 pci 01:00.0 pci 01:00.1 shm 32
started 1 vm gpu
tamxos:/# vm stream 1 http GET 11434 /api/tags
200
{"models":[{"name":"qwen2.5:0.5b", …}]}
vm: stream ended, 2 frames
```

Die Programme Chat und Video dieses Repositorys nutzen einen Gast
genauso: Chat streamt die Antworten eines Modells in ein Fenster, und
Video fragt mit der Anfrage `video` des Diensts nach den Bildern einer
Quelle, die der Gast auf der Karte dekodiert und in einen Ring im
gemeinsamen Speicher schreibt, und nimmt sie in der Bildrate des Videos
heraus. Ein Bild in 1280x720 belegt 3,5 MiB, also braucht der Gast
`shm 8` für zwei davon und `shm 32` für neun. Ihre Seiten sagen, wie man
sie installiert.

## Wenn etwas nicht geht

- `vm: no vt-x with ept and unrestricted guests` oder `vm: no core for
  guests`: siehe „Was die Maschine braucht“; `virt` sagt, was fehlt.
- `vm: no kernel at /vm/<name>/kernel`: Der Satz ist nicht hochgeladen
  oder liegt unter einem anderen Namen; `ls /vm`.
- `vm: no such device`, `vm: device <bdf> in use by tamxos`, `vm: no
  iommu for the device`, `vm: device <bdf> has no msi`: siehe `pci` und
  `iommu`; nur ein freies Gerät mit MSI (oder ohne Interrupt-Pin) unter
  einer Einheit der IOMMU geht über.
- `vm: timeout` bei `vm ask`: Der Dienst ist mit einem Stream
  beschäftigt (einem Video, einer Antwort des Chats), oder der Befehl
  brauchte länger als 2 s; für lange Befehle `vm send` und `vm output`.
- Der Monitor ist dunkel, nachdem ein Gast die Grafikkarte nahm: Der
  Dienst des Gasts läuft noch nicht, oder das Image des Satzes ist von
  vor 0.66.0 (`screen` sagt `waiting for guest <id>'s daemon` oder `not
  shown by guest`); nach dem Gast bringt ein Neustart das Bild zurück.
- Ein Gast antwortet nicht mehr, obwohl `vm` ihn als `running` zeigt:
  Seit 0.68.1 weckt TamXOs einen Gast, der eine Sekunde lang keinen
  Exit hatte; `vm` zeigt dann ` woken <n>` und das Boot-Protokoll
  (`bootlog`) eine Zeile `vm: guest <id> made no exit for 1 s on
  cpu<n>, woken` mit dem Timerzustand des Kerns dahinter; diese Zeilen
  bitte aufheben. `vm stop <id>` und ein neues `vm start` beenden so
  einen Gast von Hand.
- `log <id>` eines Gasts nennt, was der Hypervisor noch nicht kennt
  (`vm: unknown msr …`), `vm output` die Meldungen des Gasts selbst; ein
  Gast, der als `fault` endet, sagt in seinem Protokoll, warum.
