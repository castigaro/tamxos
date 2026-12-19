# M89 – Prozesse und Kerne auf ARM (ab 1.10.0)

Die sechste Runde von [Roadmap 8](../roadmap8.md) bringt den portablen
Kernel auf ARM, danach Programme und weitere Kerne. Sie hat drei
Teilrunden:

- M89a bringt `main.tmxl` und die Shell des Kernels auf der seriellen
  Konsole (ADR 0135).
- M89b bringt Programme in EL1 auf SP_EL0 wie in Ring 0 auf x86, die
  Gates, den FP-Zustand, eine RAM-Platte auf einer Maschine ohne Platte,
  `append` und eine Anmeldung an der seriellen Konsole (ADR 0136).
- M89c bringt weitere Kerne über PSCI (ADR 0137).

## M89a – Der Kernel auf ARM und die serielle Konsole (1.10.0)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/a64/root.tmxl` | die Wurzel: `main.tmxl`, `kernel.tmxl` und `boot.tmxl`, wie die Wurzel für x86 |
| `kernel/arch/a64/kernel.tmxl` | den Lieferanten für den ganzen Kernel: die Schicht, den Wechsel, die Kerne und `kernel/virt/none.tmxl` |
| `kernel/arch/a64/arch.tmxl` | die Schicht aus M88 mit `ctx.tmxl`, `fpu.tmxl`, `rtc.tmxl` und `absent.tmxl` |
| `kernel/arch/a64/ctx.tmxl` | `ProcCtx`, die Namen `arch_ctx_*` und `arch_frame_*`, die Arten `ARCH_TRAP_*` |
| `kernel/arch/a64/fpu.tmxl` | `ARCH_FPU_BYTES` (528) und die FP-Namen, die vor M89b nichts ändern |
| `kernel/arch/a64/rtc.tmxl` | den PL031 hinter `arch_clock_read` |
| `kernel/arch/a64/absent.tmxl` | was der Maschine `virt` vor M90 fehlt (M90a, ADR 0138, behält nur, was aarch64 fehlt) |
| `kernel/arch/a64/switch.tmxl`, `cores.tmxl` | den Wechsel zu Prozessen und die Kerne, bis M89b und M89c |
| `kernel/arch/a64/boot.tmxl` | die Schritte des Starts, die `kmain` ruft, `arch_sleep`, die Selbsttests |
| `kernel/serterm.tmxl` | die Shell des Kernels an der seriellen Schnittstelle, wo diese die Konsole ist |
| `kernel/main.tmxl` | `arch_boot_start` mit dem übergebenen Wert, die Zeile der Firmware, `serterm_poll`, die Selbsttests ohne PCI |
| `seed/src/lang/sema.rs`, `kernel/tamxl/check.tmxl` | die Regel für Rümpfe von `asm proc`, die nichts nennen |

### Der Einstieg

Der Lader ruft den Einstieg des Kernels mit der Adresse des Device Tree
in x0, und der Boot-Stub gibt sie `kmain` als Argument (M88a). Auf x86
ist dieses Argument die BootInfo, die Stage 2 oder der UEFI-Lader
geschrieben hat. `kmain` beginnt deshalb mit `info =
arch_boot_start(handed)`:

| Ziel | `arch_boot_start(handed)` |
| --- | --- |
| x86 | setzt die GS-Basis und gibt `handed` zurück |
| aarch64 | Kernwort 0, die Vektoren, `fdt_open` an der übergebenen Adresse, der PL011 aus `stdout-path` als Konsole, dann `fdt_boot_info` in eine statische BootInfo, die es zurückgibt |
| Platzhalter | gibt `handed` zurück |

Ohne Baum, oder mit einem Baum ohne Speicher, gibt der Schritt auf
aarch64 `handed` zurück, und `kmain` hält an seiner Magic an.

### Die Schritte des Starts auf aarch64

| Schritt | Tut |
| --- | --- |
| `arch_boot_tables` | schreibt den Baum, den UART, die Vektoren (auf einer 2-KiB-Grenze) und jeden Speichereintrag |
| `arch_boot_firmware` | schreibt `model` der Platine, `compatible` des ersten Kerns und MIDR; nimmt den Weg von PSCI aus dem Knoten `psci` und den PL031 aus dem Knoten, der mit `arm,pl031` verträglich ist |
| `arch_boot_runtime` | nichts |
| `arch_boot_interrupts` | den GIC, den Timer, den Empfangsinterrupt des UART, `serterm_listen(a64_uart_read)`, dann Interrupts an |
| `arch_boot_procs`, `arch_boot_pci`, `arch_boot_cores` | nichts vor M89b, M90 und M89c |
| `arch_selftest` | `vectors` (ein `brk`), `nx`, `gic`, `timer` und `serror` (1.25.1) |

`arch_sleep` ist `wfi`, gefolgt von `msr daifclr, #3`. Die Hauptschleife
sperrt Interrupts, bevor sie nach Arbeit sieht, und `wfi` wacht bei
einem anstehenden Interrupt auch dann auf, wenn Interrupts gesperrt
sind. Das Entsperren nimmt ihn danach, also geht zwischen der Prüfung
und dem Warten kein Interrupt verloren.

Der Start in QEMU mit 2 GiB in EL2:

```
kernel: entered kmain
kernel: firmware device tree
kernel: device tree of 1048576 bytes at 0x0000000048000000
kernel: uart pl011 at 0x0000000009000000 size 0x0000000000001000
kernel: vectors at 0x... size 0x0000000000000800
kernel: memory at 0x0000000040000000 size 0x0000000080000000
kernel: reserved at 0x0000000048000000 size 0x0000000000100000
kernel: pmm has ... of 524032 frames free
kernel: machine linux,dummy-virt, cpu arm,cortex-a72, midr 0x00000000410fd083
kernel: psci through smc
kernel: clock pl031 at 0x0000000009010000 size 0x0000000000001000
kernel: data not executable, code read-only
kernel: paging uses kernel-owned tables
kernel: gic v2 distributor at 0x0000000008000000 size 0x0000000000010000
kernel: gic has 288 interrupts
kernel: timer at 62500 kHz, ticks at 100 Hz on irq 27
kernel: uart receives on irq 33
kernel: the serial port is the console
kernel: interrupts enabled
...
kernel: no disk, the console opens a session without a password and nothing is kept
...
SELFTEST OK (13 checks, 7 skipped)
TamXOs 1.10.0 booted
TamXOs shell. Type help.
No disk was found, so nothing is kept: disks, usb, pci and bootlog show why.
tamxos:/# 
```

- `smp` wird bis M89c übersprungen („not started“).
- `pci`, `nic`, `disk` und `fs` werden übersprungen („no pci“):
  `selftest_run` überspringt sie auf einer Maschine ohne PCI-Gerät. x86
  hat immer PCI.
- `link` und `icmp` werden ohne DHCP übersprungen, wie auf x86.

### Die aarch64-Schicht für den ganzen Kernel

| Namen | Auf aarch64 |
| --- | --- |
| `arch_ctx_call`, `_call_arg` | ein Kontext, der pc mit `back` in x30 und dem Stack auf 16 Bytes ausgerichtet ruft; ein Argument liegt in den 16 Bytes am Stackzeiger, wo eine gerufene TamXL-Prozedur ihren einzigen Parameter findet |
| `arch_ctx_gate_arg(c, k)` | Argument k der vier eines `sys.call`, je 16 Bytes, das letzte am Stackzeiger |
| `arch_ctx_return(c, v)` | x0 = v, der PC aus x30; der Rufer räumt seine Argumente selbst ab |
| `arch_frame_pc`, `_error`, `_fault_addr` | ELR; ESR bei einer synchronen Ausnahme; FAR bei einem Instruction oder Data Abort |
| `arch_frame_vector` | die Klasse einer synchronen Ausnahme, 0x100 plus die Nummer des Eintrags bei jeder anderen |
| `arch_frame_missing` | ein Abort mit einem Translation Fault |
| `arch_frame_resume(f, sp, pc)` | ELR, der Stackzeiger und SPSR für EL1 auf SP_EL1 mit entsperrten Interrupts |
| `arch_clock_read` | das Datenregister des PL031, 0 ohne die Uhr |
| `arch_io_*`, `arch_pci_cfg_*` | fehlen: Lesen gibt lauter Einsen, Schreiben geht verloren |
| `arch_msi_*`, `arch_irq_line_on`, `arch_input_*`, `arch_kbd_*`, `arch_mouse_*`, `arch_boot_entry_*`, `arch_host_*`, `arch_entropy*` | fehlen |
| `arch_enter` | beendet den Prozess sofort als Fehler (`proc_why`), bis M89b |
| `arch_gate_*`, `arch_run_call` | 0, bis M89b |
| `arch_core_*`, `arch_fault_now` | kein Kern außer dem ersten, bis M89c |

### asm-Prozeduren, die nichts nennen

Code auf den anderen Kernen (`core`), Worker und Domänen dürfen keine
`asm proc` rufen (ADR 0052, ADR 0066, ADR 0069), denn asm kann jede
Statik berühren. x86 erreicht, was dieser Code braucht, über
`cpu`-Intrinsics, aarch64 aber braucht Systembefehle: `tlbi` für
`arch_tlb_flush`, CNTVCT für `arch_us`, TPIDR_EL1 für `arch_core_word`.

Beide Checker zerlegen einen asm-Rumpf jetzt in Wörter, wie sie es schon
tun, um eingefrorene Statiken zu finden. Ein Rumpf, in dem kein Wort
eine Statik oder eine Prozedur des Programms nennt, erreicht keinen
Zustand des Programms. Er ist also wie ein Intrinsic core-sicher,
worker-sicher und aus jeder Domäne rufbar. Ein Rumpf, der eine nennt,
behält den Grund „it is an asm procedure“. Die Regel ändert keinen Code.
Der laufende Kernel baut den neuen x86-Kernel unverändert, also ist kein
Bootstrap nötig.

Die Statiken, die solche Aufrufe erreichen, wurden für die Kerne
sichtbar (`a64_cnt_freq in core`) oder geteilt (`a64_ticks`,
`a64_tick_hz`, `pl031_base`).

### Die serielle Konsole

`kernel/serterm.tmxl` ist portabel. Eine Maschine, deren Konsole die
serielle Schnittstelle ist, ruft beim Start `serterm_listen(read)`, und
`read` nimmt ein empfangenes Byte.

| Zustand | `serterm_poll` |
| --- | --- |
| aus | tut nichts; x86 verlässt ihn nie |
| lauschend | öffnet eine Sitzung: als tam mit dem Banner und dem Prompt, oder, solange tam ein Passwort hat, die Absage |
| offen | gibt jedes empfangene Byte an die Shell, treibt ihren Auftrag voran, öffnet nach `exit` oder `logout` eine frische Sitzung |
| abgesagt | verwirft, was ankommt |

- Die Shell läuft gepumpt, wie über SSH. Ihre Ausgabe geht direkt an
  `arch_serial_out`, am Boot-Log vorbei.
- Die Absage lautet `serial: tam has a password, so the serial console
  opens no session; log in over SSH`. Ohne Platte kann nur
  TAMXOS_PASSWORD über fw_cfg tam ein Passwort geben, und fw_cfg kommt
  mit M90, zusammen mit einer Anmeldung an der seriellen Konsole.
- `shell_end_line` schreibt das Ende der Zeile, bevor es den Befehl
  ausführt. Eine Zeile, die der Befehl protokolliert, etwa `kernel:
  power off requested by tam`, beginnt also auf einer eigenen Zeile.

### Grenzen

- `start` beendet das Programm sofort als Fehler. Der Compiler erzeugt
  für Programme noch x86-Code (M89b).
- Ein Kern, keine Platte, kein Netz, kein Bildschirm und keine Schlüssel
  (M89c, M90).
- Der ARM-Kernel ist 3,7 MB groß, mit 95 MiB Statiken dahinter. Seine
  Paare aus `adrp` und `add` brauchen mehr als 65536 Fixups, also fasst
  die Tabelle `g_fix` von `kernel/tamxl/gen.tmxl` 131072; auf TamXOs
  antwortete der Build von `tamxos-arm.toml` vorher `too many fixups`.

### Tests

- `serterm_test` (`kernel/tests/`, auf beiden Zielen):
  - Fall 1: vor `serterm_listen` geschieht nichts;
  - Fälle 2 und 3: der erste Aufruf öffnet eine Sitzung als tam;
  - Fälle 4 und 5: eine Zeile, und CR LF führt einmal aus;
  - Fall 6: `exit` öffnet eine frische Sitzung;
  - Fälle 7 und 8: solange tam ein Passwort hat, öffnet sich keine
    Sitzung, und was ankommt, wird verworfen.
  Ohne die frische Sitzung nach `exit` scheitert er mit 6.
- Die asm-Regel:
  - im Seed: `core_asm_procedures_and_the_restricted_mode`,
    `any_procedures_carry_what_they_reach`,
    `workers_reach_only_shared_and_guarded_statics`;
  - in `check_test`: 4415, 4419, 4833, 4839, 4914 und 4950.
  Behandelt man jeden asm-Rumpf so, als nenne er etwas, scheitern die
  drei Seed-Tests, und `check_test` scheitert mit 4419.
- `arm-boot-test` in allen drei Starts:
  - er prüft jede Startzeile oben, die Vektoren auf einer 2-KiB-Grenze,
    die 13 Selbsttests, die bestehen, und die 7, die übersprungen werden;
  - er führt `version`, `machine` (`firmware: device tree`, ein Kern),
    `mem` und `whoami` aus.
  Der erste Start führt außerdem `help` aus, zweimal `uptime`, `ticks`,
  `date` gegen das UTC-Datum des Hosts, `echo`, einen unbekannten Befehl,
  Entf, Pfeil hoch, `ls`, `exit` und `reboot`. Jeder Start endet mit
  `poweroff`. Ohne `serterm_listen` kommt kein Prompt, und der Test
  scheitert.

## M89b – Programme auf ARM (1.10.1)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/a64/switch.tmxl` | `arch_enter`, die Gates, die Rückwege, `arch_yield`, `arch_away`, `arch_run_call` und die Fallen des Laufbereichs |
| `kernel/arch/a64/vectors.tmxl` | SP_EL0 im Rahmen der ersten vier Einträge, die Rückkehr nach EL1t, `a64_recover` und `a64_watchdog` |
| `kernel/arch/a64/fpu.tmxl` | FPEN, das Laden und Sichern von q0 bis q31, FPCR und FPSR |
| `kernel/arch/a64/mmu.tmxl` | `a64_upper_half`, TTBR1 in `arch_mmu_load`, `arch_code_sync` |
| `kernel/arch/a64/timer.tmxl` | zehn Schritte je Takt, verspätete Schritte mitgezählt |
| `kernel/arch/a64/uart.tmxl` | der Interrupt, gelöscht bevor das FIFO geleert wird |
| `kernel/arch/a64/boot.tmxl` | `a64_upper_half` in `arch_boot_tables`, die Hooks und `run_target` in `arch_boot_procs` |
| `kernel/ramdisk.tmxl`, `kernel/main.tmxl` | die RAM-Platte einer Maschine ohne Platte |
| `kernel/shell.tmxl` | `append` |
| `kernel/serterm.tmxl` | die Anmeldung |
| `kernel/tamxl/run.tmxl` | `run_target`, `arch_code_sync` nach dem Laden |
| `kernel/proc.tmxl`, `kernel/smp.tmxl` | das Auffüllen von `Process` und `Core` |

### Programme in EL1 auf SP_EL0

x86 lässt Programme in Ring 0 laufen (ADR 0049, ADR 0064), und aarch64
ebenso, in EL1 auf SP_EL0:

| Modus | Stack | Läuft |
| --- | --- | --- |
| EL1h | SP_EL1 | der Kernel, die Ausnahmebehandlung |
| EL1t | SP_EL0 | ein Prozess, die Dienste, die er über die Gates ruft, ein `run`-Programm |

Eine Ausnahme, während ein Programm läuft, kommt durch die Einträge 0 bis
3 der Vektoren und baut ihren Rahmen auf SP_EL1, dem Stack des Kernels,
unterhalb dessen, was `arch_enter` gesichert hat.

| Rahmen aus | `sp` im Rahmen | Rückkehr |
| --- | --- | --- |
| Einträge 0 bis 3 (EL1t) | SP_EL0 | nach EL1t: SP_EL0 aus `sp`, der Rahmen abgeräumt |
| Einträge 4 bis 7 (EL1h) | der Stack über dem Rahmen | nach EL1h: der Stackzeiger aus `sp` |

`arch_frame_resume` setzt SPSR auf EL1h, also kehrt der Rahmen eines
verdrängten oder fehlerhaften Programms im Kernel bei
`proc_ctx.recover_rip` auf `proc_ctx.kernel_rsp` zurück.

### Der Wechsel

`ProcCtx` hält x0 bis x30 bei 0 bis 240, SP_EL0 bei 248, den PC bei 256
und das SPSR bei 264. Ein frischer Kontext hat SPSR 4 (EL1t, Interrupts
entsperrt), x30 = `arch_gate_return()` und seinen Stack auf 16 Bytes
ausgerichtet. Ein Argument liegt in den 16 Bytes am Stackzeiger.

`arch_enter(c)`:
1. Sichert x29 und x30 auf dem Kernel-Stack und merkt sich den Stack und
   `.back` in `proc_ctx`.
2. Sperrt Interrupts, damit nichts ELR und SPSR überschreibt.
3. Lädt SP_EL0, ELR und SPSR, dann x2 bis x30, dann x0 und x1.
4. `eret`.

Jeder Rückweg endet gleich: `msr spsel, #1`, der Kernel-Stack aus
`proc_ctx`, ein Sprung nach `.back`.

| Weg | Behält | `proc_why` |
| --- | --- | --- |
| Return-Gate | x0 in `proc_ret` | 1 |
| Trap-Gate (`sys_trap`) | die Adresse aus x0 in `proc_ret`, x30 in `proc_trap_rip` | 3 |
| Index-Gate (`sys_index`) | die vier geschobenen Wörter, zusammengerückt zu einem `IndexFault` am Stackzeiger, dessen Adresse nach `proc_ret` geht | 9 |
| `arch_leave(why)` | — | why |
| `arch_yield` | x29, den Stack und x30 als PC im aktuellen Kontext | 4 |
| `arch_away` | x29 und Rücksprungadresse des Programms aus dem Rahmen von `proc_service`, den Stack darüber, das Call-Gate als PC | 10 |

Das Call- und das Write-Gate springen über ihre statischen Einträge nach
`proc_service` und `proc_write`, mit den Argumenten des Programms auf
seinem Stack und seiner Rücksprungadresse in x30. Ein asm-Rumpf erreicht
eine Statik über ein `dq`-Wort neben seinem Code und `ldr` dieses Worts,
denn der aarch64-Dialekt hat für `add` keinen Low-12-Operanden.

`arch_run_call(entry)` merkt sich x29, x30 und den Kernel-Stack in
`run_ctx`, legt `run_ctx.stack_top` nach SP_EL0, wechselt mit `msr
spsel, #0`, ruft den Einstieg und wechselt zurück. `run_trap` und
`run_index_trap` halten den Ausgang fest und springen zum Pfad der
Erholung.

### Fehler, Zeitscheiben und Gleitkomma

- `a64_exception` nimmt eine synchrone Ausnahme in EL1 in dieser
  Reihenfolge: die erwarteten Fallen der Selbsttests, dann
  `a64_recover`, das der Start auf `proc_recover` zeigt. Ein Fehler im
  eigenen Code eines Programms beendet es, und eine fehlende Seite seines
  Fensters wird gefüllt.
- Ein IRQ in EL1 geht an den GIC. War es der Timer, bekommt
  `a64_watchdog` (`proc_watchdog`) den Rahmen auch.
- Der Kernel hält SErrors maskiert, ein Programm läuft mit ihnen
  unmaskiert. Ein Busfehler, den der Zugriff eines Treibers anstehen
  ließ, wird genommen, wenn der Kern das nächste Mal in ein Programm
  springt, und hält den Kernel dort an, fern von seiner Ursache. Der
  Selbsttest `serror` gibt sie auf dem ersten Kern nach einer Barriere
  kurz frei: Ein anstehender wird gezählt, sein Syndrom geschrieben
  (`kernel: a bus error was pending, esr …`), und die Prüfung schlägt
  fehl (1.25.1).
- Der Timer schreitet mit 1 kHz, und jeder zehnte Schritt ist ein Takt
  von `arch_ticks`. Eine Zeitscheibe endet also nach ihrem zweiten
  Schritt von 1 ms, wie auf x86. Ein Schritt, der verspätet kommt, zählt
  jede Frist, die verstrichen ist.
- `a64_fpu_enable` setzt beim Start CPACR_EL1.FPEN. Ein Bereich von 528
  Bytes hält q0 bis q31, dann FPCR und FPSR, und `arch_fpu_reset` löscht
  FPCR und FPSR.

### Die obere Hälfte und der Code

- Die Fenster liegen ab `0xFFFF800000000000`, was aarch64 über TTBR1
  übersetzt. `a64_upper_half` lädt TTBR1 mit der Wurzel von TTBR0 und
  setzt in TCR T1SZ, IRGN1, ORGN1 und SH1 aus den Feldern von TTBR0, TG1
  auf 4 KiB und EPD1 auf 0.
- Die Tabellen des Kernels indizieren die Bits 47:39 wie x86, also hält
  Eintrag 256 der einen Wurzel die Fenster für beide Hälften.
  `arch_mmu_load` lädt beide TTBRs.
- `run_load_into` prüft und erzeugt für `run_target`, das
  `arch_boot_procs` auf aarch64 setzt, und ruft nach dem Laden
  `arch_code_sync(base, blob)`. Auf aarch64 ist das `dc cvau` und `ic
  ivau` über den Code in den Zeilengrößen von CTR_EL0, mit den
  Barrieren.

### Die RAM-Platte

`kernel_ram_disk` läuft, wo der Start keine Wurzelplatte findet, auf
jeder Maschine:
- Ein Achtel des nutzbaren Speichers, höchstens 256 MiB, in Blöcken zu
  4 KiB. Die Tabelle der Blöcke kommt aus `smp_room`.
- Ein Block nimmt beim ersten Schreiben einen Frame (Eigentümer
  `PMM_OWN_PROGRAM`, oberhalb der Reserve der Admins), genullt. Ein noch
  nicht geschriebener Block liest sich als Nullen.
- `ramdisk_use` zeigt `blk_read` und `blk_write` auf die Platte, dann
  formatiert `fs_format` sie, und der Start sagt `kernel: files on a RAM
  disk of N MiB, gone at power off`.
- Konsole und Shell sagen weiter, dass keine Platte gefunden wurde und
  nichts bleibt. `users_init` schreibt `/etc/users` auf die RAM-Platte.

### append und die Anmeldung

- `append <name> <text>` hängt den Text und ein Zeilenende an.
  `shell_parse` lässt die doppelten Anführungszeichen einer
  `append`-Zeile stehen, also kommt Quelltext an wie getippt. Führende
  Leerzeichen des Texts fallen weg, was TamXL nicht stört.
- Die serielle Konsole öffnet die Sitzung von tam, solange tam kein
  Passwort hat. Sonst fragt sie:
  - nach `login: `, dessen Bytes zurückkommen;
  - dann nach `password: ` ohne Echo;
  - dann prüft sie beides mit `users_find` und `users_check_password` in
    `fs`, aus Kopien auf dem Stack.
  Ein falsches Paar gibt `login incorrect` und wieder die Anmeldung.
  Entf löscht, Strg+C fängt neu an. Nach `exit` oder `logout` kommt die
  Anmeldung wieder.

### Tests

- `ramdisk_test` (portabel):
  - Fall 1: zuerst Nullen;
  - Fälle 2 und 3: ein Sektor neben Nullen, ein Frame je Block;
  - Fall 4: das Ende der Platte;
  - Fall 5: kein Frame;
  - Fälle 6 und 7: TamFS darauf.
  Ohne das Nullen eines frischen Frames scheitert er mit 2.
- `align_test` (portabel): `Process`, `Core`, `RunQueue`, `WinUse` und
  `WinHeap` sind Vielfache von 8 Bytes. Vor dem Auffüllen waren es
  `Process` und `Core` nicht.
- `serterm_test` 7 bis 10: die Anmeldung mit einem falschen und dem
  richtigen Passwort, ein unbekannter Name, Entf, Strg+C. Mit Echo des
  Passworts scheitert er mit 8.
- `shell_test` 23: `append` mit Anführungszeichen, einem neuen
  Verzeichnis und seiner Gebrauchszeile.
- `arm-boot-test`:
  - jeder Start prüft die Zeile der RAM-Platte;
  - der erste Start schreibt `hello`, `floats` und `par` aus `programs/`
    und vier kleine Programme über die Konsole;
  - danach prüft er `start`, `log`, `run`, `floats 4` (0 wrong),
    `par count 4 1000`, eine Division durch null (`fault`), eine
    gescheiterte Indexprüfung (`index`, ihre Log-Zeile), einen Zeiger
    1 TiB daneben (`bounds`), `run` einer Endlosschleife (`timeout after
    10 s`) und `par spin 1`, während `uptime` antwortet, dann `kill`.
  Ohne das Sichern und Laden des FP-Zustands meldet `floats` falsche
  Summen, und der Test scheitert.

## M89c – Weitere Kerne auf ARM (1.10.2)

### Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/a64/cores.tmxl` | `a64_smp_init`, `A64CoreBoot`, `a64_core_entry`, `a64_core_start`, `a64_core_exception`, die Namen `arch_core_*`, die Probe |
| `kernel/arch/a64/switch.tmxl` | die Postfach-Pfade der Gates |
| `kernel/arch/a64/vectors.tmxl` | `a64_core_exception`, wenn das Kernwort nicht 0 ist |
| `kernel/arch/a64/timer.tmxl` | `a64_cntv_stop` |
| `kernel/arch/a64/mmu.tmxl` | TLB-Pflege für den inneren Teilbereich (inner shareable) |
| `kernel/arch/a64/psci.tmxl` | der Weg zu PSCI `in core` |
| `kernel/arch/a64/boot.tmxl` | `arch_boot_cores` |

### Der Start

`a64_smp_init(dist, cpu, timer)` läuft aus `arch_boot_cores` nach der
Konsole und dem Netz:

1. Die Kerne: jedes Kind von `/cpus` mit `device_type = "cpu"`, dessen
   `reg` sich von der MPIDR des ersten Kerns unterscheidet (Affinitäten
   0 bis 2), höchstens 64.
2. Ohne PSCI, GIC oder weiteren Kern: `smp: 1 cpu (no psci)`, `(no gic)`
   oder `(one in the device tree)`.
3. Die Postfächer aus `smp_room`, ein Stack von 64 KiB je Kern, SGI 1
   an `a64_answer` gehängt und auf dem ersten Kern eingeschaltet.
4. `a64_sysregs` schreibt SCTLR, MAIR, TCR, TTBR0, VBAR und CPACR des
   ersten Kerns in `A64CoreBoot`.
5. Je Kern: die Spitze seines Stacks und sein Postfach in den Block,
   `a64_clean_poc` über den Block, CPU_ON mit der MPIDR, dem Einstieg
   und dem Index des Kerns.
6. Bis zu 25 Takte Warten, bis jeder Kern im Leerlauf ist; `smp: N
   cpus, started in M ms`.

| Versatz in `A64CoreBoot` | Feld |
| --- | --- |
| 0 | SCTLR_EL1 |
| 8 | MAIR_EL1 |
| 16 | TCR_EL1 |
| 24 | TTBR0_EL1, das auch TTBR1_EL1 übernimmt |
| 32 | VBAR_EL1 |
| 40 | CPACR_EL1 |
| 48 | die Spitzen der Stacks, 64 Wörter |
| 560 | die Postfächer, 64 Wörter |

`a64_core_entry` läuft mit ausgeschalteter MMU. In EL2 tut es, was der
Lader tut: HCR_EL2.RW, CNTHCTL_EL2 = 3, CNTVOFF_EL2 = 0, CPTR_EL2,
HSTR_EL2, dann `eret` nach EL1h mit jeder Ausnahme gesperrt. In EL1 lädt
es die Register des Blocks, leert den TLB und schaltet mit SCTLR die MMU
ein. Dann nimmt es seinen Stack und legt sein Postfach nach TPIDR_EL1,
bevor es `a64_core_start(index)` ruft.

`a64_core_start` setzt die Prioritäten der SGIs und PPIs in der eigenen
Bank des Kerns im Distributor. Es schaltet dort SGI 2 und den PPI des
Timers ein und die CPU-Schnittstelle mit PMR 0xF0. Es merkt sich das Bit
des Kerns aus ITARGETSR0 als `apic_id` des Postfachs, hält den Timer an
und ruft `core_begin`.

### Interrupts und Ausnahmen eines Kerns

| Interrupt oder Ausnahme | `a64_core_exception` | `arch_core_trap_kind` |
| --- | --- | --- |
| der PPI des Timers | IAR gemerkt, der Timer angehalten | `ARCH_TRAP_TICK` |
| SGI 2 | IAR gemerkt | `ARCH_TRAP_WAKE` |
| 1020 und mehr | IAR gemerkt | `ARCH_TRAP_SPURIOUS` |
| jeder andere Interrupt | sofort beendet | — |
| eine synchrone Ausnahme | — | `ARCH_TRAP_FAULT` |

Alles, was nicht sofort beendet wird, geht an `core_trap` aus
`smp.tmxl`. `arch_core_eoi` schreibt das gemerkte IAR nach GICC_EOIR.

### SGIs, Timer, Anhalten

| Name | Auf aarch64 |
| --- | --- |
| `arch_core_answer` | SGI 1 an das Schnittstellen-Bit des ersten Kerns, dessen Handler `irq_wake` ruft |
| `arch_core_wake(id)` | SGI 2 an die Schnittstellen-Bits id |
| `arch_core_timer(steps)` | der virtuelle Timer des Kerns auf jetzt plus steps ms |
| `arch_core_timer_stop` | CNTV_CTL_EL0 = 0 |
| `arch_core_sleep` | `wfi`, dann `msr daifclr, #3` |
| `arch_core_halt` | CPU_OFF von PSCI; ohne PSCI `wfi` für immer |
| `arch_core_restart(k)` | wieder CPU_ON, bis zu 25 Takte Warten |
| `arch_fault_now` | ein Laden von Adresse 0 |
| `arch_core_probe` | eine asm-Routine, die den Index des Postfachs plus 0x5A00 zurückgibt |

### Das Postfach

`Core` hält seine ersten Felder in einer Reihenfolge, die der asm nutzt:

| Versatz | Feld |
| --- | --- |
| 0 | `kernel_rsp`, der Stack des Kerns bei `arch_core_enter` |
| 8 | `recover_rip`, sein Rückweg |
| 16 | `ctx`, ein `ProcCtx` von 272 Bytes |
| 288 | `why` |
| 296 | `ret` |
| 304 | `trap_rip` |
| 312 | `index` |

Auf einem Kern hält TPIDR_EL1 die Adresse des Postfachs, auf dem ersten
Kern ist es 0, was die Gates prüfen:

| Gate auf einem Kern | Behält | `why` |
| --- | --- | --- |
| Call, Write | x29, x30 und SP_EL0 in `ctx`, den Anfang des Gates als PC, EL1t | 8 |
| Trap | x0 in `ret`, x30 in `trap_rip` | 3 |
| Index | die vier zusammengerückten Wörter, ihre Adresse in `ret` | 9 |
| Return | x0 in `ret` | 1 |

Jedes kehrt dann mit `msr spsel, #1` zum Stack und zum Rückweg in den
ersten beiden Feldern des Postfachs zurück.

### Tests

`arm-boot-test` startet in EL2 mit 2 GiB und 4 Kernen, in EL1 mit 1 GiB
und 2 Kernen und in EL2 mit 4 GiB und 1 Kern:
- Jeder Start prüft `smp: N cpus` und `selftest: smp ok`, oder `smp: 1
  cpu (one in the device tree)` und den übersprungenen Selbsttest, und
  die SELFTEST-Zeile mit 14 oder 13 Prüfungen.
- Der erste Start führt aus:
  - `cores` mit cpu1 bis cpu3 im Leerlauf;
  - hello auf einem Kern (`ps` nennt cpu1 bis cpu3);
  - `floats 8` mit 0 wrong, `par count 8 10000` und `par sum 1000000`
    über vier Kerne;
  - `par spin` auf jedem Kern mit 200 % und mehr, während `uptime`
    antwortet;
  - `cores fault 2`: `smp: cpu 2 stopped after vector 37 ...`, dann
    `started again, restart 1`.

Ohne den Schritt von EL2 nach EL1 in `a64_core_entry` nehmen die Kerne
in EL2 nie einen Interrupt, und der Start in EL2 scheitert.
