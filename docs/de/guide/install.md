# Von den Quellen auf den PC

Diese Seite ist das Nachschlagewerk dafür, TamXOs auf einen echten PC zu
bringen: was der PC braucht, wie das Image heruntergeladen oder gebaut
und auf einen USB-Stick geschrieben wird, wie man es ausprobiert, wie man es auf eine ganze
Platte oder neben ein anderes System installiert, wie man es
aktualisiert und wieder entfernt, und was hilft, wenn etwas schiefgeht.
Die [Einführung](../intro/README.md) geht denselben Weg Schritt für
Schritt; die verlinkten Seiten enthalten jede Einzelheit eines Befehls.

## Läuft es auf meinem PC?

TamXOs bringt seine eigenen Treiber mit, und davon gibt es wenige. Prüfe
zuerst die Tabellen; der Live-Stick sagt es dann sicher, ohne etwas am PC
zu ändern ([stick.md](stick.md)).

### Firmware

| Firmware | Geht | Hinweise |
| --- | --- | --- |
| UEFI | ja | Secure Boot muss aus sein: Der Loader von TamXOs ist nicht signiert |
| klassisches BIOS (oder UEFI mit CSM) | ja | ein BIOS, das nur einen aktiven MBR-Eintrag startet, braucht einen Stick mit `--active` |

### Hardware

| Teil | Unterstützt | Auf echter Hardware getestet |
| --- | --- | --- |
| Prozessor | x86-64 mit Long Mode und 4-stufigem Paging; beliebig viele Kerne, TamXOs nutzt alle (getestet bis 64 in QEMU) | Intel Kaby Lake mit 4 Kernen (Lenovo ThinkCentre M710t) |
| Speicher | 512 MiB oder mehr, auch oberhalb von 4 GiB | 16 GiB |
| Bildschirm | der Framebuffer, den die Firmware einrichtet (VBE oder GOP), bis 4096x2400, 32 Bit pro Pixel; kein Grafiktreiber | Onboard- und NVIDIA-Karten über den Framebuffer der Firmware |
| Platten | SATA über AHCI, NVMe, USB-Sticks mit 512-Byte-Blöcken | eine SATA-SSD, USB-Sticks |
| Netzwerkkarte | Intel 8254x, 82574L, 82579, I217/I218/I219 (e1000); Intel 82575/82576 bis I350, I210/I211, I225/I226 (igb); Realtek RTL8111/8168, RTL8125 (rtl) | Realtek RTL8168G; die Intel-Karten nur als Modelle von QEMU |
| Tastatur und Maus | PS/2, und USB über xHCI, auch hinter Hubs | USB-Tastaturen und -Mäuse |
| Bluetooth | ein USB-Adapter der Bluetooth-Klasse (HCI über USB), einer zur Zeit, beim Start oder später eingesteckt; Suchen, Koppeln und Gamecontroller wie am Pi ([pi.md](pi.md#bluetooth-geräte), [shell.md](shell.md#bt-onoffscanlistpair-addressconnectdisconnectforgethid-address)) | ein Stick mit CSR8510 A10 (0a12:0001) |
| Ton | Intel HD Audio mit jedem Lautsprecher-, Line-out- und Kopfhörer-Pin seines Codecs, wobei eine Kopfhörer- oder Line-Out-Buchse, die einen Stecker erkennt, den Lautsprecher stumm schaltet; USB-Soundkarten der Audio-Klasse ([shell.md](shell.md#snd)); der Browser-Desktop und der Viewer spielen ihn ebenfalls ([login.md](login.md)) | HD Audio des ThinkCentre (Realtek ALC662), lokal und über den Browser-Desktop; eine USB-Soundkarte am Pi 400 |
| nicht unterstützt | WLAN, eingebautes Bluetooth und Adapter, deren Chips erst die Firmware ihres Herstellers geladen brauchen (Intel, Realtek), Grafikbeschleunigung, Controller nur für USB 2 (EHCI), mehr als eine Netzwerkkarte zugleich | |

Ohne unterstützte Netzwerkkarte läuft TamXOs trotzdem, nur ohne SSH und
den Desktop im Browser. Das [Shell-Handbuch](shell.md#netzwerkkarten)
führt die Karten mit ihren Chips auf.

### Die Platte neben einem anderen System

| Lage | Was TamXOs tut | Getestet |
| --- | --- | --- |
| MBR-Platte, das andere System startet über das BIOS (Debian im Legacy-Modus) | verkleinert ext4, legt eine TamXOs-Partition mit eigenem Bootbereich an, GRUB lädt sie nach | auf dem Lenovo und im Container |
| GPT-Platte, das andere System startet über UEFI | verkleinert ext4, legt eine TamFS-Partition an, legt den Loader nach `\EFI\TamXOs` auf die ESP, fügt einen Boot-Eintrag der Firmware hinzu, GRUB lädt den Loader nach | nur im Container mit OVMF |
| das andere Dateisystem ist ext4 mit 4096-Byte-Blöcken und `metadata_csum` (jedes aktuelle Debian oder Ubuntu) | `shrink` kann Platz schaffen | ja |
| ext4 mit `bigalloc`, `inline_data`, Verschlüsselung, `meta_bg` und einigen weiteren ([shell.md](shell.md#ext4-info-partition)) | abgelehnt, nichts geschrieben | in Tests |
| btrfs, XFS, LVM, LUKS | abgelehnt; schaffe Platz mit den Werkzeugen des anderen Systems, dann füllt `install-part` die Lücke | – |
| Windows (NTFS) | `ntfs info` prüft das Volume und `shrink` schafft Platz, wie bei ext4 ([dualboot.md](dualboot.md#neben-windows)); Windows muss ganz heruntergefahren sein, nicht im Ruhezustand und nicht mit Schnellstart. Ein BitLocker-Volume wird abgelehnt: entschlüssele es oder verkleinere es in der Datenträgerverwaltung von Windows, dann füllt `install-part` die Lücke. Mit eingeschaltetem BitLocker kann eine Änderung der Boot-Einträge dazu führen, dass Windows beim nächsten Start nach dem Wiederherstellungsschlüssel fragt; halte ihn bereit | im Container mit ntfs-3g und gegen Windows' `chkdsk` auf einer VHD |
| eine leere Platte, oder eine, deren Inhalt du aufgibst | `install-disk` bringt TamXOs darauf | im Container, auf den SATA- und NVMe-Platten von QEMU |

## Der Weg in Befehlen

### Ohne Bauen: das fertige Stick-Image

Jedes Release auf GitHub führt `tamxos-pc-stick.zip`, einen Live-Stick
von 1 GiB ohne Schlüssel, Benutzer oder Passwort, und `SHA256SUMS` mit
seiner Prüfsumme (`Get-FileHash tamxos-pc-stick.zip` unter Windows,
`sha256sum` unter Linux). Ein Stick ab 2 GB fasst es; alles auf dem
Stick geht verloren:

- **balenaEtcher:** *Flash from file* mit dem ZIP, *Select target* mit
  dem Stick, *Flash!*.
- **Rufus:** das entpackte Image `tamxos-<Version>-pc-stick.img` wählen;
  Rufus schreibt es im DD-Modus.
- **dd** unter Linux, mit dem Gerät des Sticks (`lsblk`):
  `sudo dd if=tamxos-<Version>-pc-stick.img of=/dev/sdX bs=4M conv=fsync status=progress`.

Diese Werkzeuge kopieren das Image, wie es ist, also liegt seine
Sicherungskopie der Partitionstabelle hinter 1 GiB, nicht am Ende des
Sticks. TamXOs verschiebt sie beim ersten Start ans Ende (1.19.0). Bis
dahin bietet manche UEFI-Firmware den Stick nur als Legacy-Gerät an.
Dann ihn einmal so starten oder unter Linux `sudo sgdisk -e /dev/sdX`
ausführen. Das TamFS des Sticks bleibt bei etwa 1 GiB; eine Installation
legt die Zielplatte in ihrer vollen Größe an. Dann weiter mit Schritt 3.

### 1. Auf dem Entwicklerrechner bauen

Du brauchst git, Rust 1.98 oder neuer (`rustup`) und für die Skripte
PowerShell 7. Der Seed-Compiler nutzt nur die Standardbibliothek, also
lädt `cargo` nichts herunter.

```
git clone https://github.com/castigaro/tamxos
cd tamxos
cd seed
cargo build --release
cargo test
cd ..
seed\target\release\tamxlc.exe build tamxos.toml
seed\target\release\tamxlc.exe stick tamxos.toml
```

Rufe `tamxlc` im Wurzelverzeichnis des Repos auf: Es schreibt seine
Ausgabe unter `build\` relativ zum aktuellen Verzeichnis.

| Datei | Was sie ist |
| --- | --- |
| `build\tamxos.img` | das Boot-Image: Stage 1, Stage 2 und der Kernel, für `install` |
| `build\tamxos.efi` | der UEFI-Loader mit dem Kernel darin |
| `build\tamxos.map`, `build\tamxos.lst` | Adressen und Listing, zur Fehlersuche |
| `build\tamxos-stick.img` | der Stick: GPT, BIOS-Boot-Partition, eine leere TamFS-Partition, eine ESP mit dem Loader; keine Schlüssel, keine Nutzer, kein Passwort |

`stick` schreibt einen Live-Stick, dessen Sitzung nur im RAM lebt;
`--persistent` schreibt einen, der sie auf dem Stick behält
([stick.md](stick.md)). Es nimmt außerdem `--size <MiB>` (mindestens 43,
Vorgabe 1024) und `--active`.

### 2. Den Stick schreiben

Unter Windows, in einer PowerShell als Administrator:

```
pwsh -File scripts\write-stick.ps1
```

Das Skript listet die USB-Platten, fragt nach der Nummer des Sticks und
schreibt erst, wenn die Nummer ein zweites Mal eingegeben ist; `-List`
listet nur. Es lehnt Platten ab, die keine USB-Platten sind, die Platte,
von der Windows läuft, und Platten über 256 GiB, und verschiebt am Ende
die Sicherungskopie der Partitionstabelle in die letzten Sektoren des
Sticks. Der ganze Stick wird überschrieben.

Unter Linux, mit dem Gerät des Sticks statt `/dev/sdX` (prüfe es mit
`lsblk` – ein falscher Buchstabe überschreibt eine andere Platte):

```
sudo dd if=build/tamxos-stick.img of=/dev/sdX bs=4M conv=fsync status=progress
sudo sgdisk -e /dev/sdX
```

`sgdisk -e` verschiebt die Sicherungskopie der Partitionstabelle ans
Ende, wie es das Skript tut. Ohne das bietet eine UEFI-Firmware den Stick
womöglich nur als Legacy-Gerät an, bis TamXOs die Tabelle beim ersten
Start selbst verschoben hat.

### 3. Den Stick starten und ausprobieren

Secure Boot aus, Stick rein, das Boot-Menü der Firmware (oft F12, F11, F8
oder Esc) und den USB-Eintrag wählen, mit „UEFI“, wo es die Wahl gibt.
Die Sitzung öffnet sich von selbst als `tam` ohne Passwort, mit der
deutschen Tastaturbelegung (`keymap us` wechselt zu US;
[stick.md](stick.md#der-erste-start)); Enter öffnet ein Shell-Fenster.
Dann:

| Befehl | Zeigt |
| --- | --- |
| `disks` | die Platten mit Art, Größe, Modell und Zustand |
| `parts` | Partitionen, Dateisysteme und freie Lücken jeder Platte |
| `net` | die Netzwerkkarte, ihre Verbindung und die Adresse per DHCP |
| `usb` | die USB-Controller und -Geräte |
| `cat /boot/BOOTLOG.TXT` | das Boot-Protokoll dieses Starts |
| `stick` | die Art des Sticks und den RAM, den eine Live-Sitzung belegt |

Ohne Passwort bleibt jeder Fernzugang zu. Um sich von einem anderen
Rechner anzumelden, gib dem Admin des Sticks mit `stick persist` einen
Namen und ein Passwort, was den Stick auch beständig macht, und öffne
dann einen Zugang mit `access ssh on`: `ssh <nutzer>@<adresse>`, und der
Desktop unter `http://<adresse>/` oder `https://<adresse>/` nach `access
web on` ([login.md](login.md)). Solange TamXOs vom Stick läuft, ändert
sich nichts an den Platten des PCs.

### 4. Installieren

Das Symbol Install auf dem Desktop des Sticks erledigt diesen Schritt
für dich, Seite für Seite und ohne die Befehle unten (0.69.0,
[stick.md](stick.md#installieren-mit-dem-installer)); die Befehle
bleiben für einen BIOS-PC neben Linux und für alle, die jeden Schritt
von Hand gehen wollen.

Eine Installation vom Stick hat einen Eigentümer: den Admin des
installierten Systems, mit eigenem Namen und Passwort; `tam` wird nicht
mehr vergeben. Sobald die Installation schreiben würde, fragt sie:

```
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]: s
```

Der Name hat 1 bis 16 Bytes aus `a`–`z`, `0`–`9`, `_` und `-` und
beginnt mit einem Buchstaben. Die Antwort zum Fernzugang nimmt beliebige
von `s` (SSH), `w` (Web-Desktop) und `v` (Viewer) oder `none`; Enter
behält SSH. `install-user` benennt den Eigentümer vorab, für ein
einmaliges `ssh` oder ein Skript mit einem PBKDF2-Hash-String statt des
Passworts
([shell.md](shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)).

Die Installation schreibt einen Einrichtungsblock in den neuen
TamFS-Bereich: den Namen, den Hash des Passworts (nie das Passwort), die
Wahl und `/etc/keymap`, `/etc/timezone`, `/etc/hostname` und
`/etc/screen` der Sitzung. Der erste Start des installierten Systems
liest und löscht ihn, formatiert sein TamFS, legt `/etc/users` mit
diesem Namen als Admin (Nummer 1) an, schreibt diese Dateien und
`/etc/access`, macht seinen eigenen SSH-Host-Schlüssel und sein
TLS-Zertifikat und fragt nichts – außer, wenn Verschlüsselung gewählt
wurde, zweimal nach der neuen Platten-Passphrase, am Bildschirm des PCs.
Sein Boot-Protokoll sagt `kernel: setup block of the install found` und
`users: created /etc/users with <name> from the install`. Weder die
Nutzer und Dateien des Sticks noch seine Art erreichen das installierte
System.

**Auf eine ganze Platte.** `install-disk <platte> erase` kopiert den
Bootbereich und die ESP vom Stick auf die Platte und gibt ihr ein leeres
TamFS, das die Platte füllt (0.53.0): Die TamFS-Partition reicht vom
Bootbereich bis zur ESP, die ans Ende der Platte wandert, und die Kopie
meldet `install-disk: the new TamFS partition has <N> MiB`; die Platte
startet danach allein über BIOS und UEFI. Es zerstört alles auf dieser
Platte ([disk.md](disk.md#install-disk-dev-erase)).

**Neben ein anderes System.** Sichere zuerst die Daten des anderen
Systems. Dann, vom Stick:

1. `ext4 info <partition>` oder `ntfs info <partition>` – prüft das
   Dateisystem des anderen Systems und sagt, wie klein es werden kann.
2. `shrink <partition> <größe>` zeigt den Plan; dasselbe mit
   `<partition>` als letztem Wort verkleinert. Es führt ein Undo-Log auf
   dem Stick.
3. Das andere System einmal starten, um zu sehen, dass es in Ordnung
   ist, und sauber herunterfahren.
4. `install-part <platte> <größe>|rest` zeigt den Plan; dasselbe mit dem
   Namen der neuen Partition als letztem Wort fragt wie oben nach dem
   Eigentümer und schreibt.
5. Neben Linux den ausgegebenen `menuentry` im anderen System an
   `/etc/grub.d/40_custom` anhängen und `update-grub` ausführen. Neben
   Windows startet der Boot-Eintrag der Firmware, den `install-part`
   angelegt hat, TamXOs; auf einer Firmware, die nur „Windows Boot
   Manager“ startet, lässt eine `bcdedit`-Zeile in Windows diesen Eintrag
   den Loader von TamXOs starten ([dualboot.md](dualboot.md#neben-windows)).
   Auf einem UEFI-PC bietet der Loader das andere System in seinem
   Startmenü an (seit 0.34.0).
6. Damit TamXOs startet, ohne es jedes Mal in GRUBs Menü zu wählen, wird
   es GRUBs Voreinstellung ([dualboot.md](dualboot.md#7-tamxos-ohne-auswahl-starten)).

[dualboot.md](dualboot.md) beschreibt den ganzen Weg mit der Ausgabe
jedes Schritts, für eine MBR-Platte, für eine GPT-Platte und neben
Windows.

## TamXOs auf dem PC aktualisieren

TamXOs baut und installiert sich selbst. Kopiere die Quellen in das
Home-Verzeichnis des Admins, den die Installation benannt hat (unten
`<nutzer>`; sein Home ist `/`), baue, installiere und starte
neu:

```
scp -O tamxos.toml <nutzer>@<adresse>:tamxos.toml
scp -O -r boot kernel <nutzer>@<adresse>:
ssh <nutzer>@<adresse> "mkdir clients"
ssh <nutzer>@<adresse> "mkdir clients/web"
scp -O clients/web/index.html <nutzer>@<adresse>:clients/web/index.html
ssh <nutzer>@<adresse> "mkdir docs"
ssh <nutzer>@<adresse> "mkdir docs/guide"
scp -O docs/guide/shell.md <nutzer>@<adresse>:docs/guide/shell.md
ssh <nutzer>@<adresse> "build tamxos.toml"
ssh <nutzer>@<adresse> "install tamxos.img"
ssh <nutzer>@<adresse> "reboot"
```

Ein `mkdir` auf ein schon vorhandenes Verzeichnis meldet das nur.
`build` dauert ein paar Sekunden. `install` schreibt dorthin, wovon diese
Installation startet: in den Bootbereich einer ganzen Platte und ihre
ESP, in den Bootbereich einer TamXOs-Partition neben Linux, oder nur
`\EFI\TamXOs\TAMXOS.EFI` auf einer ESP, die TamXOs mit einem anderen
System teilt ([shell.md](shell.md#install-image--admins)). Ein Kernel,
der nicht startet, lässt den PC ohne TamXOs, bis der Stick oder das
andere System einen guten zurückbringt; probiere neue Kernel also zuerst
auf dem Stick oder im Container aus.

Ab 0.37.0 legt der erste Start nach einem Update eine Auslagerungsdatei
von halber RAM-Größe an, wenn die TamXOs-Partition mindestens 16 GiB
hält, höchstens ein Viertel des freien Platzes
([disk.md](disk.md#auslagerung)); `swap off` nimmt sie wieder weg,
`swap on 1024` setzt eine Größe.

## TamXOs wieder entfernen

**Von einer ganzen Platte:** Die Platte enthält nichts anderes; gib sie
dem Installer des anderen Systems oder lösche sie dort.

**Neben Debian auf einer MBR-Platte**, in Debian als root:

1. Den TamXOs-Block aus `/etc/grub.d/40_custom` entfernen und
   `update-grub` ausführen.
2. Die TamXOs-Partition (Typ `7f`, meist Nummer 3) mit `fdisk /dev/sda`
   löschen.
3. Wenn Debian den Platz zurückbekommen soll: seine Partition mit
   `parted` oder `growpart` in die Lücke vergrößern, dann `resize2fs`.
   Das geht, wenn die Lücke direkt dahinter liegt.

**Neben einem System auf einer GPT-Platte**, als root in diesem System:

1. Den GRUB-Eintrag entfernen und `update-grub` ausführen.
2. `efibootmgr` listet die Einträge der Firmware; `efibootmgr -b
   <nummer> -B` löscht den mit dem Namen „TamXOs“.
3. Das Verzeichnis `EFI/TamXOs` auf der ESP löschen (meist
   `/boot/efi/EFI/TamXOs`).
4. Die TamFS-Partition mit `gdisk` oder `fdisk` löschen.

## Wenn etwas schiefgeht

| Was du siehst | Was hilft |
| --- | --- |
| das Boot-Menü listet den Stick nicht | Secure Boot aus; Boot-Modus UEFI oder Auto; auf einem reinen Legacy-BIOS ein Stick mit `--active` |
| ein `J` oben links, dann nichts | das BIOS hat Stage 1 gestartet; die Zeilen darunter (`stage2: …`) sagen, wo es stehen blieb |
| der Start bleibt nach einigen Protokollzeilen stehen | die letzten Zeilen auf dem Bildschirm, oder `BOOTLOG.TXT` auf der FAT32-Partition des Sticks, an einem anderen Rechner gelesen |
| `net` zeigt `fixed 10.0.2.15` | keine Antwort per DHCP: die Karte steht nicht in der Liste, das Kabel hat keine Verbindung, oder der Treiber der Karte ist gescheitert; die `net:`- und Kartenzeilen des Boot-Protokolls sagen, was davon |
| `ssh` meldet `Host key verification failed` | die Adresse gehörte vorher einem anderen System. Bei zwei Systemen auf einem PC gibst du TamXOs einen eigenen Namen für den Schlüssel: `ssh -o HostKeyAlias=tamxos <nutzer>@<adresse>`, oder einen `Host`-Block mit `HostKeyAlias` in `~/.ssh/config` |
| GRUBs Menü erscheint nicht | gleich nach dem Einschalten Shift halten (BIOS) oder Esc drücken (UEFI); in Debian `GRUB_TIMEOUT_STYLE=menu` und ein `GRUB_TIMEOUT` über 0 in `/etc/default/grub`, dann `update-grub` |
| GRUB hat keinen TamXOs-Eintrag | `grep TamXOs /boot/grub/grub.cfg` muss ihn zeigen; sonst wurde der Block in `/etc/grub.d/40_custom` nicht gespeichert oder `update-grub` lief nicht |
| der Bildschirm des anderen Systems wird beim Start schwarz | ein Grafiktreiber dieses Systems übernimmt die Konsole; für diesen Start `nomodeset` an seine Kernel-Zeile in GRUB anhängen (`e`) |
| ein Verkleinern hielt mittendrin an | der nächste Start des Sticks meldet es; `shrink undo <partition>` stellt das Dateisystem wieder her |
| `install-part: name the owner first: …` in einem einmaligen `ssh` | dort lässt sich kein Passwort abfragen; zuerst `install-user <name> <hash>`, oder die Installation in einer Sitzung tippen |
| das installierte System fragt beim ersten Start nach einer neuen Platten-Passphrase | bei der Installation wurde Verschlüsselung gewählt; tippe die Passphrase zweimal, Esc lässt die Platte unverschlüsselt |

Das Boot-Protokoll liegt in `/boot/BOOTLOG.TXT` auf dem Stick und auf
einer ganzen Platte, in `/var/log/BOOTLOG.TXT` auf einer TamXOs-Partition
neben Linux und in `/boot/EFI/TamXOs/BOOTLOG.TXT` auf einer ESP, die
TamXOs mit einem anderen System teilt.
