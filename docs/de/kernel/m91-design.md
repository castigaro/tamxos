# M91 – Der Pi 400 startet (ab 1.12.0)

Die achte Runde von [Roadmap 8](../roadmap8.md) bringt TamXOs auf den
Raspberry Pi 400:

- M91a bringt das Image des Pi, die SD-Karte von `tamxlc sdcard` mit
  der Firmware in fester Version und auf dem Pi die Adressen des Device
  Tree über seine Busse, die Kerne der Spin-Table, den Watchdog und den
  Bildschirm der Firmware (ADR 0139).
- M91b bringt die Schleife über das Netz für spätere Runden (ADR 0141).

## M91a – Der Pi startet von seiner SD-Karte (1.12.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `tamxos-pi.toml` | das Image des Pi bei 0x200000, den Kernel bei 0x203000 |
| `kernel/arch/a64/root_pi.tmxl` | die Wurzel des Pi-Kernels: die von `root.tmxl` mit `load_pi.tmxl` |
| `kernel/arch/a64/load_virt.tmxl`, `load_pi.tmxl` | `KERNEL_LOAD` je Board |
| `boot/a64.asm` | die Boot-Abbildung, umgedreht, wenn der Lader im ersten GiB läuft |
| `kernel/fdt.tmxl` | `fdt_translate`, `fdt_reg` durch die `ranges` der Busse |
| `kernel/arch/a64/uart.tmxl` | den Mini-UART neben dem PL011 |
| `kernel/arch/a64/cores.tmxl` | die Spin-Table |
| `kernel/arch/a64/psci.tmxl` | Neustart und Ausschalten über den Watchdog |
| `kernel/arch/a64/mbox.tmxl` | die Mailbox der Firmware |
| `kernel/arch/a64/mmu.tmxl` | `a64_clean_poc`, aus `cores.tmxl` verschoben |
| `kernel/arch/a64/boot.tmxl` | Watchdog und Mailbox in `arch_boot_firmware`, den Bildschirm der Firmware in `arch_boot_runtime` |
| `seed/src/sdcard.rs` | `tamxlc sdcard` |
| `scripts/pi-firmware.ps1` | die Firmware in ihrer Version, mit SHA-256 |
| `scripts/write-stick.ps1` | ein MBR-Image unverändert geschrieben, SD-Karten |

### Die Karte

`tamxlc sdcard tamxos-pi.toml` baut das Image und schreibt
`build/tamxos-sd.img`:

| Sektoren | Enthält |
| --- | --- |
| 0 | den MBR: Eintrag 1 Typ 0x0C, Eintrag 2 Typ 0x7F |
| 8192 bis 1056767 | FAT32 von 512 MiB, Cluster von 4 KiB, Name `TAMXOS BOOT` |
| 1056768 bis zum Ende | TamFS, lauter Nullen |

Die FAT-Partition enthält in dieser Reihenfolge `config.txt`,
`start4.elf`, `fixup4.dat`, `bcm2711-rpi-400.dtb`,
`bcm2711-rpi-4-b.dtb`, `LICENCE.broadcom`, `overlays/disable-bt.dtbo`
und `tamxos-pi.img`, jede in einem Stück aufeinanderfolgender Cluster.
Ein Name, der kein 8.3-Name ist, bekommt Einträge seines langen Namens
vor seinem kurzen Alias (`BCM271~3DTB`).

`config.txt` lädt das Image bei 0x200000 und den Device Tree bei
0x100000, unterhalb des Images und seines bss von rund 100 MiB. Es
schaltet den UART ein und gibt die Pins 8 und 10 der Stiftleiste über
`dtoverlay=disable-bt` dem PL011.

`scripts/write-stick.ps1 -Image build\tamxos-sd.img` listet USB-Platten
und SD-Karten (`BusType` USB oder SD). Ein Image ohne GPT-Kopf in
Sektor 1 schreibt es unverändert.

### Der Start auf dem Pi

| Schritt | Auf dem Pi |
| --- | --- |
| Lader | bei 0x200000, das erste GiB normaler Speicher, das letzte Gerätespeicher, EL2 nach EL1 wie auf `virt` |
| `arch_boot_start` | die Konsole von `stdout-path`: der PL011 (mit dem Overlay) oder der Mini-UART (QEMU) |
| `fdt_boot_info` | RAM ab 0, die Reservierung von 0 bis 0x1000 (die Spin-Table) und der Baum |
| `arch_boot_firmware` | kein PSCI, der Watchdog bei 0xFE100000, die Mailbox bei 0xFE00B880 |
| `arch_boot_runtime` | der Bildschirm der Firmware |
| `arch_boot_interrupts` | der GIC-400 bei 0xFF841000, der virtuelle Timer, ein abgefragter Mini-UART |
| `arch_boot_cores` | die Spin-Table |

`fdt_translate(bus, addr)` geht vom Bus hinauf zur Wurzel. Jeder Bus mit
nicht leerem `ranges` verschiebt die Adresse um den Eintrag, der sie
hält, in seinen eigenen, den Eltern- und den Größenzellen. Die `ranges`
von `/soc` verschieben 0x7E000000 nach 0xFE000000, 0x7C000000 nach
0xFC000000 und 0x40000000 nach 0xFF800000.

### Die Spin-Table

| Schritt | Was geschieht |
| --- | --- |
| `a64_smp_init` | jeder weitere Kern mit `spin-table` und einer `cpu-release-addr` von 8 Bytes; ohne PSCI starten die Kerne nur dann |
| `A64CoreBoot.spin`, `.mpidrs` (Versatz 1072 und 1080) | 1 und die MPIDR jedes Kerns, Affinitäten 0 bis 2 |
| `a64_core_on(k)` | bildet Seite 0 ab, wenn die Freigabeadresse dort liegt, schreibt den Einstieg, säubert das Wort, entfernt die Seite wieder, `sev` |
| `a64_core_entry` | mit gesetztem `spin` der Index der eigenen MPIDR in `mpidrs` statt x0 |
| `arch_core_restart` | false: ein Kern der Spin-Table wartet dort nie wieder |

### Watchdog und Mailbox

| Register (u32-Index) | Zweck |
| --- | --- |
| `PM_RSTC` (7) | voller Neustart, die Konfigurationsbits gelöscht |
| `PM_RSTS` (8) | Partition 63 (0x555) vor dem Ausschalten |
| `PM_WDOG` (9) | 10 Takte |

Jedes Schreiben trägt das Passwort 0x5A000000 im obersten Byte.

Der Puffer der Mailbox liegt auf 16 Bytes ausgerichtet in den Daten des
Kernels. Seine Busadresse ist seine physische Adresse plus 0xC0000000,
mit Kanal 8 ins Schreibregister geschrieben, sobald dessen Status Platz
zeigt. Die Antwort wird gelesen, bis Kanal 8 zurückkommt. Davor und
danach säubert und verwirft `a64_clean_poc` den Puffer am Point of
Coherency.

| Tag | Wörter | Zweck |
| --- | --- | --- |
| 0x00040003 | 2 | die Größe des Bildschirms |
| 0x00048003, 0x00048004 | 2 | die physische und die virtuelle Größe |
| 0x00048009 | 2 | der Versatz 0, 0 |
| 0x00048005 | 1 | 32 Bit je Pixel |
| 0x00048006 | 1 | Pixelreihenfolge 0, Blau im untersten Byte |
| 0x00040001 | 2 | der Puffer, auf 4096 ausgerichtet |
| 0x00040008 | 1 | die Zeilenlänge |

Beim Start fragt seit 1.18.1 `a64_arm_full_clock` nach dem Höchstwert
des ARM-Takts (0x00030004) und setzt ihn (0x00038002, die Takt-Kennung 3,
die Rate und 0 für den Turbo), wie Linux' cpufreq es tut: Die Firmware
hält den Takt sonst auf seinem Minimum, 600 MHz beim Pi 400, sobald ihr
Start-Turbo endet, und alles läuft dreimal langsamer. Bei Unterspannung
oder Hitze deckelt sie ihn weiterhin. Das Startprotokoll sagt
`kernel: arm clock 1800 of 1800 MHz`.

Seit 1.18.0 fragt `firmware` der Shell über `arch_fw_query`
(`kernel/fwstatus.tmxl`) jederzeit, nicht nur beim Start, da die Mailbox
einem Aufrufer nach dem anderen auf dem ersten Kern dient:

| Tag | Wörter | Zweck |
| --- | --- | --- |
| 0x00030046 | 2 | die Drosselflags: Bits 0 bis 3 jetzt, 16 bis 19 seit dem Start |
| 0x00030006 | 2 | die Temperatur von Sensor 0 in Tausendstel Grad |
| 0x00030002 | 2 | der ARM-Takt (Kennung 3) wie eingestellt |
| 0x00030047 | 2 | der ARM-Takt wie gemessen |
| 0x00030004 | 2 | der ARM-Takt höchstens |

### Tests

- Die `sdcard`-Tests des Seeds:
  - die zwei Einträge des MBR und eine zu kleine Karte;
  - das FAT32-Volume, zurückgelesen von einem FAT-Leser des Tests, mit
    den langen Namen, dem Ordner `overlays` und den Bytes jeder Datei;
  - die kurzen Namen, die Aliasse und `config.txt`.
- `fdt_test` 90 bis 99 auf `kernel/tests/data/pi.dtb`: die übersetzten
  Adressen von UART, GIC, Mailbox und Watchdog, eine Adresse außerhalb
  der Bereiche, die Spin-Table eines Kerns, der Speicher und seine
  Reservierung.
- `pi-boot-test` startet `tamxos-pi.img` in QEMUs `raspi4b` mit
  `bcm2711-rpi-4-b.dtb` der Firmware, den Mini-UART an QEMUs zweiter
  serieller Schnittstelle:
  - die Zeilen des Starts an den übersetzten Adressen und jeder
    Selbsttest (14 Prüfungen, 6 übersprungen);
  - vier Kerne über die Spin-Table, `machine`, `cores`, hello auf einem
    Kern;
  - QEMUs Bild des Bildschirms der Firmware;
  - ein Neustart über den Watchdog;
  - und die Karte von `tamxlc sdcard`.
- `selfhost-test` baut `tamxos-pi.toml` auf TamXOs und vergleicht es mit
  dem des Seeds.

## M91b – Der Start über das Netz (1.14.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `scripts/pi-eeprom.ps1` | das Bootloader-Image mit neuem `bootconf.txt`, seine Signatur und `recovery.bin` |
| `scripts/pi-tftp.ps1` | den TFTP-Server des Boot-Ordners |
| `seed/src/sdcard.rs` | `tamxlc netboot`, `write_tree` |
| `scripts/pi-loop-test.ps1` | den Test der drei |

### Die Konfiguration des Bootloaders

Das Image von rpi-eeprom (2026-11-17, 512 KiB) ist eine Kette von
Abschnitten:

| Versatz im Abschnitt | Enthält |
| --- | --- |
| 0 | die Kennung, big-endian: 0x55AAF00F für Code, 0x55AAF11F für eine änderbare Datei, 0x55AAFEEF für Füllung (alle passen zur Maske 0xFFFFF00F) |
| 4 | die Länge nach diesen 8 Bytes |
| 8 | der Name einer änderbaren Datei, 12 Bytes mit Nullen aufgefüllt |
| 20 | 4 weitere Bytes |
| 24 | der Inhalt der Datei |

Der nächste Abschnitt beginnt an der nächsten 8-Byte-Grenze.
`bootconf.txt` ist der letzte Abschnitt, bei Versatz 449792 dieses
Images; die letzten 4 KiB gehören dem Bootloader. `pi-eeprom.ps1`
behält die eigenen Zeilen des Images und setzt:

| Schlüssel | Wert | Warum |
| --- | --- | --- |
| `BOOT_UART` | 1 | der Bootloader schreibt sein Protokoll auf die serielle Schnittstelle |
| `BOOT_ORDER` | 0xF21 | die Karte, dann das Netz, dann von vorn (ADR 0150; vorher 0xF12, das bei ausgeschaltetem PC rund 15 Minuten auf das Netz wartete) |
| `TFTP_IP` | die Adresse des PCs | der TFTP-Server ohne DHCP-Option 66 |
| `DHCP_TIMEOUT` | 60000 | 60 s für eine Adresse: mit 10 s bekam der erste Start hinter einem Switch keine, der einen Port nach dem Link bis zu 30 s zurückhalten kann |
| `DHCP_REQ_TIMEOUT` | 4000 | alle 4 s eine neue Anfrage, der Standard des Bootloaders |
| `TFTP_FILE_TIMEOUT` | 60000 | 60 s je Datei, für einen Kernel von 4 MB über das WLAN des PCs |
| `NET_BOOT_MAX_RETRIES` | 1 | ein weiterer Versuch über das Netz |
| `NET_INSTALL_AT_POWER_ON` | 0 | kein Bildschirm der Netzinstallation |

Das Skript vergleicht nur den geänderten Abschnitt mit dem Original: den
Inhalt, seine Länge und 0xFF dahinter. `pieeprom.sig` enthält das
SHA-256 des Images und `ts: <Sekunden seit 1970>`.

### Der Server

| Paket | Antwort |
| --- | --- |
| RRQ mit `blksize`, `tsize` | OACK mit der übernommenen Größe (8 bis 65464) und der Größe der Datei, von einem eigenen Port; DATA ab Block 1 nach dem ACK von Block 0 |
| RRQ ohne Optionen | DATA von 512 Bytes ab Block 1 |
| ein unbekannter Name oder einer außerhalb | ERROR 1 `file not found` |
| ein Schreiben | ERROR 4 `only reads` |

Jeder Block wartet eine Sekunde auf sein ACK, fünfmal. Ein Name verliert
einen führenden Ordner aus acht Hexziffern, die Seriennummer des Pi, und
`..` wird abgewiesen.

Auf dem echten Pi 400 holte der erste Start über das Netz mit den Wartezeiten von 1.15.0
`start4.elf`, `fixup4.dat`, `config.txt`, den Device Tree, das Overlay
und den Kernel von 3,8 MB in fünf Sekunden über das WLAN des PCs. Die
Firmware fragt die meisten Dateien zweimal an: Sie liest Block 1 für
die Größe und hört auf, dann holt sie die ganze Datei; daher zeigt das
Log vor jeder Übertragung `stopped at block 1`. Sie fragt auch nach
Dateien, die im Ordner fehlen (`recovery.elf`, `dt-blob.bin`,
`cmdline.txt`, `armstub8-gic.bin`), die der Server ablehnt.

### Die Schleife

| Schritt | Befehl |
| --- | --- |
| der Kernel in den Ordner | `seed\target\release\tamxlc.exe netboot tamxos-pi.toml` |
| der Server, solange der Pi gebraucht wird | `scripts\pi-tftp.ps1` |
| der Pi startet ihn | `reboot` auf der seriellen Konsole |

### Tests

`pi-loop-test` schreibt den Ordner mit `tamxlc netboot`, startet den
Server als Job an einem freien Port und liest über einen eigenen Client:
- den Kernel hinter einer Seriennummer mit `blksize` 1468 und `tsize`;
- eine Datei ohne Optionen, bis M125 das Overlay, seitdem ein Bluetooth-Patch;
- eine fehlende Datei und `../../secret.txt`, beide abgewiesen;
- das Protokoll des Servers.

Es ruft `pi-eeprom.ps1 -TftpIp 192.0.2.1` auf und prüft die
Konfiguration, dass sich nur Bytes ab Versatz 449792 bis zu den letzten
4 KiB ändern, und die Signatur. `the_tree_holds_every_file_at_its_path`
des Seeds prüft `write_tree`.

## Notizen späterer Runden

- M125 (1.30.0): `config.txt` hat kein `dtoverlay=disable-bt` und die
  Karte kein Overlay; die PL011 geht an das Bluetooth des Funkchips, und
  die serielle Konsole ist die Mini-UART, die `stdout-path` nennt, an
  denselben Pins mit derselben Rate. Eine frühere `config.txt` einer
  Karte wird bei ihrem Start ersetzt ([m125-design.md](m125-design.md)).
