# ADR 0052 – Several cores

Status: accepted (M37)

## Context

Since M34 programs run as processes, but on the first core only: the
kernel's main loop runs one ready process per round for a slice of
20 ms, and every other core of the machine sleeps from the firmware
on. The Lenovo has four cores, QEMU gives a guest as many as `-smp`
says. Roadmap 2 asks for the other cores to run the programs while the
kernel – every driver, the file systems, the desktop – stays with the
first core's loop, so that no kernel data needs a lock, and for the
type checker to say which data code on the other cores may touch.

A process enters the kernel in three ways: `sys.call` and `sys.write`
through the slots `sys_call` and `sys_services` of its image, the
range-check trap through `sys_trap`, and the return of `kmain` through
the address on its fresh stack. All four point straight at kernel
code. Blocking services such as `sleep` and `event` save the process
inside the service with `proc_yield_now` and resume there later; that
code touches every part of the kernel.

## Decision

- **Starting the cores.** The MADT's enabled local APICs are the
  cores, at most eight. A trampoline, an `asm proc` in the project's
  own assembler with `bits 16`, `bits 32` and `bits 64` parts, is
  copied to the fixed page `0x8000` (it must be usable RAM in the
  memory map) and runs each core from real mode through protected mode
  into long mode with the first core's `CR3`, `CR4`, `EFER` and `CR0`,
  the kernel's GDT, a stack of 64 KiB and an IDT of its own. INIT and
  two SIPIs start one core after the other; a core that does not
  answer within 200 ms is left out. The boot log says `smp: 4 cpus`
  or why there is only one. Without an APIC, with page tables above
  4 GiB, with `0x8000` taken or with one core the kernel stays the
  single-core scheduler of M34.
- **A process moves to the core whose code it needs.** The first core
  hands a ready process to an idle core only when the process's next
  instruction is its own code (its saved `rip` lies in its region); a
  process saved inside a service stays with the first core. The four
  ways into the kernel point at gates. On the first core a gate jumps
  to the kernel as before. On another core it saves the process at the
  gate's start and gives it back: the first core then enters it at the
  gate, which now jumps to the service on the first core. Blocking
  services keep working unchanged, and every service runs where all
  the kernel's data lives. After the service the process runs on in
  the first core's slice; at the end of that slice the next round
  hands it to a core again.
- **One mailbox per core instead of rings.** Each core has a `Core`
  record: the registers of the process it runs, the region for its
  checks, why it came back, its ticks, a stop flag, and two sequence
  numbers. The first core writes the process and raises `go`, the core
  answers by raising `done`; one writer per field on each side, x86's
  ordered stores, and no lock instruction. An interprocessor interrupt
  wakes the other side (vector 52 to a core, 51 to the first core).
  A one-entry mailbox per core does what the roadmap's rings were for,
  without a queue that several cores take from at once.
- **The type checker draws the line: the context `core`.** Code that
  runs on the other cores is `in core`. A `core` procedure calls only
  `core` procedures and `any` procedures that are *core-safe*, names
  only statics declared `in core` (`static core_slots : [Core; 8] in
  core`), and calls through a procedure value only when its type is
  `in core`. An `any` procedure is core-safe when it names no static
  outside `in core`, calls through no procedure value, and calls only
  core-safe procedures; the checker works this out over the whole
  program and names the static or the call that breaks it. Nothing
  but `core` code calls `core` procedures; the cores reach them
  through the trampoline and their own interrupt entries, which are
  `asm proc`s. The first core's code may read and write the `in core`
  statics: they are the mailboxes. Both compilers, the seed and the
  one in `kernel/tamxl/`, check the same rules.
- **Interrupts on a core** go through the cores' IDT: its entries are
  stubs that save the registers in an `IrqFrame` and call
  `core_trap` (`in core`). The APIC timer at 100 Hz counts the
  process's ticks and preempts it after its slice when it runs its own
  code; a fault in its own code ends it with the fault line as on the
  first core; vector 52 checks the stop flag that `kill` raises; a
  fault in the core's own code stops the core, which the first core
  reports once and stops using.
- **`top` and `ps`.** `top` shows a line with every core's share of
  the last second, `cpu0` being the processes run on the first core;
  `ps` adds the core a process runs on, or last ran on beyond the first. `selftest: smp` hands each core
  a small kernel procedure that reports the core's index, and checks
  every answer.
- **Kernel tests on a core.** `start -t <file>` (admins) compiles a
  program unrestricted, as `test` does, and starts it as a process;
  `scripts/dev-test.ps1` starts the fuzz tests of M29 that way, so they
  run on a core beside the kernel – those that fit a process region of
  6 MiB: the network's does, the web server's (106 MB with the embedded
  page and its buffers) and SSH's (9 MB) do not and stay with `test`.
  `test` itself stays on the first core, since other kernel tests drive
  hardware through their hooks.
- **The container** gets `TAMXOS_SMP`, handed to QEMU's `-smp`: 4 in
  the Compose file and on `tamxos-next`, 1 when `run-qemu.sh` runs
  without it.

## Consequences

- A program that computes runs on another core while the shell, SSH
  and the desktop answer on the first one; four busy programs on a
  four-core machine leave the first core free.
- A service costs two switches and an interprocessor interrupt more
  when it is called from another core; programs that call services
  all the time end up running mostly on the first core, as before.
- The kernel itself stays single-threaded: no lock, no atomic
  instruction, no change to any driver.
- The `core` context is a new context and a new static label in both
  compilers; `asm proc`s stay unchecked, as before.
- A program compiled with `start -t` carries its own copy of the
  kernel's statics, so a fuzz test on a core touches nothing the first
  core uses; one that drives hardware would, which is why `test` stays
  where it is.
