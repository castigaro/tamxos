*Deutsche Fassung von [docs/guide/disk.md](../../guide/disk.md); das englische Original ist maßgeblich.*

# Die Platte: Verschlüsselung und Journal

TamXOs hält seine Dateien in TamFS 3 ([files.md](files.md)) auf der eigenen
Platte. Die Platte kann unverschlüsselt oder verschlüsselt sein, und ein
Journal hält das Dateisystem heil, wenn der Strom ausfällt oder der
Container abgeschossen wird. Diese Seite erklärt, wann die Platte
verschlüsselt wird, wie sie beim Start entsperrt wird, die Befehle `disk`,
`disk check`, `encrypt` und `diskpass` und was Verschlüsselung und Journal
schützen, seit M19 die Partitionen und die EFI-Systempartition und seit
M20 die SATA- und NVMe-Platten, `disks` und `install-disk`. Das Format
auf der Platte steht in [tamfs.md](../kernel/tamfs.md); die
Entwurfsentscheidungen sind ADR 0026, für die Partitionen ADR 0029 und
für die Plattengeräte ADR 0030.

## Unverschlüsselt oder verschlüsselt

Eine verschlüsselte Platte versiegelt jeden Block des Dateisystems mit
ChaCha20-Poly1305 unter einem zufälligen Hauptschlüssel. Der
Hauptschlüssel liegt auf der Platte, verpackt mit einem Schlüssel, den
PBKDF2-HMAC-SHA256 in 160000 Iterationen aus der Passphrase ableitet, etwa
eine Sekunde auf dem Heimserver. Ohne die Passphrase zeigt die Platte weder
Dateien noch Namen, und ein Block, der hinter dem Rücken von TamXOs
geändert wurde, fällt beim Lesen auf.

Die Wahl fällt, wenn TamXOs auf eine leere Platte trifft, wie sie ein neuer
Container oder ein neuer PC hat:

| Lage beim ersten Start | Ergebnis |
| --- | --- |
| `TAMXOS_DISK_PASSPHRASE` steht in der `.env` | die Platte wird damit verschlüsselt: `disk: encrypted volume created from fw_cfg` |
| ein Stick (M52b), live oder beständig | die Platte bleibt unverschlüsselt; `encrypt` verschlüsselt einen beständigen Stick später |
| der erste Start eines Systems, das von einem Stick installiert wurde | wie sein Eigentümer bei der Installation gewählt hat: Verschlüsselung fragt am Bildschirm nach der neuen Passphrase, ohne die Frage `[y/N]`; sonst unverschlüsselt |
| keine Passphrase, ein Bildschirm und eine Tastatur, keine `.env` vom Container (ein anderer echter PC) | der Bildschirm fragt `Encrypt the disk? [y/N]` |
| alles andere, etwa ein Container ohne die Passphrase | die Platte bleibt unverschlüsselt |

Eine unverschlüsselte Platte lässt sich später mit [`encrypt`](#encrypt)
verschlüsseln. Eine verschlüsselte Platte lässt sich nicht zurück in eine
unverschlüsselte verwandeln.

## Die Passphrase in der `.env`

Im Container kann die Passphrase aus `TAMXOS_DISK_PASSPHRASE` in der `.env`
kommen ([users.md](users.md#die-env-werte)). Sie ist optional.

- Sie hat 8 bis 128 druckbare ASCII-Zeichen, die, die die Boot-Abfrage
  tippen kann. Leerzeichen um sie herum fallen weg, und passende
  Anführungszeichen um sie herum werden entfernt. Alles andere wird als
  `keys: TAMXOS_DISK_PASSPHRASE is malformed and ignored` gemeldet.
- Der Kernel liest sie beim Start über fw_cfg, benutzt sie einmal und
  löscht sie. Sie erreicht die Platte nie.
- Auf einer unverschlüsselten Platte bewirkt sie nichts, bis man `encrypt`
  ausführt.
- Nach `diskpass` braucht auch die `.env` die neue Passphrase.
  `scripts/deploy.ps1` kopiert die `.env` auf den Server.
- `scripts/init-env.ps1 -DiskPassphrase <text>` schreibt sie; von sich aus
  denkt sich das Skript nie eine aus.

## Entsperren beim Start

Eine verschlüsselte Platte wird entsperrt, bevor das Dateisystem eingehängt
wird, in dieser Reihenfolge:

1. Mit `TAMXOS_DISK_PASSPHRASE`: `disk: unlocked from fw_cfg`. Eine falsche
   ergibt `disk: TAMXOS_DISK_PASSPHRASE rejected`, und TamXOs geht weiter
   zur Abfrage.
2. Ohne sie, aber mit einem Schlüssel für `tam` in der `.env`
   (`TAMXOS_AUTHORIZED_KEY`, also in einem Container), bleibt die Platte
   gesperrt, und der Start geht weiter, um sie über SSH zu entsperren (M43):
   `disk: locked, unlock it over SSH with unlock` (siehe [Über SSH
   entsperren](#über-ssh-entsperren)).
3. Mit einem Bildschirm und einer PS/2- oder USB-Tastatur die Abfrage auf
   dem lokalen Bildschirm: `disk: waiting for the passphrase on the local keyboard`,
   dann `disk: unlocked from the keyboard` oder `disk: left locked`.
4. Sonst bleibt die Platte gesperrt: `disk: locked, no passphrase`.

Eine gesperrte Platte wird beim Start nicht eingehängt. TamXOs meldet dann
`kernel: file system locked` und läuft ohne Dateisystem, mit `tam` als
einzigem Nutzer, bis eine Shell sie entsperrt.

Der Start wartet an der Abfrage, solange niemand antwortet. Im Container
erscheint die Abfrage auf dem Bildschirm von QEMU, den nur der Server
erreicht ([desktop.md](desktop.md#der-lokale-bildschirm)); dort also die
richtige Passphrase in der `.env` halten oder sie weglassen und über SSH
entsperren.

## Über SSH entsperren

Ein Container, dessen `.env` tams Schlüssel, aber keine
`TAMXOS_DISK_PASSPHRASE` enthält, startet mit gesperrter Platte und hört auf
SSH, sodass die Passphrase nie auf dem Server liegen muss:

```
$ ssh -p 2223 tam@<homeserver>
TamXOs shell. Type help.
The disk is locked: unlock asks for its passphrase, poweroff turns the machine off.
tamxos:/# ls
the disk is locked: only unlock and poweroff work until it is unlocked
tamxos:/# unlock
disk passphrase:
unlocking the disk ...
unlock: the disk is unlocked; the boot goes on
```

- Solange die Platte gesperrt ist, kennt jede Shell, über SSH oder an der
  Konsole, nur `unlock`, `poweroff`, `help` und `version`; `tam` meldet
  sich mit seinem Schlüssel oder seinem Passwort aus der `.env` an.
- `unlock` liest die Passphrase ohne Echo. Eine falsche ergibt `unlock:
  wrong passphrase`, und die Platte bleibt gesperrt; einfach noch einmal.
- Nach dem Entsperren geht der Start weiter wie von der Abfrage aus: Das
  Dateisystem wird eingehängt, Nutzer, Schlüssel, Tastaturbelegung,
  Zeitzone, Mounts und `/etc/access` werden gelesen (`disk: unlocked over a
  shell` und `kernel: boot finished after the unlock` im Boot-Log). Melden
  Sie sich neu an, um Ihr Home zu sehen.
- `ssh -p 2223 tam@<homeserver> unlock` mit der Passphrase auf seiner
  Eingabe geht ebenso, für ein Skript.
- Ein PC ohne `.env` behält die Abfrage auf seinem eigenen Bildschirm; er
  hat vor dem Öffnen der Platte keinen Schlüssel für SSH.

## Die Boot-Abfrage

Die Abfrage ist ein schlichter Bildschirm, bevor der Desktop startet:

```
TamXOs - disk passphrase:
Enter unlocks, Esc boots without the disk
```

- Nichts von dem, was man tippt, wird gezeigt, nicht einmal Sterne.
- Rücktaste löscht das letzte Zeichen, Strg-U die ganze Zeile.
- Die Tastatur folgt der deutschen Belegung (der Voreinstellung seit
  0.29.1), was immer `keymap` sagt, denn `/etc/keymap` liegt auf der
  gesperrten Platte. Die Passphrase so tippen, wie es eine deutsche
  Tastatur täte; auf einer US-Tastatur sind zum Beispiel `y` und `z`
  vertauscht.
- Nach einer falschen Passphrase sagt der Hinweis `wrong passphrase, 2
  tries left`, dann `1 try left`. Nach der dritten oder auf Esc bleibt die
  Platte gesperrt.

Auf einem echten PC mit leerer Platte, der weder ein Stick ist noch von
einem installiert wurde, fragt der Start zuerst:

```
Encrypt the disk? [y/N]
y encrypts the new disk, any other key keeps it plain
```

Auf `y` fragt er nach der neuen Passphrase (`New disk passphrase:`, 8 bis
128 Zeichen) und ein zweites Mal (`Repeat the disk passphrase:`); Esc lässt
die Platte unverschlüsselt. Die Konsole meldet dann `disk: encrypted
volume created from the keyboard` oder `disk: left plain`. Ein System,
das von einem Stick mit gewählter Verschlüsselung installiert wurde,
überspringt die Frage und fragt gleich nach der Passphrase.

## Die Befehle

Alle vier sind für Admins; andere bekommen `<command>: permission denied:
for admins only`. [shell.md](shell.md#die-platte) nennt jede Antwort.

### disk

Zeigt die Root-Platte, das Volume, das Dateisystem, das Journal und die
Partitionen.

```
tamxos:/# disk
disk: root vd0 (virtio, 204833 sectors)
volume: encrypted, ChaCha20-Poly1305, PBKDF2-HMAC-SHA256 with 160000 iterations
volume: 15122 blocks, tag table 237 blocks
file system: TamFS 3, 14512 of 15120 blocks free, 756 kept for admins
journal: 256 blocks, 0 transactions replayed at mount
partitions: gpt, disk 204833 sectors
  1 BIOS boot  34-8191
  2 TamFS      8192-131071
  3 EFI system 131072-204799
```

Eine unverschlüsselte Platte zeigt `volume: plain` statt der beiden
`volume`-Zeilen. Eine Platte ohne Partitionstabelle zeigt `partitions: none
(legacy layout)`, und eine migrierte Platte, die noch nicht gewachsen
ist, fügt `partitions: pending, the disk must grow to <n> sectors for the
ESP` an (siehe [Partitionen](#partitionen-und-die-efi-systempartition)).

### disk check

Vergleicht die Bitmap der belegten Blöcke mit den Dateien und durchläuft
jedes Verzeichnis. Eine saubere Platte endet mit `disk check: clean`. Der
Befehl meldet nur; er repariert nichts.

```
tamxos:/# disk check
disk check: 132 files, 11 directories, 846 of 15120 blocks used
disk check: 0 blocks used but unreferenced, 0 referenced but free, 0 referenced twice, 0 broken directory entries, 0 broken inodes
disk check: clean
```

### encrypt

Verschlüsselt eine unverschlüsselte Platte an Ort und Stelle, samt den
Dateien darauf. Er fragt zweimal ohne Echo nach einer neuen Passphrase, wie
`passwd`, wandelt dann die Platte Block für Block um und gibt bei jedem
Zehntel eine Zeile aus.

```
tamxos:/# encrypt
new disk passphrase:
retype new disk passphrase:
encrypt: converting 15122 blocks in place
encrypt: 10 %
…
encrypt: 100 %
encrypt: done; the next boot needs the passphrase, typed at the boot prompt or TAMXOS_DISK_PASSPHRASE in the .env
```

- Die Tag-Tabelle und der Header brauchen die letzten Blöcke des
  Dateisystems, 238 auf der Platte des Containers, und das Dateisystem
  gibt sie ab. Liegt dort eine Datei, lehnt `encrypt` mit `encrypt: file
  system uses the blocks the tag table needs` ab.
- Über SSH bedient die Maschine weiter, während die Umwandlung läuft; die
  Sitzung, die sie ausführt, ignoriert Eingaben bis zum Ende. Im
  Desktop-Terminal tut TamXOs bis zum Ende nichts anderes.
- Eine Umwandlung, die anhält – ein Absturz, ein Neustart, ein
  Gerätefehler –, geht mit dem nächsten `encrypt` weiter, das dann keine
  Passphrase braucht; bis dahin zeigt `disk` `volume: converting, N %
  encrypted; encrypt resumes it`.
- Vor dem nächsten Start die Passphrase in die `.env` des Containers
  eintragen oder bereit sein, sie an der Boot-Abfrage zu tippen.

### diskpass

Ändert die Passphrase. Er fragt nach der alten und zweimal nach der neuen,
alles ohne Echo, und verpackt den Hauptschlüssel neu; kein Datenblock wird
berührt, und es dauert etwa zwei Sekunden.

```
tamxos:/# diskpass
old disk passphrase:
new disk passphrase:
retype new disk passphrase:
diskpass: passphrase changed; a TAMXOS_DISK_PASSPHRASE in the .env needs the new one too
```

Eine falsche alte Passphrase ändert nichts: `diskpass: wrong passphrase,
nothing changed`.

## Was die Verschlüsselung schützt

Geschützt:
- die Inhalte und Namen jeder Datei und jedes Verzeichnisses, die freien
  Blöcke und das Journal, gegen jeden, der die Platte oder eine Kopie des
  Volumes ohne die Passphrase liest;
- jeder Block gegen Änderungen hinter dem Rücken von TamXOs und gegen das
  Verschieben an eine andere Stelle. Ein solcher Block erscheint als `fs:
  block N failed authentication` auf der Konsole und als `input/output
  error` in der Shell, nie als Datenmüll.

Nicht geschützt:
- alles, während TamXOs läuft: Der Schlüssel liegt im Speicher, und jeder
  Nutzer sieht die Dateien, die die Rechte erlauben;
- ein Zurückspielen: Wer die Platte beschreiben kann, kann eine ältere
  Fassung eines Blocks zusammen mit ihrem alten Tag-Eintrag zurücklegen
  oder eine ganze ältere Kopie der Platte, und TamXOs bemerkt es nicht;
- der Kernel im Boot-Bereich, der weder verschlüsselt noch geprüft wird;
- die Größe der Platte und welche Blöcke wie oft geschrieben wurden;
- die Passphrase in der `.env` des Containers: Sie liegt auf demselben
  Server wie die Platte und schützt daher nur ein Volume, das ohne sie
  weggetragen wird;
- Kopien von vor `encrypt`: Die unverschlüsselten Daten können in
  Sicherungen des Volumes oder auf einer SSD überleben;
- das Netz: Der Desktop überquert es nur über HTTPS verschlüsselt, nicht
  über einfaches HTTP und nicht im nativen Viewer
  ([login.md](login.md#https)).

## Das Journal bei Stromausfall

TamFS 3 schreibt jede Änderung zuerst als einen Eintrag in ein Journal aus
256 Blöcken (auf der Platte des Containers), dann an ihren Platz. Der
Start nach einem Absturz findet einen Eintrag, der seinen Platz nicht
erreicht hat, und schreibt ihn erneut; die Konsole meldet `fs: journal
replayed 1 transaction`, und `disk` zählt es.

- Ein Befehl, der Dateien ändert – `write`, `rm`, `mv`, `mkdir`, `rmdir`,
  `chmod`, `chown` –, ist nach einem Absturz ganz da oder gar nicht.
- Ein großes Schreiben wird in Schritten festgeschrieben. Ein Absturz
  behält den Teil, der davor geschrieben wurde; ein unterbrochenes
  Hochladen hinterlässt den Teil der Datei, der angekommen ist.
- Das Überschreiben vorhandener Inhalte ist nicht atomar: Nach einem
  Absturz kann eine Datei teils alten, teils neuen Inhalt haben. Ihre
  Größe und ihre Blöcke bleiben konsistent.
- `disk check` bestätigt danach, dass das Dateisystem konsistent ist.

Eine TamFS-2-Platte wird beim ersten Start mit M17 auf TamFS 3 umgewandelt:
`fs: upgraded TamFS 2 to 3 (journal of 256 blocks)`. Ohne einen freien
Lauf von Blöcken für das Journal bleibt sie TamFS 2 ohne eines, und `disk`
sagt `journal: none, no space for one`.

## Der Anteil der Admins

TamFS hält 5 % seines Datenbereichs, höchstens 1 GiB, für Admins und das
System frei (M56c). Ein normaler Benutzer, der die Platte füllt, bekommt
`no space left`, solange dieser Anteil noch frei ist; so schreibt das
System weiter seine Logs und `/etc`, und ein Admin kann sich anmelden und
aufräumen. `df` und `disk` nennen den Anteil als `kept for admins`; auf
der Platte des Containers mit 15120 Blöcken sind es 756 Blöcke, ab einer
Platte von 20 GiB 1 GiB.

```
tamxos:/# df
14873 of 15358 blocks free, 485 used, 767 kept for admins
```

Ein am Anteil abgelehntes Schreiben nimmt keinen seiner Blöcke; eine
Datei, die es angelegt hat, bleibt leer zurück. Programme, die `space`
fragen, bekommen die Blöcke, die sie nehmen dürfen, und `tamfs` lässt den
Anteil aus den freien Blöcken heraus, die ein FUSE-Mount Benutzern nennt
([host-tool.md](host-tool.md)).

## Partitionen und die EFI-Systempartition

Seit M19 hat die Platte eine GPT-Partitionstabelle, sodass dieselbe
Platte über ein BIOS und über UEFI bootet:

| Partition | Sektoren | Inhalt |
| --- | --- | --- |
| BIOS boot | 34–8191 | Stage 2 und der Kernel für den BIOS-Weg |
| TamFS | ab 8192 | das Dateisystem, unverschlüsselt oder verschlüsselt |
| EFI system (ESP) | 36 MiB am Ende | FAT32 mit `EFI/BOOT/BOOTX64.EFI`, dem UEFI-Loader |

Sektor 0 behält Stage 1 neben dem schützenden Partitionseintrag, und die
Tabelle selbst liegt in den Sektoren 1–33 und, als Backup, in den
letzten 33 Sektoren.

- **Eine neue Platte** bekommt beim ersten Start das ganze Layout: Das
  Startprotokoll zeigt `gpt: written`, dann `esp: formatted` und `esp:
  mounted, <n> KiB free`. Eine neue Platte im Container hat 256 MiB.
- **Eine Platte von vor M19** wird an Ort und Stelle migriert. Ihr
  Dateisystem oder verschlüsseltes Volume bleibt genau dort, wo es liegt;
  TamXOs schreibt eine Partitionstabelle, die die ESP hinter das Ende der
  Platte legt, und meldet `gpt: written; the disk must grow to <n>
  sectors for the ESP`. Beim nächsten Start vergrößert der Container die
  Plattendatei (`run-qemu: disk grown to <n> bytes for the GPT`), und der
  Boot danach schreibt die Backup-Tabelle (`gpt: backup written, esp
  ready`) und formatiert die ESP. Bis dahin zeigt `disk` die Partitionen
  als schwebend. Eine echte Platte kann nicht wachsen; dort bleibt die
  migrierte Platte ohne ESP und bootet nur über das BIOS.
- TamXOs schreibt eine Partitionstabelle nur auf eine Platte, deren
  Sektor 0 seinen eigenen Boot-Code von M19 oder später enthält. Eine
  fremde Platte bleibt unberührt (`gpt: no TamXOs boot sector, disk left
  alone`).
- **Die ESP** erscheint in der Shell als `/boot` (siehe
  [shell.md](shell.md#die-efi-systempartition-boot)). Alle dürfen sie
  lesen, nur Admins sie ändern. `install` kopiert den UEFI-Loader
  dorthin. Die ESP wird nie verschlüsselt, weil die Firmware den Loader
  lesen muss; nichts Geheimes darauf ablegen.
- **Firmware.** Im Container wählt `TAMXOS_FIRMWARE` zwischen `bios`
  (SeaBIOS, die Vorgabe) und `uefi` (OVMF). Das Startprotokoll beginnt
  mit `run-qemu: firmware bios` oder `run-qemu: firmware uefi, loader
  from the disk`, und der Kernel meldet `kernel: firmware bios` oder
  `kernel: firmware uefi`.

## Plattengeräte und install-disk

Seit M20 bedient TamXOs drei Arten von Platten: die virtio-Platte des
Containers, SATA-Platten hinter einem AHCI-Controller und NVMe-Laufwerke.
Der Entwurf steht in [m20-design.md](../kernel/m20-design.md), die
Entscheidungen in ADR 0030.

### Die Geräte

Jede Platte bekommt einen Namen nach ihrer Art, gezählt ab 0:

| Name | Art | Hardware |
| --- | --- | --- |
| `vd0` | `virtio` | die Platte des Containers |
| `nvme0`, `nvme1` … | `nvme` | NVMe-Namespaces |
| `sd0`, `sd1` … | `ahci` | SATA-Platten |

Das Startprotokoll zeigt, was die Treiber gefunden haben: `ahci: port 0
disk QEMU HARDDISK, 524288 sectors` oder `ahci: none`, `nvme: nvme0
namespace 1 QEMU NVMe Ctrl, 524288 sectors` oder `nvme: none`. Eine
Platte wird nur mit 512-Byte-Sektoren benutzt; eine mit 4096-Byte-Sektoren
wird im Protokoll genannt (`… sector size 4096, not offered`, `nvme:
namespace N has 4096-byte sectors, not offered`) und weggelassen. Die
Treiber warten auf jeden Befehl und geben nach 5 s auf.

### disks

Jeder Nutzer kann die Geräte auflisten, eine Zeile je Gerät: Name, Art,
Größe in Sektoren und MiB, Modell (`-` für die virtio-Platte) und
Zustand.

```
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl blank
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK blank
```

| Zustand | Bedeutung |
| --- | --- |
| `root` | die Platte, von der TamXOs läuft |
| `tamxos` | eine andere Platte, die TamXOs enthält |
| `gpt` | eine fremde GPT, etwa die eines anderen Systems |
| `mbr` | eine fremde MBR-Partitionstabelle |
| `blank` | das erste und das letzte MiB sind ganz null |
| `unknown` | alles andere, oder eine Platte, die sich nicht lesen lässt |

Ohne jede Platte lautet die Antwort `disks: none`.

### Die Root-Platte

Beim Start wählt TamXOs die Root-Platte, auf der seine Dateien, die
Verschlüsselung und die ESP liegen: die Platte, von der die Firmware
gebootet hat, wenn sie TamXOs enthält (eine GPT mit einer
TamFS-Partition oder den eigenen Bootsektor von TamXOs). Stage 2 nennt
dem Kernel die GPT-Platten-GUID des BIOS-Bootlaufwerks, der UEFI-Loader
die GUID der Partition, von der er geladen wurde. Ohne diesen Hinweis
nimmt es die erste Platte in der Reihenfolge der Tabelle oben, die
TamXOs enthält, und enthält keine es, `vd0`. Das Startprotokoll sagt
`kernel: root disk sd0 (ahci, 524288 sectors, boot disk)` (ohne `, boot
disk`, wenn die Reihenfolge der Tabelle entschieden hat) oder `kernel: no
root disk`, und dann hält TamXOs seine Dateien bis zum Ausschalten auf
einer RAM-Platte von einem Achtel des Speichers, höchstens 256 MiB
(`kernel: files on a RAM disk of N MiB, gone at power off`, seit M89b;
vorher lief es ohne Dateisystem). Da kein Passwort gespeichert werden
könnte, öffnet die Konsole die Sitzung ohne eines (seit 0.33.1), und jede Shell beginnt mit `No disk was found, so
nothing is kept: disks, usb, pci and bootlog show why.` Nennt der Hinweis
keine TamXOs-Platte, folgt `kernel: the boot disk is not among the
TamXOs disks`. `disk` nennt die Root in seiner ersten Zeile.

Eine leere SATA- oder NVMe-Platte wird nie zur Root und nie von selbst
eingerichtet: Nur die virtio-Platte des Containers wird aus dem leeren
Zustand formatiert. Kein Treiber schreibt von sich aus auf eine Platte.

### install-disk \<dev\> [erase]

Kopiert das laufende TamXOs auf eine andere Platte, sodass die Maschine
von ihr booten kann: den Boot-Bereich, die TamFS-Partition und die ESP
mit dem Loader. Nur für Admins.

```
tamxos:/# install-disk sd0
install-disk: copying 100 MiB to sd0
install-disk: 10 %
…
install-disk: 100 %
install-disk: sd0 holds TamXOs; it boots from the BIOS and from UEFI
```

Die Sicherheitsregeln:
- Das Ziel muss in `disks` `blank` sein. Jede andere Platte wird
  abgelehnt, außer man fügt `erase` an, das sie vollständig
  überschreibt; `erase` zerstört jedes System, das darauf war.
- Die Root-Platte selbst wird immer abgelehnt, mit oder ohne `erase`.
- Die Root braucht eine vollständige GPT mit ESP (nicht schwebend).
- Das Ziel muss die Partitionen der Root und die Backup-Tabelle dahinter
  fassen.
- Ein abgelehnter Befehl schreibt nichts.

Was die Kopie tut:
- Sie schreibt Nullen über das erste und das letzte MiB des Ziels,
  kopiert die Sektoren der Root bis zum Ende der ESP und schreibt dann
  eine neue Partitionstabelle mit neuen GUIDs und einer neuen
  Plattensignatur für die Größe des Ziels.
- Eine verschlüsselte Platte wird kopiert, wie sie ist: Die Kopie
  braucht dieselbe Passphrase.
- Von einem installierten System trägt die Kopie die Nutzer, den
  SSH-Host-Schlüssel und den TLS-Schlüssel mit; für ihre Clients ist sie
  dieselbe Maschine.
- Von einem Stick (M52b) lässt die Kopie die TamFS-Partition des Sticks
  aus: Das Ziel bekommt ein leeres TamFS, das die Platte füllt (0.53.0;
  die ESP wandert ans Ende der Platte, und die Kopie meldet
  `install-disk: the new TamFS partition has <N> MiB`), mit dem
  Einrichtungsblock seines Eigentümers, benannt mit `install-user` oder
  vor der Kopie abgefragt
  ([shell.md](shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)),
  und keinen Stick-Modus. Sein erster Start legt den Eigentümer als Admin
  an und macht seinen eigenen SSH-Host-Schlüssel und sein TLS-Zertifikat.
- Die Kopie eines laufenden Systems behält die Größen der Partitionen,
  da sein TamFS so kopiert wird, wie es ist; der Rest einer größeren
  Platte bleibt ungenutzt.
- Die Kopie läuft in Schritten von 1 MiB. Über SSH arbeiten andere
  Sitzungen weiter, antworten aber auf jeden Befehl mit `busy`, bis sie
  endet, und Schreibzugriffe auf die Root scheitern solange mit einem
  Ein-/Ausgabefehler, damit die Kopie stimmig bleibt. Ein laufendes
  `encrypt` hält an und geht mit dem nächsten `encrypt` weiter.
- Schließt sich die Sitzung, die sie gestartet hat, beendet die Maschine
  die Kopie von selbst und meldet `install-disk: finished without its
  shell; the disk holds TamXOs`.
- Ein Gerätefehler hält sie an: `install-disk: device error, stopped;
  the target is not usable until install-disk runs again`.

| Antwort | Grund |
| --- | --- |
| `usage: install-disk <dev> [erase]` | kein Gerät, oder ein zweites Wort außer `erase` |
| `install-disk: sdX: no such device` | `disks` führt es nicht |
| `install-disk: vd0 is the root disk` | das Ziel ist die Root |
| `install-disk: sd0 is not blank; add erase to overwrite it` | auf dem Ziel liegt etwas |
| `install-disk: sd0 is too small; it needs N sectors` | das Ziel ist kleiner als die Partitionen der Root |
| `install-disk: the root disk has no complete GPT with an ESP` | die Root hat keine Partitionen, oder sie sind schwebend |
| `install-disk: a copy is running` | ein anderes `install-disk` ist noch nicht fertig |
| `install-disk: cannot sync the file systems` | TamFS oder die ESP ließen sich vorher nicht ausschreiben |
| `install-disk: permission denied: for admins only` | man ist kein Admin |

### Eine Beispielsitzung

Auf `tamxos-next`, dessen Container eine SATA- und eine NVMe-Testplatte
anhängt (`TAMXOS_TEST_DISKS=1`):

```
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl unknown
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK blank
tamxos:/# install-disk nvme0
install-disk: nvme0 is not blank; add erase to overwrite it
tamxos:/# install-disk nvme0 erase
install-disk: copying 100 MiB to nvme0
install-disk: 10 %
…
install-disk: 100 %
install-disk: nvme0 holds TamXOs; it boots from the BIOS and from UEFI
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl tamxos
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK blank
```

Um einmal von einer Testplatte zu booten, `sata` oder `nvme` in
`/data/boot-from` im Container schreiben und ihn neu starten: Dieser
Start bootet von dieser Platte, die virtio-Platte und die andere
Testplatte bleiben angehängt, und meldet `run-qemu: one-shot boot from
the nvme disk, the other disks stay attached`. Der Kernel meldet dann
`kernel: root disk nvme0 (nvme, 524288 sectors, boot disk)`, obwohl
`vd0` vorn steht.
Der Start danach bootet wieder von `vd0`. `scripts/disk-test.ps1
-Instance next` führt all das aus.

## Auslagerung

Seit M55 (ADR 0076) kann TamXOs Seiten wartender Programme in eine
Auslagerungsdatei, `/var/swap`, schieben, sodass Programme zusammen mehr
nehmen dürfen, als der RAM hält. Der Kernel legt die Datei beim Start nach
dem Dateisystem an: halb so groß wie der RAM, mindestens 512 MiB,
höchstens 8 GiB und nie mehr als ein Viertel des freien Platzes. Eine
Wechselplatte als Wurzel, ein Live-Stick und ein Volume unter 16 GiB
bekommen keine, es sei denn, [`swap on <MiB>`](shell.md#swap-on-miboff)
nennt eine Größe; `swap off` schaltet sie ab und gibt ihre Blöcke beim
nächsten Start zurück. Das Startprotokoll sagt, was gilt: `swap: on, 4096
MiB in /var/swap, 3 extents` oder `swap: none, the volume is below 16
GiB`.

- **Mit eigenem Schlüssel versiegelt.** Jede Seite wird mit
  ChaCha20-Poly1305 unter 32 Zufallsbytes versiegelt, die beim Start der
  Auslagerung gezogen werden, auch auf einer unverschlüsselten Platte;
  der Schlüssel verlässt den RAM nie. Nach einem Neustart oder
  Stromausfall hält die Datei nur Seiten eines Schlüssels, den es nicht
  mehr gibt, und eine auf der Platte veränderte Seite fällt auf, wenn sie
  zurückkommt; ihr Programm endet dann.
- **Neben dem Dateisystem.** Die Blöcke der Datei gehören TamFS wie die
  jeder Datei, aber die Seiten gehen direkt auf ihre Sektoren, unterhalb
  des Journals und des verschlüsselten Volumes. Solange die Auslagerung
  an ist, darf nichts die Datei schreiben, kürzen, umbenennen oder
  löschen, und [`encrypt`](#encrypt) lehnt ab: erst die Auslagerung
  abschalten und neu starten.
- **Was hinausgeht.** Nur Seiten des Speichers, den Programme erbeten
  haben, gehen hinaus, von Programmen, die warten, schlafen oder auf
  Eingaben warten; Kernel, Schlüssel, DMA-Puffer, Code und Stacks der
  Programme und die Pixel, die ein Fenster zeigt, bleiben im RAM.

## Nur leere Platten werden formatiert

TamXOs formatiert eine Platte nur, wenn der erste und der letzte Block
ihres Dateisystembereichs ganz null sind. Eine Platte, die sich nicht
einhängen lässt und nicht leer ist, bleibt unberührt: `kernel: file system
unknown` auf der Konsole, `no file system` in der Shell. Ihre Daten
bleiben, etwa für einen neueren Kernel oder eine Rettung. Dieselbe Regel
gilt für die ESP: Sie wird nur formatiert, wenn sie leer ist, und eine
ESP mit unbekanntem Dateisystem bleibt unberührt (`esp: unknown file
system, left alone`). Eine leere SATA- oder NVMe-Platte wird überhaupt
nie formatiert; nur `install-disk` schreibt auf sie
([oben](#plattengeräte-und-install-disk)).

**Warnung:** Ein Kernel von vor M17 kennt weder TamFS 3 noch das
verschlüsselte Volume, kann eine solche Platte nicht einhängen und
formatiert sie, und ein Kernel von vor M19 kennt keine Partitionstabelle,
und sein Image würde sie überschreiben. Nie einen älteren Kernel auf
einer Platte starten oder mit `install` installieren, die ein neuerer
umgewandelt, verschlüsselt oder partitioniert hat; `install` lehnt ein
Image des alten Layouts auf einer partitionierten Platte ab (`install
failed: the image has the old layout and the disk a GPT`).
