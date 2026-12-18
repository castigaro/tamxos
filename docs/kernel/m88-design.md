# M88 – TamXOs boots on ARM in QEMU (from 1.9.0)

The fifth round of [roadmap 8](../roadmap8.md) boots TamXOs on one core
of QEMU's `virt` machine. It has three sub-rounds:

- M88a brings the loader, the boot stub, the aarch64 image and the
  device tree (ADR 0132).
- M88b brings the MMU with the kernel's own page tables and the entry
  format per architecture (ADR 0133).
- M88c brings the exception vectors, the GIC, the generic timer and the
  shell on the serial console (ADR 0134).

Since M89a the ARM kernel is the portable kernel, and the kernel's shell
on the serial console replaces the ARM `kmain` and the serial shell of
M88c ([m89-design.md](m89-design.md)).

## M88a – The ARM entry (1.9.0)

### Files

| File | Holds |
| --- | --- |
| `boot/a64.asm` | the loader: the arm64 Image header, the step from EL2 to EL1, the boot map and the caches |
| `tamxos-arm.toml` | the manifest of the aarch64 image `tamxos-arm.img` |
| `seed/src/build.rs` | `produce_a64`: the loader, the kernel at its label `kernel` and `image_size` |
| `seed/src/lang/codegen/a64.rs` | `entry_boot` and `patch_entry` for aarch64 |
| `kernel/tamxl/build.tmxl` | `build_run_a64`, the same image in the compiler in TamXL |
| `kernel/tamxl/gen_a64.tmxl` | `ga_entry_boot` and `ga_patch_entry` |
| `kernel/fdt.tmxl` | the device tree reader and `fdt_boot_info` |
| `kernel/arch/a64/root.tmxl` | the root of the ARM kernel |
| `kernel/arch/a64/arch.tmxl`, `uart.tmxl`, `core.tmxl` | the aarch64 layer: the PL011 behind `arch_serial_*`, TPIDR_EL1 behind `arch_core_word` |
| `kernel/arch/a64/boot.tmxl` | the ARM `kmain` up to `pmm` |
| `scripts/arm-boot-test.ps1` | boots the image in QEMU on the developer machine |

### The image

| Offset | Content |
| --- | --- |
| `0x0000` | `b entry`, then the arm64 Image header: `text_offset` 0, `image_size`, flags 2 (little endian, 4 KiB pages), the magic `ARM\x64` at `0x38` |
| `0x0040` | the loader's code and its constants |
| `0x1000` | the boot map: four level-1 entries of 1 GiB, the rest of the page zero |
| `0x2000` | the kernel's blob, starting with the boot stub |

- QEMU loads an image whose `image_size` is not zero at RAM + 2 MiB +
  `text_offset`, so `[image] base` is `0x40200000` and the kernel runs
  at `0x40202000`. The image writer requires the loader's label `kernel`
  at `[kernel] load_address` and the loader's bytes before it.
- `image_size` is the loader's 8 KiB plus the blob, bss and stack, so a
  loader puts nothing there. QEMU places the tree at RAM + 128 MiB (at
  RAM + half the RAM below 256 MiB); the loader stops at `wfi` when the
  tree lies inside the image's memory.

### The loader

1. x19 keeps x0, the tree's address.
2. At EL2 (`CurrentEL` 2):
   - `HCR_EL2` is `RW`, so EL1 runs AArch64;
   - `CNTHCTL_EL2` gives EL1 the physical counter and timer, and
     `CNTVOFF_EL2` is 0;
   - `CPTR_EL2` and `HSTR_EL2` trap nothing;
   - `SCTLR_EL1` gets its reset value with the MMU off;
   - `SPSR_EL2` is EL1h with D, A, I and F masked, and `eret` jumps to
     the EL1 part.
3. At EL1:
   - `CPACR_EL1` lets floating point and SIMD run without traps;
   - MAIR has attribute 0 device nGnRnE and attribute 1 normal
     write-back;
   - TCR gives 39-bit addresses through TTBR0 with 4 KiB pages, cached
     inner-shareable walks, no TTBR1 walks and 36-bit physical
     addresses;
   - the boot map maps the first GiB as device memory with PXN and UXN
     and the next three as normal inner-shareable memory;
   - after `tlbi vmalle1`, SCTLR sets M, C, I and SA and clears A and
     WXN.
4. `b kernel` with x0 = the tree.

### The boot stub

```
mov x19, x0
adrp x0, bss_start
add x0, x0, :lo12:bss_start
movz x1, #count_lo
movk x1, #count_hi, lsl #16
cbz x1, done
again: str xzr, [x0], #8
subs x1, x1, #1
b.ne again
done: adrp x2, stack_top
add x2, x2, :lo12:stack_top
mov sp, x2
str x19, [sp, #-16]!
bl kmain
halt: wfi
b halt
```

- The count is bss and stack in qwords, at most 2^32 − 1. `patch_entry`
  checks the first five words (`0xAA0003F3`, the `adrp` and `add` at 4
  and 8, `0xD2800001` at 12, `0xF2A00001` at 16) and fills in their
  immediates.
- `kmain` takes the tree's address as its argument in the push slot,
  as every procedure takes its arguments.

### The device tree

`fdt_open(p, cap)` accepts the tree when:
- the magic is `0xD00DFEED` and the version at least 17, with the last
  compatible version at most 17;
- `totalsize` fits `cap`;
- the blocks lie inside the tree.

The other procedures work on the open tree. A node is the offset of its
`FDT_BEGIN_NODE` token, and `FDT_NONE` stands for none.

| Procedure | Gives |
| --- | --- |
| `fdt_find(path)` | the node of an absolute path; a part without `@` also matches a name with a unit address (`/memory` finds `memory@40000000`) |
| `fdt_first_child`, `fdt_next_sibling`, `fdt_next_node`, `fdt_parent` | the tree's structure |
| `fdt_prop(node, name, len)` | the offset of a property's value and its length |
| `fdt_prop_u32`, `fdt_has_string` | a `u32` with a fallback, a string of a string list |
| `fdt_find_compatible(compat, after)` | the next node in document order whose `compatible` holds compat |
| `fdt_reg(node, i, base, size)` | entry i of `reg` in the parent's `#address-cells` and `#size-cells` (2 and 1 without them, at most 2 each) |
| `fdt_reserved(i, base, size)` | entry i of the memory reservation block |
| `fdt_stdout()` | the node `/chosen`'s `stdout-path` names, by path or by an alias of `/aliases`, without options after a colon |
| `fdt_boot_info(info, at)` | a BootInfo: magic, `BOOT_FIRMWARE_DT`, every `reg` range of a node with `device_type = "memory"` usable, the reservation block and the tree reserved, rounded up to 4 KiB |

Interrupts come with M88c (`fdt_irq`); translation through `ranges`
waits until a device behind a bus needs it.

### The ARM kernel

`kernel/arch/a64/root.tmxl` uses the aarch64 layer and `boot.tmxl`.
`kmain(dtb)`:
1. sets `sys_index` to its own fault procedure and clears TPIDR_EL1;
2. opens the tree, takes the PL011 of `stdout-path` and starts the
   serial console on it;
3. prints the tree, the UART, every map entry, `pmm`'s frames and its
   frame table, then waits in `wfi`.

```
TamXOs on aarch64
kernel: entered kmain
kernel: device tree of 1048576 bytes at 0x0000000048000000
kernel: uart pl011 at 0x0000000009000000 size 0x0000000000001000
kernel: memory at 0x0000000040000000 size 0x0000000080000000
kernel: reserved at 0x0000000048000000 size 0x0000000000100000
kernel: pmm has 523461 of 524032 frames free
kernel: frame table of 100 KiB for 3072 MiB, map of 2 entries
kernel: the boot on aarch64 ends here until M88b
```

- `pmm` reserves the kernel from `KERNEL_LOAD` (x86's 1 MiB) to
  `kernel_end`, which on ARM also covers the 2 MiB below the image. RAM
  above 4 GiB lies outside the boot map; `pmm` counts it but nothing
  touches it before M88b.
- The PL011 keeps the firmware's baud rate; QEMU ignores it, and the
  Pi's comes with M91.

### Tests

- `a64_tests.rs`: `the_boot_stub_zeroes_bss_and_stack_and_passes_x0_to_kmain`.
- `build.rs`: `an_aarch64_manifest_builds_the_loader_and_the_kernel`,
  which also covers the header, `image_size` and a `kernel` label away
  from `load_address`.
- `gen_a64_test` 3047: the boot snippet `ARENA_BOOT` byte for byte as
  the seed's. Without the patch of the low half, 3047 fails.
- `fdt_test`, on x86 and on ARM in QEMU, over QEMU's tree with 2 GiB.
  It checks the header, paths, cells, compatible strings, `stdout-path`
  by path and by alias, and the BootInfo.
- `arm-boot-test` boots the image at EL2 with 2 GiB, at EL1 with 1 GiB
  and at EL2 with 4 GiB. It checks every line and `pmm`'s frames against
  the memory. Without `msr hcr_el2` the boot at EL2 fails.
- `selfhost-test` builds `tamxos-arm.toml` on TamXOs and compares the
  image byte for byte with the seed's.

## M88b – The kernel's own page tables on ARM (1.9.1)

### Files

| File | Holds |
| --- | --- |
| `kernel/page_flags.tmxl` | the portable flags `PAGE_*`, x86's own bits |
| `kernel/paging.tmxl` | the kernel's tables through `arch_pte_*`, `paging_is_ram` and the device map below 4 GiB |
| `kernel/winmap.tmxl` | the windows' present entries through `arch_pte_*` |
| `kernel/arch/x86/mmu.tmxl` | `KERNEL_LOAD`, the x86 entry procedures, `arch_mmu_device_unless_ram` false |
| `kernel/arch/test/arch.tmxl` | the same for host tests, and the switch `arch_test_device` |
| `kernel/arch/a64/pte.tmxl` | the VMSAv8-64 entry format |
| `kernel/arch/a64/mmu.tmxl` | `KERNEL_LOAD`, TTBR0, the TLB and the MMU's switches |
| `boot/a64.asm` | the four-level boot map, TCR's IPS from `ID_AA64MMFR0_EL1`, MAIR with attribute 2 |

### The entry procedures

| Procedure | x86 | aarch64 |
| --- | --- | --- |
| `arch_pte_table(phys, user)` | `phys` with P, W and `user & PAGE_USER` | `phys` with bits 0 and 1 |
| `arch_pte_open(e, user)` | `e` with `user & PAGE_USER` | `e` |
| `arch_pte_leaf(phys, flags, big)` | `phys`, `flags` and P, bit 7 when big | see the table below |
| `arch_pte_present(e)` | bit 0 | bit 0 |
| `arch_pte_big(e)` | bits 0 and 7 | bit 0 set, bit 1 clear |
| `arch_pte_addr(e)` | bits 12 to 51 | bits 12 to 47 |
| `arch_pte_flags(e)` | `e` without the address and bit 7 | see below |
| `arch_pte_change(e, set, clear)` | `e` with `set` added and `clear` removed | the flags changed and the entry made again |

An aarch64 page or block:

| Flag | Entry |
| --- | --- |
| always | valid (bit 0), the access flag (bit 10); bit 1 for a page at level 3 |
| `PAGE_NO_CACHE` | AttrIndx 0 (device nGnRnE), PXN, UXN, no shareability |
| `PAGE_WRITE_THROUGH` | AttrIndx 2 (normal non-cacheable), inner shareable |
| neither | AttrIndx 1 (normal write-back), inner shareable |
| no `PAGE_WRITE` | AP[2] (bit 7) |
| `PAGE_USER` | AP[1] (bit 6) |
| no `PAGE_GLOBAL` | nG (bit 11) |
| `PAGE_NO_EXEC` | PXN (bit 53), UXN (bit 54) |

On x86, `PAGE_WRITE_THROUGH` on its own selects entry 1 of the PAT,
which M102 makes write-combining for the framebuffer
([m102-design.md](m102-design.md)).
| `PAGE_SHARED` | software bit 55 |

`arch_pte_flags` reads each bit back and gives `PAGE_ACCESSED` for the
access flag. `arch_pte_change` without `PAGE_ACCESSED` clears it, so the
next access faults, which M89's handler turns into the clock's mark.

### What else changes

- `paging_init` maps the 2 MiB pages below 4 GiB with `PAGE_WRITE |
  PAGE_GLOBAL`. When `arch_mmu_device_unless_ram()` holds, a page that
  overlaps no usable entry of the BootInfo gets `PAGE_WRITE |
  PAGE_NO_CACHE | PAGE_NO_EXEC` instead.
- `paging_flags_of` gives portable flags and `PAGE_HUGE` for a 2 MiB or
  1 GiB page; it gives 0 for an absent 4 KiB page.
- `KERNEL_LOAD` lies in the provider: `0x100000` on x86, `0x40203000`
  on aarch64. `pmm` reserves the image from it to `kernel_end`, and
  `paging_harden` makes its code executable and read-only.
- The loader's boot map is the kernel's tree with 48-bit addresses:
  - the level-0 table at offset `0x1000` with one entry, the level-1
    table at `0x2000` with four blocks of 1 GiB, the kernel at `0x3000`
    (`0x40203000`);
  - TCR `0x803510` with IPS from `ID_AA64MMFR0_EL1[3:0]`;
  - MAIR `0x44FF00`.
  `arch_mmu_load` writes TTBR0 between `dsb ishst` and `tlbi vmalle1`,
  and `arch_tlb_flush_page` uses `tlbi vaae1` with the page number.

The ARM `kmain` goes on after `pmm`:

```
kernel: paging uses kernel-owned tables
kernel: data not executable, code read-only
kernel: memory above 4 GiB: 1024 MiB
selftest: paging ok
selftest: nx ok
kernel: the boot on aarch64 ends here until M88c
```

The line on memory above 4 GiB comes only with 4 GiB or more. `nx`
checks the tables: the code of `a64_here` is present, executable and
read-only, and the stack below `kernel_end` writable and not executable.
The last page of the strings stays writable and executable, as on x86.

### Tests

- `pte_test` (`kernel/arch/a64/tests/`, on x86 and on ARM in QEMU)
  checks:
  - blocks and pages of each memory type, tables, the flags read back;
  - `arch_pte_change` of the write and execute rights and of the access
    flag.
  With a page encoded as a block it fails with 1.
- `paging_test` 98 to 100: with `arch_test_device` the identity map
  makes the 2 MiB pages without RAM device memory and keeps RAM normal.
  Without the question in `paging_init` it fails with 98.
- `arm-boot-test` checks the tables, the hardening, both selftests and
  the memory above 4 GiB, in all three boots.
- On x86 the entries keep their bits: every host test, `selfhost-test`,
  the memory scripts and the core set.

## M88c – Vectors, the GIC, the timer and the serial shell (1.9.2)

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/a64/vectors.tmxl` | the table at VBAR_EL1, `IrqFrame`, `a64_exception`, the report of a fault, the probes of the self-tests |
| `kernel/arch/a64/gic.tmxl` | the GICv2: distributor and CPU interface, `arch_irq_attach`, `a64_gic_enable`, `a64_gic_take`, the counts |
| `kernel/arch/a64/timer.tmxl` | the generic timer: `arch_cycles`, `arch_us`, `arch_since`, `arch_cycles_per_ms`, the tick behind `arch_ticks` and `arch_tick_hz` |
| `kernel/arch/a64/uart.tmxl` | as in M88a, and the receive interrupt with its ring, `a64_uart_read` |
| `kernel/arch/a64/psci.tmxl` | `arch_reset` and `arch_power_off` through PSCI |
| `kernel/arch/a64/shell.tmxl` | the serial shell: the line editor and its commands, `A64Facts` |
| `kernel/arch/a64/boot.tmxl` | the boot's new steps and the shell's loop |
| `kernel/fdt.tmxl` | `fdt_irq` |
| `seed/src/lang/codegen/a64.rs`, `kernel/tamxl/gen_a64.tmxl` | an `asm proc` assembled at its offset in the code |

### The origin of asm bodies

Both aarch64 code generators assemble an `asm proc` body at its offset in
the code instead of at 0. `align n` then pads to a multiple of n counted
from the code's start, which is the kernel's load address on a 4 KiB
boundary. The vector table needs this, since VBAR_EL1 takes a 2 KiB
boundary. x86 keeps origin 0, and the checkers assemble every body at 0
for its errors only. The seed test `asm_bodies_align_from_the_code_start`
puts a body off a 64-byte boundary and checks that `align 64` lands on
one; with origin 0 it fails.

### The vectors

`a64_vectors_install` writes the table's address into VBAR_EL1. The
table has 16 entries of 128 bytes:

| Entries | Taken |
| --- | --- |
| 0 to 3 | at EL1 on SP_EL0: sync, IRQ, FIQ, SError |
| 4 to 7 | at EL1 on its own stack, where the kernel runs |
| 8 to 11 | from EL0 in AArch64 (programs, M89) |
| 12 to 15 | from EL0 in AArch32 |

An entry reserves 304 bytes on the stack, saves x0 and x1, puts its
number in x0 and branches to the common path. The common path fills the
`IrqFrame`:

| Offset | Field |
| --- | --- |
| 0 | `x`: x0 to x30 |
| 248 | `sp`: the stack pointer before the exception |
| 256 | `elr`, 264 `spsr`, 272 `esr`, 280 `far` |
| 288 | `kind`: the entry's number |
| 296 | `pad` |

It calls `a64_exception(frame)`, restores the registers, ELR and SPSR,
takes the stack pointer from `sp` and returns with `eret`. A handler may
change `elr` to resume elsewhere.

`a64_exception`:
- entry 5 (an IRQ at EL1) goes to `a64_gic_take`;
- entry 4 (sync at EL1) resumes for a `brk` (class 0x3C, after it), for an
  instruction abort at `a64_probe_fetch` (class 0x21, at x30, as `ret`
  would) and for a write fault at `a64_probe_write` (class 0x25 with
  WnR, after the store);
- anything else prints `exception:` with the entry, the class, ESR, ELR,
  FAR, SPSR, sp and x0 to x30, then `kernel: halted after exception`.

### The GIC

`a64_gic_init(dist, cpu)` reads the number of interrupts from GICD_TYPER
(at most 1020). It turns every interrupt off and clears it, gives each
priority 0xA0 and aims the SPIs at the first core. Then it turns on the
distributor and the CPU interface with priority mask 0xF0.

| Procedure | Does |
| --- | --- |
| `arch_irq_attach(vector, p)` | keeps p for GIC number vector below 256, at boot |
| `a64_gic_enable(id, edge)` | turns id on; an SPI becomes edge- or level-triggered |
| `a64_gic_take()` | reads GICC_IAR, counts, calls what is attached, writes GICC_EOIR; numbers from 1020 on are no interrupt |
| `a64_gic_count(id)` | the count of id, the last slot for every number from 256 on |

`fdt_irq(node, i, edge)` gives the number of entry i of `interrupts`:
type 0 (SPI) n is 32 + n, type 1 (PPI) n is 16 + n, and the flags' low
bits tell an edge. QEMU's UART has SPI 1 (33, level) and its timer's
third entry, the virtual timer, PPI 11 (27).

### The timer

- `a64_timer_init` reads CNTFRQ_EL0 (62.5 MHz in QEMU, 54 MHz on the Pi).
- `arch_cycles` is CNTVCT_EL0 after an `isb`. The loader set CNTVOFF_EL2
  to 0 when it entered at EL2, so the virtual and the physical count
  agree.
- `a64_timer_start(intid, hz)` attaches the tick, arms the virtual timer
  with CVAL one step ahead and turns the PPI on.
- Every tick counts and arms CVAL one step after the last deadline, or
  after now when ticks were missed.

### Input and power

- The UART's receive and receive-timeout interrupts fill a ring of 256
  bytes, and `a64_uart_read` takes from it.
- Without the interrupt, `a64_uart_read` and `a64_uart_waiting` ask the
  FIFO.
- `a64_psci_boot` takes the conduit from the `method` of the node
  compatible with `arm,psci-0.2` or `arm,psci`.
- `arch_reset` sends SYSTEM_RESET (0x84000009) and `arch_power_off`
  sends SYSTEM_OFF (0x84000008).

### The serial shell

The ARM kernel's shell lives in `kernel/arch/a64/shell.tmxl` until
`main.tmxl` and the kernel's shell join on ARM with M89.

The editor:
- printable bytes go into the line and echo;
- delete and backspace erase the last one with `\b \b`;
- Ctrl+C prints `^C` and a new prompt;
- CR or LF runs the line, and an LF right after a CR does nothing;
- escape sequences (ESC, `[`, up to a final byte) are skipped.

| Command | Answers |
| --- | --- |
| `help` | the commands in the layout of the kernel's `help` |
| `version` | `TamXOs 1.9.2` (`A64_SHELL_VERSION`) |
| `uptime` | `up N s (T ticks)` |
| `ticks` | the ticks |
| `mem` | `memory: N MiB usable, M MiB free`, the image, the frame table and the page tables |
| `machine` | the board's `model`, the first core's `compatible` with MIDR, memory, the GIC, the timer, the UART, PSCI and the vectors |
| `irq` | every GIC number with interrupts, the timer's and the UART's named |
| `echo <text>` | the text |
| `clear` | clears the screen |
| `reboot`, `poweroff` | `rebooting` or `powering off`, and half a second later PSCI |

### The boot

The vectors go in right after `serial_init`, so faults during the boot
are reported. After the paging self-test the kernel goes on:

```
kernel: vectors at 0x0000000040204800 size 0x0000000000000800
selftest: vectors ok
selftest: nx ok
kernel: gic v2 distributor at 0x0000000008000000 size 0x0000000000010000
kernel: gic has 288 interrupts
selftest: gic ok
kernel: timer at 62500 kHz, ticks at 100 Hz on irq 27
kernel: uart receives on irq 33
kernel: interrupts enabled
selftest: timer ok
SELFTEST OK (5 checks)
TamXOs shell. Type help.
tamxos:/# 
```

- `vectors`: one `brk` came back.
- `nx`: two faults came back:
  - a call into a fresh frame that holds `ret`;
  - a store to the boot stub at `KERNEL_LOAD`.
  The tables are checked as in M88b too.
- `timer`: two ticks within a second of the counter.

### Tests

- `shell_test` (`kernel/arch/a64/tests/`, on both targets) feeds bytes
  to the editor and compares what goes out through `serial_tap`:
  - the banner, `version`, delete, Ctrl+C, an escape sequence, CR LF;
  - `echo`, an unknown command, `uptime`, `ticks`, `irq`, `machine`,
    `mem` and `help`.
  Without the CR LF rule it fails with 5.
- `fdt_test` 60 to 65: the interrupts of the UART, the timer and the RTC,
  and none for the GIC. With PPIs counted from 17 it fails with 63.
- `arm-boot-test` connects to QEMU's serial port, a TCP server on the
  loopback, in all three starts:
  - It checks the boot lines, the vectors on a 2 KiB boundary, the five
    self-tests, the GIC, the timer and the UART's interrupt.
  - It runs `version` against `kernel/main.tmxl`, `machine` with PSCI
    through `smc` at EL2 and `hvc` at EL1, and `mem`.
  - The first start also runs `help`, `uptime` twice 1.5 s apart,
    `ticks`, `irq`, `echo`, an unknown command, delete, an escape
    sequence, Ctrl+C and `reboot`.
  - `poweroff` ends every start.
  Without turning on the UART's interrupt the shell gets no bytes and
  the test fails.
