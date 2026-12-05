# M92 – Die SD-Karte als Platte des Pi (1.13.0)

Die neunte Runde von [Roadmap 8](../roadmap8.md) macht die SD-Karte von
`tamxlc sdcard` zur Platte des Raspberry Pi 400: TamFS in ihrer
Partition vom Typ 0x7F, die FAT-Partition der Firmware als `/boot`,
der erste Admin und der Host-Schlüssel aus einem Setup-Block (ADR 0140).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/sdhci.tmxl` | den Treiber für SDHCI 3.0: Einrichtung, Lesen und Schreiben über den Datenport, die Controller, die die Architektur anbietet |
| `kernel/blkdev.tmxl` | die Art `mmc`, die Markierung der Karte, `blkdev_card_part`, `blkdev_use_card`, die Karte in `blkdev_choose_root` |
| `kernel/gpt.tmxl` | `gpt_card`, das Fenster der Karte in `gpt_window` |
| `kernel/main.tmxl` | `sdhci_init` nach NVMe, `gpt_card` statt `gpt_setup`, die Selbsttests der Platte ohne PCI |
| `kernel/setupblock.tmxl` | die Zeilen `seed` und `card` |
| `kernel/arch/a64/boot.tmxl` | die beiden SD-Hosts des Device Tree mit ihren Takten, `a64_mbox_clock` |
| `seed/src/sdcard.rs` | die Markierung der Karte, `--keys` und den Setup-Block |

## Der Treiber

Jedes Register wird mit 32 Bit erreicht (u32-Indizes):

| Index | Versatz | Register |
| --- | --- | --- |
| 1 | 0x04 | Blockgröße (512) und Blockzahl |
| 2 | 0x08 | Argument |
| 3 | 0x0C | Übertragungsart, Befehl in der oberen Hälfte: ein Schreiben sendet ihn |
| 4 bis 7 | 0x10 | die Antwort |
| 8 | 0x20 | der Datenport |
| 9 | 0x24 | Zustand: Befehl und Daten belegt |
| 10 | 0x28 | Host-Steuerung (vier Leitungen) und Spannung (3,3 V, an) |
| 11 | 0x2C | Taktsteuerung, Zeitlimit, die Resets |
| 12 bis 14 | 0x30 | Interrupt-Status, seine Freigabe (alle) und sein Signal (keins) |
| 16 | 0x40 | Fähigkeiten: der Grundtakt in MHz |

`sdhci_start(base, clock)` setzt den Controller zurück, versorgt die
Karte, lässt den Takt mit 400 kHz laufen und führt die Karte durch ihre
Zustände:

| Befehl | Antwort | Was er gibt |
| --- | --- | --- |
| CMD0 | keine | Leerlauf |
| CMD8 0x1AA | R7 | eine Karte der Version 2, wenn das Muster zurückkommt |
| CMD55 + ACMD41 | R3 | bereit; Bit 30 eine Karte hoher Kapazität |
| CMD2, CMD3 | R2, R6 | die Adresse der Karte |
| CMD9 | R2 | das CSD und die Größe: Version 2 (C_SIZE + 1) × 1024 Sektoren, Version 1 aus C_SIZE, C_SIZE_MULT und READ_BL_LEN |
| CMD7 | R1b | ausgewählt |
| CMD55 + ACMD6 2 | R1 | vier Datenleitungen |
| CMD16 512 | R1 | nur für eine Karte normaler Kapazität |

Dann 25 MHz. Eine Karte normaler Kapazität nimmt Byteadressen, eine
hoher Kapazität Blockadressen. Der Teiler von SDHCI 3.0 hat 10 Bit; der
Grundtakt kommt aus den Fähigkeiten, sonst von der Firmware, sonst
100 MHz.

`sdhci_rw` sendet CMD17 oder CMD24 für einen Block und CMD18 oder CMD25
mit CMD12 nach dem letzten für bis zu 128. Vor jedem Block wartet es auf
das Bereit-Bit des Puffers, bewegt 128 Wörter durch den Datenport und
wartet auf das Ende der Übertragung. Ein Fehler oder eine
Zeitüberschreitung setzt Befehls- und Datenleitungen zurück, und der
Aufruf scheitert.

| Zeile des Starts | Bedeutung |
| --- | --- |
| `kernel: sd controller emmc2 at …`, `kernel: sd controller at …` | die angebotenen Controller |
| `kernel: sd card at 0x… with N sectors` | der erste Controller mit einer Karte |
| `kernel: sd card: no card answered` und Ähnliches | warum der letzte scheiterte (`sdhci_why`) |

## Die Karte als Wurzel

`tamxlc sdcard` schreibt `TAMXOS-CARD` an Versatz 0 und 0x55 0xAA an
510 des ersten Sektors der Partition vom Typ 0x7F (Sektor 1056768 einer
Karte von 1024 MiB). `blkdev_choose_root` versucht in dieser
Reihenfolge:
1. die TamXOs-Partition, von der Stufe 2 startete;
2. die Platte, von der die Firmware startete;
3. eine Karte im eigenen SD-Steckplatz des Rechners (Art `mmc`), seit
   1.15.0;
4. irgendeine TamXOs-Platte;
5. eine Karte anderswo, etwa in einem USB-Leser;
6. `vd0`.

Vor 1.15.0 kam ein TamXOs-Stick, der neben der Karte im Pi steckt, vor
der Karte, und sein leerer Bereich wäre als Wurzel formatiert worden
(M93).

| Teil | Bei einer Karte von 1024 MiB |
| --- | --- |
| die Wurzel | `mmc0`, die ganze Platte |
| TamFS | Sektoren 1064960 bis 2097151, die Partition ab ihrem Sektor 8192 |
| `/boot` | Sektoren 8192 bis 1056767, die erste FAT-Partition (0x0B oder 0x0C) |
| der Setup-Block | 8 Sektoren in TamFS, Sektor 1064968 |

`kernel_disk_boot` ruft `gpt_card` statt `gpt_setup`, sodass der MBR
bleibt, und `gpt_window` setzt das Fenster. `esp_init` hängt `/boot`
ohne die Sperre einer geteilten Platte ein.

Seit 1.19.0 lässt `blkdev_use_card` zuerst eine leere TamFS-Partition am
Ende des MBR bis zum Ende der Karte wachsen, für ein Image, das
Raspberry Pi Imager, balenaEtcher oder `dd` kopierten, wie es ist (M97,
ADR 0147, [m97-design.md](m97-design.md)).

## Der Setup-Block

Mit `--keys <.env>` bekommt die Karte den Block von M52b, den der erste
Start liest und löscht:

```
TAMXOS-SETUP 1
user tam
hash <TAMXOS_PASSWORD>
encrypt no
access 0
card yes
seed <TAMXOS_HOST_SEED>
```

`seed` kommt nach `/etc/ssh/host_key`, und `card yes` lässt das Symbol
für Gast-Sätze weg. Ohne Passwort in der Datei bekommt die Karte keinen
Block.

## Tests

- Die `sdcard`-Tests des Seeds: die Markierung und das Ende ihres
  Sektors, der Block an seinem Platz, die Zeilen des Blocks, die
  Ablehnung eines Klartext-Passworts und eines falschen Seeds.
- `pi-boot-test`:
  - Es zieht für jeden Lauf ein Passwort und schreibt dessen Hash und
    einen Seed in den Block der Karte, dann startet es mit
    `-drive if=sd`.
  - Es prüft die Controller, `mmc0` am zweiten Host, die Zeile der
    Wurzel, den Block, das Formatieren, `/boot`, `SELFTEST OK (16
    checks, 4 skipped)`, die Anmeldung, `disks`, `ls /boot` und hello auf
    der Karte nach dem Neustart.

## 1.13.1 – Korrekturen nach dem ersten Start auf dem Pi

Der erste Start einer Karte auf einem echten Pi 400 kam bis zur
seriellen Shell, fand aber weder Board, GIC, Timer, Mailbox noch Karte:

- **Die Frame-Tabelle über dem Device Tree:** `pmm_place` legte die
  Frame-Tabelle ins erste freie RAM ab 1 MiB und mied nur den Kernel und
  die Speicherkarte. Die Firmware des Pi legt den Baum bei 0x100000 ab
  (`device_tree_address`), sodass die Tabelle ihn gleich nach `pmm_init`
  überschrieb. QEMU legt ihn bei 128 MiB ab. Die Tabelle geht jetzt an
  jedem Bereich vorbei, den die Karte nicht als nutzbar nennt
  (`pmm_test` 54).
- **Der Selbsttest der Seitentabellen mit echten Caches:** Er schrieb
  über eine Geräte-Abbildung eines Frames und las über die gecachte
  Identitätsabbildung zurück, die auf einem Cortex-A72 die alte Zeile
  liefert. Seine Seite bekommt jetzt den normalen Speichertyp.
- ACMD41 bekommt zwei Sekunden.

## 1.13.2 – Der Bildschirm des Pi

Auf dem Pi kam der Bildschirm beim zweiten Start, mit von Anfang an
eingeschaltetem Bildschirm; beim ersten Start gab die Firmware keinen,
weil sie keinen Bildschirm fand.

- `config.txt` bekommt `hdmi_force_hotplug=1`, sodass die Firmware HDMI
  auch dann treibt, wenn der Bildschirm beim Einschalten aus oder noch
  nicht erkannt ist.
- Gibt die Firmware keinen Bildschirm, nennt die Zeile, wie der Aufruf
  der Mailbox endete (`answered`, `no answer`, `no room to write`), den
  Code der Firmware und was zurückkam: Größe, Farbtiefe, Puffer und
  Zeilenlänge.
