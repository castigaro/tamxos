# M93 – PCIe und USB auf dem Pi (1.15.0)

Die zehnte Runde von [Roadmap 8](../roadmap8.md) bringt den
PCIe-Root-Complex des Raspberry Pi 400 und den USB-Controller VL805
dahinter in Gang, sodass die vorhandenen Treiber für xHCI, HID und
Massenspeicher die eingebaute Tastatur, eine Maus und USB-Sticks
erreichen (ADR 0142).

Register und Schritte wurden aus Linux'
`drivers/pci/controller/pcie-brcmstb.c` und
`drivers/reset/reset-raspberrypi.c` gelernt, nicht kopiert (ADR 0119).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/a64/pcie.tmxl` | den Root-Complex des BCM2711: seine Register, den Konfigurationszugriff, `a64_pcie_start` |
| `kernel/arch/a64/boot.tmxl` | `a64_pcie_boot` aus dem Device Tree, die Firmware des VL805 (`a64_pcie_vl805`), den Zweig in `arch_boot_pci` |
| `kernel/pci.tmxl` | `pci_bridge_open`, `pci_use_offset` und die CPU-Adresse in `pci_bar_address`, `pci_use_dma`, `pci_dma_prepare`, `pci_dma_sync` |
| `kernel/fdt.tmxl` | `fdt_pci_dma_range`, beide über `fdt_pci_window` |
| `kernel/usb/xhci.tmxl` | die Hooks `xhci_dma_prep` und `xhci_dma_sync` |
| `kernel/usb/msc.tmxl` | die Puffer des Controllers auf 64-Byte-Zeilen (`msc_dma`, `msc_buf`) |
| `kernel/arch/a64/mbox.tmxl` | der Puffer auf ganzen Zeilen, alte Antworten weggelesen, nur die eigene Antwort |
| `kernel/main.tmxl` | richtet beide Hooks auf `pci.tmxl`; `nic` übersprungen ohne Netzwerkkarte am PCI |
| `kernel/blkdev.tmxl` | `blkdev_card_root`: die Karte im SD-Steckplatz vor den TamXOs-Platten |
| `kernel/arch/a64/mmu.tmxl`, `kernel/arch/x86/mmu.tmxl`, `kernel/arch/test/arch.tmxl` | `arch_dma_flags`, `arch_dma_clean` |

## Der Device Tree

Der Knoten `/scb/pcie@7d500000` sitzt am Bus `scb`, dessen `ranges` sein
`reg` 0x7D500000 auf 0xFD500000 übersetzen (0x9310 Byte Register).

| Eigenschaft | Wert auf dem Pi 400 | Verwendung |
| --- | --- | --- |
| `ranges` | 32-Bit-Speicher an Busadresse 0xC0000000, CPU 0x600000000, 1 GiB | das ausgehende Fenster und die BARs |
| `dma-ranges` | in der Datei Bus 0 an CPU 0, 3 GiB; beim Start schreibt die Firmware Bus 0x400000000 an CPU 0, 4 GiB | höchstens eine niedrigere DMA-Grenze |
| `interrupts` | SPI 148 (`pcie`, `msi`) | nicht verwendet |
| `interrupt-map` | INTA an SPI 143 | nicht verwendet: der Controller wird abgefragt |
| `dma-coherent` | fehlt | DMA geht an den Caches vorbei |

QEMUs `raspi4b` emuliert kein PCIe und entfernt den Knoten, bevor es den
Baum übergibt; der Start meldet dann `pci: no host bridge in the device
tree`.

## Der Root-Complex

Register nach ihrem Byte-Versatz von der Basis:

| Versatz | Register | Verwendung |
| --- | --- | --- |
| 0x0000 | der Konfigurationsraum des Root-Ports | Bus 0, Gerät 0 |
| 0x00BC | der Link-Status des Root-Ports (PCIe-Capability an 0xAC) | Tempo und Breite im Log |
| 0x0188 | eingehende Byte-Reihenfolge | BAR2 Little-Endian (Bits 2 und 3 gelöscht) |
| 0x043C | die Klasse des Root-Ports | 0x060400, eine PCI-zu-PCI-Brücke |
| 0x4008 | die Einstellungen des Busses | SCB-Zugriff, nicht unterstützte Anfragen lesen alle Einsen, Bursts von 128 Byte, RCB-Modi, die Größe von SCB0 in Bit 27 bis 31 |
| 0x400C, 0x4010 | ausgehendes Fenster 0: die Busadresse | 0xC0000000 |
| 0x402C + 8k | eingehende Fenster BAR1 bis BAR3: unteres Wort mit dem Größenfeld in Bit 0 bis 4, oberes Wort | nur BAR2 |
| 0x4068 | Zustand: Root-Modus 0x80, Data Link aktiv 0x20, PHY-Link 0x10 | |
| 0x4070 | ausgehendes Fenster 0: Basis und Grenze in MiB, Bit 4 bis 15 und 20 bis 31 | |
| 0x4080, 0x4084 | die oberen Bits der MiB von Basis und Grenze | 6 für 0x600000000 |
| 0x4204 | der PHY: Bit 27 schaltet ihn ab | gelöscht |
| 0x8000 | Datenfenster einer Funktion hinter dem Root-Port | |
| 0x9000 | Index: Bus in Bit 20 bis 27, Gerät 15 bis 19, Funktion 12 bis 14 | |
| 0x9210 | Resets: Bit 1 die Brücke, Bit 0 PERST# | |

`a64_pcie_start(base, cpu, bus, size, dma)`:

1. die Brücke im Reset und PERST# gesetzt, 200 µs, die Brücke aus dem
   Reset, der PHY an, 200 µs;
2. die Einstellungen des Busses;
3. BAR1 aus, BAR2 an Busadresse 0 mit der Größe des RAM aus
   `dma-ranges`, aufgerundet auf eine Zweierpotenz, BAR3 aus; das
   Größenfeld ist 0x1C bis 0x1F für 4 bis 32 KiB und 1 bis 21 für
   64 KiB bis 64 GiB;
4. der Zustand muss den Root-Modus melden, sonst `pcie: the controller
   is not in root mode`;
5. die Größe von SCB0 als log2 des Fensters weniger 15 (17 für 4 GiB);
6. die Klasse, das ausgehende Fenster, die Byte-Reihenfolge;
7. PERST# aus, 100 ms, dann der Link alle 5 ms bis zu 100 ms lang
   abgefragt; beide Link-Bits, sonst `pcie: the link stays down`.

Die Wartezeiten zählen Mikrosekunden von `a64_pcie_clock`, `arch_us`,
außer der Host-Test setzt eine eigene Uhr.

## Konfigurationszugriff

`a64_pcie_boot` richtet `pci_cfg_read` und `pci_cfg_write` auf
`a64_pcie_cfg_read` und `a64_pcie_cfg_write`:

- Bus 0: Gerät 0, Funktion 0 ist der Root-Port an der Basis plus dem
  Versatz; jedes andere Gerät und jede andere Funktion liest alle
  Einsen;
- ein Bus dahinter: nur Gerät 0, wie hinter einem PCIe-Port; der Index
  nimmt Bus und Funktion, das Datenfenster den Versatz;
- nichts jenseits von 4 KiB und nichts hinter dem Root-Port, solange der
  Link unten ist, denn ein solcher Zugriff bricht ab.

Index und Datenfenster sind zwei Zugriffe; Konfigurationszugriffe
geschehen beim Start und über `pci` in der Shell.

## Der Bus hinter der Brücke

`a64_pcie_boot(node)` nach `a64_pcie_start`:

1. `pci_bridge_open(0, 0, 0, 1, 1, 0xC0000000, 0x100000000)`: Busse 1
   bis 1, das Speicherfenster über den ausgehenden Bereich (Basis
   0xC000, Grenze 0xFFF0 an 0x20), das I/O-Fenster an 0x1C und das
   Prefetch-Fenster an 0x24 geschlossen (Basis über der Grenze),
   Speicherdekodierung und Busmaster an;
2. `pci_scan`, das den Root-Port und den VL805 (1106:3483) an Bus 1
   findet;
3. `pci_use_offset(0x540000000)` und `pci_use_dma(0xC0000000, true)`:
   Geräte erreichen das RAM unterhalb der Busadresse des ausgehenden
   Fensters, das meiste, was ein eingehendes Fenster an Busadresse 0
   gibt; ein Eintrag von `dma-ranges` an Busadresse 0 kann es nur
   senken, einer anderswo bräuchte einen Versatz in jeder DMA-Adresse
   und wird übergangen;
4. `pci_assign` aus dem Fenster [0xC0000000, 0x100000000), keine
   INTx-Leitung;
5. für jeden xHCI hinter dem Root-Port der Mailbox-Tag 0x00030058 mit
   seiner Adresse `bus << 20 | dev << 15 | func << 12` (0x100000), eine
   Millisekunde Warten, und die BARs neu geschrieben, wenn sie danach
   anders lesen;
6. eine Zeile: `pcie: link up at gen G xW, memory window at …, dma below
   …, N functions, B bars assigned, L usb firmware loaded`; davor eine
   Zeile je Eintrag von `ranges` und `dma-ranges`.

## DMA ohne Kohärenz

`pci_dma_prepare(addr, size)` (Speicher, den ein Treiber für seinen
Controller hält):

- false, wenn der Bereich jenseits von `pci_dma_end` endet (Geräte
  erreichen nur die ersten 3 GiB);
- auf einem Rechner, dessen DMA an den Caches vorbeigeht: die Seiten an
  ihrer Identitätsadresse neu abgebildet mit `PAGE_WRITE | PAGE_NO_EXEC
  | PAGE_GLOBAL` und `arch_dma_flags()`, dann `arch_dma_clean`, damit
  keine schmutzige Zeile später überschreibt, was das Gerät schrieb.

`pci_dma_sync(addr, size)` (ein Puffer, den eine Übertragung an Ort und
Stelle liest oder schreibt): dieselbe Grenze und `arch_dma_clean` vor
der Übertragung und nach einer in den Puffer.

| Name | aarch64 | x86 | Platzhalter |
| --- | --- | --- | --- |
| `arch_dma_flags()` | `PAGE_WRITE_THROUGH`, den das Eintragsformat zu normalem, nicht cachebarem Speicher macht (AttrIndx 2 der MAIR des Laders) | 0: Geräte schnüffeln | 0 |
| `arch_dma_clean(addr, len)` | `dc civac` über den Bereich, dann `dsb sy` (`a64_clean_poc`) | nichts | nichts |

Der xHCI-Treiber:

- `xhci_init` bereitet den Speicher der Controller vor, `XHCI_MAX_CTRLS
  × XHCI_AREA` Byte ab dem seitenbündigen Anfang von `xhci_dma`: nur
  Seiten ganz innerhalb des Statics, damit kein Nachbar, dessen Atomics
  cachebaren Speicher brauchen, nicht cachebar wird;
- `xhci_scratchpads` bereitet seine Seiten vor;
- `xhci_bulk` gleicht den Puffer des Aufrufers vor der Übertragung und
  nach einer hinein ab; Control- und Interrupt-Übertragungen laufen über
  Bounce-Puffer im Speicher der Controller;
- vor einem `mmio@`-Schreiben steht `dmb oshst`, sodass die TRBs vor der
  Doorbell im Speicher sind.

Ein Puffer, den `pci_dma_sync` abgleicht, belegt ganze 64-Byte-Zeilen,
die er mit nichts teilt: Das Zurückschreiben nach einer Übertragung
hinein schriebe sonst die schmutzige Zeile eines Nachbarn mit den alten
Bytes des Puffers über das, was das Gerät schrieb. Der
USB-Massenspeichertreiber hält CBW, CSW, Sense-Daten und Daten in
`msc_dma` an 64-Byte-Grenzen (`msc_buf`).

## Die Mailbox

Die Firmware schreibt ihre Antwort in den Mailbox-Puffer im RAM. Auf dem
echten Pi schlug der Aufruf in manchen Builds fehl, mit dem Antwortcode
0 und gefüllten Tags: `a64_mbox_last`, das der Aufruf beim Warten
schreibt, lag in der ersten Cache-Zeile des Puffers, und das
Zurückschreiben nach der Antwort schrieb diese Zeile mit dem alten Code
zurück. Seit 1.15.0:

- beginnt der Puffer an einer 64-Byte-Grenze von `a64_mbox_room` mit
  mindestens einer Zeile dahinter, teilt also keine Zeile;
- liest der Aufruf Antworten, die noch in der Mailbox liegen, vor dem
  Schreiben weg;
- zählt nur die Antwort, die seinen Puffer nennt.

## Die Wurzelplatte

`blkdev_choose_root` nimmt eine markierte Karte im eigenen
SD-Steckplatz des Rechners (Art `mmc`, `blkdev_card_root(true)`) nach
der Platte, von der die Firmware startete, und vor jeder TamXOs-Platte;
eine Karte auf einer anderen Art von Platte kommt nach ihnen
(`blkdev_card_root(false)`). Auf dem echten Pi erschien ein
TamXOs-Live-Stick, seit dieser Runde lesbar, als `ub0` mit leerem
TamFS-Bereich, den die alte Reihenfolge zur Wurzel gemacht und
formatiert hätte (`blkdev_test` 22).

## Eine Karte jeder Größe

`scripts/write-stick.ps1` schreibt das 1 GiB große Image einer SD-Karte
auf eine größere Karte und vergrößert dann die Partition vom Typ 0x7F
bis zum Ende der Karte: die Größe im MBR-Eintrag, und die letzten 4 KiB
der Partition genullt, sodass der TamFS-Bereich leer ist und der erste
Start die ganze Karte formatiert (`Grow-CardPartition`). Der erste Block
von TamFS ist im Image schon leer. `-TargetFile` macht dasselbe in eine
Datei; `pi-boot-test` startet eine so vergrößerte Karte von 2 GiB
(TamFS 1064960-4194303).

## Der Selbsttest

`nic` wird mit `no network card on pci` übersprungen, wenn keine
Funktion der Klasse 2 am PCI hängt (`pci_count_class`), wie auf dem Pi,
dessen Bus nur den USB-Controller trägt; das Ethernet des Pi kommt mit
M94.

## Auf dem echten Pi 400

Über das Netz gestartet (ADR 0141):

```
pcie: range of space 2: bus 0x00000000c0000000 cpu 0x0000000600000000 size 0x0000000040000000
pcie: dma-range of space 2: bus 0x0000000400000000 cpu 0x0000000000000000 size 0x0000000100000000
pcie: bridge at 0x00000000fd500000 size 0x0000000000009310
pcie: link up at gen 2 x1, memory window at 0x0000000600000000 for bus 0x00000000c0000000, dma below 0x00000000c0000000, 2 functions, 1 bars assigned, 1 usb firmware loaded
usb: xhci 1106:3483 ports 5 slots 16 polled
usb: hub 2109:3431 on xhci0 port 1 ports 4
usb: keyboard+mouse 046d:c52b on xhci0 port 1.1
usb: keyboard+tablet 04d9:0007 on xhci0 port 1.4
```

Die Tastatur ist 04d9:0007 hinter dem Hub des VL805; die Maus kam über
einen Empfänger von Logitech. Der Nutzer meldete sich mit beiden am
Desktop an. `SELFTEST OK (17 checks, 3 skipped)`.

Eine Karte von 59,5 GiB, mit `write-stick.ps1` geschrieben, kam mit
`root disk mmc0 (mmc card, TamFS 1064960-124735487, …)`, formatierte
ihr TamFS beim ersten Start und richtete 1977 MiB Swap ein, da der
Datenträger über 16 GiB liegt.

## Tests

- `kernel/arch/a64/tests/pcie_test.tmxl` über 0x9310 Byte RAM: der
  Konfigurationszugriff des Root-Ports, von Bus 1 und 2 mit Link oben
  und unten, die Größenfelder und die Register, die `a64_pcie_start`
  hinterlässt mit einem Link, der kommt, einem, der unten bleibt, und
  einem Controller außerhalb des Root-Modus.
- `pci_test` 41 bis 48: die CPU-Adresse eines BAR, Busse und Fenster
  des Root-Ports, die DMA-Grenze, die Zahl einer Klasse.
- `blkdev_test` 22: die Karte im SD-Steckplatz bleibt Wurzel neben
  einem TamXOs-Stick, der ohne sie Wurzel ist.
- `fdt_test` 100 bis 104 auf der Fixture `pi.dtb`, die den PCIe-Knoten
  hinter dem Bus `scb` erhält.
- `pi-boot-test`: QEMU entfernt den Knoten, und der Start geht ohne USB
  weiter.
- Der echte Pi über das Netz (ADR 0141).

## 1.15.1 – Der Bildschirm auf dem Pi

TamX Invaders lief auf dem Pi, aber langsam. Zwei Ursachen auf aarch64:

- Die Identitätsabbildung gibt jeden 2-MiB-Block außerhalb des RAM als
  Gerätespeicher (`arch_mmu_device_unless_ram`). Der Framebuffer der
  Firmware liegt im Speicher der VideoCore jenseits des ARM-RAM, also war
  jedes Pixel ein Schreiben auf Gerätespeicher, das auf seine Antwort
  wartet, vier je logischem Pixel bei Skalierung 2. `a64_mbox_screen`
  bildet den Framebuffer jetzt neu als normalen, nicht cachebaren
  Speicher ab (`PAGE_WRITE_THROUGH`), der die Schreibzugriffe puffert und
  zusammenfasst; die Anzeige liest das RAM ohnehin an den Caches vorbei.
- `fb_base` ist ein `mmio@u32`, und der AArch64-Codegenerator setzt vor
  jedes `mmio@`-Schreiben ein `dmb oshst`. `fb_pixel` und `fb_row`
  schreiben jetzt über `fb_mem()`, dieselbe Adresse als einfacher
  Zeiger, sodass keine Barriere zwischen zwei Pixeln steht. x86 erzeugt
  für beide Räume dieselben Schreibzugriffe.

QEMUs `raspi4b` und `virt` (ramfb im RAM) zeigten beides nicht. Auf dem
echten Pi lief das Spiel danach besser, aber noch nicht flüssig; der
Rest ist sein eigenes f64-Rendern im Code des AArch64-Generators, für
M96.
