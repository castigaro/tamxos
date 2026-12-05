# M90 – Geräte auf ARM in QEMU und die Instanz `tamxos-arm` (ab 1.11.0)

Die siebte Runde von [Roadmap 8](../roadmap8.md) gibt TamXOs auf ARM
die Geräte von QEMUs `virt`-Maschine:

- M90a bringt PCIe aus dem Device Tree mit BARs, die TamXOs selbst
  vergibt, MSIs über den GICv2m-Rahmen, fw_cfg für die Schlüssel und
  den ramfb-Bildschirm; die vorhandenen Treiber für virtio, e1000 und
  xHCI laufen unverändert (ADR 0138).
- Die Instanz `tamxos-arm` mit den Testskripten und dem Selbstbau auf
  ARM zog nach M96, weil der erste Start des Pi von seiner SD-Karte
  nichts davon braucht.

## M90a – Geräte auf ARM (1.11.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/fdt.tmxl` | `fdt_phandle`, `fdt_pci_range`, `fdt_pci_irq` |
| `kernel/pci.tmxl` | `PciWindows`, `pci_assign`, `pci_endpoints`, ECAM auf einer Maschine ohne Ports |
| `kernel/fwcfg.tmxl` | Verzeichnis und Einträge von fw_cfg hinter den Hooks einer Architektur |
| `kernel/arch/x86/fwcfg.tmxl` | die Ports 0x510 und 0x511 hinter diesen Hooks |
| `kernel/arch/a64/fwcfg.tmxl` | die Register des Device Tree hinter diesen Hooks, das Schreiben per DMA |
| `kernel/arch/a64/pio.tmxl` | das I/O-Fenster hinter `arch_io_*` |
| `kernel/arch/a64/gic.tmxl` | der GICv2m-Rahmen, `arch_irq_attach` für Vektoren, `arch_irq_line_on`, `arch_msi_*`, `a64_gic_attach` |
| `kernel/arch/a64/boot.tmxl` | fw_cfg in `arch_boot_firmware`, ramfb in `arch_boot_runtime`, die Host-Bridge in `arch_boot_pci` |
| `kernel/main.tmxl` | die Selbsttests, übersprungen ohne PCI-Funktion außer Bridges |

### Die Host-Bridge

`arch_boot_pci` läuft vor dem Scan von `kmain`:

1. Der GICv2m-Rahmen des Baums, dessen Typregister seine SPIs nennt
   (auf `virt` 64 ab 80): `pci: msi through the gicv2m frame at …`.
2. Der Knoten `pci-host-ecam-generic`: sein `reg` ist ECAM, `bus-range`
   seine Busse, von denen die ersten 16 abgebildet werden.
3. `pci_use_ecam`, das auf einer Maschine ohne Ports ECAM behält, wenn
   das Fenster am ersten Bus eine Funktion liest.
4. Die Fenster aus `ranges` (Raum 1 I/O, 2 32-Bit-Speicher), jedes
   unter 4 GiB: `pci: i/o window at …`, `pci: memory window at …`.
5. `pci_scan`, dann `pci_assign` mit den Fenstern und `a64_pci_line`,
   das `fdt_pci_irq` fragt.

| `virt` | Wert |
| --- | --- |
| ECAM | 0x4010000000, 256 MiB |
| I/O-Fenster | Ports 0 bis 0xFFFF bei 0x3EFF0000 |
| 32-Bit-Speicherfenster | 0x10000000, 0x2EFF0000 Bytes |
| INTx | SPI 3 bis 6 (GIC 35 bis 38), je Slot gedreht |
| GICv2m | 0x08020000, SPIs 80 bis 143 |

### BARs

`pci_assign(w, line_of)` behandelt jede Funktion vom Typ 0 der Tabelle:

- Die Dekodierung geht aus, dann wird jede BAR mit lauter Einsen
  vermessen.
- Eine I/O-BAR nimmt das nächste Stück des I/O-Fensters ab 0x1000,
  eine Speicher-BAR, auch eine 64-Bit-BAR, das nächste Stück des
  Speicherfensters, mindestens eine Seite. Jedes Stück ist auf seine
  Größe ausgerichtet, und eine BAR, die nicht passt, bekommt 0.
- Die GIC-Nummer des Pins aus `line_of` kommt ins Line-Register, 0xFF
  für keine.
- I/O- und Speicherdekodierung gehen an, wo eine BAR eine Adresse
  bekam; die Tabelle übernimmt BARs und Line zurück.

`pci_endpoints` zählt die Funktionen, die keine Bridge sind; ohne eine
werden die Selbsttests der Karte, der Platte und des Dateisystems
übersprungen.

### Ports und Interrupts

| Name | Auf aarch64 |
| --- | --- |
| `arch_io_read*`, `arch_io_write*` | Byte, Wort oder Doppelwort an der CPU-Adresse des I/O-Fensters plus Port; außerhalb des Fensters lauter Einsen und nichts |
| `arch_irq_attach(v, p)` | behält p für den Vektor v ab `IRQ_BASE`; mit GICv2m-Rahmen hängt es p auch an den SPI first + v − `IRQ_BASE`, flankengesteuert |
| `arch_msi_ok` | ein GICv2m-Rahmen ist da |
| `arch_msi_address` | der Rahmen plus 0x40 (`MSI_SETSPI_NS`) |
| `arch_msi_data(v)` | dieser SPI |
| `arch_irq_line_on(line, v)` | hängt, was v hält, an die INTx-Line, pegelgesteuert |
| `a64_gic_attach(id, p)` | die GIC-Nummer selbst, für Timer, UART und SGIs |

Die Vektoren der Treiber liegen zwischen 43 und 64 (virtio-net 43 und
48, e1000 49, xHCI 50), also die SPIs 91 bis 112.

### fw_cfg

`kernel/fwcfg.tmxl` hält, was beide Maschinen teilen: die Signatur, das
Dateiverzeichnis an Selektor 0x19 und die Einträge. Zwei Hooks,
`fwcfg_select_hook` und `fwcfg_byte_hook`, erreichen das Gerät:

| Maschine | Auswahl | Byte |
| --- | --- | --- |
| x86 | Port 0x510, 16 Bit | Port 0x511 |
| aarch64 | das Register bei 8, big-endian | das Register bei 0 |

`a64_fwcfg_write(name, data, len)` schreibt eine Datei per DMA:
- Es braucht das DMA-Bit in Eintrag 1.
- Ein Satz aus Steuerung, Länge und Adresse, alle big-endian, bekommt
  als Steuerung Selektor << 16 | Auswahl | Schreiben.
- Seine Adresse kommt ins DMA-Register, die obere Hälfte zuerst.
- Die Steuerung des Satzes liest 0, wenn es fertig ist, und hat bei
  einem Fehler Bit 0 gesetzt.

### Der Bildschirm

Mit der Datei `etc/ramfb` von 28 Bytes nimmt `arch_boot_runtime` die
Frames für 1280x800 Pixel und schreibt, big-endian:

| Versatz | Feld |
| --- | --- |
| 0 | die Adresse, 8 Bytes |
| 8 | das Format XRGB8888 (0x34325258) |
| 12 | Flags 0 |
| 16 | Breite 1280 |
| 20 | Höhe 800 |
| 24 | Zeilenlänge 5120 |

Die BootInfo nennt dann diesen RAM als ihren Framebuffer mit
32-Bit-Pixeln, und `fb_init` zeichnet darauf wie auf den Framebuffer
der Firmware. Weitere Modi gibt es nicht.

### Tests

- `pci_test` 30 bis 40: BARs einer vorgetäuschten Funktion (I/O von 64
  Bytes, 32-Bit-Speicher von 256 Bytes, 64-Bit-Speicher von 16 KiB,
  eine nicht vorhandene BAR, 32-Bit-Speicher von 1 MiB), ihre
  INTx-Line, die Dekodierung, Fenster, die ausgehen, `pci_endpoints`.
- `fdt_test` 70 bis 81: die drei Fenster der Host-Bridge von `virt`,
  ihre INTx-Lines je Slot und Pin, `fdt_phandle`.
- `fwcfg_test` (aus `kernel/arch/x86/tests/` verschoben) 20 bis 26: die
  Signatur, der Gang durchs Verzeichnis und das Lesen einer Datei über
  vorgetäuschte Hooks.
- `arm-boot-test`:
  - In EL2 mit 4 Kernen startet es mit einer leeren virtio-Platte,
    virtio-net, den Schlüsseln aus fw_cfg, ramfb und dem xHCI mit
    Tastatur und Tablet und prüft die Zeilen von PCI, Platte, DHCP,
    Schlüsseln, Bildschirm und USB mit jedem Selbsttest.
  - Es meldet sich mit tams Schlüssel über SSH an. Über QMP schickt es
    eine Taste und eine Bewegung des Tablets, deren erste Berichte die
    USB-Treiber erreichen, und nimmt QEMUs Bild des Bildschirms, die
    lokale Anmeldung.
  - Es findet die mit `append` geschriebenen Programme nach dem Neustart
    auf der Platte.
  - In EL1 mit 2 Kernen startet es mit e1000 und der Platte, in EL2 mit
    1 Kern ohne Geräte, wo die Selbsttests von Karte, Platte und
    Dateisystem übersprungen werden.
