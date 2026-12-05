*Deutsche Fassung von [docs/kernel/m37-design.md](../../kernel/m37-design.md); das englische Original ist maßgeblich.*

# M37 – Mehrere Kerne

ADR 0052 legt die Form fest; diese Seite enthält den Plan und die
Einzelheiten. Version 0.14.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/arch/x86/acpi.tmxl` | die APIC-Ids der eingeschalteten lokalen APICs der MADT in `acpi_cpu_ids` |
| `kernel/smp.tmxl` (die x86-Teile seit M85c in `kernel/arch/x86/cores.tmxl`) | das Trampolin, der Start der Kerne, die IDT der Kerne, die `Core`-Postfächer, `core_start`, `core_loop` und `core_trap` (`in core`), die IPIs |
| `kernel/proc.tmxl` | die Tore, `proc_cores`, das Prozesse an Kerne gibt und zurücknimmt, `kill` eines Prozesses auf einem Kern, `selftest: smp` |
| `kernel/shell.tmxl` | `start -t`, der Kern in `ps`, die Last jedes Kerns in `top` |
| `kernel/main.tmxl` | `smp_note_page` nach `pmm_init`, `smp_init` vor dem Selbsttest |
| `seed/src/lang/` | der Kontext `core`, Statics `in core`, Kernsicherheit |
| `kernel/tamxl/` | dasselbe im selbstgehosteten Parser und Checker |
| `kernel/tamxl/gen.tmxl` | 8192 Prozeduren statt 4096: Der Kernel überschritt mit dieser Runde 4096 |
| `docker/run-qemu.sh`, `docker/compose.yml`, `docker/instance-next.env` | `TAMXOS_SMP` |
| `kernel/tests/proc_test.tmxl` | Abschnitt 43: das Postfach-Protokoll mit einem Kern, den der Test spielt |
| `scripts/smp-test.ps1` | die Kerne auf `tamxos-next` |

## Einen Kern starten

Das Trampolin `smp_trampoline` ist ein `asm proc`. Seine ersten beiden
Befehle (64 Bit) liefern die Adresse seines Labels `.start`; die Bytes ab
dort werden nach `0x8000` kopiert. Labels in einem `asm proc` sind Offsets
vom Anfang der Prozedur, deshalb verwendet der Code für seine beiden
Fernsprünge `label - .start` plus die feste Basis `0x8000`:

1. `bits 16` bei `0x0800:0000`: `cli`, `ds = cs`, `lgdt` einer kleinen GDT
   in der Seite (Null, 64-Bit-Code `0x08`, Daten `0x10`, 32-Bit-Code
   `0x18`, 32-Bit-Daten `0x20`), `CR0.PE`, `jmp dword 0x18:…`.
2. `bits 32`: Datensegmente `0x20`, `CR4`, `CR3` und `EFER` (LME und NXE)
   aus dem Parameterblock bei `0x8F00`, dann `CR0` mit Paging, `jmp
   0x08:…`.
3. `bits 64`: Datensegmente `0x10`, `lgdt` des Kernel-`gdtr` (dieselben
   Selektoren), `lidt` der IDT der Kerne, `rsp` und der Index des Kerns aus
   dem Block und ein Sprung nach `core_entry`, dessen Adresse der Block
   enthält.

Der Block (`SmpBoot` bei `0x8F00`): `cr3`, `cr4` (PSE, PAE, PGE, OSFXSR
und OSXMMEXCPT des ersten Kerns; PCIDE ließe sich vor dem Long Mode nicht
setzen), `efer`, `cr0`, die Adresse des Kernel-`gdtr`, die Adresse des
`idtr` der Kerne, das Stack-Ende, der Einsprung, der Index und `alive`,
das der Kern setzt. Der erste Kern schreibt die kleine GDT und ihren
Zeiger bei `0x8F70`. Die Seite wird mit `paging_allow_exec` ausführbar;
`pmm` gibt das erste MiB nie heraus, und `smp_note_page` prüft, solange die
BootInfo noch existiert, dass die Speicherkarte die Seite nutzbar nennt.

`core_entry` (`asm proc ... in core`) ruft `core_start(index)`, das
`IA32_GS_BASE` auf den `Core`-Record des Kerns setzt – Code auf einem Kern
findet sein Postfach über `rdmsr 0xC0000101`; auf dem ersten Kern ist die
`GS`-Basis 0, weil `gdt_reload_segments` `gs` mit einem Selektor der Basis
0 geladen hat –, die IDT der Kerne lädt, den lokalen APIC einschaltet
(Spurious-Vektor 255, LINT0 und Fehler maskiert), den Timer periodisch mit
dem kalibrierten `timer_counts` des ersten Kerns startet, `alive` setzt,
Interrupts einschaltet und in `core_loop` geht: mit `hlt` warten, bis `go
!= done`, den Prozess mit `core_enter` (seit M85c `arch_core_enter` in `kernel/arch/x86/cores.tmxl`) ausführen, `done` hochzählen, Vektor
51 an den ersten Kern senden.

Der erste Kern startet die Kerne einzeln: der Block, INIT (ICR `0x4500`),
2 Ticks, SIPI mit Vektor `0x08` (ICR `0x4608`), 1 Tick, ein zweiter SIPI,
falls `alive` fehlt, dann bis zu 20 Ticks für `alive`. Jeder Kern hat einen
Stack von 64 KiB aus `pmm_alloc_contiguous`. Ohne lokalen APIC, mit einem
Eintrag in der MADT, Seitentabellen über 4 GiB, einer nicht nutzbaren Seite
oder ohne kalibrierten APIC-Timer sagt das Boot-Log `smp: 1 cpu (<warum>)`,
und der Scheduler von M34 bleibt allein.

## Das Postfach

`record Core` in `kernel/smp.tmxl` beginnt mit `kernel_rsp`,
`recover_rip`, `ctx` (dem `ProcCtx` des Prozesses), `why`, `ret`,
`trap_rip` und `index`, deren Offsets die Asm-Prozeduren verwenden; dann
die APIC-Id und der Zustand des Kerns (`CORE_OFF`, `CORE_IDLE`,
`CORE_DEAD`), `go` (vom ersten Kern hochgezählt) und `done` (vom Kern
hochgezählt), `running`, die Region `base` und `cap` des Prozesses,
`slice`, die `ticks` dieses Laufs, `busy` seit dem Start, `stop`, die
Fault-Felder, `held` (der Prozess im Postfach; `proc` ist ein
Schlüsselwort) und die Last der letzten Sekunde. `static core_slots :
[Core; 8] in core`.

`proc_poll` ruft `proc_cores`, bevor es einen Prozess für den ersten Kern
wählt:

1. Für jeden Kern mit einem Prozess und `done == go`: `ctx` zurückkopieren,
   `ticks` addieren und mit `proc_after` auf `why` reagieren;
   `CORE_WHY_SERVICE` macht den Prozess bereit, und weil sein `rip` das Tor
   ist, bleibt er beim ersten Kern. Ein angefordertes Beenden beendet ihn
   jetzt.
2. Für jeden freien Kern: Der nächste bereite Prozess, dessen `ctx.rip` in
   seiner Region liegt, geht dorthin (`proc_pick_core`): `ctx`, `base`,
   `cap` und die Zeitscheibe kopieren, `go` hochzählen, IPI 52. Der Prozess
   ist `running` mit gesetztem `core`.
3. Dann läuft ein bereiter Prozess auf dem ersten Kern, wie bisher.

`kill` eines Prozesses auf einem Kern (`proc_kill_index`) setzt `stop` und
sendet 52; der Kern gibt ihn sofort mit `PROC_WHY_KILLED` zurück, wenn er
seinen eigenen Code ausführt, sonst bei seinem nächsten Tick, und dann
beendet ihn der erste Kern; bis dahin zeigt `ps` ihn als `running`.

`ps` schreibt nach dem Namen `cpuN` für den Kern, auf dem ein Prozess
läuft, oder den letzten jenseits des ersten, auf dem er lief
(`Process.last_core`); `top` fügt eine Zeile mit den Ticks jedes Kerns in
Programmen während der letzten Sekunde hinzu, `cpu0` gezählt vom Timer des
ersten Kerns, während dort ein Prozess läuft.

`selftest: smp` (`proc_smp_selftest`) gibt jedem Kern die Asm-Prozedur
`proc_core_probe` (seit M85c `cores_probe` in `kernel/arch/x86/cores.tmxl`) auf einer Seite Stack, mit dem Rückkehr-Tor als
Rücksprungadresse; die Probe antwortet mit dem Index ihres Postfachs plus
`0x5A00`.

## Die Tore

`proc_call_gate`, `proc_write_gate`, `proc_trap_gate` und
`proc_return_gate` sind `asm proc`s, deren Adressen in die Slots und auf
den frischen Stack kommen. Jedes liest `smp_on`; ist es false oder
`IA32_GS_BASE` 0, springt es zum alten Ziel (`proc_service`, `proc_write`,
`proc_trap`, `proc_returned`), was auch der Weg der Host-Tests ist. Sonst
ist es auf einem Kern: Das Aufruf- und das Schreib-Tor sichern den Prozess
mit `rip` am Anfang des Tors und `rsp` wie beim Eintritt, sodass der erste
Kern ihn am Tor betritt, und gehen mit `CORE_WHY_SERVICE`; das Trap- und
das Rückkehr-Tor schreiben `ret` und `trap_rip` und gehen mit
`PROC_WHY_BOUNDS` und `PROC_WHY_RETURNED`. Gehen heißt `rsp` und `jmp` aus
`kernel_rsp` und `recover_rip` des `Core`, die `core_enter` gesetzt hat.

## Interrupts auf einem Kern

Die IDT der Kerne hat die Einträge 0 bis 31, 32 (Timer), 52 (Wecken) und
255 (Spurious), alle aus `core_vector`: Jeder Stub legt einen Fehlercode
ab, wo die CPU es nicht tut, den Vektor und die Allzweckregister in der
Reihenfolge von `IrqFrame`, ruft `core_trap(frame)` und kehrt mit `iretq`
zurück. `core_trap`:

- Vektor 32: EOI; während ein Prozess läuft, `ticks` und `busy` zählen und
  nach der Zeitscheibe, mit `rip` in der Region, den Frame in `ctx`
  sichern, `why = PROC_WHY_PREEMPTED` und den Frame auf `recover_rip` auf
  `kernel_rsp` richten; ein gesetztes `stop` ergibt stattdessen
  `PROC_WHY_KILLED`;
- Vektor 52: EOI; mit `stop` und `rip` in der Region dasselbe mit
  `PROC_WHY_KILLED`;
- 0 bis 31 mit `rip` in der Region: der Fault ins Postfach,
  `PROC_WHY_FAULT`; anderswo markiert sich der Kern als `CORE_DEAD`, zählt
  `done` hoch und hält an, und der erste Kern meldet einmal `smp: cpu N
  stopped after vector V at 0x…`.

## Der Checker

- `core` ist ein Kontext wie `thread`: `proc f() in core`, `asm proc f()
  in core`, Prozedurtypen `proc(u64) in core`. Es ist kein Name einer
  Lebensdauer.
- `static name : T in core` macht ein Static von den Kernen aus
  erreichbar. Nach dem `in` eines Statics ist nur `core` erlaubt.
- In einer `core`-Prozedur ist ein Static ohne `in core` `static 'procs'
  is not in core and cannot be used in context core`; `sys.write` und
  `sys.call` sind `sys.write cannot be used in context core`.
- Ein Aufruf aus `core` an eine `any`-Prozedur, die nicht kernsicher ist,
  ist `cannot call 'touch' (context any) from context core: it uses the
  static 'procs'`, oder `: it calls through a procedure value`, `: it uses
  sys.write`, `: it is an asm procedure` (seit M89a nur eins, dessen
  Rumpf ein Static oder eine Prozedur nennt, ADR 0135), `: it calls 'x', which is not
  core-safe`; ein Aufruf in einen anderen Kontext ist `(context thread)
  from context core` wie bei jedem Kontext.
- Die Kernsicherheit wird berechnet, nachdem alle Rümpfe geprüft sind:
  Jede Prozedur merkt sich den ersten Grund in ihrem eigenen Rumpf und die
  Prozeduren, die sie beim Namen aufruft; ein Fixpunkt überträgt „nicht
  kernsicher“ vom Aufgerufenen auf den Aufrufer unter den
  `any`-Prozeduren. `asm proc`s sind nicht kernsicher, außer `in core`.
- Der eingeschränkte Modus nimmt weder `in core` noch Prozeduren in
  `core` an: `core is not allowed in a run program`.

Tests: `seed/src/lang/sema_tests.rs` (`core_*`), `test_core` des
selbstgehosteten Checkers in `kernel/tamxl/tests/check_test.tmxl` und die
Parser-Fälle in `front_test.tmxl`.

## Plan

1. Checker im Seed und seine Tests; dann `kernel/tamxl/`.
2. `acpi`-Ids, `smp.tmxl` mit dem Trampolin, Start und wartendem
   `core_loop`; Boot-Log `smp: 4 cpus` auf `tamxos-next` mit `-smp 4`,
   unter UEFI und SeaBIOS.
3. Die Tore, das Postfach in `proc_poll`, `core_trap`; der Host-Test mit
   einem gespielten Kern; `selftest: smp`.
4. `ps`, `top`, `kill`, `start -t`; `scripts/smp-test.ps1`; dev-test mit
   den Fuzz-Tests auf Kernen (`fuzz_net_test`; die des Webservers und
   von SSH sind größer als eine Region und bleiben bei `test`); die ganze
   Suite.
5. Doku, Lenovo.

## Offene Punkte

- Ein Kern, der in seinem eigenen Code einen Fault auslöst, ist bis zum
  nächsten Start verloren.
- Prozesse sind nicht an Kerne gebunden; ein beschäftigter Prozess kann in
  jeder Zeitscheibe den Kern wechseln.
- Nur die ersten acht Kerne werden verwendet, und nur die in den
  Local-APIC-Einträgen der MADT (keine x2APIC-Einträge).

## Hinweise aus späteren Runden

- Die Fernsprünge des Trampolins sind als `0x8000 + .label - .start`
  geschrieben. Die kleine GDT liegt bei `0x8F80` (`SMP_GDT`), ihr Zeiger
  bei `0x8F70` (`SMP_GDTR`).
- Regel: Die ersten Felder von `Core` und die Felder von `ProcCtx`
  behalten ihre Reihenfolge, da die asm-Prozeduren ihre Offsets nutzen.
- `kill` eines Prozesses auf einem Kern wartet über
  `Process.kill_pending`.
- Ein Bootstrap von vor M37 kennt `core` nicht und kann den Kernel nicht
  bauen.
- Seit M48 ist `core_slots` ein Zeiger auf `smp_count` Postfächer, und
  das Trampolin findet seinen Index über seine APIC-ID (siehe den
  M48-Entwurf).
