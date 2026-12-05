# M62 – Geräte übergeben

ADR 0089 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.49.0 (0.49.1 nach dem Lenovo), der fünfte Meilenstein von Roadmap 5: Ein PCI-Gerät verlässt
TamXOs und wird das des Gasts. Seine Register erscheinen im Adressraum
des Gasts, seine DMA geht durch die IOMMU aus M57
(`docs/kernel/m57-design.md`) mit einer Kopie der EPT-Tabellen des
Gasts, seine Interrupts erreichen die virtuelle CPU des Gasts aus M59b
über einen Vektor des Wirts, und wenn der Gast endet, kommt das Gerät
zu TamXOs zurück. Das Gerät sitzt auf dem PCI-Bus des Gasts aus M60a
(`docs/kernel/m60a-design.md`) neben den virtio-Geräten.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/iommu.tmxl` | der Treiber für das DMA-Remapping von VT-d im Legacy-Modus: die Root- und Kontexttabellen, die Registerfolgen und Invalidierungen, die Kopie der EPT eines Gasts je Gerät (`iommu_copies`), die Fehlereinträge; `iommu_init`, `iommu_ready`, `iommu_unit_for`, `iommu_enable`, `iommu_disable`, `iommu_on`, `iommu_give`, `iommu_take`, `iommu_faults`, `iommu_fault_count`, `iommu_unit_ready`, `iommu_unit_on`, `iommu_unit_enable`, `iommu_domain_of`, `iommu_copy_ept`, `iommu_sl_free`, `iommu_table`; die Hooks `iommu_reg_read`, `iommu_reg_write`, `iommu_frame`, `iommu_frame_free`, `iommu_cache_flush`, `iommu_log` |
| `kernel/pci.tmxl` | `PciDevice.owner`, `PCI_OWNER_FREE`, `PCI_OWNER_TAMXOS`, `PCI_OWNER_GUEST`, `pci_claim`, `pci_set_owner`, `pci_claim_class`, `pci_owner_name`, `pci_find_bdf`, `pci_parse_bdf`, `pci_hex_digit`; der Besitzer in `pci_print` |
| `kernel/virtio_blk.tmxl`, `kernel/net/virtio_net.tmxl`, `kernel/net/e1000.tmxl`, `kernel/net/igb.tmxl`, `kernel/net/rtl8169.tmxl`, `kernel/ahci.tmxl`, `kernel/nvme.tmxl`, `kernel/usb/xhci.tmxl` | ein `pci_claim` dort, wo jeder Treiber sein Gerät nimmt |
| `kernel/main.tmxl` | `pci_claim_class(3)` nach `pci_print`, `iommu_init()` nach `virt_init()` |
| `kernel/virt/shelliommu.tmxl` | der Shell-Befehl `iommu [on|off]` |
| `kernel/virt/guest.tmxl` | `VM_PCI_PASS` 6, `VM_PCI_DEVS` 8, `VM_PASS_MAX` 2, `VM_PASS_MMIO_BASE`, `VM_PASS_IO_BASE`, `VM_PASS_IO_STEP`, `VM_PASS_VECTOR_FIRST`; die Felder `pass_*` von `VmPciDev` und `Guest` |
| `kernel/virt/vmpass.tmxl` | das Gerätemodell eines übergebenen Geräts: `vmpass_attach`, `vmpass_detach`, `vmpass_cfg_byte`, `vmpass_cfg_write`, `vmpass_io_in`, `vmpass_io_out`, `vmpass_irq` mit den Handlern `vmpass_irq0` bis `vmpass_irq3` auf 53 bis 56, `vmpass_poll`, `vmpass_free_slot`, `vmpass_count`, `vmpass_io_dev`, `vmpass_why` |
| `kernel/virt/vmpci.tmxl` | `vmpci_add_pass`; die Konfigurationsbytes eines Platzes `VM_PCI_PASS` gehen an vmpass |
| `kernel/virt/vmdev.tmxl` | die Ports `0xC200` bis `0xC3FF` gehen an `vmpass_io_in`/`vmpass_io_out`; die virtio-Ports eines Platzes mit einem übergebenen Gerät lesen lauter Einsen |
| `kernel/virt/vmint.tmxl` | `vmint_poll` ruft zuerst `vmpass_poll` |
| `kernel/nvme.tmxl` | `NvmeCtrl.released`, `nvme_ctrl_of`, `nvme_release`, `nvme_reclaim`, `nvme_ctrl_busy`, `nvme_disk_slot` |
| `kernel/blkdev.tmxl` | `blkdev_refresh`, `blkdev_away`, `blkdev_driver_index`; `blkdev_find` überspringt eine abwesende Platte |
| `kernel/virt/vm.tmxl` | `VmStartDevs`, die Startcodes 10 bis 15, `vm_pci_index`, `vm_pass_give`, `vm_pass_back`; `vm_start_linux` nimmt die Geräte, `vm_end` gibt sie zurück |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm start … pci <bdf>`, `shell_vm_start_devs`, `shell_vm_device_fail`, der Teil `pci` der Liste, die Zeilen für Gebrauch und Hilfe, der Besitzer auf jeder Zeile von `pci`, der Anschluss von `iommu`, `disks` ohne abwesende Platte |
| `kernel/virt/ept.tmxl` | `EPT_SHARED` von Bit 11 auf Bit 52 verschoben |
| `docker/run-qemu.sh` | die einmalige Datei `/data/passnic` |
| `docker/guest/make-guest.sh` | die Module `e1000e`, `nvme_core`, `nvme` und die HD-Audio-Gruppe, aufgelöst aus `modules.dep` |
| `kernel/virt/tests/iommu_test.tmxl`, `vmpass_test.tmxl` | Host-Tests der neuen Teile |
| `kernel/tests/nvme_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl`, `vmdev_test.tmxl`, `ept_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `scripts/pass-test.ps1` | die Übergabe auf `tamxos-next` |

## Der IOMMU-Treiber

### Die Tabellen

`kernel/virt/iommu.tmxl` steuert das DMA-Remapping von VT-d im Legacy-Modus
auf den Einheiten von `virt_units` (M57). Sein Zustand sind einfache
Statics des ersten Kerns; jede öffentliche Prozedur ist `in any` und
läuft auf dem ersten Kern (`kmain`, `vm_start_linux`, `vm_end`, die
Shell). Eine Einheit wird nur benutzt, wenn ihr `CAP` Pass-Through und
vierstufige Tabellen anbietet (SAGAW Bit 2); ohne eine solche Einheit
ist `iommu_ready()` falsch, und nichts wird eingeschaltet.

Jede brauchbare Einheit bekommt eine Root-Tabelle, eine Seite mit 256
Einträgen zu 16 Bytes, einen je Bus (Bit 0 vorhanden, Bits 63:12 die
Kontexttabelle). Jeder Bus mit einem Gerät aus `pci_devices` bekommt
eine Kontexttabelle mit 256 Einträgen nach `dev × 8 + func`: Das untere
Qword hält vorhanden (Bit 0), die Übersetzungsart (Bits 3:2, `10`
Pass-Through, `00` Second-Level) und die Wurzel der Second-Level-Tabelle
(Bits 63:12); das obere Qword die Adressbreite (Bits 2:0) und die
Domain-ID (Bits 23:8). Jede Funktion, die der PCI-Scan gefunden hat,
bekommt einen Pass-Through-Eintrag in der Domain `IOMMU_DID_HOST` (1)
mit der größten Breite, die SAGAW anbietet. Eine Funktion, die der Scan
nicht gefunden hat, bleibt ohne Eintrag, also ist ihre DMA gesperrt,
sobald ihre Einheit übersetzt. Die Frames sind genullte Seiten von
`PMM_OWN_KERNEL` aus dem Hook `iommu_frame`.

### Die Registerfolgen

Die Register werden über `iommu_reg_read(base, off, bytes)` und
`iommu_reg_write(base, off, bytes, v)` gelesen und geschrieben,
standardmäßig als ungecachtes MMIO. Jedes Schreiben von `GCMD` (0x18)
ist `(GSTS & 0x96FFFFFF) | bit`, sodass ein Befehl nie aus Versehen ein
einmaliges Bit löscht und TE bleibt, wie es ist.

`iommu_init` (`in boot`, gleich nach `virt_init`) tut je Einheit:

1. zuerst die Übersetzung aus, wenn `GSTS.TES` gesetzt ist;
2. `FECTL` (0x38) = IM, sodass Fehlerereignisse nie einen Interrupt
   auslösen;
3. die Caches geleert (`iommu_cache_flush`, `wbinvd`), wenn `ECAP.C` 0
   ist wie bei QEMUs Einheit, da die Einheit die Tabellen dann aus dem
   Speicher liest, nicht über den Cache;
4. `RTADDR` (0x20) = die Root-Tabelle, `GCMD.SRTP` (Bit 30) gesetzt und
   auf `GSTS.RTPS` gewartet;
5. die Invalidierung: `GCMD.WBF`, wenn `CAP.RWBF`, dann `CCMD` (0x28) =
   ICC global, abgefragt, bis Bit 63 frei ist, dann das IOTLB-Register
   bei `ECAP.IRO × 16 + 8` = IVT global mit Drain für Lesen und
   Schreiben, ebenso abgefragt.

Die Übersetzung bleibt aus, und das Log zeigt `iommu: <n> units ready`
oder `iommu: none`. Ein Befehl, der nicht innerhalb von `IOMMU_POLLS`
fertig wird, schreibt `iommu: invalidation timed out` ins Log.

`iommu_give` und `iommu_take` ändern einen Kontexteintrag in vier
Schritten: das untere Qword auf 0 (nicht vorhanden), die Invalidierung,
das obere Qword geschrieben, das untere Qword geschrieben, wieder die
Invalidierung. Die Invalidierungen sind immer global, der Kontext-Cache
wie der IOTLB; QEMUs Einheit ist im Caching Mode (`CAP.CM`), also
braucht jede Änderung eine, und ein echter Chipsatz nimmt sie hin. In
`CCMD` steht die Source-ID in den Bits 31:16 und die Domain-ID in den
Bits 15:0.

### Die Kopie der EPT

Die IOMMU läuft nicht durch die EPT-Tabellen des Gasts: Ein EPT-Blatt
trägt den Speichertyp in den Bits 3 bis 6, die eine Einheit ohne
Unterstützung für Speichertypen reserviert (ADR 0089).
`iommu_copy_ept(ept_root, taken)` geht einmal durch die vier Stufen der
EPT und baut eigene Second-Level-Tabellen. Ein Eintrag mit einem der
Bits 0 bis 2 ist vorhanden; ein Blatt wird `(e & 0x000FFFFFFFFFF000) |
3` (Lesen und Schreiben, `IOMMU_SL_RW`, die Adresse `IOMMU_SL_ADDR`),
ein Verzeichniseintrag die nächste kopierte Tabelle `| 3`; die Bits 2
bis 11 und Bit 52 fallen weg. Gehen die Frames aus, wird alles
Genommene freigegeben, und die Antwort ist 0. `iommu_sl_free(table,
level)` gibt die Tabellen der Kopie frei, nie die Seiten des Gasts.

Die Kopie liegt je Gerät in `iommu_copies` (`IOMMU_COPIES` 8: `host`
der Index in `pci_devices` plus eins, `root`, `frames`;
`iommu_host_of`, `iommu_copy_drop`, `iommu_copy_frames`). Die Kopie
eines Gasts mit 256 MiB braucht 131 Frames für seinen RAM (128
Seitentabellen, ein Seitenverzeichnis, eine PDPT, eine PML4), 133 mit
den MSI-X-Seiten des Busses und eine Seitentabelle mehr je übergebene
2 MiB BAR-Raum. Diese Frames gehören dem Kernel und zählen nicht in
`g.frames` des Gasts.

### Übersetzung je Einheit

`iommu_give(d, ept_root, did)` findet die Einheit des Geräts
(`virt_unit_of`), nimmt den Platz des Geräts in `iommu_copies` oder
einen freien (`iommu: no room for another device`), macht die Kopie
(`iommu: no frames for the device's tables`), schreibt den
Kontexteintrag auf `root | 1` mit Breite 2 (vier Stufen, 48 Bit) und
der Domain `did` um, gibt dann die Kopie einer früheren Übergabe
desselben Geräts frei und hält die neue fest, und schaltet die
Übersetzung nur für diese Einheit ein (`iommu_unit_enable`: `GCMD.TE`,
auf `GSTS.TES` gewartet, `iommu: translation on, unit K`). Eine zweite
Einheit, etwa die der Grafik auf einem echten Chipsatz, bleibt außen
vor. Die Antwort ist falsch, wenn die Einheit keine Tabellen hat, die
Wurzel 0 ist oder die did 0, 1 oder über 0xFFFF; läuft die
Invalidierung in die Zeitgrenze, bleibt die neue Kopie, da die Einheit
gerade durch sie laufen könnte.

`iommu_take(d)` setzt den Eintrag zurück auf Pass-Through in
`IOMMU_DID_HOST`, invalidiert und gibt dann die Kopie frei; scheitert
das Umschreiben, bleibt die Kopie. Die Übersetzung bleibt an, solange
die Maschine läuft. `iommu_enable` schaltet jede Einheit ein (`iommu
on` der Shell), `iommu_disable` jede aus (`iommu: translation off`).
`iommu_domain_of(d)` ist die did des Geräts, plus `1 << 16`, wenn sein
Eintrag übersetzt, 0 ohne Eintrag.

### Die Fehler

`iommu_faults(out, cap)` gibt den Text von `FSTS` (0x34; Bit 1 PPF, Bit
0 PFO) und von jedem Fehlerregister (bei `CAP.FRO × 16`, `CAP.NFR + 1`
Stück) mit gesetztem Bit 127: `faults: N[, overflow]`, dann eine Zeile
je Eintrag, `fault reason 0x05 read 00:03.0 at 0x0000abcde000` – der
Grund (Bits 103:96), Lesen oder Schreiben (Bit 126), die Source-ID
(Bits 79:64) als `bus:dev.fn` und die Seite (Bits 63:12). Ein Eintrag
wird beim Lesen gelöscht, indem 1 in sein F-Bit geschrieben wird, der
Status, indem seine Bits zurückgeschrieben werden; die letzten
`IOMMU_FAULTS_KEPT` (8) Einträge bleiben, sodass sie weiter erscheinen.
`iommu_fault_count()` zählt alles je Gesehene. Nur die Shell und der
Test fragen die Fehler ab.

## Die Besitzer

`PciDevice.owner : u8` ist angehängt: `PCI_OWNER_FREE` 0,
`PCI_OWNER_TAMXOS` 1, `PCI_OWNER_GUEST` 2 plus der Platz des Gasts.
`pci_claim(d)` setzt den Besitzer TamXOs, `pci_set_owner(d, owner)`
jeden. Jeder Treiber beansprucht sein Gerät dort, wo er es genommen
hat:

| Treiber | Wo |
| --- | --- |
| virtio-blk | `virtio_blk_init`, wenn der Start gelang |
| virtio-net | `virtio_net_init`, nachdem der Start gelang |
| e1000 | `e1000_probe`, in seinem `if ok then` |
| igb | `igb_probe`, in seinem `if ok then` |
| Realtek | `rtl_probe`, in seinem `if ok then` |
| AHCI | `ahci_controller`, nachdem ABAR abgebildet ist, jeder Controller |
| NVMe | `nvme_setup` nach `c.func`, jeder Controller, sodass ein Zurückholen wieder beansprucht |
| xHCI | `xhci_setup` an seinem Anfang, jeder Controller |

Die Grafikkarte beansprucht `kmain` mit `pci_claim_class(3)` gleich
nach `pci_print`, da der Framebuffer von der Firmware kommt.
`pci_print` hängt an eine Zeile des Boot-Logs nur dann ` owner <name>`,
wenn der Besitzer nicht frei ist; `pci` in der Shell nennt den Besitzer
auf jeder Zeile (`free`, `tamxos`, `guest N`, `pci_owner_name`).
`pci_find_bdf(bus, dev, func)` findet ein Gerät, `pci_parse_bdf` liest
`00:1f.3` (Bus und Gerät hexadezimal, Funktion dezimal).

## Das Gerätemodell

### Auf dem Bus

`VM_PCI_DEVS` ist jetzt 8. Ein Linux-Gast mit Platte hat 1 blk, 2
Konsole, 3 Netz, 4 vsock, 5 shm; ein übergebenes Gerät nimmt den ersten
freien Platz (`vmpass_free_slot`, `VM_PCI_DEVS`, wenn keiner frei ist),
höchstens `VM_PASS_MAX` (2) je Gast. `vmpci_add_pass(g, n)` markiert
den Platz als `VM_PCI_PASS` (6), und seine Konfigurationsbytes gehen an
`vmpass_cfg_byte`/`vmpass_cfg_write`. Die virtio-Ports eines solchen
Platzes lesen lauter Einsen und nehmen nichts an.

### Anhängen und die BARs

`vmpass_attach(g, n, d)` (`in any`, erster Kern, gerufen nach
`vmpci_setup` und `vmshm_make`) kopiert den echten Header nach
`pass_hdr` und misst die echten BARs bei abgeschalteter Dekodierung des
Geräts: lesen, lauter Einsen schreiben, die Maske lesen, den Wert
zurückschreiben; ein 64-Bit-BAR bleibt ganz beim unteren Index.
Speicher-BARs werden ab `max(g.pass_mmio_next, VM_PASS_MMIO_BASE)`
(`0xE8000000`; seit 0.50.0 `0xC0000000`, der größte zuerst, unterhalb
von `VM_SHM_BASE` `0xE0000000`, mit dem Schatten des Erweiterungs-ROMs
dahinter) aufwärts gelegt, jeder auf seine Größe und mindestens
eine Seite ausgerichtet, unterhalb der MSI-X-Seiten bei `0xFEB00000`;
das zweite Gerät folgt dem ersten, und `pass_mmio_next` geht beim
Abhängen nicht zurück. Ein BAR kleiner als eine Seite sitzt an seinem
echten Versatz in seiner Seite, also sind auch die anderen Bytes dieser
Wirtsseite sichtbar. Jede Seite wird mit `ept_map_bits(g.ept, gpa,
host, EPT_RWX | EPT_SHARED, &taken)` abgebildet: ohne Bits für den
Speichertyp, also ungecacht, und mit `EPT_SHARED`, sodass `ept_free`
nie Gerätespeicher an den pmm gibt; die genommenen Tabellen zählen in
`g.frames`.

Das MSI-X-Loch: Hat das Gerät eine MSI-X-Capability, bleiben nur die
Seiten ihrer Tabelle (`pass_hole_lo` bis `pass_hole_hi`) aus der EPT
heraus, nicht der ganze BAR, da QEMUs NVMe seine Tabelle in BAR0 hält.
Der Gast erreicht die Tabelle nicht.

Ein I/O-BAR sitzt im Block von 256 Ports des Geräts
(`VM_PASS_IO_STEP`), dem ersten freien von `0xC200` und `0xC300`, auf
seine Größe ausgerichtet; ein größerer I/O-BAR wird abgewiesen. Das
Befehlsregister des echten Geräts bekommt 0x407: Speicher, I/O und Bus
Master an, INTx aus. Das Anhängen scheitert, mit dem Grund in
`vmpass_why`, wenn kein Platz frei ist, die Anordnung `0xFEB00000`
erreichen würde, ein Frame fehlt oder das Gerät weder MSI noch MSI-X
hat.

### Der Stellvertreter der Konfiguration

Der Gast sieht die Bytes 0 bis 0x3F aus dem beim Anhängen kopierten
Header, mit diesen Unterschieden:

| Versatz | Was der Gast sieht |
| --- | --- |
| 0x04 Befehl | den eigenen des Gasts (Speicher, I/O, Bus Master schreibbar); nicht ins echte Gerät kopiert |
| 0x06 Status | nur das Capabilities-Bit |
| 0x10 bis 0x27 | `pass_bar[i]` mit dem I/O-Bit oder den Speichertyp-Bits des echten BARs; ein Schreiben von lauter Einsen liest die Größenmaske; die Adressen wandern nie |
| 0x34 | `VM_PASS_CAP_MSI` 0x50 |
| 0x3C, 0x3D | die Leitung `irq_reg`, der Pin 0 |
| 0x40 bis 0xFF | die MSI-Capability des Modells bei 0x50; null innerhalb der Capabilities der echten Funktion; jedes andere Byte das der echten Funktion, gelesen und geschrieben über ECAM (0.49.1) |

Die MSI-Capability bei 0x50 gehört dem Modell: ID 5, nächste 0, die
Steuerung mit gesetztem Bit 7 (64 Bit) und schreibbarem Bit 0, die
Adresse bei 0x54 und 0x58, die Daten bei 0x5C. Die Capabilities PCIe,
MSI-X und Power Management des echten Geräts sind verborgen. Jedes
Byte außerhalb des Headers und der Capabilities ist der eigene
Registerraum des Geräts, den der Treiber des Gasts auf der echten
Funktion liest und schreibt (seit 0.49.1): die Maske `pass_own`, beim
Anhängen von `vmpass_own_build` aus der Capability-Liste gebaut, mit
der Länge jeder Capability nach ihrer ID (`vmpass_cap_len`), markiert
die Bytes des Modells, und der Rest geht über die ECAM-Adresse der
Funktion `pass_ecam`, beim Anhängen genommen, da der Exit auf einem
Kern läuft, wo die Hooks `pci_cfg_*` nicht erreichbar sind; ohne ECAM
lesen diese Bytes null und verwerfen Schreibvorgänge, wie in 0.49.0
jedes Byte über 0x3F. Der Grund ist der HD-Audio-Controller des Lenovo:
Linux löscht dort sein No-Snoop-Bit (`DEVC` bei 0x78, Bit 11), und mit
dem verworfenen Schreibvorgang ging das DMA des Controllers an den
Caches des Prozessors vorbei, während der Treiber kohärenten Speicher
annahm, was jeden dritten Start im Befehlsring des Treibers hängen
ließ.

### Der Interrupt

Der Interrupt des echten Geräts wird einmal beim Anhängen eingerichtet,
nicht wenn der Gast seine MSI schreibt: Exits des Gasts laufen auf
einem Kern, wo die Hooks `pci_cfg_*`, `pci_ecam_base` und
`intr_msi_address()` (seit M85c `arch_msi_address()`) Statics des ersten Kerns sind, und die Adresse
würde den APIC des Kerns nennen. Ein Gerät mit MSI bekommt die
Nachricht des Wirts `intr_msi_address()` und
`intr_msi_data(VM_PASS_VECTOR_FIRST + k)` für den Gast auf Platz `k`;
bei einem Gerät mit MSI-X, aber ohne MSI (QEMUs NVMe) zeigt Eintrag 0
seiner echten Tabelle auf denselben Vektor (`pci_msix_enable(d, 0,
v)`). Die Schreibvorgänge des Gasts ändern nur die virtuelle Capability
und `pass_vector`, das das untere Byte der Daten nimmt; die Adresse des
Gasts wird nicht beachtet.

Die Handler `vmpass_irq0` bis `vmpass_irq3` sitzen auf den Vektoren 53
bis 56 (49 ist das Netz, 50 xHCI, 51 und 52 die IPIs). Jeder ruft
`vmpass_irq(k)` auf dem ersten Kern: `pass_pending` mit einem atomaren
Store gesetzt, `smp_wake(c)` (IPI 52) an jeden Kern, dessen
`core_slots[c].held` der Eintrag des Gasts ist, sodass ein laufender
Gast seine Scheibe mit einem externen Interrupt verlässt und
`core_run_guest` (seit M85d `virt_core_run`) über `vmx_inject`, `vmint_poll` und `vmpass_poll`
wieder eintritt; `irq_wake()` für einen haltenden Gast, den der erste
Kern über `proc_halt_wakes` abfragt; dann `intr_eoi_vector()`.
`vmpass_poll(g)`, das Erste in `vmint_poll`, nimmt die Marke mit
`atomic.swap` und hebt, solange der Gast MSI an hat, den MSI-Vektor
jedes übergebenen Geräts mit `vmapic_request`; solange der Gast MSI aus
lässt, pulst es stattdessen die 8259-Leitung des Geräts
(`vmpic_set_line` hoch und tief), die der Konfigurations-Proxy als
Interrupt-Pin A zeigt: `VM_PASS_LINE_FIRST` 5 für das erste Gerät, 7
für das zweite, beide frei von den anderen Geräten des Gasts. Das ist
der Legacy-Rückfall eines Treibers, dessen MSI-Selbsttest scheitert:
QEMUs `e1000e` kennt die Ursache RXSEQ in seiner Interrupt-Maske nicht
(lauter Einsen lesen sich als `0x01F782D7` zurück), genau die Ursache,
die Linux' Treiber auf sich selbst feuert, also fällt der Treiber auf
diesem Modell immer zurück und bekam mit Pin 0 und ohne Leitung IRQ 0
und konnte nicht öffnen. Zwei Geräte eines Gasts
teilen einen Vektor des Wirts (bis 0.50.0, das jedem Gerät einen
eigenen gibt, `docs/kernel/m63-design.md`), also kann ein Treiber einen
Interrupt bekommen, den er nicht ausgelöst hat; `pass_vector` ist der letzte
Vektor, den der Gast programmiert hat.

### Die Weiterleitung der Ports

`vmdev_in_at`/`vmdev_out_at` schicken die Ports `0xC200` bis `0xC3FF`
an `vmpass_io_in(g, n, off, size)` und `vmpass_io_out(g, n, off, size,
value)` (`vmpass_io_dev` findet das Gerät), die den echten Port
`real_io_base + off` über einen `port@`-Zeiger in der Breite des
Zugriffs erreichen. Host-Tests ersetzen die Ports über Schalter, nicht
über Prozedurwerte, da ein Aufruf über einen Wert auf einem Kern nicht
erlaubt ist: `vmpass_ports_fake`, `vmpass_port_answer`,
`vmpass_port_seen`, `vmpass_port_count` (Statics `in core`).

### Abhängen

`vmpass_detach(g, n)` schaltet Bus Mastering aus, MSI und MSI-X aus,
löst dann einen Function Level Reset aus, wenn die PCIe Device
Capabilities einen anbieten (Versatz 4, Bit 28; Device Control Versatz
8, Bit 15), und wartet 100 ms über den Hook `vmpass_wait`. Die BARs,
das Cache-Line-Register und die Interrupt-Leitung werden aus dem
gesicherten Header zurückgeschrieben, und das Befehlsregister bekommt
seinen Wert von vor dem Anhängen. Die EPT-Blätter der BARs werden mit
`ept_unmap` gelöscht (Gerätespeicher, nichts wird freigegeben), und der
Platz wird genullt.

### Abweichungen vom Auftrag

- Die MSI des echten Geräts wird beim Anhängen programmiert, nicht beim
  Schreiben der MSI durch den Gast (der Grund steht oben).
- Das Befehlsregister des Gasts wird nicht ins echte Gerät gespiegelt,
  das 0x407 behält, solange der Gast es hält.
- Ein Gerät mit MSI-X, aber ohne MSI wird angenommen, über Eintrag 0
  seiner echten Tabelle.
- Nur die Seiten der MSI-X-Tabelle bleiben aus der EPT heraus, nicht
  der BAR, der sie hält.
- Geräteseiten tragen `EPT_SHARED`, sodass `ept_free` sie in Ruhe
  lässt.
- Die Port-Hooks sind Schalter, und das Warten nach dem Reset ist ein
  Hook.
- Die Felder `pass_mmio_next`, `pass_host` und `pass_was_nvme` von
  `Guest` und `pass_hdr`, `pass_host_bar`, `pass_hole_lo`,
  `pass_hole_hi`, `pass_cap_msi`, `pass_cap_msix`, `pass_pages` und
  `pass_msi_ctrl` von `VmPciDev` kamen zu denen des Auftrags hinzu.

## Die Übergabe

### vm_start_linux

`vm_start_linux(name, n, mib, uid, admin, devs, out)` nimmt ein
`VmStartDevs` (`n`, `bdf : [u64; 2]` als `bus << 16 | dev << 8 |
func`, `failed`), 0 für keine Geräte. Nach `vmpci_setup` und
`vmshm_make` läuft `vm_pass_give(g, k, i, bdf)` für jedes Gerät der
Reihe nach und prüft alles, bevor es etwas ändert:

| Prüfung | Code | Meldung |
| --- | --- | --- |
| die Funktion gibt es (`vm_pci_index`) | 10 `VM_START_NO_DEVICE` | `vm: no such device` |
| der Besitzer ist frei, oder es ist TamXOs' eigener NVMe-Controller | 11 `VM_START_DEVICE_BUSY` | `vm: device <bdf> in use by <owner>` |
| die IOMMU ist bereit und hat eine Einheit für das Gerät | 12 `VM_START_NO_IOMMU` | `vm: no iommu for the device` |
| das Gerät hat MSI oder MSI-X | 15 `VM_START_NO_MSI` | `vm: device <bdf> has no msi` |
| ein freier Platz auf dem Bus des Gasts (`vmpass_free_slot`) | 13 `VM_START_DEVICE` | `vm: device <bdf> cannot be handed over` |

Dann `nvme_release` für einen NVMe-Controller, `vmpass_attach` (13,
wenn es scheitert), `iommu_give(d, g.ept, IOMMU_DID_GUEST + k)` (14
`VM_START_IOMMU`, `vm: iommu refused the device`), `pci_set_owner(d,
PCI_OWNER_GUEST + k)`, festgehalten in `g.pass_host` und
`g.pass_was_nvme`. Nur ein Scheitern beim Anhängen oder bei der IOMMU
macht die Freigabe dieses Geräts rückgängig; die Geräte davor gehen
über `vm_end` zurück. Der Besitzer, den `in use by` nennt, ist der
tatsächliche, `tamxos` oder `guest N`.

### vm_end

`vm_end` gibt die Geräte vor allem anderen in umgekehrter Reihenfolge
zurück, vor `ept_free`: `vm_pass_back` ruft `vmpass_detach`,
`iommu_take`, setzt den Besitzer frei und ruft `nvme_reclaim`, wenn es
TamXOs' NVMe war. Scheitert `iommu_take` dort, steht das im Log, und
der Kontexteintrag zeigt weiter auf die Kopie, die dann bleibt; Bus
Mastering ist da schon aus.

### Freigeben und Zurückholen der NVMe

`nvme_release(d) -> bool` (`in any`, erster Kern, betritt `fs` selbst
über `nvme_release_in`) lehnt ab, wenn die Funktion keinen Controller
hat (`nvme_ctrl_of`), wenn er schon freigegeben ist oder wenn eine
seiner Platten die Wurzel ist oder einen Mount hält (`nvme_ctrl_busy`,
`nvme: controller bb:dd.f is in use`). Sonst löscht es `CC.EN`, wartet
auf `CSTS.RDY` 0 (eine Zeitgrenze schreibt `does not stop` ins Log und
lehnt ab), markiert den Controller als ausgefallen und `released`,
setzt die Sektoren seiner Namespaces auf 0, ruft `blkdev_refresh()`
und schreibt `… released` ins Log.

Der Platteneintrag bleibt an seiner Stelle: Mounts und gemerkte
Gerätenummern (`mnt_dev`, `ntfs_dev`, `ex_dev`, `e4_dev`, das Gerät des
FAT-Mounts, der Index der Wurzel) sind Positionen in der Plattentabelle,
also wird nichts zusammengeschoben, und kein `blkdev_scan` läuft. Ein
NVMe-Eintrag mit 0 Sektoren ist abwesend (`blkdev_away`): `disks` lässt
ihn aus, `blkdev_find` findet ihn nicht mehr beim Namen, und I/O auf
ihn scheitert.

`nvme_reclaim(d) -> bool` schreibt BAR0 bis BAR5 aus `d.bar` zurück, da
der Function Level Reset sie gelöscht haben kann, setzt Speicher, Bus
Master und INTx-Sperre im Befehlsregister, ruft `nvme_setup` wieder auf
demselben Controller-Index (sein `pci_claim` macht TamXOs wieder zum
Besitzer) und `blkdev_refresh()`. `nvme_add_namespaces` setzt einen
Namespace, der vor der Freigabe da war, an seine alte Stelle
(`nvme_disk_slot`), sodass `nvme0` seinen Namen behält.

## Die Shell

- `vm start <name> [<MiB>] [pci <bus:dev.fn>]...` nennt bis zu zwei
  Geräte (`shell_vm_start_devs`); ein bdf, der nicht auf dem Bus ist,
  ist `vm: no such device`, bevor etwas startet.
  `shell_vm_device_fail` gibt die Meldungen von oben aus.
  `SHELL_VM_USAGE` und die Hilfezeile enthalten `[pci <bdf>]`.
- Die Liste von `vm` hängt ` pci <bdf>[,<bdf>]` hinter `shm` an.
- `pci` nennt den Besitzer am Ende jeder Zeile: `00:05.0 8086:10d3
  class 02/00 guest 0`.
- `iommu` (jeder Benutzer, `kernel/virt/shelliommu.tmxl`) gibt eine Zeile je
  Einheit aus, `unit K at 0x… translation on|off, caching mode
  yes|no, domains: host pass-through N devices[, guest S bb:dd.f]`,
  dann `faults: none` oder die Fehlerzeilen; `iommu: none` ohne
  Einheit. `iommu on` und `iommu off` sind für Admins; `off` wird
  abgewiesen, solange ein Gast ein Gerät hält (`iommu: a guest holds a
  device`).
- `disks` lässt eine Platte aus, die abwesend ist, solange ein Gast
  ihren Controller hält, und listet sie nach dem Gast wieder mit
  demselben Namen.

## Der Container und das Gast-Image

`docker/run-qemu.sh` nimmt eine einmalige Datei `/data/passnic`, die
gleich gelöscht wird wie `/data/iommu`: Sie fügt hinter der eigenen
Karte von TamXOs `-netdev user,id=net1 -device e1000e,netdev=net1`
hinzu und schreibt `run-qemu: one-shot second network card e1000e` ins
Log. Mit `/data/iommu` daneben sitzt die Karte hinter QEMUs Intel-IOMMU;
TamXOs hat keinen Treiber, der eine `e1000e` als zweite Karte nimmt,
also listet `pci` sie als `free`.

`docker/guest/make-guest.sh` ermittelt die Liste der Module beim Bauen
aus `/lib/modules/<version>/modules.dep`: für jedes gewünschte Modul
seine Abhängigkeiten in umgekehrter Reihenfolge, wie modprobe sie lädt,
dann das Modul, Doppelte übersprungen; Namen passen mit Bindestrichen
oder Unterstrichen; `.ko.xz` wird entpackt und einfaches `.ko` kopiert.
Ein Modul, das in den Kernel eingebaut ist (`modules.builtin`), wird
mit einem Hinweis übersprungen; eines, das keines von beiden ist,
bricht das Bauen mit `make-guest: module <m> missing in Debian's kernel
<version>` ab, ebenso eine fehlende `modules.dep` oder eine unbekannte
Kompression. Nach den Modulen von M60 und M61 kommen `e1000e`, `nvme`
mit `nvme_core`, die Codec-Treiber `snd_hda_codec_generic`,
`snd_hda_codec_realtek` und `snd_hda_codec_hdmi` und `snd_hda_intel`
mit `soundcore`, `snd`, `snd_timer`, `snd_pcm`, `snd_hwdep`,
`snd_hda_core`, `snd_hda_codec`, `snd_intel_sdw_acpi`,
`snd_intel_dspcfg` und allem, was `modules.dep` sonst nennt. Die
Codec-Treiber kommen vor dem Treiber des Controllers: auf einem vollen
System fordert der Controller sie über `request_module` an, sobald er
seine Codecs gefunden hat, was das Initramfs nicht beantworten kann,
und die Suche endet dann mit `Cannot probe codecs, giving up` und ohne
Soundkarte. `/init` lädt sie nach den bisherigen.

## Tests

- `kernel/virt/tests/iommu_test.tmxl` (1 bis 24): ein Registermodell mit
  `CAP` und `ECAP` wie bei QEMU, eine DMAR-Tabelle mit einer Einheit
  für alle Geräte und einer ohne Pass-Through; die gebauten Tabellen
  (jede gelistete Funktion in Pass-Through, die nicht gelisteten ohne
  Eintrag), die Folgen von `iommu_init` und `iommu_enable` im Modell,
  `iommu_give`, das einen Eintrag umschreibt und invalidiert,
  `iommu_take`, das ihn wiederherstellt, ein dekodierter Fehlereintrag,
  `iommu_ready` falsch ohne Pass-Through. 21 bis 24 laufen auf einem
  echten pmm über 600 Frames mit einer EPT des Gasts von 1 MiB, einer
  geteilten Seite bei 2 MiB und einer Geräteseite bei `0xFEB00000`: Die
  Kopie braucht 7 Frames, jeder Eintrag hält nur die Bits 0 und 1 und
  die Adresse, jedes Blatt der EPT findet sich mit seinem Frame wieder,
  nicht abgebildete Adressen bleiben ohne Eintrag, eine zweite Übergabe
  gibt die erste Kopie frei, und nach dem Zurücknehmen ist
  `pmm_free_frames` wieder da und die EPT unberührt.
- `kernel/virt/tests/vmpass_test.tmxl`: drei Modellgeräte hinter den Hooks
  `pci_cfg_*`; die BARs gemessen und wiederhergestellt, angeordnet und
  ausgerichtet, die EPT-Blätter an den Adressen des Gasts ohne
  Speichertyp-Bits, die MSI-X-Seiten nicht abgebildet, das echte
  Befehlsregister; die Konfigurationszugriffe des Gasts (IDs, Status,
  BARs, Größenmasken, die Liste der Capabilities, die bei der MSI
  endet, die verborgenen null); das Schreiben der MSI, das
  `pass_vector` nimmt; die Weiterleitung der Ports über die Schalter;
  `vmpass_irq` setzt die Marke und `vmpass_poll` injiziert den Vektor;
  Abhängen löscht die Blätter und den Platz; ein Gerät ohne MSI
  abgewiesen, eines nur mit MSI-X angenommen; zwei Geräte zugleich;
  `ept_free` lässt Geräteseiten in Ruhe.
- `kernel/tests/nvme_test.tmxl` (100 bis 108): eine Freigabe für die
  Wurzel und für einen Mount abgewiesen, ohne dass ein Register berührt
  wird, die Folge des Abschaltens, der Eintrag abwesend, der Name weg
  und I/O abgewiesen, eine zweite Freigabe abgewiesen, das
  Befehlsregister beim Zurückholen und `nvme0` mit seinen Daten zurück,
  ein zweites Zurückholen abgewiesen.
- `kernel/tests/proc_test.tmxl` (453): die Absagen ohne Hardware und
  `vm_end`, das ein Gerät zurückgibt. `kernel/tests/shell_test.tmxl`:
  die Zeilen für Gebrauch und Hilfe (83 Hilfezeilen), das Lesen von
  `pci`, `vm: no such device`, der Besitzer in der Liste von `pci`.
  `kernel/virt/tests/vmdev_test.tmxl`: Der Port hinter dem Bus ist `0xC400`.
  `kernel/virt/tests/ept_test.tmxl`: `EPT_SHARED` auf Bit 52.
- `scripts/pass-test.ps1` (nur `tamxos-next`) prüft es auf der
  Maschine:
  1. die Dateien des Gasts aus dem Helfer, dessen Modulliste `e1000e`,
     `nvme_core`, `nvme` und `snd_hda_intel` enthalten muss, und `vm
     disk linux 64`;
  2. ein Neustart mit `/data/iommu` und `/data/passnic`: beide Zeilen
     `run-qemu: one-shot`, `SELFTEST OK`, `virt: iommu 1 units`,
     `iommu: 1 units ready`;
  3. `pci` listet `8086:10d3 … free` und `1b36:0010 … tamxos` (beide
     bdfs aus den Zeilen gelesen), `iommu` zeigt `unit 0 at 0xfed90000
     translation off`, eine Zahl von Pass-Through-Geräten über 0 und
     `faults: none`;
  4. `vm start linux 256 pci <bdf>` bis zum Prompt ohne Oops; `iommu`
     mit Übersetzung an und `guest k <bdf>`, `pci` `guest N`, `vm` `pci
     <bdf>`; im Gast die Karte unter `/sys/bus/pci/devices`, `eth1` an
     `e1000e` gebunden, eine Lease von `udhcpc -i eth1` innerhalb von
     20 s, die Release-Datei von trixie über `wget` mit `Codename:
     trixie`, `rx_bytes` über 10000, `/proc/interrupts` nennt `eth1`;
     `faults: none`; nach `vm stop` sagt `pci` frei, die Zahl der
     Pass-Through-Geräte ist wieder da und es gibt keine Fehler;
  5. die NVMe: `disks` listet `nvme0`, `vm start … pci <nvme bdf>` lässt
     `disks` sie verlieren und `pci` den Gast nennen; der Gast findet
     `/dev/nvme0n1`, formatiert sie mit `mke2fs`, schreibt die Marke
     `PASS-NVME`, hängt aus und synchronisiert; `faults: none`; nach
     `vm stop` sagt `pci` `tamxos`, und `disks` listet `nvme0` mit
     denselben Sektoren; ein zweiter Gast liest `PASS-NVME`;
  6. im `finally` ein normaler Neustart: keine der beiden einmaligen
     Zeilen, `virt: iommu none`, kein `8086:10d3` in `pci`, `vm start
     linux` bis zum Prompt und gestoppt, `version` antwortet.

  Abschnitt 5 formatiert die Testplatte `nvme.img` mit ext2, also ist
  eine Installation von TamXOs, die `disk-test` oder `stick-test` dort
  hinterlassen hat, danach weg.

## Bekannte Grenzen von M62

Zwei Geräte je Gast, ein MSI-Vektor je Gerät: kein MSI-X für den Gast,
keine MSI mit mehreren Nachrichten, INTx nur als Puls einer Leitung je
Nachricht des Wirts, kein Interrupt-Remapping, kein Hot-Plug und keine
Übergabe an einen
laufenden Gast. Zwei Geräte eines Gasts teilen einen Vektor des Wirts
(bis 0.50.0), also kann jeder Treiber Interrupts sehen, die das andere ausgelöst hat;
die MSI-Adresse des Gasts wird nicht beachtet. Ein Gerät hinter einer
Bridge ist nur so abgedeckt, wie die Scopes der IOMMU es nennen; PCIe
ACS wird nicht geprüft. Funktionen, die nicht in `pci_devices` stehen,
haben keinen Kontexteintrag, also ist ihre DMA gesperrt, sobald ihre
Einheit übersetzt: der Überlauf über 128 Geräte und die
Requester-ID-Aliase klassischer PCI-Bridges. RMRR-Geräte sind nur
abgedeckt, wenn sie in der Tabelle stehen, was sie normalerweise tun.
Die Kopie der IOMMU wird einmal bei der Übergabe gemacht; ein späteres
`ept_map` oder `ept_unmap`, während das Gerät draußen ist, sieht sie
erst bei der nächsten Übergabe, und ihre Frames gehören dem Kernel,
nicht dem Gast. Ein BAR, dessen Wirtsadresse nicht auf eine Seite
ausgerichtet ist, zeigt den Rest seiner Wirtsseite; ein I/O-BAR über
256 Ports wird abgewiesen; Änderungen des Gasts am Zustand des echten
Geräts außer den MSI- und Befehlsbits werden nicht kopiert. Den Grund,
den `vmpass_attach` gibt (`vmpass_why`), gibt niemand aus und kein Log
hält ihn fest. Eine Freigabe prüft keine schrittweisen Jobs auf der
Platte (`ext4 info`, `shrink`), nur die Wurzel und Mounts; `parts`
listet einen abwesenden NVMe-Eintrag noch als Platte mit 0 MiB.
Scheitert `iommu_take` in `vm_end`, zeigt der Kontexteintrag weiter auf
die Kopie, die nicht freigegeben wird, bei ausgeschaltetem Bus
Mastering. Die Übersetzung bleibt, einmal an, an, solange die Maschine
läuft. Auf dem Lenovo (M710t, Kaby-Lake-PCH, eine VT-d-Einheit für
alle Geräte) läuft die Übergabe des HD-Audio-Controllers `00:1f.3`
(`8086:a2f0`, für den TamXOs keinen Treiber hat) seit 0.49.1: die
Übersetzung der Einheit geht beim ersten `vm start … pci 00:1f.3` ohne
Fehler an, `snd_hda_intel` des Gasts sucht die Codecs über die Kopie
der EPT im IOMMU, bindet den Realtek ALC662 und meldet die Karte `HDA
Intel PCH` mit ihren PCM-Geräten an, etwa 1300 Interrupts gehen
während der Suche über den Host-Vektor, und nach `vm stop` ist der
Controller wieder frei, `iommu` weiter an mit jedem Gerät in
Pass-through. Zwei Dinge fehlten in 0.49.0 und sind in 0.49.1: die
Codec-Treiber im Gastabbild und die eigenen Konfigurationsregister des
Geräts für den Gast (das No-Snoop-Bit oben), was jeden dritten Start
hängen ließ.

## Was als Nächstes kommt

M63, die GTX 1650 im Gast: die Karte auf dem großen Lenovo auf dieselbe
Weise an den Gast übergeben, mit NVIDIAs Linux-Treiber im Gast.
