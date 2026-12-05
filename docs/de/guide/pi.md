# TamXOs auf dem Raspberry Pi 400

Der Raspberry Pi 400 startet TamXOs von einer SD-Karte (M91a) und
behält seine Dateien dort (M92); seine Tastatur, eine Maus und
USB-Sticks gehen über PCIe und USB (M93). Die Karte enthält die eigene Firmware
des Pi, die TamXOs lädt, und eine Partition für die Dateien von TamXOs. Diese Seite sagt, wie man die Karte schreibt
und was der Pi damit macht.

## Was geht und was noch nicht

| Geht | Noch nicht |
| --- | --- |
| der Start von der SD-Karte, alle vier Kerne | eine Passphrase der Platte: der Setup-Block trägt keine, also bleibt die Karte unverschlüsselt |
| der Desktop über HDMI mit seiner lokalen Anmeldung | Ton über HDMI oder die Kopfhörerbuchse anderer Modelle |
| die Tastatur des Pi 400, eine USB-Maus und USB-Sticks an den USB-Anschlüssen | |
| Ton über eine USB-Soundkarte der Audio-Klasse (M95) | |
| die Dateien auf der Karte, `/boot` mit Firmware und Kernel | |
| `build tamxos-pi.toml`: Der Pi baut sein eigenes Image, Byte für Byte wie der Seed, in etwa 11 Sekunden | |
| die serielle Konsole an den Pins 8 und 10 der Stiftleiste mit 115200 Baud | WLAN |
| Neustart über den Watchdog | eine Uhr, die die Zeit hält, solange der Pi aus ist: die Zeit kommt nach jedem Start über das Netz |
| Ethernet mit DHCP, SSH und SFTP (SSH ist auf einer mit `--keys` geschriebenen Karte offen), der Web-Desktop nach `access web on`, die Zeit von NTP | |

Vor der Anmeldung des Desktops erscheinen die Startzeilen nur auf der
seriellen Konsole, die auch hilft, wenn die Tastatur nicht antwortet.
Sie braucht einen USB-Seriell-Adapter für 3,3 Volt: seine Masse
an Pin 6, seine Empfangsleitung an Pin 8 (TX des Pi), seine Sendeleitung
an Pin 10 (RX des Pi). Ein Terminalprogramm auf dem PC öffnet den Port
des Adapters mit 115200 Baud, 8 Bit, ohne Parität.

## Die Karte schreiben

Auf dem Entwicklungsrechner, in PowerShell, im Wurzelordner des
Repositorys:

1. Die Firmware des Pi in der Version holen, die TamXOs nutzt. Sie
   landet in `build\pi-firmware` und wird über ihr SHA-256 geprüft:

   ```
   scripts\pi-firmware.ps1
   ```

2. Das Image der Karte bauen, 1024 MiB, wenn `--size` nichts anderes
   sagt. Mit `--keys .env` übernimmt die Karte tams Passwort und den
   Host-Schlüssel der `.env`, die Werte von `scripts/init-env.ps1`; ohne
   es hat tam kein Passwort:

   ```
   seed\target\release\tamxlc.exe sdcard tamxos-pi.toml --keys .env
   ```

   Es antwortet mit einer Zeile wie
   `wrote build\tamxos-sd.img (SD card of 1024 MiB: boot partition FAT32 8192-1056767 with config.txt, the firmware and tamxos-pi.img of N bytes, TamFS 1056768-2097151, setup block with tam's password)`.

3. Die Karte in ein Kartenlesegerät stecken, dann das Image aus einer
   PowerShell als Administrator schreiben. Alles auf der Karte geht
   verloren:

   ```
   scripts\write-stick.ps1 -Image build\tamxos-sd.img
   ```

   Das Skript listet die USB-Platten und SD-Karten. Es schreibt erst,
   wenn die Nummer der Karte ein zweites Mal getippt ist. Es schreibt
   das 1 GiB des Images und vergrößert dann die Partition von TamXOs
   bis zum Ende der Karte, sodass TamFS beim ersten Start die ganze
   Karte belegt.

## Den Pi starten

Die Karte in den Pi 400 stecken, den Bildschirm an den Micro-HDMI-Port
HDMI 0 anschließen und den Pi einschalten. Die Firmware des Pi zeigt
ihren Regenbogen, dann schreibt TamXOs seine Startzeilen auf die
serielle Konsole und zeichnet seinen Desktop auf den Bildschirm. Der
erste Start formatiert TamFS auf der Karte und übernimmt den
Setup-Block. Mit dem Seriell-Adapter fragt die Konsole nach der
Anmeldung, tam und dem Passwort der `.env`, oder öffnet gleich eine
Sitzung als tam, wenn die Karte kein Passwort hat.

Die erste Partition der Karte, `TAMXOS BOOT`, ist FAT32 und auf jedem PC
lesbar. Sie enthält `config.txt`, die Firmware und `tamxos-pi.img`, den
Kernel. `config.txt` sagt der Firmware, wohin sie den Kernel lädt, und
gibt die Pins der Stiftleiste der seriellen Konsole:

```
arm_64bit=1
kernel=tamxos-pi.img
kernel_address=0x200000
device_tree_address=0x100000
enable_uart=1
dtoverlay=disable-bt
disable_overscan=1
hdmi_force_hotplug=1
```

TamXOs zeigt diese Partition als `/boot`. Ein neuerer Kernel kommt auf
die Karte, indem man dort ein neues `tamxos-pi.img` hinkopiert, aus
TamXOs oder von einem PC aus. Die ganze Karte neu zu schreiben fängt
von vorn an und verliert die Dateien.

## Start über das Netz (für die Entwicklung)

Während der Entwicklung holt der Pi Firmware und Kernel über das Netz
vom Entwicklungs-PC, sodass ein neuer Kernel keinen Kartenwechsel
braucht. Die Karte bleibt seine Platte, und der Pi startet von ihr, wenn
der PC aus ist. Einmal einrichten:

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

Danach `scripts\pi-tftp.ps1` starten, solange mit dem Pi gearbeitet wird.
Ein neuer Kernel kommt mit `tamxlc netboot` nach `build\pi-boot`, und
`reboot` auf der seriellen Konsole startet ihn. Bekommt der PC eine neue
Adresse, Schritt 3 und 4 wiederholen.

## Wenn etwas schiefgeht

| Was man sieht | Was hilft |
| --- | --- |
| nur der Regenbogen, nichts auf der seriellen Konsole | `config.txt` oder `tamxos-pi.img` fehlt auf der Karte; neu schreiben |
| gar nichts auf dem Bildschirm | die Firmware findet kein `start4.elf`: die Karte wurde nicht geschrieben oder ist kaputt; oder der Bildschirm hängt an HDMI 1 |
| der Bildschirm bleibt einige Sekunden schwarz | der Bildschirm braucht Zeit, das Signal anzunehmen; die serielle Konsole zeigt `kernel: firmware screen WxH`, sobald der Pi es liefert |
| wirre Zeichen auf der seriellen Konsole | das Terminal steht nicht auf 115200 Baud, oder der Adapter ist für 5 Volt |
| nach einer Weile wird alles dreimal langsamer, Programme wie Zeichnen | der ARM läuft mit 600 MHz; vor 1.18.1 fiel die Firmware nach ihrem Start-Turbo darauf zurück, seitdem zeigt `firmware` eine Drosselung: `under-voltage` will ein stärkeres Netzteil (5,1 V, 3 A) oder die Soundkarte an einem Hub mit eigener Versorgung, die Temperaturgrenze mehr Luft |
