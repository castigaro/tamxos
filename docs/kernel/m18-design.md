# M18 design – a modern platform

M18 moves TamXOs to QEMU's q35 machine, still booted by SeaBIOS. It reads
the ACPI tables and uses what they describe:
- the local APIC and the I/O APIC in place of the 8259 PIC;
- the APIC timer, calibrated with the HPET, in place of the PIT;
- PCIe configuration through ECAM, and MSI-X for the network card;
- memory above 4 GiB;
- power off and reset through ACPI.

The same kernel still boots on the old i440fx machine, where some of
these are missing. Whatever a table does not offer falls back to
today's path (ADR 0028).

Four agents work in parallel:
- A: ACPI and power, in `kernel/arch/x86/acpi.tmxl`, `kernel/power.tmxl` (reset and power off since M85c in `kernel/arch/x86/reset.tmxl`) and the
  `poweroff` command;
- B: interrupts and the timer, in `kernel/arch/x86/lapic.tmxl`,
  `kernel/arch/x86/ioapic.tmxl`, `kernel/arch/x86/hpet.tmxl` and `kernel/arch/x86/intr.tmxl`;
- C: PCIe and MSI-X, in `kernel/pci.tmxl` and
  `kernel/net/virtio_net.tmxl`;
- D: memory above 4 GiB and the container, in `kernel/pmm.tmxl`,
  `kernel/paging.tmxl`, `docker/` and `scripts/platform-test.ps1`.

The lead wires `kernel/main.tmxl`, writes the docs and deploys. This
page is the contract; where a name below is given, use it exactly. It
describes what was built, including the points where the round
deviated from the first plan.

Common rules:
- No new language feature, and the seed stays as it is.
- Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also
  run inside the live kernel through `dev-test`. So they never touch a
  port, MMIO, the real ACPI tables or the disk: they feed parsers with
  tables built in memory and stub hardware access through procedure
  statics, as `power_reset_hook` does.
- Code comments: one factual sentence.
- `kernel/tamxl/tests/front_test.tmxl` counts the declarations of
  `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl`. Do not change those
  two files.
- Run `cd seed && cargo test` and the self-build comparison
  (`cargo run --release -- build ../tamxos.toml`, then the port's build
  as the existing tests do) before you report.

## Machine and fallbacks

- `run-qemu.sh` passes `-machine ${TAMXOS_MACHINE:-q35}`, plus `-m
  ${TAMXOS_MEM:-512M}`. `compose.yml` passes `TAMXOS_MACHINE` and takes
  `TAMXOS_MEM` from the environment with default `512M`.
  `instance-next.env` sets `TAMXOS_MEM=3G`, so that q35 places 1 GiB
  above 4 GiB. KVM backs guest memory lazily, so this costs only what
  the guest touches.
- The disks stay `virtio-blk-pci` and `virtio-net-pci` on the root bus
  `pcie.0`. As integrated endpoints they keep the legacy virtio
  interface, which the drivers use.
- Every new piece checks for its own absence:
  - no RSDP or no MADT: the PIC and the PIT, as today;
  - no HPET: the APIC timer is calibrated with PIT channel 2;
  - no calibration at all in APIC mode: the PIT, routed through the I/O
    APIC (ISA IRQ 0, GSI 2 on QEMU);
  - no MCFG, or ECAM reads differently from the ports: ports
    0xCF8/0xCFC;
  - no MSI-X capability: the network card works without an interrupt,
    because the main loop wakes on every timer tick;
  - no ACPI reset register: today's reset chain;
  - no `_S5_` package, or the machine still runs after the sleep
    command: `power_off` resets instead.

## ACPI and power (agent A: `kernel/arch/x86/acpi.tmxl`, `kernel/power.tmxl`, `kernel/shell.tmxl`, tests)

- **Discovery.** `acpi_init() -> bool in boot` finds the RSDP:
  - search the first KiB of the EBDA (segment at physical 0x40E) and
    0xE0000–0xFFFFF on 16-byte boundaries for `RSD PTR `;
  - check the checksum of revision 0 and, from revision 2, the extended
    checksum;
  - use the XSDT when present, else the RSDT, and check every table's
    checksum before using it.
  - Because the EBDA pointer lies in page 0, `acpi_init` runs right
    after `paging_init` and before `kmain` unmaps that page.
- **Parsers take a pointer.** Each one takes a pointer to the table's
  bytes, so tests feed them tables built in memory: `acpi_parse_rsdp(p:
  @u8) -> bool`, `acpi_parse_root(p: @u8) -> bool`, `acpi_parse_madt(p:
  @u8) -> bool`, `acpi_parse_fadt(p: @u8) -> bool`, `acpi_parse_mcfg(p:
  @u8) -> bool`, `acpi_parse_hpet(p: @u8) -> bool` and
  `acpi_find_s5(dsdt: @u8, len: u64) -> bool`.
  - The root table reaches the others through
    `acpi_table_at(phys: u64) -> @u8` (a procedure static, identity by
    default, so tests can map fake physical addresses).
  - Every access stays within the table's own length.
- **Results** are statics read by the others:
  - `acpi_present: bool`; `acpi_revision: u8`;
  - MADT:
    - `acpi_lapic_base: u64` (with the 64-bit override entry type 5);
    - `acpi_cpu_count: u64` (enabled local APICs, type 0);
    - `acpi_ioapic_count: u64` and `acpi_ioapics: [AcpiIoApic; 4]` with
      `record AcpiIoApic id: u8 addr: u64 gsi_base: u32 end`;
    - `acpi_isa_gsi: [u32; 16]` and `acpi_isa_flags: [u16; 16]` from
      the interrupt source overrides (type 2); without an override,
      ISA IRQ n is GSI n with flags 0;
    - `acpi_has_8259: bool` (MADT flag PCAT_COMPAT).
  - MCFG: `acpi_mcfg_base: u64`, `acpi_mcfg_bus_start: u8` and
    `acpi_mcfg_bus_end: u8`, for segment 0 only (0 when absent).
  - HPET: `acpi_hpet_base: u64`, taken only when the register block
    lies in memory space (0 when absent).
  - FADT (with the X_ fields when present):
    - the PM1a and PM1b control blocks `acpi_pm1a_cnt: u64` and
      `acpi_pm1b_cnt: u64` (I/O ports); an X_PM1 block replaces the
      legacy one only when it lies in I/O space, since the blocks are
      written as ports;
    - `acpi_smi_cmd: u64` and `acpi_enable_value: u8`;
    - the reset register as `acpi_reset_space: u8`, `acpi_reset_addr:
      u64` and `acpi_reset_value: u8`, valid when FADT flag
      RESET_REG_SUP is set (else `acpi_reset_space` is 0xFF);
    - the DSDT address `acpi_dsdt: u64`.
  - DSDT: `acpi_s5_typa: u16` and `acpi_s5_typb: u16`, from the `_S5_`
    package. This is not an AML interpreter: find the name `_S5_`,
    check that a PackageOp (0x12) follows, and read its first two
    elements, which are byte prefixes (0x0A), zero (0x00) or one
    (0x01). Leave `acpi_s5_found` false otherwise.
- **Boot log** (`acpi_print()`), one line each:
  - `acpi: rsdp revision 2, xsdt with 7 tables`;
  - `acpi: madt 1 cpus, lapic at 0xfee00000, 1 ioapics`;
  - `acpi: mcfg at 0xb0000000 buses 0-255`;
  - `acpi: hpet at 0xfed00000`;
  - `acpi: fadt pm1a 0x604, reset 0xcf9 = 6, s5 0`;
  - or `acpi: no tables` alone.
- **Power.**
  - Port accesses go through the procedure statics `power_out8`,
    `power_out16` and `power_in16`, so tests record them.
  - `power_reset()` (since M85c `arch_reset()`) writes the ACPI reset register first (I/O space 1,
    or memory space 0 through MMIO) when it is valid, waits, then goes
    on with today's chain.
  - New `power_off()` (since M85c `arch_power_off()`): sync is the caller's job (as with reboot), and it
    does not disable interrupts.
    - It enables ACPI when `SCI_EN` (bit 0 of PM1a_CNT) is clear and
      `acpi_smi_cmd` is not 0, by writing `acpi_enable_value` to SMI_CMD
      and polling `SCI_EN` for a bounded time.
    - Like Linux, it keeps the other bits of each PM1 control register
      and replaces only `SLP_TYP` (bits 10–12). It writes `SLP_TYPb` to
      PM1b_CNT (when present), then `SLP_TYPa` to PM1a_CNT, then both
      again with `SLP_EN` (1 << 13), PM1b first.
    - It waits; when the machine still runs, or without `_S5_`, it
      calls `power_reset_hook()`.
  - `power_request_off(ticks)` arms a power off like
    `power_request_reboot` (and takes over a pending reboot);
    `power_poll` syncs, logs `kernel: powering off` (after `kernel: file
    system sync failed before the power off` when the sync fails) and
    calls `power_off_hook` (a procedure static, stubbed in tests).
- **Shell.** `poweroff` (admins), the twin of `reboot`: it answers
  "powering off", logs `kernel: power off requested by <user>` on the
  serial console and arms the power off 50 ticks (half a second) later.
  In the container QEMU exits, and Docker restarts it because of
  `restart: unless-stopped`. The help text gets one line: `poweroff`,
  "turn the machine off half a second later; admins".
  - Update the help count in `kernel/tests/shell_test.tmxl`.
  - Update lesson 12 of the course in both languages
    (`docs/course/12-capstone-shell-command.md` and the German one): the
    help count `cap_count("\r\n")` is now 48, and the lesson's `calc`
    step is 117, after the test's last step 116.
- **Tests** (`kernel/arch/x86/tests/acpi_test.tmxl`, `power_test.tmxl`):
  - an RSDP with a bad checksum is refused, a good one of revision 0
    and of revision 2 is accepted;
  - an XSDT and an RSDT with three tables are walked through a fake
    `acpi_table_at`;
  - a MADT with two LAPICs (one disabled), one I/O APIC, the overrides
    IRQ 0 → GSI 2 and IRQ 9 level/high, and the LAPIC address override;
  - an MCFG, an HPET, and a FADT of revision 1 and revision 6 (the X_
    fields win);
  - a DSDT fragment with `_S5_` as QEMU emits it
    (`08 5F 53 35 5F 12 06 04 00 00 00 00`), one with byte prefixes,
    and one without the name;
  - `power_off` with stubbed port writes writes the right PM1a value.

## Interrupts and the timer (agent B: `kernel/arch/x86/lapic.tmxl`, `kernel/arch/x86/ioapic.tmxl`, `kernel/arch/x86/hpet.tmxl`, `kernel/arch/x86/intr.tmxl`, `kernel/arch/x86/pit.tmxl`, the drivers' EOIs, tests)

- **Local APIC** (`lapic.tmxl`), MMIO at `acpi_lapic_base` (default
  0xFEE00000, also from the APIC base MSR 0x1B):
  - enable through the spurious vector register with vector 0xFF;
  - `lapic_id()`, `lapic_eoi()`;
  - the timer in periodic mode with divider 16 at vector 32;
  - a `handler lapic_spurious at 255` that does not send an EOI;
  - map the page uncached (`map_page` with `PAGE_NO_CACHE |
    PAGE_WRITE_THROUGH`), since the identity map is write-back.
- **I/O APIC** (`ioapic.tmxl`), registers through IOREGSEL/IOWIN:
  - `ioapic_init()` masks every pin of every I/O APIC from
    `acpi_ioapics`;
  - `ioapic_route(gsi: u32, vector: u8, flags: u16)` sets polarity and
    trigger from the MADT flags (bits 0–1 polarity, 2–3 trigger;
    0 = bus default, which for ISA is high and edge) and the
    destination `lapic_id()`, then unmasks;
  - `ioapic_mask(gsi)`.
- **HPET** (`hpet.tmxl`) at `acpi_hpet_base`:
  - `hpet_init() -> bool` reads the period in femtoseconds, enables the
    main counter and leaves the comparators alone;
  - `hpet_ns() -> u64` reads the main counter (64-bit when the
    capability says so).
- **Mode switch** (`intr.tmxl`), the only module the drivers call:
  - `const INTR_PIC: u64 = 0`, `const INTR_APIC: u64 = 1`;
  - `intr_init() in boot`: when `acpi_present` with a MADT, an I/O APIC
    and a local APIC, it remaps and fully masks the 8259 (still
    `pic_init` first, so spurious PIC vectors land on 32–47),
    initialises the I/O APICs and then the local APIC, and sets
    `intr_mode` to APIC; otherwise PIC as today. The local APIC comes
    last because enabling it masks LINT0, through which the PIC would
    still deliver if a step before failed;
  - `intr_enable_isa(irq: u8)`: in APIC mode routes
    `acpi_isa_gsi[irq]` with `acpi_isa_flags[irq]` to vector 32 + irq,
    else `pic_enable(irq)`;
  - `intr_eoi(irq: u8)`: `lapic_eoi()` in APIC mode, else
    `pic_eoi(irq)`; `intr_eoi_vector()` for MSI vectors (local APIC
    only);
  - `intr_msi_address() -> u64` (since M85c `arch_msi_address`) (0xFEE00000 | `lapic_id()` << 12) and
    `intr_msi_data(vector: u8) -> u32` (since M85c `arch_msi_data`) (edge, fixed delivery);
  - `intr_print()` logs `intr: apic mode, lapic id 0, 1 ioapics with 24
    pins` or `intr: pic mode`.
  - Every handler that called `pic_eoi` calls `intr_eoi` instead
    (`pit.tmxl`, `irq_defaults.tmxl`, `ps2.tmxl`; agent C does
    `net/virtio_net.tmxl`); every `pic_enable` of a driver becomes
    `intr_enable_isa`. `pic_selftest` stays and still passes, because
    the masks are readable in both modes.
- **Timer.**
  - `pit_init(hz)` becomes `timer_init(hz: u32) in boot` in `pit.tmxl`.
    In APIC mode it calibrates the APIC timer: count the APIC timer
    down over 10 ms of `hpet_ns()`, or of PIT channel 2 in one-shot
    mode (port 0x61 gate) when there is no HPET or its measurement
    fails. It then programs periodic mode for `hz` and leaves the PIT's
    IRQ 0 unrouted. When both calibrations fail, it programs the PIT
    and routes IRQ 0 through `intr_enable_isa`, which in APIC mode
    means the I/O APIC (GSI 2 on QEMU). In PIC mode it is today's PIT.
  - The tick handler at vector 32 stays the same handler; the names
    `pit_ticks()` (since M85a `arch_ticks()`), `pit_sleep()` and `pit_watchdog` stay, so their
    callers do not change. ADR 0028 says that they count timer ticks
    whatever the source.
  - `timer_source() -> u64` (0 PIT, 1 APIC with HPET, 2 APIC with PIT
    calibration) and `timer_print()`: `timer: apic timer at 100 Hz,
    calibrated with hpet, 62500 counts per tick`, `… calibrated with
    pit, …`, or `timer: pit at 100 Hz`.
- **Tests** (`kernel/arch/x86/tests/intr_test.tmxl`, `hpet_test.tmxl`):
  - the I/O APIC redirection entries computed from the flags, through
    an in-memory register array behind a stubbed IOREGSEL/IOWIN pair;
  - the routing of ISA IRQ 0 to GSI 2 and the default identity;
  - the MSI address and data;
  - the calibration arithmetic with a fake counter;
  - the HPET period to nanoseconds conversion without overflow.

## PCIe and MSI-X (agent C: `kernel/pci.tmxl`, `kernel/net/virtio_net.tmxl` with its EOI and IRQ changes, tests)

- **ECAM.**
  - `pci_use_ecam(base: u64, bus_start: u8, bus_end: u8)` switches
    `pci_read32`, `pci_write32` and `pci_read16` to memory accesses at
    `base + (bus << 20 | dev << 15 | func << 12 | offset)`. The
    signatures stay, so callers do not change.
  - `pci_read32x(bus, dev, func, offset: u64) -> u32` and
    `pci_write32x` reach the extended space up to 4095 (0 outside ECAM
    mode).
  - Only the MCFG's bus range is mapped (1 MiB per bus; the whole
    256 MiB window below 4 GiB on q35), uncached with 4 KiB pages.
  - Port I/O stays when the base is 0, the mapping fails, or a probe
    read of function 0 on the first bus through ECAM differs from the
    same read through the ports.
  - The boot log (`pci_print`) first says `pci: ecam at 0xb0000000` or
    `pci: port i/o`, then marks each device line with ` pcie` when it
    has a PCI Express capability (ID 0x10). The shell's `pci` command
    keeps its format.
- **Capabilities.** `pci_cap_find(d: @PciDevice, id: u8) -> u8` walks
  the list when status bit 4 is set (bounded to 48 steps); 0 when
  absent.
- **MSI-X.** `pci_msix_enable(d: @PciDevice, entry: u64, vector: u8) ->
  bool`:
  - find capability 0x11, read the table offset and its BIR, and take
    the BAR's address (a 64-bit BAR when its type bits say so); map the
    table uncached;
  - set Memory Space (command bit 1) and bus mastering, so that the
    table answers;
  - set MSI-X enable (bit 15 of the message control) with the function
    mask set, write the entry's address and data and clear its mask
    bit, then clear the function mask;
  - the address and data come from the procedure statics
    `pci_msi_address` and `pci_msi_data` (by default
    `intr_msi_address()` and `intr_msi_data(vector)`), so tests stub
    them;
  - set the INTx disable bit (bit 10) in the command register;
  - only in APIC mode; false otherwise or on any failure.
  - `pci_msix_count(d)` returns the table size.
- **virtio-net with MSI-X.**
  - In APIC mode, before DRIVER_OK, `virtio_net_init` enables MSI-X
    entry 0 with vector 48 (`const VIRTIO_MSIX_VECTOR: u64 = 48`). It
    then writes the legacy MSI-X registers:
    - config vector (16-bit at 0x14) to 0xFFFF (none);
    - queue vector (16-bit at 0x16) to entry 0 for the receive and for
      the transmit queue (select each first, read back, and set every
      vector back to none when the device answers 0xFFFF).
  - The static `virtio_msix_on` says whether the MSI-X path is in use.
  - With MSI-X enabled, the legacy device configuration moves from
    0x14 to 0x18, so the MAC and the link status are read from there.
    This happens both on the successful path and after a failed MSI-X
    attempt: the move depends on the enable bit, so one variable,
    `virtio_cfg_offset`, keeps the offset.
  - `handler virtio_msix at 48` counts in `virtio_irq_count` and calls
    `intr_eoi_vector()`. The INTx handler at 43 stays for PIC mode.
    Since M85b both are procedures attached to their vectors,
    `virtio_irq_msix` and `virtio_irq_intx`, and the x86 part sends the
    EOI (ADR 0121).
  - In APIC mode INTx is not enabled when MSI-X fails: on q35 the PCI
    INTx lines go level-triggered to GSI 16–23, and which one is known
    only from AML. The card is then served on every timer tick.
  - The `net` command prints ` irq <count>` at the end of its first
    line; that is the evidence that MSI-X interrupts arrive.
- **Tests** (`kernel/tests/pci_test.tmxl`, extend; `msix_test.tmxl`):
  - the ECAM address arithmetic;
  - the capability walk over a fake 4 KiB config space behind stubbed
    read and write procedures (`pci_cfg_read`/`pci_cfg_write`
    procedure statics);
  - the MSI-X table entry writes into a fake table;
  - the virtio config offset choice.

## Memory above 4 GiB and the container (agent D: `kernel/pmm.tmxl`, `kernel/paging.tmxl`, `kernel/heap.tmxl` if needed, `docker/`, `scripts/platform-test.ps1`, tests)

- **Frame allocator.**
  - The bitmap window grows from 4 GiB to 64 GiB (`PMM_WINDOW`,
    `PMM_FRAMES`, a 2 MiB bitmap); RAM beyond it is ignored and
    counted in `pmm_ignored_bytes`.
  - `pmm_init` records the usable E820 ranges above 4 GiB, clipped to
    the window, in `pmm_high_lo` and `pmm_high_hi` for `paging_init`.
  - `pmm_alloc` and `pmm_alloc_contiguous` hand out frames below 4 GiB
    first, so DMA buffers and every existing user that stores a frame
    in 32 bits keep working. `pmm_alloc_high()` takes a frame above
    4 GiB, else 0.
  - `pmm_high_frames()` counts the frames above 4 GiB.
- **Identity map.** `paging_init` maps 0–4 GiB as today. It then maps
  only the usable E820 ranges above 4 GiB, in 2 MiB units, adding page
  directories as needed (one per GiB, from `pmm_alloc`). When the page
  tables cannot be had, `pmm_withdraw_high()` takes every free frame
  above 4 GiB out of use, so no frame without a mapping is handed out.
  - `paging_selftest` moves its test address out of the identity map,
    to `PAGING_SELFTEST_VIRT = 0x7F0000001000`, and gets a second check:
    when `pmm_high_frames() > 0`, a frame from `pmm_alloc_high` is
    written through the identity map and read back.
  - Boot log: `kernel: memory above 4 GiB: 1024 MiB`, or no line when
    there is none.
- **Container.**
  - `run-qemu.sh` and `compose.yml` as in "Machine and fallbacks";
    `TAMXOS_MACHINE` may be `pc` to go back.
  - `-vga std`, VNC `:10`, QMP and every port forward stay.
  - The boot log prints `run-qemu: machine q35, memory 3G`.
  - `run-qemu.sh` no longer replaces itself with QEMU: it starts QEMU in
    the background, passes SIGTERM and SIGINT on to it through a trap
    (so `docker stop` still reaches it), waits, and logs `run-qemu:
    qemu exited with status N`. A clean power off ends with status 0.
- **Script `scripts/platform-test.ps1`** (CRLF + BOM, `-Instance next`,
  the same shape as `reboot-test.ps1`):
  1. The last boot's log contains the `run-qemu: machine q35` line, the
     `acpi:` lines, `intr: apic mode`, `timer: apic timer` with `hpet`,
     `pci: ecam at`, the self-test, and on `next` the line about memory
     above 4 GiB (none on `tamxos`).
  2. `net` over SSH shows `irq` rising between two calls with traffic
     in between (the MSI-X path).
  3. `ticks` advances by about 100 per second (between 80 and 120 per
     second over 5 s), so the calibration is right.
  4. `poweroff` as admin. The kernel logs `kernel: powering off` and no
     reboot, QEMU exits with status 0, the container comes back, and
     the restart count rises by one; then SSH answers and the boot log
     is checked again.
- **Tests** (`kernel/tests/pmm_test.tmxl`, `paging_test.tmxl`): a fake
  E820 with a range above 4 GiB; low-first allocation; `pmm_alloc_high`;
  the identity mapping of the high range through the dry-run tables.

## Lead

- **Wiring in `kmain`.** `intr_init` replaces the separate `pic_init`;
  `timer_init(100)` replaces `pit_init(100)`. `paging_init` must
  already run before the LAPIC, I/O APIC, HPET and ECAM mappings, and
  `acpi_init` must run before page 0 is unmapped. So the order is:
  - `gdt_init`, `idt_init`, `pmm_init`, `paging_init`, `acpi_init`,
    `unmap_page(0)`, the line about memory above 4 GiB, `heap_init`;
  - `acpi_print`, `intr_init`, `intr_print`, `timer_init`,
    `timer_print`, `cpu.sti()`;
  - the run area, then `pci_use_ecam` before `pci_scan`, and the rest
    as before.

  The ACPI tables sit in E820 reserved or ACPI memory below 4 GiB,
  which the identity map covers.
- **Selftests.** `acpi`, `apic` (in APIC mode the spurious register has
  its enable bit; in PIC mode it passes), `hpet` (when present, the
  counter moves) and `pmm-high`.
- **Docs.** ADR 0028 (platform, fallbacks, the kept timer names), the
  guide (`poweroff`, the `net` and `pci` output), `docs/kernel/` and the
  roadmap. `CONTRIBUTING.md` gets the machine, the memory, the new script
  and `poweroff`. All of it also in German.
- **Deploy and test.** `tamxos-next` first: the whole suite plus
  `platform-test`. Then `tamxos` after the merge, which switches it to
  q35 as well.
