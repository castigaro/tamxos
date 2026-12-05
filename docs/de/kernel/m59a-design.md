# M59a – Ein Linux-Kernel startet

ADR 0084 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.44.0, die erste Hälfte von M59 in Roadmap 5: Debians Kernel 6.12
startet in einem Gast auf `tamxos-next` bis `Run /init as init
process`. M58 (`docs/kernel/m58-design.md`) beschreibt den
Hypervisor-Kern, auf dem dies aufbaut.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/guest.tmxl` | die Records `VmBoot`, `VmMsrs`, `VmApic`, `VmSerial`, `VmDev` und die neuen Felder von `Guest`, der Konsolenring (`vm_con_put`, `vm_con_at`, `VM_CON_CAP`), die Austrittsgründe `VM_EXIT_*`, `VM_KIND_*`, `VM_MODE_*` |
| `kernel/virt/vmx.tmxl` | IA32_VMX_MISC Bit 5, die MSR-Bitmap (`vmx_msr_bitmap_*`), der Gast im Protected Mode (`vmx_prot_cr0`, `vmx_prot_cr4`, `vmx_write_guest(g)`), die CR-Masken, `vmx_sync`, `vmx_guest_load`, `vmx_guest_save`, `vmx_fxsave`, `vmx_fxrstor` |
| `kernel/virt/vmexit.tmxl` | RDMSR-, WRMSR-, CR-, WBINVD- und INVD-Austritte, `vmexit_cr`, die Ports über `vmdev.tmxl` |
| `kernel/virt/vmcpuid.tmxl` | `vmcpuid_answer`: was der Gast von CPUID sieht |
| `kernel/virt/vmmsr.tmxl` | `vmmsr_read`, `vmmsr_write`: die nachgebildeten MSRs und die Registerdatei des x2APIC |
| `kernel/virt/vmdev.tmxl` | `vmdev_in`, `vmdev_out`: die Portkarte, der 8254, die Masken der 8259, CMOS |
| `kernel/virt/vmserial.tmxl` | die 16550A: `vmserial_init`, `vmserial_in`, `vmserial_out`, `vmserial_push` |
| `kernel/virt/vmboot.tmxl` | das Linux-Boot-Protokoll: `vmboot_parse`, `vmboot_layout`, `vmboot_zero_page`, `vmboot_e820`, `vmboot_gdt`, `vmboot_mptable`, `vmboot_load`, `vmboot_mp` |
| `kernel/virt/vm.tmxl` | `vm_start_linux`, `vm_slot_of`, Pids und Nutzer des letzten Gasts je Platz |
| `kernel/virt/shellvm.tmxl` | `vm start`, `vm stop`, `vm output`, die Art und die Konsole in der Liste |
| `kernel/proc.tmxl` | `proc_start_guest` nimmt den Namen als Bytes |
| `seed/src/x86/`, `kernel/tamxl/x86.tmxl` | `fxsave [reg]` und `fxrstor [reg]` in beiden Assemblern |
| `kernel/virt/tests/vmboot_test.tmxl`, `vmcpuid_test.tmxl`, `vmmsr_test.tmxl`, `vmdev_test.tmxl`, `vmserial_test.tmxl` | Host-Tests der neuen Module |
| `kernel/virt/tests/vmx_test.tmxl`, `vmexit_test.tmxl`, `shell_test.tmxl`, `x86_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `docker/guest/` | der Hilfscontainer, der das Gast-Image baut |
| `scripts/vm-linux-test.ps1` | der Test auf `tamxos-next` |

## Der Gast-Record

`Guest` behält jedes Feld aus M58 und bekommt dazu:

| Feld | Bedeutung |
| --- | --- |
| `kind` | `VM_KIND_HELLO` (0) oder `VM_KIND_LINUX` (1) |
| `boot` (`VmBoot`) | wie der Gast startet: `mode` (`VM_MODE_REAL` oder `VM_MODE_PROT`), `rip`, `rsp` und für den Protected Mode `gdt_base`, `gdt_limit` und die Selektoren `cs` und `ds`; vom Lader vor `vmx_vcpu_make` gefüllt |
| `cr0`, `cr4` | die Steuerregister, wie die Gastfelder der VMCS sie halten, mit den festen Bits |
| `cr0_shadow`, `cr4_shadow` | was der Gast liest, die Lese-Schatten |
| `efer` | das IA32_EFER des Gasts, wie die VMCS es hält |
| `cr_dirty`, `efer_dirty` | von der Austrittsbehandlung gesetzt, von `vmx_sync` gelöscht, sobald es die Felder geschrieben hat |
| `state` | die physische Adresse des Zustands-Frames des Gasts (Besitzer `guest`): der 512 Bytes große `fxsave`-Bereich ab Offset 0 |
| `msrs` (`VmMsrs`) | KERNEL_GS_BASE, STAR, LSTAR, CSTAR, SFMASK, die nachgebildeten MSRs (APIC-Basis, TSC-Deadline, PAT, MISC_ENABLE, DEBUGCTL), die Zahl unbekannter Zugriffe, ob die Reset-Werte gesetzt sind, das höchste Basis-Blatt von CPUID des Prozessors |
| `apic` (`VmApic`) | die Registerdatei des x2APIC: Id, Version, TPR, SPIV, ESR, ICR, die sechs LVT-Einträge, Startwert und Teiler des Timers, LDR, DFR |
| `serial` (`VmSerial`) | die 16550: IER, LCR, MCR, FCR, SCR, der Teiler, ein Empfangs-FIFO von 256 Bytes |
| `dev` (`VmDev`) | der CMOS-Index, beide Masken der 8259, Port `0x61` mit seinem Refresh-Bit, die drei Kanäle des 8254 |
| `tsc_hz` | die TSC-Frequenz, die dem Gast genannt wird, `timer_tsc_ms × 1000` |
| `con`, `con_head`, `con_len`, `con_total` | der Konsolenring von 64 KiB (`VM_CON_CAP`), das älteste Byte fällt zuerst, und jedes je gesendete Byte |

`vm_reset(k)` nullt den Record, sodass jedes Feld bei 0 beginnt;
`vmmsr_reset` setzt die Reset-Werte der MSRs und des APIC beim ersten
MSR-Zugriff. Nur der Eigentümer eines Records ändert ihn, und neue
Felder der Records des Gasts kommen ans Ende.

## Das Boot-Protokoll

`vmboot_load(g, name, n)` läuft in der Domäne `fs` mit dem Nutzer der
Shell (`users_enter`), liest die Dateien von `/vm/<name>/` (ein Name aus
1 bis 32 Buchstaben, Ziffern, Punkten, Bindestrichen und Unterstrichen)
und schreibt sie Seite für Seite über `ept_host_frame` in die Frames des
Gasts:

1. Die ersten 4096 Bytes von `kernel` kommen in einen Puffer;
   `vmboot_parse` will das Boot-Flag `0xAA55` bei `0x1FE`, `HdrS` bei
   `0x202`, ein Protokoll ab 2.12 (`0x020C`) bei `0x206`, einen Header,
   der (`0x202` + das Byte bei `0x201`) innerhalb des Gelesenen und
   hinter `0x268` endet, und einen Protected-Mode-Kernel nach den
   Setup-Sektoren (`setup_sects` bei `0x1F1`, 0 heißt 4; der Kernel
   beginnt bei `(setup_sects + 1) × 512`). Alles andere ist `vm: not a
   linux kernel`.
2. `vmboot_layout` legt den Kernel nach `0x100000` und eine initrd auf
   die höchste Seite unter `min(Speicher, initrd_addr_max + 1)`, die
   sie ganz über dem Kernel und über `pref_address + init_size` lässt,
   dem Bereich, in den sich der Kernel entpackt; ein Kernel, ein
   Entpackbereich oder eine initrd, die nicht passen, ergeben `vm:
   kernel too big for <MiB> MiB`.
3. Erst die initrd, dann der Kernel werden kopiert; die Zero Page, die
   GDT und die Kommandozeile werden geschrieben; `vmboot_mp` schreibt
   die MP-Tabelle.

Der untere Speicher des Gasts:

| Gast-physisch | Was |
| --- | --- |
| `0xF000` | die GDT: zwei Null-Einträge, flacher Code `0x00CF9A000000FFFF` bei `0x10`, flache Daten `0x00CF92000000FFFF` bei `0x18`, Limit `0x1F` |
| `0x10000` | die Zero Page (`boot_params`, 4 KiB) |
| `0x20000` | die Kommandozeile, mit NUL beendet, höchstens `cmdline_size` und 4095 Bytes |
| `0x9F000` | das obere Ende des Stapels beim Start |
| `0xF0000` | die MP-Tabelle (104 Bytes) |
| `0x100000` | der Protected-Mode-Kernel |
| oberes Speicherende | die initrd, auf eine Seite ausgerichtet |

Die Zero Page beginnt gelöscht; der Setup-Header der Datei wird an
dieselben Offsets kopiert (`0x1F1` bis zum Ende des Headers), dann
setzt der Lader:

| Offset | Feld | Wert |
| --- | --- | --- |
| `0x1E8` | `e820_entries` | 4 |
| `0x1FA` | `vid_mode` | `0xFFFF` |
| `0x210` | `type_of_loader` | `0xFF` |
| `0x211` | `loadflags` | die der Datei mit gesetztem `CAN_USE_HEAP` (`0x80`) und gelöschtem `QUIET` (`0x20`) |
| `0x218`, `0x21C` | `ramdisk_image`, `ramdisk_size` | Platz und Größe der initrd, 0 ohne eine |
| `0x224` | `heap_end_ptr` | `0xFE00` |
| `0x228` | `cmd_line_ptr` | `0x20000` |
| `0x2D0` | `e820_table` | `[0, 0x9FC00)` RAM, `[0x9FC00, 0xA0000)` reserviert, `[0xF0000, 0x100000)` reserviert, `[0x100000, Speicher)` RAM; je 20 Bytes (Adresse, Größe, Typ) |

`screen_info` bleibt null. In der Kommandozeile aus `cmdline` werden
Zeilenenden und Tabulatoren zu Leerzeichen, ein NUL beendet sie, und
Leerzeichen am Ende fallen weg; ohne die Datei oder mit einer leeren
lautet sie `console=ttyS0,115200 earlyprintk=serial,ttyS0,115200
noapic`. `vmboot_guest` setzt dann `g.boot`: Protected Mode, `rip`
`0x100000`, `rsp` `0x9F000`, die GDT bei `0xF000` mit Limit `0x1F`, CS
`0x10`, die Datensegmente `0x18`, und `rsi` `0x10000` mit jedem anderen
Register auf 0.

## Die MP-Tabelle

`vmboot_mptable` schreibt die Strukturen der Intel MultiProcessor
Specification 1.4 nach `0xF0000`; Signatur und Merkmal-Bits der CPU
sind eax und edx aus Blatt 1 von CPUID des Prozessors ohne das, was
`vmcpuid.tmxl` verbirgt.

| Bytes | Was |
| --- | --- |
| 0–15 | der Floating Pointer: `_MP_`, die Konfigurationstabelle bei `0xF0010`, Länge 1, Revision 4, Prüfsumme in Byte 10, keine Standardkonfiguration |
| 16–59 | der Kopf: `PCMP`, Länge der Basistabelle 88, Revision 4, Prüfsumme in Byte 7, OEM `TamXOs  `, Produkt `guest       `, 4 Einträge, lokaler APIC bei `0xFEE00000` |
| 60–79 | Prozessor: APIC-Id 0, Version `0x14`, aktiv und Bootstrap (Flags 3), Signatur, Merkmale |
| 80–87 | Bus 0, `ISA   ` |
| 88–95 | lokaler Interrupt: ExtINT (3) von Bus 0 IRQ 0 an alle APICs (`0xFF`), LINT0 |
| 96–103 | lokaler Interrupt: NMI (1) an alle APICs, LINT1 |

Mit der Tabelle kennt Linux seinen einen Prozessor und den lokalen
APIC ohne ACPI und überspringt `init_bsp_APIC`, das sonst die
xAPIC-Seite bei `0xFEE00000` läse, die Linux im x2APIC-Betrieb nie
abgebildet hat.

## Steuerregister und Long Mode

Ein Gast im Protected Mode startet mit CR0 `((fixed0 & ~PG) & fixed1) |
PE | ET` (NE kommt aus fixed0) und dem Schatten `PE | ET`, CR4 `fixed0
& fixed1` (VMXE) und dem Schatten 0, EFER 0; CS mit dem Selektor aus
`g.boot.cs`, Basis 0, Limit `0xFFFFFFFF` und den Zugriffsrechten
`0xC09B`, die Datensegmente mit `g.boot.ds` und `0xC093`, das GDTR aus
`g.boot`, das IDTR mit Basis 0 und Limit `0xFFFF`. Der Hello-Gast im
Real Mode ist wie in M58.

Die Guest/Host-Maske von CR0 ist NE (`0x20`), die von CR4 VMXE
(`0x2000`), für beide Modi: Jedes andere Bit ändert der Gast ohne
Austritt, und `vmx_read_exit` liest CR0, CR4 und EFER nach jedem
Austritt zurück. Ein CR-Austritt geht an `vmexit_cr`: Die Bits 3:0 der
Qualifikation nennen das Register, 5:4 den Zugriff, 11:8 das
Allzweckregister, 31:16 die Quelle von LMSW.

| Zugriff | Wirkung |
| --- | --- |
| `mov` nach CR0 | der Schatten nimmt den Wert, das VMCS-Feld `(v \| fixed0 & ~(PE \| PG)) & fixed1`; mit gesetztem EFER.LME folgt LMA dem Bit PG |
| `mov` nach CR4 | der Schatten nimmt den Wert, das Feld `(v \| fixed0) & fixed1` |
| `mov` aus CR0 oder CR4 | der Schatten ins Register |
| `clts` | TS in beiden gelöscht |
| `lmsw` | die unteren vier Bits der Quelle in beide, PE wird nie gelöscht |
| CR3, CR8 | `fault: cr3 access`, `fault: cr8 access` (Laden und Speichern von CR8 treten seit M59a aus) |

Vor jedem Eintritt schreibt `vmx_sync` CR0, CR4 und ihre Schatten, wenn
`cr_dirty` gesetzt ist, und EFER, wenn `efer_dirty` gesetzt ist, und
setzt dann die Eintrittssteuerung IA-32e mode guest (Bit 9) aus
EFER.LMA (Bit 10), wie die VMCS es hält. `vmx_prepare` weist einen
Prozessor ab, dessen IA32_VMX_MISC (`0x485`) Bit 5 fehlt, mit dem ein
Austritt LMA in die Steuerung schreibt.

## Die Steuerungen

M59a ergänzt die Steuerungen aus M58:

| Steuerung | Dazu | Warum |
| --- | --- | --- |
| erste (`0x4002`) | Bit 19 und Bit 20 Austritt bei Laden und Speichern von CR8, Bit 28 MSR-Bitmaps | noch kein TPR über CR8; die Bitmap entscheidet, welches MSR austritt |
| zweite (`0x401E`) | Bit 6 Austritt bei WBINVD | die Cache-Leerungen des Gasts gehen weiter, ohne die Caches des Wirts zu berühren |
| Eintritt (`0x4012`) | Bit 9 aus EFER.LMA vor jedem Eintritt | der Long Mode |

Die MSR-Bitmap (`0x2004`) ist ein Frame des Besitzers `kernel`, einmal
in `vmx_prepare` gefüllt: Bytes 0–1023 die Lese-Bits der MSRs `0` bis
`0x1FFF`, 1024–2047 die von `0xC0000000` bis `0xC0001FFF`, 2048–4095
die Schreib-Bits in derselben Reihenfolge; ein gesetztes Bit tritt aus.
Alle Bits werden gesetzt und dann in beiden Richtungen gelöscht für:

| MSR | Name | Umgeschaltet durch |
| --- | --- | --- |
| `0xC0000100`, `0xC0000101` | FS_BASE, GS_BASE | die Gastfelder der VMCS |
| `0x174`, `0x175`, `0x176` | SYSENTER CS, ESP, EIP | die Gastfelder der VMCS |
| `0xC0000102` | KERNEL_GS_BASE | `vmx_guest_load` und `vmx_guest_save` |
| `0xC0000081` bis `0xC0000084` | STAR, LSTAR, CSTAR, SFMASK | `vmx_guest_load` und `vmx_guest_save` |

## Der FPU-Zustand

`vmx_vcpu_make` nimmt den Zustands-Frame mit einem frischen
`fxsave`-Abbild (FCW `0x37F` bei Offset 0, MXCSR `0x1F80` bei Offset 24,
der Rest 0); `vmx_vcpu_free` gibt ihn zurück. `vmx_guest_load` führt
`fxrstor` daraus aus und lädt die fünf MSRs vor dem ersten Eintritt
einer Zeitscheibe; `vmx_guest_save` führt `fxsave` hinein aus, liest
die fünf MSRs zurück und schreibt nach dem letzten Austritt 0 hinein,
auch bei einem abgewiesenen Eintritt. `vmx_core_on` setzt CR4.OSFXSR und
löscht CR0.EM und TS auf dem Kern, damit `fxsave` die XMM-Register
umfasst. Der eigene Code des Kernels nutzt kein Gleitkomma, und seit M80
wird der Zustand eines Programms in seinem FXSAVE-Bereich gesichert, wenn
es den Kern verlässt (ADR 0111), also braucht der Zustand des Wirts hier
keine Sicherung.

## CPUID

`vmcpuid_answer(g)` nimmt die Antwort des Prozessors aus `g.exit.raw`
und Blatt und Unterblatt aus rax und rcx und schreibt die des Gasts,
jede auf 64 Bit mit Nullen erweitert:

| Blatt | Der Gast sieht |
| --- | --- |
| 0 | eax `0x16`, den Hersteller; das höchste Blatt des Prozessors wird in `msrs.cpuid_max` vermerkt |
| 1 | ebx: APIC-Id 0, ein logischer Prozessor, Bits 15:0 behalten; ecx ohne MONITOR, VMX, SMX, EST, TM2, FMA, xTPR, PDCM, PCID, DCA, XSAVE, OSXSAVE, AVX, F16C, mit x2APIC, TSC-Deadline und RDRAND behalten und Bit 31 (Hypervisor) gesetzt; edx ohne MCE, MTRR, MCA, DS, ACPI, HTT, TM, PBE |
| 4 | die Zahlen der Kerne und Threads (eax Bits 31:14) gelöscht |
| 6, `0xA`, `0xD`, `0x14` | null |
| 7 | Unterblatt 0: ebx nur FSGSBASE, BMI1, SMEP, BMI2, ERMS, RDSEED, ADX, SMAP, CLFLUSHOPT; der Rest und andere Unterblätter null |
| `0xB` | Unterblatt 0: `1, 1, 0x100, 0`; Unterblatt 1: `1, 1, 0x201, 0`; höhere: `0, 0, Unterblatt, 0` (ein Thread auf einem Kern, x2APIC-Id 0) |
| `0x15` | `1, 1, tsc_hz, 0`: der Quarz ist der TSC selbst |
| `0x16` | `tsc_hz / 1000000` in eax, ebx und ecx |
| über dem höchsten Blatt des Prozessors bis `0x16`, und über `0x16` | null |
| `0x40000000` | `0x40000000` und `TamXOs      ` in ebx, ecx, edx |
| `0x40000001` bis `0x400000FF` | null |
| `0x80000001` | ecx nur LAHF, LZCNT, PREFETCHW; edx nur SYSCALL, NX, 1-GiB-Seiten, LM (kein RDTSCP) |
| `0x80000007` | edx `0x100` (invarianter TSC) |
| `0x80000008` | eax behalten (die Adressbreiten), der Rest null |
| alles andere | die Antwort des Prozessors |

Mit Blatt `0x15` meldet Linux auf `tamxos-next` ohne Kalibrierung
`tsc: Detected 3210.000 MHz processor`.

## MSRs

`vmexit_handle` reicht RDMSR (ecx, die Antwort nach edx:eax mit beiden
oberen Hälften gelöscht) und WRMSR (edx:eax) an `vmmsr.tmxl` weiter;
beide gehen hinter dem Befehl weiter.

| MSR | Lesen | Schreiben |
| --- | --- | --- |
| `0xC0000080` EFER | `g.efer` | SCE, LME und NXE behalten; LMA, wenn LME gesetzt und CR0.PG an ist (oder LMA gesetzt war); `efer_dirty` |
| `0x1B` APIC-Basis | `0xFEE00100` (BSP) mit den Bits x2APIC (Bit 10) und Enable (Bit 11), beide beim Reset an | Bits 10 und 11 gespeichert |
| `0x10` TSC | der TSC des Prozessors | ignoriert |
| `0x6E0` TSC-Deadline, `0x277` PAT (Reset `0x0007040600070406`), `0x1D9` DEBUGCTL | gespeichert | gespeichert |
| `0x1A0` MISC_ENABLE | 1 (Fast Strings) | ignoriert |
| `0x3A` FEATURE_CONTROL | 1 (gesperrt, kein VMX) | ignoriert |
| `0xCE`, `0x8B`, `0x17`, `0x34`, `0xE2`, `0x1A2`, `0x1AD`, `0x198`, `0x199`, `0x19A`, `0x1FC`, `0x606`, `0x64E`, `0x64F`, `0x1B0` | 0 | ignoriert |
| `0x800` bis `0x8FF` | die x2APIC-Register unten | |
| jedes andere | 0, gezählt, die ersten 16 im Protokoll genannt | ignoriert, gezählt, genannt |

Die x2APIC-Register (MSR `0x800` + xAPIC-Offset / 16) gehen über
MSR-Exits, da weder `tamxos-next` noch der Lenovo
APIC-Register-Virtualisierung hat:

| MSR | Register | Verhalten |
| --- | --- | --- |
| `0x802` | ID | 0 |
| `0x803` | Version | `0x1050014`: Version `0x14`, höchster LVT-Eintrag 5 |
| `0x808`, `0x80A` | TPR, PPR | PPR liest TPR |
| `0x80B` | EOI | Schreiben ignoriert |
| `0x80D` | LDR | Cluster 0, Bit 0 |
| `0x80F` | SPIV | `0xFF` beim Reset |
| `0x810` bis `0x827` | ISR, TMR, IRR | 0 |
| `0x828` | ESR | Schreiben löscht es |
| `0x830` | ICR | gespeichert, 64 Bit |
| `0x832` bis `0x837` | LVT Timer, Thermal, PMC, LINT0, LINT1, Error | gespeichert, beim Reset maskiert |
| `0x838`, `0x839` | Start- und aktueller Zählwert des Timers | gespeichert; der aktuelle liest 0 |
| `0x83E` | Teilerkonfiguration | gespeichert |
| `0x83F` | Self-IPI | ignoriert |

Auf `tamxos-next` berührt Linux 6.12 drei unbekannte MSRs, `0x140`,
`0x179` und `0xC0011029`; `log <pid>` nennt sie als `vm: unknown msr
0x140 read` und ähnlich.

## Die Ports

Jeder I/O-Austritt geht durch `vmdev_in(g, port, size)` und
`vmdev_out(g, port, size, value)`; jedes Gerät ist ein Byte breit, also
liest ein breiterer Zugriff lauter Einsen und schreibt nichts.

| Port | Gerät |
| --- | --- |
| `0x3F8`–`0x3FF` | die 16550A (unten) |
| `0x20`, `0xA0` | Befehle der 8259: lesen 0, Schreiben ignoriert |
| `0x21`, `0xA1` | Masken der 8259: gespeichert und zurückgelesen |
| `0x40`–`0x43` | der 8254: drei Kanäle, die mit 1193182 Hz aus dem TSC und `tsc_hz` zählen, Modi 0 bis 5, Latch- und Read-back-Befehle, unteres, oberes oder beide Bytes |
| `0x61` | Gate von Kanal 2 und Lautsprecher-Bit wie geschrieben, Bit 4 wechselt bei jedem Lesen, Bit 5 der Ausgang von Kanal 2 |
| `0x70`, `0x71` | der CMOS-Index; Status A liest `0x26`, B `0x02`, D `0x80`, alles andere 0 |
| `0x80` | liest 0, Schreiben ignoriert |
| `0x92` | liest `0x02` (A20 an) |
| `0x60`, `0x64`, `0xCF8`, `0xCFC`–`0xCFF`, `0x3B0`–`0x3DF`, jeder andere | lauter Einsen, Schreiben ignoriert |

Die 16550A besteht die Erkennung des 8250-Treibers von Linux
(`autoconfig`): IER behält seine unteren vier Bits; FCR Bit 0 schaltet
den FIFO ein, sodass IIR `0xC1` (eine 16550A, kein Interrupt) statt
`0x01` liest, und Bit 5 bleibt gelöscht (keine 16750); im Loopback (MCR
Bit 4) spiegelt MSR DTR, RTS, OUT1 und OUT2 als DSR, CTS, RI und DCD,
und ein gesendetes Byte kommt über den FIFO zurück, sonst liest MSR
`0xB0` (CTS, DSR, DCD); das Scratch-Register behält, was geschrieben
wurde; der Teiler liegt hinter LCR Bit 7. LSR liest `0x60` (beide
Senderbits leer) und Bit 0, solange der Empfangs-FIFO ein Byte hält;
IIR nennt empfangene Daten (`0x04`) vor einem leeren Sender (`0x02`),
wenn IER sie freigibt. Ein gesendetes Byte geht in den Konsolenring,
beim Hello-Gast wie in M58 auch in sein Protokoll.

## Das Leben eines Gasts

`vm_start_linux(name, n, mib, uid, admin, out)` prüft VT-x, einen
zweiten Kern und `vmx_prepare`, nimmt einen Platz, prüft
`proc_mem_avail(admin)` gegen den Speicher plus seine EPT-Tabellen und
8 Seiten (`vm_linux_extra`), baut den Speicher, lädt die Dateien mit
den Rechten des Nutzers, schreibt die MP-Tabelle, setzt `kind` und
`tsc_hz`, setzt die serielle Schnittstelle zurück, legt VMCS und
Zustands-Frame an und startet den Eintrag namens `vm <name>`. Es läuft
auf dem ersten Kern, also wartet die startende Shell, während die
Dateien kopiert werden. `vm_pids` und `vm_uids` halten Pid und Nutzer
des letzten Gasts je Platz, sodass seine Konsole nach seinem Ende
lesbar bleibt, bis der Platz neu belegt wird.

## Die Shell

`vm` gibt `vmx: ready` oder `vmx: not available` aus und je Gast in
Gebrauch eine Zeile `guest <slot> pid <pid> <state> <kind> exits <n>
<KiB>K con <bytes>` mit der Art `hello` oder `linux` und jedem Byte,
das die Konsole erhielt, oder `no guests`.

| Befehl | Antwort |
| --- | --- |
| `vm hello` | wie in M58 |
| `vm start <name> [<MiB>]` | `started <pid> vm <name>`; 256 MiB ohne Angabe, 64 bis 1024 |
| `vm stop <id>` | `stopped <id>`; beendet den Gast wie `kill`, für seinen Nutzer oder einen Admin |
| `vm output <id> [<bytes>]` | die letzten Bytes der Konsole (4096 ohne Angabe, höchstens 65536), wie der Gast sie schrieb |

Fehler: die von `vm hello` (`vm: no vt-x with ept and unrestricted
guests`, `vm: no core for guests`, `vm: too many guests`, `vm: too many
processes`, `vm: not enough memory`) und `vm: no kernel at
/vm/<name>/kernel`, `vm: not a linux kernel`, `vm: kernel too big for
<MiB> MiB`, `vm: no such guest` (kein Gast mit dieser Id, oder er
endete vor `vm stop`), `vm: permission denied`; alles andere ist
`usage: vm [hello | start <name> [<MiB>] |
stop <id> | output <id> [<bytes>] | send <id> [<text>] | console
<id>]`.

## Das Gast-Image

`docker/guest/Dockerfile` ist ein schlankes Debian-trixie-Image mit
`linux-image-amd64`, `busybox-static`, `cpio` und `gzip`;
`/make-guest.sh [<dir>]` schreibt ohne Angabe nach `/out`:

- `kernel`: das `vmlinuz` des installierten Kernels (Debians 6.12, ein
  `bzImage` von 12 MiB, Protokoll 2.15, verschiebbar);
- `initrd`: ein gzip-cpio von etwa 1 MiB mit `/bin/busybox` und Links
  für `sh`, `mount`, `setsid`, `cttyhack`, `ls`, `cat` und ein paar
  mehr, und `/init`, das `proc`, `sysfs` und `devtmpfs` einhängt,
  `TamXOs guest ready` ausgibt und `setsid cttyhack sh` startet;
- `cmdline`: `console=ttyS0,115200 earlyprintk=serial,ttyS0,115200
  rdinit=/init nokaslr noapic panic=-1`.

`scripts/vm-linux-test.ps1` baut den Hilfscontainer auf dem Heimserver,
lässt ihn nach `/tmp/tamxos-guest` schreiben und kopiert die drei
Dateien über den Entwicklungsrechner mit `scp -O` nach `/vm/linux/`.

Ein Bootstrap von vor M59a kennt `fxsave` nicht und kann diesen Kernel
nicht bauen: mit `-Bootstrap` ausrollen, bis es ein neueres
`bootstrap-`-Release gibt.

## Tests

- `kernel/virt/tests/vmboot_test.tmxl`: ein von Hand gebauter Header mit
  Protokoll 2.15; die Ablehnungen (keine Signatur, kein Boot-Flag, ein
  altes Protokoll, ein kurzer Header, nichts nach dem Setup); der
  Kernel bei 1 MiB und die initrd oben, vom Header begrenzt, genau
  passend oder eine Seite zu groß; die Zero Page, die Speicherkarte,
  die GDT, die Kommandozeile, wie der Gast startet, Gastnamen und Pfade;
  die MP-Tabelle Byte für Byte mit beiden Prüfsummen.
- `kernel/virt/tests/vmcpuid_test.tmxl`: jede Blattregel gegen Antworten wie
  die des Lenovo (höchstes Blatt `0x16`) und die von `tamxos-next`
  (höchstes Blatt `0xD`).
- `kernel/virt/tests/vmmsr_test.tmxl`: die Reset-Werte, EFER mit LMA, die
  APIC-Basis, die gespeicherten und stillen MSRs, die x2APIC-Register,
  unbekannte MSRs gezählt und genannt.
- `kernel/virt/tests/vmdev_test.tmxl`: die Portkarte mit einem von Hand
  gegebenen TSC, CMOS, beide 8259, der 8254, wie die PIT-Kalibrierungen
  von Linux ihn nutzen (`pit_calibrate_tsc`, `quick_pit_calibrate`),
  Latches, Read-back, das Gate.
- `kernel/virt/tests/vmserial_test.tmxl`: die Erkennung des 8250-Treibers,
  der Teiler, der Konsolenring, der FIFO, Loopback und IIR.
- `kernel/virt/tests/vmx_test.tmxl`: CR0 und CR4 im Protected Mode,
  IA32_VMX_MISC Bit 5, die IA-32e-Steuerung aus EFER, Bytes und Bits der
  MSR-Bitmap und die zehn MSRs, die sie durchlässt, das frische
  `fxsave`-Abbild.
- `kernel/virt/tests/vmexit_test.tmxl`: RDMSR und WRMSR, jeder CR-Zugriff,
  WBINVD und INVD, die neuen Fehlerzeilen, die Ports über `vmdev.tmxl`.
- `kernel/tests/shell_test.tmxl`: `vm start`, `vm stop` und `vm output`
  ohne VT-x, ihre Größen und die Benutzungszeile.
- `seed/src/x86/tests.rs`, `seed/src/asm/tests.rs`,
  `kernel/tamxl/tests/x86_test.tmxl`: `fxsave` und `fxrstor` in beiden
  Assemblern mit denselben Bytes.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, verschachtelt): Der
  Hilfscontainer baut das Image, es erreicht `/vm/linux/`; `vm start
  linux` antwortet, `version` antwortet gleich danach; binnen 60 s
  enthält die Konsole `Linux version`, `found SMP MP-table`, `console
  [ttyS0] enabled` und `Run /init as init process`, und `ps` zeigt den
  Gast als `done 0` auf einem Kern jenseits des ersten; `vm output`
  geht nach dem Ende, ohne `Oops` und ohne Panik; ein zweiter Gast mit
  128 MiB wird mit `vm stop` beendet; danach kein Gast, keine Zeile
  `guests:` in `mem`, der freie Speicher bis auf 2 MiB zurück, die
  Kerne laufen mit unveränderten Neustarts, und das Boot-Protokoll
  nennt keinen angehaltenen Kern; `vm hello` endet weiter als `done 0`
  mit seiner Zeile.

## Bekannte Grenzen von M59a

Kein Interrupt erreicht den Gast, und ein `hlt` beendet ihn wie in M58,
also endet Linux nach `Run /init as init process` als `done 0`, sobald
es zum ersten Mal untätig wird; die Ausgabe des Nutzerraums stockt aus
demselben Grund nach dem FIFO der 16550. Kein I/O-APIC und keine
ACPI-Tabellen: Die Kommandozeile braucht `noapic`. Unbekannte MSRs
lesen 0 und verwerfen Schreibzugriffe statt eines #GP. Das Laden läuft
auf dem ersten Kern und hält die Shell für die Dauer des Kopierens an.
EPT-Seiten nur mit 4 KiB, bis 1 GiB je Gast. Kein `vm console` und
keine serielle Eingabe von der Wirtsseite. Eine virtuelle CPU je Gast,
höchstens 4 Gäste.

## Was M59b braucht

Interrupt-Injektion in den Gast mit dem Interrupt-Fenster; den
APIC-Timer und die TSC-Deadline aus `VmApic`, die 8259 mit LINT0 als
Weg für den 8254 und den Interrupt der seriellen Schnittstelle; `hlt`
als Warten auf den nächsten Interrupt statt als Ende; die serielle
Eingabe aus `vmserial_push` und `vm console` in einem Shell-Fenster;
ACPI-Tabellen (MADT, FADT), damit `noapic` entfallen kann; den Gast bis
zur Shell.
