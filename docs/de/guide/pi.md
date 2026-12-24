# TamXOs auf der Raspberry-Pi-4-Familie

TamXOs läuft auf der Raspberry-Pi-4-Familie: dem Pi 4 Model B und dem
Pi 400, beide mit dem BCM2711 und vier Cortex-A72-Kernen. Es startet von
einer SD-Karte und behält seine Dateien dort. Auf echter Hardware ist es
bisher nur am Pi 400 getestet; der Pi 4 Model B hat denselben Chip ohne
die eingebaute Tastatur und sollte sich genauso verhalten.

Die Karte enthält die eigene Firmware des Pi, die TamXOs lädt, und eine
Partition für die Dateien von TamXOs. Diese Seite behandelt:

- das Herunterladen und Schreiben der Karte;
- den ersten Start;
- Benutzer, Passwörter und den Zugang übers Netz;
- Updates;
- das Bauen der Karte selbst.

## Was man braucht

| Teil | Hinweise |
| --- | --- |
| einen Raspberry Pi 4 Model B (1 bis 8 GB) oder einen Pi 400 | auf echter Hardware ist nur der Pi 400 mit 4 GB getestet; der Pi 5 wird nicht unterstützt |
| eine SD-Karte ab 2 GB | das Image ist 1 GiB groß, was eine als 1 GB verkaufte Karte nicht fasst; TamXOs nimmt beim ersten Start die ganze Karte |
| einen Bildschirm am Micro-HDMI-Anschluss 0 (dem neben der Strombuchse) | |
| eine USB-Tastatur für den Pi 4 Model B | der Pi 400 hat seine eigene; eine USB-Maus hilft auf dem Desktop |
| ein Netzteil mit 5,1 V und 3 A | ein schwächeres lässt die Firmware den Pi bremsen |
| Ethernet (optional) | für SSH, den Web-Desktop und die Uhrzeit; WLAN gibt es nicht |
| einen USB-Seriell-Adapter für 3,3 V (optional) | für die Boot-Zeilen und eine Konsole ohne Bildschirm |

## Was geht und was noch nicht

| Geht | Noch nicht |
| --- | --- |
| der Start von der SD-Karte, alle vier Kerne | WLAN |
| der Desktop über HDMI mit seiner lokalen Anmeldung | Ton über HDMI oder die Kopfhörerbuchse |
| die Tastatur des Pi 400, USB-Tastaturen, eine USB-Maus und USB-Sticks | eine Passphrase für die Platte: die Karte bleibt unverschlüsselt |
| Ton über eine USB-Soundkarte der Audio-Klasse | eine Uhr, die die Zeit hält, während der Pi aus ist: die Zeit kommt nach jedem Start über das Netz |
| die Dateien auf der Karte, `/boot` mit Firmware und Kernel | |
| Ethernet mit DHCP, SSH und SFTP, der Web-Desktop, die Zeit aus dem Netz | |
| `build tamxos-pi.toml`: der Pi baut sein eigenes Image, Byte für Byte wie der Seed, in etwa 11 Sekunden | |
| die serielle Konsole an den Pins 8 und 10 der Stiftleiste mit 115200 Baud | |
| der Neustart über den Watchdog | |
| der Bluetooth-Chip mit dem Patch seines Herstellers; Geräte suchen, koppeln und verbinden (`bt`, das Programm Bluetooth) | |
| ein Bluetooth-Gamecontroller in Programmen, die nach ihm fragen (`sys_pad`, `programs/pad.tmxl`) | Licht, Rumble und Bewegung des Controllers |

## Das Image herunterladen

Die Release-Seite von TamXOs auf GitHub führt die Datei
`tamxos-pi4-sd.zip`, die ein Image von 1 GiB enthält,
`tamxos-<Version>-pi4-sd.img`. `SHA256SUMS` daneben nennt die
Prüfsumme des ZIPs und des Images. Das ZIP unter Windows prüfen:

```
Get-FileHash tamxos-pi4-sd.zip
```

Unter Linux oder macOS: `sha256sum tamxos-pi4-sd.zip` (macOS: `shasum -a
256 tamxos-pi4-sd.zip`). Der Wert muss der Zeile in `SHA256SUMS`
gleichen.

Das Image enthält die Boot-Firmware des Raspberry Pi (`start4.elf`,
`fixup4.dat` und die Gerätebäume), die Broadcom in dieser Form
weiterzugeben erlaubt. Ihre Lizenz, `LICENCE.broadcom`, liegt daneben
auf der Boot-Partition der Karte. Ebenso die Patches der Bluetooth-Chips
des Pi 400 und des Pi 4 Model B (`BCM4345C5.hcd`, `BCM4345C0.hcd`), die
Cypress unverändert für seine Chips weiterzugeben erlaubt; ihre Lizenz
ist `LICENSE.cypress`. Alles andere auf der Karte ist TamXOs, unter der
GPL.

Das Image enthält keine Schlüssel: kein Passwort, keinen Hostschlüssel.
TamXOs zieht seinen Hostschlüssel beim ersten Start, und niemand kann
sich über das Netz anmelden, bis man einen Zugang öffnet.

## Die Karte schreiben

Alles auf der Karte geht verloren. Jedes dieser Werkzeuge erledigt es:

- **Raspberry Pi Imager:** unter *Betriebssystem wählen* *Eigenes Image*
  nehmen und `tamxos-pi4-sd.zip` wählen, unter *SD-Karte wählen* die
  Karte, dann *Weiter*. Das Angebot, OS-Anpassungen anzuwenden, mit
  *Nein* beantworten, denn diese gelten für Raspberry Pi OS.
- **balenaEtcher:** *Flash from file* mit `tamxos-pi4-sd.zip`, *Select
  target* mit der Karte, dann *Flash!*.
- **dd** unter Linux oder macOS, nach dem Entpacken. Das ganze Gerät der
  Karte angeben (`lsblk` unter Linux, `diskutil list` unter macOS), keine
  Partition, und es zweimal prüfen:

  ```
  unzip tamxos-pi4-sd.zip
  sudo dd if=tamxos-<Version>-pi4-sd.img of=/dev/sdX bs=4M conv=fsync status=progress
  ```

- **Aus den Quellen unter Windows:** `scripts\write-stick.ps1 -Image
  <Image>` aus einer PowerShell als Administrator (siehe *Die Karte selbst
  bauen*).

Die Werkzeuge schreiben das 1 GiB des Images. TamXOs lässt seine
Partition beim ersten Start bis zum Ende der Karte wachsen.

## Der erste Start

Die Karte in den Pi stecken, den Bildschirm an HDMI 0 anschließen (und
Ethernet, falls vorhanden), dann den Pi einschalten. Die Firmware zeigt
ihren Regenbogen, dann TamXOs:

1. lässt seine Partition bis zum Ende der Karte wachsen und formatiert
   sie;
2. zieht den Hostschlüssel für SSH und legt ihn in `/etc/ssh/host_key`
   ab;
3. zeichnet seinen Desktop.

Der erste Start dauert ein paar Sekunden länger als die späteren.

Die Karte hat kein Passwort, also öffnet der Desktop die Sitzung von tam
ohne Anmeldung, die serielle Konsole ebenso. tam ist der Admin. Jeder
Zugang über das Netz ist zu: `access` zeigt
`access ssh off, web off, viewer off, echo off`. Nichts geht über das
lokale Netz hinaus: DHCP fragt nach einer Adresse, und die Zeit kommt
vom NTP-Server, den die DHCP-Lease nennt, sonst vom Gateway.

`df` zeigt die freien Blöcke von TamFS, das nun die ganze Karte
umfasst; `disks` nennt die Karte `mmc0`.

## Ein Passwort und weitere Benutzer

In einem Shell-Fenster oder auf der seriellen Konsole, als tam:

```
passwd
```

Die Shell fragt zweimal nach dem neuen Passwort von tam, mindestens 8
Zeichen, und zeigt nichts von dem, was man tippt. Ab dann fragen der
Desktop und die serielle Konsole nach der Anmeldung.

Weitere Benutzer:

```
useradd bob
passwd bob
users
```

`useradd` legt einen Benutzer mit der Rolle `user` und dem Zuhause
`/home/bob` an; `passwd bob` gibt bob ein Passwort, und `users` listet
alle. `userdel bob` entfernt einen Benutzer wieder. [users.md](users.md)
behandelt Rollen, Zuhause und Schlüssel.

## Zugang über das Netz

Jeder Zugang bleibt zu, bis ein Admin ihn öffnet; die Wahl hält über
Neustarts.

| Befehl | Öffnet |
| --- | --- |
| `access ssh on` | SSH an Port 22, mit `scp` und `sftp` |
| `access web on` | den Desktop im Browser über HTTP (80) und HTTPS (443) |
| `access viewer on` | den nativen Viewer an Port 5900 |
| `access ssh off` | schließt ihn wieder, `web` und `viewer` ebenso |

`net` zeigt die Adresse des Pi. Von einem PC im selben Netz, als tam mit
dem oben gesetzten Passwort:

```
ssh tam@<Adresse>
```

Statt eines Passworts kann sich ein Ed25519-Schlüssel anmelden: Seine
Zeile `ssh-ed25519` kommt in `~/.ssh/authorized_keys` im Zuhause des
Benutzers, für tam `/.ssh/authorized_keys` ([login.md](login.md)).

## Bluetooth-Geräte

Der Desktop zeigt am Pi das Symbol `Blue-tooth` (M125), und an einem PC
mit einem USB-Bluetooth-Adapter, der bei seinem Start steckt, wo dieser
ganze Abschnitt ebenso gilt ([install.md](install.md#hardware)). Das Programm
Bluetooth schaltet Bluetooth ein und aus, zeigt die gekoppelten Geräte
und ob sie verbunden sind, und sucht, koppelt, verbindet, trennt und
entfernt sie, mit der Maus, den Tasten (Pfeile, Tab, Enter, Entf, S für
Suchen, Esc) oder einem Finger im Web-Desktop am Handy; `bt` in der
Shell tut dasselbe ([shell.md](shell.md#bt-onoffscanlistpair-addressconnectdisconnectforgethid-address)).
Änderungen sind für Admins.

So koppelt man einen Gamecontroller wie einen DualShock 4 oder einen
Nachbau:

1. Am Controller Share und PS halten, bis sein Licht schnell blinkt.
   PS ist der runde Knopf zwischen den Sticks, bei manchen Nachbauten
   ein Haus.
2. Im Programm Suchen drücken (`bt scan`); der Controller erscheint als
   Gamepad, oft mit dem Namen `Wireless Controller`.
3. Ihn wählen und Koppeln drücken (`bt pair <adresse>`). Der Pi
   verbindet sich, koppelt ohne PIN, oder mit 0000 für einen Controller,
   der eine will, liest seinen HID-Dienst und öffnet seine Kanäle.

Ein Controller, der noch mit einem anderen Rechner in der Nähe gekoppelt
ist, etwa einem PC mit eingeschaltetem Bluetooth, verbindet sich unter
Umständen mit diesem und antwortet dem Pi dann nicht (`the device does
not answer`, 0x04): dort Bluetooth ausschalten oder den Controller dort
entfernen, dann wieder bei Schritt 1 beginnen.

Danach kommt der Controller von selbst zurück: PS drücken, und er
verbindet sich in wenigen Sekunden, auch nach einem Neustart des Pi.
Trennen beendet die Verbindung und behält die Kopplung, Entfernen
vergisst das Gerät; ein Controller, der seither mit einem anderen
Rechner gekoppelt wurde, muss neu gekoppelt werden. Sein Licht zeigt die
Farbe, die der Controller selbst wählt, bei manchen Nachbauten rot, denn
TamXOs setzt keine: ruhig, solange er verbunden ist, blinkend, während
er sucht oder auf das Koppeln wartet.

Ein verbundener Controller ist ein Gamepad für Programme, die nach einem
fragen (ADR 0162): `bt` zeigt ihn als `gamepad 0`, und `start
/programs/pad.tmxl` in einem Shell-Fenster des Desktops öffnet ein
Fenster, das seine Sticks, Trigger und Knöpfe zeigt und jede Änderung
ins Log des Programms schreibt (`log <id>`). Bis zu vier Controller
gehen zugleich, nummeriert von 0 bis 3 in der Reihenfolge, in der sie
sich verbinden; ein Programm, das nicht fragte, bekommt nichts von ihnen
([programs.md](programs.md)). `bt hid <adresse>` zeigt den
Report-Deskriptor eines Controllers und seinen letzten Bericht, was bei
einem Nachbau hilft, dessen Knöpfe falsch herauskommen.

Für andere Geräte sichtbar ist der Pi nur zwei Minuten nach Koppeln oder
`bt pair`, im Kopplungsfenster; außerhalb davon dürfen sich nur
gekoppelte Geräte verbinden, und jede andere Verbindung und jedes
Koppeln wird abgelehnt. Die Schlüssel der gekoppelten Geräte bleiben in
`/etc/bt-bonds`, das nur das System und Admins lesen.

## Die serielle Konsole (optional)

Bevor der Desktop erscheint, gehen die Boot-Zeilen nur an die serielle
Konsole. Sie hilft auch, wenn kein Bildschirm und keine Tastatur
antwortet.

Sie braucht einen USB-Seriell-Adapter für 3,3 Volt:

- seine Masse an Pin 6;
- seine Empfangsleitung an Pin 8 (TX des Pi);
- seine Sendeleitung an Pin 10 (RX des Pi).

Ein Terminalprogramm auf dem PC öffnet den Anschluss des Adapters mit
115200 Baud, 8 Bit, ohne Parität. Seit 1.30.0 bedient die Mini-UART des
Pi diese Pins, und seine PL011 gehört dem Bluetooth-Chip; Kabel und
Einstellungen bleiben.

## TamXOs aktualisieren

Die erste Partition der Karte, `TAMXOS BOOT`, ist FAT32 und auf jedem PC
lesbar. Sie enthält `config.txt`, die Firmware und `tamxos-pi.img`, den
Kernel. TamXOs zeigt sie als `/boot`.

Ein neueres TamXOs braucht dort nur ein neues `tamxos-pi.img`; die
Dateien auf der Karte bleiben. Den neuen Kernel liefert die
Boot-Partition des neuen Images:

- unter Linux schreibgeschützt einhängen:
  `sudo mount -o loop,ro,offset=4194304 tamxos-<Version>-pi4-sd.img /mnt`;
- unter Windows öffnet ein Programm wie 7-Zip das Image.

Dann `tamxos-pi.img` von einem PC auf `TAMXOS BOOT` der Karte kopieren
und den Pi mit `reboot` neu starten. Über das Netz erreichen `scp` und
`sftp` `/boot` nicht, also kommt der Kernel zuerst ins TamFS, und `cp`
legt ihn dorthin:

```
scp -O tamxos-pi.img tam@<Adresse>:
ssh tam@<Adresse> cp /tamxos-pi.img /boot/tamxos-pi.img
```

Das ganze Image neu zu schreiben geht auch, beginnt aber von vorn, und
die Dateien auf der Karte gehen verloren. Sie vorher sichern, mit `scp`
oder auf einen USB-Stick.

`config.txt` sagt der Firmware, wohin sie den Kernel lädt, und gibt der
seriellen Konsole die Pins der Stiftleiste, die PL011 dem
Bluetooth-Chip:

```
arm_64bit=1
kernel=tamxos-pi.img
kernel_address=0x200000
device_tree_address=0x100000
enable_uart=1
disable_overscan=1
hdmi_force_hotplug=1
```

**Von vor 1.30.0:** Die alte `config.txt` der Karte hat noch die Zeile
`dtoverlay=disable-bt`, die Bluetooth aus hält. Beim ersten Start findet
der neue Kernel die Datei so, wie ein früheres `tamxlc sdcard` sie
schrieb, schreibt den Text oben und behält die alte als
`/boot/config.bak`; `bt` sagt, dass Bluetooth nach dem nächsten
Neustart kommt, also noch einmal neu starten. Eine von Hand geänderte
`config.txt` bleibt, wie sie ist: die Zeile `dtoverlay=disable-bt` selbst
entfernen, dann neu starten.

Der Bluetooth-Chip läuft besser mit dem Patch seines Herstellers, der
einer älteren Karte fehlt. Er kommt von der Boot-Partition eines neuen
Karten-Images oder aus `build\pi-firmware` nach `scripts\pi-firmware.ps1`
(`BCM4345C5.hcd` für den Pi 400, `BCM4345C0.hcd` für den Pi 4 Model B)
und auf die Karte wie der Kernel:

```
scp -O BCM4345C5.hcd tam@<Adresse>:
ssh tam@<Adresse> cp /BCM4345C5.hcd /boot/BCM4345C5.hcd
ssh tam@<Adresse> bt on
```

`bt on` startet den Chip mit dem Patch neu; `bt` zeigt danach
`patch /boot/BCM4345C5.hcd loaded`.

## Die Karte selbst bauen

Auf dem Entwicklungsrechner, in PowerShell, aus der Wurzel des
Repositorys:

1. Die Firmware des Pi in dem Release holen, das TamXOs benutzt. Sie
   landet in `build\pi-firmware` und wird über ihr SHA-256 geprüft:

   ```
   scripts\pi-firmware.ps1
   ```

2. Das Image der Karte bauen, 1024 MiB, sofern `--size` nichts anderes
   sagt:

   ```
   seed\target\release\tamxlc.exe sdcard tamxos-pi.toml
   ```

   Mit `--keys .env` übernimmt die Karte zusätzlich das Passwort von tam
   und den Hostschlüssel aus der `.env`, die Werte von
   `scripts/init-env.ps1`, und öffnet SSH; das ist für die Entwicklung.
   Mit `--timezone Europe/Berlin` zeigt die Uhr diese Zone.

3. Die Karte in einen Kartenleser stecken, dann das Image aus einer
   PowerShell als Administrator schreiben. Alles auf der Karte geht
   verloren:

   ```
   scripts\write-stick.ps1 -Image build\tamxos-sd.img
   ```

   Das Skript listet die USB-Platten und SD-Karten und schreibt erst,
   wenn die Nummer der Karte ein zweites Mal getippt ist.

`scripts\release-assets.ps1` baut die Downloads eines Releases in
`build\release`: die beiden Images ohne Schlüssel, den Viewer, `tamfs`
und `tamxlc` für Windows und Linux, die VS-Code-Erweiterung und
`SHA256SUMS`.

## Start über das Netz (für die Entwicklung)

Der Bootloader des Pi schaut zuerst auf die Karte, sodass TamXOs nach
einem Stromausfall in Sekunden startet. Startet die Karte nicht, etwa
weil sie nicht im Pi steckt, holt der Bootloader Firmware und Kernel
über das Netz vom Entwicklungs-PC. Einmal einrichten:

1. TFTP aus dem lokalen Netz erlauben, in einer PowerShell als
   Administrator:

   ```
   New-NetFirewallRule -DisplayName "TamXOs TFTP" -Direction Inbound -Protocol UDP -LocalPort 69 -RemoteAddress LocalSubnet -Action Allow
   ```

2. Den Ethernet-Anschluss des Pi ins selbe Netz wie den PC stecken.
3. Die neue Konfiguration des Bootloaders, die den PC als TFTP-Server
   nennt, und die Boot-Dateien schreiben:

   ```
   scripts\pi-eeprom.ps1
   seed\target\release\tamxlc.exe netboot tamxos-pi.toml
   ```

4. Die drei Dateien aus `build\pi-eeprom` (`recovery.bin`,
   `pieeprom.upd`, `pieeprom.sig`) auf `TAMXOS BOOT` der Karte kopieren,
   die Karte zurückstecken und den Pi einschalten. Der Bildschirm wird
   grün, während der Bootloader seinen EEPROM schreibt, dann startet der
   Pi neu.

Ein neuer Kernel kommt über das Netz auf die Karte, wie unter *TamXOs
aktualisieren*: `scp` ins TamFS, `cp` nach `/boot`, dann `reboot`. Für
einen Start ohne Karte `scripts\pi-tftp.ps1` starten; `tamxlc netboot`
legt einen neuen Kernel nach `build\pi-boot`. Bekommt der PC eine neue
Adresse, Schritt 3 und 4 wiederholen.

## Wenn etwas schiefgeht

| Was man sieht | Was hilft |
| --- | --- |
| nur der Regenbogen, sonst nichts | `config.txt` oder `tamxos-pi.img` fehlt auf der Karte; neu schreiben |
| gar nichts auf dem Bildschirm | die Firmware findet kein `start4.elf`: die Karte wurde nicht geschrieben oder ist kaputt; oder der Bildschirm hängt an HDMI 1 |
| der Bildschirm bleibt einige Sekunden schwarz | der Bildschirm braucht Zeit, das Signal anzunehmen; die serielle Konsole zeigt `kernel: firmware screen WxH`, sobald der Pi es liefert |
| der Pi 4 Model B reagiert nicht auf Tasten | die Tastatur direkt an einen USB-Anschluss stecken, nicht an einen Hub ohne eigene Versorgung |
| `df` zeigt nur etwa 1 GiB | die Karte trug schon vor diesem Start Dateien von TamXOs, oder hinter der Partition von TamXOs liegt etwas; TamXOs lässt nur eine leere Partition am Ende der Karte wachsen |
| `ssh` wird abgewiesen | der Zugang ist zu: `access ssh on`; und tam braucht ein Passwort (`passwd`) oder einen Schlüssel |
| wirre Zeichen auf der seriellen Konsole | das Terminal steht nicht auf 115200 Baud, oder der Adapter ist für 5 Volt |
| `bt` sagt `failed at …: no answer from the chip` | `bt on` versucht es noch einmal; nach einem Update von vor 1.30.0 braucht die Karte ihren Neustart für die neue `config.txt` |
| nach einer Weile wird alles dreimal langsamer | `firmware` zeigt den Takt und seine Drosselung: `under-voltage` will ein stärkeres Netzteil (5,1 V, 3 A) oder die Soundkarte an einem Hub mit eigener Versorgung, die Temperaturgrenze mehr Luft |
