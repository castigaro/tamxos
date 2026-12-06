*Deutsche Fassung von [docs/kernel/m18-design.md](../../kernel/m18-design.md); das englische Original ist maßgeblich.*

# M18-Entwurf – eine moderne Plattform

M18 bringt TamXOs auf QEMUs q35-Maschine, weiterhin von SeaBIOS gebootet.
Es liest die ACPI-Tabellen und nutzt, was sie beschreiben:
- den Local APIC und den I/O-APIC statt des 8259-PIC;
- den APIC-Timer, mit dem HPET kalibriert, statt des PIT;
- PCIe-Konfiguration über ECAM und MSI-X für die Netzwerkkarte;
- Speicher oberhalb von 4 GiB;
- Ausschalten und Neustart über ACPI.

Derselbe Kernel bootet weiterhin auf der alten i440fx-Maschine, auf der
manches davon fehlt. Was eine Tabelle nicht anbietet, fällt auf den
bisherigen Weg zurück (ADR 0028).

Vier Agenten arbeiten parallel:
- A: ACPI und Stromversorgung, in `kernel/arch/x86/acpi.tmxl`, `kernel/power.tmxl` (Reset und Ausschalten seit M85c in `kernel/arch/x86/reset.tmxl`)
  und dem Kommando `poweroff`;
- B: Interrupts und der Timer, in `kernel/arch/x86/lapic.tmxl`,
  `kernel/arch/x86/ioapic.tmxl`, `kernel/arch/x86/hpet.tmxl` und `kernel/arch/x86/intr.tmxl`;
- C: PCIe und MSI-X, in `kernel/pci.tmxl` und
  `kernel/net/virtio_net.tmxl`;
- D: Speicher oberhalb von 4 GiB und der Container, in `kernel/pmm.tmxl`,
  `kernel/paging.tmxl`, `docker/` und `scripts/platform-test.ps1`.

Die Leitung verdrahtet `kernel/main.tmxl`, schreibt die Dokumente und
deployt. Diese Seite ist der Vertrag; wo unten ein Name steht, wird er
genau so benutzt. Sie beschreibt, was gebaut wurde, auch dort, wo die
Runde vom ersten Plan abwich.

Gemeinsame Regeln:
- Kein neues Sprachmerkmal, und der Seed bleibt, wie er ist.
- Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
  laufen über `dev-test` auch im laufenden Kernel. Sie berühren also nie
  einen Port, MMIO, die echten ACPI-Tabellen oder die Platte: Sie füttern
  die Parser mit Tabellen, die im Speicher gebaut werden, und ersetzen
  Hardwarezugriffe durch Prozedur-Statics, wie es `power_reset_hook` tut.
- Code-Kommentare: ein sachlicher Satz.
- `kernel/tamxl/tests/front_test.tmxl` zählt die Deklarationen von
  `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl`. Diese beiden Dateien
  bleiben unverändert.
- Vor dem Bericht laufen `cd seed && cargo test` und der Vergleich des
  Selbstbaus (`cargo run --release -- build ../tamxos.toml`, dann der
  Bau des Ports wie in den vorhandenen Tests).

## Maschine und Rückfallwege

- `run-qemu.sh` übergibt `-machine ${TAMXOS_MACHINE:-q35}` und `-m
  ${TAMXOS_MEM:-512M}`. `compose.yml` reicht `TAMXOS_MACHINE` durch und
  nimmt `TAMXOS_MEM` aus der Umgebung, Vorgabe `512M`.
  `instance-next.env` setzt `TAMXOS_MEM=3G`, sodass q35 1 GiB oberhalb von
  4 GiB legt. KVM stellt Gastspeicher erst bei Bedarf bereit, das kostet
  also nur, was der Gast berührt.
- Die Platten bleiben `virtio-blk-pci` und `virtio-net-pci` am Root-Bus
  `pcie.0`. Als integrierte Endpunkte behalten sie die Legacy-Schnittstelle
  von virtio, die die Treiber benutzen.
- Jedes neue Teil prüft, ob es fehlt:
  - kein RSDP oder keine MADT: PIC und PIT wie bisher;
  - kein HPET: Der APIC-Timer wird mit PIT-Kanal 2 kalibriert;
  - im APIC-Modus gar keine Kalibrierung: der PIT, über den I/O-APIC
    geleitet (ISA-IRQ 0, auf QEMU GSI 2);
  - keine MCFG, oder ECAM liest anders als die Ports: die Ports
    0xCF8/0xCFC;
  - keine MSI-X-Capability: Die Netzwerkkarte arbeitet ohne Interrupt,
    weil die Hauptschleife bei jedem Timer-Tick aufwacht;
  - kein ACPI-Reset-Register: die bisherige Reset-Kette;
  - kein Paket `_S5_`, oder die Maschine läuft nach dem Schlafbefehl
    weiter: `power_off` setzt stattdessen zurück.

## ACPI und Stromversorgung (Agent A: `kernel/arch/x86/acpi.tmxl`, `kernel/power.tmxl`, `kernel/shell.tmxl`, Tests)

- **Suche.** `acpi_init() -> bool in boot` findet den RSDP:
  - durchsucht das erste KiB der EBDA (Segment an der physischen Adresse
    0x40E) und 0xE0000–0xFFFFF in 16-Byte-Schritten nach `RSD PTR `;
  - prüft die Prüfsumme von Revision 0 und ab Revision 2 die erweiterte
    Prüfsumme;
  - nimmt die XSDT, wenn es sie gibt, sonst die RSDT, und prüft die
    Prüfsumme jeder Tabelle vor ihrer Benutzung.
  - Weil der EBDA-Zeiger in Seite 0 liegt, läuft `acpi_init` direkt nach
    `paging_init` und bevor `kmain` diese Seite entfernt.
- **Parser nehmen einen Zeiger.** Jeder nimmt einen Zeiger auf die Bytes
  der Tabelle, sodass Tests sie mit Tabellen im Speicher füttern:
  `acpi_parse_rsdp(p: @u8) -> bool`, `acpi_parse_root(p: @u8) -> bool`,
  `acpi_parse_madt(p: @u8) -> bool`, `acpi_parse_fadt(p: @u8) -> bool`,
  `acpi_parse_mcfg(p: @u8) -> bool`, `acpi_parse_hpet(p: @u8) -> bool`
  und `acpi_find_s5(dsdt: @u8, len: u64) -> bool`.
  - Die Root-Tabelle erreicht die anderen über
    `acpi_table_at(phys: u64) -> @u8` (ein Prozedur-Static, standardmäßig
    die Identität, sodass Tests falsche physische Adressen abbilden
    können).
  - Jeder Zugriff bleibt innerhalb der Länge der Tabelle.
- **Ergebnisse** sind Statics, die die anderen lesen:
  - `acpi_present: bool`; `acpi_revision: u8`;
  - MADT:
    - `acpi_lapic_base: u64` (mit dem 64-Bit-Override, Eintragstyp 5);
    - `acpi_cpu_count: u64` (eingeschaltete Local APICs, Typ 0);
    - `acpi_ioapic_count: u64` und `acpi_ioapics: [AcpiIoApic; 4]` mit
      `record AcpiIoApic id: u8 addr: u64 gsi_base: u32 end`;
    - `acpi_isa_gsi: [u32; 16]` und `acpi_isa_flags: [u16; 16]` aus den
      Interrupt Source Overrides (Typ 2); ohne Override ist ISA-IRQ n
      GSI n mit Flags 0;
    - `acpi_has_8259: bool` (MADT-Flag PCAT_COMPAT).
  - MCFG: `acpi_mcfg_base: u64`, `acpi_mcfg_bus_start: u8` und
    `acpi_mcfg_bus_end: u8`, nur für Segment 0 (0, wenn sie fehlt).
  - HPET: `acpi_hpet_base: u64`, nur übernommen, wenn der Registerblock
    im Speicherraum liegt (0, wenn er fehlt).
  - FADT (mit den X_-Feldern, wenn vorhanden):
    - die PM1a- und PM1b-Steuerblöcke `acpi_pm1a_cnt: u64` und
      `acpi_pm1b_cnt: u64` (I/O-Ports); ein X_PM1-Block ersetzt den
      alten nur, wenn er im I/O-Raum liegt, weil die Blöcke als Ports
      geschrieben werden;
    - `acpi_smi_cmd: u64` und `acpi_enable_value: u8`;
    - das Reset-Register als `acpi_reset_space: u8`, `acpi_reset_addr:
      u64` und `acpi_reset_value: u8`, gültig, wenn das FADT-Flag
      RESET_REG_SUP gesetzt ist (sonst ist `acpi_reset_space` 0xFF);
    - die DSDT-Adresse `acpi_dsdt: u64`.
  - DSDT: `acpi_s5_typa: u16` und `acpi_s5_typb: u16` aus dem Paket
    `_S5_`. Das ist kein AML-Interpreter: Er sucht den Namen `_S5_`,
    prüft, dass ein PackageOp (0x12) folgt, und liest dessen erste zwei
    Elemente, die Byte-Präfixe (0x0A), Null (0x00) oder Eins (0x01) sind.
    Sonst bleibt `acpi_s5_found` falsch.
- **Startprotokoll** (`acpi_print()`), je eine Zeile:
  - `acpi: rsdp revision 2, xsdt with 7 tables`;
  - `acpi: madt 1 cpus, lapic at 0xfee00000, 1 ioapics`;
  - `acpi: mcfg at 0xb0000000 buses 0-255`;
  - `acpi: hpet at 0xfed00000`;
  - `acpi: fadt pm1a 0x604, reset 0xcf9 = 6, s5 0`;
  - oder allein `acpi: no tables`.
- **Stromversorgung.**
  - Portzugriffe laufen über die Prozedur-Statics `power_out8`,
    `power_out16` und `power_in16`, sodass Tests sie aufzeichnen.
  - `power_reset()` (seit M85c `arch_reset()`) schreibt zuerst das ACPI-Reset-Register (I/O-Raum 1
    oder Speicherraum 0 über MMIO), wenn es gültig ist, wartet und macht
    dann mit der bisherigen Kette weiter.
  - Neu ist `power_off()` (seit M85c `arch_power_off()`): Das Sync ist Sache des Aufrufers (wie beim
    Neustart), und es sperrt die Interrupts nicht.
    - Es schaltet ACPI ein, wenn `SCI_EN` (Bit 0 von PM1a_CNT) gelöscht
      und `acpi_smi_cmd` nicht 0 ist, indem es `acpi_enable_value` nach
      SMI_CMD schreibt und `SCI_EN` eine begrenzte Zeit lang abfragt.
    - Wie Linux behält es die anderen Bits jedes PM1-Steuerregisters und
      ersetzt nur `SLP_TYP` (Bits 10–12). Es schreibt `SLP_TYPb` nach
      PM1b_CNT (wenn vorhanden), dann `SLP_TYPa` nach PM1a_CNT, dann
      beide noch einmal mit `SLP_EN` (1 << 13), PM1b zuerst.
    - Es wartet; läuft die Maschine danach noch, oder fehlt `_S5_`, ruft
      es `power_reset_hook()` auf.
  - `power_request_off(ticks)` setzt ein Ausschalten wie
    `power_request_reboot` an (und übernimmt einen anstehenden
    Neustart); `power_poll` synchronisiert, schreibt `kernel: powering
    off` (nach `kernel: file system sync failed before the power off`,
    wenn das Sync scheitert) und ruft `power_off_hook` auf (ein
    Prozedur-Static, in Tests ersetzt).
- **Shell.** `poweroff` (Admins), der Zwilling von `reboot`: Es antwortet
  "powering off", schreibt `kernel: power off requested by <user>` auf
  die serielle Konsole und setzt das Ausschalten 50 Ticks (eine halbe
  Sekunde) später an. Im Container endet QEMU, und Docker startet es
  wegen `restart: unless-stopped` neu. Der Hilfetext bekommt eine Zeile:
  `poweroff`, "turn the machine off half a second later; admins".
  - Die Zahl der Hilfezeilen in `kernel/tests/shell_test.tmxl` wird
    angepasst.
  - Lektion 12 des Kurses wird in beiden Sprachen angepasst
    (`docs/course/12-capstone-shell-command.md` und die deutsche): Die
    Hilfezahl `cap_count("\r\n")` ist jetzt 48, und der `calc`-Schritt
    der Lektion ist 117, nach dem letzten Schritt 116 des Tests.
- **Tests** (`kernel/arch/x86/tests/acpi_test.tmxl`, `power_test.tmxl`):
  - ein RSDP mit falscher Prüfsumme wird abgelehnt, ein richtiger der
    Revision 0 und der Revision 2 angenommen;
  - eine XSDT und eine RSDT mit drei Tabellen werden über ein falsches
    `acpi_table_at` durchlaufen;
  - eine MADT mit zwei LAPICs (einer ausgeschaltet), einem I/O-APIC, den
    Overrides IRQ 0 → GSI 2 und IRQ 9 level/high und dem Override der
    LAPIC-Adresse;
  - eine MCFG, eine HPET-Tabelle und eine FADT der Revision 1 und der
    Revision 6 (die X_-Felder gewinnen);
  - ein DSDT-Stück mit `_S5_`, wie QEMU es ausgibt
    (`08 5F 53 35 5F 12 06 04 00 00 00 00`), eines mit Byte-Präfixen und
    eines ohne den Namen;
  - `power_off` mit ersetzten Portzugriffen schreibt den richtigen
    PM1a-Wert.

## Interrupts und der Timer (Agent B: `kernel/arch/x86/lapic.tmxl`, `kernel/arch/x86/ioapic.tmxl`, `kernel/arch/x86/hpet.tmxl`, `kernel/arch/x86/intr.tmxl`, `kernel/arch/x86/pit.tmxl`, die EOIs der Treiber, Tests)

- **Local APIC** (`lapic.tmxl`), MMIO an `acpi_lapic_base` (Vorgabe
  0xFEE00000, auch aus dem APIC-Base-MSR 0x1B):
  - Einschalten über das Spurious-Vector-Register mit Vektor 0xFF;
  - `lapic_id()`, `lapic_eoi()`;
  - der Timer im periodischen Modus mit Teiler 16 auf Vektor 32;
  - ein `handler lapic_spurious at 255`, der kein EOI sendet;
  - die Seite wird ungecacht abgebildet (`map_page` mit `PAGE_NO_CACHE |
    PAGE_WRITE_THROUGH`), weil die Identitätsabbildung write-back ist.
- **I/O-APIC** (`ioapic.tmxl`), Register über IOREGSEL/IOWIN:
  - `ioapic_init()` maskiert jeden Pin jedes I/O-APIC aus
    `acpi_ioapics`;
  - `ioapic_route(gsi: u32, vector: u8, flags: u16)` setzt Polarität und
    Auslösung aus den MADT-Flags (Bits 0–1 Polarität, 2–3 Auslösung;
    0 = Vorgabe des Busses, für ISA high und Flanke) und das Ziel
    `lapic_id()` und demaskiert dann;
  - `ioapic_mask(gsi)`.
- **HPET** (`hpet.tmxl`) an `acpi_hpet_base`:
  - `hpet_init() -> bool` liest die Periode in Femtosekunden, schaltet
    den Hauptzähler ein und lässt die Komparatoren in Ruhe;
  - `hpet_ns() -> u64` liest den Hauptzähler (64 Bit, wenn die
    Capability es sagt).
- **Moduswahl** (`intr.tmxl`), das einzige Modul, das die Treiber
  aufrufen:
  - `const INTR_PIC: u64 = 0`, `const INTR_APIC: u64 = 1`;
  - `intr_init() in boot`: Bei `acpi_present` mit MADT, I/O-APIC und
    Local APIC biegt es den 8259 um und maskiert ihn ganz (weiterhin
    zuerst `pic_init`, damit Spurious-Vektoren des PIC auf 32–47 landen),
    initialisiert erst die I/O-APICs und dann den Local APIC und setzt
    `intr_mode` auf APIC; sonst PIC wie bisher. Der Local APIC kommt
    zuletzt, weil sein Einschalten LINT0 maskiert, über das der PIC noch
    liefern würde, wenn ein Schritt davor scheitert;
  - `intr_enable_isa(irq: u8)`: leitet im APIC-Modus `acpi_isa_gsi[irq]`
    mit `acpi_isa_flags[irq]` auf Vektor 32 + irq, sonst
    `pic_enable(irq)`;
  - `intr_eoi(irq: u8)`: im APIC-Modus `lapic_eoi()`, sonst
    `pic_eoi(irq)`; `intr_eoi_vector()` für MSI-Vektoren (nur Local
    APIC);
  - `intr_msi_address() -> u64` (seit M85c `arch_msi_address`) (0xFEE00000 | `lapic_id()` << 12) und
    `intr_msi_data(vector: u8) -> u32` (seit M85c `arch_msi_data`) (Flanke, feste Zustellung);
  - `intr_print()` schreibt `intr: apic mode, lapic id 0, 1 ioapics with
    24 pins` oder `intr: pic mode`.
  - Jeder Handler, der `pic_eoi` aufrief, ruft stattdessen `intr_eoi`
    auf (`pit.tmxl`, `irq_defaults.tmxl`, `ps2.tmxl`; Agent C übernimmt
    `net/virtio_net.tmxl`); jedes `pic_enable` eines Treibers wird zu
    `intr_enable_isa`. `pic_selftest` bleibt und besteht weiter, weil die
    Masken in beiden Modi lesbar sind.
- **Timer.**
  - Aus `pit_init(hz)` wird `timer_init(hz: u32) in boot` in `pit.tmxl`.
    Im APIC-Modus kalibriert es den APIC-Timer: Es lässt ihn 10 ms lang
    nach `hpet_ns()` herunterzählen, oder nach PIT-Kanal 2 im
    One-Shot-Modus (Gate an Port 0x61), wenn es keinen HPET gibt oder
    seine Messung scheitert. Dann programmiert es den periodischen Modus
    für `hz` und lässt IRQ 0 des PIT ungeleitet. Scheitern beide
    Kalibrierungen, programmiert es den PIT und leitet IRQ 0 über
    `intr_enable_isa`, im APIC-Modus also über den I/O-APIC (auf QEMU
    GSI 2). Im PIC-Modus ist es der bisherige PIT.
  - Der Tick-Handler auf Vektor 32 bleibt derselbe; die Namen
    `pit_ticks()` (seit M85a `arch_ticks()`), `pit_sleep()` und `pit_watchdog` bleiben, sodass sich
    ihre Aufrufer nicht ändern. ADR 0028 hält fest, dass sie Timer-Ticks
    zählen, gleich aus welcher Quelle.
  - `timer_source() -> u64` (0 PIT, 1 APIC mit HPET, 2 APIC mit
    PIT-Kalibrierung) und `timer_print()`: `timer: apic timer at 100 Hz,
    calibrated with hpet, 62500 counts per tick`, `… calibrated with
    pit, …` oder `timer: pit at 100 Hz`.
- **Tests** (`kernel/arch/x86/tests/intr_test.tmxl`, `hpet_test.tmxl`):
  - die aus den Flags berechneten Redirection-Einträge des I/O-APIC,
    über ein Registerfeld im Speicher hinter einem ersetzten
    IOREGSEL/IOWIN-Paar;
  - die Leitung von ISA-IRQ 0 auf GSI 2 und die Vorgabe der Identität;
  - die MSI-Adresse und -Daten;
  - die Rechnung der Kalibrierung mit einem falschen Zähler;
  - die Umrechnung der HPET-Periode in Nanosekunden ohne Überlauf.

## PCIe und MSI-X (Agent C: `kernel/pci.tmxl`, `kernel/net/virtio_net.tmxl` mit seinen EOI- und IRQ-Änderungen, Tests)

- **ECAM.**
  - `pci_use_ecam(base: u64, bus_start: u8, bus_end: u8)` stellt
    `pci_read32`, `pci_write32` und `pci_read16` auf Speicherzugriffe an
    `base + (bus << 20 | dev << 15 | func << 12 | offset)` um. Die
    Signaturen bleiben, sodass sich die Aufrufer nicht ändern.
  - `pci_read32x(bus, dev, func, offset: u64) -> u32` und `pci_write32x`
    erreichen den erweiterten Raum bis 4095 (0 außerhalb des
    ECAM-Modus).
  - Abgebildet wird nur der Busbereich der MCFG (1 MiB je Bus; auf q35
    das ganze 256-MiB-Fenster unterhalb von 4 GiB), ungecacht mit
    4-KiB-Seiten.
  - Port-I/O bleibt, wenn die Basis 0 ist, das Abbilden scheitert oder
    ein Probelesen von Funktion 0 auf dem ersten Bus über ECAM etwas
    anderes liefert als dasselbe Lesen über die Ports.
  - Das Startprotokoll (`pci_print`) sagt zuerst `pci: ecam at
    0xb0000000` oder `pci: port i/o` und markiert dann jede Gerätezeile
    mit ` pcie`, wenn das Gerät eine PCI-Express-Capability (ID 0x10)
    hat. Das Shell-Kommando `pci` behält sein Format.
- **Capabilities.** `pci_cap_find(d: @PciDevice, id: u8) -> u8` läuft
  die Liste ab, wenn Status-Bit 4 gesetzt ist (begrenzt auf 48 Schritte);
  0, wenn sie fehlt.
- **MSI-X.** `pci_msix_enable(d: @PciDevice, entry: u64, vector: u8) ->
  bool`:
  - sucht Capability 0x11, liest den Tabellen-Offset und sein BIR und
    nimmt die Adresse der BAR (eine 64-Bit-BAR, wenn ihre Typ-Bits das
    sagen); bildet die Tabelle ungecacht ab;
  - setzt Memory Space (Command-Bit 1) und Bus Mastering, damit die
    Tabelle antwortet;
  - setzt MSI-X Enable (Bit 15 der Message Control) bei gesetzter
    Function Mask, schreibt Adresse und Daten des Eintrags und löscht
    sein Masken-Bit, dann die Function Mask;
  - Adresse und Daten kommen aus den Prozedur-Statics `pci_msi_address`
    und `pci_msi_data` (standardmäßig `intr_msi_address()` und
    `intr_msi_data(vector)`), sodass Tests sie ersetzen;
  - setzt das INTx-Disable-Bit (Bit 10) im Command-Register;
  - nur im APIC-Modus; sonst oder bei jedem Fehler falsch.
  - `pci_msix_count(d)` liefert die Größe der Tabelle.
- **virtio-net mit MSI-X.**
  - Im APIC-Modus schaltet `virtio_net_init` vor DRIVER_OK MSI-X-Eintrag
    0 mit Vektor 48 ein (`const VIRTIO_MSIX_VECTOR: u64 = 48`). Dann
    schreibt es die MSI-X-Register der Legacy-Schnittstelle:
    - Config-Vektor (16 Bit an 0x14) auf 0xFFFF (keiner);
    - Queue-Vektor (16 Bit an 0x16) auf Eintrag 0 für die Empfangs- und
      die Sende-Queue (jede zuerst auswählen, zurücklesen und jeden
      Vektor wieder auf keinen setzen, wenn das Gerät 0xFFFF antwortet).
  - Das Static `virtio_msix_on` sagt, ob der MSI-X-Weg in Gebrauch ist.
  - Bei eingeschaltetem MSI-X rückt die Gerätekonfiguration der
    Legacy-Schnittstelle von 0x14 nach 0x18, also werden MAC und
    Link-Status dort gelesen. Das gilt auf dem erfolgreichen Weg und nach
    einem gescheiterten MSI-X-Versuch: Die Verschiebung hängt am
    Enable-Bit, deshalb hält eine Variable, `virtio_cfg_offset`, den
    Offset.
  - `handler virtio_msix at 48` zählt in `virtio_irq_count` und ruft
    `intr_eoi_vector()` auf. Der INTx-Handler auf 43 bleibt für den
    PIC-Modus. Seit M85b sind beide an ihre Vektoren angemeldete
    Prozeduren, `virtio_irq_msix` und `virtio_irq_intx`, und der x86-Teil
    schickt das EOI (ADR 0121).
  - Im APIC-Modus wird INTx nicht eingeschaltet, wenn MSI-X scheitert:
    Auf q35 gehen die PCI-INTx-Leitungen pegelgesteuert auf GSI 16–23,
    und welche, steht nur in AML. Die Karte wird dann bei jedem
    Timer-Tick bedient.
  - Das Kommando `net` gibt am Ende seiner ersten Zeile ` irq <count>`
    aus; das ist der Beleg, dass MSI-X-Interrupts ankommen.
- **Tests** (`kernel/tests/pci_test.tmxl`, erweitert; `msix_test.tmxl`):
  - die ECAM-Adressrechnung;
  - der Lauf durch die Capabilities über einen falschen
    4-KiB-Konfigurationsraum hinter ersetzten Lese- und
    Schreibprozeduren (die Prozedur-Statics
    `pci_cfg_read`/`pci_cfg_write`);
  - die Schreibzugriffe auf einen MSI-X-Tabelleneintrag in einer falschen
    Tabelle;
  - die Wahl des virtio-Konfigurations-Offsets.

## Speicher oberhalb von 4 GiB und der Container (Agent D: `kernel/pmm.tmxl`, `kernel/paging.tmxl`, bei Bedarf `kernel/heap.tmxl`, `docker/`, `scripts/platform-test.ps1`, Tests)

- **Frame-Allokator.**
  - Das Bitmap-Fenster wächst von 4 GiB auf 64 GiB (`PMM_WINDOW`,
    `PMM_FRAMES`, eine Bitmap von 2 MiB); RAM jenseits davon wird
    übergangen und in `pmm_ignored_bytes` gezählt.
  - `pmm_init` hält die nutzbaren E820-Bereiche oberhalb von 4 GiB, auf
    das Fenster beschnitten, in `pmm_high_lo` und `pmm_high_hi` für
    `paging_init` fest.
  - `pmm_alloc` und `pmm_alloc_contiguous` geben zuerst Frames unterhalb
    von 4 GiB aus, sodass DMA-Puffer und jeder bisherige Nutzer, der
    einen Frame in 32 Bit speichert, weiter funktionieren.
    `pmm_alloc_high()` nimmt einen Frame oberhalb von 4 GiB, sonst 0.
  - `pmm_high_frames()` zählt die Frames oberhalb von 4 GiB.
- **Identitätsabbildung.** `paging_init` bildet 0–4 GiB ab wie bisher.
  Dann bildet es nur die nutzbaren E820-Bereiche oberhalb von 4 GiB in
  Einheiten von 2 MiB ab und legt bei Bedarf Page Directories an (eines
  je GiB, aus `pmm_alloc`). Reichen die Seitentabellen nicht, nimmt
  `pmm_withdraw_high()` jeden freien Frame oberhalb von 4 GiB aus dem
  Gebrauch, damit kein Frame ohne Abbildung ausgegeben wird.
  - `paging_selftest` verlegt seine Testadresse aus der
    Identitätsabbildung nach `PAGING_SELFTEST_VIRT = 0x7F0000001000` und
    bekommt eine zweite Prüfung: Bei `pmm_high_frames() > 0` wird ein
    Frame aus `pmm_alloc_high` über die Identitätsabbildung beschrieben
    und zurückgelesen.
  - Startprotokoll: `kernel: memory above 4 GiB: 1024 MiB`, oder keine
    Zeile, wenn es keinen gibt.
- **Container.**
  - `run-qemu.sh` und `compose.yml` wie unter "Maschine und
    Rückfallwege"; `TAMXOS_MACHINE` darf `pc` sein, um zurückzugehen.
  - `-vga std`, VNC `:10`, QMP und jede Portweiterleitung bleiben.
  - Das Startprotokoll zeigt `run-qemu: machine q35, memory 3G`.
  - `run-qemu.sh` ersetzt sich nicht mehr durch QEMU: Es startet QEMU im
    Hintergrund, reicht SIGTERM und SIGINT über einen Trap an es weiter
    (sodass `docker stop` es weiter erreicht), wartet und schreibt
    `run-qemu: qemu exited with status N`. Ein sauberes Ausschalten
    endet mit Status 0.
- **Skript `scripts/platform-test.ps1`** (CRLF + BOM, `-Instance next`,
  dieselbe Form wie `reboot-test.ps1`):
  1. Das Protokoll des letzten Starts enthält die Zeile `run-qemu:
     machine q35`, die `acpi:`-Zeilen, `intr: apic mode`, `timer: apic
     timer` mit `hpet`, `pci: ecam at`, den Selbsttest und auf `next` die
     Zeile über Speicher oberhalb von 4 GiB (keine auf `tamxos`).
  2. `net` über SSH zeigt `irq` zwischen zwei Aufrufen mit Verkehr
     dazwischen steigend (der MSI-X-Weg).
  3. `ticks` steigt um etwa 100 je Sekunde (zwischen 80 und 120 je
     Sekunde über 5 s), die Kalibrierung stimmt also.
  4. `poweroff` als Admin. Der Kernel schreibt `kernel: powering off` und
     keinen Neustart, QEMU endet mit Status 0, der Container kommt
     zurück, und der Neustartzähler steigt um eins; dann antwortet SSH,
     und das Startprotokoll wird noch einmal geprüft.
- **Tests** (`kernel/tests/pmm_test.tmxl`, `paging_test.tmxl`): eine
  falsche E820-Tabelle mit einem Bereich oberhalb von 4 GiB; die
  Vergabe von unten zuerst; `pmm_alloc_high`; die Identitätsabbildung
  des hohen Bereichs über die Probelauf-Tabellen.

## Leitung

- **Verdrahtung in `kmain`.** `intr_init` ersetzt das getrennte
  `pic_init`; `timer_init(100)` ersetzt `pit_init(100)`. `paging_init`
  muss vor den Abbildungen von LAPIC, I/O-APIC, HPET und ECAM laufen, und
  `acpi_init`, bevor Seite 0 entfernt wird. Die Reihenfolge ist also:
  - `gdt_init`, `idt_init`, `pmm_init`, `paging_init`, `acpi_init`,
    `unmap_page(0)`, die Zeile über Speicher oberhalb von 4 GiB,
    `heap_init`;
  - `acpi_print`, `intr_init`, `intr_print`, `timer_init`,
    `timer_print`, `cpu.sti()`;
  - der Run-Bereich, dann `pci_use_ecam` vor `pci_scan`, und der Rest
    wie bisher.

  Die ACPI-Tabellen liegen in E820-reserviertem oder ACPI-Speicher
  unterhalb von 4 GiB, den die Identitätsabbildung abdeckt.
- **Selbsttests.** `acpi`, `apic` (im APIC-Modus hat das
  Spurious-Register sein Enable-Bit; im PIC-Modus besteht er), `hpet`
  (wenn vorhanden, bewegt sich der Zähler) und `pmm-high`.
- **Dokumente.** ADR 0028 (Plattform, Rückfallwege, die behaltenen
  Timer-Namen), das Handbuch (`poweroff`, die Ausgabe von `net` und
  `pci`), `docs/kernel/` und die Roadmap. `CONTRIBUTING.md` bekommt die
  Maschine, den Speicher, das neue Skript und `poweroff`. Alles auch auf
  Deutsch.
- **Deploy und Test.** Zuerst `tamxos-next`: die ganze Suite plus
  `platform-test`. Dann `tamxos` nach dem Merge, das damit ebenfalls auf
  q35 wechselt.
