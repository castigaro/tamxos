# M85 – Die Aufteilung des Kernels, nur x86 (1.6.0 bis 1.6.6)

Die zweite Runde der [Roadmap 8](../roadmap8.md) teilt den Kernel in vier
Teilrunden in einen portablen und einen x86-Teil; auf ARM läuft noch
nichts. M85 ist mit 1.6.6 erreicht. Die Entscheidungen sind ADR 0120 (M85a), ADR 0121 (M85b), ADR 0122, ADR 0123 und ADR 0124 (M85c), ADR 0125 und ADR 0126 (M85d).

| Teilrunde | Gegenstand | Stand |
| --- | --- | --- |
| M85a | Die kleinen Dienste hinter `arch_*`-Namen | erreicht |
| M85b | Interrupts über `arch_irq_attach`, Treiber ohne `handler` | erreicht |
| M85c | Die Prozessorschicht unter `kernel/arch/x86/`, eine Wurzeldatei je Ziel, ein Seed-Test über die `use`-Zeilen | erreicht |
| M85d | Der Hypervisor unter `kernel/virt/` | erreicht |

## M85a – Die kleinen Dienste hinter arch_*-Namen

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/x86/arch.tmxl` | den x86-Lieferanten: bindet die fünf Dateien unten per `use` ein und sonst nichts |
| `kernel/arch/x86/uart.tmxl` | `com1`, `arch_serial_init`, `arch_serial_out` |
| `kernel/arch/x86/entropy.tmxl` | `entropy_cpuid_rdrand`, `entropy_rdrand` (beide `asm`, `in rand`), `arch_entropy_has`, `arch_entropy`, `arch_cycles` |
| `kernel/arch/x86/gsbase.tmxl` | `gsbase_ready`, `gsbase_boot` (war `domain_boot`), `arch_core_word` |
| `kernel/arch/x86/pit.tmxl` | `arch_ticks` (war `pit_ticks`), `arch_tick_hz` (war `timer_rate`); der Rest wie bisher |
| `kernel/arch/x86/rtc.tmxl` | `arch_clock_read` (war `rtc_unix`) |
| `kernel/arch/test/arch.tmxl` | die Attrappen für Host-Tests, `arch_test_ticks`, `arch_test_cycles` |
| `kernel/civil.tmxl` | `civil_days` (war `rtc_days`), für `clock.tmxl` und `rtc.tmxl` |
| `kernel/serial.tmxl`, `kernel/domain.tmxl`, `kernel/ssh/random.tmxl` | jetzt portabel: die Formatierung, die Domänen und der Pool, über die Namen oben |

Die Datei des UART heißt nicht `com1.tmxl`: Windows reserviert `COM1`
als Gerätenamen, auch mit Endung, und verweigert das Kopieren der Datei.

### Die Namen

| Name | Antwortet | x86 | Attrappe |
| --- | --- | --- | --- |
| `arch_serial_init()` | richtet den Diagnose-Port ein | COM1 auf 0x3F8, 8N1 | nichts |
| `arch_serial_out(c: u8)` | sendet ein Byte und wartet, solange der Port belegt ist | COM1 | verwirft das Byte |
| `arch_ticks() -> u64` | Ticks seit dem Start des Timers | `pit_tick_count` | `arch_test_ticks` |
| `arch_tick_hz() -> u64` | Ticks je Sekunde, 0 vor dem Start des Timers | `timer_hz` (100) | 0 |
| `arch_clock_read() -> u64` | Sekunden seit 1970 in UTC, 0 ohne Datum | die CMOS-Uhr | 0 |
| `arch_entropy_has() -> bool` (auf x86 `in rand`) | ob es eine Zufallsquelle in Hardware gibt | CPUID-Bit für rdrand | false |
| `arch_entropy(out: @u64) -> bool` (auf x86 `in rand`) | einen Zufallswert der Hardware, false, wenn sie immer wieder versagt | rdrand, zehn Versuche | false |
| `arch_cycles() -> u64` | einen Zähler, der zwischen zwei Lesungen weiterläuft | rdtsc | die Zahl seiner Lesungen |
| `arch_core_word() -> u64` | das Wort des laufenden Kerns, 0 auf dem ersten Kern und dem Host | die GS-Basis | 0 |

- Alle sind `in any`, außer den beiden Zufallsnamen auf x86: Eine
  `asm`-Prozedur ist in einer Domäne nur sicher, wenn sie zu ihr gehört,
  und der Zufallspool ruft sie in `rand`. Die Attrappen berühren nur
  gemeinsame Statics und bleiben `in any`, was Code in `rand` ebenfalls
  rufen darf.
- `domain_owner` antwortet 1, wenn `arch_core_word` 0 ist. `gsbase_boot`
  löscht beim Start die GS-Basis des ersten Kerns und lässt
  `arch_core_word` das MSR lesen; davor und auf dem Host antwortet es 0
  ohne `rdmsr`.
- `clock_source` hat `arch_clock_read` als Vorgabe; `fs_unix` und
  `fs_ticks` rufen die Namen direkt.
- `net/net.tmxl` und `ssh/packet.tmxl` nehmen `arch_cycles`, wo sie den
  Zeitstempelzähler lasen.

### Lieferanten

- Jedes Programm nutzt genau einen Lieferanten. `kernel/main.tmxl`
  bindet `arch/x86/arch.tmxl` ein; zwei Lieferanten definieren jeden
  Namen doppelt, und ein Programm ohne Lieferanten scheitert am ersten
  `arch_*`-Namen oder an `clock_source`, dessen Initialisierer eine
  Prozedur nennen muss.
- Nur ein Lieferant bindet `pit.tmxl`, `rtc.tmxl` oder eine Datei unter
  `kernel/arch/x86/` per `use` ein. x86-Dateien, die weitere ihrer Namen
  rufen (`timer_us`, `timer_since`, `timer_tsc_ms`, `timer_init`),
  verlassen sich auf den Lieferanten ihres Programms; seit M85d lesen
  portable Dateien die ersten drei als `arch_us`, `arch_since` und
  `arch_cycles_per_ms`.
- Von den 153 Host-Tests nutzen 93 die Attrappen, 30 den x86-Lieferanten
  (die, die `proc.tmxl`, `smp.tmxl`, den Hypervisor, weitere Namen von
  `pit.tmxl` oder rdrand erreichen), und 30 erreichen keinen
  `arch_*`-Namen. `random_test` nimmt den x86-Lieferanten mit Absicht, um
  rdrand zu prüfen.
- `tamxlc check` einer einzelnen portablen Datei braucht einen
  Lieferanten als zweite Wurzel: `tamxlc check kernel/fs.tmxl
  kernel/arch/test/arch.tmxl`, oder den x86-Lieferanten für die Sicht des
  Kernels.
- Die VS-Code-Erweiterung fügt `arch/x86/arch.tmxl` aus dem nächsten
  Ordner darüber hinzu, der eine hat, wenn die `use`-Zeilen einer Datei
  keinen Lieferanten erreichen, für die Diagnosen und für Nachschlagen
  (`Index.provider`).
- Die Lösungen von Lektion 12 des Kurses binden den x86-Lieferanten
  neben `kernel/shell.tmxl` ein.

### Für aarch64 geprüft

Mit den Attrappen bestehen `serial.tmxl`, `klog.tmxl`, `domain.tmxl`,
`ssh/random.tmxl`, `civil.tmxl`, `blk.tmxl` und `fs.tmxl` `tamxlc check
--target aarch64`. `clock.tmxl` erreicht über `keys.tmxl` noch
`fwcfg.tmxl` (M85c), das Netz den `handler` von `net/nic.tmxl` (M85b).

### Tests

- Jeder Host-Test endet mit seinem Lieferanten mit `result: 0`;
  `random_test` ruft `arch_entropy_has` und `arch_entropy` über `rand`.
- `front_test` zählt zehn `use`-Zeilen in `kernel/ssh/ssh.tmxl`, die
  `pit.tmxl` nicht mehr einbindet.
- `editors/vscode/test/features.test.js`: der gefundene Lieferant für
  eine portable und eine x86-Datei, keiner für die Wurzel des Kernels,
  einen Test mit Attrappen und `lib/`, und `arch_ticks` nachgeschlagen in
  `pit.tmxl` oder in den Attrappen.
- `desk-load-test` ruft `desktop-test -NoStart`: Sein Finger-Schritt
  (M83) startet ein Programm, das ein Build auf einem Kern abweist (M53),
  und bestand daher nur, wenn der Start zwischen zwei Builds fiel.
- Stufe 3 auf `tamxos-next`, einmal unter SeaBIOS, und `selfhost-test`:
  Das auf TamXOs gebaute Image gleicht dem des Seeds Byte für Byte.

## M85b – Geräte-Interrupts angemeldet (1.6.1)

Die Entscheidung ist ADR 0121.

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/x86/irqs.tmxl` | `arch_irq_attach`, `irqs_43`, `irqs_48`, `irqs_49`, `irqs_50`, `irqs_none`, `irqs_unattached` und die Handler auf 43, 48, 49 und 50 |
| `kernel/arch/test/arch.tmxl` | `arch_irq_attach`, das true antwortet und nichts behält |
| `kernel/net/nic.tmxl` | `nic_irq` (war `handler nic_msi_irq at 49`) |
| `kernel/net/virtio_net.tmxl` | `virtio_irq_intx` (war `handler virtio_irq at 43`), `virtio_irq_msix` (war `handler virtio_msix at 48`) |
| `kernel/usb/xhci.tmxl` | `xhci_irq` (war `handler xhci_msi_irq at 50`) |
| `kernel/irq.tmxl` | die Weckzeiten mit `arch_cycles` statt `rdtsc` |

### Wie ein Interrupt läuft

- `arch_irq_attach(vector, p) -> bool` ist `in boot` und setzt das Static
  des Vektors; die Treiber rufen es aus `nic_init`, `virtio_net_init` und
  `xhci_init`, bevor sie MSI, MSI-X oder den INTx einschalten. Ein Vektor
  außer 43, 48, 49 und 50 antwortet false, und `nic_init` lässt MSI dann
  aus.
- Der Handler des Vektors ruft die angemeldete Prozedur und schickt das
  EOI: `intr_eoi(11)` für 43, den INTx von virtio-net auf der ISA-Leitung
  11, `intr_eoi_vector()` für die MSI-Vektoren. Vor einer Anmeldung zählt
  er in `irqs_unattached`.
- Die angemeldeten Prozeduren sind `in irq` und tun, was die Handler
  taten: `net_irq` oder `irq_wake`, den Zähler des Treibers und beim INTx
  von virtio das Lesen des ISR, das die Leitung senkt.

### Für aarch64 geprüft

Mit den Attrappen bestehen nun auch `irq.tmxl` und `net/link.tmxl`. Die
Kartentreiber und `usb/xhci.tmxl` erreichen über `pci.tmxl` noch
`paging.tmxl` (M85c).

### Tests

- Jeder Host-Test, unverändert: Keiner rief einen Handler.
- Stufe 3 auf `tamxos-next`, einmal unter SeaBIOS, und `selfhost-test`.

## M85c, Schritt 1 – Die x86-Schicht und die Wurzel (1.6.2)

Die Entscheidung ist ADR 0122. Schritt 2 (die Kerne und die Gates) und
Schritt 3 (Paging, die Abbildung von PCI, Port-I/O, der Test über die
`use`-Zeilen) folgen.

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/x86/root.tmxl` | die Wurzel des Kernels: `main.tmxl`, `arch.tmxl`, `boot.tmxl`; `tamxos.toml` nennt sie |
| `kernel/arch/x86/boot.tmxl` | die x86-Schritte von `kmain`, `arch_selftest`, `arch_sleep` (war `kernel_sleep`), `nx_selftest` |
| `kernel/arch/x86/arch.tmxl` | der Lieferant, nun die ganze Schicht außer `boot.tmxl` |
| `kernel/arch/x86/gdt.tmxl`, `idt.tmxl`, `tss.tmxl`, `exceptions.tmxl`, `irq_defaults.tmxl`, `pic.tmxl`, `lapic.tmxl`, `ioapic.tmxl`, `intr.tmxl`, `hpet.tmxl`, `pit.tmxl`, `rtc.tmxl`, `fpu.tmxl`, `ps2.tmxl`, `acpi.tmxl`, `efirt.tmxl`, `fwcfg.tmxl` | aus `kernel/` verschoben, unverändert bis auf die Namen unten |
| `kernel/arch/x86/reset.tmxl` | `arch_reset` (war `power_reset`), `arch_power_off` (war `power_off`), die Ports und `reset_fallback` |
| `kernel/arch/x86/pcicfg.tmxl` | die Ports 0xCF8 und 0xCFC, `pci_address`, `arch_pci_cfg_read`, `arch_pci_cfg_write` |
| `kernel/power.tmxl` | die Frist, das Sync und die Meldungen; `power_reset_hook` und `power_off_hook` zeigen von Haus aus auf die beiden Namen oben |
| `kernel/arch/x86/tests/` | `acpi_test`, `fwcfg_test`, `hpet_test`, `idt_test`, `intr_test` (verschoben), `reset_test` (die S5-Schritte von `power_test`), `pcicfg_test` |

### Die Namen

| Name | x86 | Attrappe |
| --- | --- | --- |
| `arch_input_init() -> bool` (`in boot`) | vorher `ps2_init` | false |
| `arch_input_present()`, `arch_kbd_present()` | ein PS/2-Controller, eine PS/2-Tastatur | false |
| `arch_kbd_byte(out)`, `arch_mouse_byte(out)` | die PS/2-Ringe | false |
| `arch_mouse_wheel()` | das Rad der IntelliMouse | false |
| `arch_input_kicked()`, `arch_input_unkick()` | `ps2_kick` | false, nichts |
| `arch_input_wake(p)` (`in boot`) | setzt `ps2_irq_wake` | nichts |
| `arch_msi_ok()` | APIC-Modus | `arch_test_msi` |
| `arch_msi_address()`, `arch_msi_data(v)` | die Nachricht des lokalen APIC | 0, der Vektor |
| `arch_irq_line_on(line, vector) -> bool` | gibt die ISA-Leitung im PIC-Modus frei, wenn sie auf vector ankommt | false |
| `arch_pci_cfg_read`, `arch_pci_cfg_write` | die Ports, solange es kein ECAM-Fenster gibt | lauter Einsen, nichts |
| `arch_boot_entry_ready`, `_add`, `_next`, `_list`, `_text`, `ARCH_BOOT_NONE` | die Boot####-Variablen von UEFI (waren `efirt_ready`, `efirt_boot_add` usw.) | keine |
| `arch_host_files()`, `arch_host_file(name, buf, cap, size)` | fw_cfg von QEMU | false |
| `arch_reset()`, `arch_power_off()` | `reset.tmxl` | nichts |

### Der Startablauf

`kmain` behält seine Reihenfolge und ruft die x86-Schritte beim Namen:
`arch_boot_start` (die GS-Basis; seit M89a macht es auch aus dem
Wert, den der Lader übergab, die BootInfo, ADR 0135), `arch_boot_tables` (die
EFI-Systemtabelle, GDT und IDT), `arch_boot_firmware` (ACPI, bevor die
Abbildung von Seite 0 fällt), `arch_boot_runtime` (die
UEFI-Laufzeitdienste, nach dem Härten), `arch_boot_interrupts` (APICs
oder PIC, der Timer, `sti`), `arch_boot_procs` (die Fehlerbehandlung
und der Wachhund, nach `proc_init`), `arch_boot_pci` (ECAM aus der
MCFG), `arch_input_init`, `arch_boot_cores` (TSS, SSE, `smp_init`),
`arch_input_wake` und in der Hauptschleife `arch_sleep`. `selftest_run`
ruft zuerst `arch_selftest`, sodass `idt`, `acpi`, `breakpoint`, `pic`,
`apic`, `hpet`, `pit` und `nx` vor `smp` kommen.

### Tests

- Jeder Host-Test; `power_test` mit den Attrappen, `partgpt_test`,
  `virt_test` und `iommu_test` mit dem x86-Lieferanten; `msix_test`
  schaltet MSI über `arch_test_msi` ein.
- `manifest_test` liest die Wurzel aus `tamxos.toml`; die
  VS-Code-Erweiterung prüft `main.tmxl` mit der Wurzel
  (`features.test.js`).
- Stufe 3 auf `tamxos-next`, einmal unter SeaBIOS, und `selfhost-test`.

## M85c, Schritt 2 – Die Kerne und der Wechsel (1.6.3)

Die Entscheidung ist ADR 0123. Schritt 3 (Paging, die Abbildung von PCI,
Port-I/O, der Test über die `use`-Zeilen) folgt.

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/x86/ctx.tmxl` | `ProcCtx` (aus `proc.tmxl`), `IrqFrame` (aus `irq.tmxl`), die Selektoren (`ctx_cs`, `ctx_ss`, `ctx_selectors`, war `proc_selectors`), die Namen `arch_ctx_*` und `arch_frame_*`; Teil des Lieferanten |
| `kernel/arch/x86/mmu.tmxl` | `arch_tlb_flush`; Teil des Lieferanten |
| `kernel/arch/x86/switch.tmxl` | `arch_enter` (war `proc_enter`), `proc_returned`, `proc_trap`, `proc_index_trap`, `arch_leave` (war `proc_leave`), `arch_away` (war `proc_away_now`), `arch_yield` (war `proc_yield_now`), die fünf Tore mit ihren Einträgen, die Namen `arch_gate_*` |
| `kernel/arch/x86/cores.tmxl` | aus `smp.tmxl`: das Trampolin, `SmpBoot`, INIT und SIPI, die IDT der Kerne und `core_vector`, `core_start`, `core_entry`, der APIC eines Kerns, `smp_init`, `smp_possible`, `smp_note_page`, `smp_start_cores`, `smp_answer`; `cores_probe` (war `proc_core_probe`) und die Namen `arch_core_*` |
| `kernel/arch/x86/kernel.tmxl` | der Lieferant für Programme, die `proc.tmxl` oder `smp.tmxl` erreichen: `arch.tmxl`, `switch.tmxl`, `cores.tmxl` |
| `kernel/arch/x86/root.tmxl`, `boot.tmxl` | binden `kernel.tmxl` ein; `arch_boot_tables` ruft `smp_note_page` |
| `kernel/smp.tmxl` | der Briefkasten `Core`, die Entscheidungen von `core_trap`, die Schleife des Kerns, `core_begin`, die Aufträge, `smp_restart`, `smp_wake` |
| `kernel/proc.tmxl` | die Prozesstabelle und die Dienste, mit `proc_why`, `proc_ret`, `proc_trap_rip`, `proc_ctx` und `proc_cur_ctx`, die der Wechsel liest und schreibt |

### Die Namen

| Name | x86 | Attrappe |
| --- | --- | --- |
| `arch_ctx_init()` | liest die Selektoren des Kernels | nichts |
| `arch_ctx_pc(c)` | `rip` | `pc` |
| `arch_ctx_call(c, pc, top, back)`, `arch_ctx_call_arg(c, pc, top, back, arg)` | leert den Kontext, legt `back` (und `arg` darüber) unter `top` und richtet `rip` und `rsp` darauf | leert ihn, setzt `pc` und `sp` |
| `arch_ctx_gate_arg(c, k)` | Argument `k` der vier von `sys.call`, n zuerst, vom Stack des Programms | 0 |
| `arch_ctx_return(c, value)` | kehrt aus dem Aufruf zurück: `rax`, `rip` vom Stack, `rsp` + 8 | behält `value` |
| `arch_ctx_save(c, f)` | jedes Register des Frames | `pc` und `sp` |
| `arch_frame_pc(f)`, `arch_frame_vector(f)` | `rip`, der Vektor | die Felder |
| `arch_frame_missing(f)` | ein Seitenfehler auf einer Seite, die nicht da ist | false |
| `arch_frame_fault_addr(f)` | cr2 bei einem Seitenfehler, sonst 0 | das Feld |
| `arch_frame_resume(f, sp, pc)` | `rip`, `rsp`, Interrupts an | die Felder |
| `arch_tlb_flush()` | lädt cr3 neu | nichts |
| `arch_enter(c)`, `arch_leave(why)`, `arch_yield()`, `arch_away()` | das Asm des Wechsels, direkt gerufen | nichts |
| `arch_gate_call`, `_write`, `_trap`, `_index`, `_return` | die Adressen der Tore | 0 |
| `arch_core_enter(c)`, `arch_core_sleep()`, `arch_core_halt()`, `arch_fault_now()` | das Asm der Kerne | nichts |
| `arch_core_eoi()`, `arch_core_answer()`, `arch_core_wake(id)` | das EOI, Vektor 51 an den ersten Kern, Vektor 52 an die APIC-ID | nichts |
| `arch_core_timer(steps)`, `arch_core_timer_stop()` | der APIC-Timer einmalig, angehalten | nichts |
| `arch_core_probe()` | die Adresse der Probe | 0 |
| `arch_core_restart(k) -> bool` | gibt das TSS frei, startet den Kern | false |
| `arch_core_trap_kind(f)` | `ARCH_TRAP_SPURIOUS` (255), `_TICK` (32), `_WAKE` (52), `_FAULT` (unter 32), `_OTHER` | `ARCH_TRAP_OTHER` |

### Wie es zusammenpasst

- Jeder Host-Test bindet einen Lieferanten ein: die Attrappen,
  `arch.tmxl`, oder `kernel.tmxl`, wenn er `proc.tmxl` oder `smp.tmxl`
  erreicht (26 Tests, die Lösungen von Lektion 12). `switch.tmxl` und
  `cores.tmxl` binden selbst `kernel.tmxl` ein, sodass sich jede allein
  prüft.
- `core_entry` ruft `core_start`, das die GS-Basis, die IDT, das TSS und
  den APIC setzt und dann `core_begin` aus `smp.tmxl` ruft; die Einträge
  von `core_vector` rufen `core_trap`, das `arch_core_trap_kind` fragt und
  wie bisher entscheidet.
- Die Tore prüfen weiter `smp_on`, bevor sie die GS-Basis lesen.

### Tests

- Jeder Host-Test; `proc_test` nimmt die Adresse des Tors von
  `arch_gate_call`; `idt_test` und `hpet_test` nehmen den x86-Lieferanten,
  und `idt_test` zählt jeden Handler seines Programms.
- Die VS-Code-Erweiterung nimmt `kernel.tmxl` für `smp.tmxl` und
  `shell.tmxl` und findet `arch_enter` in `switch.tmxl`
  (`features.test.js`); `IrqFrame` wird in `ctx.tmxl` gefunden.
- Stufe 3 auf `tamxos-next`, einmal unter SeaBIOS, und `selfhost-test`.

## M85c, Schritt 3 – Die MMU, Port-I/O und der Run-Bereich (1.6.4)

Die Entscheidung ist ADR 0124. Damit ist M85c erreicht; M85d verlegt den
Hypervisor.

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/x86/mmu.tmxl` | `arch_mmu_*` und `arch_tlb_*`, `IA32_EFER` (aus `cores.tmxl`), das Asm `arch_mmu_global_on` (war `paging_set_pge`), `arch_tlb_flush_global` (war `paging_flush_global`), `arch_mmu_write_protect` (war `paging_set_wp`) und `mmu_ext_features` (war `paging_cpu_has_giant` und `paging_cpu_has_nx`) |
| `kernel/arch/x86/io.tmxl` | `arch_io_read8`, `16`, `32`, `arch_io_write8`, `16`, `32`; Teil des Lieferanten |
| `kernel/arch/x86/switch.tmxl` | dazu `arch_run_call` (war `run_call`), `run_trap`, `run_index_trap`, ihre Einträge, `arch_gate_run_trap` und `arch_gate_run_index` |
| `kernel/arch/x86/ctx.tmxl` | dazu `arch_frame_error` |
| `kernel/paging.tmxl` | die Tabellenlogik, die Bits `PAGE_*`, `paging_dry_run`, `paging_split_giant`; den Prozessor über `arch_mmu_*` und `arch_tlb_*` |
| `kernel/winmap.tmxl` | `win_flush` ruft `arch_tlb_flush_page` |
| `kernel/net/virtio_net.tmxl`, `kernel/virtio_blk.tmxl` | den ersten Port des Fensters als Zahl (`vio_base`, `virtio_isr_port`, `blk_base`), gelesen und geschrieben über `arch_io_*`; `virtio_blk` nach Registerindex (`blk_r8` bis `blk_w32`) |
| `kernel/tamxl/run.tmxl` | `RunContext`, `IndexFault` und das Ergebnis, die das Asm des Wechsels schreibt; den Frame über `arch_frame_*` |
| `seed/src/split_tests.rs` | der Seed-Test über die `use`-Zeilen und die Prüfung für aarch64 |

### Die Namen

| Name | x86 | Attrappe |
| --- | --- | --- |
| `arch_mmu_load(root)` | lädt cr3 | nichts |
| `arch_mmu_global_on()` | setzt CR4.PGE | nichts |
| `arch_mmu_has_giant() -> bool` | CPUID 0x80000001, EDX Bit 26 | false |
| `arch_mmu_no_exec() -> bool` (`in boot`) | EDX Bit 20, dann EFER.NXE | false |
| `arch_mmu_write_protect()` | setzt CR0.WP | nichts |
| `arch_tlb_flush_page(virt)` | `invlpg` | nichts |
| `arch_tlb_flush_global()` | CR4.PGE aus und an | nichts |
| `arch_io_read8(port)` bis `arch_io_write32(port, v)` | `in` und `out` | lauter Einsen, nichts |
| `arch_frame_error(f)` | der Fehlercode | 0 |
| `arch_run_call(entry) -> u64` | der Aufruf in den Run-Bereich, direkt gerufen | 0 |
| `arch_gate_run_trap()`, `arch_gate_run_index()` | die Adressen der Traps | 0 |

### Wie es zusammenpasst

- `paging.tmxl` lässt den Prozessor unter `paging_dry_run` weiter in
  Ruhe; die Tabellenlogik, `paging_split_giant` und `CR0.WP` verhalten
  sich wie bisher.
- Die Bits `PAGE_*` und `WIN_*` sind das Eintragsformat von x86 und
  bleiben portabel, bis M88 beiden Tabellenlogiken Helfer für Einträge
  gibt (ADR 0124); die ungecachte Abbildung von PCI geht mit ihnen.
- `kernel.tmxl` ist der Lieferant jedes Programms, das `proc.tmxl`,
  `smp.tmxl` oder `tamxl/run.tmxl` erreicht.

### Für aarch64 geprüft

`seed/src/split_tests.rs`: `portable_files_never_use_arch` geht jede
`.tmxl` unter `kernel/` außerhalb von `kernel/arch/` und der Testordner
durch und schlägt bei einem `use` einer Datei unter `kernel/arch/` fehl;
`portable_files_check_for_aarch64` prüft sie in einem Programm mit den
Attrappen für aarch64. Er lässt aus, was eine Datei aus `HYPERVISOR`
erreicht (25 Dateien neben den 16 genannten, darunter `main.tmxl`,
`proc.tmxl`, `smp.tmxl`, `shell.tmxl` und `desktop.tmxl`), und die
Bruchstücke aus `FRAGMENTS`, deren Eigentümer er auslässt
(`deskshort.tmxl`, `sched.tmxl`, `shellsnd.tmxl`, `shellstick.tmxl`);
139 Dateien bestehen. M85d leert beide Listen.

### Tests

- Jeder Host-Test; `run_test` nimmt `kernel.tmxl` und die Adresse der
  Trap von `arch_gate_run_trap`.
- `cargo test`: die beiden Tests der Aufteilung; `win_flush` zurück auf
  `cpu.invlpg` oder `use "arch/x86/io.tmxl"` in `kernel/blk.tmxl` macht
  sie rot.
- Die VS-Code-Erweiterung nimmt `kernel.tmxl` für `tamxl/run.tmxl` und
  findet `arch_run_call` in `switch.tmxl`; ihr Grammatiktest liest das
  Asm von `switch.tmxl`.
- Stufe 3 auf `tamxos-next`, einmal unter SeaBIOS, und `selfhost-test`.

## M85d, Schritt 1 – Der Hypervisor unter kernel/virt (1.6.5)

Die Entscheidung ist ADR 0125. Schritt 2 legt den Hypervisor hinter Namen
und schließt M85 ab.

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/virt/` | aus `kernel/`: `guest.tmxl`, `vmx.tmxl`, `ept.tmxl`, `vmexit.tmxl`, `vm.tmxl`, `vmapic.tmxl`, `vmargs.tmxl`, `vmblk.tmxl`, `vmboot.tmxl`, `vmcpuid.tmxl`, `vmdev.tmxl`, `vmdisk.tmxl`, `vmfwd.tmxl`, `vmint.tmxl`, `vmmsr.tmxl`, `vmnet.tmxl`, `vmpass.tmxl`, `vmpci.tmxl`, `vmpic.tmxl`, `vmserial.tmxl`, `vmshm.tmxl`, `vmvcon.tmxl`, `vmvirtio.tmxl`, `vmvirtq.tmxl`, `vmvsock.tmxl`, `guestmem.tmxl`, `virt.tmxl`, `iommu.tmxl`, `shellvm.tmxl`, `shellvirt.tmxl`, `shelliommu.tmxl` |
| `kernel/virt/tests/` | ihre 26 Host-Tests aus `kernel/tests/` |
| `kernel/net/vmtap.tmxl`, `kernel/shellmachine.tmxl` | bleiben: die Seite des Netzes für die Karte eines Gastes und `machine` der Shell |
| `seed/src/split_tests.rs` | `HYPERVISOR` nennt die neuen Pfade |

### Tests

- Jeder Host-Test an seinem neuen Ort, `cargo test`, die Tests der
  VS-Code-Erweiterung.
- Auf `tamxos-next` Stufe 1, die Skripte des Hypervisors (`proc-test`,
  `smp-test`, `virt-test`, `vm-test`, `vm-linux-test`, `guest-test`,
  `pass-test`) und der Kernsatz.

## M85d, Schritt 2 – Der Hypervisor hinter Namen (1.6.6)

Die Entscheidung ist ADR 0126. Sie schließt M85 ab: Jede portable Datei
von `kernel/` lässt sich für aarch64 prüfen.

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/virt/hyp.tmxl` | der Lieferant des Hypervisors auf x86: bindet `kernel/arch/x86/kernel.tmxl`, `smp.tmxl`, `proc.tmxl`, `shell.tmxl` und die Dateien des Hypervisors ein; `virt_boot`, `virt_poll`, `virt_core_off`, `virt_core_run` (war `core_run_guest` aus `smp.tmxl`), `virt_guest_frames`, `virt_guest_entry`, `virt_guest_end`, `virt_guest_pending`, `virt_streams_close` |
| `kernel/virt/none.tmxl` | dieselben Namen ohne Hypervisor, mit `VmAsk`, den Diensten und den Namen der Shell |
| `kernel/virt/vmsys.tmxl` | aus `proc.tmxl`: die Dienste der Gäste als `virt_sys_guest_ask`, `_shm`, `_open`, `_read`, `_find`, das neue `_close`, mit `vmsys_wait` (war `proc_guest_wait`) und `vmsys_ask_msg` |
| `kernel/virt/screenshare.tmxl`, `tests/screenshare_test.tmxl` | aus `kernel/` und `kernel/tests/` verschoben |
| `kernel/virt/shellvirt.tmxl` | dazu `shell_machine_virt` (die Zeilen `vmx:` und `iommu:` von `machine`) und `shell_put_screenshare` (der Teil der Bildschirmzeile über einen Gast) |
| `kernel/arch/x86/kernel.tmxl` | bindet `../../virt/hyp.tmxl` ein |
| `kernel/arch/x86/fpu.tmxl`, `pit.tmxl` | `arch_fpu_fresh`, `arch_fpu_load`, `arch_fpu_save`, `arch_core_fpu_load`, `arch_core_fpu_save`, `arch_fpu_reset`, `ARCH_FPU_BYTES` (waren `fpu_*`, `core_fpu_*`, `FPU_BYTES`); `arch_us`, `arch_since` (waren `timer_us`, `timer_since`) und das neue `arch_cycles_per_ms` |
| `kernel/arch/test/arch.tmxl`, `boot.tmxl` | die Attrappen der FPU und des Timers; `boot.tmxl` neu mit den Attrappen der Schritte des Starts |
| `kernel/proc.tmxl`, `smp.tmxl`, `main.tmxl`, `shell.tmxl`, `shellmachine.tmxl` | kein `use` unter `kernel/virt/`; die Namen oben |

### Die Namen ohne Hypervisor

| Name | `none.tmxl` |
| --- | --- |
| `virt_boot`, `virt_poll`, `virt_core_off`, `virt_core_run`, `virt_guest_entry`, `virt_guest_end`, `virt_streams_close` | nichts |
| `virt_guest_frames`, `virt_guest_pending` | 0, false |
| `virt_sys_guest_ask`, `_open` | „kein Gast“ (1) |
| `virt_sys_guest_read`, `_close` | „kein Strom“ (7) |
| `virt_sys_guest_find`, `_shm` | 0 |
| `shell_cmd_vm`, `shell_cmd_iommu`, `shell_machine_virt` | `vmx: not available`, `iommu: none`, `vmx: no` und `iommu: none` |
| `shell_cmd_virt` | `virt: no hypervisor on this target` |
| `shell_put_screenshare`, `shell_vm_key`, `shell_vm_ask_abort` | nichts |
| `shell_vm_step`, `shell_vm_ask_step`, `shell_vm_stream_step`, `shell_in_console` | false |

### Wie es zusammenpasst

- Die Wurzel und jeder Host-Test, der `kernel.tmxl` nimmt, haben den
  Hypervisor wie bisher; `hyp.tmxl` bindet `kernel.tmxl` ein, sodass es
  sich allein prüft.
- Der Seed-Test prüft die 152 portablen Dateien von `kernel/` in einem
  Programm mit `kernel/arch/test/arch.tmxl`, `boot.tmxl` und
  `kernel/virt/none.tmxl` für aarch64 und schlägt bei einem `use` unter
  `kernel/arch/` oder `kernel/virt/` fehl; `HYPERVISOR` und `FRAGMENTS`
  sind fort.
- Der Installer liest `machine` in denselben Worten.

### Tests

- Jeder Host-Test; `proc_test` und `shell_test` rufen die Dienste unter
  ihren Namen `virt_sys_guest_*`. `cargo test`: Ein `use "virt/vm.tmxl"`
  in `kernel/blk.tmxl` macht den Test der Aufteilung rot.
- Die ganze Suite auf `tamxos-next`, einmal unter SeaBIOS, und
  `selfhost-test`.
