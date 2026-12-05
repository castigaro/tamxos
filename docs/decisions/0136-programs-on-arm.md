# ADR 0136 – Programs on ARM at EL1, a RAM disk without a disk, and a login on the serial console

Status: accepted (1.10.1)

## Context

After M89a the ARM kernel is the portable kernel, but a process that
is entered ends at once, and the gates have no address (ADR 0135).
Roadmap 8 planned programs at EL0. Several things stood in the way:
- **The privilege of programs:** on x86, programs run in ring 0 with the
  kernel's selectors (ADR 0049, ADR 0064). The compiler's sandbox keeps
  them inside their window, and the gates are plain calls into the
  kernel. EL0 would need user pages, other gates and other faults, for
  no protection that x86 has.
- **The windows** lie at `0xFFFF800000000000`. aarch64 translates that
  upper half through TTBR1_EL1, which the loader of M88b leaves off.
- **Storage:** without PCI before M90, the ARM machine has no disk, so
  `start` answers "no file system", and nothing can bring a program
  onto the machine.
- **Alignment:** `Process` is 6748 bytes long and `Core` 267. In their
  tables every second entry puts the words that atomics reach off their
  8-byte boundary, and AArch64's exclusive loads fault there. x86 does
  not mind.
- **The UART:** the receive handler emptied the FIFO first and cleared
  the interrupt after. A byte that arrived in between lost its
  interrupt, and QEMU's PL011 has no receive timeout that raises it
  again. A long line could then stop the console for good.

## Decision

- **Programs run at EL1 on SP_EL0** (EL1t), as on x86 in ring 0. The
  kernel runs on SP_EL1, so a program's exceptions come through the
  first four entries of the vectors and save their frame on the kernel's
  stack.
  - The vectors save SP_EL0 as the frame's `sp` for those entries. A
    return to EL1t restores SP_EL0 and pops the frame; a return to EL1h
    takes `sp` from the frame, as before.
  - `arch_enter` saves x29 and x30 and the kernel stack in `proc_ctx`.
    It masks interrupts, loads the context's SP_EL0, PC, SPSR and x0 to
    x30, and enters with `eret`.
  - Every way back switches to SP_EL1 with `msr spsel, #1`, takes the
    kernel stack from `proc_ctx` and jumps to `arch_enter`'s return.
    The ways back are the return gate, the trap gate (`sys_trap`, the
    address in x0, the return in x30), the index gate, `arch_leave`,
    `arch_yield` and `arch_away`.
  - The index gate moves the four words the failed check pushed, 16
    bytes apart, into an `IndexFault` at the stack pointer.
  - The call and write gates jump on to `proc_service` and `proc_write`
    with the program's stack and x30.
  - The asm reaches statics through `dq` words beside its code.
  - `arch_run_call` runs a `run` program on SP_EL0 the same way, with
    `run_trap` and `run_index_trap`.
- **Faults and slices:** `a64_exception` gives a synchronous exception
  at EL1 to `a64_recover` (`proc_recover`) after the expected traps. An
  IRQ of the timer also goes to `a64_watchdog` (`proc_watchdog`), with
  the frame. The timer now runs in ten steps per tick at 1 kHz, so a
  slice ends after a step, as on x86. Steps an emulator delivers late
  are counted, so the ticks keep the counter's time.
- **The FP state:** CPACR_EL1.FPEN opens floating point at boot.
  `arch_fpu_load` and `arch_fpu_save` move q0 to q31, FPCR and FPSR,
  and `arch_fpu_reset` clears FPCR and FPSR for a run program.
- **The upper half:** `a64_upper_half` points TTBR1 at TTBR0's tables
  and sets TCR's T1SZ, caching and 4 KiB granule like TTBR0's.
  `arch_mmu_load` loads both. The kernel's tables index bits 47:39 as on
  x86, so one root serves both halves.
- **The code:** `run_load_into` checks and generates for `run_target`,
  which the boot of aarch64 sets to `TARGET_AARCH64`. After the load,
  the new name `arch_code_sync` cleans the data cache and drops the
  instruction cache over the code, line by line at CTR_EL0's sizes.
  On x86 and in the stand-ins it does nothing.
- **A RAM disk without a disk** (`kernel/ramdisk.tmxl`, portable): a
  machine without a root disk keeps its files on a RAM disk of an
  eighth of its memory, at most 256 MiB.
  - Its blocks of 4 KiB take a frame on their first write; the others
    read as zeros, so TamFS formats it as blank.
  - The boot says `kernel: files on a RAM disk of N MiB, gone at power
    off`; nothing is kept.
  - This holds on x86 too, where a diskless boot had no file system.
- **`append <name> <text>`:** the shell adds the text and a line end to
  a file, creating it with its directories. Its text keeps double quotes
  as typed, so a program can be written line by line over a terminal.
- **A login on the serial console:** while tam has a password, the
  console asks for `login: ` and `password: ` (without echo), checks
  them with `users_check_password` and opens that user's session.
  - An unknown name costs the same PBKDF2 run and fails.
  - Ctrl+C starts over.
  - The refusal of M89a is gone. A password set with `passwd` on the RAM
    disk can no longer lock the console.
- **Alignment:** `Process` and `Core` end in padding to a multiple of 8
  bytes. The host test `align_test` keeps every record whose words
  atomics reach at such a size.
- **The UART** clears its receive interrupt before it empties the FIFO.

## Consequences

- Programs start, run, take slices, fault, wait and end on ARM as on
  x86: `start`, `run`, `log`, `ps`, `kill`, threads, floating point and
  pages on demand.
- The roadmap's "programs at EL0" becomes EL1 on SP_EL0. Programs keep
  the protection of the sandbox and their window, as on x86.
- One core still: the gates go straight to the first core's entries.
  The cores' mailbox comes with M89c.
- A diskless x86 machine has a file system now, in RAM.
- Tests:
  - `ramdisk_test` and `align_test` (portable);
  - `serterm_test` 7 to 10 for the login;
  - `shell_test` 23 for `append`;
  - `arm-boot-test` writes `hello`, `floats`, `par` and four small
    programs onto the RAM disk with `append`. It then checks `start`,
    `log`, `run`, four threads with floating point, four threads under
    one lock, a division by zero, a failed index check, a pointer far
    outside, the timeout of `run`, a spinning program while the shell
    answers, and `kill`.
