# M59b – Der Gast startet bis zur Shell

ADR 0085 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.45.0, die zweite Hälfte von M59 in Roadmap 5: Der Linux-Gast von
M59a (`docs/kernel/m59a-design.md`) bekommt seine Interrupts, wartet in
`hlt`, statt zu enden, startet bis zum Busybox-Prompt und beantwortet,
was der Wirt in seine serielle Schnittstelle tippt.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/guest.tmxl` | der Record `VmPic` als `Guest.pic`; `VmApic.isr`, `irr`, `deadline`, `period`, `timer_start`; `VmSerial.rx_tail`, `thr_pending`; `VmDev.pit_seen`; `Guest.halted`, `intr_window`, `injected`, `rtc_unix`, `rtc_tsc`; der Konsolenring nach Position (`vm_con_put`, `vm_con_at`, `vm_con_len`, `vm_con_first`) |
| `kernel/virt/vmint.tmxl` | das Interrupt-Modell: `vmint_poll`, `vmint_pending`, `vmint_take`, `vmint_due_tsc`, `VMINT_NONE` |
| `kernel/virt/vmpic.tmxl` | das Paar der 8259: `vmpic_reset`, `vmpic_out`, `vmpic_in`, `vmpic_set_line`, `vmpic_pending`, `vmpic_ack` |
| `kernel/virt/vmapic.tmxl` | der lokale APIC: `vmapic_read`, `vmapic_write` (und `_at` mit gegebenem TSC), `vmapic_deadline_write`, `vmapic_fire`, `vmapic_pending_vector`, `vmapic_take` |
| `kernel/virt/vmserial.tmxl` | die Interrupts der 16550: `vmserial_iir`, `vmserial_irq`, der FIFO als zwei Zähler, `vmserial_push` von jedem Kern, `vmserial_rx_len` |
| `kernel/virt/vmdev.tmxl` | die Ports der 8259 über vmpic, IRQ 4 nach jedem Zugriff auf die serielle Schnittstelle, die Flanken des 8254 (`vmdev_pit_edges`, `vmdev_pit_next_edge`, `vmdev_pit_tsc`), die CMOS-Uhr (`vmdev_cmos_clock`) |
| `kernel/virt/vmmsr.tmxl` | die x2APIC-Register und das TSC-Deadline-MSR über vmapic |
| `kernel/virt/vmx.tmxl` | `vmx_inject`, `vmx_unblock`, `vmx_slice_shorten`, das Halt in `vmx_slice`, `VmxSetup.window`; die reinen `vmx_can_inject`, `vmx_entry_intr`, `vmx_slice_steps` |
| `kernel/virt/vmexit.tmxl` | der Interrupt-Window-Austritt als `VM_ACT_RUN` |
| `kernel/smp.tmxl` | `core_slice_steps`, `core_arm_steps`; `core_run_guest` (seit M85d `virt_core_run`) bemisst die Scheibe eines Gasts nach seinem nächsten Timer-Ereignis |
| `kernel/proc.tmxl` | `PROC_HALT` (8), `proc_halt_wakes`, das Halt in `proc_after`, `proc_ready` und `proc_poll` |
| `kernel/virt/vm.tmxl` | `vmpic_reset` und die Uhrzeit bei jedem Start |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm send`, `vm console` (`SHELL_INPUT_VM`), `irq` in `vm`, `halt` in `ps` |
| `kernel/deskcore.tmxl`, `kernel/ssh/ssh.tmxl` | der Konsolenmodus in den Shells des Desktops gepumpt; eine einmalige SSH-Sitzung bleibt offen, solange er läuft |
| `kernel/virt/tests/vmint_test.tmxl`, `vmpic_test.tmxl`, `vmapic_test.tmxl` | Host-Tests der neuen Module |
| `kernel/virt/tests/vmserial_test.tmxl`, `vmdev_test.tmxl`, `vmmsr_test.tmxl`, `vmx_test.tmxl`, `vmexit_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl`, `deskcore_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `scripts/vm-linux-test.ps1` | der Test auf `tamxos-next` |

## Die Records

| Record und Feld | Bedeutung |
| --- | --- |
| `VmPic` (je Chip, Index 0 der Master, 1 der Slave) | `icw_step` (arbeitend oder wartend auf ICW2, ICW3 oder ICW4), `icw4` (ICW4 folgt), `base` (die Vektorbasis), `imr`, `irr`, `isr`, `auto_eoi`, `read_isr` (was ein Lesen des Befehlsports liefert), `lines` (der letzte Pegel jeder Leitung, für die Flanken), `single` (ICW1 nannte einen Chip, kein ICW3) |
| `VmApic.isr`, `irr` | 256-Bit-Karten der Vektoren in Bearbeitung und angefordert, je vier Wörter |
| `VmApic.deadline` | der TSC-Wert, zu dem der Timer auslöst, 0, solange er nicht scharf ist |
| `VmApic.period`, `timer_start` | die Periode in TSC-Takten (periodischer Modus) und der TSC-Wert, ab dem die Zählung lief |
| `VmSerial.rx_head`, `rx_tail` | der Empfangs-FIFO von 256 Bytes (`VM_RX_CAP`) als zwei Zähler, die nur wachsen: `rx_tail - rx_head` Bytes warten; die Lesezugriffe des Gasts bewegen den Kopf, `vmserial_push` das Ende mit `atomic.store` von jedem Kern |
| `VmSerial.thr_pending` | der Leer-Interrupt des Senders steht an |
| `VmDev.pit_seen` | je Kanal des 8254 die Eingangstakte, bis zu denen seine Flanken gezählt sind |
| `Guest.pic` | das Paar der 8259 |
| `Guest.halted` | der Gast wartet in `hlt` auf einen Interrupt |
| `Guest.intr_window` | Interrupt-Window-Exiting ist in seiner VMCS eingeschaltet |
| `Guest.injected` | die injizierten Interrupts, die `vm` als `irq` zeigt |
| `Guest.rtc_unix`, `rtc_tsc` | die Uhrzeit beim Start, Sekunden seit 1970 in UTC, und der TSC dazu |

`con_head` und `con_len` sind weg: Byte Nummer `n` der Konsole liegt
bei `con[n % VM_CON_CAP]`, `vm_con_put` schreibt das Byte, bevor es
`con_total` erhöht, `vm_con_len` ist `min(con_total, VM_CON_CAP)` und
`vm_con_first` die Nummer des ältesten noch gehaltenen Bytes. Ein Leser
auf einem anderen Kern folgt `con_total` ohne Sperre; ist er mehr als
64 KiB zurück, springt er zu `vm_con_first`.

## Das Interrupt-Modell

Die Interrupt-Controller des Gasts sind die, die Linux über die
MP-Tabelle mit `noapic` findet: ein lokaler APIC im x2APIC-Modus und
das Paar der 8259 im Virtual-Wire-Modus hinter LINT0 des APIC, das
Linux als ExtINT programmiert. Es gibt keinen I/O-APIC und keine
ACPI-Tabelle; die Gründe stehen in ADR 0085.

```
8254 Kanal 0 ────── IRQ 0 ─┐
16550 ───────────── IRQ 4 ─┤
Slave-8259 ──────── IRQ 2 ─┴─ Master-8259 ── LINT0 (ExtINT) ─┐
APIC-Timer, ICR, Self-IPI ───────────────────────────────────┴─ lokaler APIC ── Injektion
```

`vmint.tmxl` verbindet sie; es ist die einzige Stelle, die entscheidet,
was ansteht und welcher Vektor genommen wird, und arbeitet nur auf dem
Gast-Record (`in any`, keine Statics):

| Prozedur | Was sie tut |
| --- | --- |
| `vmint_poll(g, now)` | löst den APIC-Timer aus, wenn `now` seine Frist erreicht hat; macht aus den steigenden Flanken von Kanal 0 des 8254 seit der letzten Abfrage, wie viele es auch sind, eine Flanke auf IRQ 0; legt die Leitung der 16550 (`vmserial_irq`) auf IRQ 4 |
| `vmint_pending(g)` | eine Anforderung des APIC über seiner Priorität, oder eine der 8259, während LINT0 ExtINT ist (Bits 10:8 = 7) und nicht maskiert (Bit 16 frei) |
| `vmint_take(g)` | der zu injizierende Vektor, quittiert: zuerst der APIC (IRR nach ISR), sonst die 8259 (`vmpic_ack`); zählt `injected`; `VMINT_NONE` (256), wenn nichts ansteht |
| `vmint_due_tsc(g, now)` | das frühere von der Frist des APIC-Timers (LVT nicht maskiert) und der nächsten Flanke von Kanal 0 des 8254 (IRQ 0 nicht maskiert, LINT0 lässt sie durch), nie vor `now`; `now`, wenn schon etwas ansteht, 0, wenn nichts scharf ist |

### Die 8259

`vmpic.tmxl` übernimmt die Ports `0x20`, `0x21`, `0xA0` und `0xA1` von
`vmdev.tmxl`.

| Schreiben | Wirkung |
| --- | --- |
| ICW1 (Befehlsport, Bit 4) | beginnt die Initialisierung; löscht Maske, IRR, ISR, Auto-EOI und die Leseauswahl; Bit 0 sagt, dass ICW4 folgt, Bit 1 (SNGL), dass kein ICW3 folgt |
| ICW2 (Datenport) | die Vektorbasis, Bits 7:3 |
| ICW3 | ignoriert |
| ICW4 | Bit 1 Auto-EOI |
| OCW1 (Datenport, arbeitend) | die Maske |
| OCW2 (Befehlsport, Bits 4:3 = 00) | `0x20` unspezifisches EOI: die Leitung höchster Priorität in Bearbeitung endet; `0x60 \| Leitung` (und `0xE0 \| Leitung`) spezifisches EOI; Rotationen und Prioritätswechsel werden ignoriert |
| OCW3 (Befehlsport, Bits 4:3 = 01) | gesetztes Bit 1 wählt das Lesen: Bit 0 den ISR, sonst den IRR; das Poll-Bit wird ignoriert |

Ein Lesen des Befehlsports liefert IRR oder ISR, wie OCW3 es wählte,
des Datenports die Maske. `vmpic_reset` ist der Zustand nach dem
Einschalten: arbeitend, nichts maskiert, Basen `0x08` und `0x70`; jeder
Gaststart ruft es, und `init_8259A` von Linux setzt die Basen `0x30`
und `0x38`.

Die Leitungen sind flankengesteuert: `vmpic_set_line(g, irq, high)`
fordert bei einer steigenden Flanke einen Interrupt an und behält den
Pegel, sodass ein hoch bleibender Pegel nichts Neues anfordert. Die
Priorität ist fest, eine niedrigere Leitung zuerst; eine Leitung in
Bearbeitung sperrt sich selbst und jede niedrigere ihres Chips. Der
Slave erreicht den Master über Leitung 2, die nicht maskiert sein muss;
seine Quittung setzt auch Leitung 2 des Masters in Bearbeitung, sodass
das spezifische EOI von Linux an den Slave und danach `0x62` an den
Master sie beenden. `vmpic_ack` antwortet mit der Basis des Chips plus
der Leitung im Chip; mit Auto-EOI bleibt nichts in Bearbeitung.

### Der lokale APIC

`vmapic.tmxl` hält die Registerdatei hinter den MSRs `0x800` bis
`0x8FF`; `vmmsr.tmxl` reicht jeden x2APIC-Zugriff und das
TSC-Deadline-MSR an es weiter. Jedes Register, das M59a speicherte,
liest sich wie zuvor.

| MSR | Register | M59b |
| --- | --- | --- |
| `0x80A` | PPR | `max(TPR, höchster Vektor in Bearbeitung & 0xF0)` |
| `0x80B` | EOI | beendet den höchsten Vektor in Bearbeitung, nichts, wenn keiner es ist |
| `0x810`–`0x817`, `0x820`–`0x827` | ISR, IRR | Register n sind die Bits 32n bis 32n + 31 der Karte; der TMR liest 0 |
| `0x830` | ICR | Zustellart fest mit Kürzel self, all including self oder keinem mit der Id dieses APIC als Ziel fordert den Vektor an; alles andere wird nur gespeichert |
| `0x83F` | Self-IPI | fordert den Vektor an |
| `0x832` | LVT-Timer | Vektor Bits 7:0, Maske Bit 16, Modus Bits 18:17 (0 One-Shot, 1 periodisch, 2 TSC-Deadline); ein Wechsel des Modus hält den Timer an und löscht das TSC-Deadline-MSR |
| `0x838` | Startwert | One-Shot und periodisch: macht den Timer für Startwert × Teiler TSC-Takte ab jetzt scharf, 0 hält ihn an; TSC-Deadline-Modus: gespeichert ohne Wirkung |
| `0x839` | aktueller Wert | `(deadline - now) / Teiler`, solange er im One-Shot- oder periodischen Modus scharf ist, sonst 0 |
| `0x83E` | Teiler | Bits 0, 1 und 3: 2, 4, … 128, und `0xB` für 1 |
| `0x6E0` | TSC-Deadline | immer gespeichert; im TSC-Deadline-Modus der Zeitpunkt, zu dem der Timer auslöst, 0 hält ihn an; liest 0, sobald er ausgelöst hat |

Vektoren unter 16 werden verworfen. Die Uhr des Timers ist der TSC
geteilt durch den Teiler, wie CPUID-Blatt `0x15` es dem Gast sagt.
`vmapic_fire(g, now)` löst einen fälligen Timer aus: One-Shot- und
TSC-Deadline-Modus halten an (das Deadline-MSR liest dann 0), der
periodische Modus geht zu seiner nächsten Periode nach `now`, sodass
verpasste Perioden eine Anforderung ergeben; der Vektor wird
angefordert, wenn der LVT-Eintrag nicht maskiert ist.
`vmapic_pending_vector` ist die höchste Anforderung, deren Klasse über
der Klasse des höchsten Vektors in Bearbeitung und über der des TPR
liegt, während SPIV-Bit 8 den APIC einschaltet; `vmapic_take` bewegt
sie vom IRR in den ISR. Linux 6.12 nutzt den TSC-Deadline-Modus (`TSC
deadline timer available`) und Self-IPIs für `irq_work`.

### Die Interrupts der 16550

| IIR | Wann |
| --- | --- |
| `0x04` empfangene Daten | IER-Bit 0 gesetzt und der FIFO hält ein Byte (die Auslöseschwelle ist 1) |
| `0x02` Sender leer | IER-Bit 1 gesetzt und `thr_pending` |
| `0x01` keiner | sonst |

Die Bits 7:6 sind gesetzt, solange der FIFO eingeschaltet ist.
`thr_pending` setzt jedes Schreiben von THR außerhalb des
Teiler-Latches (jedes Byte wird sofort gesendet) und das Steigen von
IER-Bit 1; ein Lesen von IIR, das `0x02` meldet, löscht es.
`vmserial_irq` ist die Leitung, hoch, solange IIR einen Interrupt
meldet; OUT2 von MCR schaltet sie nicht ab. `vmdev.tmxl` legt die
Leitung nach jedem Zugriff auf den Port auf IRQ 4, sodass ihre Flanken
bei jedem Zugriff des Gasts wie bei den Abfragen gesehen werden; so
hält `serial8250_start_tx` des 8250-Treibers (IER-Bit 1 an, der
Interrupt, IIR gelesen, Bytes geschrieben, IIR erneut) die Ausgabe im
Fluss.

### Die Flanken des 8254

`vmdev_pit_edges(g, ch, now)` zählt die steigenden Flanken des Ausgangs
eines Kanals seit dem letzten Aufruf: eine je Periode in den Modi 2 und
3, eine beim Endwert in den anderen, keine, solange der Kanal nicht
läuft; `pit_seen` hält die schon gezählten Eingangstakte und wird beim
Laden eines Zählwerts und beim Steigen des Gates von Kanal 2
zurückgesetzt. `vmdev_pit_next_edge` ist der TSC-Wert der nächsten
ungezählten Flanke (der vor `now` liegen kann), 0, wenn keine mehr
kommt; `vmdev_pit_tsc(n, hz)` ist der kleinste TSC-Abstand, in dem der
Eingang `n` Takte zählt, in 64-Bit-Arithmetik ohne Überlauf. Linux
nutzt IRQ 0, bis sein APIC-Timer übernimmt.

## Injektion und das Fenster

`vmx_inject(g, cut)` läuft vor dem ersten Eintritt jeder Scheibe und
nach jedem Austritt, nach dem die Scheibe weitergeht:

1. `vmint_poll(g, cpu.rdtsc())`.
2. Nennt `cut` (die IDT-Vectoring-Information des Austritts, `0x4408`)
   einen externen Interrupt, dessen Zustellung der Austritt abbrach,
   wird er wieder in das Interruptions-Feld des Eintritts geschrieben.
3. Sonst, wenn `vmint_pending` und `vmx_can_inject(rflags,
   interruptibility)` (RFLAGS.IF gesetzt, Bits 1:0 des
   Interruptibility-Zustands frei), kommt der Vektor von `vmint_take`
   als `vmx_entry_intr(v)` in das Feld: `0x80000000 | v`, Typ externer
   Interrupt, ohne Fehlercode.
4. Sonst ist das Feld 0.
5. Interrupt-Window-Exiting (Bit 2 der primären Steuerungen) ist an,
   solange etwas ansteht, das nicht injiziert werden konnte oder nach
   der Entnahme noch ansteht, und nur, wenn `VmxSetup.window` sagt, dass
   der Prozessor die Steuerung erlaubt; `VMCS_PROC_CTLS` wird nur
   geschrieben, wenn sich `g.intr_window` ändert, und eine frische VMCS
   beginnt mit ihm aus.

Der Interrupt-Window-Austritt (Grund 7) ist `VM_ACT_RUN` bei
unverändertem rip, sodass der nächste Eintritt injiziert. Jeder
Austritt, der rip bewegte, löscht die Sperre durch STI und MOV SS
(`vmx_unblock`), da sie mit der Instruktion endet, die der Austritt
übersprang, und eine Injektion bei gesetzter Sperre den Eintritt
scheitern lässt. Endet eine Scheibe mit einem Austritt, der eine
Zustellung abbrach, bleibt das Ereignis im Interruptions-Feld des
Eintritts, dessen Gültig-Bit ein Austritt sonst löscht; die nächste
Scheibe liest es als ihr `cut` zurück.

## Das Halt und der Scheduler

`vmexit_handle` antwortet auf `hlt` weiterhin `VM_ACT_HALT`, mit rip
auf der Instruktion. `vmx_slice` setzt rip dann dahinter, löscht die
Sperre und entscheidet:

| Gast | Dann |
| --- | --- |
| IF gelöscht | endet wie bisher, `PROC_WHY_EXIT`, `done 0` (der Hello-Gast) |
| IF gesetzt, nach `vmint_poll` steht ein Interrupt an | die Scheibe geht weiter; der nächste Eintritt injiziert ihn nach dem `hlt` |
| IF gesetzt, nichts steht an | `g.halted`, die Scheibe endet mit `PROC_WHY_BLOCKED` |

`proc_after` macht einen Gast, der mit `PROC_WHY_BLOCKED` zurückkam,
zu `PROC_HALT` (8); `ps` und `vm` zeigen ihn als `halt`, und er
verbraucht keine CPU-Zeit. `proc_poll` und `proc_ready` fragen
`proc_halt_wakes(p)` für jeden haltenden Eintrag in der Hand des
Kernels: Es fragt den Gast-Record ab (`vmint_poll` mit dem TSC, dann
`vmint_pending`), den der erste Kern anfassen darf, da kein Kern den
Eintrag ausführt; ein Wecken macht den Eintrag bereit, und
`proc_queue` legt ihn in die Warteschlange eines Kerns
(`proc_place_guest`). Die Hauptschleife läuft mindestens einmal je
Timer-Schritt von 1 ms, also kommt ein Wecken bis zu 1 ms zu spät.
`kill` und `vm stop` eines haltenden Gasts beenden ihn sofort über
`proc_kill_index`, `proc_end` und `vm_end`.

## Der Scheiben-Timer

`core_arm` ist jetzt `core_arm_steps(c, core_slice_steps(c))`:
`SCHED_CORE_SLICE` Schritte, solange ein anderer Eintrag wartet, sonst
`SCHED_CORE_ALONE`. `core_run_guest` löscht `g.halted` und stellt die
Scheibe eines Gasts mit

```
core_arm_steps(c, vmx_slice_steps(vmint_due_tsc(g, now), now, timer_tsc_ms, core_slice_steps(c)))
```

`vmx_slice_steps` sind die Millisekunden bis zum fälligen Zeitpunkt,
aufgerundet, mindestens 1, höchstens die üblichen Schritte; ohne
fälligen Zeitpunkt die üblichen Schritte. Nach jedem Austritt, nach dem
die Scheibe weitergeht, schreibt `vmx_slice_shorten` den laufenden
APIC-Zähler neu, wenn der Gast während der Scheibe einen näheren Timer
gestellt hat. Ein Scheiben-Timer, der auslöste, während ein Austritt
bei eingeschalteten Interrupts behandelt wurde, wurde nur quittiert;
ein aktueller Wert 0 nach dem Austritt beendet die Scheibe daher als
verdrängt.

## Die Uhr

`vm_start_linux` setzt `rtc_unix` aus `clock_unix()` und `rtc_tsc` aus
dem TSC, bevor die VMCS entsteht. Die CMOS-Register `0x00` (Sekunden),
`0x02` (Minuten), `0x04` (Stunden), `0x06` (Wochentag, 1 für Sonntag),
`0x07` (Tag), `0x08` (Monat), `0x09` (Jahr, zweistellig) und `0x32`
(Jahrhundert) lesen `rtc_unix + (now - rtc_tsc) / tsc_hz` über
`clock_civil` in BCD, in UTC; Status A, B und D lesen `0x26`, `0x02`
und `0x80` wie in M59a (B: 24 Stunden, BCD). Mit `rtc_unix` 0 (der
Hello-Gast) liest jedes Uhrregister 0.

## Die Shell

`vm` listet jeden Gast als `guest <slot> pid <pid> <state> <kind> exits
<n> irq <n> <KiB>K con <bytes>`, den Zustand `halt` für einen
wartenden Gast.

| Befehl | Antwort |
| --- | --- |
| `vm send <id> [<text>]` | schiebt den Rest der Zeile nach der Id, innere Leerzeichen erhalten, und einen Zeilenumbruch in den seriellen FIFO des Gasts, alles oder nichts; gibt nichts aus; ohne Text nur den Zeilenumbruch |
| `vm console <id>` | gibt die letzten 4096 Bytes der Konsole roh aus und folgt ihr dann; Tasten gehen an den Gast bis Strg+] |

Fehler: `vm: no such guest` (kein Gast mit dieser Id, oder er endete),
`vm: permission denied` (der Gast eines anderen Nutzers; Admins
erreichen jeden), `vm: input full` (die Zeile passt nicht in die 256
Bytes, die im FIFO frei sind). Die Usage-Zeile ist `usage: vm [hello |
start <name> [<MiB>] | stop <id> | output <id> [<bytes>] | send <id>
[<text>] | console <id>]`.

`vm console` setzt den Eingabemodus `SHELL_INPUT_VM` (7) mit
`Shell.vm_pid`, `vm_slot`, `vm_seen` (der Nummer des nächsten
auszugebenden Ringbytes) und `vm_last`. Jeder Pumpschritt
(`shell_vm_step`) gibt von `vm_seen` bis `con_total` aus, höchstens
4096 Bytes, und springt zum ältesten gehaltenen Byte, wenn er
zurückfiel. Tasten (`shell_vm_key`) gehen Byte für Byte an
`vmserial_push`, Escape-Folgen und Strg+C eingeschlossen, ein voller
FIFO verwirft das Byte; der Zeilenvorschub direkt nach dem
Wagenrücklauf des Befehls selbst wird verworfen. Es gibt keinen Prompt
und kein Echo; der Gast gibt das Echo. Strg+] (`0x1D`) verlässt den
Modus mit `vm: console closed` und dem Prompt; endet der Eintrag des
Gasts oder wird sein Platz wieder belegt, endet der Modus mit `vm:
guest ended`. Der Modus wird überall gepumpt, wo `top` es wird:
`shell_pump` für SSH-Sitzungen und die Bereiche des Editors,
`desktop_poll` für die Shell-Fenster des Desktops. In einer einmaligen
Shell (`ssh host "vm console 3"`) läuft er genauso, und die Sitzung
endet mit dem Modus; `shell_in_console` hält den SSH-Kanal
währenddessen über das Eingabeende des Clients hinaus offen, sodass ein
Skript Tasten und danach `0x1D` hineinleiten kann.

## Tests

- `kernel/virt/tests/vmpic_test.tmxl`: der Zustand nach dem Reset; die
  Folge von `init_8259A` mit den Basen `0x30` und `0x38`; Flanken auf
  maskierten und freien Leitungen; ein hoch bleibender Pegel; feste
  Priorität und Verschachtelung; unspezifisches und spezifisches EOI;
  das Lesen nach OCW3; der Slave hinter Leitung 2 mit dem EOI-Paar von
  Linux; ICW1 löscht; Auto-EOI; ein einzelner Chip; EOI ohne etwas in
  Bearbeitung, Rotationen.
- `kernel/virt/tests/vmapic_test.tmxl`: der Teiler; ein per Software
  abgeschalteter APIC; PPR und EOI; Priorität gegen den TPR, Vektoren
  unter 16; die Ziele des ICR; One-Shot-, periodische mit verpasster
  Periode und TSC-Deadline-Timer mit dem aktuellen Wert; ein maskierter
  LVT-Eintrag; eine Deadline außerhalb ihres Modus; die
  Nur-Lese-Register.
- `kernel/virt/tests/vmint_test.tmxl`: nichts scharf; der TSC-Deadline-Timer
  als Vektor `0xEC` genommen; der periodische Timer zweimal; ein
  geschobenes Byte als `0x34` genommen mit IRQ 4 in Bearbeitung und
  einem spezifischen EOI; ein zweites Byte, das nichts Neues auslöst,
  solange die Leitung hoch bleibt; der Leer-Interrupt des Senders, wie
  `serial8250_start_tx` ihn treibt; der 8254 in Modus 2 als `0x30` mit
  seinem nächsten fälligen Zeitpunkt; verpasste Perioden; LINT0
  maskiert; der APIC vor den 8259.
- `kernel/virt/tests/vmserial_test.tmxl`, `vmdev_test.tmxl`,
  `vmmsr_test.tmxl`: die THRE-Folge, empfangene Bytes mit hoher
  Leitung, bis leer gelesen, 1000 Bytes durch den FIFO von 256 Bytes;
  die Ports der 8259, die Flanken des 8254 über mehrere Abfragen und
  seine nächste Flanke, die CMOS-Uhr am 2026-10-29 20:00:00 UTC; die
  APIC-Register und das Deadline-MSR über vmapic.
- `kernel/virt/tests/vmx_test.tmxl`: `vmx_can_inject`, `vmx_entry_intr`,
  `vmx_slice_steps`. `kernel/virt/tests/vmexit_test.tmxl`: der
  Window-Austritt behält rip und die Register, das Halt antwortet
  weiter `VM_ACT_HALT`.
- `kernel/tests/proc_test.tmxl` (`test_guests`): ein Gast, der mit
  `PROC_WHY_BLOCKED` zurückkam, ist `PROC_HALT` und bleibt es, solange
  nichts ansteht; ein TSC-Deadline-Timer in der Vergangenheit weckt ihn
  in die Warteschlange eines Kerns; `kill` eines haltenden Gasts gibt
  seinen Platz über `vm_end` frei.
- `kernel/tests/shell_test.tmxl` (`test_vm_console`, Prüfungen 230 bis
  239) und `kernel/tests/deskcore_test.tmxl` (Abschnitt 6): die
  Usage-Zeile, `vm send` in den FIFO eines Gasts, das erste Bild von
  `vm console`, ein Schritt nach weiteren Bytes, eine Taste in den
  FIFO, Strg+], ein beendeter Gast, `halt` in `ps`, die Konsole in einer
  Desktop-Shell.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, verschachtelt): Der
  Hilfscontainer baut das Image; `vm start linux` erreicht `Run /init as
  init process`, `TamXOs guest ready` das Busybox-Banner und den Prompt `~ # `; `ps` zeigt
  den Gast `halt` bei 0 %, `vm` zählt seine Interrupts; `vm send` von
  `uname -a`, `date` (das aktuelle Jahr), `echo $((6*7))` und `cat
  /proc/interrupts` (der lokale Timer und `ttyS0`) antwortet in `vm
  output`; ein zweiter Gast mit 128 MiB startet bis zum Prompt und wird
  angehalten, während der erste weiter antwortet; `vm console` in einer
  einmaligen Sitzung mit hineingeleiteter Eingabe führt `uname -a` aus
  und endet bei `0x1D`; nach `vm stop` kein Gast, der Speicher zurück,
  kein Kern angehalten oder neu gestartet, `log` ohne Fehler, `vm
  hello` weiter `done 0`.

## Bekannte Grenzen von M59b

Ein haltender Gast wacht bei der Abfrage des ersten Kerns auf, bis zu
1 ms zu spät. Eine durch einen Austritt abgebrochene Zustellung wird
nur für externe Interrupts wiederholt; ein Austritt während der
Zustellung einer Ausnahme beendet den Gast weiterhin als Fehler. Ohne
Interrupt-Window-Exiting (ein Prozessor, der es nicht erlaubt) wartet
ein Interrupt, der bei gelöschtem IF eintrifft, auf den nächsten Austritt
des Gasts. Mehrere Perioden des 8254 zwischen zwei Abfragen ergeben
eine Anforderung auf IRQ 0, wie auf echter Hardware. Nicht
nachgebildet: das Abschalten des seriellen Interrupts durch OUT2, das
Erzwingen der LVT-Masken durch das Abschalten des APIC per Software,
LINT1, NMI, pegelgesteuerte Interrupts und der TMR. Kein I/O-APIC und
keine ACPI-Tabellen, also behält die Kommandozeile `noapic`. `vm
console` reicht Tasten weiter, wie sie kommen (der Wagenrücklauf von
Enter geht an den Gast, dessen tty daraus einen Zeilenumbruch macht);
über SSH ohne `-t` kommen Tasten zeilenweise. `VmDev.pic_mask1` und
`pic_mask2` werden nicht mehr gelesen. Eine virtuelle CPU je Gast,
höchstens 4 Gäste, EPT-Seiten mit 4 KiB.

## Was M60 braucht

Eine PCI-Host-Bridge für den Gast (der Konfigurationsraum über die
Ports `0xCF8`/`0xCFC` oder ECAM hinter einer EPT-Verletzung) mit
MSI-X, dessen Nachrichten über `vmapic_request` zu Anforderungen des
APIC werden und in `vmint.tmxl` wie jeder andere Interrupt entschieden
werden; die Geräteseite von `virtio-blk`, `virtio-net` und
`virtio-console` mit ihren Warteschlangen im Speicher des Gasts; ein
Plattenabbild auf TamFS, das erhalten bleibt; das Netz des Gasts über
den Netzwerkstapel von TamXOs.
