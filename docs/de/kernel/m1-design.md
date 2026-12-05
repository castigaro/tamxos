*Deutsche Fassung von [docs/kernel/m1-design.md](../../kernel/m1-design.md); das englische Original ist maßgeblich.*

# M1-Entwurf – Kernel-Grundlagen

Dies ist der Vertrag zwischen den M1-Kernelmodulen. Jedes Modul ist eine Datei
unter `kernel/`, geschrieben in TamXL v0 (siehe `docs/language/overview.md`).
Die Module werden parallel entwickelt; daher sind Namen, Signaturen und
Seiteneffekte unten festgelegt, Details innerhalb eines Moduls sind frei.

## Grundregeln

- Keine serielle Ausgabe aus Init- oder Arbeitsprozeduren. Ausgegeben wird nur
  in Prozeduren, deren Name auf `_print` endet, damit die Logik auf dem Host
  laufen kann.
- Alles, was ein Modul von einem anderen braucht, läuft über die hier
  aufgeführten Prozeduren; kein Modul liest die Statics eines anderen Moduls.
- Kontexte: Die Hardware-Initialisierung läuft `in boot`; Prozeduren, die
  Interrupt-Handler aufrufen dürfen, sind `in any` und dürfen weder blockieren
  noch allozieren; außer den Handlern ist nichts `in irq`.
- Jedes Modul liefert `<module>_selftest() -> bool in any`, das das Modul auf
  echter Hardware ohne Ausgabe prüft, sowie einen Host-Test unter
  `kernel/tests/<module>_test.tmxl`, wo die Logik hardwarefrei ist.
- Host-Tests: `kmain(u: u64) -> u64 in boot` liefert 0 bei Erfolg, sonst die
  Nummer der fehlgeschlagenen Prüfung. Ausführen mit
  `cd seed && cargo run --release -- run ../kernel/tests/<module>_test.tmxl`.
  `cargo run --release -- check <file.tmxl>` kompiliert nur. Host-Tests können
  keine Ports, MMIO, Steuerregister oder `cpu.invlpg` berühren; solche Aufrufe
  werden, wo vermerkt, mit dem `_dry_run`-Static des Moduls abgesichert.
- Zahlen typisiert halten: Koordinaten und Zähler `u64`, es sei denn, ein
  Hardware-Register schreibt die Breite vor. Arithmetik mit gemischten Breiten
  braucht `as`.

## Speicherkarte nach dem Boot

| Bereich | Inhalt | Besitzer |
| --- | --- | --- |
| `0x0000`–`0x0FFF` | Real-Mode-IVT und BIOS-Daten, unberührt | Firmware |
| `0x1000`–`0x6FFF` | Stage-2-Seitentabellen (Identitätsabbildung der ersten 4 GiB mit 2-MiB-Seiten) | Stage 2, ersetzt durch paging.tmxl |
| `0x7C00`–`0x8DFF` | Code von Stage 1 und Stage 2, nach der Übergabe tot | – |
| `0x9000`–`0x932F` | Boot-Info (`BootInfo` in `boot_info.tmxl`) | Stage 2, für den Kernel schreibgeschützt |
| `0x10000`–`0x7FFFF` | Kernel-Bereitstellungspuffer, nach der Übergabe tot | – |
| `0x100000`–`kernel_end` | Kernel-Image (text, rodata, data) und bss einschließlich des 64-KiB-Stacks | Kernel |
| `kernel_end`– | frei für den physischen Frame-Allocator | pmm.tmxl |
| Framebuffer (`BootInfo.fb_addr`) | Gerätespeicher, kein RAM | fb.tmxl |

`kernel_end` ist ein `u64`-Static, das der Compiler bereitstellt; es enthält
die physische Adresse direkt hinter dem bss des Kernels. `KERNEL_LOAD` ist die
Konstante `0x100000` in `boot_info.tmxl`.

## Interrupt-Frame

Handler werden mit der M1-Spracherweiterung deklariert:

```
handler timer at 32 (f: @IrqFrame)
    ticks <- ticks + 1
    pic_eoi(0)
end
```

Der Compiler erzeugt den Einstiegs-Stub (Push aller allgemeinen Register,
einheitlicher Frame, Aufruf, Pops, `iretq`) und füllt das Static
`handler_stubs: [u64; 256]` mit den Stub-Adressen; `idt.tmxl` installiert sie.
Der Rumpf läuft `in irq` und sieht den gesicherten Zustand über `f` (der Record liegt seit M85c in `kernel/arch/x86/ctx.tmxl`):

```
record IrqFrame
    r15 : u64   r14 : u64   r13 : u64   r12 : u64
    r11 : u64   r10 : u64   r9 : u64    r8 : u64
    rdi : u64   rsi : u64   rbp : u64   rbx : u64
    rdx : u64   rcx : u64   rax : u64
    vector : u64
    error : u64
    rip : u64   cs : u64   rflags : u64   rsp : u64   ss : u64
end
```

`error` ist der CPU-Fehlercode für die Vektoren 8, 10–14, 17, 21 und sonst 0.

## Module und ihre Schnittstellen

### gdt.tmxl (lead)

`proc gdt_init() in boot` – lädt die eigene GDT des Kernels (null, Code 0x08,
Daten 0x10) und lädt die Segmentregister neu.

### idt.tmxl, exceptions.tmxl (lead)

`proc idt_init() in boot` – baut die IDT aus `handler_stubs` und lädt sie.
`exceptions.tmxl` deklariert Handler für die Vektoren 0–31, die den Frame
ausgeben und anhalten.

### pic.tmxl (agent B)

- `proc pic_init() in boot` – bildet die beiden 8259-PICs auf die Vektoren
  32–47 um und maskiert jede Leitung.
- `proc pic_enable(irq: u8) in any`, `proc pic_disable(irq: u8) in any`
- `proc pic_eoi(irq: u8) in any` – End of Interrupt für `irq` 0–15.
- `proc pic_selftest() -> bool in any` – das Maskenregister liefert beim
  Zurücklesen den geschriebenen Wert.

### pit.tmxl (agent B)

- `proc pit_init(hz: u32) in boot` – programmiert Kanal 0 auf `hz` Takte pro
  Sekunde und aktiviert IRQ 0.
- `handler pit_tick at 32 (f: @IrqFrame)` – erhöht den Tick-Zähler und sendet
  das EOI.
- `proc arch_ticks() -> u64 in any`
- `proc pit_sleep(ticks: u64) in any` – wartet aktiv, mit `cpu.hlt()` in der
  Schleife.
- `proc pit_selftest() -> bool in any` – die Ticks schreiten während einer
  Wartezeit voran.

### pci.tmxl (agent B)

- `record PciDevice` mit `bus: u8`, `dev: u8`, `func: u8`, `vendor: u16`,
  `device: u16`, `class: u8`, `subclass: u8`, `prog_if: u8`, `header: u8`,
  `bar: [u32; 6]`, `irq_line: u8`.
- `proc pci_scan() in boot` – zählt über die Ports `0xCF8`/`0xCFC` alle Busse,
  Geräte und Funktionen in eine statische Tabelle mit bis zu 32 Geräten auf.
- `proc pci_count() -> u64 in any`, `proc pci_device(i: u64) -> @PciDevice
  in any`
- `proc pci_find(vendor: u16, device: u16) -> @PciDevice in any` – Zeiger auf
  den ersten Treffer oder 0.
- `proc pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 in any`,
  `proc pci_write32(...)`.
- `proc pci_print() in any` – eine Zeile je Gerät über die serielle
  Schnittstelle.
- `proc pci_selftest() -> bool in any` – mindestens die Host-Bridge wurde
  gefunden.

### pmm.tmxl (agent A)

- `const FRAME_SIZE: u64 = 4096`
- `proc pmm_init(info: @BootInfo, reserved_end: u64) in boot` – baut aus den
  nutzbaren E820-Bereichen unterhalb von 4 GiB eine Frame-Bitmap und markiert
  alles unterhalb von `reserved_end` (das Ende des Kernels) sowie das erste
  MiB als belegt.
- `proc pmm_alloc() -> u64 in any` – physische Adresse eines genullten freien
  Frames, 0 bei Erschöpfung.
- `proc pmm_free(addr: u64) in any`
- `proc pmm_total_frames() -> u64 in any`, `proc pmm_free_frames() -> u64 in
  any`
- `proc pmm_selftest() -> bool in any`

### heap.tmxl (agent A)

- `proc heap_init() in boot` – bereitet einen First-Fit-Freilisten-Allocator
  über einer statischen Arena von 2 MiB vor.
- `proc kalloc(size: u64) -> @u8 in any` – 16-Byte-ausgerichtet, 0 bei
  Erschöpfung.
- `proc kfree(p: @u8) in any` – verschmilzt benachbarte Blöcke.
- `proc heap_used() -> u64 in any`, `proc heap_free() -> u64 in any`
- `proc heap_selftest() -> bool in any`

### paging.tmxl (agent C)

- Flags: `PAGE_PRESENT`, `PAGE_WRITE`, `PAGE_USER`, `PAGE_WRITE_THROUGH`,
  `PAGE_NO_CACHE`, `PAGE_HUGE`, `PAGE_NO_EXEC`.
- `proc paging_init() in boot` – alloziert kerneleigene Tabellen aus dem pmm,
  bildet die ersten 4 GiB mit 2-MiB-Seiten identisch ab, bildet den
  Framebuffer-Bereich mit Write-through ab, lädt `cr3`.
- `proc map_page(virt: u64, phys: u64, flags: u64) -> bool in any` –
  4-KiB-Abbildung, legt Tabellen bei Bedarf an und teilt bei Bedarf eine
  2-MiB-Seite.
- `proc unmap_page(virt: u64) in any`
- `proc virt_to_phys(virt: u64) -> u64 in any` – 0, wenn nicht abgebildet.
- `static paging_dry_run: bool` – wenn wahr, werden `set_cr3` und `invlpg` (seit M85c `arch_mmu_load` und `arch_tlb_flush_page`)
  übersprungen, damit die Logik auf dem Host läuft.
- `proc paging_selftest() -> bool in any`

### selftest.tmxl (agent D)

- `proc selftest_check(name: str, ok: bool) in any` – gibt
  `selftest: <name> ok` oder `selftest: <name> FAIL` aus und zählt
  Fehlschläge.
- `proc selftest_run() in boot` – führt die Selbsttests aller Module aus und
  gibt `SELFTEST OK` oder `SELFTEST FAIL <count>` aus.

## Init-Reihenfolge in main.tmxl (lead)

serial → gdt → idt → pic → pit → `cpu.sti()` → pmm → paging → heap → pci →
fb → selftest → Banner.
