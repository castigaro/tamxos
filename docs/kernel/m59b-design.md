# M59b – The guest boots to a shell

ADR 0085 decides the shape; this page holds the details. Version 0.45.0,
the second half of M59 in roadmap 5: the Linux guest of M59a
(`docs/kernel/m59a-design.md`) gets its interrupts, waits in `hlt`
instead of ending, boots to the busybox prompt and answers what the
host types into its serial port.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/guest.tmxl` | the record `VmPic` as `Guest.pic`; `VmApic.isr`, `irr`, `deadline`, `period`, `timer_start`; `VmSerial.rx_tail`, `thr_pending`; `VmDev.pit_seen`; `Guest.halted`, `intr_window`, `injected`, `rtc_unix`, `rtc_tsc`; the console ring by position (`vm_con_put`, `vm_con_at`, `vm_con_len`, `vm_con_first`) |
| `kernel/virt/vmint.tmxl` | the interrupt model: `vmint_poll`, `vmint_pending`, `vmint_take`, `vmint_due_tsc`, `VMINT_NONE` |
| `kernel/virt/vmpic.tmxl` | the 8259 pair: `vmpic_reset`, `vmpic_out`, `vmpic_in`, `vmpic_set_line`, `vmpic_pending`, `vmpic_ack` |
| `kernel/virt/vmapic.tmxl` | the local APIC: `vmapic_read`, `vmapic_write` (and `_at` with the TSC given), `vmapic_deadline_write`, `vmapic_fire`, `vmapic_pending_vector`, `vmapic_take` |
| `kernel/virt/vmserial.tmxl` | the 16550's interrupts: `vmserial_iir`, `vmserial_irq`, the FIFO as two counters, `vmserial_push` from any core, `vmserial_rx_len` |
| `kernel/virt/vmdev.tmxl` | the 8259 ports through vmpic, IRQ 4 after every serial access, the 8254's edges (`vmdev_pit_edges`, `vmdev_pit_next_edge`, `vmdev_pit_tsc`), the CMOS clock (`vmdev_cmos_clock`) |
| `kernel/virt/vmmsr.tmxl` | the x2APIC registers and the TSC-deadline MSR through vmapic |
| `kernel/virt/vmx.tmxl` | `vmx_inject`, `vmx_unblock`, `vmx_slice_shorten`, the halt in `vmx_slice`, `VmxSetup.window`; the pure `vmx_can_inject`, `vmx_entry_intr`, `vmx_slice_steps` |
| `kernel/virt/vmexit.tmxl` | the interrupt-window exit as `VM_ACT_RUN` |
| `kernel/smp.tmxl` | `core_slice_steps`, `core_arm_steps`; `core_run_guest` (since M85d `virt_core_run`) arms a guest's slice by its next timer event |
| `kernel/proc.tmxl` | `PROC_HALT` (8), `proc_halt_wakes`, the halt in `proc_after`, `proc_ready` and `proc_poll` |
| `kernel/virt/vm.tmxl` | `vmpic_reset` and the wall clock at every start |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm send`, `vm console` (`SHELL_INPUT_VM`), `irq` in `vm`, `halt` in `ps` |
| `kernel/deskcore.tmxl`, `kernel/ssh/ssh.tmxl` | the console mode pumped in the desktop's shells; a one-shot SSH session stays open while it shows |
| `kernel/virt/tests/vmint_test.tmxl`, `vmpic_test.tmxl`, `vmapic_test.tmxl` | host tests of the new modules |
| `kernel/virt/tests/vmserial_test.tmxl`, `vmdev_test.tmxl`, `vmmsr_test.tmxl`, `vmx_test.tmxl`, `vmexit_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl`, `deskcore_test.tmxl` | the additions to the existing tests |
| `scripts/vm-linux-test.ps1` | the test on `tamxos-next` |

## The records

| Record and field | Meaning |
| --- | --- |
| `VmPic` (per chip, index 0 the master, 1 the slave) | `icw_step` (working, or waiting for ICW2, ICW3 or ICW4), `icw4` (ICW4 follows), `base` (the vector base), `imr`, `irr`, `isr`, `auto_eoi`, `read_isr` (what a read of the command port gives), `lines` (the last level of every line, for the edges), `single` (ICW1 named one chip, no ICW3) |
| `VmApic.isr`, `irr` | 256-bit maps of the vectors in service and requested, four words each |
| `VmApic.deadline` | the TSC value at which the timer fires, 0 while it is not armed |
| `VmApic.period`, `timer_start` | the period in TSC ticks (periodic mode) and the TSC value the count started from |
| `VmSerial.rx_head`, `rx_tail` | the receive FIFO of 256 bytes (`VM_RX_CAP`) as two counters that only grow: `rx_tail - rx_head` bytes wait; the guest's reads move the head, `vmserial_push` the tail with `atomic.store` from any core |
| `VmSerial.thr_pending` | the transmitter's empty interrupt is pending |
| `VmDev.pit_seen` | per 8254 channel, the input ticks up to which its edges were counted |
| `Guest.pic` | the 8259 pair |
| `Guest.halted` | the guest waits in `hlt` for an interrupt |
| `Guest.intr_window` | interrupt-window exiting is on in its VMCS |
| `Guest.injected` | the interrupts injected, which `vm` shows as `irq` |
| `Guest.rtc_unix`, `rtc_tsc` | the wall clock at the start, seconds since 1970 in UTC, and the TSC then |

`con_head` and `con_len` are gone: byte number `n` of the console lies
at `con[n % VM_CON_CAP]`, `vm_con_put` writes the byte before it raises
`con_total`, `vm_con_len` is `min(con_total, VM_CON_CAP)` and
`vm_con_first` the number of the oldest byte still held. A reader on
another core follows `con_total` without a lock; when it fell more than
64 KiB behind, it jumps to `vm_con_first`.

## The interrupt model

The guest's interrupt controllers are what Linux finds through the MP
table with `noapic`: one local APIC in x2APIC mode, and the pair of
8259s in virtual-wire mode behind the APIC's LINT0, programmed by Linux
as ExtINT. There is no I/O APIC and no ACPI table; the reasons are in
ADR 0085.

```
8254 channel 0 ──── IRQ 0 ─┐
16550 ───────────── IRQ 4 ─┤
slave 8259 ──────── IRQ 2 ─┴─ master 8259 ── LINT0 (ExtINT) ─┐
APIC timer, ICR, self-IPI ───────────────────────────────────┴─ local APIC ── injection
```

`vmint.tmxl` joins them; it is the only place that decides what is
pending and which vector is taken, and works on the guest record only
(`in any`, no statics):

| Procedure | What it does |
| --- | --- |
| `vmint_poll(g, now)` | fires the APIC timer when `now` reached its deadline; turns the rising edges of the 8254's channel 0 since the last poll, however many, into one edge on IRQ 0; puts the 16550's line (`vmserial_irq`) on IRQ 4 |
| `vmint_pending(g)` | an APIC request above its priority, or an 8259 request while LINT0 is ExtINT (bits 10:8 = 7) and unmasked (bit 16 clear) |
| `vmint_take(g)` | the vector to inject, acknowledged: the APIC first (IRR to ISR), else the 8259s (`vmpic_ack`); counts `injected`; `VMINT_NONE` (256) when nothing |
| `vmint_due_tsc(g, now)` | the earlier of the APIC timer's deadline (LVT unmasked) and the 8254's next edge on channel 0 (IRQ 0 unmasked, LINT0 passing it), never before `now`; `now` when something is pending, 0 when nothing is armed |

### The 8259s

`vmpic.tmxl` takes ports `0x20`, `0x21`, `0xA0` and `0xA1` from
`vmdev.tmxl`.

| Write | Effect |
| --- | --- |
| ICW1 (command port, bit 4) | starts the initialization; clears the mask, IRR, ISR, auto EOI and the read selection; bit 0 says ICW4 follows, bit 1 (SNGL) that no ICW3 follows |
| ICW2 (data port) | the vector base, bits 7:3 |
| ICW3 | ignored |
| ICW4 | bit 1 auto EOI |
| OCW1 (data port, working) | the mask |
| OCW2 (command port, bits 4:3 = 00) | `0x20` non-specific EOI: the highest-priority line in service ends; `0x60 \| line` (and `0xE0 \| line`) specific EOI; rotations and priority changes are ignored |
| OCW3 (command port, bits 4:3 = 01) | bit 1 set selects the read: bit 0 the ISR, else the IRR; the poll bit is ignored |

A read of the command port gives the IRR or the ISR as OCW3 chose, of
the data port the mask. `vmpic_reset` is the state after power on:
working, nothing masked, bases `0x08` and `0x70`; every guest start
calls it, and Linux's `init_8259A` sets the bases `0x30` and `0x38`.

Lines are edge-triggered: `vmpic_set_line(g, irq, high)` requests an
interrupt on a rising edge and keeps the level, so a level that stays
high requests nothing new. Priority is fixed, a lower line first; a
line in service blocks itself and every lower one on its chip. The
slave reaches the master through line 2, which must be unmasked; its
acknowledge puts the master's line 2 in service too, so Linux's
specific EOI to the slave and then `0x62` to the master end it.
`vmpic_ack` answers the chip's base plus the line within the chip; with
auto EOI nothing stays in service.

### The local APIC

`vmapic.tmxl` holds the register file behind MSRs `0x800` to `0x8FF`;
`vmmsr.tmxl` passes every x2APIC access and the TSC-deadline MSR to it.
Every register M59a stored reads as before.

| MSR | Register | M59b |
| --- | --- | --- |
| `0x80A` | PPR | `max(TPR, highest in-service vector & 0xF0)` |
| `0x80B` | EOI | ends the highest vector in service, nothing when none is |
| `0x810`–`0x817`, `0x820`–`0x827` | ISR, IRR | register n is bits 32n to 32n + 31 of the map; the TMR reads 0 |
| `0x830` | ICR | delivery mode fixed with shorthand self, all including self, or none with this APIC's id as destination requests the vector; everything else is stored only |
| `0x83F` | self-IPI | requests the vector |
| `0x832` | LVT timer | vector bits 7:0, mask bit 16, mode bits 18:17 (0 one-shot, 1 periodic, 2 TSC-deadline); a change of the mode stops the timer and clears the TSC-deadline MSR |
| `0x838` | initial count | one-shot and periodic: arms the timer for count × divider TSC ticks from now, 0 stops it; TSC-deadline mode: stored without effect |
| `0x839` | current count | `(deadline - now) / divider` while armed in one-shot or periodic mode, else 0 |
| `0x83E` | divide configuration | bits 0, 1 and 3: 2, 4, … 128, and `0xB` for 1 |
| `0x6E0` | TSC deadline | always stored; in TSC-deadline mode the instant the timer fires, 0 stops it; reads 0 once it fired |

Vectors below 16 are dropped. The timer's clock is the TSC divided by
the divider, as CPUID leaf `0x15` tells the guest. `vmapic_fire(g,
now)` fires a due timer: one-shot and TSC-deadline mode stop (the
deadline MSR then reads 0), periodic mode moves to its next period
after `now`, so missed periods give one request; the vector is
requested when the LVT entry is unmasked. `vmapic_pending_vector` is
the highest request whose class is above the class of the highest
vector in service and above the TPR's, while SPIV bit 8 enables the
APIC; `vmapic_take` moves it from IRR to ISR. Linux 6.12 uses the
TSC-deadline mode (`TSC deadline timer available`) and self-IPIs for
`irq_work`.

### The 16550's interrupts

| IIR | When |
| --- | --- |
| `0x04` received data | IER bit 0 set and the FIFO holds a byte (the trigger level is 1) |
| `0x02` transmitter empty | IER bit 1 set and `thr_pending` |
| `0x01` none | otherwise |

Bits 7:6 are set while the FIFO is enabled. `thr_pending` is set by
every THR write outside the divisor latch (every byte is transmitted
at once) and when IER bit 1 rises; a read of IIR that reports `0x02`
clears it. `vmserial_irq` is the line, high while IIR reports an
interrupt; MCR's OUT2 does not gate it. `vmdev.tmxl` puts the line on
IRQ 4 after every access to the port, so its edges are seen at every
guest access as well as at the polls; that is how the 8250 driver's
`serial8250_start_tx` (IER bit 1 on, the interrupt, IIR read, bytes
written, IIR again) keeps the output flowing.

### The 8254's edges

`vmdev_pit_edges(g, ch, now)` counts the rising edges of a channel's
output since the last call: one per period in modes 2 and 3, one at the
terminal count in the others, none while the channel does not run;
`pit_seen` keeps the input ticks already counted and is reset when a
count is loaded and when channel 2's gate rises.
`vmdev_pit_next_edge` is the TSC value of the next uncounted edge
(which may lie before `now`), 0 when none will come; `vmdev_pit_tsc(n,
hz)` is the least TSC delta in which the input counts `n` ticks, in
64-bit arithmetic without overflow. Linux uses IRQ 0 until its APIC
timer takes over.

## Injection and the window

`vmx_inject(g, cut)` runs before the first entry of every slice and
after every exit the slice goes on from:

1. `vmint_poll(g, cpu.rdtsc())`.
2. When `cut` (the IDT-vectoring information of the exit, `0x4408`)
   names an external interrupt whose delivery the exit cut off, it is
   written into the entry interruption field again.
3. Else, when `vmint_pending` and `vmx_can_inject(rflags,
   interruptibility)` (RFLAGS.IF set, bits 1:0 of the interruptibility
   state clear), `vmint_take`'s vector goes into the field as
   `vmx_entry_intr(v)`: `0x80000000 | v`, type external interrupt, no
   error code.
4. Else the field is 0.
5. Interrupt-window exiting (bit 2 of the primary controls) is on while
   something is pending that could not be injected, or still pending
   after the take, and only when `VmxSetup.window` says the processor
   allows the control; `VMCS_PROC_CTLS` is written only when
   `g.intr_window` changes, and a fresh VMCS starts with it off.

The interrupt-window exit (reason 7) is `VM_ACT_RUN` with rip
unchanged, so the next entry injects. Every exit that moved rip clears
the blocking by STI and MOV SS (`vmx_unblock`), since it ends with the
instruction the exit skipped and an injection with it set fails the
entry. When a slice ends on an exit that cut a delivery off, the event
is left in the entry field, whose valid bit an exit otherwise clears;
the next slice reads it back as its `cut`.

## The halt and the scheduler

`vmexit_handle` still answers `VM_ACT_HALT` for `hlt`, with rip on the
instruction. `vmx_slice` then moves rip past it, clears the blocking
and decides:

| Guest | Then |
| --- | --- |
| IF clear | ends as before, `PROC_WHY_EXIT`, `done 0` (the hello guest) |
| IF set, an interrupt pending after `vmint_poll` | the slice goes on; the next entry injects it after the `hlt` |
| IF set, nothing pending | `g.halted`, the slice ends with `PROC_WHY_BLOCKED` |

`proc_after` turns a guest that came back with `PROC_WHY_BLOCKED` into
`PROC_HALT` (8); `ps` and `vm` show it as `halt`, and it uses no CPU
time. `proc_poll` and `proc_ready` ask `proc_halt_wakes(p)` for every
halted entry in the kernel's hands: it polls the guest record
(`vmint_poll` with the TSC, then `vmint_pending`), which the first core
may touch since no core runs the entry; a wake makes the entry ready
and `proc_queue` places it on a core's queue (`proc_place_guest`). The
main loop runs at least once per 1 ms timer step, so a wake comes up
to 1 ms late. `kill` and `vm stop` of a halted guest end it at once
through `proc_kill_index`, `proc_end` and `vm_end`.

## The slice timer

`core_arm` is now `core_arm_steps(c, core_slice_steps(c))`:
`SCHED_CORE_SLICE` steps while another entry waits, else
`SCHED_CORE_ALONE`. `core_run_guest` clears `g.halted` and arms a
guest's slice with

```
core_arm_steps(c, vmx_slice_steps(vmint_due_tsc(g, now), now, timer_tsc_ms, core_slice_steps(c)))
```

`vmx_slice_steps` is the milliseconds up to the due instant, rounded
up, at least 1, at most the usual steps; without a due instant the
usual steps. After each exit the slice goes on from,
`vmx_slice_shorten` rewrites the running APIC count when the guest
armed a closer timer during the slice. A slice timer that fired while
an exit was handled with interrupts on was only acknowledged, so a
current count of 0 after the exit ends the slice as preempted.

## The clock

`vm_start_linux` sets `rtc_unix` from `clock_unix()` and `rtc_tsc`
from the TSC before the VMCS is made. CMOS registers `0x00` (seconds),
`0x02` (minutes), `0x04` (hours), `0x06` (weekday, 1 for Sunday),
`0x07` (day), `0x08` (month), `0x09` (year, two digits) and `0x32`
(century) read `rtc_unix + (now - rtc_tsc) / tsc_hz` through
`clock_civil` in BCD, in UTC; status A, B and D read `0x26`, `0x02` and
`0x80` as in M59a (B: 24 hours, BCD). With `rtc_unix` 0 (the hello
guest) every clock register reads 0.

## The shell

`vm` lists each guest as `guest <slot> pid <pid> <state> <kind> exits
<n> irq <n> <KiB>K con <bytes>`, the state `halt` for a waiting guest.

| Command | Answer |
| --- | --- |
| `vm send <id> [<text>]` | pushes the rest of the line after the id, inner spaces kept, and a newline into the guest's serial FIFO, all or nothing; prints nothing; without text only the newline |
| `vm console <id>` | prints the last 4096 bytes of the console raw, then follows it; keys go to the guest until Ctrl+] |

Errors: `vm: no such guest` (no guest with that id, or it ended), `vm:
permission denied` (another user's guest; admins reach every one), `vm:
input full` (the line does not fit into the 256 bytes free in the
FIFO). The usage line is `usage: vm [hello | start <name> [<MiB>] |
stop <id> | output <id> [<bytes>] | send <id> [<text>] | console
<id>]`.

`vm console` sets the input mode `SHELL_INPUT_VM` (7) with
`Shell.vm_pid`, `vm_slot`, `vm_seen` (the number of the next ring byte
to print) and `vm_last`. Each pump step (`shell_vm_step`) prints from
`vm_seen` to `con_total`, at most 4096 bytes, jumping to the oldest
byte held when it fell behind. Keys (`shell_vm_key`) go byte by byte to
`vmserial_push`, escape sequences and Ctrl+C included, a full FIFO
drops the byte; the line feed right after the command's own carriage
return is dropped. There is no prompt and no echo; the guest echoes.
Ctrl+] (`0x1D`) leaves with `vm: console closed` and the prompt; when
the guest's entry ends or its slot is used again, the mode ends with
`vm: guest ended`. The mode is pumped wherever `top` is: `shell_pump`
for SSH sessions and the editor's panes, `desktop_poll` for the
desktop's shell windows. In a one-shot shell (`ssh host "vm console
3"`) it runs the same way and the session ends with the mode;
`shell_in_console` keeps the SSH channel open past the client's end of
input meanwhile, so a script can pipe keys and then `0x1D`.

## Tests

- `kernel/virt/tests/vmpic_test.tmxl`: the reset state; Linux's
  `init_8259A` sequence with the bases `0x30` and `0x38`; edges on
  masked and unmasked lines; a level that stays high; fixed priority
  and nesting; non-specific and specific EOI; OCW3's reads; the slave
  behind line 2 with Linux's EOI pair; ICW1 clearing; auto EOI; a
  single chip; EOI with nothing in service, rotations.
- `kernel/virt/tests/vmapic_test.tmxl`: the divider; a software-disabled
  APIC; PPR and EOI; priority against the TPR, vectors below 16; the
  ICR's destinations; one-shot, periodic with a missed period, and
  TSC-deadline timers with the current count; a masked LVT; a deadline
  outside its mode; the read-only registers.
- `kernel/virt/tests/vmint_test.tmxl`: nothing armed; the TSC-deadline timer
  taken as vector `0xEC`; the periodic timer twice; a pushed byte taken
  as `0x34` with IRQ 4 in service and a specific EOI; a second byte that
  raises nothing new while the line stays high; the transmitter's empty
  interrupt as `serial8250_start_tx` drives it; the 8254 in mode 2 as
  `0x30` with its next due instant; missed periods; LINT0 masked; the
  APIC before the 8259s.
- `kernel/virt/tests/vmserial_test.tmxl`, `vmdev_test.tmxl`,
  `vmmsr_test.tmxl`: the THRE sequence, received bytes with the line
  high until read empty, 1000 bytes through the 256-byte FIFO; the 8259
  ports, the 8254's edges across polls and its next edge, the CMOS
  clock at 2026-10-29 20:00:00 UTC; the APIC registers and the deadline
  MSR through vmapic.
- `kernel/virt/tests/vmx_test.tmxl`: `vmx_can_inject`, `vmx_entry_intr`,
  `vmx_slice_steps`. `kernel/virt/tests/vmexit_test.tmxl`: the window exit
  keeps rip and the registers, the halt still answers `VM_ACT_HALT`.
- `kernel/tests/proc_test.tmxl` (`test_guests`): a guest back with
  `PROC_WHY_BLOCKED` is `PROC_HALT` and stays so with nothing pending;
  a TSC-deadline timer in the past wakes it onto a core's queue; `kill`
  of a halted guest frees its slot through `vm_end`.
- `kernel/tests/shell_test.tmxl` (`test_vm_console`, checks 230 to 239)
  and `kernel/tests/deskcore_test.tmxl` (section 6): the usage line,
  `vm send` into a guest's FIFO, `vm console`'s first picture, a step
  after more bytes, a key into the FIFO, Ctrl+], an ended guest, `halt`
  in `ps`, the console in a desktop shell.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, nested): the helper
  builds the image; `vm start linux` reaches `Run /init as init
  process`, `TamXOs guest ready` the busybox banner and the prompt `~ # `; `ps` shows the
  guest `halt` at 0%, `vm` counts
  its interrupts; `vm send` of `uname -a`, `date` (the current year),
  `echo $((6*7))` and `cat /proc/interrupts` (the local timer and
  `ttyS0`) answers in `vm output`; a second guest of 128 MiB boots to
  the prompt and is stopped while the first still answers; `vm console`
  in a one-shot session with piped input runs `uname -a` and ends at
  `0x1D`; after `vm stop` no guest, the memory back, no core stopped or
  restarted, `log` without a fault, `vm hello` still `done 0`.

## Known limits of M59b

A halted guest wakes on the first core's poll, up to 1 ms late. A
delivery cut off by an exit is redone only for external interrupts; an
exit during an exception's delivery still ends the guest as a fault.
Without interrupt-window exiting (a processor that does not allow it)
an interrupt that arrives while IF is clear waits for the guest's next
exit. Several 8254 periods between two polls give one IRQ 0 request,
as on real hardware. Not modelled: OUT2 gating of the serial interrupt,
the APIC's software disable forcing the LVT masks, LINT1, NMI,
level-triggered interrupts and the TMR. No I/O APIC and no ACPI tables,
so the command line keeps `noapic`. `vm console` passes keys as they
come (Enter's carriage return goes to the guest, whose tty makes it a
newline); over SSH without `-t` keys arrive line by line.
`VmDev.pic_mask1` and `pic_mask2` are no longer read. One virtual CPU
per guest, at most 4 guests, EPT pages of 4 KiB.

## What M60 needs

A PCI host bridge for the guest (configuration space through ports
`0xCF8`/`0xCFC` or ECAM behind an EPT violation) with MSI-X, whose
messages become APIC requests through `vmapic_request` and are decided
in `vmint.tmxl` like every other interrupt; the device side of
`virtio-blk`, `virtio-net` and `virtio-console` with their queues in
the guest's memory; a disk image on TamFS that persists; the guest's
network through TamXOs' stack.
