*Deutsche Fassung von [docs/guide/shell.md](../../guide/shell.md); das englische Original ist maßgeblich.*

# Die Shell

Jede SSH-Sitzung und das Terminal auf dem Desktop führen eine Shell aus. Sie
liest jeweils eine Zeile, führt sie mit den Rechten des angemeldeten Nutzers
aus und antwortet mit Textzeilen. Diese Seite listet jeden Befehl. Zähler,
Größen und Blocknummern in den Beispielen unterscheiden sich von Maschine zu
Maschine.

## Zeilen und Argumente

- Der Prompt nennt die Maschine ([hostname](#hostname-name--admins)) und das
  Arbeitsverzeichnis und endet mit `#` für einen
  Admin und `$` für alle anderen: `tamxos:/# ` ist ein Admin in der
  Wurzel, `tamxos:/mnt/linux# ` nach `cd /mnt/linux`, `tamxos:~$ ` ein
  Nutzer zu Hause und `tamxos:~/src$ ` darunter. Die Beispiele auf dieser
  Seite zeigen tam, dessen Home die Wurzel ist. Eine Zeile hat bis zu 256
  Bytes; weitere Bytes werden verworfen.
- Die Pfeiltasten links und rechts bewegen den Cursor in der Zeile, Pos1
  und Ende (oder Strg-A und Strg-E) gehen an ihren Anfang und ihr Ende;
  Tippen fügt am Cursor ein, Rücktaste löscht davor und Entf darunter.
  Strg-K schneidet die Zeile hinter dem Cursor ab, Strg-U die ganze
  Zeile. Druckbare ASCII- und UTF-8-Zeichen erreichen die Zeile (M41);
  Cursor, Rücktaste und Entf nehmen ein ganzes Zeichen, und ein Zeichen,
  das dem Zeichensatz fehlt, erscheint als `?`. Andere Tasten werden
  ignoriert.
- Die Pfeiltasten hoch und runter blättern durch die letzten 200
  Befehlszeilen; runter hinter die neueste bringt die Zeile zurück, die
  gerade getippt wurde. Der Verlauf gehört Ihnen und überdauert die
  Sitzung (M65): Jede Zeile geht beim Tippen in `.history` in Ihrem
  Home, eine neue Sitzung lädt die Datei, und `history` listet die
  Zeilen ([history](#history-clear)). Leere Zeilen, eine Zeile gleich
  der letzten und die Befehle von `ssh host "<Befehl>"` werden nicht
  behalten.
- Tab vervollständigt das Wort, das gerade getippt wird: das erste als
  Befehl, jedes spätere als Pfad, auf TamFS, unter `/boot` und unter
  `/mnt` (auf FAT ohne Groß- und Kleinschreibung, geschrieben, wie das
  Volume es zeigt). Ein Verzeichnis bekommt ein `/`, alles andere ein
  Leerzeichen. Passen mehrere Namen, ergänzt Tab, was sie gemeinsam
  haben, und ein zweites Tab listet sie.
- Doppelte Anführungszeichen halten einen Pfad mit Leerzeichen zusammen:
  `cd "/mnt/win/Users/testuser/Eigene Bilder"`. Die Anführungszeichen
  selbst fallen weg; Tab setzt einen Namen mit Leerzeichen von selbst in
  Anführungszeichen.
- Doppelte Anführungszeichen halten einen Pfad mit Leerzeichen zusammen:
  `cd "/mnt/win/Users/testuser/Eigene Bilder"`. Die Anführungszeichen
  selbst fallen weg; Tab setzt einen Namen mit Leerzeichen von selbst in
  Anführungszeichen.
- Das erste Wort ist der Befehl, der Rest der Zeile sein Argument, ohne die
  äußeren Leerzeichen. Befehle mit zwei Argumenten (`chmod`, `chown`, `mv`,
  `write`, `useradd`) trennen am ersten Leerzeichen.
- Pfade sind relativ zum Arbeitsverzeichnis oder absolut, wenn sie mit `/`
  beginnen. `~` und `~/…` beginnen im eigenen Home, `.` und `..` funktionieren
  wie üblich ([files.md](files.md#pfade)).
- Mit **Admins** gekennzeichnete Befehle antworten anderen Nutzern mit
  `<command>: permission denied: for admins only`.

Allgemeine Antworten:

| Antwort | Wann |
| --- | --- |
| `unknown command: <word>` | der Befehl existiert nicht |
| `usage: <command> …` | ein Argument fehlt |
| `<command>: <path>: invalid path` | eine Komponente des Pfades ist länger als 58 Bytes oder der ganze Pfad länger als 254 |
| `<command>: <path>: <reason>` | das Dateisystem hat abgelehnt, mit einem der unten genannten Gründe |
| `no file system` | TamXOs hat keine brauchbare Platte gefunden |
| `not logged in` | das Desktop-Terminal vor einer Anmeldung |

Die Gründe des Dateisystems:

| Grund | Bedeutung |
| --- | --- |
| `no such file or directory` | der Pfad oder ein Verzeichnis darauf existiert nicht |
| `permission denied` | die Rechte-Bits erlauben es nicht ([files.md](files.md#rechte)) |
| `already exists` | der neue Name ist vergeben |
| `directory not empty` | `rmdir` eines Verzeichnisses, das noch Einträge enthält |
| `no space left` | die Platte ist voll, oder eine Datei hat ihre Größen- oder Stückgrenze erreicht |
| `not a directory` | ein Verzeichnis wurde erwartet, eine Datei gefunden |
| `is a directory` | eine Datei wurde erwartet, ein Verzeichnis gefunden |
| `invalid name` | der Name ist nicht erlaubt, oder ein Verzeichnis würde in sich selbst verschoben |
| `input/output error` | die Platte ist ausgefallen |

Der Pfad in einem Fehler wird so ausgegeben, wie er eingegeben wurde.

## Allgemeine Befehle

### help [\<command\>]

Ohne Argument listet es die Befehle mit je einer Zeile. Mit einem Befehl
gibt es dessen Abschnitt aus der englischen Fassung dieser Anleitung aus:
was er tut, seine Optionen, ein Beispiel und seine Fehler. Jede Form, die
mit dem Argument beginnt, wird gezeigt, also gibt `help ls` sowohl `ls` als
auch `ls -l` und `help disk` sowohl `disk` als auch `disk check`. Ein Name
ohne Abschnitt antwortet mit `no help for <name>`.

```
tamxos:/# help
  help [<command>]        list the commands, or show one with its options and examples
  version                 show the kernel version
  uptime                  time since boot
  mem                     memory, the kernel's share and the reserve
  net                     network stack counters and programs' sockets
  netloss [n]             show the TCP loss switch, or drop n per mille (0 = off); admins
  pci                     list the PCI devices
  virt                    what the processor and the IOMMUs offer guests
  iommu [on|off]          the IOMMU units, the devices' domains and the faults; switching translation: admins
  vm [hello | start | stop | output | send | console | disk | ask | stream] the guests of the hypervisor; start <name> [<MiB>] [pci <bdf>] [shm <MiB>] [forward <port>] boots /vm/<name>/kernel with the PCI devices named, a shared memory of that size and the ports forwarded into it, output <id> [<bytes>] shows its console, send <id> [<text>] types a line into it, console <id> follows it until Ctrl+], disk <name> <MiB> makes the image /vm/<name>/disk, ask <id> <text> asks the guest's daemon, stream <id> <request> prints the frames of a stream from it
  echo                    print the rest of the line
  ticks                   timer ticks since boot
  clear                   clear the screen
  whoami                  print the user of this session
  users                   list the users
  useradd <name> [<hash>] add a user with a PBKDF2 hash string or no password; admins
  userdel <name>          remove a user, the home stays; admins
  passwd [<name>]         set a password, read twice without echo; another user's: admins
  pwd                     print the working directory
  cd [<dir>]              change the working directory, the home without an argument
  ls                      list the files under the working directory
  ls <prefix>             list the files whose paths start with the prefix
  ls -l [<dir>]           list a directory: kind, bits, owner, size, name
  mkdir <dir>             create a directory
  rmdir <dir>             remove an empty directory
  chmod <bits> <path>     set the permission bits, two octal digits such as 64
  chown <user> <path>     give a file or directory to a user; admins
  cat                     print a file as text
  rm                      delete a file
  rm -r <dir>             delete every file under a directory
  mv <old> <new>          rename a file or a directory
  write                   replace a file's content with text
  df                      free and used blocks
  /boot                   the EFI system partition for ls, cat, hexdump, write, mkdir, rmdir, rm; changes: admins
  parse <file>            parse a program from the disk with the TamXL front end
  check [--target aarch64] <file> parse and type-check a program from the disk; for aarch64 also generate its code
  build <manifest>        build a disk image from the sources on the disk
  install <image>         copy an image into the boot area for the next boot; admins
  run <file>              run a program from the disk: restricted, faults caught, 10 s limit
  test <file>             run a kernel test from the disk: like run, unrestricted; admins
  hexdump                 first 256 bytes of a file
  reboot                  restart the machine half a second later; admins
  poweroff                turn the machine off half a second later; admins
  keymap [us|de]          show the layout of the local keyboard, or set it; admins
  disk                    volume, journal, free blocks and partitions of the disk; admins
  disk check              check the file system for lost, shared and broken entries; admins
  encrypt                 encrypt the disk in place with a new passphrase; admins
  diskpass                change the passphrase of the encrypted disk; admins
  disks                   list the block devices: name, kind, size, model and state
  usb                     list the USB controllers and devices
  install-disk <dev> [erase] copy TamXOs onto a blank disk, or with erase onto any but the root; admins
  exit                    leave the shell
  logout                  leave the shell and end the desktop session for every viewer
```

### version

```
tamxos:/# version
TamXOs 0.6.0
```

### uptime [-h]

Die Zeit seit dem Start in Sekunden und in Timer-Ticks (100 je Sekunde);
`-h` gibt Stunden und Minuten, die Worte der Statusleiste.

```
tamxos:/# uptime
up 3605 s (360512 ticks)
tamxos:/# uptime -h
up 1 h 0 min
```

### date

Datum und Uhrzeit aus der Uhr der Maschine in der Ortszeit von
`timezone`, mit dem Versatz dahinter und, bei einer benannten Zone, ihrem
Kürzel. Die Uhr wird als UTC gelesen; ein
PC, dessen Uhr in Ortszeit läuft, zeigt diese Zeit als UTC. Ohne
brauchbare Uhr lautet die Antwort `date: the clock shows no date`.

```
tamxos:/# date
2026-10-25 08:12:50 +01:00 CET
```

### timezone [\<zone\>|\<offset\>|-l] – admins

Zeigt den Versatz der Ortszeit gegenüber UTC und die Zone oder setzt sie:
eine Zone mit ihrem Namen, etwa `Europe/Berlin`, deren Versatz von selbst
ihrer Sommerzeitregel folgt (M38), oder einen festen Versatz `+HH:MM`,
`-HH:MM` oder `utc`, von `-14:00` bis `+14:00`. TamXOs hält den Namen oder
den Versatz in `/etc/timezone` für den nächsten Start. `timezone -l` listet
die bekannten Zonen mit ihrem Standardversatz und ihren Kürzeln: Die
europäischen stellen an den letzten Sonntagen im März und Oktober um 01:00
UTC um, die amerikanischen mit Sommerzeit am zweiten Sonntag im März und am
ersten im November um 02:00 Ortszeit; die übrigen behalten einen Versatz.
Zonen der Südhalbkugel mit Sommerzeit stehen nicht in der Liste; geben Sie
dort den Versatz an. Ansehen darf jeder; setzen dürfen nur Admins.

```
tamxos:/# timezone
timezone +00:00
tamxos:/# timezone Europe/Berlin
timezone +01:00 Europe/Berlin CET
tamxos:/# timezone -l
UTC                  +00:00 UTC
Europe/London        +00:00 GMT/BST
...
```

Fehler: `usage: timezone [<zone>|+HH:MM|-HH:MM|utc|-l]` für eine unbekannte
Zone oder einen falschen Versatz.

### screen [\<B\>x\<H\>|auto|phone [\<B\>x\<H\>|off]]

Nennt den Modus des Bildschirms und listet die Modi, die die Firmware
anbot (M39), den benutzten mit `*` markiert, und den Modus des nächsten
Starts. TamXOs nimmt den größten Modus mit 32-Bit-Pixeln bis 4096×2400
(4K seit 0.39.0).
`screen 1280x720` (Admins) wählt einen anderen aus der Liste für den
nächsten Start: Er wird in `/etc/screen` gehalten und in Stage 2 im
Bootbereich und in den Loader auf der ESP geschrieben, und jedes spätere
`install` behält ihn; `screen auto` kehrt zum größten zurück. Ab einer
Breite von 1600 Pixeln zeichnet TamXOs jedes Pixel als 2×2 (M41), der
Desktop hat also die halbe Größe und doppelt so große Glyphen; die erste
Zeile nennt diese Größe und die Skala. Hat ein Gast das Anzeigegerät
genommen (siehe `vm start … pci`), endet die erste Zeile mit
`, released to a guest`: Der Desktop wird bis zum nächsten Start im
Speicher gezeichnet.

`screen phone [<B>x<H>]` (Admins, M66) gibt dem Desktop sofort die Form
eines Handys, im Speicher, 270×560 ohne Angabe, 200×240 bis 2048×1536,
wie es der Browser eines Handys bei der Anmeldung tut; der Monitor
zeigt den Anmeldebildschirm, jedes Fenster füllt den Bildschirm. `screen
phone off` bringt den Desktop zurück auf den Monitor
([desktop.md](desktop.md#auf-einem-handy)). `screen` sagt dann
`, a phone's in memory`. Solange ein Browser oder der native Viewer den
Desktop hat (0.67.0, [desktop.md](desktop.md#ein-ort-zugleich)), endet
die erste Zeile mit `, the login screen shows while 1 viewer has the
desktop`.

```
tamxos:/# screen
screen 1920x1200, 32 bits, drawn at 960x600 scale 2
modes 640x480 800x600 1024x768 1280x720 1920x1080 1920x1200*
next boot the largest mode
tamxos:/# screen 1280x720
screen 1280x720 from the next boot: stage 2 loader
tamxos:/# screen phone
screen 270x560, a phone's in memory
tamxos:/# screen phone off
screen 960x600, the device's
```

Fehler: `screen: no framebuffer` auf einer Maschine ohne Framebuffer;
`usage: screen [<W>x<H>|auto], with a mode from the list of screen` für
einen Modus, der nicht angeboten wurde; `usage: screen phone
[<W>x<H>|off], 200x240 to 2048x1536` für eine andere Größe.

### bootmenu [\<Sekunden\>]

Nennt die Sekunden, die das Startmenü des UEFI-Loaders herunterzählt
(seit 0.36.0, 5 als Vorgabe), wie der installierte Loader sie hält, und
die aus `/etc/bootmenu`. Das Menü erscheint nur, wenn Loader anderer
Systeme auf der ESP liegen ([Dualboot](dualboot.md#das-startmenü)).
`bootmenu 10` (Admins, 1 bis 60) schreibt die Sekunden sofort in den
Loader auf der ESP, ab dem nächsten Start, und hält sie in
`/etc/bootmenu` für jedes spätere `install`.

```
tamxos:/# bootmenu
bootmenu 5 s in the loader, 5 s at installs
tamxos:/# bootmenu 10
bootmenu 10 s from the next boot
```

Fehler: `usage: bootmenu [<seconds>], 1 to 60` für alles andere;
`bootmenu: cannot write /etc/bootmenu` ohne Dateisystem; `bootmenu 10 s
at the next install`, wenn noch kein Loader auf der ESP liegt.

### swap [on [\<MiB\>]|off]

Die Auslagerung (M55): ob sie an ist, ihre Größe in `/var/swap` und ihre
Extents, was gerade darin liegt, die Seiten, die seit ihrem Start hinaus-
und zurückgingen, Seiten mit fehlgeschlagenem Siegel, Plattenfehler und
ob sie stockt; dann die Einstellung aus `/etc/swap`. Die Datei ist halb so
groß wie der RAM, 512 MiB bis 8 GiB und nie mehr als ein Viertel des
freien Platzes, beim Start angelegt; keine gibt es auf einer
Wechselplatte als Wurzel, auf einem Live-Stick und auf einem Volume unter
16 GiB. Seiten werden mit einem Schlüssel versiegelt, der bei jedem Start
neu gezogen wird; nach einem Neustart ist nichts in der Datei lesbar.
Solange Programme mehr als ein Zehntel ihrer Zeit auf Seiten warten,
stockt die Auslagerung, und Anforderungen, die sie bräuchten, werden
abgelehnt.

`swap on 1024` (Admins) hält eine Größe in MiB in `/etc/swap`, die auch
auf einem Volume unter 16 GiB gilt, und schaltet die Auslagerung sofort
ein; `swap on` allein kehrt zur Regel des halben RAMs zurück. `swap off`
hält `off` fest und schaltet sofort ab, wenn keine Seite darin liegt,
sonst ab dem nächsten Start; der nächste Start gibt die Blöcke der Datei
zurück.

```
tamxos:/# swap
swap: on, 4096 MiB in /var/swap (3 extents), 12 MiB in use
swap: 3104 pages out, 0 back, 0 bad seals, 0 disk errors, not stalled
swap: half the RAM, 512 MiB to 8 GiB, a quarter of the free space at most
```

Fehler: `usage: swap [on [<MiB>]|off], 1 to 8192 MiB` für alles andere;
`swap: cannot write /etc/swap` ohne Dateisystem; `swap: none, <Grund>`,
wenn sie nicht starten kann; `swap: off from the next boot, pages are
still in it`.

### ticks

Nur die Timer-Ticks seit dem Start.

```
tamxos:/# ticks
360530
```

### mem

Der Speicher (M47): der nutzbare RAM, was frei ist und die Druckstufe;
was der Kernel hält (sein Image, die Frame-Tabelle, Seitentabellen,
anderen Speicher und DMA-Puffer); die Caches (M56a: der Dateicache über
sein statisches MiB hinaus und die Schattenkopie des Bildschirms, die bei
Gelb zurückgehen und nach 30 s Grün wiederkommen); was Programme halten
und noch nehmen
dürfen, für normale Nutzer und für Admins; und die Reserve, die das
System für sich behält, mit ihren Teilen: ein Grundwert aus RAM und
Kernen, die über Neustarts gelernte Spitze des Kernels (in
`/etc/memhwm`) und der Anteil der Admins.

Die Stufe ist `green`, solange mehr als die doppelte Reserve frei ist,
`yellow` darunter, `red` unter der Reserve (normale Nutzer bekommen nichts
mehr) und `black` unter dem Anteil des Kernels daran (nur der Kernel
bekommt Speicher). Eine Zeile `unused` nennt RAM jenseits der
Frame-Tabelle, falls es welchen gibt.

```
tamxos:/# mem
memory: 2973 MiB usable, 2741 MiB free, level green
kernel: image 93 MiB, frame table 168 KiB, page tables 604 KiB, other 952 KiB, dma 0 KiB
caches: file 15 MiB, screen 2 MiB, given back at yellow
programs: 224 MiB, may take 2655 MiB, 2687 MiB for admins
reserve: 91 MiB (floor 59 MiB, kernel peak 7424 KiB, admins 32 MiB)
```

Die Frames der Caches zählen für die Stufe als frei, da sie sofort
zurückgehen, aber nicht bei dem, was Programme nehmen dürfen. Solange
Programme Speicher teilen (M56b), nennt eine Zeile `shares`, wie viele
geteilte Bereiche leben und wie viel Speicher sie halten.

Mit eingeschalteter Auslagerung (M55) nennt eine letzte Zeile ihre Größe
und was darin liegt, und was Programme nehmen dürfen, zählt den freien
Platz der Auslagerung mit.

### net

Die Netzwerkkarte, ihr Link und die Adresse mit Netzmaske, Gateway und
Herkunft (`dhcp` oder `fixed`, die Adresse aus QEMUs User-Netz, die bleibt,
wenn kein DHCP-Server antwortet), dann die Zähler des Netzwerk-Stacks in
zwei Zeilen: empfangene Frames und Pakete, ICMP-Echo-Antworten,
UDP-Echos, TCP-Segmente ein und aus, Wiederholungen, verworfene Sendungen
und die Interrupts der Netzwerkkarte; dann TCP-Timeouts, schnelle
Wiederholungen, Fensterproben und der größte Wiederholungs-Timeout; dann,
seit M53c, die TLS-Sitzungen des Web-Desktops seit dem Start und die
gescheiterten unter ihnen. Die Karte ist die erste, die TamXOs gefunden hat: `virtio-net` im Container
oder einer der Intel- und Realtek-Chips aus [den Netzwerkkarten](#netzwerkkarten).
Auf der q35-Maschine meldet sich virtio-net über MSI-X, die anderen Karten
über MSI; ohne beides bleibt `irq` bei 0, und die Karte wird bei jedem
Timer-Tick bedient.

Zwei weitere Zeilen helfen, wenn das Netz nicht hochkommt. `drops` zählt
empfangene Frames, die der Stack verworfen hat: Unicast an eine andere MAC
(`not-us`), Multicast (`mcast`), ein anderer Ethertype als IPv4 und ARP,
eine falsche Länge (`short`), eine falsche IP-Header-Prüfsumme,
IP-Fragmente, IP-Pakete für einen anderen Host, eine falsche UDP-Prüfsumme
und UDP an einen Port, an dem niemand lauscht. `dhcp` zeigt den Zustand
des DHCP-Clients (`off`, `wait-link`, `selecting`, `requesting`, `bound`,
`renewing`, `rebinding`), die gesendeten Nachrichten, die Datagramme an
Port 68 und darunter die Angebote, ACKs, NAKs und ignorierten Antworten.
`taps` (M60b) zählt die Netzwerkkarten laufender Gäste, die sich die
Karte von TamXOs teilen, und sagt, ob die Karte in den Promiscuous-Modus
geschaltet werden sollte (`taps 1 promisc on`), was gilt, solange ein
Gast läuft (siehe `vm`); eine virtio-Karte ohne Steuerwarteschlange kann
es nicht, und eine Logzeile sagt es. `loop` (seit 1.25.0) zählt die
Pakete an die eigene Adresse der Maschine oder an 127.0.0.1, die durch
die Schleife gingen, und die, die sie voll verwarf
([m103-design.md](../kernel/m103-design.md)).
Eine Realtek-Karte fügt eine Zeile `nic` hinzu: gute und fehlerhafte
empfangene Frames nach Fehlerbit und die gesendeten Deskriptoren. Eine
Intel-e1000-Karte fügt ebenfalls eine hinzu (seit 0.33.3): die an die
Karte übergebenen und zurückgeschriebenen Frames (`tx`, `done`), die
eigenen Zähler der Karte für gesendete (`gptc`, `tpt`), empfangene
(`gprc`), Broadcast- (`bprc`), Multicast- (`mprc`) und verlorene (`mpc`)
Frames, den Sendekopf `tdh` und die Register `status`, `tctl`,
`txdctl`, `manc` und `fwsm`. `done 0` mit `tdh 0` heißt, dass die Karte
nichts zum Senden abholt. Das
Boot-Log zeigt dieselben Zeilen nach der Boot-Zusammenfassung, dazu die
ersten drei DHCP-Meldungen jeder Art (`net: dhcp discover sent (link up)`,
`net: dhcp offer … from …`, `net: dhcp request sent for … to …`,
`net: dhcp reply ignored: <Grund>`).
Am Ende steht eine Zeile je Socket eines Programms (seit 1.25.0,
[programs.md](programs.md)): Prozess-ID und Name, dann `listen` und der
Port eines Horchers oder Adresse und Port der Gegenseite und der Zustand
`connecting`, `open`, `peer-closed` oder `closed` einer Verbindung.

```
tamxos:/# net
nic virtio-net link up ip 10.0.2.15/24 gateway 10.0.2.2 dhcp
eth rx 51234 ip rx 51200 icmp replies 0 udp echoes 0 tcp rx 48710 tx 50122 retransmits 3 tx drops 0 irq 18342
tcp timeouts 1 fast retransmits 2 probes 0 largest rto 400 ms
tls sessions 14 failed 1
taps 0 promisc off
loop 0 dropped 0
drops not-us 0 mcast 12 other-type 3 short 0 ip-sum 0 frag 0 ip-not-us 0 udp-sum 0 udp-port 1
dhcp bound sent 2 rx 2 offers 1 acks 1 naks 0 ignored 0
program 5 pingpong listen 7300
program 5 pingpong 10.0.2.2:51234 open
```

### access [\<zugang\> on|off] – Admins

Zeigt, welche Zugänge lauschen (M40): `ssh` (Port 22, auch `scp` und
`sftp`), `web` (der Desktop über HTTP und HTTPS), `viewer` (der native
Viewer auf 5900) und `echo` (das TCP- und UDP-Echo auf 7, für Tests).
`access web on` öffnet einen sofort, `access web off` schließt ihn;
bestehende Verbindungen bleiben, bis sie enden. Die Wahl steht in
`/etc/access` und gilt über Neustarts hinweg. Ein Stick hält alle zu,
solange sein Admin kein Passwort hat ([stick.md](stick.md)); ein System,
das von einem Stick installiert wurde, öffnet die Zugänge, die sein
Eigentümer bei der Installation gewählt hat
([install-user](#install-user-name-hash-encrypt-ssh-web-viewer-none--admins));
ein Container, der aus einer `.env` eingerichtet ist, und ein System, das vor
M40 installiert wurde, öffnen nur SSH. Eine SSH-Sitzung, die SSH schließt,
muss `access ssh off force` sagen, weil danach keine neue Sitzung mehr
hereinkäme. Ansehen darf jeder; umschalten dürfen nur Admins. Programme horchen
auf Ports ab 1024 von selbst, ohne einen Zugang hier (seit 1.25.0); `net`
zeigt ihre Sockets.

```
tamxos:/# access
access ssh on, web off, viewer off, echo off
tamxos:/# access web on
access ssh on, web on, viewer off, echo off
```

Fehler: `usage: access [ssh|web|viewer|echo on|off]`; `access: this
session runs over ssh; access ssh off force closes the way in for new
sessions`; `access: cannot write /etc/access`.

### viewers

Die Verbindungen des Web-Desktops und des nativen Viewers (M67, ADR
0099), um den Weg des Tons zu einem Handy zu messen: eine erste Zeile
mit den angemeldeten Viewern, den Plätzen, den seit dem Start
gesendeten Kacheln und Tonstücken und ob gerade Ton spielt; dann je
belegtem Platz eine Zeile mit seiner Nummer, dem Transport (`ws`,
`raw`, `http`, `page`, `closing`), `tls` für eine Verbindung über
HTTPS, dem Benutzer oder `(not logged in)` und den Zählern `tiles`
(gesendete Kacheln) und `held` (Runden, in denen die Kacheln anhielten,
weil der Ausgabepuffer keinen Platz hatte), `sound` (gesendete Stücke)
und `held` (Runden, in denen ein Stück auf Platz wartete), `skips` (wie
oft ein weit zurückliegender Viewer vorsprang), `behind` (die Tonbytes,
die dem Viewer noch nicht geschickt sind) und `max` (der größte
Rückstand), `queued` (die Bytes auf seinem Socket, die die Gegenseite
noch nicht bestätigt hat) und `out` (die Bytes, die im Ausgabepuffer
warten). Die Taste `stats` der Seite zeigt das andere Ende
([login.md](login.md)).

```
tamxos:/# viewers
viewers 1 logged in of 4 slots, tiles 48213 sound pieces 9120 sound on
1 ws tls testuser: tiles 48213 held 310 sound 9120 held 42 skips 0 behind 8192 max 65536 queued 14200 out 6210
```

### snd

TamXOs' eigenes Tongerät (M70, ADR 0102): der HD-Audio-Controller, den
der Start beanspruchte, mit PCI-Funktion und Kennungen, Adresse und
Hersteller des Codecs, eine Zeile je Ausgangs-Pin, den er treibt
(Lautsprecher, Line-Out oder Kopfhörer), mit dem Wandler dahinter, dem
Strom und seinem Format, eine Kopfhörer- oder Line-Out-Buchse, die
einen Stecker erkennt, mit `plugged in` oder `unplugged` und, solange
ein Stecker steckt, `speaker muted for headphones` oder `speaker muted
for line out` (M99, M100, ADR 0149, ADR 0151), dann die
Wiedergabe: `running` oder `idle`, die vom Controller
gespielten Bytes, die Bytes Stille, die eingefüllt wurden, während der
Ton eines Programms nicht nachkam, die gesendeten Bytes, die warten,
und die Starts (die Probe des Players auf die Lautsprecher zählt als
einer), und sobald ein Strom lief, seine Zeitwerte: der niedrigste
Vorlauf des Tons vor dem Controller, 0, wenn er leer lief, und die
längste Lücke zwischen zwei Blicken des Treibers, die Stille, die er
vorhält und die nach jedem Leerlaufen wächst, und wie oft das war. `snd: none` ohne Controller, `snd: hd audio released to a
guest`, während ein Gast ihn hat, `snd: hd audio failed, see the
boot log`, wenn er nicht hochkam. Eine USB-Soundkarte der Audio-Klasse
(M95, ADR 0143) steht vorn, mit ihren Kennungen, den gespielten Bytes,
den verpassten isochronen Übertragungen, wie oft ihre Schlange leer lief
und der längsten Wartezeit zwischen zwei Nachfüllungen, während Ton
floss: `snd: usb audio 1532:050f 48000 Hz stereo, played 1545600 bytes,
missed 3, ran dry 0, longest wait 30 ms`. Die Lautsprecher sind
die des HD-Audio-Controllers oder der USB-Karte; mit beiden geht der Ton
an beide.

```
tamxos:/# snd
snd: hd audio 00:1f.3 8086:a2f0 codec 0 vendor 10ec0255
output pin 0x14 (speaker) through 0x02, stream 1 at 48 kHz stereo
output pin 0x21 (headphones, plugged in) through 0x03, stream 1 at 48 kHz stereo
speaker muted for headphones
playback idle, played 11520000 bytes, silence 4096 bytes, waiting 0 bytes, starts 2
timing: lowest lead 62 ms, longest poll gap 9 ms, silence ahead 21 ms, underruns 0
```

### volume [0-100|up|down|mute|unmute]

Zeigt die Systemlautstärke der Lautsprecher der Maschine oder setzt sie
(1.20.0, ADR 0148): einen Pegel von 0 bis 100, `up` und `down` zehn
Schritte lauter oder leiser (`up` beendet auch die Stummschaltung),
`mute` und `unmute`. Der Pegel gilt für alles, was die Lautsprecher
spielen, über HD Audio oder eine USB-Soundkarte; der Web-Desktop und der
native Viewer behalten die Lautstärke des Browsers oder des eigenen
Rechners. `/etc/volume` hält sie über Neustarts, und das
Boot-Protokoll nennt sie (`volume: 80 from /etc/volume`). Jeder Benutzer
darf sie setzen; der Lautsprecher in der Statusleiste des Desktops setzt
sie ebenso.

```
tamxos:/# volume
volume 100
tamxos:/# volume 40
volume 40
tamxos:/# volume mute
volume 40, muted
```

Fehler: `usage: volume [0-100|up|down|mute|unmute]` bei einem anderen
Wort oder einem Pegel über 100; `volume: cannot write /etc/volume, the
volume holds until the next restart` ohne Platte.

### bt [on|off|scan|list|pair [\<address\>]|connect|disconnect|forget|hid \<address\>]

Zeigt den Bluetooth-Chip und seinen Start (M125, ADR 0159): an, aus
oder gescheitert mit Schritt und Grund, Name, Hersteller, Versionen und
Adresse des Chips, den Patch aus `/boot`, den er ausführt, ob der Pi
sichtbar oder verbindbar ist, jedes verbundene Gerät, den Stand von
`/boot/config.txt` und die Zähler dessen, was ankam. Am Raspberry Pi 400
kommt der Chip bei jedem Start hoch, außer `/etc/bt` sagt aus; `bt on`
startet ihn neu ab seinem Strom, `bt off` schaltet seinen Strom ab,
beides für Admins, und `/etc/bt` hält die Wahl. Eine Maschine ohne den
Chip sagt `bt: no Bluetooth chip`.

An einem PC nimmt ein USB-Bluetooth-Adapter den Platz des Chips ein (ADR
0163): Einer, der beim Start steckt, kommt mit ihm hoch, einer, der
später eingesteckt wird, wird genommen, wenn er kommt, und bei einem
abgezogenen sagt `bt` `bt: no Bluetooth chip, the usb adapter was
unplugged`. `bt` sagt `on, ready over USB` und nennt die IDs und das
Release des Adapters, für die IDs 0a12:0001 von CSR auch, ob er ein
Chip von CSR oder ein Nachbau unter den IDs von CSR ist, mit dem Grund.
Sein Strom bleibt an: `bt off` setzt ihn zurück, was seine Verbindungen
beendet und ihn unsichtbar macht, und `bt on` startet ihn ab diesem
Reset neu. Die Zähler nennen zudem `cut off` (Pakete, die ein
USB-Transfer zu früh beendete) und `usb errors`.

Die anderen Wörter arbeiten mit Geräten (ADR 0161); das
Desktop-Programm Bluetooth tut dasselbe mit Knöpfen
([pi.md](pi.md#bluetooth-geräte)):

- `bt scan` sucht 10 s lang und zeigt jedes gefundene Gerät mit Adresse,
  Art und Namen, dann wie viele es fand. q oder Strg+C beendet das
  Warten.
- `bt list` zeigt die gekoppelten Geräte mit Adresse, Art, Verbindung
  (`connected`, `connecting` oder `disconnected`) und Namen.
- `bt pair` öffnet das Kopplungsfenster für zwei Minuten: Der Pi ist
  sichtbar, und ein Gerät kann sich von seiner Seite aus koppeln.
  `bt pair <adresse>` koppelt zudem dieses Gerät, das im Kopplungsmodus
  sein muss: Es verbindet sich, koppelt mit Secure Simple Pairing ohne
  PIN oder, für ein Gerät ohne das, mit der PIN 0000, liest die Dienste
  des Geräts und öffnet die Kanäle eines HID-Geräts, und die Shell wartet,
  bis das fertig oder gescheitert ist. Ein schon gekoppeltes Gerät wird
  neu gekoppelt.
- `bt connect <adresse>` verbindet ein gekoppeltes Gerät, das auf
  Verbindungen wartet; ein Gamecontroller verbindet sich selbst, wenn
  man seine PS-Taste drückt.
- `bt disconnect <adresse>` trennt die Verbindung und behält die
  Kopplung; `bt forget <adresse>` vergisst die Kopplung mit ihrem
  Schlüssel.
- `bt hid <adresse>` zeigt den Report-Deskriptor eines gekoppelten
  Geräts und seinen letzten Bericht als Hex, 32 Bytes je Zeile, nie
  seinen Schlüssel (ADR 0162).

Die Zeile eines verbundenen Gamepads in `bt` nennt seine Nummer für
Programme, 0 bis 3, wie seine Berichte gelesen werden (`by its report
descriptor`, mit den Knöpfen des DualShock 4 für die Controller von Sony
und ihre Nachbauten, oder `by the DualShock 4's layout`) und wie viele
Berichte gelesen wurden und nicht; Programme nehmen es mit `sys_pad`
([programs.md](programs.md)).

Jede Änderung ist für Admins. Außerhalb des Kopplungsfensters ist der
Pi nur für gekoppelte Geräte verbindbar, und der Chip lehnt jede andere
Verbindung und jedes Koppeln ab. Die gekoppelten Geräte mit ihren
Schlüsseln bleiben in `/etc/bt-bonds`, das nur das System und Admins
lesen. Eine Adresse schreibt man so, wie `bt scan` und `bt list` sie
zeigen: sechs Paare von Hex-Ziffern mit Doppelpunkten.

```
tamxos:/# bt
bt: on, ready at 3000000 baud
bt: chip BCM43456 37.4MHz Raspberry Pi BT, maker 15 (Broadcom), hci 9 revision 0x0454, lmp 9 subversion 0x6606
bt: address aa:bb:cc:dd:ee:ff
bt: patch /boot/BCM4345C5.hcd loaded, 235 records, revision 0x0000 before
bt: connectable for 1 paired device
bt: 11:22:33:44:55:66 connected, HID up, 1520 reports, gamepad 0 by its report descriptor with the DualShock 4's buttons, 1520 read, 0 not, report descriptor 442 bytes, device 054c:09cc
bt: /boot/config.txt as tamxlc sdcard writes it
bt: events 312, not waited for 0, broken 0, data 0, junk bytes 0, too long 0, lost 0, uart errors 0, not sent 0, flags 0x091
tamxos:/# bt scan
bt: searching for 10 s
11:22:33:44:55:66  gamepad   Wireless Controller
bt: 1 device found
tamxos:/# bt pair 11:22:33:44:55:66
bt: pairing 11:22:33:44:55:66, visible for pairing for 120 s
bt: connected, securing the link
bt: paired
bt: reading its services
bt: opening its HID channels
bt: 11:22:33:44:55:66 paired and connected: Wireless Controller
tamxos:/# bt list
bt: 1 paired device
11:22:33:44:55:66  gamepad   connected     Wireless Controller
tamxos:/# bt hid 11:22:33:44:55:66
bt: report descriptor 442 bytes
bt: 05 01 09 05 a1 01 85 01 09 30 09 31 09 32 09 35 15 00 26 ff 00 75 08 95 04 81 02 09 39 15 00 25
...
bt: last report 11 bytes
bt: a1 01 80 7f 81 80 08 00 00 00 00
```

An einem PC mit einem Adapter von CSR:

```
tamxos:/# bt
bt: on, ready over USB
bt: chip CSR8510 A10, maker 10, hci 6 revision 0x22bb, lmp 6 subversion 0x22bb
bt: address aa:bb:cc:dd:ee:ff
bt: usb adapter 0a12:0001 release 8891, a CSR chip
bt: not connectable, no device is paired
```

Nach einem Update von vor 1.30.0 ersetzt der erste Start eine
`config.txt`, die ein früheres `tamxlc sdcard` schrieb, und behält die
alte als `config.bak`; bis zum nächsten Neustart sagt `bt` `bt: comes
after the next restart`. Eine von Hand geänderte `config.txt` bleibt,
und `bt` sagt, dass `dtoverlay=disable-bt` zu entfernen ist. Ohne die
Patch-Datei läuft der Chip mit seiner ROM-Firmware: `bt: patch
/boot/BCM4345C5.hcd is not on the card`.

Fehler: die Usage bei einem anderen Wort; `bt: permission denied: for
admins only`; `bt: cannot write /etc/bt, the choice holds until the next
restart` ohne Platte; `bt: an address is written as aa:bb:cc:dd:ee:ff,
...`; `bt: ... is not paired`, `is connected`, `is not connected`;
`bt: busy with another search, pairing or connection`; `bt: 8 devices
are paired; forget one first`; ein Koppeln, das scheitert, sagt warum,
etwa `the device does not answer; is it in pairing mode and not
connected to another machine? (0x04)`.

### cores [fault \<n\>]

Listet die Kerne (M37): `cpu0`, den ersten, der den Kernel behält, mit dem
Anteil der letzten Sekunde, den er Programmen gab, und jeden anderen Kern
mit seiner APIC-Id, ob er frei, mit einem Programm beschäftigt, in einer
Aufgabe des Kernels wie einem `build` (seit M53) oder aus ist, seinem
Anteil der letzten Sekunde und wie oft er neu gestartet wurde.
Seit M52 endet jede Zeile mit der Zahl der Einträge, die in der
Warteschlange dieses Kerns warten, seit M53b gefolgt von der Zahl der
Dateidienste, die dieser Prozessor ausführte, seit M53c von der Zahl der
Male, die er das Netz pumpte und dabei etwas bewegte, seit M53d von den
Programmfenstern, die er zeichnete, und auf den Kernen neben dem ersten
den Malen, die er Tastatur und Maus las, seit 0.35.0 von den Seiten von
Programmen, die er beim ersten Zugriff füllte, und eine letzte Zeile nennt das
Längste, das ein Gerät in der letzten Sekunde auf den Kernel wartete, und
das Längste, das ein Tastendruck wartete, seit `cores` es zuletzt zeigte.
Ein Kern, der in seinem eigenen Code einen Fault
auslöst, wird in der nächsten Runde des ersten Kerns neu gestartet, bis zu
zweimal; nach dem dritten Fault bleibt er bis zum nächsten Start aus, und
das Boot-Log nennt jeden Fault. `cores fault <n>` (Admins) lässt Kern n
absichtlich einen Fault auslösen, für die Tests.

```
tamxos:/# cores
cpu0 apic 0 kernel 0% queue 0 files 12 net 2030 desk 185 pages 96
cpu1 apic 1 busy 100% restarts 0 queue 2 files 3144 net 993 desk 77 pages 16384
cpu2 apic 2 idle 0% restarts 1 queue 0 files 2446 net 11 desk 3 pages 512
cpu3 apic 3 idle 0% restarts 0 queue 0 files 0 net 9 desk 0 pages 0
latency 1850 us, keys 120 us
```

Fehler: `usage: cores [fault <n>]`; `cores: no such core` für eine Zahl,
die keinen laufenden Kern nennt.

### netloss [n] – Admins

Ohne Argument zeigt es den Verlustschalter und die TCP-Segmente, die er in
jeder Richtung verworfen hat. Mit einer Zahl von 0 bis 1000 verwirft es
absichtlich so viele Segmente je Tausend, um Übertragungen unter Verlust zu
testen; 0 schaltet es ab.

```
tamxos:/# netloss 50
netloss 50 per mille, dropped in 0 out 0
```

Fehler: `usage: netloss <0..1000>` für alles außer einer Zahl im Bereich.

### bootlog

Gibt das Startprotokoll aus, das TamXOs im Speicher hält: die ersten
32 KiB des Starts und danach die neuesten 32 KiB, mit einer Zeile
`... N bytes left out ...`, wo die Mitte herausgefallen ist. Es geht
auch ohne Disk, wenn `/boot/BOOTLOG.TXT` nicht geschrieben werden kann;
in einem Desktop-Fenster blättert Umschalt+Bild auf darin zurück. Jeder
Benutzer darf es aufrufen.

```
tamxos:/# bootlog
TamXOs 0.33.1 booted
…
usb: no xhci controller
kernel: no root disk
…
```

### pci

Eine Zeile je PCI-Gerät: Bus, Gerät und Funktion, Hersteller- und
Geräte-ID, Klasse und Unterklasse und der Besitzer (M62): `tamxos`, wenn
ein Treiber von TamXOs das Gerät hält (und für die Grafikkarte, in
deren Speicher der Bildschirm liegt, den die Firmware einrichtete;
andere Grafikkarten sind `free`), `guest <n>`, wenn der Gast auf
Platz n es hält (siehe `vm start … pci`), sonst `free`. `no pci
devices`, wenn es keines gibt. Das Beispiel ist QEMUs q35-Maschine.

Das Startprotokoll nennt dieselben Geräte und sagt vorher, wie der
Konfigurationsraum erreicht wird: `pci: ecam at 0xb0000000` (PCI Express
über die MCFG-Tabelle) oder `pci: port i/o`. Dort enden Geräte mit einer
PCI-Express-Capability auf ` pcie` und Geräte mit einem anderen Besitzer
als `free` auf ` owner <Name>`.

```
tamxos:/# pci
00:00.0 8086:29c0 class 06/00 free
00:01.0 1234:1111 class 03/00 tamxos
00:02.0 1af4:1000 class 02/00 tamxos
00:03.0 1b36:0010 class 01/08 tamxos
00:05.0 8086:10d3 class 02/00 guest 0
…
00:1f.0 8086:2918 class 06/01 free
…
```

### virt

Was Prozessor und Plattform einem Hypervisor bieten (M57): VT-x und ob
die Firmware es eingeschaltet ließ, EPT mit seinen Seitengrößen,
uneingeschränkte Gäste und VPID, die Größe der VMCS; dann die IOMMUs aus
der ACPI-Tabelle DMAR mit Version und Fähigkeiten (`ir` Interrupt-
Remapping, `qi` Invalidierung über eine Warteschlange, Durchreichen,
vierstufige Tabellen), die Bereiche, die die Firmware für Geräte
reserviert, und welche Einheit jedes PCI-Gerät übersetzt. Ohne VT-x
steht dort `vmx: no`, mit gesperrtem VT-x `vmx: off in the firmware`
(das Firmware-Setup kann es einschalten), ohne DMAR-Tabelle
`iommu: none`. Das Startprotokoll enthält dasselbe als `virt:`-Zeilen.
Das Beispiel ist `tamxos-next`, verschachtelt in KVM und einmal mit
QEMUs Intel-IOMMU gestartet.

```
tamxos:/# virt
vmx: yes, ept yes (4-level yes, write-back yes, 2 MiB yes, 1 GiB yes), unrestricted yes, vpid yes
vmcs: 4096 bytes, revision 0x11e57ed0
iommu: 1 units, width 48 bits, interrupt remapping yes
unit 0 at 0xfed90000, version 1.0, ir yes, qi yes, pass-through yes, 4-level yes, scopes 9
00:00.0 8086:29c0 unit 0
00:01.0 1234:1111 unit 0
…
00:1f.3 8086:2930 unit 0
```

### machine

Was ein Installer wissen muss, ein Wert pro Zeile (M76): wie der PC
gestartet ist, seine Kerne und sein Speicher, ob VT-x für Gäste bereit
ist, in der Firmware ausgeschaltet (ihr Setup kann es einschalten) oder
fehlt, und wie viele IOMMU-Einheiten Geräte an Gäste weitergeben
können. Der Installer des Sticks zeigt sie auf seiner Seite über den
PC. Die Zeile der Firmware ist `uefi`, `bios` oder auf ARM `device tree`
(M89a).

```
tamxos:/# machine
firmware: uefi
cores: 4
memory: 3072 MiB
vmx: ready
iommu: none
```

### firmware

Die Sicht der Firmware des Boards auf die Maschine (1.18.0), auf dem
Raspberry Pi über ihre Mailbox: der ARM-Takt gemessen und eingestellt
von seinem Höchstwert, die Temperatur und die Drosselflags jetzt und
seit dem Start – Unterspannung, Takt gedeckelt, gedrosselt, weiche
Temperaturgrenze. Mit 600 statt 1800 MHz tut ein Pi alles dreimal
langsamer; seit 1.18.1 verlangt der Kernel beim Start das Maximum, ein
niedrigerer Takt heißt also, dass die Firmware ihn gedeckelt hat. Auf einem PC und
in QEMU sagt er `firmware: no status from this machine's firmware`.
Jeder Nutzer darf ihn aufrufen.

```
tamxos:/# firmware
arm: 599 MHz measured, 600 of 1800 MHz set
temperature: 61.2 C
throttled now: under-voltage, throttled
since the start: under-voltage, throttled
```

### iommu [on | off]

Das DMA-Remapping der IOMMU (M62): je Einheit ihre Adresse, ob die
Übersetzung an ist, ob die Einheit im Caching-Modus ist (QEMUs ist es),
und ihre Domänen: `host` mit der Zahl der durchgereichten Geräte, die
den Speicher wie bisher unübersetzt erreichen, und je Gast ein `guest
<k>` mit den ihm übergebenen Geräten, deren DMA durch die eigenen
Seitentabellen des Gasts geht. Dann die Fehler, die die Einheiten
aufzeichneten, `faults: none` oder je eine Zeile mit dem Grund, dem
Gerät als `bus:dev.fn`, Lesen oder Schreiben und der Adresse. Jeder
Nutzer darf ihn ausführen. TamXOs baut die Tabellen beim Start
(`iommu: <n> units ready`, oder `iommu: none` ohne eine Einheit, die
Geräte mit vierstufigen Tabellen durchreichen kann) und lässt die
Übersetzung aus, bis das erste Gerät an einen Gast geht; von da an
bleibt sie an. Eine PCI-Funktion, die TamXOs beim Start nicht fand, hat
keinen Eintrag, ihr DMA ist also gesperrt, solange die Übersetzung an
ist. `iommu on` und `iommu off` (Admins) schalten die Übersetzung für
jede Einheit, für Tests.

```
tamxos:/# iommu
unit 0 at 0xfed90000 translation on, caching mode yes, domains: host pass-through 8 devices, guest 0 00:05.0
faults: none
```

### vm [hello | start \<name\> [\<MiB\>] [pci \<bdf\>|none]… [shm \<MiB\>] [forward \<port\>|none]… | default \<name\> [\<words\>|none] | stop \<id\> | output \<id\> [\<bytes\>] | send \<id\> [\<text\>] | console \<id\> | disk \<name\> \<MiB\> | ask \<id\> \<text\> | stream \<id\> \<request\> | vsock \<id\>]

Die Gäste des Hypervisors (M58, M59a, M59b, M60a, M60b, M61). Ohne Argument sagt es, ob der
Prozessor Gäste ausführen kann (`vmx: ready`, oder `vmx: not available`
ohne VT-x mit EPT und uneingeschränkten Gästen, was `virt` zeigt), und
listet jeden Gast mit seinem Platz, der Id seines Prozesses, seinem
Zustand, wie `ps` ihn zeigt, seiner Art (`hello` oder `linux`), seinen
Austritten, den ihm zugestellten Interrupts, seiner Platte mit den
gelesenen und geschriebenen Anfragen, wenn er eine hat, seiner
Netzwerkkarte mit ihrer MAC und den empfangenen und gesendeten Frames,
wenn er eine hat, seinem vsock mit den offenen Verbindungen und den
empfangenen und gesendeten Paketen und seinem gemeinsamen Speicher mit
seiner Größe und der Id des Shares, wenn er sie hat, den ihm
übergebenen PCI-Geräten als `pci <bdf>[,<bdf>]` nach dem gemeinsamen
Speicher, gefolgt von `rom <KiB>K` für ein Gerät, dessen Erweiterungs-ROM
der Gast aus einer Kopie liest, seinem Speicher und den Bytes, die seine Konsole erhielt, je eine Zeile wie `guest 0
pid 7 running  linux exits 4183 irq 912 disk 64M blk 310/42 net
02:54:58:12:34:57 rx 812 tx 455 vsock 0 rx 24 tx 18 shm 4M id 513
262668K con 21345`, oder `no guests`.

`vm hello` startet den ersten Gast, ein paar hundert Bytes
Real-Mode-Code, die `hello from the guest` über eine nachgebildete
serielle Schnittstelle schreiben, einmal `cpuid` ausführen und
anhalten: Es antwortet `started <id> vm hello` wie `start`, und `log
<id>` enthält seine Zeile.

`vm start <name> [<MiB>]` startet einen Linux-Kernel in einem Gast mit
so vielen MiB (256 ohne Angabe, 64 bis 16384) aus dem Verzeichnis
`/vm/<name>/`: `kernel` ist ein `bzImage`, `initrd` eine initramfs und
`cmdline` die Kommandozeile des Kernels, die letzten beiden sind
freiwillig (ohne `cmdline` lautet die Zeile `console=ttyS0,115200
earlyprintk=serial,ttyS0,115200 noapic`). Die Dateien werden mit den
Rechten des Shell-Nutzers gelesen. Es antwortet `started <id> vm
<name>`; die serielle Konsole des Kernels geht in einen Ring von 64 KiB,
den `vm output <id> [<bytes>]` zeigt, ohne Angabe die letzten 4096
Bytes, auch nach dem Ende des Gasts, bis sein Platz neu belegt wird.
Der RAM eines Gasts liegt bis 3 GiB ab Adresse 0; RAM über 3 GiB geht
ab 4 GiB weiter (M64a), sodass das Fenster der übergebenen Geräte, der
gemeinsame Speicher und die virtio-Seiten dazwischen bleiben, wo sie
sind.
`vm stop <id>` beendet einen Gast wie `kill` und antwortet `stopped
<id>`. Der Gast erhält seine Timer- und seriellen Interrupts, sodass
Linux bis zur Busybox-Eingabeaufforderung `~ # ` startet, in etwa 10 s. Ein Gast, der
mit eingeschalteten Interrupts in `hlt` wartet, verlässt seinen Kern:
`ps` und `vm` zeigen ihn als `halt` mit 0 % CPU, bis sein Timer fällig
ist oder eine Eingabe ankommt. `log <id>` nennt die MSRs, die der Gast
berührte und die der Hypervisor nicht kennt, als `vm: unknown msr
0x<msr> read` oder `write`.

Jeder Gast ist ein Prozess des Shell-Nutzers, der auf einem Kern
jenseits des ersten läuft, sodass `ps` ihn als `vm hello` oder `vm
<name>` mit seinem Speicher und dem Kern zeigt, und auch `kill <id>`
beendet ihn. Jeder Nutzer darf einen starten; ein Gast endet als `done
0`, wenn er anhält, als `fault` mit dem Grund in seinem Protokoll, wenn
er tut, was der Hypervisor noch nicht behandelt (ein String-Befehl, ein
dreifacher Fehler, ein Zugriff auf CR3), oder als `killed`. Er braucht
einen zweiten Kern und VT-x mit EPT und uneingeschränkten Gästen; im
Container hat `tamxos-next` sie verschachtelt in KVM.

`vm send <id> [<text>]` tippt den Rest der Zeile nach der Id, mit ihren
inneren Leerzeichen, und einen Zeilenvorschub in die serielle
Schnittstelle des Gasts, als wäre er an seiner Konsole getippt; ohne
Text schickt es nur den Zeilenvorschub. Es gibt nichts aus; die Antwort
des Gasts erscheint in `vm output`. Fassen die 256 Bytes des
Empfangspuffers der Schnittstelle die Zeile nicht, antwortet es `vm:
input full` und schickt nichts.

`vm console <id>` macht die Shell zur Konsole des Gasts: Es gibt die
letzten 4096 Bytes des Rings aus, danach alles, was der Gast schreibt,
und jede Taste geht so, wie sie getippt wird, an die serielle
Schnittstelle des Gasts, Escape-Sequenzen und Strg+C eingeschlossen.
Die Shell zeigt keine Eingabeaufforderung und kein Echo; das Echo
kommt vom Gast. Strg+] verlässt sie mit `vm: console closed` und der
Eingabeaufforderung; endet der Gast, endet die Konsole mit `vm: guest
ended`. Über `ssh host "vm console <id>"` läuft sie genauso, und die
Sitzung endet mit der Konsole, auch wenn die Eingabe des Clients vorher
endete, sodass ein Skript Tasten und ein Strg+] hineinleiten kann. `vm
send` und `vm console` erreichen die eigenen Gäste eines Nutzers,
Admins jeden Gast.

`vm default <name> [<Worte>|none]` behält die Worte, mit denen ein Satz
startet (M65): `vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`
schreibt sie nach `/vm/gpu/start` und antwortet `/vm/gpu/start: 4096
pci 01:00.0 pci 01:00.1 shm 32`, die Worte in einer Form; von da an
startet `vm start gpu` den Satz so. Ein Wort auf der Zeile ersetzt das
gleichartige der Datei: `vm start gpu 2048` nimmt weniger Speicher und
die Geräte und den Share der Datei, `vm start gpu pci none` lässt die
Geräte weg, `vm start gpu shm 8` ändert nur den Share. `vm default gpu`
zeigt die Datei, `vm default gpu none` entfernt sie; ein Satz ohne eine
antwortet `vm: no defaults for gpu`. Die Worte werden wie eine
Kommandozeile geprüft und genauso abgewiesen; eine von Hand
geschriebene Datei, die nicht parst, hält den Start mit `vm:
/vm/gpu/start: unknown word` oder Ähnlichem an. Die Datei gehört Ihnen,
gelesen und geschrieben mit Ihren Rechten.

`forward <Port>` (M74, Admins) öffnet diesen TCP-Port auf TamXOs'
eigener Adresse, solange der Gast läuft, und reicht jede Verbindung an
denselben Port unter `127.0.0.1` im Gast weiter: Der Dienst des Gasts
leitet sie an das Programm dort, Bytes in beide Richtungen unverändert,
sodass jedes Protokoll durchgeht. Bis zu vier Ports je Gast, in `vm
start` oder in den Vorgaben des Satzes (`vm default gpu 4096 pci
01:00.0 pci 01:00.1 shm 32 forward 11434` macht das Ollama des
gpu-Gasts zu Port 11434 an der Adresse des Lenovo); `forward none` auf
der Zeile lässt die Ports einer Datei weg. TamXOs' eigene Ports (22,
80, 443, 5900 und 7, was `access` auch sagt) und ein Port, den ein
anderer Gast weiterleitet, weisen den Start mit `vm: port <n> is taken`
ab. `vm` zeigt je Port `fwd <Port> conns <n>`; die Weiterleitungen
enden mit dem Gast ([guests.md](guests.md#ein-port-in-den-gast)).

`vm disk <name> <MiB>` legt das Plattenabbild `/vm/<name>/disk` mit so
vielen MiB (1 bis 65536) mit den Rechten des Shell-Nutzers an und
antwortet `disk /vm/<name>/disk: <MiB> MiB`. Das Abbild ist dünn
besetzt: Es belegt Blöcke auf der Platte nur dort, wo der Gast
schreibt. Ein vorhandenes Abbild lehnt es mit `vm: disk exists` ab;
`rm` entfernt eines. `vm start` hängt `/vm/<name>/disk` von selbst an,
wenn es existiert: Der Gast findet es als virtio-Platte `/dev/vda` an
seinem PCI-Bus, formatiert und hängt es ein wie jede Platte (`mke2fs -q
/dev/vda && mount /dev/vda /mnt`) und findet seine Dateien nach `vm
stop` und dem nächsten `vm start` wieder. Jeder Linux-Gast hat außerdem eine
virtio-Konsole, `/dev/hvc0`, deren Ausgabe im selben Ring landet wie die
der seriellen Schnittstelle, sodass `echo hi > /dev/hvc0` in `vm
output` erscheint. Solange sein Gast läuft, gehört das Abbild dem Gast:
Nichts auf TamXOs sollte es dann schreiben.

Jeder Linux-Gast hat auch eine Netzwerkkarte (M60b): eine virtio-net-Karte
`eth0` mit eigener MAC, `02:54:58`, gefolgt von den letzten drei Bytes
der MAC von TamXOs, das letzte um eins plus den Platz des Gastes erhöht.
Die Frames des Gastes gehen unverändert über die Karte von TamXOs
hinaus, und was für die MAC des Gastes ankommt, dazu jeder Broadcast und
Multicast, geht an den Gast; der Gast macht sein eigenes DHCP (`udhcpc
-i eth0`), bekommt also eine eigene Adresse vom DHCP-Server des Netzes
(`10.0.2.x` aus QEMUs User-Netz im Container) und erreicht das Internet
wie jede Maschine in diesem Netz. Solange ein Gast läuft, ist die Karte
von TamXOs im Promiscuous-Modus, was `net` als `promisc on` zeigt; mit
dem letzten Gast schaltet sie ihn wieder ab. TamXOs und seine Gäste an
einer Karte erreichen einander nur über das Netz draußen, wenn überhaupt.

Jeder Linux-Gast hat außerdem einen vsock und gemeinsamen Speicher
(M61). Der vsock ist ein virtio-Socket-Gerät: TamXOs ist CID 2, der
Gast auf Platz k CID 3 + k. Das initramfs des Gasts startet den Dienst
`tamxd`, der auf vsock-Port 5000 lauscht und eine Anfrage nach der
anderen beantwortet: `uname` mit der Zeile, die `uname -a` ausgibt,
`date` mit der Zeit, wie `date` sie ausgibt, `run <Befehl>` mit der
Ausgabe des Befehls (höchstens 60000 Bytes), `sum <Versatz> <Länge>`
mit der dezimalen Summe dieser Bytes des gemeinsamen Speichers, `fill
<Versatz> <Länge> <Byte>` mit `ok`, nachdem es das Byte dorthin
geschrieben hat; `stream <n> <ms>` (M64a) mit den Rahmen `line 1` bis
`line <n>`, ms Millisekunden auseinander, der Test eines Streams; `http
<METHOD> <port> <path>` (M64a) mit dem Statuscode dieser HTTP-Anfrage
an den Port im Gast, dann jeder Zeile des Rumpfs der Antwort als
Rahmen, wobei der Rumpf der Anfrage ist, was nach dem ersten
Zeilenende der Anfrage oder, auf einer Shell-Zeile, nach dem Pfad
folgt; `video <w> <h> <source>` (M64b) mit Textrahmen, während es die
Bilder der Quelle, auf w × h skaliert, in einen Ring im gemeinsamen
Speicher schreibt: zuerst `video <w>x<h> <fps> <total> <slots> <how>`,
alle 5 s `at <Bild>`, zuletzt `end <Bilder>` (das Programm Video des
Repositorys `tamxos-apps` liest den Ring); alles andere
mit `error: unknown command`. Die letzten drei antworten mit mehreren
Rahmen, also fragt die Shell sie mit `vm stream`. `vm ask
<id> <Text>` schickt den Rest der Zeile als eine Anfrage an den Dienst
des Gasts mit dieser Id und gibt seine Antwort aus; es wartet höchstens
2 s auf die Verbindung und noch einmal so lange auf die Antwort.
Programme fragen dasselbe über `guest_ask` aus `lib/guest.tmxl`
(`programs/ask.tmxl` zeigt, wie). `vm stream <id> <Anfrage>` (M64a)
schickt die Anfrage ebenso, hält die Verbindung aber offen und gibt
jeden Rahmen, den der Dienst zurückschickt, als Zeile aus, sobald er
ankommt, bis ein Rahmen der Länge 0 oder das Schließen durch den Dienst
ihn mit `vm: stream ended, <n> frames` beendet; es wartet bis zu 120 s
auf den ersten Rahmen und 30 s auf jeden weiteren (Programme:
`guest_open`, `guest_read`, `guest_close`); die Anfrage behält die doppelten Anführungszeichen, die die
Shell aus jeder anderen Zeile entfernt, sodass ein JSON-Rumpf den
Dienst so erreicht, wie er getippt wurde.

In einem Gast mit dem Modellserver Ollama auf Port 11434, etwa dem Satz
GPU des Repositorys `tamxos-apps`, fragt `vm stream` ihn von Hand:
`/api/tags` listet die Modelle, `/api/generate` streamt eine Antwort als
eine JSON-Zeile je Rahmen bis `"done":true`.

```
tamxos:/# vm stream 9 http GET 11434 /api/tags
200
{"models":[{"name":"qwen2.5:0.5b","model":"qwen2.5:0.5b",…}]}
vm: stream ended, 2 frames
tamxos:/# vm stream 9 http POST 11434 /api/generate {"model":"qwen2.5:0.5b","prompt":"Say hello to TamXOs.","stream":true}
200
{"model":"qwen2.5:0.5b","created_at":"…","response":"Hello","done":false}
{"model":"qwen2.5:0.5b","created_at":"…","response":",","done":false}
…
{"model":"qwen2.5:0.5b","created_at":"…","response":"","done":true,…}
vm: stream ended, <n> frames
```

Der gemeinsame Speicher ist ohne Angabe ein Share von 4 MiB (siehe die
Shares von `mem`), den der Gast als BAR2 eines PCI-Geräts `1af4:1110`
sieht, den Ids von QEMUs ivshmem: Der Dienst bildet ihn über `resource2`
im sysfs ab, ein Programm des Nutzers des Gasts mit `sys_share_map` und
der Id, die `vm` zeigt oder `guest_shm` liefert. Er verschwindet mit dem
Gast, sobald kein Programm ihn mehr abbildet. `vm start <Name> … shm
<MiB>` (M64b) gibt dem Gast stattdessen einen Share von 1, 2, 4, 8, 16,
32 oder 64 MiB; das Wort darf irgendwo zwischen den `pci`-Wörtern
stehen. Nur Zweierpotenzen, da das BAR eine Zweierpotenz ist und der
Share es dann genau füllt. Ein Video von 1280x720 braucht `shm 8` oder
mehr. Jede andere Größe,
eine fehlende oder ein zweites `shm` antwortet `vm: shm 1, 2, 4, 8, 16,
32 or 64 MiB` und startet nichts.

`vm start <Name> [<MiB>] pci <bdf> [pci <bdf>]...` übergibt dem Gast bis zu
drei PCI-Geräte (M62), benannt, wie `pci` sie listet (`00:1f.3`): Der
Gast findet jedes auf seinem eigenen PCI-Bus und betreibt es mit seinem
eigenen Treiber, die Register direkt in den Gast abgebildet, der DMA von
der IOMMU mit den Seitentabellen des Gasts übersetzt, die Interrupts als
MSI an den Gast. Das Gerät muss `free` sein; die eine Ausnahme ist ein
NVMe-Controller von TamXOs, dessen Platten weder die Wurzel noch einen
Mount tragen: Sein Treiber gibt ihn frei, sodass `disks` seine
Namespaces nicht mehr listet, solange der Gast läuft, und nimmt ihn
zurück, wenn der Gast endet. `pci` nennt den Gast solange als Besitzer;
wenn der Gast endet, durch `vm stop`, `kill` oder von selbst, wird das
Gerät zurückgesetzt, wo das geht, und kommt zurück. Es braucht eine
Einheit der IOMMU für das Gerät (`iommu`; im Container ein Start mit
`/data/iommu`), und das Gerät braucht eine MSI- oder MSI-X-Capability
oder gar keinen Interrupt-Pin (eine Grafikkarte, ohne Interrupts
übergeben). Das Erweiterungs-ROM eines Geräts wird kopiert, wenn der
Gast es bekommt, sodass der Treiber des Gasts das Video-BIOS einer
Grafikkarte liest. Ein Start,
der ein Gerät nicht übergeben kann, startet keinen Gast und sagt warum:
`vm: no such device`, `vm: device <bdf> in use by tamxos` (oder `by
guest N`), `vm: no iommu for the device`, `vm: device <bdf> has no
msi`, `vm: device <bdf> cannot be handed over` oder `vm: iommu refused
the device`. Im Container fügt ein Start mit `/data/passnic` dafür eine
`e1000e` an einem eigenen Netz hinzu (`scripts/pass-test.ps1` zeigt,
wie).

`vm start` darf auch die Grafikkarte nennen, auf der TamXOs zeichnet
(0.50.0), wie auf einem PC, dessen einzige Grafikkarte an den Gast
geht. TamXOs gibt dann seinen Bildschirm frei: Der Desktop läuft im
Speicher weiter, der Web-Desktop und der native Viewer zeigen ihn
weiter, das Protokoll sagt `desk: screen released to a guest, the
desktop continues in memory`, und der Monitor gehört dem Gast. Nach dem
Gast ist die Karte `free`, und spätere Gäste dürfen sie ohne erneute
Freigabe nehmen; der Monitor bleibt bis zum nächsten Start dunkel, da
TamXOs auf der Karte keinen Modus mehr setzen kann. Ein Satz für eine
Grafikkarte, etwa GPU des Repositorys `tamxos-apps` mit NVIDIAs offenem
Treiber, bringt die Textkonsole des Gasts mit Wörtern in seiner
`cmdline` wie `console=tty0` und `video=HDMI-A-1:1920x1080@60e` auf den
Monitor (seit 0.61.0, seit jeder Gast ACPI-Tabellen und `acpi=noirq` in
seiner Zeile bekommt; der Gast erkennt keinen Monitor von selbst, also
wird der Anschluss erzwungen). Auf dem großen Lenovo geht die Karte mit
ihrer Audiofunktion, und ein Share von 32 MiB fasst neun Bilder von
1280x720: `vm start gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`, oder `vm
start gpu`, sobald `vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`
die Worte behalten hat.

```
tamxos:/# vm
vmx: ready
no guests
tamxos:/# vm hello
started 5 vm hello
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   5 tam      done 0     0%     0K vm hello  cpu2
tamxos:/# log 5
hello from the guest
```

Die Dateien eines Linux-Gasts kommen aus dem Hilfscontainer in
`docker/guest/`, der Debians Kernel und eine Busybox-initramfs baut
(`scripts/vm-linux-test.ps1` zeigt, wie); mit `scp -O` nach
`/vm/linux/` kopiert, starten sie so:

```
tamxos:/# ls /vm/linux
/vm/linux/cmdline  90
/vm/linux/initrd  2838834
/vm/linux/kernel  12154816
3 files, 6957/15120 blocks
tamxos:/# vm start linux
started 8 vm linux
tamxos:/# vm output 8 142
TamXOs guest ready


BusyBox v1.37.0 (Debian 1:1.37.0-6+b9) built-in shell (ash)
Enter 'help' for a list of built-in commands.

~ #
tamxos:/# vm send 8 uname -a
tamxos:/# vm send 8 date
tamxos:/# vm output 8 176
~ # uname -a
Linux (none) 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC Debian 6.12.113-1 (2026-10-15) x86_64 GNU/Linux
~ # date
Thu Oct 29 20:10:47 UTC 2026
~ #
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   8 tam      halt       0%   256M vm linux  cpu1
tamxos:/# vm
vmx: ready
guest 0 pid 8 halt     linux exits 41885 irq 1620 262668K con 16876
```

`vm output 8 65536` zeigt den ganzen Start ab `Linux version
6.12.113+deb13-amd64`.

Fehler: `vm: no vt-x with ept and unrestricted guests`; `vm: no core
for guests` auf einer Maschine mit einem Kern; `vm: too many guests`
jenseits von vier; `vm: too many processes`; `vm: not enough memory`;
`vm: no kernel at /vm/<name>/kernel`; `vm: not a linux kernel`; `vm:
kernel too big for <MiB> MiB`; `vm: no free tap`, wenn die
Netzwerkkarten der Gäste alle vergeben sind; `vm: shm 1, 2, 4, 8, 16,
32 or 64 MiB` für ein Wort `shm` ohne eine dieser Größen; `vm: no such guest` für eine Id, die
kein Gast ist oder einer, der endete, bei `vm stop`, `vm send` und
`vm console`; `vm: input full`; `vm: permission denied` für den Gast
eines anderen Nutzers; bei `vm ask` `vm: no guest` (kein solcher Gast
des Nutzers), `vm: no daemon` (der Gast lehnte die Verbindung ab oder
schloss sie), `vm: timeout`, `vm: answer too big` (eine Anfrage über
65532 Bytes oder eine Antwort über 65536) und `vm: busy` (alle
Verbindungen des Gasts vergeben), bei `vm stream` dieselben und `vm: no
free stream` (acht Streams sind offen); `usage: vm [hello | start
<name> [<MiB>] [pci <bdf>] [shm <MiB>] [forward <port>] | stop <id> | output <id>
[<bytes>] | send <id> [<text>] | console <id> | disk <name> <MiB> | ask
<id> <text> | stream <id> <request>]` für alles andere.

`vm vsock <id>` (0.63.0) listet die vier vsock-Verbindungen des Gasts
zur Diagnose des Connectors: den Zustand (`free`, `connecting`, `open`,
`closed`, `refused`), die Ports von Host und Gast, die Bytes, die auf
den Weg hinaus warten, die geschuldeten Pakete, die gesendeten und
bestätigten Bytes, den Puffer des Gasts und seinen Zähler und die
Bytes, die auf das Lesen warten; dann die Pakete in beide Richtungen
und die verworfenen.

### echo

Gibt den Rest der Zeile aus.

```
tamxos:/# echo hello   world
hello   world
```

### clear

Leert den Bildschirm des Terminals.

### history [clear]

Listet die Befehlszeilen, die die Shell behält, die älteste zuerst und
nummeriert, bis zu 200; `history clear` vergisst sie. Die Zeilen liegen
in `.history` in Ihrem Home (Modus `60`, nur Ihnen zugänglich): Die
Shell hängt jede Zeile, die sie behält, beim Tippen an, und eine neue
Sitzung von Ihnen, über SSH, in einem Desktop-Fenster oder in der
Konsole des Editors, lädt zuerst die Datei, sodass die Pfeiltasten auch
die Zeilen der letzten Sitzung erreichen. Sitzungen, die zugleich
laufen, sehen die Zeilen der anderen erst bei ihrem nächsten Start.
Leere Zeilen, eine Zeile gleich der letzten und der eine Befehl von
`ssh host "<Befehl>"` werden nicht behalten. `history clear` leert auch
die Datei; `rm .history` tut dasselbe für die Datei allein.

```
tamxos:/# history
  1  ls
  2  cat hello.txt
  3  history
```

### shortcut [add \<Name\> \<Befehl\> | icon \<Name\> [\<Datei\>] | rm \<Name\>]

Ihre Verknüpfungen auf dem Desktop (M65b,
[desktop.md](desktop.md#fenster)): Jede ist ein Symbol hinter den sechs
festen (auf einem Stick sieben, mit dem Installer), und ein Doppelklick darauf startet das Programm,
wenn der Befehl `start <Pfad> [<Argumente>]` ist, oder öffnet sonst ein neues Shell-Fenster, das
den Befehl ausführt, auch wenn der Start scheitert. `shortcut add <Name> <Befehl>` legt eine an oder
ersetzt die dieses Namens, `shortcut rm <Name>` entfernt sie,
`shortcut` allein listet sie als `<Name>: <Befehl>`. Ein Name hat bis
zu 32 Zeichen, druckbares ASCII oder Latin-1 wie `ü` und `ß`; mit
Leerzeichen steht er in doppelten Anführungszeichen. Der Befehl ist der
Rest der Zeile, doppelte Anführungszeichen bleiben, sodass ein Pfad mit
Leerzeichen geht; bis zu 32 Verknüpfungen. Sie liegen in `.shortcuts`
in Ihrem Home, je eine Zeile mit Name, Tabulator und Befehl (eine
ältere Zeile `<Name> <Befehl>` ohne Tabulator gilt weiter), und der
Desktop zeigt eine Änderung sofort, wenn Sie dort angemeldet sind; die
Beschriftung des Symbols nimmt zwei Zeilen zu acht Zeichen.

Eine Verknüpfung kann statt ihres ersten Buchstabens ein Bild zeigen
(1.1.0): `shortcut icon <Name> <Datei>` gibt ihr eines,
`shortcut icon <Name>` nimmt es weg. Das Bild ist eine PPM-Datei, `P6`
mit binären oder `P3` mit dezimalen Werten bis 255, von höchstens
30 × 30 Pixeln und 16 KiB; der Desktop zeichnet es in die Mitte des
Kastens. Der Pfad des Bildes ist
der dritte Teil der Zeile, nach einem weiteren Tabulator; ein Bild,
das sich nicht lesen lässt, lässt den Buchstaben stehen. Die rechte
Maustaste des Desktops legt Verknüpfungen in derselben Datei an,
ändert und löscht sie ([desktop.md](desktop.md#fenster)).

```
tamxos:/# shortcut add GPU vm start gpu
added GPU: vm start gpu
tamxos:/# shortcut add "Hallo Welt" start /programs/hello.tmxl
added Hallo Welt: start /programs/hello.tmxl
tamxos:/# shortcut
GPU: vm start gpu
Hallo Welt: start /programs/hello.tmxl
tamxos:/# shortcut rm "Hallo Welt"
removed Hallo Welt
tamxos:/# shortcut icon GPU /home/tam/gpu.ppm
GPU: icon /home/tam/gpu.ppm
```

Fehler: `shortcut: <Name>: a name is up to 32 printable characters`,
`shortcut: <Name>: no such shortcut`, `shortcut: at most 32 shortcuts`,
`shortcut: the command is longer than a line`, `shortcut: <Datei>: no such
file`, `shortcut: <Datei>: not a PPM picture of up to 30 x 30 pixels`.

### exit

Beendet die Shell und die SSH-Sitzung. Auf dem Desktop schließt es das
Fenster der Shell; die Sitzung läuft weiter, und Enter oder das Symbol
öffnet ein neues ([desktop.md](desktop.md#fenster)).

```
tamxos:/# exit
bye
```

### logout

Über SSH dasselbe wie `exit`. Auf dem Desktop beendet es die Sitzung für
alle: Jedes Fenster schließt sich, jeder Browser und nativer Viewer kehrt
zu seiner Anmeldung zurück, und der lokale Bildschirm wird gesperrt
([desktop.md](desktop.md#die-sitzung)). Das Menü des Ausschaltknopfs tut
dasselbe.

```
tamxos:/# logout
bye
```

### reboot – Admins

Startet die Maschine eine halbe Sekunde später neu, damit die Antwort noch
die eigene Sitzung erreicht. TamXOs schreibt zuvor sein Dateisystem auf die
Platte. Im Container dauert der Neustart etwa zehn Sekunden; SSH-Sitzungen
und Desktop-Betrachter verlieren die Verbindung und melden sich danach neu
an.

```
tamxos:/# reboot
rebooting
```

Andere bekommen `reboot: permission denied: for admins only`.

### poweroff – Admins

Schaltet die Maschine eine halbe Sekunde später über ACPI aus. Wie `reboot`
schreibt es zuvor das Dateisystem auf die Platte. Im Container endet QEMU,
und Docker startet es wieder, die Maschine kommt also wie nach einem
`reboot` zurück.

```
tamxos:/# poweroff
powering off
```

Andere bekommen `poweroff: permission denied: for admins only`.

### keymap [us|de]

Zeigt oder setzt die Belegung einer an die Maschine selbst angeschlossenen
Tastatur ([desktop.md](desktop.md#der-lokale-bildschirm)). SSH, der Browser
und der native Viewer senden Zeichen, die Belegung spielt für sie also keine
Rolle. Ansehen darf jeder; setzen dürfen nur Admins. TamXOs hält sie in
`/etc/keymap`; ohne diese Datei ist die Belegung `de` (seit 0.29.1, vorher
`us`), und das Boot-Protokoll sagt `keymap: de`.

```
tamxos:/# keymap
keymap de
tamxos:/# keymap us
keymap us
```

| Antwort | Grund |
| --- | --- |
| `keymap: permission denied: for admins only` | ein Nutzer, der kein Admin ist, gab ein Argument an |
| `usage: keymap [us\|de]` | die Belegung ist weder `us` noch `de` |
| `keymap: cannot write /etc/keymap` | die Platte hat das Schreiben abgelehnt |

## Netzwerkkarten

TamXOs nimmt die erste Netzwerkkarte, die es findet, in dieser
Reihenfolge, und meldet sie beim Start als `net: nic <name> mac
<adresse> msi` (oder `polled`, wenn die Karte kein MSI hat):

| Treiber | Chips |
|---|---|
| virtio-net | die Karte des Containers |
| e1000 | Intel 8254x (QEMUs `e1000`), 82574L und 82583V (QEMUs `e1000e`), die Onboard-Chips 82579 (seit 0.33.2), I217, I218 und I219 |
| igb | Intel 82575, 82576 (QEMUs `igb`), 82580, I350, I354, I210, I211 und die 2,5-GbE-Chips I225 und I226 |
| rtl | Realtek RTL8111/8168 und der 2,5-GbE-Chip RTL8125 |

Der Container prüft die drei Chips, die QEMU nachbildet, und ein echter
PC den Realtek RTL8168G. Die übrigen Chips sind bisher gegen Modelle
ihrer Register getestet; auf einem echten PC brauchen sie eine Firmware,
die den PHY des Chips eingeschaltet gelassen hat. Eine zweite Karte wird
nicht benutzt. `net` nennt die Karte und ihren Link in der ersten Zeile.

## USB-Geräte

TamXOs nimmt USB-Tastaturen, -Mäuse und -Tablets über jeden
xHCI-Controller, den es findet, bis zu vier, auch hinter Hubs, und
bemerkt Geräte, die im laufenden Betrieb eingesteckt oder abgezogen
werden. Sie bedienen die lokale Konsole wie PS/2-Tastatur und -Maus
([desktop.md](desktop.md)). Das Startprotokoll nennt jeden Controller
und jedes Gerät:

```
usb: xhci 1b36:000d ports 8 slots 16 msi
usb: keyboard 0627:0001 on xhci0 port 5
usb: hub 0409:55aa on xhci0 port 7 ports 8
usb: mouse 0627:0001 on xhci0 port 7.1
```

Intels Chipsätze der Serien 7 bis 9 (Panther, Lynx und Wildcat Point)
starten mit ihren Ports am älteren EHCI-Controller, den TamXOs nicht
treibt; der Kernel übergibt sie zuerst an xHCI und protokolliert `usb:
xhci 8086:8c31 takes the ports from ehci, usb 3 mask 003f, usb 2 mask
3fff` (seit 0.33.1). Ein USB-Controller älterer Art (UHCI, OHCI, EHCI)
wird mit `without a driver, its devices stay unseen` genannt, und ein
PC ganz ohne xHCI-Controller protokolliert `usb: no xhci controller`.

### hostname [\<name\>] – admins

Zeigt den Namen der Maschine oder setzt ihn. Der Name besteht aus 1 bis
63 Buchstaben, Ziffern und Bindestrichen und beginnt und endet nicht mit
einem Bindestrich; ohne gesetzten Namen heißt sie `tamxos`. Er steht am
Anfang der Eingabeaufforderung, in der Statusleiste und auf dem
Startbildschirm neben der Adresse, und DHCP gibt ihn mit der nächsten
Anfrage an den Router, sodass dessen Geräteliste ihn zeigt. TamXOs hält
ihn in `/etc/hostname`. Ansehen darf jeder; setzen dürfen nur Admins.

```
tamxos:/# hostname
tamxos
tamxos:/# hostname lenovo
hostname lenovo
lenovo:/#
```

| Antwort | Grund |
| --- | --- |
| `hostname: a name is 1 to 63 letters, digits and hyphens, not starting or ending with a hyphen` | der Name hat andere Zeichen, ist zu lang oder beginnt oder endet mit `-` |
| `hostname: cannot write /etc/hostname` | das Dateisystem ist schreibgeschützt oder voll |

### usb

Listet die Controller, dann die Geräte mit Port (die Ports eines Hubs
folgen nach einem Punkt), Art, Hersteller- und Produkt-ID und
Geschwindigkeit. Jeder Nutzer darf ihn aufrufen.

```
tamxos:/# usb
xhci0 1b36:000d ports 8
xhci0 port 5 keyboard 0627:0001 high
xhci0 port 6 tablet 0627:0001 high
xhci0 port 7 hub 0409:55aa full ports 8
xhci0 port 7.1 mouse 0627:0001 full
```

- Die Arten sind `keyboard`, `mouse`, `tablet`, `hub`, `audio` (eine
  Soundkarte, über die die Lautsprecher spielen, M95), `bluetooth` (ein
  Bluetooth-Adapter, den `bt` benutzt, M125) und `device`;
  ein `device` (etwa ein USB-Stick) wird mit seiner Klasse gelistet,
  aber nicht benutzt.
- Die Geschwindigkeiten sind `low`, `full`, `high`, `super` und
  `super+`.
- Ein USB-3-Controller zählt seine USB-2-Ports nach seinen USB-3-Ports,
  deshalb kann eine Tastatur an Port 5 eines Controllers mit je vier
  Ports stecken.
- Ohne Controller lautet die Antwort `usb: no controller`.
- Eine Tastatur, Maus, ein Tablet, Hub oder Bluetooth-Adapter, die
  mehrere Übertragungen hintereinander verfehlen, wie manche nach langer Ruhe, pausieren und
  werden erneut versucht, höchstens alle paar Sekunden, bis sie
  antworten (M46); die Zeile zeigt dann etwa `mouse rested 2` und,
  solange sie ruhen, `resting`. Andere Geräte, die versagen, zeigen
  `stopped`, bis sie neu eingesteckt werden.

## Nutzer

[users.md](users.md) erklärt Nutzer, Rollen und Passwörter.

### whoami

```
tamxos:/# whoami
bob
```

### users

Eine Zeile je Nutzer: Name, Nummer, Rolle und Home.

```
tamxos:/# users
tam                       1  admin  /
bob                    1000  user   /home/bob
```

### useradd \<name\> [\<hash\>] – Admins

Fügt einen Nutzer mit der Rolle `user` hinzu, mit der Nummer, die eins über
der höchsten in der Tabelle liegt (mindestens 1000), und dem Home
`/home/<name>`, das es für den neuen Nutzer mit den Bits `75` anlegt. Das
optionale zweite Argument ist ein PBKDF2-Hash-String
(`pbkdf2-sha256$<iterations>$<salt>$<hash>`,
[users.md](users.md#passwörter)); ohne ihn hat der Nutzer kein Passwort und
meldet sich nur mit einem Schlüssel an, bis jemand `passwd` ausführt.

```
tamxos:/# useradd bob
added user bob (uid 1000, home /home/bob)
```

Fehler:

| Antwort | Grund |
| --- | --- |
| `useradd: invalid user name` | nicht 1 bis 16 Bytes aus `a`–`z`, `0`–`9`, `_` und `-`, beginnend mit einem Buchstaben |
| `useradd: invalid hash` | das zweite Argument ist weder `*` noch ein gültiger Hash-String |
| `useradd: user exists` | der Name ist vergeben |
| `useradd: user table full` | `/etc/users` würde 16 KiB überschreiten, oder es ist keine Nummer mehr frei |
| `useradd: cannot write /etc/users` | die Platte hat das Schreiben abgelehnt |
| `useradd: /home/bob: <reason>` | der Nutzer wurde hinzugefügt, aber sein Home ließ sich nicht vorbereiten |

### userdel \<name\> – Admins

Entfernt einen Nutzer aus `/etc/users`. Das Home und die Dateien des
Nutzers bleiben und behalten die Nummer des Nutzers als Eigentümer.

```
tamxos:/# userdel bob
removed user bob
```

Fehler: `userdel: no such user`, `userdel: tam cannot be deleted`,
`userdel: cannot write /etc/users`.

`useradd` gibt dem nächsten Nutzer eins mehr als die höchste Nummer in der
Tabelle; wird also der Nutzer mit der höchsten Nummer entfernt, bekommt der
nächste neue Nutzer dieselbe Nummer – und damit die alten Dateien. Zuvor das
alte Home entfernen oder mit `chown` jemand anderem geben.

### passwd [\<name\>]

Setzt ein Passwort: das eigene ohne Argument, das eines anderen Nutzers
(nur Admins) mit einem. Die Shell fragt zweimal und zeigt nichts von dem,
was man tippt.

```
tamxos:/# passwd
new password for bob:
retype new password:
password changed for bob
```

- Ein Passwort hat mindestens 8 Bytes und höchstens so viele, wie in eine
  Zeile passen, 256. Nur druckbare ASCII-Zeichen erreichen die Shell.
- Strg-C während der Eingabe bricht sie ab.
- TamXOs speichert den Hash mit einem frischen Salt und 40000 Iterationen;
  die Berechnung dauert etwa 0,2 s.

Fehler: `passwd: too short, at least 8 bytes`, `passwd: the passwords do
not match`, `passwd: cancelled`, `passwd: no such user`, `passwd:
permission denied: for admins only`, `passwd: cannot write /etc/users`.

## Verzeichnisse

### pwd

Gibt das Arbeitsverzeichnis aus. Eine Sitzung beginnt in ihrem Home.

```
tamxos:/# pwd
/home/bob
```

### cd [\<dir\>]

Wechselt das Arbeitsverzeichnis; ohne Argument zurück ins Home. Das
Verzeichnis muss das Durchsuchen erlauben.
Admins können auch nach `/boot` und in die Mounts unter `/mnt`
wechseln; dort wirken relative Pfade und `ls` ohne Argument, während
die Befehle, die TamFS brauchen, `/boot is not supported here` oder
`/mnt is not supported here` antworten.

```
tamxos:/# cd /etc
tamxos:/# pwd
/etc
tamxos:/# cd
tamxos:/# pwd
/home/bob
```

Fehler: `cd: <dir>: no such file or directory`, `cd: <dir>: not a
directory`, `cd: <dir>: permission denied`.

### ls [\<prefix\>]

Listet jede Datei unterhalb des Arbeitsverzeichnisses mit ihrer Größe in
Bytes auf, als Pfad relativ zum Arbeitsverzeichnis, dann die Zahl der
Dateien und die freien und gesamten Blöcke der Platte. Mit einem Präfix nur
die Pfade, die damit beginnen; ein Präfix, das mit `/` beginnt, passt auf
volle Pfade. Verzeichnisse erscheinen nur über die Dateien in ihnen. Dateien,
die man nicht lesen darf, und Verzeichnisse, die man nicht auflisten darf,
bleiben weg.

```
tamxos:/# ls course/
course/01-first-program.tmxl  109
course/15-hello.tmxl  237
2 files, 14873/15358 blocks
```

### ls -l [\<path\>]

Listet ein Verzeichnis auf, ohne Argument das Arbeitsverzeichnis, ein
Eintrag je Zeile in der Reihenfolge des Verzeichnisses: Art (`d` für ein
Verzeichnis, `-` für eine Datei), die Rechte-Bits, der Eigentümer, die Größe
in Bytes und der Name; dann die Zahl der Einträge. Für eine Datei gibt es
ihre eine Zeile aus.

```
tamxos:/# ls -l
drwxr-x tam                     64 .ssh
-rw-r-- bob                      5 note.txt
2 entries
```

Die Größe eines Verzeichnisses beträgt 64 Bytes je Slot. Der Eigentümer von
`/etc` und `/home` wird als `system` gezeigt.

Fehler: `ls: <path>: no such file or directory`, `ls: <path>: permission
denied` (das Verzeichnis erlaubt kein Lesen).

### mkdir \<dir\>

Legt ein Verzeichnis an; sein Elternverzeichnis muss existieren. Das neue
Verzeichnis gehört dem Aufrufer mit den Bits `75`.

```
tamxos:/# mkdir notes
created directory notes
```

Fehler: `mkdir: <dir>: already exists`, `mkdir: <dir>: no such file or
directory` (das Elternverzeichnis fehlt), `mkdir: <dir>: permission denied`
(kein Schreibrecht auf dem Elternverzeichnis), `mkdir: <dir>: no space left`.

### rmdir \<dir\>

Entfernt ein leeres Verzeichnis.

```
tamxos:/# rmdir notes
removed directory notes
```

Fehler: `rmdir: <dir>: directory not empty`, `rmdir: <dir>: not a
directory`, `rmdir: <dir>: permission denied`, `rmdir: <dir>: no such file
or directory`. Die Wurzel `/` lässt sich nicht entfernen.

## Dateien

### cat \<name\>

Gibt eine Datei als Text aus. UTF-8-Zeichen bleiben (M41), andere Bytes
außerhalb des druckbaren ASCII erscheinen als `.`, Tabulatoren bleiben,
Wagenrückläufe werden übersprungen.
Nach 64 KiB endet die Ausgabe mit `[truncated]`.

```
tamxos:/# cat note.txt
hello
```

Fehler: `cat: <name>: no such file or directory`, `cat: <name>: permission
denied`, `cat: <name>: is a directory`.

### write \<name\> \<text\>

Ersetzt den Inhalt einer Datei durch den Rest der Zeile, ohne Zeilenende.
Eine fehlende Datei wird angelegt, samt fehlender Verzeichnisse auf ihrem
Pfad; ohne Text wird die Datei leer.

```
tamxos:/# write note.txt hello
wrote 5 bytes to note.txt
```

Fehler: `write: <name>: permission denied`, `write: <name>: is a
directory`, `write: <name>: no space left`.

### append \<name\> \<text\>

Hängt den Rest der Zeile und ein Zeilenende an eine Datei an (M89b).
Eine fehlende Datei wird angelegt, samt fehlender Verzeichnisse auf
ihrem Pfad. Doppelte Anführungszeichen bleiben wie getippt, führende
Leerzeichen fallen weg, also lässt sich ein Programm ohne Editor Zeile
für Zeile über ein Terminal schreiben, wie an der seriellen Konsole von
ARM.

```
tamxos:/# append hello.tmxl sys_print("hello\n")
appended 21 bytes to hello.tmxl
```

Fehler: die von `write`.

### hexdump \<name\>

Die ersten 256 Bytes einer Datei in Hex, 16 je Zeile, jede Zeile hinter
ihrem Offset.

```
tamxos:/# hexdump note.txt
0000: 68 65 6c 6c 6f
```

Fehler wie bei `cat`.

### rm \<name\>

Löscht eine Datei. Man braucht Schreibrecht auf ihrem Verzeichnis, nicht auf
der Datei.

```
tamxos:/# rm note.txt
removed note.txt
```

Fehler: `rm: <name>: no such file or directory`, `rm: <name>: is a
directory` (`rmdir` oder `rm -r` benutzen), `rm: <name>: permission denied`.

### rm -r \<dir\>

Löscht jede Datei und jedes Verzeichnis unterhalb eines Verzeichnisses und
dann das Verzeichnis selbst, soweit die Rechte es erlauben; was nicht
gelöscht werden darf, bleibt ohne Meldung stehen. Es meldet die gelöschten
Dateien.

```
tamxos:/# rm -r course
removed 14 files
```

Fehler: `no such directory: <dir>`, wenn der Pfad kein Verzeichnis ist.
`rm -r /` entfernt nichts.

### mv \<old\> \<new\>

Benennt eine Datei oder ein Verzeichnis um oder verschiebt sie. Auf TamFS
ist `<new>` der volle neue Pfad und darf nicht existieren; fehlende
Verzeichnisse darauf werden angelegt. `mv a.txt docs` scheitert, wenn
`docs` existiert – `mv a.txt docs/a.txt` schreiben.

Unter `/boot` und auf einem FAT32- oder ext4-Mount (Admins) wirkt `mv`
innerhalb des einen Volumes: Ein Verzeichnis als `<new>` übernimmt den
alten Namen, und auf ext4 wird eine Datei des neuen Namens ersetzt.
Zwischen Volumes antwortet es `cannot move across file systems; use cp
and rm`.

```
tamxos:/# mv note.txt notes/first.txt
moved note.txt to notes/first.txt
```

Fehler, immer mit dem alten Namen: `mv: <old>: no such file or directory`,
`mv: <old>: already exists` (der neue Name ist vergeben), `mv: <old>:
permission denied` (kein Schreibrecht auf einem der beiden Verzeichnisse),
`mv: <old>: invalid name` (ein Verzeichnis in sich selbst), `mv: invalid
path`.

### cp [-r] \<src\> \<target\>

Kopiert eine Datei, oder mit `-r` ein Verzeichnis mit allem darunter. Quelle und Ziel können auf TamFS, unter `/boot` und
unter `/mnt` liegen, also holt `cp` Dateien von Debians Partition oder
einem USB-Stick auf TamFS und zurück. Ist das Ziel ein Verzeichnis,
behält die Datei dort ihren Namen; eine vorhandene Zieldatei wird
ersetzt.

```
tamxos:/# cp /mnt/debian/home/user/notes.txt ~
copied 16 bytes to /home/tam/notes.txt
tamxos:/# cp /mnt/debian/home/user/data/big.iso /mnt/stick/BIG.ISO
cp: copying 512 MiB
cp: 10 %
…
copied 536870912 bytes to /mnt/stick/BIG.ISO
```

Mit `-r` bekommt ein Verzeichnis als Ziel den Namen der Quelle darin,
jedes andere Ziel wird zur Kopie. Symbolische Links und Geräte werden
übersprungen und gezählt; ein Ziel unterhalb der Quelle wird abgelehnt.

```
tamxos:/# cp -r /mnt/win/Users/testuser/Documents ~
copied 214 files in 9 directories, 48212011 bytes, to /home/tam/Documents
```

- Auf TamFS gelten die Rechte des Nutzers der Sitzung; ein Ziel unter
  `/boot` oder `/mnt` braucht einen Admin.
- Die Kopie läuft in Schritten von 64 KiB, so dass Netz und andere
  Sitzungen ansprechbar bleiben; ab 4 MiB meldet sie jedes Zehntel.
- Eine Kopie auf FAT32 oder ext4 schreibt die neue Datei vor ihrem
  Verzeichniseintrag: Scheitert sie, bleibt die alte Datei, wie sie war.
  Eine Kopie auf TamFS leert das Ziel zuerst.
- Es läuft eine Kopie zugleich.

| Antwort | Grund |
| --- | --- |
| `cp: <file>: is a directory; cp copies files` | die Quelle ist ein Verzeichnis; `cp -r` nehmen |
| `cp: the target lies inside the source` | `cp -r` in den eigenen Baum |
| `cp: <target>: read-only, …` | das Ziel liegt auf einem ext-Mount, den TamXOs nicht beschreibt; der Grund folgt |
| `cp: source and target are the same file` | beide Pfade sind gleich |
| `cp: another copy is running` | eine andere Sitzung kopiert |
| `usage: cp <file> <target>, or cp -r <directory> <target>` | nicht genau zwei Argumente |

### chmod \<bits\> \<path\>

Setzt die Rechte-Bits einer Datei oder eines Verzeichnisses: zwei
Oktalziffern, die erste für den Eigentümer, die zweite für alle anderen; 4
Lesen, 2 Schreiben, 1 Durchsuchen ([files.md](files.md#rechte)). Nur der
Eigentümer und Admins dürfen das.

```
tamxos:/# chmod 60 note.txt
note.txt: rw----
```

Fehler: `chmod: <bits>: invalid bits, use two octal digits such as 64`,
`chmod: <path>: permission denied` (nicht die eigene), `chmod: <path>: no
such file or directory`.

### chown \<user\> \<path\> – Admins

Gibt eine Datei oder ein Verzeichnis einem anderen Nutzer.

```
tamxos:/# chown bob /home/bob/report.txt
/home/bob/report.txt: owner bob
```

Fehler: `chown: <user>: no such user`, `chown: <path>: no such file or
directory`.

### df

Die freien und belegten Blöcke zu 4 KiB im Datenbereich der Platte, die
für Admins freigehaltenen Blöcke ([disk.md](disk.md#der-anteil-der-admins),
M56c) sowie die Größe des Block-Caches mit seinen Treffern und Fehlgriffen. Der
Cache wächst von 1 MiB bis zu einem Hundertstel des RAMs, in
Zweierpotenzen, sobald der Speicher 30 s grün war, und fällt bei Gelb
auf 1 MiB zurück (M56a).

```
tamxos:/# df
14873 of 15358 blocks free, 485 used, 767 kept for admins
cache: 16 MiB, 20311 hits, 912 misses
```

## Die EFI-Systempartition /boot

Seit M19 erscheint die EFI-Systempartition (ESP, FAT32) unter `/boot`,
wenn die Platte eine hat
([disk.md](disk.md#partitionen-und-die-efi-systempartition)). Sie enthält
den UEFI-Loader `EFI/BOOT/BOOTX64.EFI`, den `install` dort ablegt. `ls /`
zeigt `boot/`, und von `/` aus erreicht auch der relative Pfad
`boot/...` sie.

- `ls`, `ls -l`, `cat`, `hexdump`, `write`, `mkdir`, `rmdir` und `rm`
  arbeiten unter `/boot`. Lesen dürfen alle; `write`, `mkdir`, `rmdir`
  und `rm` sind dort Admins vorbehalten (`<command>: permission denied:
  for admins only`). FAT kennt keine Besitzer und keine Rechtebits.
- Ein Listing von `/boot` zeigt je Eintrag `name size` oder `name/` und
  endet mit der Zahl der Einträge und dem freien Platz der ESP:

  ```
  tamxos:/# ls /boot/EFI/BOOT
  BOOTX64.EFI 949760
  1 entries, 35347 KiB free
  ```
- Namen sind lange Namen, wie Windows sie hält, bis zu 255 Zeichen, mit
  Umlauten; eine Datei wird über ihren langen Namen oder ihren 8.3-Alias
  gefunden, beides ohne Groß- und Kleinschreibung. Ein Name, der in einer
  Schreibung je Teil in 8.3 passt, etwa `hello.txt`, bleibt ein Eintrag
  und erscheint, wie er geschrieben wurde; jeder andere bekommt lange
  Einträge und einen Alias wie `LONGNA~1.TXT`. Namen mit `/ \ : * ? " <
  > |` oder mit einem Punkt oder Leerzeichen am Ende scheitern mit
  `write: <path>: invalid name for FAT`.
- Weitere Fehler: `no such file or directory`, `is a directory`, `not a
  directory`, `directory not empty`, `no space left` und `no EFI system
  partition mounted` auf einer Platte ohne ESP.
- Auf einer Platte, die TamXOs mit einem anderen System teilt
  ([dualboot.md](dualboot.md)), gehört die ESP dem anderen System:
  TamXOs formatiert sie nie, und `write`, `mkdir`, `rmdir` und `rm`
  wirken nur unter `/boot/EFI/TamXOs`; anderswo antworten sie
  `permission denied`, auch für Admins. Das Boot-Protokoll ist
  `/boot/EFI/TamXOs/BOOTLOG.TXT`.
- `mv`, `chmod`, `chown`, `rm -r`, `parse`, `check`, `build`, `run`
  und `test` arbeiten nur auf TamFS und beantworten einen Pfad unter
  `/boot` mit `<command>: /boot is not supported here`. `cp` kopiert
  Dateien nach `/boot` und von dort.
- **Grenze:** `scp` und `sftp` kennen `/boot` nicht. Ein Hochladen nach
  `/boot/...` landet in einem TamFS-Verzeichnis `boot`, das die ESP in
  der Shell verdeckt, solange sie eingehängt ist. Stattdessen auf TamFS
  hochladen und `install` oder `write` benutzen.

## Die Platte

[disk.md](disk.md) erklärt Verschlüsselung, Boot-Abfrage, Journal und die
Plattengeräte. `disks` ist für jeden Nutzer; die anderen Befehle sind für
Admins, und andere bekommen `<command>: permission denied: for admins
only`.

### disk – Admins

Zeigt die Root-Platte, das Volume, das Dateisystem, das Journal und die
Partitionen. Eine verschlüsselte Platte mit GPT:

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

Eine unverschlüsselte Platte ohne Partitionstabelle:

```
tamxos:/# disk
disk: root vd0 (virtio, 131072 sectors)
volume: plain
file system: TamFS 3, 14750 of 15358 blocks free, 767 kept for admins
journal: 256 blocks, 0 transactions replayed at mount
partitions: none (legacy layout)
```

Weitere Zeilen, die erscheinen können:

| Zeile | Bedeutung |
| --- | --- |
| `disk: root sd0 (ahci, N sectors)` | die Root-Platte ist eine SATA-Platte; `nvme` für eine NVMe-Platte. Ohne Root-Platte fehlt die Zeile |
| `volume: encrypted, locked` | die Platte wurde beim Start nicht entsperrt |
| `volume: converting, N % encrypted; encrypt resumes it` | ein `encrypt` hat vor dem Ende angehalten |
| `file system: none` | kein Dateisystem ist eingehängt; danach kommen nur die Partitionen |
| `file system: TamFS 2, …` und `journal: none, no space for one` | eine TamFS-2-Platte, die keinen Platz für ein Journal fand |
| `partitions: pending, the disk must grow to N sectors for the ESP` | eine migrierte Platte, deren ESP hinter ihrem Ende liegt ([disk.md](disk.md#partitionen-und-die-efi-systempartition)) |

Die Blöcke bei `file system` sind die des Datenbereichs, wie bei `df`. Die
Wiederholungen zählen die Journal-Einträge, die der letzte Start erneut
geschrieben hat.

Fehler: `usage: disk [check]` für jedes andere Argument.

### disk check – Admins

Vergleicht die Bitmap der belegten Blöcke mit den Blöcken, die Dateien,
Verzeichnisse und das Journal benutzen, und durchläuft jedes Verzeichnis.
Er meldet und repariert nichts.

```
tamxos:/# disk check
disk check: 132 files, 11 directories, 846 of 15120 blocks used
disk check: 0 blocks used but unreferenced, 0 referenced but free, 0 referenced twice, 0 broken directory entries, 0 broken inodes
disk check: clean
```

Mit Fehlern lautet die letzte Zeile `disk check: N faults`, die Summe der
fünf Zahlen der zweiten Zeile:

| Zahl | Bedeutung |
| --- | --- |
| blocks used but unreferenced | als belegt markiert, aber nichts benutzt sie: verlorener Platz |
| referenced but free | von einer Datei benutzt, aber als frei markiert: das nächste Schreiben könnte sie doppelt vergeben |
| referenced twice | von zwei Dateien benutzt oder zweimal von einer |
| broken directory entries | ein Eintrag mit falschem Namen oder Inode oder eine zweimal genannte Datei |
| broken inodes | falsche Felder oder Extents oder eine Datei, die kein Verzeichnis nennt |

Fehler: `disk check: cannot read the file system` (ein Gerätefehler, etwa
ein Block, der die Authentifizierung nicht bestand), `no file system`.

### encrypt – Admins

Verschlüsselt eine unverschlüsselte Platte an Ort und Stelle mit einer
neuen Passphrase, die zweimal ohne Echo gelesen wird, und gibt bei jedem
Zehntel der Umwandlung eine Zeile aus.

```
tamxos:/# encrypt
new disk passphrase:
retype new disk passphrase:
encrypt: converting 15122 blocks in place
encrypt: 10 %
encrypt: 20 %
…
encrypt: 90 %
encrypt: 100 %
encrypt: done; the next boot needs the passphrase, typed at the boot prompt or TAMXOS_DISK_PASSPHRASE in the .env
```

- Eine Passphrase hat 8 bis 128 Bytes druckbares ASCII. Strg-C während der
  Eingabe bricht sie ab.
- Über SSH kehrt der Befehl zwischen den Schritten in die Hauptschleife der
  Maschine zurück, andere Sitzungen arbeiten also weiter; seine eigene
  Sitzung verwirft Eingaben bis zum Ende. Im Desktop-Terminal tut die
  Maschine nichts anderes, bis die Umwandlung endet.
- Auf einer Platte, deren Umwandlung angehalten hat, fragt `encrypt` nach
  nichts und antwortet vor den Fortschrittszeilen mit `encrypt: resuming
  the conversion`.

| Antwort | Grund |
| --- | --- |
| `encrypt: too short, at least 8 bytes` | die Passphrase ist kürzer |
| `encrypt: too long, at most 128 bytes` | die Passphrase ist länger |
| `encrypt: the passphrases do not match` | die zweite Eingabe weicht ab |
| `encrypt: cancelled` | Strg-C während der Eingabe |
| `encrypt: the disk is already encrypted` | es gibt nichts zu tun |
| `encrypt: file system uses the blocks the tag table needs` | eine Datei liegt in den letzten Blöcken der Platte, die Tag-Tabelle und Header brauchen |
| `encrypt: area too small` | die Platte bietet Platz für weniger als 64 Blöcke |
| `encrypt: device error` | die Platte hat ein Schreiben abgelehnt, bevor die Umwandlung begann |
| `encrypt: device error, stopped; encrypt resumes the conversion` | die Platte hat während der Umwandlung ein Schreiben abgelehnt |
| `no file system` | es ist nichts eingehängt, das sich verschlüsseln ließe |

### diskpass – Admins

Ändert die Passphrase der verschlüsselten Platte. Er fragt nach der alten
und zweimal nach der neuen, alles ohne Echo; die Daten bleiben, wie sie
sind.

```
tamxos:/# diskpass
old disk passphrase:
new disk passphrase:
retype new disk passphrase:
diskpass: passphrase changed; a TAMXOS_DISK_PASSPHRASE in the .env needs the new one too
```

| Antwort | Grund |
| --- | --- |
| `diskpass: the disk is not encrypted` | die Platte ist unverschlüsselt oder noch gesperrt |
| `diskpass: wrong passphrase, nothing changed` | die alte Passphrase ist falsch |
| `diskpass: volume header was changed, nothing changed` | der Header auf der Platte passt nicht zum benutzten Schlüssel |
| `diskpass: no valid volume header, nothing changed` | der Header auf der Platte ist beschädigt |
| `diskpass: device error, nothing changed` | die Platte hat den Header abgelehnt |
| `diskpass: too short, at least 8 bytes`, `diskpass: too long, at most 128 bytes`, `diskpass: the passphrases do not match`, `diskpass: cancelled` | wie bei `encrypt` |

### unlock – Admins

Entsperrt die Platte, die der Start gesperrt gelassen hat (M43): Er fragt
ohne Echo nach der Passphrase, und der Start geht weiter, hängt das
Dateisystem ein und liest Nutzer, Schlüssel und `/etc/access`. Solange die
Platte gesperrt ist, kennt eine Shell nur `unlock`, `poweroff`, `help` und
`version` ([disk.md](disk.md#über-ssh-entsperren)).

```
tamxos:/# unlock
disk passphrase:
unlocking the disk ...
unlock: the disk is unlocked; the boot goes on
```

| Antwort | Grund |
| --- | --- |
| `unlock: wrong passphrase` | die Platte bleibt gesperrt |
| `unlock: the disk is not locked` | die Platte ist unverschlüsselt oder schon offen |
| `the disk is locked: only unlock and poweroff work until it is unlocked` | jeder andere Befehl vor dem Entsperren |

### disks

Listet die Blockgeräte, eine Zeile je Gerät: Name, Art, Größe in
Sektoren und MiB, Modell und Zustand. Jeder Nutzer darf ihn ausführen.

```
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl blank
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK tamxos
```

- Die Namen sind `vd0` für die virtio-Platte, `nvme0` … für
  NVMe-Namespaces und `sd0` … für SATA-Platten; die Arten sind
  `virtio`, `nvme` und `ahci`.
- Das Modell ist `-`, wenn das Gerät keines hat, wie die virtio-Platte.
- Der Zustand ist `root`, `tamxos`, `gpt`, `mbr`, `blank` oder `unknown`
  ([disk.md](disk.md#disks)).
- Ohne jedes Gerät lautet die Antwort `disks: none`.
- Eine Platte, deren Controller einem Gast übergeben ist (`vm start …
  pci`, M62), fehlt, solange der Gast läuft, und erscheint wieder unter
  ihrem alten Namen, wenn der Gast endete.

### install-disk \<dev\> [erase] – Admins

Kopiert das laufende TamXOs – Boot-Bereich, TamFS-Partition und ESP – auf
eine andere Platte und gibt ihr eine eigene Partitionstabelle, sodass die
Maschine über das BIOS und über UEFI von ihr bootet. Das Ziel muss leer
sein; `erase` erlaubt jede Platte außer der Root und überschreibt sie.
[disk.md](disk.md#install-disk-dev-erase) nennt die Sicherheitsregeln.

Von einem Stick (M52b) kopiert er alles außer der TamFS-Partition des
Sticks: Das Ziel bekommt ein leeres TamFS von der Größe dieser Partition
mit dem Einrichtungsblock seines Eigentümers und keinen Stick-Modus.
Ohne Eigentümer aus
[`install-user`](#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)
fragt er zuerst nach einem, wie `install-part`. Von einem installierten
System klont er die Root weiter mit ihren Dateien und Nutzern.

```
tamxos:/# install-disk sd0
install-disk: copying 100 MiB to sd0
install-disk: 10 %
install-disk: 20 %
…
install-disk: 100 %
install-disk: sd0 holds TamXOs; it boots from the BIOS and from UEFI
```

- Die Kopie läuft in Schritten; andere Sitzungen arbeiten weiter,
  antworten aber auf jeden Befehl mit `busy`, bis sie endet, und
  Schreibzugriffe auf die Root-Platte scheitern solange mit einem
  Ein-/Ausgabefehler.
- Schließt sich ihre Sitzung, beendet die Maschine die Kopie und meldet
  das Ergebnis auf der Konsole.

| Antwort | Grund |
| --- | --- |
| `usage: install-disk <dev> [erase]` | kein Gerät, oder ein zweites Wort außer `erase` |
| `install-disk: <dev>: no such device` | `disks` führt es nicht |
| `install-disk: <dev> is the root disk` | die Root kann nicht das Ziel sein |
| `install-disk: <dev> is not blank; add erase to overwrite it` | auf dem Ziel liegt etwas |
| `install-disk: <dev> is too small; it needs N sectors` | das Ziel fasst die Partitionen der Root und die Backup-Tabelle nicht |
| `install-disk: name the owner first: install-user <name> <hash> [encrypt] [ssh] [web] [viewer]` | von einem Stick in einem einmaligen `ssh`, ohne Eigentümer |
| `cancelled, nothing written` | Enter beim Namen des Eigentümers |
| `install-disk: the root disk has no complete GPT with an ESP` | die Root hat keine Partitionen, oder sie sind schwebend |
| `install-disk: a copy is running` | ein anderes `install-disk` ist noch nicht fertig |
| `install-disk: cannot sync the file systems` | TamFS oder die ESP ließen sich vorher nicht ausschreiben |
| `install-disk: device error, stopped; the target is not usable until install-disk runs again` | ein Gerät hat während der Kopie ein Lesen oder Schreiben abgelehnt |

### parts

Listet jede Platte mit ihrer Partitionstabelle und je Partition ihren
Namen, ihre Sektoren, Größe, Typ und was sie enthält, danach die freien
Lücken ab 1 MiB und auf einer MBR-Platte die freien primären Plätze. Es
liest nur. [dualboot.md](dualboot.md) plant damit eine Installation
neben einem anderen System.

```
tamxos:/# parts
sd0 ahci 228936 MiB mbr signature 1a2b3c4d
  sd0p1 2048-466862079 227959 MiB linux active ext4 label "" uuid 0f1e…
  sd0p2 466864126-468860927 975 MiB extended
  sd0p5 466864128-468860927 975 MiB swap swap
  free primary slots: 3 4
ub0 usb 1024 MiB root gpt disk 5c0a…
  ub0p1 34-8191 3 MiB bios-boot unknown
  ub0p2 8192-2021375 983 MiB tamfs unknown
  ub0p3 2021376-2095103 36 MiB esp vfat serial 4a3b-2c1d
```

- Partitionen heißen nach ihrer Platte mit `p` und ihrer Nummer;
  logische Partitionen beginnen bei 5, wie Linux sie zählt.
- Das Dateisystem wird aus den ersten Sektoren der Partition gelesen:
  `ext4` (oder `ext3`, `ext2`) mit Label und UUID, `vfat` mit seiner
  Seriennummer, `swap`, `swap hibernated` für einen Swap mit einem Abbild
  des Ruhezustands, `luks`, `lvm`, `xfs`, `btrfs`, `ntfs`, `bitlocker`
  für ein Volume, das BitLocker verschlüsselt, `tamxos` für einen
  TamXOs-Bootbereich, `empty` oder `unknown`.
- `root` markiert die Platte oder Partition, von der TamXOs läuft.
- Eine Platte, deren Tabelle keinen Sinn ergibt, erscheint als `mbr
  damaged, left alone` oder `gpt unreadable, left alone` und wird nie
  beschrieben.

### install-part \<platte\> \<größe\>|rest [\<partition\>] – Admins

Legt TamXOs in eine freie Lücke einer MBR- oder einer GPT-Platte, neben
das System, das schon darauf ist, während TamXOs vom Live-Stick läuft. Die Größe ist
`512M`, `20G` oder `rest` für die ganze Lücke; die Partition braucht
mindestens 64 MiB. Ohne das letzte Wort zeigt der Befehl nur seinen
Plan; mit dem Namen der neuen Partition als letztem Wort wiederholt,
schreibt er. Bevor er schreibt, fragt er nach dem Eigentümer des
installierten Systems, wenn
[`install-user`](#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)
keinen benannt hat: nach dem Nutzernamen, zweimal nach dem Passwort, ob
verschlüsselt werden soll und welche Fernzugänge offen sein sollen.
Dann läuft er.

```
tamxos:/# install-part sd0 rest
install-part: new partition sd0p3 (slot 3, type 0x7f) at sectors 788480-1835007, 511 MiB: the boot area from this stick, then TamFS, formatted at its first boot
install-part: nothing written; to go ahead, repeat the command with sd0p3 as its last word
tamxos:/# install-part sd0 rest sd0p3
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]:
install-user: bob owns the next install, plain, access ssh
…
install-part: sd0p3 holds TamXOs; add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
```

Er schreibt den Bootbereich des Sticks in die ersten 4 MiB der
Partition, nullt die Enden des TamFS-Teils dahinter, schreibt den
Einrichtungsblock des Eigentümers hinein und trägt die Partition in den
freien Platz von Sektor 0 ein; sonst ändert sich nichts auf der Platte.
Der erste Start des installierten Systems legt `/etc/users` mit dem
Eigentümer als Admin an und fragt nichts außer, wenn Verschlüsselung
gewählt wurde, der neuen Platten-Passphrase.
[dualboot.md](dualboot.md) beschreibt den ganzen Weg.

Auf einer GPT-Platte, der Platte eines PCs, der über UEFI startet, hält
die Partition nur TamFS, und der Loader mit dem Kernel kommt auf die
EFI-Systempartition der Platte:

```
tamxos:/# install-part sd0 rest sd0p4
install-part: new partition sd0p4 (GPT entry 4, TamFS) at sectors 4720640-7864319, 1535 MiB: TamFS, formatted at its first boot; the loader goes to \EFI\TamXOs\TAMXOS.EFI on sd0p1
install-part: sd0p4 holds TamXOs and sd0p1 its loader \EFI\TamXOs\TAMXOS.EFI
install-part: firmware boot entry Boot0004 "TamXOs" is in BootOrder; bootnext 0004 starts it once
install-part: for a UEFI GRUB, add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root 1A2B-3C4D
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
```

Er braucht beide Kopien der GPT intakt und gleich, genau eine
EFI-Systempartition mit FAT32 und noch keine TamFS-Partition. Er
kopiert `/boot/EFI/BOOT/BOOTX64.EFI` des Sticks nach
`\EFI\TamXOs\TAMXOS.EFI` auf diese ESP und liest es zurück, nullt die
Enden der neuen Partition, schreibt ihren Eintrag in die Sicherungs-GPT
und dann in die primäre und legt, wenn TamXOs über UEFI gestartet ist,
den Boot-Eintrag `Boot####` „TamXOs“ der Firmware am Ende von
`BootOrder` an, so dass das System, das bisher zuerst startete, es
weiter tut. Der GRUB-Eintrag findet die ESP über ihre
Volume-Seriennummer.

| Antwort | Grund |
| --- | --- |
| `install-part: no such disk` | `disks` führt sie nicht |
| `install-part: that is the root disk` | TamXOs kann nicht auf die Platte installieren, von der es läuft |
| `install-part: runs only while TamXOs booted from a USB stick` | die Root ist nicht der Live-Stick |
| `install-part: the disk needs a sound MBR partition table` | der MBR ergibt keinen Sinn |
| `install-part: the GPT needs a sound primary and backup copy that match` | eine Kopie der GPT ist beschädigt, oder die beiden unterscheiden sich |
| `install-part: the disk needs exactly one EFI system partition` | eine GPT-Platte ohne ESP oder mit mehreren |
| `install-part: the EFI system partition is not FAT32; nothing written` | die ESP ist FAT16 oder lässt sich nicht einhängen |
| `install-part: the disk already holds a TamFS partition` | TamXOs ist schon auf dieser GPT-Platte |
| `install-part: the stick has no loader in /boot/EFI/BOOT/BOOTX64.EFI; write a newer stick` | der ESP des Sticks fehlt der Loader |
| `install-part: the EFI system partition has too little free space for the loader; nothing written` | die ESP ist voll |
| `install-part: cannot write the loader to the EFI system partition; check it in the other system` | das Schreiben des Loaders oder sein Zurücklesen ist gescheitert |
| `install-part: no free entry in the GPT` | alle Einträge der GPT sind belegt |
| `install-part: no free primary slot in the MBR` | alle vier primären Einträge sind belegt |
| `install-part: no free gap of that size; parts lists the gaps` | keine Lücke fasst die Größe |
| `install-part: the partition needs at least 64 MiB` | die Größe ist zu klein |
| `install-part: the stick's boot area cannot boot from a partition; write a newer stick` | der Stick wurde vor M24 geschrieben |
| `install-part: nothing written; the last word must be <part>` | die Bestätigung nennt eine andere Partition |
| `install-part: name the owner first: install-user <name> <hash> [encrypt] [ssh] [web] [viewer]` | ein einmaliges `ssh` ohne Eigentümer; dort lässt sich kein Passwort abfragen |
| `cancelled, nothing written` | Enter beim Namen des Eigentümers |
| `install-part: device error; the disk was changed, check it with parts` | ein Schreiben oder sein Zurücklesen ist gescheitert |

### install-user [\<name\> [\<hash\>] [encrypt] [ssh] [web] [viewer] [none]] – Admins

Benennt den Eigentümer der nächsten Installation von einem Stick (M52b):
den Admin des installierten Systems, mit dem Nutzernamen, dem Passwort,
der Wahl der Verschlüsselung und den Fernzugängen, nach denen
`install-part` und `install-disk` sonst fragen. Ohne Argumente zeigt er
den Eigentümer. Mit einem Namen und einem PBKDF2-Hash-String
(`pbkdf2-sha256$<iterations>$<salt>$<hash>`,
[users.md](users.md#passwörter)) setzt er ihn sofort, für Skripte und
ein einmaliges `ssh`; mit nur einem Namen fragt er zweimal nach dem
Passwort, dann nach der Verschlüsselung und dem Fernzugang. Der Name hat
1 bis 16 Bytes aus `a`–`z`, `0`–`9`, `_` und `-` und beginnt mit einem
Buchstaben. `encrypt` lässt das installierte System beim ersten Start
nach einer neuen Platten-Passphrase fragen; `ssh`, `web` und `viewer`
nennen die Zugänge, die dort lauschen, `none` schließt alle, und ohne
eines davon öffnet nur SSH.

```
tamxos:/# install-user
install-user: no owner yet; an install from a stick asks for one
tamxos:/# install-user bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: y
remote access of the installed system, s w v or none [s]: s w
install-user: bob owns the next install, encrypted, access ssh web
tamxos:/# install-user bob pbkdf2-sha256$40000$<salt>$<hash> ssh
install-user: bob owns the next install, plain, access ssh
```

Die Installation schreibt den Namen, den Hash (nie das Passwort), die
Wahl und `/etc/keymap`, `/etc/timezone`, `/etc/hostname` und
`/etc/screen` der Sitzung als Einrichtungsblock in den neuen
TamFS-Bereich; der erste Start des installierten Systems liest und
löscht ihn. Die Nutzer des Sticks selbst ändern sich nicht.

| Antwort | Grund |
| --- | --- |
| `install-user: invalid user name` | nicht 1 bis 16 Bytes aus `a`–`z`, `0`–`9`, `_` und `-`, beginnend mit einem Buchstaben |
| `install-user: invalid hash` | der Hash-String ist fehlerhaft |
| `install-user: a password needs an interactive session; give a hash string instead` | ein Name ohne Hash in einem einmaligen `ssh` |
| `install-user: <wort>: not a hash string, encrypt, ssh, web, viewer or none` | ein unbekanntes Wort |

### stick [persist|user|live erase] – Admins

Zeigt die Art des Sticks, von dem TamXOs läuft (M52b): einen Live-Stick,
dessen Sitzung im RAM lebt, oder einen beständigen, dessen Sitzung auf
der TamFS-Partition des Sticks lebt ([stick.md](stick.md)). Ansehen darf
jeder; die Änderungen sind Admins vorbehalten.

```
tamxos:/# stick
stick: live, the session lives in RAM: 12 MiB of up to 983 MiB
```

Während ein wieder live gemachter Stick seine Partition löscht, endet
die Zeile mit `, wiping the stick's partition, <p>%`. Auf einem
beständigen Stick lautet die Antwort `stick: persistent, the session
lives on the stick`.

- `stick persist` (nur Live-Stick) fragt nach einem Nutzernamen und
  zweimal nach dem Passwort, gibt beides dem Admin des Sticks, kopiert
  die Sitzung aus dem RAM auf den Stick, und die Sitzung geht dort
  weiter. Von da an verlangt die Konsole diese Anmeldung. Für Skripte
  nimmt `stick persist <name> <hash>` stattdessen einen Hash-String.
- `stick user [<name> <hash>]` (nur beständiger Stick) gibt dem Admin
  Namen und Passwort auf dieselbe Weise, ohne Kopie.
- `stick live erase` (nur beständiger Stick) macht den nächsten Start
  live; er löscht die TamFS-Partition des Sticks im Hintergrund
  (`kernel: wiping the stick's TamFS partition`, am Ende `kernel: the
  stick's TamFS partition is wiped, the stick is live`). Jede Datei und
  jeder Nutzer auf dem Stick geht verloren. `stick live` allein erklärt
  das nur.

```
tamxos:/# stick persist
user name of the stick's admin (Enter to stop): bob
password for bob:
retype new password:
stick: persistent; the session goes on on the stick, and bob logs in with the password from now on
tamxos:/# stick user bob pbkdf2-sha256$40000$<salt>$<hash>
stick: bob is the stick's admin and logs in with the password
tamxos:/# stick live erase
stick: live from the next start, which wipes the TamFS partition
```

| Antwort | Grund |
| --- | --- |
| `stick: not running from a stick of M52b or later` | ein installiertes System, ein Container oder ein älterer Stick |
| `stick: the stick is persistent already` | `stick persist` auf einem beständigen Stick |
| `stick: the stick is live already` | `stick live` auf einem Live-Stick |
| `stick: only a persistent stick keeps a user; use stick persist` | `stick user` auf einem Live-Stick |
| `stick: busy: the stick's partition is being wiped or holds an unfinished shrink` | `stick persist`, während das Löschen läuft oder dort das Undo-Protokoll eines Verkleinerns wartet |
| `stick: give a user name and a hash string, or neither to be asked` | ein Name ohne gültigen Hash, oder ein ungültiger Name |
| `stick: a password needs an interactive session; give a user name and a hash string` | `stick persist` oder `stick user` ohne Argumente in einem einmaligen `ssh` |
| `stick: cannot write the session onto the stick, it stays live` | die Kopie ist gescheitert |
| `stick: cannot write the stick's mode` | der Stick hat das Schreiben seiner Kennung verweigert |
| `usage: stick [persist\|user [<name> <hash>]\|live erase]` | ein anderes Wort |

### ext4 info \<partition\>

Liest ein ganzes ext4-Dateisystem und schreibt nichts: den Superblock,
jeden Gruppendeskriptor und jede Bitmap, jeden benutzten Inode mit seinen
Blöcken, jeden Verzeichnisblock, das Journal und die Orphan-Datei. Er
prüft jede Prüfsumme und dass jeder Block genau einem Besitzer gehört,
und sagt, wie klein `shrink` die Partition machen kann. Auf einer großen
Platte dauert das eine Weile; die Phasen werden beim Beginn ausgegeben.

```
tamxos:/# ext4 info sd0p1
ext4: reading every inode, directory and bitmap; nothing is written
ext4: checking inodes and their blocks
…
ext4 sd0p1: label "debian" uuid 0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0
  features: has_journal ext_attr resize_inode dir_index orphan_file filetype extent 64bit flex_bg metadata_csum_seed sparse_super large_file huge_file dir_nlink extra_isize metadata_csum
  4096-byte blocks, 1780 groups of 32768 blocks, flex groups of 16, 256-byte inodes
  state clean, last mounted at "/" on 2026-10-20 18:02 UTC, written 2026-10-20 18:40 UTC
  size 222464 MiB, used 17204 MiB (3601 MiB of it group metadata), 312345 of 14581760 inodes in use
  journal: inode 8, empty
  orphan file: inode 12, empty
  check: every checksum matches and every block has one owner
  smallest size: 22528 MiB, in steps of 2048 MiB
  shrink: possible
```

Die kleinste Größe lässt ein Zehntel der benutzten Blöcke und Inodes
frei.

| Antwort | Grund |
| --- | --- |
| `ext4: no such partition; parts lists them` | die Platte hat keine Partition mit dieser Nummer |
| `ext4 <part>: no ext2, ext3 or ext4 file system` | die Partition enthält etwas anderes |
| `  check: feature <name> is not supported` | das Dateisystem nutzt ein Merkmal, das die Prüfung nicht lesen kann: `meta_bg`, `bigalloc`, `inline_data`, `encrypt`, `casefold`, `quota`, `project`, `verity`, `sparse_super2`, `mmp`, `fast_commit` oder eine andere Blockgröße als 4096 |
| `  check: the journal needs recovery: …` | Linux wurde nicht sauber heruntergefahren oder hat es eingehängt; einmal starten und herunterfahren |
| `  check: <Block, Inode oder Gruppe>: …` | eine Prüfsumme oder ein Besitzer stimmt nicht; in Linux `e2fsck` laufen lassen |
| `  shrink: refused, the journal is not empty; …` | das Journal enthält noch Einträge |

### ntfs info \<partition\>

Liest ein ganzes NTFS-Volume und schreibt nichts: jeden Record der MFT
mit den Runs seiner Attribute, und `$Bitmap`. Er prüft, dass jeder
Cluster genau einer Datei gehört und dass `$Bitmap` dasselbe sagt, und
sagt, wie klein `shrink` die Partition machen kann. Auf einer großen
Platte dauert das eine Weile; jedes Zehntel der Records wird gemeldet.

```
tamxos:/# ntfs info nvme0p1
ntfs: reading every record and the bitmap; nothing is written
ntfs: checking the records, 10 %
…
ntfs nvme0p1: label "WINDOWS", 4096-byte clusters, 1024-byte records
  size 254 MiB, used 103 MiB, 60 of 128 records in use
  state: clean
  check: every cluster has one owner and $Bitmap agrees
  smallest size: 109 MiB, in whole MiB
  shrink: possible
```

Die kleinste Größe lässt ein Zwanzigstel der benutzten Cluster frei; ein
fragmentiertes Volume kann etwas mehr brauchen.

| Antwort | Grund |
| --- | --- |
| `ntfs: no such partition; parts lists them` | die Platte hat keine Partition mit dieser Nummer |
| `ntfs <part>: no NTFS file system` | die Partition enthält etwas anderes; ein BitLocker-Volume erscheint in `parts` als `bitlocker` |
| `  state: hibernated or fast startup; shut Windows down fully` | `hiberfil.sys` enthält ein Speicherabbild; den Schnellstart abschalten oder mit gehaltener Shift-Taste herunterfahren, dann noch einmal |
| `  state: dirty; let Windows check the volume` | Windows hat das Volume nicht sauber heruntergefahren |
| `  check: cluster <n>: $Bitmap and the files disagree; …` | das Volume ist inkonsistent; in Windows `chkdsk /f` laufen lassen |
| `  check: cluster <n> has two owners; …` | dasselbe |
| `  shrink: refused, <Grund>` | der Zustand oben verbietet ein Verkleinern |

### shrink \<partition\> \<größe\> [\<partition\>] – Admins

Verkleinert eine ext4- oder eine NTFS-Partition einer MBR- oder einer
GPT-Platte, so dass ihr eine freie Lücke für `install-part` folgt. Er
läuft nur, während TamXOs vom Live-Stick gebootet hat, nur auf einer
primären MBR-Partition oder einer GPT-Partition und nie auf der
Root-Platte. Die Größe ist die neue Größe der Partition, `512M` oder
`20G`; eine ext4-Partition wird auf ganze Flex-Gruppen abgerundet, eine
NTFS-Partition auf ganze MiB. Ohne das letzte Wort zeigt der Befehl nur
seinen Plan; mit dem Namen der Partition als letztem Wort wiederholt,
arbeitet er. Für ext4:

1. Er prüft das ganze Dateisystem wie `ext4 info` und plant, wohin jeder
   Inode und jeder Block hinter dem neuen Ende kommt. Geschrieben wird
   noch nichts.
2. Er kopiert diese Blöcke in freie Plätze vor dem neuen Ende und liest
   sie zurück. Das Dateisystem ist noch unverändert.
3. Er schreibt die Metadaten neu: Inodes unter ihren neuen Nummern,
   Extent-Bäume, Verzeichniseinträge, Attributblöcke, das Journal, den
   Resize-Inode, Bitmaps, Gruppendeskriptoren und Superblöcke. Bevor ein
   Block überschrieben wird, kommt sein alter Inhalt ins Undo-Log
   `/var/shrink/<part>.log` auf dem Stick.
4. Er prüft das neue Dateisystem von Grund auf und kürzt dann den
   Eintrag der Partition in Sektor 0, auf einer GPT-Platte in der
   Sicherungs- und dann der primären Tabelle, protokolliert wie der
   Rest.

```
tamxos:/# shrink sd0p1 60G
shrink: sd0p1 from 222464 MiB to 61440 MiB, in whole steps of 2048 MiB; a free gap follows it
shrink: nothing written; to check and shrink, repeat the command with sd0p1 as its last word
tamxos:/# shrink sd0p1 60G sd0p1
…
shrink: copying 100 % of 4012 MiB into free places below the new end
shrink: rewriting the metadata, every old block into the undo log first
…
shrink: sd0p1 is now 61440 MiB and checks out; the free gap behind it takes TamXOs with install-part
```

Besteht das neue Dateisystem die Prüfung nicht, holt das Undo-Log das
alte sofort zurück. Hält die Maschine während Schritt 3 an, meldet der
nächste Start `shrink: unfinished on <part>, run shrink undo <part>`, und
die Platte nimmt bis dahin weder `shrink` noch `install-part` an.
[dualboot.md](dualboot.md) beschreibt den ganzen Weg.

Für NTFS sind die Schritte dieselben mit den Teilen des Volumes: die
Prüfung ist die von `ntfs info`; die Cluster hinter dem neuen Ende
werden in freie Cluster darunter kopiert, in einem Stück, wo es eines
gibt, sonst in Stücken; das Neuschreiben ändert die Run-Listen der
verschobenen Dateien, `$Bitmap`, `$BadClus`, den Bootsektor und sein
Backup am neuen Ende, das Volume währenddessen als dirty und danach als
sauber markiert, so dass Windows es nicht prüfen muss; dann wird das
Volume in seiner neuen Größe noch einmal geprüft.

```
tamxos:/# shrink nvme0p1 120M
shrink: nvme0p1 (ntfs) from 254 MiB to 120 MiB, in whole MiB; a free gap follows it
shrink: nothing written; to check and shrink, repeat the command with nvme0p1 as its last word
tamxos:/# shrink nvme0p1 120M nvme0p1
…
shrink: copying 100 % of 38 MiB into free clusters below the new end
shrink: rewriting the run lists, the bitmap and the boot sectors, every old sector into the undo log first
…
shrink: nvme0p1 is now 120 MiB and checks out; the free gap behind it takes TamXOs with install-part
```

| Antwort | Grund |
| --- | --- |
| `shrink: runs only while TamXOs booted from a USB stick` | die Root ist nicht der Live-Stick |
| `shrink: a logical partition cannot be shrunk; only a primary MBR partition or a GPT partition` | eine logische Partition |
| `shrink: a swap on this disk holds a hibernation image; …` | Linux ist im Ruhezustand; starten und herunterfahren |
| `shrink: unfinished on <part>, run shrink undo <part>` | ein früheres Verkleinern hielt mittendrin an |
| `shrink: the new size is not smaller than the file system` | auf Flex-Gruppen oder ganze MiB gerundet wäre nichts gewonnen |
| `shrink: the smallest size is <n> MiB` | die Daten passen nicht in die neue Größe (ext4) |
| `shrink: the data does not fit below the new end; the smallest size is about <n> MiB` | dasselbe für NTFS |
| `shrink: Windows is hibernated or has fast startup on; shut it down fully` | `hiberfil.sys` enthält ein Speicherabbild |
| `shrink: Windows did not shut the volume down cleanly; …` | das Dirty-Flag ist gesetzt; Windows das Volume prüfen lassen |
| `shrink: record <n>: no room for the run list of a moved file; defragment it in Windows first` | eine Datei liegt in so vielen Stücken, dass ihr Record kein weiteres aufnimmt |
| `shrink: the MFT or its mirror cannot be moved in one piece; …` | kein freier Run unter dem neuen Ende ist lang genug für sie |
| `shrink: <Grund>` und `shrink: nothing on <part> was changed` | die Prüfung oder der Plan lehnte ab; `ext4 info` oder `ntfs info` sagt mehr |
| `shrink: the result did not check out (…); the old file system is back` | das Undo-Log hat alles zurückgeholt |
| `shrink: cannot write the undo log to /var/shrink on the stick` | das Dateisystem des Sticks ist voll oder nicht eingehängt |

### shrink undo \<partition\> – Admins

Schreibt den alten Inhalt jedes Blocks zurück, den ein unterbrochenes
Verkleinern neu geschrieben hat, den neuesten zuerst, aus
`/var/shrink/<part>.log`. Das Dateisystem ist danach genau wie vor dem
Verkleinern; Blöcke, in die es kopiert hat, bleiben frei.

```
tamxos:/# shrink undo sd0p1
shrink: sd0p1 is back as it was before the shrink
```

| Antwort | Grund |
| --- | --- |
| `shrink: no undo log for that partition` | von diesem Stick lief kein Verkleinern der Partition |
| `shrink: nothing to undo; that shrink stopped before it changed the disk` | es hielt während der Prüfung oder des Kopierens an |
| `shrink: that shrink finished; there is nothing to undo` | das Verkleinern ist gut ausgegangen |
| `shrink: already undone` | `shrink undo` lief schon |
| `shrink: the undo log belongs to another disk or partition` | die Signatur der Platte oder der Anfang der Partition weichen ab |

### bootnext [\<eintrag\>] – Admins

Listet die Boot-Einträge der Firmware oder setzt `BootNext`, so dass der
nächste Start den Eintrag einmal bootet; die Firmware löscht `BootNext`
danach wieder. Er braucht einen Start über UEFI. Die Liste zeigt
`BootOrder`, `BootNext`, wenn es gesetzt ist, und jeden `Boot####` mit
`*`, wenn er aktiv ist. Zum Auflisten braucht es keine Admin-Rechte.

```
tamxos:/# bootnext
BootOrder: 0001 0000 0002 0004
Boot0000 * UiApp
Boot0001 * UEFI QEMU HARDDISK QM00005
Boot0002 * EFI Internal Shell
Boot0004 * TamXOs
tamxos:/# bootnext 0004
bootnext: the next start boots Boot0004 once
```

`install-part` legt den Eintrag „TamXOs“ auf einer GPT-Platte an. Um
einmal zum anderen System zurückzukehren, gib dessen Nummer an.

| Antwort | Grund |
| --- | --- |
| `bootnext: needs a start through UEFI with its runtime services` | TamXOs ist über das BIOS gestartet |
| `bootnext: no entry Boot<n>, or the firmware refused BootNext` | kein solcher Eintrag, oder die Variable ließ sich nicht setzen |
| `usage: bootnext [<entry>], the entry as four hex digits like 0003` | der Eintrag ist keine vier Hex-Ziffern |

### mount [\<partition\> [\<name\>] [keep]]

Zeigt Partitionen anderer Systeme unter `/mnt/<name>`: ext4 zum Lesen
und Schreiben, zum Beispiel Debians Root neben TamXOs, ext2 und ext3
schreibgeschützt, FAT32 und exFAT zum Lesen und Schreiben, zum Beispiel
einen USB-Stick, und NTFS zum Lesen und Schreiben, zum Beispiel die
Windows-Partition eines PCs. Bis zu vier zugleich.

Ohne Argument listet `mount` die Mounts; das darf jeder fragen. Für
einen Admin listet er danach jede Partition mit ext2, ext3, ext4, FAT32,
exFAT oder NTFS und fragt in einer interaktiven Sitzung, welche eingehängt werden
soll, unter welchem Namen und ob bei jedem Start wieder. Enter bei der
ersten Frage hört auf, Strg-C bei jeder.

```
tamxos:/# mount
mount: nothing mounted under /mnt
partitions:
   1  nvme0p1 fat32  255 MiB  "STICK"
   2  sd0p1   ext4  2048 MiB  "debian"
number to mount (Enter to stop): 2
name under /mnt [debian]:
mount it again at every boot? [y/N]: y
mount: sd0p1 at /mnt/debian, read-write
mount: kept in /etc/mounts, mounted again at every boot
tamxos:/# ls /mnt/debian/home/user
notes.txt 16
data/
…
4 entries
```

`mount <partition> [<name>] [keep]` macht dasselbe in einer Zeile, für
Skripte und für `ssh host "mount sd0p1 debian keep"`. Ohne Namen nimmt
der Mount das Label des Dateisystems in Kleinbuchstaben, sonst den Namen
der Partition.

```
tamxos:/# mount nvme0p1 stick
mount: nvme0p1 at /mnt/stick, read-write
tamxos:/# mount
  /mnt/debian  sd0p1  ext4, read-write, at every boot
  /mnt/stick  nvme0p1  fat32, read-write
…
```

- `ls`, `ls -l`, `cat`, `hexdump` und `cp` wirken unter `/mnt`; auf
  einem ext4-Mount, den TamXOs beschreibt, und auf einem FAT32-Mount
  auch `write`, `mkdir`, `rmdir` und `rm`, auf FAT32 mit langen Namen
  wie unter [`/boot`](#die-efi-systempartition-boot). `ls
  /mnt` listet die Mounts. Die Liste eines ext-Mounts zeigt `name größe`
  für eine Datei, `name/` für ein Verzeichnis, `name -> ziel` für einen
  symbolischen Link und `name ?` für ein Gerät, eine Pipe oder einen
  Socket.
- Nur Admins lesen oder schreiben unter `/mnt`, denn die Dateien tragen
  die Besitzer und Rechte des anderen Systems, die TamXOs nicht
  anwendet.
- Auf ext4 ist jede Änderung eine Transaktion über das eigene Journal
  des Dateisystems: Nach einem Stromausfall setzt Linux, `e2fsck` oder
  das nächste `mount` in TamXOs sie ganz ein oder verwirft sie. Neue
  Dateien bekommen die Bits 644 und Verzeichnisse 755, mit Besitzer und
  Gruppe des Verzeichnisses, in dem sie entstehen, so dass eine nach
  `/home/<nutzer>` kopierte Datei diesem Nutzer gehört.
- TamXOs beschreibt nur ext4 mit Blöcken von 4096 Byte, Extents,
  `metadata_csum` und einem Journal, wenn Linux es sauber
  heruntergefahren hat. Ein Mount, den es nicht beschreibt, sagt warum,
  zum Beispiel `read-only, Linux has it mounted or hibernated, or did
  not shut down cleanly`, und `write`, `mkdir`, `rmdir`, `rm` und ein
  `cp` darauf antworten dasselbe. ext2 und ext3 bleiben
  schreibgeschützt. Dateien mit Inline-Daten, Verschlüsselung,
  Blockzuordnung oder dem Flag immutable werden nicht verändert. Befehle,
  die nur auf TamFS wirken, etwa `mv` oder `chmod`, antworten `/mnt is
  not supported here`; `cd` wechselt in einen Mount. Symbolische Links werden gezeigt, nicht verfolgt.
- `keep` schreibt den Mount nach `/etc/mounts`, eine Zeile je Mount mit
  seinem Namen, `ext` oder `fat` und der UUID oder Seriennummer des
  Dateisystems, so dass der Start die Partition auch dann wiederfindet,
  wenn die Platten anders nummeriert sind. Das Boot-Log nennt jeden
  (`mounts: /mnt/debian from sd0p1`). Ein später eingesteckter USB-Stick
  wird eingehängt, wenn er dort steht, und ein abgezogener nimmt seinen
  Mount mit.
- Solange nichts eingehängt ist, ist `/mnt` ein gewöhnlicher Pfad in
  TamFS.
- `shrink` lehnt eine eingehängte Partition ab und `install-part` eine
  EFI-Systempartition, die unter `/mnt` hängt. `/boot` wird nicht
  angeboten: Es ist schon eingehängt.
- Der ext-Leser prüft die Prüfsumme jedes Inodes, wenn das Dateisystem
  `metadata_csum` hat, und antwortet `the file system is damaged here`,
  wenn eine nicht passt. Dateien mit Inline-Daten oder Verschlüsselung
  antworten `not supported on this file system`.
- Wurde Linux nicht sauber heruntergefahren, kann sein Journal noch
  Änderungen enthalten; `mount` sagt das, und die Dateien zeigen den
  Stand davor.
- Auf NTFS passen Namen ohne Groß- und Kleinschreibung, wie in Windows,
  und erscheinen mit ihren Umlauten; die Systemdateien wie `$MFT` werden
  weggelassen, und ein symbolischer Link oder eine Junction erscheint als
  `name -> ziel`. Dateien, die NTFS komprimiert, und Dateien, die
  CompactOS gepackt hat, lesen sich wie alle anderen; Dateien, die NTFS
  verschlüsselt, und Dateien, die OneDrive hinter einem Reparse-Punkt
  hält, antworten `not supported on this file system`.
- Ist Windows im Ruhezustand oder wurde mit Schnellstart beendet (die
  Voreinstellung von Windows 10 und 11), oder wurde es nicht sauber
  heruntergefahren, sagt `mount` das, Dateien können einen älteren Stand
  zeigen, und die Partition bleibt schreibgeschützt: `read-only, Windows
  is hibernated or uses fast startup; shut it down fully first` oder
  `read-only, Windows did not shut down cleanly; run chkdsk in Windows
  first`. Windows starten und ganz herunterfahren (Umschalt und
  Herunterfahren, oder `shutdown /s /t 0`), oder dort `chkdsk` laufen
  lassen, und neu einhängen.
- Auf einer NTFS-Partition, die Windows sauber hinterlassen hat,
  arbeiten `cp`, `cp -r`, `write`, `mkdir`, `rmdir`, `rm` und `mv` wie
  auf den anderen Volumes. Namen, die Windows ablehnt, antworten
  `invalid name for Windows`: `\ / : * ? " < > |`, ein Punkt oder
  Leerzeichen am Ende und Gerätenamen wie `CON` oder `COM1`. Neue
  Dateien bekommen
  keinen kurzen 8.3-Namen. Dateien mit mehreren harten Links werden
  nicht ersetzt, verschoben oder gelöscht. Während eine Änderung läuft,
  ist das Volume als fehlerhaft markiert, damit Windows es prüft, falls
  TamXOs mittendrin anhält.
- Auf exFAT passen Namen ohne Groß- und Kleinschreibung über die eigene
  Großschreibtabelle des Volumes, Umlaute eingeschlossen, und jede
  Änderung hält die Prüfsummen ihrer Einträge; während eine Änderung
  läuft, ist das Volume als dirty markiert, wie Windows es macht.
- **Grenzen:** FAT16 und FAT12 werden noch nicht gelesen.

| Antwort | Grund |
| --- | --- |
| `mount: nothing mounted under /mnt` | ohne Argument gefragt, und nichts ist eingehängt |
| `mount: no partition holds ext2, ext3, ext4, FAT32, exFAT or NTFS` | keine Platte hat eine Partition, die ein Mount zeigen kann |
| `mount: <part> holds no ext2, ext3, ext4, FAT32, exFAT or NTFS file system; mount lists the partitions that do` | ein anderes Dateisystem, keins, oder keine solche Partition |
| `mount: <part> is mounted already at /mnt/<name>` | jede Partition wird einmal eingehängt |
| `mount: /mnt/<name> is taken` | ein anderer Mount hat diesen Namen |
| `mount: a name has 1 to 24 letters, digits, - _ or .` | der Name hat andere Zeichen |
| `mount: four mounts already; umount one first` | die Tabelle ist voll |
| `mount: the file system uses compression, an external journal, meta_bg or dirdata, which the reader cannot follow` | eine Funktion, die der ext-Leser nicht kennt |
| `mount: the superblock does not fit this partition` | Größen, die keinen Sinn ergeben |
| `mount: the root directory cannot be read` | das Lesen des ersten Inodes ist gescheitert |
| `mount: the FAT32 volume does not mount; check it in the other system` | der FAT32-Bootsektor ergibt keinen Sinn |
| `mount: its journal holds changes that are not in place yet; files may show an older state` | Linux wurde nicht sauber heruntergefahren |
| `mount: /etc/mounts could not be written; mounted until the next boot only` | kein TamFS, oder es ist voll |
| `mount: a check or shrink is running` | `ext4 info` oder `shrink` läuft in einer Shell |
| `permission denied` | ein Pfad unter `/mnt` für einen Nutzer, der kein Admin ist |

### umount \<name\> – Admins

Nimmt einen Mount von `/mnt` weg, angegeben mit seinem Namen, seinem
Pfad oder seiner Partition, und streicht ihn aus `/etc/mounts`. Ein
FAT32-Volume wird vorher zurückgeschrieben. Ohne Argument nimmt er den
einzigen Mount, den es gibt.

```
tamxos:/# umount debian
umount: /mnt/debian taken away, no longer mounted at boot
```

`umount: a copy to it is running` antwortet, solange `cp` auf den Mount
schreibt.

## Der Compiler

Der Kernel enthält den TamXL-Compiler, und diese Befehle führen ihn auf
Dateien der Platte aus. Sie lesen die Quellen mit den eigenen Rechten, eine
Datei, die man nicht lesen darf, wird also als `cannot read <file>`
gemeldet. Ein Übersetzungsfehler wird als `<file>:<line>: <message>`
ausgegeben. In den Beispielen steht `N` für Zahlen, die vom Programm und von
der Kernel-Version abhängen.
[tooling.md](../language/tooling.md#der-compiler-auf-tamxos) beschreibt die
Befehle vollständig, der [Kurs](../course/README.md) lehrt die Sprache.

### parse \<file\>

Zerlegt ein Programm und alles, was es benutzt, lexikalisch und parst es.

```
tamxos:/# parse course/01-first-program.tmxl
parsed 1 files: N tokens, N nodes, 0 records, 0 consts, 0 statics, 1 procs
```

### check [--target aarch64] \<file\>

Parst ein Programm und prüft seine Typen; es braucht ein `kmain`. Mit
`--target aarch64` prüft es das Programm für aarch64, erzeugt seinen
AArch64-Code wie `tamxlc check --target aarch64` und gibt die Größe des
Codes und einen Hash des Images aus, den `scripts/cross-selfhost-test.ps1`
mit dem des Seeds vergleicht.

```
tamxos:/# check course/01-first-program.tmxl
checked: 1 procedures, 6 statics, 0 trust casts
tamxos:/# check --target aarch64 course/01-first-program.tmxl
checked for aarch64: 1 procedures, 6 statics, text N bytes, 0 trust casts, image N
```

### build \<manifest\>

Baut ein ganzes Disk-Image aus einem Manifest wie `tamxos.toml`: Boot-Code
und Kernel. Die Quellen werden relativ zum Manifest gefunden; das Image wird
unter dem Namen in `image.out` des Manifests geschrieben, relativ zum
Arbeitsverzeichnis; `tam`, dessen Home `/` ist, bekommt `/tamxos.img`.

```
tamxos:/# build tamxos.toml
kernel: N procedures, N statics, text N bytes, blob N bytes, bss N bytes, N trust casts
checker: N frame@ pointers handed to mem@ parameters
wrote tamxos.img (686592 bytes: stage1 512, stage2 8 sectors, kernel 1299 sectors) and tamxos.efi (669696 bytes)
```

Ein Nutzer ohne Schreibrecht auf `/` bekommt `cannot write tamxos.img`.

Ein Manifest mit `[kernel] target = "aarch64"` wie `tamxos-arm.toml`
baut das Image für ARM: den Lader und den Kernel, den die Maschine
`virt` von QEMU mit `-kernel` startet (M88a). Seine Zeile lautet
`wrote tamxos-arm.img (N bytes: loader 12288 bytes, kernel N bytes)`;
`install` lehnt ein solches Image ab, weil ihm die Boot-Signatur
fehlt. In QEMU startet der ARM-Kernel bis zu dieser Shell auf der
seriellen Schnittstelle (M89a): Ohne Platte gehen die Dateien auf eine
RAM-Platte, die Sitzung öffnet sich als tam ohne Passwort oder mit einer
Anmeldung, solange tam eines hat, und `machine` antwortet `firmware:
device tree`. Programme, mit `append` geschrieben, starten und laufen
wie auf x86 (M89b), auf jedem Kern, den PSCI startet (M89c). Die
PCIe-Geräte von QEMU arbeiten wie auf x86 (M90a): eine virtio-Platte,
die TamXOs formatiert, wenn sie leer ist, virtio-net oder e1000 mit SSH
und den Schlüsseln aus fw_cfg, der Desktop auf `-device ramfb` und eine
USB-Tastatur und ein Tablet an `-device qemu-xhci`. `tamxos-pi.toml`
baut denselben Kernel für den Raspberry Pi 400, der von der SD-Karte von
`tamxlc sdcard` startet und seine Dateien dort behält ([pi.md](pi.md),
M91a, M92).

Seit M53 läuft ein Build auf einem eigenen Kern, wenn die Maschine einen
frei hat (`cores` zeigt ihn als `job`), sodass Netz, Desktop und die anderen
Sitzungen derweil weiterlaufen; der Befehl antwortet, wenn der Build endet.
Währenddessen antwortet jedes andere Übersetzen – `parse`, `check`, `run`,
`test`, `start`, ein vom Desktop gestartetes Programm – mit `the compiler
is busy with a build on another core`; nach dem Build geht es wieder.

### install \<image\> – Admins

Kopiert ein Disk-Image in den Boot-Bereich am Anfang der Platte. Der laufende
Kernel läuft weiter; der nächste Start startet den installierten.

```
tamxos:/# install tamxos.img
installed tamxos.img: 1308 sectors; the next boot runs it
installed tamxos.efi to /boot/EFI/BOOT/BOOTX64.EFI
```

Auf einer Platte mit Partitionstabelle kommt Sektor 0 des Images ohne
seinen Partitionsbereich hinein, und die Tabelle in den Sektoren 1–33
bleibt. Liegt neben dem Image eine Datei mit seinem Stamm und `.efi`
(`build` schreibt `tamxos.efi` neben `tamxos.img`), kopiert `install` sie
als UEFI-Loader auf die ESP und meldet die zweite Zeile; ohne eine solche
Datei fehlt die Zeile. Scheitert die Kopie, etwa ohne eingehängte ESP,
lautet die zweite Zeile `install: could not copy tamxos.efi to
/boot/EFI/BOOT/BOOTX64.EFI`, und der Boot-Bereich ist trotzdem
installiert.

Auf einer Platte, die TamXOs über ihre ESP mit einem anderen System
teilt (eine GPT-Platte, die `install-part` eingerichtet hat), gehören die
Bootsektoren dem anderen System: `install` kopiert dann nur die `.efi`
neben dem Image nach `/boot/EFI/TamXOs/TAMXOS.EFI` und antwortet
`install: the disk is shared, so only the loader changed; the next boot
runs it`. Ohne diese Datei antwortet er `install failed: the disk is
shared, so install only copies the loader; it needs the .efi next to the
image`.

Fehler: `install: <image>: <reason>`, wenn die Datei sich nicht lesen lässt,
`install failed: the image must be 512 bytes to 4 MiB`, `install failed: no
55 AA boot signature`, `install failed: cannot read the image`, `install
failed: cannot write the boot area`, `install failed: the image has the
old layout and the disk a GPT` (ein Image von vor M19).

Nie das Image eines Kernels von vor M19 auf einer Platte installieren, die
ein neuerer Kernel umgewandelt hat: Einer von vor M17 kennt TamFS 3 und
das verschlüsselte Volume nicht und formatiert die Platte beim Start,
einer von vor M19 kennt die Partitionstabelle nicht
([disk.md](disk.md#nur-leere-platten-werden-formatiert)).

### run \<file\>

Übersetzt ein Programm im eingeschränkten Modus und führt es im Kernel auf
einem eigenen Stack aus, mit abgefangenen Faults und einer Grenze von 10
Sekunden. Jeder Nutzer darf Programme ausführen; die Ausgabe von `sys.write`
geht an die Sitzung.

```
tamxos:/# run course/01-first-program.tmxl
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

Statt `result: N` kann die letzte Zeile `fault: #PF at 0x… (address
0x…)`, `fault: bounds at 0x…`, `fault: index 7 out of range 4 at
prog.tmxl:12` (ein Index hinter einem Array, M42) oder `timeout after 10 s`
lauten.

### test \<file\> – Admins

Wie `run`, aber ohne die Einschränkungen geprüft: für die Tests des Kernels
selbst, die `trust` und Hardwarezugriff benutzen. Solcher Code kann alles,
was der Kernel kann, daher dürfen ihn nur Admins ausführen.

## Programme

Programme auf der Platte laufen als Prozesse (ADR 0049): im
eingeschränkten Modus übersetzt wie bei `run`, aber in einer eigenen
Region und in Zeitscheiben, sodass Shell, SSH und Desktop
weiterlaufen, während sie rechnen. Ein Programm erreicht den Kernel über
`sys.call` und die Bibliothek `lib/sys.tmxl` (`use "/lib/sys.tmxl"`);
`sys.write` geht in sein Log. Ein Prozess kann ein Fenster auf dem
Desktop öffnen; der Nutzer der Sitzung sieht es. Zwei Beispielprogramme
liegen unter `programs/`.

Auf einer Maschine mit mehreren Kernen (M37, ADR 0052) führen die anderen
Kerne die Programme aus, und der erste Kern behält den Kernel: die Treiber,
die Shell, SSH und den Desktop. Seit M52 (ADR 0067) nimmt jeder Kern sein
nächstes Programm aus seiner eigenen Warteschlange, und aus der eines
anderen Kerns, wenn seine leer ist; jeder Dienst, den ein Programm aufruft,
läuft auf dem ersten Kern, wo das Programm dann eine Zeitscheibe von 1 ms
weiterläuft, seit M53b außer den Dateidiensten. Auf weniger als acht Kernen führt der erste Kern auch
Programme aus, in Zeitscheiben von 1 ms zwischen den Runden des Kernels; ab
acht bleibt er beim Kernel. Der Anteil am Prozessor ist gerecht je
Programm, nicht je Thread: Ein Programm mit einem Thread neben einem mit
sechzehn bekommt die Hälfte eines einzelnen Kerns und einen ganzen Kern von
mehreren; das Programm, dessen Fenster den Fokus hat, zählt doppelt. Das
Boot-Log sagt, wie viele Kerne hochkamen (`smp: 4 cpus`) und wie viele
Warteschlangen es gibt (`sched: 4 run queues`). Seit M53 (ADR 0069) zieht
der Kernel Teil für Teil auf die Kerne; der Compiler ist der erste Teil,
ein `build` läuft also auf einem eigenen Kern. Seit M53b (ADR 0070) ist
das Dateisystem mit den Platten der zweite: Ein Dienst, der mit Dateien
arbeitet, läuft auf dem Kern des Programms, das ihn aufruft, und der erste
Kern überlässt solche Dienste seiner eigenen Programme den anderen Kernen.

### start [-t] \<pfad\> [\<argumente\>]

Übersetzt eine `.tmxl`-Datei oder die `main.tmxl` eines Verzeichnisses
und startet sie als Prozess des Shell-Nutzers mit dem Arbeitsverzeichnis
der Shell; eine `main.tmxl` benennt ihren Prozess nach ihrem
Verzeichnis. Mit `-t` (nur Admins) wird das Programm ohne die
Einschränkung übersetzt, wie `test` es übersetzt, sodass ein Kernel-Test
als Prozess läuft, auf einem anderen Kern, wenn die Maschine einen hat;
`scripts/dev-test.ps1` startet die Fuzz-Tests so. Jeder Prozess lebt in
einem eigenen Fenster so groß wie der RAM (M49): sein Code nur lesbar,
seine Statics und sein Stack von 1 MiB am oberen Ende, dazwischen nichts
abgebildet, sodass ein Programm den Speicher nimmt, den es braucht, und
ein überlaufender Stack nur sein Programm beendet. `ps` zeigt diesen
Speicher, jenseits von 99999 KiB in MiB; ein Programm, das nicht in den
freien Speicher passt, wird mit `not enough memory for the program's ...`
abgewiesen. Der Rest der Zeile erreicht das Programm als seine
Argumente. Jeder Nutzer darf Programme starten; ein Prozess endet, wenn
sein Programm zurückkehrt oder `sys_exit` ruft, wenn es einen Fehler
auslöst oder wenn `kill` es beendet. Der Dateimanager ist so ein
Programm: `start /programs/files/main.tmxl` aus einer Shell einer
Desktop-Sitzung ([filemanager.md](filemanager.md)); der Kernel trägt
seine Quellen und das Toolkit unter `/lib/ui/` in sich. Ebenso der
Editor, `start /programs/edit/main.tmxl [<Datei>]`
([editor.md](editor.md)), mit der Kopie des Compiler-Lexers unter
`/lib/tamxl/`, und der Betrachter, der Rechner und die Uhr: `start
/programs/view/main.tmxl [<Datei>]`, `start /programs/calc/main.tmxl` und
`start /programs/clock/main.tmxl` ([programs.md](programs.md)).

```
tamxos:~$ start programs/hello.tmxl one two
checked: 24 procedures, 25 statics, text 1834 bytes, 0 trust casts
started 3 hello
```

Fehler: `start: too many processes`, wenn acht Prozesse leben; ein
Übersetzungsfehler nennt Datei und Zeile wie bei `run`; `start: <pfad>:
invalid path`; `start: permission denied: for admins only` für `-t` ohne
Admin-Rechte.

### edit [\<datei\>]

Öffnet den Editor ([editor.md](editor.md)) auf einer Datei, ohne eine
auf dem Arbeitsverzeichnis, wie `start /programs/edit/main.tmxl` es
täte. Sein Fenster öffnet sich in der Desktop-Sitzung; über SSH
gestartet, während niemand am Desktop angemeldet ist, endet der Editor
sofort mit `no window` in seinem Log.

```
tamxos:~$ edit notizen.txt
started 4 edit
```

### view [\<datei\>]

Öffnet den Betrachter ([programs.md](programs.md)) auf einem Text oder
einem BMP-, PPM- oder PGM-Bild, ohne eine Datei mit einem Pfadfeld, wie
`start /programs/view/main.tmxl` es täte; wie `edit` braucht er eine
Desktop-Sitzung.

```
tamxos:~$ view foto.bmp
started 5 view
```

### ps

Listet jeden Prozess, den der Kernel noch kennt: die Id, den Nutzer, den
Zustand (`running`, `ready`, `sleep`, `wait` auf ein Ereignis, `page` beim Warten
auf eine Seite, während der Kernel Speicher frei macht (M55), `done
<code>`, `fault`, `bounds` nach einer fehlgeschlagenen Bereichsprüfung,
`index` nach einer fehlgeschlagenen Indexprüfung, `killed`), den CPU-Anteil der letzten Sekunde, den Speicher für Code,
Daten und Stack in KiB und den Namen; nach dem Namen nennen `cpu1` und
höher den Kern, auf dem der Prozess läuft, oder den, auf dem er zuletzt
jenseits des ersten lief. Ein Programm mit Threads (M51) erscheint einmal:
Die CPU-Anteile seiner Threads werden zusammengezählt, der Speicher zählt
ihre Stacks mit, und `+4` nach dem Namen zählt seine lebenden Threads;
`wait` steht auch für ein Programm, das auf einen Thread oder eine Sperre
wartet. Beendete Prozesse bleiben stehen, bis ein neuer Start ihren Platz
braucht.

```
tamxos:~$ ps
  ID USER     STATE    CPU    MEM  NAME
   3 tam      done 7     0%  1026K hello
   4 tam      running   98%  1025K spin  cpu2
```

### kill \<id\>

Beendet den Prozess; sein Fenster schließt sich, und seine Threads enden
mit ihm. Jeder Nutzer darf seine
eigenen Prozesse beenden, Admins jeden. `killed 4`; `kill: no such
process` für eine unbekannte oder beendete Id, `kill: permission denied`
für den Prozess eines anderen Nutzers.

### log \<id\>

Gibt aus, was der Prozess mit `sys.write` geschrieben hat (die letzten
4 KiB), und, wenn er schlecht endete, als letzte Zeile das, was auch `run`
meldet: `fault: #PF at 0x… (address 0x…)`, `fault: bounds at 0x…` oder
`fault: index … out of range … at <file>:<line>`.

```
tamxos:~$ log 3
hello from a process
args: one two
uptime 42 s
```

### top

Löscht den Bildschirm und zeigt die Auslastung (die CPU-Anteile der
lebenden Prozesse zusammengezählt), ihre Zahl, den freien und nutzbaren
Speicher mit der Stufe von `mem`, auf einer Maschine mit mehreren Kernen den Anteil der letzten Sekunde,
den jeder Kern in Programmen verbrachte (`cpu0` ist der erste Kern), sowie
die Tabelle von `ps`, jede Sekunde neu, bis `q` oder Strg+C. Über `ssh host
top` wird ein Bild ausgegeben.

```
load 392 %, 4 processes, memory 2741/2966 MiB free, green
cpu0 98%, cpu1 100%, cpu2 100%, cpu3 99%
  ID USER     STATE    CPU    MEM  NAME
   4 tam      running   99%  1025K spin  cpu1
   5 tam      running  100%  1025K spin  cpu2
   6 tam      running   99%  1025K spin  cpu3
   7 tam      ready     98%  1025K spin  cpu1
q ends top
```
