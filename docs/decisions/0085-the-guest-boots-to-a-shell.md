# ADR 0085 – The guest boots to a shell

Status: accepted (0.45.0)

## Context

ADR 0084 brought Debian's kernel 6.12 up to `Run /init as init
process` in a guest: the 32-bit boot protocol, an MP table, `noapic`,
an x2APIC served through MSR exits, a 16550, the 8254, the masks of the
8259s and the CMOS status registers. No interrupt reached the guest, so
the kernel's first idle `hlt` ended it, and user space's output stalled
after the 16550's FIFO, since the 8250 driver sends through the
transmitter-empty interrupt. M59b is the second half of M59: the guest
is to boot to its busybox prompt and answer commands. The questions
were how an interrupt gets into the guest, what a `hlt` becomes, how a
busy guest gets its ticks on time from a core whose slices are
milliseconds long, which interrupt controllers the guest sees without
ACPI tables, and how the host side types into the guest.

## Decision

- **Interrupts through the entry interruption field and the
  interrupt window.** Before every entry `vmx_inject` samples the
  guest's devices (`vmint_poll`) and, when an interrupt is ready and
  the guest can take it (RFLAGS.IF set, no blocking by STI or MOV SS),
  writes its vector as an external interrupt into the VM-entry
  interruption-information field. When the guest cannot take it, or
  another one waits after the take, interrupt-window exiting is on, and
  its exit simply enters again. An external interrupt whose delivery an
  exit cut off (the IDT-vectoring field) is injected again, also across
  the end of a slice. Every exit that moves rip clears the blocking by
  STI and MOV SS, since that blocking ends with the skipped
  instruction. `vmint.tmxl` is the only place that decides which
  interrupt is pending and which vector is taken.
- **The halt is a wait, decided on the first core.** A `hlt` with
  interrupts enabled and nothing pending ends the slice with
  `PROC_WHY_BLOCKED`; the entry becomes `PROC_HALT` (`halt` in `ps`)
  and goes back to the first core like every other way back. The first
  core's `proc_poll` samples a halted guest's devices every round, at
  least once a millisecond, and queues it on a core when an interrupt
  is pending. A wake can come up to 1 ms late; in exchange a halted
  guest holds no core, uses no CPU time, and needs no new cross-core
  wake path. Keeping the guest on its core in a `hlt` of the host would
  have bound one core per idle guest. A `hlt` with interrupts disabled
  still ends the guest, since nothing could wake it (`vm hello`).
- **The slice ends at the guest's next timer event.** A core arms a
  guest's slice with the milliseconds up to `vmint_due_tsc`, rounded
  up, at most the usual slice, and shortens the running count when the
  guest arms a closer timer during the slice. A busy guest so gets its
  tick at the right millisecond, not at the end of a 20 ms slice.
- **The 8259 pair in virtual-wire mode instead of an I/O APIC.** The
  guest has no ACPI tables yet, and without them Linux finds no I/O
  APIC; the MP table names ExtINT on the local APIC's LINT0, and
  `noapic` keeps Linux on the 8259s. `vmpic.tmxl` models both chips:
  the initialization words, masks, specific and non-specific EOI, the
  register reads of OCW3, edge-triggered lines and fixed priority with
  the slave behind line 2; their requests reach the guest while LINT0
  is ExtINT and unmasked. ACPI tables (MADT, FADT) stay deferred: the
  MP table and `noapic` carry M59b, and M60's virtio devices come over
  PCI with MSI-X, which needs neither an I/O APIC nor ACPI's interrupt
  routing. They come when a guest needs them.
- **The local APIC's timer in all three modes on the TSC.** `vmapic.tmxl`
  models IRR and ISR as 256-bit maps with TPR, PPR and EOI, self-IPIs
  through the ICR and the self-IPI register, and the timer in one-shot,
  periodic and TSC-deadline mode. Its clock is the TSC divided by the
  divider, which CPUID leaf `0x15` already tells the guest, so no
  separate time base is needed. Linux uses the TSC-deadline mode.
- **The 16550's interrupts.** Received data and transmitter empty
  drive the port's line, which goes to IRQ 4 of the master 8259 at
  every access to the port and at every poll; every byte written is
  transmitted at once and raises the transmitter-empty interrupt, so
  the 8250 driver's output flows.
- **The console ring is followed by position.** Byte number `n` of a
  guest's console lies at `n % 64 KiB`, `con_total` counts every byte;
  a reader on another core follows `con_total` without a lock and
  jumps to the oldest byte the ring holds when it fell behind.
- **The CMOS clock from the wall clock at the start.** `vm start` notes
  the RTC's time and the TSC; the clock registers count from there by
  the guest's TSC rate, in BCD, so the guest's `date` is right without
  a clock source of its own.
- **`vm send` and `vm console`.** The host types into the guest's
  serial FIFO: `vm send <id> <text>` a line at once, all or nothing;
  `vm console <id>` turns the shell into the guest's console, raw in
  both directions, until Ctrl+]. In a one-shot SSH session it keeps the
  channel open past the client's end of input, so a script can pipe
  keys and the leave key.

## Consequences

- `vm start linux` on `tamxos-next` boots Debian's kernel to `TamXOs
  guest ready` and the busybox prompt `~ # ` in about 10 s; the idle guest is `halt` with
  0% CPU, `vm` counts its injected interrupts, `vm send` and `vm
  console` reach its shell, `date` tells the wall clock, and
  `/proc/interrupts` names the local timer and `ttyS0`.
  `scripts/vm-linux-test.ps1` checks it with two guests at a time.
- Known limits of M59b: a halted guest wakes on the first core's poll,
  up to 1 ms late; a delivery cut off by an exit is redone only for
  external interrupts (an exit during an exception's delivery still
  ends the guest as a fault); several 8254 periods between two polls
  give one IRQ 0 request; not modelled: OUT2 gating of the serial
  interrupt, the APIC's software disable forcing the LVT masks, LINT1,
  NMI, level-triggered interrupts and the TMR; no I/O APIC and no ACPI
  tables, so the command line keeps `noapic`; `vm console` passes keys
  untranslated; one virtual CPU per guest, at most 4 guests, EPT pages
  of 4 KiB.
- M60 adds a PCI host bridge with MSI-X and the virtio devices; their
  interrupts go through `vmint.tmxl` like the others.
