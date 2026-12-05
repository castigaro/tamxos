# ADR 0134 – Exception vectors, the GIC, the timer and a serial shell on ARM

Status: accepted (1.9.2)

## Context

After M88b the ARM kernel runs on its own page tables, but it has no
exception vectors, no interrupts and no input:
- A fault or a `brk` jumps through a VBAR_EL1 that nobody set.
- `handler` is an x86 construct: the compiler emits an entry stub per IDT
  vector. AArch64 takes every exception through one table at VBAR_EL1,
  16 entries of 128 bytes on a 2 KiB boundary.
- The code generators assembled an `asm proc` body at origin 0, so
  `align` counted from the procedure's start, which lies only on a
  4-byte boundary.
- QEMU's `virt` machine and the Pi 400 both have a GICv2 (the Pi's
  GIC-400), the generic timer and a PL011. QEMU offers PSCI through the
  conduit the device tree's `psci` node names: `smc` when entered at
  EL2, `hvc` at EL1.
- The kernel's shell (`kernel/shell.tmxl`) reaches the file system, the
  network, processes and users. None of them runs on ARM before M89 and
  M90.

## Decision

- **Origin of asm bodies:** the aarch64 code generators of both
  compilers assemble an `asm proc` body at its offset in the code, so
  `align` counts from the code's start, which lies on the image's 4 KiB
  boundary.
  - x86 keeps origin 0, and the checkers still assemble every body at 0
    for its errors.
  - No bootstrap is needed: x86 code does not change, and the new kernel
    builds aarch64 images itself.
- **Vectors** (`kernel/arch/a64/vectors.tmxl`): an `asm proc` holds the
  table after `align 2048`.
  - Every entry reserves an `IrqFrame` of 304 bytes, saves x0 and x1,
    puts its number in x0 and branches to a common path.
  - The common path saves x2 to x30, the interrupted stack pointer, ELR,
    SPSR, ESR and FAR, and calls `a64_exception` with the frame. It then
    restores everything, the stack pointer from the frame, and returns
    with `eret`.
  - `a64_exception` gives an IRQ at EL1 to the GIC. A synchronous
    exception at EL1 resumes when it is a `brk` (after the instruction)
    or a fault the nx self-test expects. Anything else is reported with
    every register, then the kernel halts.
  - `handler` stays x86-64 only.
- **GIC** (`gic.tmxl`): the node compatible with `arm,gic-400` or
  `arm,cortex-a15-gic`, its distributor in `reg` 0 and its CPU interface
  in `reg` 1.
  - At start every interrupt is off and not pending, with priority 0xA0.
    The SPIs go to the first core, and the priority mask is 0xF0.
  - On aarch64 `arch_irq_attach(vector, p)` takes a GIC number below
    256.
  - `a64_gic_enable(id, edge)` turns a number on.
  - `a64_gic_take` acknowledges an interrupt, calls what is attached,
    ends it and counts it.
- **Interrupts in the tree:** the portable `fdt_irq(node, i, edge)`
  reads entry i of `interrupts` in three cells. SPI n becomes 32 + n,
  PPI n becomes 16 + n, and `edge` tells whether it is edge-triggered.
- **Timer** (`timer.tmxl`):
  - `arch_cycles` reads CNTVCT_EL0; the loader sets CNTVOFF_EL2 to 0.
  - `arch_us`, `arch_since` and `arch_cycles_per_ms` come from
    CNTFRQ_EL0.
  - The virtual timer ticks at 100 Hz through the tree timer's third
    interrupt (PPI 11, number 27) for `arch_ticks` and `arch_tick_hz`.
    Each tick arms CVAL one step after the last deadline, so the ticks
    do not drift.
- **Input** (`uart.tmxl`): the PL011's receive and receive-timeout
  interrupts, at the number its node names, fill a ring of 256 bytes.
  Without the GIC the shell polls the FIFO.
- **Power** (`psci.tmxl`): `arch_reset` calls SYSTEM_RESET and
  `arch_power_off` calls SYSTEM_OFF, through `hvc` or `smc` as the
  node's `method` says. Without PSCI both return.
- **The serial shell** (`shell.tmxl`):
  - A line editor: printable bytes echo; delete and backspace erase;
    Ctrl+C drops the line; CR or LF runs it, CR LF once; escape
    sequences are skipped.
  - The commands `help`, `version`, `uptime`, `ticks`, `mem`, `machine`,
    `irq`, `echo`, `clear`, `reboot` and `poweroff`. They answer in the
    formats of `kernel/shell.tmxl`, with its banner and prompt.
  - `A64_SHELL_VERSION` is a fourth copy of the version, and
    `arm-boot-test` checks it against `kernel/main.tmxl`.
  - `main.tmxl` and the kernel's shell join when processes run on ARM
    (M89), not with M88c as ADR 0132 expected.
- **The boot:**
  1. The vectors go in right after the UART, so a fault during the boot
     is reported.
  2. After the paging self-test come `vectors` (a `brk`) and `nx`. `nx`
     needs two faults: a fetch from a fresh frame that holds `ret`, and a
     store to the boot stub. It also checks the tables as in M88b.
  3. PSCI, then the GIC (`gic`), then the timer and the UART's
     interrupt.
  4. Interrupts on, then `timer` (two ticks within a second of the
     counter), the SELFTEST line and the shell.
  5. The shell's loop sleeps in `wfi` between checks with interrupts
     masked.

## Consequences

- TamXOs on ARM boots to a shell on the serial console in QEMU; M88 is
  reached.
- A fault in the ARM kernel shows its registers instead of hanging. The
  nx self-test proves the rights by faults, as it does on x86.
- The entries from a lower EL report and halt. M89 brings:
  - programs at EL0 with frames of their own (SP_EL0) and the FP state;
  - the access-flag faults that the swap's clock needs;
  - more cores through PSCI's CPU_ON, with the GIC's banks per core.
- The Pi's GIC-400 is the same GICv2; its timer, UART and PSCI-less
  restart come from its device tree with M91.
- Tests:
  - `shell_test` in `kernel/arch/a64/tests/`, on both targets;
  - the interrupts in `fdt_test`;
  - the seed test `asm_bodies_align_from_the_code_start`;
  - `arm-boot-test` drives the shell over QEMU's serial port, as a TCP
    server, in all three starts. `poweroff` ends every start, and the
    first start also reboots.
