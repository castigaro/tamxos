# ADR 0135 – The kernel on ARM, the serial console as the shell's terminal, and asm procedures that name nothing

Status: accepted (1.10.0)

## Context

After M88c the ARM kernel has its own `kmain` and a small serial shell
(ADR 0134). The portable kernel, with `main.tmxl` and the kernel's
shell, already checks for aarch64 with the stand-ins of
`kernel/arch/test/`, and the seed builds it for aarch64. Four things
kept it from running on ARM:
- **The entry:** the loader hands over the device tree's address in x0,
  where `main.tmxl`'s `kmain` takes a `BootInfo`.
- **The arch names:** the aarch64 layer has about 30 of the more than
  120 names the kernel calls. The others either have no hardware before
  M90 (ports, PCI configuration through ports, MSI, PS/2, firmware boot
  entries, host files, a random instruction), belong to processes
  (M89b) or belong to the cores (M89c).
- **The console:** on x86 the shell's terminals are the screen, SSH and
  the web desktop. The serial port is only a log. On ARM before M90 the
  serial port is the only way in.
- **The checker:** code on the other cores, workers and domains may not
  call an `asm proc`, since asm may touch any static. x86 reaches what
  such code needs through `cpu` intrinsics (`rdtsc`, `rdmsr`, `cr3`).
  aarch64 has none: the TLB, the counter and the core word need system
  instructions in `asm proc` bodies, and portable code on the cores
  calls `arch_tlb_flush`, `arch_us` and `arch_core_word`.

M89 is split into three sub-rounds, as M88 was:
1. M89a: the portable kernel on ARM with its shell on the serial
   console.
2. M89b: programs at EL0, the gates, the FP state, pages on demand.
3. M89c: more cores through PSCI.

## Decision

- **The entry:** `arch_boot_start(handed: @BootInfo) -> @BootInfo` turns
  what the loader handed over into the BootInfo that `kmain` uses.
  - On x86 it sets the GS base and returns `handed`.
  - On aarch64 it installs the vectors and opens the device tree at the
    handed address. It points the console at the PL011 of `stdout-path`
    and returns a BootInfo made from the tree. Without a tree it returns
    `handed`, and `kmain` halts at its magic.
  - The aarch64 `kmain` and its serial shell are gone. The ARM kernel's
    root uses `main.tmxl`, `kernel/arch/a64/kernel.tmxl` and its
    `boot.tmxl`, like the x86 root.
- **The provider:** `kernel/arch/a64/kernel.tmxl` is the aarch64 layer
  with `switch.tmxl`, `cores.tmxl` and `kernel/virt/none.tmxl`, since the
  hypervisor stays x86. The layer gains:
  - `ctx.tmxl`: `ProcCtx` (x0 to x30, SP_EL0, the PC and the SPSR), the
    `arch_ctx_*` names over it, and the `arch_frame_*` names over the
    `IrqFrame`. `arch_frame_vector` gives the exception class of a
    synchronous exception, and 0x100 plus the entry's number for any
    other.
  - `fpu.tmxl`: areas of 528 bytes (q0 to q31, FPCR, FPSR).
  - `rtc.tmxl`: the PL031 of the tree as `arch_clock_read`.
  - `absent.tmxl`: what the `virt` machine lacks before M90.
  - Until M89b, `switch.tmxl` ends an entered process at once as a fault,
    and the gates have no address. Until M89c, `cores.tmxl` starts no
    core.
- **The boot steps** of `kernel/arch/a64/boot.tmxl`:
  - `arch_boot_tables`: the tree, the UART, the vectors and the memory.
  - `arch_boot_firmware`: the board and the first core, PSCI and the
    clock.
  - `arch_boot_interrupts`: the GIC, the timer and the UART's receive
    interrupt. Then the serial console, then interrupts on.
  - `arch_sleep` waits in `wfi` with interrupts masked and unmasks
    after, since `wfi` wakes on a pending interrupt even while they are
    masked.
  - `arch_selftest`: `vectors`, `nx`, `gic` and `timer`, as in M88c.
  - `BOOT_FIRMWARE_DT` moves to `boot_info.tmxl`. `kmain` prints
    `kernel: firmware device tree`, and `machine` answers `firmware:
    device tree`.
- **The serial console** (`kernel/serterm.tmxl`, portable): a machine
  whose console is the serial port calls `serterm_listen(read)` at boot.
  - The main loop's `serterm_poll` opens a session as tam on its first
    call, feeds it the received bytes and steps its job. After `exit` or
    `logout` it opens a fresh session.
  - The shell's output goes straight to the port, past the boot log.
  - While tam has a password, no session opens, and the console says so
    once. A login on the serial console comes when a password can exist
    there, with the keys through fw_cfg in M90.
  - On x86 nothing calls `serterm_listen`, so nothing changes there.
  - The shell now writes the end of a command line before it runs the
    command, so what the command logs starts on a line of its own.
- **asm procedures that name nothing:** an `asm proc` whose body names
  no static and no procedure of the program is core-safe, worker-safe
  and callable from every domain, like an intrinsic. Both checkers find
  the names with the word scan they already use for frozen statics.
  - A body that names one keeps the old reason, "it is an asm
    procedure".
  - The rule only accepts more programs and changes no code, so the
    running kernel builds the new x86 kernel and needs no bootstrap.
  - The aarch64 timer's frequency becomes `in core`, its ticks and rate
    `shared`, and the clock's base `shared`.
- **Selftests without PCI:** a machine without a PCI device skips `pci`,
  `nic`, `disk` and `fs` ("no pci") instead of failing them. x86 always
  has PCI, so nothing changes there.

## Consequences

- The ARM kernel is the portable kernel. It boots in QEMU to the
  kernel's shell on the serial console in about 2 s: no disk, no
  network, one core. `version`, `mem`, `machine` and `date` (from the
  PL031) answer as on x86.
- `start` on ARM ends the program at once as a fault until M89b. The
  compiler still generates x86 code for programs.
- The fourth copy of the version (`A64_SHELL_VERSION`) is gone.
- The ARM kernel is 3.7 MB, as large as the x86 one, so
  `selfhost-test` builds two full kernels on TamXOs. Its `adrp` and
  `add` pairs need more than the 65536 fixups of `gen.tmxl`, so the
  table grows to 131072 (3 MiB). As CONTRIBUTING asks of a raised table,
  the round deploys with `-Bootstrap` and publishes a new bootstrap
  release.
- Tests:
  - `serterm_test` (portable): the session, CR LF, a fresh session after
    `exit`, the refusal while tam has a password;
  - the asm rule in `sema_tests`, `domain_tests` and `thread_tests` of
    the seed and in `check_test` 4415, 4419, 4833, 4839, 4914 and 4950;
  - `arm-boot-test` checks the boot lines and the selftests in all three
    starts. In the first start it drives the kernel's shell through
    `help`, `uptime`, `date`, the editing keys, `exit`, `reboot` and
    `poweroff`.
