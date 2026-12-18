# M88 – TamXOs startet auf ARM in QEMU (ab 1.9.0)

Die fünfte Runde von [Roadmap 8](../roadmap8.md) startet TamXOs auf
einem Kern der Maschine `virt` von QEMU. Sie hat drei Teilrunden:

- M88a bringt den Lader, den Boot-Stub, das aarch64-Image und den
  Device Tree (ADR 0132).
- M88b bringt die MMU mit den eigenen Seitentabellen des Kernels und das
  Eintragsformat je Architektur (ADR 0133).
- M88c bringt die Exception-Vektoren, den GIC, den Generic Timer und die
  Shell auf der seriellen Konsole (ADR 0134).

Seit M89a ist der ARM-Kernel der portable Kernel, und die Shell des
Kernels auf der seriellen Konsole ersetzt das `kmain` für ARM und die
serielle Shell von M88c ([m89-design.md](m89-design.md)).

## M88a – Der Einstieg auf ARM (1.9.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `boot/a64.asm` | den Lader: den Kopf eines arm64-Image, den Schritt von EL2 nach EL1, die Boot-Abbildung und die Caches |
| `tamxos-arm.toml` | das Manifest des aarch64-Image `tamxos-arm.img` |
| `seed/src/build.rs` | `produce_a64`: den Lader, den Kernel an seinem Label `kernel` und `image_size` |
| `seed/src/lang/codegen/a64.rs` | `entry_boot` und `patch_entry` für aarch64 |
| `kernel/tamxl/build.tmxl` | `build_run_a64`, dasselbe Image im Compiler in TamXL |
| `kernel/tamxl/gen_a64.tmxl` | `ga_entry_boot` und `ga_patch_entry` |
| `kernel/fdt.tmxl` | den Leser des Device Tree und `fdt_boot_info` |
| `kernel/arch/a64/root.tmxl` | die Wurzel des ARM-Kernels |
| `kernel/arch/a64/arch.tmxl`, `uart.tmxl`, `core.tmxl` | die aarch64-Schicht: den PL011 hinter `arch_serial_*`, TPIDR_EL1 hinter `arch_core_word` |
| `kernel/arch/a64/boot.tmxl` | das `kmain` für ARM bis `pmm` |
| `scripts/arm-boot-test.ps1` | startet das Image in QEMU auf dem Entwicklungsrechner |

### Das Image

| Versatz | Inhalt |
| --- | --- |
| `0x0000` | `b entry`, dann der Kopf des arm64-Image: `text_offset` 0, `image_size`, Flags 2 (Little Endian, 4-KiB-Seiten), die Kennung `ARM\x64` bei `0x38` |
| `0x0040` | der Code des Laders und seine Konstanten |
| `0x1000` | die Boot-Abbildung: vier Einträge der Stufe 1 zu 1 GiB, der Rest der Seite null |
| `0x2000` | der Blob des Kernels, beginnend mit dem Boot-Stub |

- QEMU lädt ein Image, dessen `image_size` nicht null ist, bei RAM +
  2 MiB + `text_offset`; darum ist `[image] base` `0x40200000`, und der
  Kernel läuft bei `0x40202000`. Der Image-Schreiber verlangt das Label
  `kernel` des Laders bei `[kernel] load_address` und die Bytes des
  Laders davor.
- `image_size` umfasst die 8 KiB des Laders, den Blob, bss und Stack,
  damit ein Lader dort nichts ablegt. QEMU legt den Baum bei RAM +
  128 MiB ab (unter 256 MiB bei RAM + der Hälfte des RAM); der Lader
  bleibt in `wfi` stehen, wenn der Baum im Speicher des Image liegt.

### Der Lader

1. x19 behält x0, die Adresse des Baums.
2. Auf EL2 (`CurrentEL` 2):
   - `HCR_EL2` ist `RW`, also läuft EL1 in AArch64;
   - `CNTHCTL_EL2` gibt EL1 den physischen Zähler und Timer, und
     `CNTVOFF_EL2` ist 0;
   - `CPTR_EL2` und `HSTR_EL2` fangen nichts ab;
   - `SCTLR_EL1` bekommt seinen Startwert mit abgeschalteter MMU;
   - `SPSR_EL2` ist EL1h mit gesperrten D, A, I und F, und `eret`
     springt in den Teil für EL1.
3. Auf EL1:
   - `CPACR_EL1` lässt Gleitkomma und SIMD ohne Abfangen laufen;
   - MAIR hat Attribut 0 Device nGnRnE und Attribut 1 normales
     Write-back;
   - TCR gibt 39-Bit-Adressen über TTBR0 mit 4-KiB-Seiten, gecachte
     inner-shareable Tabellengänge, keine Gänge über TTBR1 und
     36-Bit-physische Adressen;
   - die Boot-Abbildung bildet das erste GiB als Gerätespeicher mit PXN
     und UXN ab und die nächsten drei als normalen inner-shareable
     Speicher;
   - nach `tlbi vmalle1` setzt SCTLR M, C, I und SA und löscht A und
     WXN.
4. `b kernel` mit x0 = dem Baum.

### Der Boot-Stub

```
mov x19, x0
adrp x0, bss_start
add x0, x0, :lo12:bss_start
movz x1, #count_lo
movk x1, #count_hi, lsl #16
cbz x1, done
again: str xzr, [x0], #8
subs x1, x1, #1
b.ne again
done: adrp x2, stack_top
add x2, x2, :lo12:stack_top
mov sp, x2
str x19, [sp, #-16]!
bl kmain
halt: wfi
b halt
```

- Die Anzahl ist bss und Stack in Qwords, höchstens 2^32 − 1.
  `patch_entry` prüft die ersten fünf Wörter (`0xAA0003F3`, `adrp` und
  `add` bei 4 und 8, `0xD2800001` bei 12, `0xF2A00001` bei 16) und
  trägt ihre Direktwerte ein.
- `kmain` bekommt die Adresse des Baums als Argument im Push-Platz, wie
  jede Prozedur ihre Argumente bekommt.

### Der Device Tree

`fdt_open(p, cap)` nimmt den Baum an, wenn:
- die Kennung `0xD00DFEED` ist und die Version mindestens 17, mit
  höchstens 17 als letzter kompatibler Version;
- `totalsize` in `cap` passt;
- die Blöcke im Baum liegen.

Die anderen Prozeduren arbeiten auf dem geöffneten Baum. Ein Knoten ist
der Versatz seines Tokens `FDT_BEGIN_NODE`, und `FDT_NONE` steht für
keinen.

| Prozedur | Liefert |
| --- | --- |
| `fdt_find(path)` | den Knoten eines absoluten Pfads; ein Teil ohne `@` trifft auch einen Namen mit Unit-Adresse (`/memory` findet `memory@40000000`) |
| `fdt_first_child`, `fdt_next_sibling`, `fdt_next_node`, `fdt_parent` | die Struktur des Baums |
| `fdt_prop(node, name, len)` | den Versatz des Werts einer Eigenschaft und seine Länge |
| `fdt_prop_u32`, `fdt_has_string` | ein `u32` mit Ersatzwert, eine Zeichenkette einer Liste |
| `fdt_find_compatible(compat, after)` | den nächsten Knoten in Dokumentreihenfolge, dessen `compatible` compat enthält |
| `fdt_reg(node, i, base, size)` | Eintrag i von `reg` in `#address-cells` und `#size-cells` des Elternknotens (ohne sie 2 und 1, jeweils höchstens 2) |
| `fdt_reserved(i, base, size)` | Eintrag i des Blocks der Speicherreservierungen |
| `fdt_stdout()` | den Knoten, den `stdout-path` von `/chosen` nennt, über einen Pfad oder einen Alias aus `/aliases`, ohne Optionen nach einem Doppelpunkt |
| `fdt_boot_info(info, at)` | eine BootInfo: Kennung, `BOOT_FIRMWARE_DT`, jeder Bereich von `reg` eines Knotens mit `device_type = "memory"` nutzbar, der Reservierungsblock und der Baum reserviert, auf 4 KiB aufgerundet |

Die Interrupts kommen mit M88c (`fdt_irq`); die Übersetzung über
`ranges` wartet, bis ein Gerät hinter einem Bus sie braucht.

### Der ARM-Kernel

`kernel/arch/a64/root.tmxl` nutzt die aarch64-Schicht und `boot.tmxl`.
`kmain(dtb)`:
1. setzt `sys_index` auf seine eigene Fehlerprozedur und löscht
   TPIDR_EL1;
2. öffnet den Baum, nimmt den PL011 aus `stdout-path` und startet darauf
   die serielle Konsole;
3. gibt den Baum, den UART, jeden Eintrag der Speicherkarte, die Rahmen
   von `pmm` und seine Rahmentabelle aus und wartet dann in `wfi`.

```
TamXOs on aarch64
kernel: entered kmain
kernel: device tree of 1048576 bytes at 0x0000000048000000
kernel: uart pl011 at 0x0000000009000000 size 0x0000000000001000
kernel: memory at 0x0000000040000000 size 0x0000000080000000
kernel: reserved at 0x0000000048000000 size 0x0000000000100000
kernel: pmm has 523461 of 524032 frames free
kernel: frame table of 100 KiB for 3072 MiB, map of 2 entries
kernel: the boot on aarch64 ends here until M88b
```

- `pmm` reserviert den Kernel von `KERNEL_LOAD` (1 MiB wie auf x86) bis
  `kernel_end`; auf ARM deckt das auch die 2 MiB unter dem Image ab.
  RAM über 4 GiB liegt außerhalb der Boot-Abbildung; `pmm` zählt es
  mit, aber vor M88b berührt es nichts.
- Der PL011 behält die Baudrate der Firmware; QEMU beachtet sie nicht,
  die des Pi kommt mit M91.

### Tests

- `a64_tests.rs`: `the_boot_stub_zeroes_bss_and_stack_and_passes_x0_to_kmain`.
- `build.rs`: `an_aarch64_manifest_builds_the_loader_and_the_kernel`,
  das auch den Kopf, `image_size` und ein Label `kernel` abseits von
  `load_address` abdeckt.
- `gen_a64_test` 3047: der Boot-Snippet `ARENA_BOOT` Byte für Byte wie
  der des Seeds. Ohne den Patch der unteren Hälfte scheitert 3047.
- `fdt_test`, auf x86 und auf ARM in QEMU, über den Baum von QEMU mit
  2 GiB. Er prüft den Kopf, Pfade, Zellen, `compatible`, `stdout-path`
  über Pfad und Alias und die BootInfo.
- `arm-boot-test` startet das Image auf EL2 mit 2 GiB, auf EL1 mit
  1 GiB und auf EL2 mit 4 GiB. Er prüft jede Zeile und die Rahmen von
  `pmm` gegen den Speicher. Ohne `msr hcr_el2` scheitert der Start auf
  EL2.
- `selfhost-test` baut `tamxos-arm.toml` auf TamXOs und vergleicht das
  Image Byte für Byte mit dem des Seeds.

## M88b – Die eigenen Seitentabellen des Kernels auf ARM (1.9.1)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/page_flags.tmxl` | die portablen Flags `PAGE_*`, die eigenen Bits von x86 |
| `kernel/paging.tmxl` | die Tabellen des Kernels über `arch_pte_*`, `paging_is_ram` und die Gerätezuordnung unter 4 GiB |
| `kernel/winmap.tmxl` | die gültigen Einträge der Fenster über `arch_pte_*` |
| `kernel/arch/x86/mmu.tmxl` | `KERNEL_LOAD`, die Eintragsprozeduren für x86, `arch_mmu_device_unless_ram` falsch |
| `kernel/arch/test/arch.tmxl` | dasselbe für Host-Tests und den Schalter `arch_test_device` |
| `kernel/arch/a64/pte.tmxl` | das Eintragsformat von VMSAv8-64 |
| `kernel/arch/a64/mmu.tmxl` | `KERNEL_LOAD`, TTBR0, den TLB und die Schalter der MMU |
| `boot/a64.asm` | die vierstufige Boot-Abbildung, IPS von TCR aus `ID_AA64MMFR0_EL1`, MAIR mit Attribut 2 |

### Die Eintragsprozeduren

| Prozedur | x86 | aarch64 |
| --- | --- | --- |
| `arch_pte_table(phys, user)` | `phys` mit P, W und `user & PAGE_USER` | `phys` mit den Bits 0 und 1 |
| `arch_pte_open(e, user)` | `e` mit `user & PAGE_USER` | `e` |
| `arch_pte_leaf(phys, flags, big)` | `phys`, `flags` und P, Bit 7 wenn big | siehe die Tabelle unten |
| `arch_pte_present(e)` | Bit 0 | Bit 0 |
| `arch_pte_big(e)` | Bits 0 und 7 | Bit 0 gesetzt, Bit 1 gelöscht |
| `arch_pte_addr(e)` | Bits 12 bis 51 | Bits 12 bis 47 |
| `arch_pte_flags(e)` | `e` ohne die Adresse und Bit 7 | siehe unten |
| `arch_pte_change(e, set, clear)` | `e` mit `set` hinzu und `clear` weg | die Flags geändert und der Eintrag neu gebildet |

Eine Seite oder ein Block auf aarch64:

| Flag | Eintrag |
| --- | --- |
| immer | gültig (Bit 0), das Access-Flag (Bit 10); Bit 1 für eine Seite der Stufe 3 |
| `PAGE_NO_CACHE` | AttrIndx 0 (Device nGnRnE), PXN, UXN, ohne Shareability |
| `PAGE_WRITE_THROUGH` | AttrIndx 2 (normal, nicht gecacht), inner shareable |
| keins davon | AttrIndx 1 (normal, Write-back), inner shareable |
| kein `PAGE_WRITE` | AP[2] (Bit 7) |
| `PAGE_USER` | AP[1] (Bit 6) |
| kein `PAGE_GLOBAL` | nG (Bit 11) |
| `PAGE_NO_EXEC` | PXN (Bit 53), UXN (Bit 54) |

Auf x86 wählt `PAGE_WRITE_THROUGH` allein Eintrag 1 der PAT, den M102
für den Bildschirmspeicher zu Write-Combining macht
([m102-design.md](m102-design.md)).
| `PAGE_SHARED` | Software-Bit 55 |

`arch_pte_flags` liest jedes Bit zurück und liefert `PAGE_ACCESSED` für
das Access-Flag. `arch_pte_change` ohne `PAGE_ACCESSED` löscht es, also
löst der nächste Zugriff einen Fehler aus, den der Handler von M89 in die
Marke der Uhr verwandelt.

### Was sich sonst ändert

- `paging_init` bildet die 2-MiB-Seiten unter 4 GiB mit `PAGE_WRITE |
  PAGE_GLOBAL` ab. Wenn `arch_mmu_device_unless_ram()` gilt, bekommt
  eine Seite, die keinen nutzbaren Eintrag der BootInfo überlappt,
  stattdessen `PAGE_WRITE | PAGE_NO_CACHE | PAGE_NO_EXEC`.
- `paging_flags_of` liefert portable Flags und `PAGE_HUGE` für eine
  2-MiB- oder 1-GiB-Seite; für eine fehlende 4-KiB-Seite liefert es 0.
- `KERNEL_LOAD` liegt beim Lieferanten: `0x100000` auf x86, `0x40203000`
  auf aarch64. `pmm` reserviert das Image von dort bis `kernel_end`, und
  `paging_harden` macht seinen Code ausführbar und schreibgeschützt.
- Die Boot-Abbildung des Laders ist der Baum des Kernels mit
  48-Bit-Adressen:
  - die Tabelle der Stufe 0 bei Versatz `0x1000` mit einem Eintrag, die
    Tabelle der Stufe 1 bei `0x2000` mit vier Blöcken zu 1 GiB, der
    Kernel bei `0x3000` (`0x40203000`);
  - TCR `0x803510` mit IPS aus `ID_AA64MMFR0_EL1[3:0]`;
  - MAIR `0x44FF00`.
  `arch_mmu_load` schreibt TTBR0 zwischen `dsb ishst` und `tlbi
  vmalle1`, und `arch_tlb_flush_page` nutzt `tlbi vaae1` mit der
  Seitennummer.

Das `kmain` für ARM macht nach `pmm` weiter:

```
kernel: paging uses kernel-owned tables
kernel: data not executable, code read-only
kernel: memory above 4 GiB: 1024 MiB
selftest: paging ok
selftest: nx ok
kernel: the boot on aarch64 ends here until M88c
```

Die Zeile zum Speicher über 4 GiB kommt nur mit 4 GiB oder mehr. `nx`
prüft die Tabellen: der Code von `a64_here` ist vorhanden, ausführbar
und schreibgeschützt, der Stack unter `kernel_end` beschreibbar und
nicht ausführbar. Die letzte Seite der Zeichenketten bleibt wie auf x86
beschreibbar und ausführbar.

### Tests

- `pte_test` (`kernel/arch/a64/tests/`, auf x86 und auf ARM in QEMU)
  prüft:
  - Blöcke und Seiten jedes Speichertyps, Tabellen, die zurückgelesenen
    Flags;
  - `arch_pte_change` der Schreib- und Ausführungsrechte und des
    Access-Flags.
  Mit einer als Block kodierten Seite scheitert er mit 1.
- `paging_test` 98 bis 100: mit `arch_test_device` macht die
  Identitätsabbildung die 2-MiB-Seiten ohne RAM zu Gerätespeicher und
  lässt RAM normal. Ohne die Frage in `paging_init` scheitert er mit 98.
- `arm-boot-test` prüft in allen drei Starts die Tabellen, die Härtung,
  beide Selbsttests und den Speicher über 4 GiB.
- Auf x86 behalten die Einträge ihre Bits: jeder Host-Test,
  `selfhost-test`, die Speicherskripte und der Kernsatz.

## M88c – Vektoren, der GIC, der Timer und die serielle Shell (1.9.2)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/a64/vectors.tmxl` | die Tabelle bei VBAR_EL1, `IrqFrame`, `a64_exception`, den Bericht eines Fehlers, die Proben der Selbsttests |
| `kernel/arch/a64/gic.tmxl` | den GICv2: Distributor und CPU-Schnittstelle, `arch_irq_attach`, `a64_gic_enable`, `a64_gic_take`, die Zähler |
| `kernel/arch/a64/timer.tmxl` | den Generic Timer: `arch_cycles`, `arch_us`, `arch_since`, `arch_cycles_per_ms`, den Takt hinter `arch_ticks` und `arch_tick_hz` |
| `kernel/arch/a64/uart.tmxl` | wie in M88a, dazu den Empfangsinterrupt mit seinem Ring, `a64_uart_read` |
| `kernel/arch/a64/psci.tmxl` | `arch_reset` und `arch_power_off` über PSCI |
| `kernel/arch/a64/shell.tmxl` | die serielle Shell: den Zeileneditor und seine Befehle, `A64Facts` |
| `kernel/arch/a64/boot.tmxl` | die neuen Schritte des Starts und die Schleife der Shell |
| `kernel/fdt.tmxl` | `fdt_irq` |
| `seed/src/lang/codegen/a64.rs`, `kernel/tamxl/gen_a64.tmxl` | ein `asm proc`, assembliert an seinem Versatz im Code |

### Der Ursprung von asm-Rümpfen

Beide aarch64-Codegeneratoren assemblieren den Rumpf eines `asm proc` an
seinem Versatz im Code statt bei 0. `align n` füllt dann bis zu einem
Vielfachen von n, gezählt vom Anfang des Codes, also von der Ladeadresse
des Kernels auf einer 4-KiB-Grenze. Die Vektortabelle braucht das, denn
VBAR_EL1 nimmt nur eine 2-KiB-Grenze. x86 behält den Ursprung 0, und die
Checker assemblieren jeden Rumpf weiter bei 0, nur für seine Fehler. Der
Seed-Test `asm_bodies_align_from_the_code_start` legt einen Rumpf neben
eine 64-Byte-Grenze und prüft, dass `align 64` auf einer landet; mit
Ursprung 0 scheitert er.

### Die Vektoren

`a64_vectors_install` schreibt die Adresse der Tabelle nach VBAR_EL1.
Die Tabelle hat 16 Einträge zu 128 Bytes:

| Einträge | Genommen |
| --- | --- |
| 0 bis 3 | in EL1 auf SP_EL0: Sync, IRQ, FIQ, SError |
| 4 bis 7 | in EL1 auf dem eigenen Stack, wo der Kernel läuft |
| 8 bis 11 | aus EL0 in AArch64 (Programme, M89) |
| 12 bis 15 | aus EL0 in AArch32 |

Ein Eintrag reserviert 304 Bytes auf dem Stack, sichert x0 und x1, legt
seine Nummer in x0 und springt zum gemeinsamen Pfad. Der gemeinsame Pfad
füllt den `IrqFrame`:

| Versatz | Feld |
| --- | --- |
| 0 | `x`: x0 bis x30 |
| 248 | `sp`: der Stackzeiger vor der Ausnahme |
| 256 | `elr`, 264 `spsr`, 272 `esr`, 280 `far` |
| 288 | `kind`: die Nummer des Eintrags |
| 296 | `pad` |

Er ruft `a64_exception(frame)`, stellt die Register, ELR und SPSR wieder
her, nimmt den Stackzeiger aus `sp` und kehrt mit `eret` zurück. Ein
Handler darf `elr` ändern, um anderswo fortzufahren.

`a64_exception`:
- Eintrag 5 (ein IRQ in EL1) geht an `a64_gic_take`;
- Eintrag 4 (Sync in EL1) fährt fort bei einem `brk` (Klasse 0x3C,
  danach), bei einem Instruction Abort an `a64_probe_fetch` (Klasse 0x21,
  bei x30, wie `ret` es täte) und bei einem Schreibfehler an
  `a64_probe_write` (Klasse 0x25 mit WnR, nach dem Speichern);
- alles andere schreibt `exception:` mit dem Eintrag, der Klasse, ESR,
  ELR, FAR, SPSR, sp und x0 bis x30, danach `kernel: halted after
  exception`.

### Der GIC

`a64_gic_init(dist, cpu)` liest die Zahl der Interrupts aus GICD_TYPER
(höchstens 1020). Es schaltet jeden Interrupt ab und löscht ihn, gibt
jedem die Priorität 0xA0 und richtet die SPIs auf den ersten Kern. Dann
schaltet es den Distributor und die CPU-Schnittstelle mit der
Prioritätsmaske 0xF0 ein.

| Prozedur | Tut |
| --- | --- |
| `arch_irq_attach(vector, p)` | merkt sich p für die GIC-Nummer vector unter 256, beim Start |
| `a64_gic_enable(id, edge)` | schaltet id ein; ein SPI wird flanken- oder pegelgesteuert |
| `a64_gic_take()` | liest GICC_IAR, zählt, ruft, was angehängt ist, schreibt GICC_EOIR; Nummern ab 1020 sind kein Interrupt |
| `a64_gic_count(id)` | den Zähler von id, das letzte Feld für jede Nummer ab 256 |

`fdt_irq(node, i, edge)` gibt die Nummer von Eintrag i aus `interrupts`:
Typ 0 (SPI) n ist 32 + n, Typ 1 (PPI) n ist 16 + n, und die unteren Bits
der Flags zeigen eine Flanke. Der UART von QEMU hat SPI 1 (33, Pegel),
der dritte Eintrag seines Timers, der virtuelle Timer, PPI 11 (27).

### Der Timer

- `a64_timer_init` liest CNTFRQ_EL0 (62,5 MHz in QEMU, 54 MHz auf dem
  Pi).
- `arch_cycles` ist CNTVCT_EL0 nach einem `isb`. Der Lader hat
  CNTVOFF_EL2 auf 0 gesetzt, wenn er in EL2 einstieg, also stimmen der
  virtuelle und der physische Zähler überein.
- `a64_timer_start(intid, hz)` hängt den Takt an, stellt den virtuellen
  Timer mit CVAL einen Schritt voraus und schaltet den PPI ein.
- Jeder Takt zählt und stellt CVAL einen Schritt nach der letzten Frist,
  oder nach jetzt, wenn Takte verpasst wurden.

### Eingabe und Strom

- Der Empfangs- und der Empfangs-Timeout-Interrupt des UART füllen einen
  Ring von 256 Bytes, und `a64_uart_read` nimmt daraus.
- Ohne den Interrupt fragen `a64_uart_read` und `a64_uart_waiting` das
  FIFO.
- `a64_psci_boot` nimmt den Weg aus `method` des Knotens, der mit
  `arm,psci-0.2` oder `arm,psci` verträglich ist.
- `arch_reset` sendet SYSTEM_RESET (0x84000009), `arch_power_off`
  sendet SYSTEM_OFF (0x84000008).

### Die serielle Shell

Die Shell des ARM-Kernels liegt in `kernel/arch/a64/shell.tmxl`, bis
`main.tmxl` und die Shell des Kernels mit M89 auf ARM dazukommen.

Der Editor:
- druckbare Bytes kommen in die Zeile und werden zurückgegeben;
- Entf und Rücktaste löschen das letzte mit `\b \b`;
- Strg+C schreibt `^C` und einen neuen Prompt;
- CR oder LF führt die Zeile aus, ein LF direkt nach einem CR tut nichts;
- Escape-Sequenzen (ESC, `[`, bis zu einem Endbyte) werden übersprungen.

| Befehl | Antwortet |
| --- | --- |
| `help` | die Befehle im Layout von `help` des Kernels |
| `version` | `TamXOs 1.9.2` (`A64_SHELL_VERSION`) |
| `uptime` | `up N s (T ticks)` |
| `ticks` | die Takte |
| `mem` | `memory: N MiB usable, M MiB free`, das Image, die Frame-Tabelle und die Seitentabellen |
| `machine` | `model` der Platine, `compatible` des ersten Kerns mit MIDR, Speicher, den GIC, den Timer, den UART, PSCI und die Vektoren |
| `irq` | jede GIC-Nummer mit Interrupts, die des Timers und des UART benannt |
| `echo <text>` | den Text |
| `clear` | leert den Bildschirm |
| `reboot`, `poweroff` | `rebooting` oder `powering off`, eine halbe Sekunde später PSCI |

### Der Start

Die Vektoren kommen direkt nach `serial_init`, also werden Fehler
während des Starts gemeldet. Nach dem Selbsttest des Pagings macht der
Kernel weiter:

```
kernel: vectors at 0x0000000040204800 size 0x0000000000000800
selftest: vectors ok
selftest: nx ok
kernel: gic v2 distributor at 0x0000000008000000 size 0x0000000000010000
kernel: gic has 288 interrupts
selftest: gic ok
kernel: timer at 62500 kHz, ticks at 100 Hz on irq 27
kernel: uart receives on irq 33
kernel: interrupts enabled
selftest: timer ok
SELFTEST OK (5 checks)
TamXOs shell. Type help.
tamxos:/# 
```

- `vectors`: ein `brk` kam zurück.
- `nx`: zwei Fehler kamen zurück:
  - ein Aufruf in einen frischen Frame, der `ret` enthält;
  - ein Speichern in den Boot-Stub bei `KERNEL_LOAD`.
  Dazu werden die Tabellen wie in M88b geprüft.
- `timer`: zwei Takte innerhalb einer Sekunde des Zählers.

### Tests

- `shell_test` (`kernel/arch/a64/tests/`, auf beiden Zielen) gibt dem
  Editor Bytes und vergleicht, was über `serial_tap` hinausgeht:
  - das Banner, `version`, Entf, Strg+C, eine Escape-Sequenz, CR LF;
  - `echo`, einen unbekannten Befehl, `uptime`, `ticks`, `irq`,
    `machine`, `mem` und `help`.
  Ohne die Regel für CR LF scheitert er mit 5.
- `fdt_test` 60 bis 65: die Interrupts des UART, des Timers und der RTC,
  und keiner für den GIC. Mit PPIs ab 17 scheitert er mit 63.
- `arm-boot-test` verbindet sich in allen drei Starts mit der seriellen
  Schnittstelle von QEMU, einem TCP-Server auf dem Loopback:
  - Er prüft die Startzeilen, die Vektoren auf einer 2-KiB-Grenze, die
    fünf Selbsttests, den GIC, den Timer und den Interrupt des UART.
  - Er führt `version` gegen `kernel/main.tmxl` aus, `machine` mit PSCI
    über `smc` in EL2 und `hvc` in EL1, und `mem`.
  - Der erste Start führt außerdem `help` aus, zweimal `uptime` im
    Abstand von 1,5 s, `ticks`, `irq`, `echo`, einen unbekannten Befehl,
    Entf, eine Escape-Sequenz, Strg+C und `reboot`.
  - `poweroff` beendet jeden Start.
  Ohne den eingeschalteten Interrupt des UART bekommt die Shell keine
  Bytes, und der Test scheitert.
