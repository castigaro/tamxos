# M89 – Processes and cores on ARM (from 1.10.0)

The sixth round of [roadmap 8](../roadmap8.md) brings the portable
kernel to ARM, then programs and more cores. It has three sub-rounds:

- M89a brings `main.tmxl` and the kernel's shell on the serial console
  (ADR 0135).
- M89b brings programs at EL1 on SP_EL0 as in ring 0 on x86, the gates,
  the FP state, a RAM disk on a machine without a disk, `append` and a
  login on the serial console (ADR 0136).
- M89c brings more cores through PSCI (ADR 0137).

## M89a – The kernel on ARM and the serial console (1.10.0)

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/a64/root.tmxl` | the root: `main.tmxl`, `kernel.tmxl` and `boot.tmxl`, like the x86 root |
| `kernel/arch/a64/kernel.tmxl` | the provider for the whole kernel: the layer, the switch, the cores and `kernel/virt/none.tmxl` |
| `kernel/arch/a64/arch.tmxl` | the layer of M88 with `ctx.tmxl`, `fpu.tmxl`, `rtc.tmxl` and `absent.tmxl` |
| `kernel/arch/a64/ctx.tmxl` | `ProcCtx`, the `arch_ctx_*` and `arch_frame_*` names, the `ARCH_TRAP_*` kinds |
| `kernel/arch/a64/fpu.tmxl` | `ARCH_FPU_BYTES` (528) and the FP names, which change nothing before M89b |
| `kernel/arch/a64/rtc.tmxl` | the PL031 behind `arch_clock_read` |
| `kernel/arch/a64/absent.tmxl` | what the `virt` machine lacks before M90 (M90a, ADR 0138, keeps only what aarch64 lacks) |
| `kernel/arch/a64/switch.tmxl`, `cores.tmxl` | the switch to processes and the cores, until M89b and M89c |
| `kernel/arch/a64/boot.tmxl` | the steps of the boot that `kmain` calls, `arch_sleep`, the selftests |
| `kernel/serterm.tmxl` | the kernel's shell on the serial port where that port is the console |
| `kernel/main.tmxl` | `arch_boot_start` with the handed value, the firmware line, `serterm_poll`, the selftests without PCI |
| `seed/src/lang/sema.rs`, `kernel/tamxl/check.tmxl` | the rule for `asm proc` bodies that name nothing |

### The entry

The loader calls the kernel's entry with the device tree's address in
x0, and the boot stub hands it to `kmain` as its argument (M88a). On
x86 that argument is the BootInfo that stage 2 or the UEFI loader
wrote. `kmain` therefore begins with `info = arch_boot_start(handed)`:

| Target | `arch_boot_start(handed)` |
| --- | --- |
| x86 | sets the GS base and returns `handed` |
| aarch64 | core word 0, the vectors, `fdt_open` at the handed address, the PL011 of `stdout-path` as the console, then `fdt_boot_info` into a static BootInfo, which it returns |
| stand-ins | returns `handed` |

Without a tree, or with a tree that names no memory, the aarch64 step
returns `handed`, and `kmain` halts at its magic.

### The boot steps on aarch64

| Step | Does |
| --- | --- |
| `arch_boot_tables` | prints the tree, the UART, the vectors (on a 2 KiB boundary) and every memory entry |
| `arch_boot_firmware` | prints the board's `model`, the first core's `compatible` and MIDR; takes PSCI's conduit from the `psci` node and the PL031 from the node compatible with `arm,pl031` |
| `arch_boot_runtime` | nothing |
| `arch_boot_interrupts` | the GIC, the timer, the UART's receive interrupt, `serterm_listen(a64_uart_read)`, then interrupts on |
| `arch_boot_procs`, `arch_boot_pci`, `arch_boot_cores` | nothing before M89b, M90 and M89c |
| `arch_selftest` | `vectors` (a `brk`), `nx`, `gic`, `timer` and `serror` (1.25.1) |

`arch_sleep` is `wfi` followed by `msr daifclr, #3`. The main loop masks
interrupts before it checks for work, and `wfi` wakes on a pending
interrupt even while interrupts are masked. Unmasking then takes it, so
no interrupt is lost between the check and the wait.

The boot on QEMU with 2 GiB at EL2:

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

- `smp` is skipped ("not started") until M89c.
- `pci`, `nic`, `disk` and `fs` are skipped ("no pci"): `selftest_run`
  skips them on a machine without a PCI device. x86 always has PCI.
- `link` and `icmp` are skipped without DHCP, as on x86.

### The aarch64 layer for the whole kernel

| Names | On aarch64 |
| --- | --- |
| `arch_ctx_call`, `_call_arg` | a context that calls pc with `back` in x30 and the stack 16-byte aligned; one argument lies in the 16 bytes at the stack pointer, where a TamXL callee finds its only parameter |
| `arch_ctx_gate_arg(c, k)` | argument k of the four of a `sys.call`, 16 bytes each, the last at the stack pointer |
| `arch_ctx_return(c, v)` | x0 = v, the PC from x30; the caller drops its arguments |
| `arch_frame_pc`, `_error`, `_fault_addr` | ELR; ESR for a synchronous exception; FAR for an instruction or data abort |
| `arch_frame_vector` | the exception class for a synchronous exception, 0x100 plus the entry's number for any other |
| `arch_frame_missing` | an abort with a translation fault |
| `arch_frame_resume(f, sp, pc)` | ELR, the stack pointer and SPSR for EL1 on SP_EL1 with interrupts unmasked |
| `arch_clock_read` | the PL031's data register, 0 without the clock |
| `arch_io_*`, `arch_pci_cfg_*` | absent: reads give all ones, writes are lost |
| `arch_msi_*`, `arch_irq_line_on`, `arch_input_*`, `arch_kbd_*`, `arch_mouse_*`, `arch_boot_entry_*`, `arch_host_*`, `arch_entropy*` | absent |
| `arch_enter` | ends the process at once as a fault (`proc_why`), until M89b |
| `arch_gate_*`, `arch_run_call` | 0, until M89b |
| `arch_core_*`, `arch_fault_now` | no core beyond the first, until M89c |

### asm procedures that name nothing

Code on the other cores (`core`), workers and domains may not call an
`asm proc` (ADR 0052, ADR 0066, ADR 0069), since asm may touch any
static. x86 reaches what that code needs through `cpu` intrinsics, but
aarch64 needs system instructions: `tlbi` for `arch_tlb_flush`, CNTVCT
for `arch_us`, TPIDR_EL1 for `arch_core_word`.

Both checkers now split an asm body into words, as they already do to
find frozen statics. A body in which no word names a static or a
procedure of the program reaches no state of the program, so it is
core-safe, worker-safe and callable from every domain, like an
intrinsic. A body that names one keeps the reason "it is an asm
procedure". The rule changes no code. The running kernel builds the new
x86 kernel unchanged, so no bootstrap is needed.

The statics such calls reach became core-visible (`a64_cnt_freq in
core`) or shared (`a64_ticks`, `a64_tick_hz`, `pl031_base`).

### The serial console

`kernel/serterm.tmxl` is portable. A machine whose console is the
serial port calls `serterm_listen(read)` at boot, with `read` taking
one received byte.

| State | `serterm_poll` |
| --- | --- |
| off | does nothing; x86 never leaves it |
| listening | opens a session: as tam with the banner and the prompt, or, while tam has a password, the refusal |
| open | feeds every received byte to the shell, steps its job, opens a fresh session after `exit` or `logout` |
| refused | drops what arrives |

- The shell runs pumped, as over SSH. Its output goes straight to
  `arch_serial_out`, past the boot log.
- The refusal reads `serial: tam has a password, so the serial console
  opens no session; log in over SSH`. Without a disk, only TAMXOS_PASSWORD
  through fw_cfg can give tam a password, and fw_cfg comes with M90,
  together with a login on the serial console.
- `shell_end_line` writes the line's end before it runs the command, so
  a line the command logs, such as `kernel: power off requested by tam`,
  starts on a line of its own.

### Limits

- `start` ends the program at once as a fault. The compiler still
  generates x86 code for programs (M89b).
- One core, no disk, no network, no screen and no keys (M89c, M90).
- The ARM kernel is 3.7 MB, with 95 MiB of statics after it. Its
  `adrp` and `add` pairs need more than 65536 fixups, so the table
  `g_fix` of `kernel/tamxl/gen.tmxl` holds 131072; on TamXOs the build
  of `tamxos-arm.toml` answered `too many fixups` before.

### Tests

- `serterm_test` (`kernel/tests/`, on both targets):
  - case 1: nothing happens before `serterm_listen`;
  - cases 2 and 3: the first poll opens a session as tam;
  - cases 4 and 5: a line, and CR LF runs once;
  - case 6: `exit` opens a fresh session;
  - cases 7 and 8: while tam has a password, no session opens and what
    arrives is dropped.
  Without the fresh session after `exit` it fails with 6.
- The asm rule:
  - in the seed: `core_asm_procedures_and_the_restricted_mode`,
    `any_procedures_carry_what_they_reach`,
    `workers_reach_only_shared_and_guarded_statics`;
  - in `check_test`: 4415, 4419, 4833, 4839, 4914 and 4950.
  With every asm body treated as naming something, the three seed tests
  fail and `check_test` fails with 4419.
- `arm-boot-test` in all three starts:
  - it checks every boot line above, the vectors on a 2 KiB boundary,
    the 13 selftests that pass and the 7 that are skipped;
  - it runs `version`, `machine` (`firmware: device tree`, one core),
    `mem` and `whoami`.
  The first start also runs `help`, `uptime` twice, `ticks`, `date`
  against the host's UTC date, `echo`, an unknown command, delete, the
  arrow up, `ls`, `exit` and `reboot`. Every start ends with `poweroff`.
  Without `serterm_listen` no prompt comes, and the test fails.

## M89b – Programs on ARM (1.10.1)

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/a64/switch.tmxl` | `arch_enter`, the gates, the ways back, `arch_yield`, `arch_away`, `arch_run_call` and the run traps |
| `kernel/arch/a64/vectors.tmxl` | SP_EL0 in the frame of the first four entries, the return to EL1t, `a64_recover` and `a64_watchdog` |
| `kernel/arch/a64/fpu.tmxl` | FPEN, the loads and saves of q0 to q31, FPCR and FPSR |
| `kernel/arch/a64/mmu.tmxl` | `a64_upper_half`, TTBR1 in `arch_mmu_load`, `arch_code_sync` |
| `kernel/arch/a64/timer.tmxl` | ten steps per tick, late steps counted |
| `kernel/arch/a64/uart.tmxl` | the interrupt cleared before the FIFO is emptied |
| `kernel/arch/a64/boot.tmxl` | `a64_upper_half` in `arch_boot_tables`, the hooks and `run_target` in `arch_boot_procs` |
| `kernel/ramdisk.tmxl`, `kernel/main.tmxl` | the RAM disk of a machine without a disk |
| `kernel/shell.tmxl` | `append` |
| `kernel/serterm.tmxl` | the login |
| `kernel/tamxl/run.tmxl` | `run_target`, `arch_code_sync` after a load |
| `kernel/proc.tmxl`, `kernel/smp.tmxl` | the padding of `Process` and `Core` |

### Programs at EL1 on SP_EL0

x86 runs programs in ring 0 (ADR 0049, ADR 0064), and so does aarch64,
at EL1 on SP_EL0:

| Mode | Stack | Runs |
| --- | --- | --- |
| EL1h | SP_EL1 | the kernel, the exception handlers |
| EL1t | SP_EL0 | a process, the services it calls through the gates, a `run` program |

An exception while a program runs comes through entries 0 to 3 of the
vectors and builds its frame on SP_EL1, the kernel's stack, below what
`arch_enter` saved.

| Frame from | `sp` in the frame | Return |
| --- | --- | --- |
| entries 0 to 3 (EL1t) | SP_EL0 | to EL1t: SP_EL0 from `sp`, the frame popped |
| entries 4 to 7 (EL1h) | the stack above the frame | to EL1h: the stack pointer from `sp` |

`arch_frame_resume` sets SPSR to EL1h, so a preempted or faulting
program's frame returns into the kernel at `proc_ctx.recover_rip` on
`proc_ctx.kernel_rsp`.

### The switch

`ProcCtx` holds x0 to x30 at 0 to 240, SP_EL0 at 248, the PC at 256 and
the SPSR at 264. A fresh context has SPSR 4 (EL1t, interrupts unmasked),
x30 = `arch_gate_return()` and its stack 16-byte aligned. One argument
lies in the 16 bytes at the stack pointer.

`arch_enter(c)`:
1. Saves x29 and x30 on the kernel stack and keeps the stack and `.back`
   in `proc_ctx`.
2. Masks interrupts, so that nothing overwrites ELR and SPSR.
3. Loads SP_EL0, ELR and SPSR, then x2 to x30, then x0 and x1.
4. `eret`.

Every way back ends the same way: `msr spsel, #1`, the kernel stack from
`proc_ctx`, a jump to `.back`.

| Way | Keeps | `proc_why` |
| --- | --- | --- |
| return gate | x0 in `proc_ret` | 1 |
| trap gate (`sys_trap`) | the address from x0 in `proc_ret`, x30 in `proc_trap_rip` | 3 |
| index gate (`sys_index`) | the four pushed words, moved together into an `IndexFault` at the stack pointer, whose address goes to `proc_ret` | 9 |
| `arch_leave(why)` | — | why |
| `arch_yield` | x29, the stack and x30 as the PC in the current context | 4 |
| `arch_away` | the program's x29 and return address from `proc_service`'s frame, the stack above it, the call gate as the PC | 10 |

The call and write gates jump to `proc_service` and `proc_write`
through their static entries, with the program's arguments on its stack
and its return address in x30. An asm body reaches a static through a
`dq` word beside its code and `ldr` of that word, since the aarch64
dialect has no low-12 operand for `add`.

`arch_run_call(entry)` keeps x29, x30 and the kernel stack in `run_ctx`,
puts `run_ctx.stack_top` into SP_EL0, switches with `msr spsel, #0`,
calls the entry and switches back. `run_trap` and `run_index_trap`
record the outcome and jump to the recovery path.

### Faults, slices and floating point

- `a64_exception` takes a synchronous exception at EL1 in this order:
  the expected traps of the selftests, then `a64_recover`, which the boot
  points at `proc_recover`. A fault in a program's own code ends it, and
  a missing page of its window is filled.
- An IRQ at EL1 goes to the GIC. When it was the timer, `a64_watchdog`
  (`proc_watchdog`) gets the frame too.
- The kernel keeps SErrors masked, and a program runs with them
  unmasked. A bus error that a driver's access left pending is taken
  when the core next enters a program and halts the kernel there, far
  from its cause. The selftest `serror` unmasks them on the first core
  for a moment after a barrier: a pending one is counted, its syndrome
  printed (`kernel: a bus error was pending, esr …`) and the check fails
  (1.25.1).
- The timer steps at 1 kHz, and every tenth step is a tick of
  `arch_ticks`, so a slice ends after its second step of 1 ms, as on
  x86. A step that comes late counts every deadline that passed.
- `a64_fpu_enable` sets CPACR_EL1.FPEN at boot. An area of 528 bytes
  holds q0 to q31 and then FPCR and FPSR, and `arch_fpu_reset` clears
  FPCR and FPSR.

### The upper half and the code

- The windows lie from `0xFFFF800000000000`, which aarch64 translates
  through TTBR1. `a64_upper_half` loads TTBR1 with TTBR0's root and
  sets TCR's T1SZ, IRGN1, ORGN1 and SH1 from the fields of TTBR0, TG1 to
  4 KiB and EPD1 to 0.
- The kernel's tables index bits 47:39 as x86 does, so entry 256 of the
  one root holds the windows for both halves. `arch_mmu_load` loads
  both TTBRs.
- `run_load_into` checks and generates for `run_target`, which
  `arch_boot_procs` sets to aarch64, and calls `arch_code_sync(base,
  blob)` after the load. On aarch64 that is `dc cvau` and `ic ivau` over
  the code at the line sizes of CTR_EL0, with the barriers.

### The RAM disk

`kernel_ram_disk` runs where the boot finds no root disk, on every
machine:
- An eighth of the usable memory, at most 256 MiB, in blocks of 4 KiB.
  The table of the blocks comes from `smp_room`.
- A block takes a frame on its first write (owner `PMM_OWN_PROGRAM`,
  above the admins' reserve), zeroed. A block not yet written reads as
  zeros.
- `ramdisk_use` points `blk_read` and `blk_write` at the disk, then
  `fs_format` formats it, and the boot says `kernel: files on a RAM disk
  of N MiB, gone at power off`.
- The console and the shell still say that no disk was found and
  nothing is kept. `users_init` writes `/etc/users` on the RAM disk.

### append and the login

- `append <name> <text>` adds the text and a line end. `shell_parse`
  leaves the double quotes of an `append` line in place, so source code
  arrives as typed. Leading spaces of the text are dropped, which TamXL
  does not mind.
- The serial console opens tam's session while tam has no password.
  Otherwise it asks:
  - for `login: `, whose bytes echo;
  - then for `password: ` without echo;
  - then checks both with `users_find` and `users_check_password` in
    `fs`, from copies on the stack.
  A wrong pair gives `login incorrect` and the login again. Delete
  erases and Ctrl+C starts over. After `exit` or `logout` the login
  comes back.

### Tests

- `ramdisk_test` (portable):
  - case 1: zeros at first;
  - cases 2 and 3: a sector beside zeros, one frame per block;
  - case 4: the end of the disk;
  - case 5: no frame;
  - cases 6 and 7: TamFS on it.
  Without the zeroing of a fresh frame it fails with 2.
- `align_test` (portable): `Process`, `Core`, `RunQueue`, `WinUse` and
  `WinHeap` are multiples of 8 bytes. Before the padding `Process` and
  `Core` were not.
- `serterm_test` 7 to 10: the login with a wrong and the right
  password, an unknown name, delete, Ctrl+C. With the password echoed it
  fails with 8.
- `shell_test` 23: `append` with quotes, a new directory and its usage.
- `arm-boot-test`:
  - every start checks the RAM disk's line;
  - the first start writes `hello`, `floats` and `par` from `programs/`
    and four small programs over the console;
  - it then checks `start`, `log`, `run`, `floats 4` (0 wrong),
    `par count 4 1000`, a division by zero (`fault`), a failed index
    check (`index`, its log line), a pointer 1 TiB outside (`bounds`),
    `run` of an endless loop (`timeout after 10 s`), and `par spin 1`
    while `uptime` answers, then `kill`.
  Without the FP state saved and loaded, `floats` reports wrong sums and
  the test fails.

## M89c – More cores on ARM (1.10.2)

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/a64/cores.tmxl` | `a64_smp_init`, `A64CoreBoot`, `a64_core_entry`, `a64_core_start`, `a64_core_exception`, the `arch_core_*` names, the probe |
| `kernel/arch/a64/switch.tmxl` | the mailbox paths of the gates |
| `kernel/arch/a64/vectors.tmxl` | `a64_core_exception` when the core word is not 0 |
| `kernel/arch/a64/timer.tmxl` | `a64_cntv_stop` |
| `kernel/arch/a64/mmu.tmxl` | inner-shareable TLB maintenance |
| `kernel/arch/a64/psci.tmxl` | the conduit `in core` |
| `kernel/arch/a64/boot.tmxl` | `arch_boot_cores` |

### The start

`a64_smp_init(dist, cpu, timer)` runs from `arch_boot_cores` after the
console and the network:

1. The cores: every child of `/cpus` with `device_type = "cpu"` whose
   `reg` differs from the first core's MPIDR (affinities 0 to 2), at
   most 64.
2. Without PSCI, a GIC or another core: `smp: 1 cpu (no psci)`, `(no
   gic)` or `(one in the device tree)`.
3. The mailboxes from `smp_room`, a stack of 64 KiB per core, SGI 1
   attached to `a64_answer` and enabled on the first core.
4. `a64_sysregs` writes SCTLR, MAIR, TCR, TTBR0, VBAR and CPACR of the
   first core into `A64CoreBoot`.
5. Per core: its stack's top and its mailbox into the block,
   `a64_clean_poc` over the block, CPU_ON with the MPIDR, the entry and
   the core's index.
6. Up to 25 ticks of waiting for every core to be idle; `smp: N cpus,
   started in M ms`.

| Offset in `A64CoreBoot` | Field |
| --- | --- |
| 0 | SCTLR_EL1 |
| 8 | MAIR_EL1 |
| 16 | TCR_EL1 |
| 24 | TTBR0_EL1, which TTBR1_EL1 takes too |
| 32 | VBAR_EL1 |
| 40 | CPACR_EL1 |
| 48 | the stacks' tops, 64 words |
| 560 | the mailboxes, 64 words |

`a64_core_entry` runs with the MMU off. At EL2 it does what the loader
does: HCR_EL2.RW, CNTHCTL_EL2 = 3, CNTVOFF_EL2 = 0, CPTR_EL2, HSTR_EL2,
then `eret` to EL1h with every exception masked. At EL1 it loads the
block's registers, drops the TLB and turns the MMU on with SCTLR. It
then takes its stack and puts its mailbox into TPIDR_EL1 before it calls
`a64_core_start(index)`.

`a64_core_start` sets the priorities of SGIs and PPIs in the core's own
bank of the distributor. It enables SGI 2 and the timer's PPI there and
turns on the CPU interface with PMR 0xF0. It keeps the core's bit of
ITARGETSR0 as the mailbox's `apic_id`, stops the timer and calls
`core_begin`.

### Interrupts and exceptions of a core

| Interrupt or exception | `a64_core_exception` | `arch_core_trap_kind` |
| --- | --- | --- |
| the timer's PPI | IAR kept, the timer stopped | `ARCH_TRAP_TICK` |
| SGI 2 | IAR kept | `ARCH_TRAP_WAKE` |
| 1020 and above | IAR kept | `ARCH_TRAP_SPURIOUS` |
| any other interrupt | ended at once | — |
| a synchronous exception | — | `ARCH_TRAP_FAULT` |

Everything that is not ended at once goes to `core_trap` of `smp.tmxl`.
`arch_core_eoi` writes the kept IAR to GICC_EOIR.

### SGIs, timer, halt

| Name | On aarch64 |
| --- | --- |
| `arch_core_answer` | SGI 1 to the first core's interface bit, whose handler calls `irq_wake` |
| `arch_core_wake(id)` | SGI 2 to the interface bits id |
| `arch_core_timer(steps)` | the core's virtual timer at now plus steps ms |
| `arch_core_timer_stop` | CNTV_CTL_EL0 = 0 |
| `arch_core_sleep` | `wfi`, then `msr daifclr, #3` |
| `arch_core_halt` | PSCI's CPU_OFF; without PSCI `wfi` for good |
| `arch_core_restart(k)` | CPU_ON again, up to 25 ticks of waiting |
| `arch_fault_now` | a load from address 0 |
| `arch_core_probe` | an asm routine that returns the mailbox's index plus 0x5A00 |

### The mailbox

`Core` keeps its first fields in an order the asm uses:

| Offset | Field |
| --- | --- |
| 0 | `kernel_rsp`, the core's stack at `arch_core_enter` |
| 8 | `recover_rip`, its way back |
| 16 | `ctx`, a `ProcCtx` of 272 bytes |
| 288 | `why` |
| 296 | `ret` |
| 304 | `trap_rip` |
| 312 | `index` |

On a core, TPIDR_EL1 holds the mailbox's address; on the first core it
is 0, which the gates test:

| Gate on a core | Keeps | `why` |
| --- | --- | --- |
| call, write | x29, x30 and SP_EL0 in `ctx`, the gate's start as the PC, EL1t | 8 |
| trap | x0 in `ret`, x30 in `trap_rip` | 3 |
| index | the four words moved together, their address in `ret` | 9 |
| return | x0 in `ret` | 1 |

Each then goes back with `msr spsel, #1` to the stack and the way back
in the mailbox's first two fields.

### Tests

`arm-boot-test` starts at EL2 with 2 GiB and 4 cores, at EL1 with 1 GiB
and 2 cores and at EL2 with 4 GiB and 1 core:
- Every start checks `smp: N cpus` and `selftest: smp ok`, or `smp: 1
  cpu (one in the device tree)` and the skipped selftest, and the
  SELFTEST line with 14 or 13 checks.
- The first start runs:
  - `cores` with cpu1 to cpu3 idle;
  - hello on a core (`ps` names cpu1 to cpu3);
  - `floats 8` with 0 wrong, `par count 8 10000` and `par sum 1000000`
    over four cores;
  - `par spin` on every core at 200 % and more, while `uptime` answers;
  - `cores fault 2`: `smp: cpu 2 stopped after vector 37 ...`, then
    `started again, restart 1`.

Without the step from EL2 to EL1 in `a64_core_entry` the cores never
take an interrupt at EL2, and the start at EL2 fails.
