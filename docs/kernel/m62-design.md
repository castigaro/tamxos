# M62 – Handing devices over

ADR 0089 decides the shape; this page holds the details. Version
0.49.0 (0.49.1 after the Lenovo), the fifth milestone of roadmap 5: a PCI device leaves TamXOs and
becomes the guest's. Its registers appear in the guest's address space,
its DMA goes through the IOMMU of M57 (`docs/kernel/m57-design.md`)
with a copy of the guest's EPT tables, its interrupts reach the guest's
virtual CPU of M59b through a host vector, and when the guest ends the
device comes back to TamXOs. The device sits on the guest's PCI bus of
M60a (`docs/kernel/m60a-design.md`) beside the virtio devices.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/iommu.tmxl` | the driver of VT-d's DMA remapping in legacy mode: the root and context tables, the register sequences and invalidations, the per-device copy of a guest's EPT (`iommu_copies`), the fault records; `iommu_init`, `iommu_ready`, `iommu_unit_for`, `iommu_enable`, `iommu_disable`, `iommu_on`, `iommu_give`, `iommu_take`, `iommu_faults`, `iommu_fault_count`, `iommu_unit_ready`, `iommu_unit_on`, `iommu_unit_enable`, `iommu_domain_of`, `iommu_copy_ept`, `iommu_sl_free`, `iommu_table`; the hooks `iommu_reg_read`, `iommu_reg_write`, `iommu_frame`, `iommu_frame_free`, `iommu_cache_flush`, `iommu_log` |
| `kernel/pci.tmxl` | `PciDevice.owner`, `PCI_OWNER_FREE`, `PCI_OWNER_TAMXOS`, `PCI_OWNER_GUEST`, `pci_claim`, `pci_set_owner`, `pci_claim_class`, `pci_owner_name`, `pci_find_bdf`, `pci_parse_bdf`, `pci_hex_digit`; the owner in `pci_print` |
| `kernel/virtio_blk.tmxl`, `kernel/net/virtio_net.tmxl`, `kernel/net/e1000.tmxl`, `kernel/net/igb.tmxl`, `kernel/net/rtl8169.tmxl`, `kernel/ahci.tmxl`, `kernel/nvme.tmxl`, `kernel/usb/xhci.tmxl` | one `pci_claim` where each driver takes its device |
| `kernel/main.tmxl` | `pci_claim_class(3)` after `pci_print`, `iommu_init()` after `virt_init()` |
| `kernel/virt/shelliommu.tmxl` | the shell command `iommu [on|off]` |
| `kernel/virt/guest.tmxl` | `VM_PCI_PASS` 6, `VM_PCI_DEVS` 8, `VM_PASS_MAX` 2, `VM_PASS_MMIO_BASE`, `VM_PASS_IO_BASE`, `VM_PASS_IO_STEP`, `VM_PASS_VECTOR_FIRST`; the `pass_*` fields of `VmPciDev` and `Guest` |
| `kernel/virt/vmpass.tmxl` | the device model of a handed-over device: `vmpass_attach`, `vmpass_detach`, `vmpass_cfg_byte`, `vmpass_cfg_write`, `vmpass_io_in`, `vmpass_io_out`, `vmpass_irq` with the handlers `vmpass_irq0` to `vmpass_irq3` at 53 to 56, `vmpass_poll`, `vmpass_free_slot`, `vmpass_count`, `vmpass_io_dev`, `vmpass_why` |
| `kernel/virt/vmpci.tmxl` | `vmpci_add_pass`; the configuration bytes of a `VM_PCI_PASS` slot go to vmpass |
| `kernel/virt/vmdev.tmxl` | the ports `0xC200` to `0xC3FF` go to `vmpass_io_in`/`vmpass_io_out`; the virtio ports of a slot that holds a handed-over device read all ones |
| `kernel/virt/vmint.tmxl` | `vmint_poll` calls `vmpass_poll` first |
| `kernel/nvme.tmxl` | `NvmeCtrl.released`, `nvme_ctrl_of`, `nvme_release`, `nvme_reclaim`, `nvme_ctrl_busy`, `nvme_disk_slot` |
| `kernel/blkdev.tmxl` | `blkdev_refresh`, `blkdev_away`, `blkdev_driver_index`; `blkdev_find` skips a disk that is away |
| `kernel/virt/vm.tmxl` | `VmStartDevs`, the start codes 10 to 15, `vm_pci_index`, `vm_pass_give`, `vm_pass_back`; `vm_start_linux` takes the devices, `vm_end` gives them back |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm start … pci <bdf>`, `shell_vm_start_devs`, `shell_vm_device_fail`, the listing's `pci` part, the usage and help lines, the owner on every `pci` line, the hook of `iommu`, `disks` without an away disk |
| `kernel/virt/ept.tmxl` | `EPT_SHARED` moved from bit 11 to bit 52 |
| `docker/run-qemu.sh` | the one-shot file `/data/passnic` |
| `docker/guest/make-guest.sh` | the modules `e1000e`, `nvme_core`, `nvme` and the HD audio set, resolved from `modules.dep` |
| `kernel/virt/tests/iommu_test.tmxl`, `vmpass_test.tmxl` | host tests of the new parts |
| `kernel/tests/nvme_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl`, `vmdev_test.tmxl`, `ept_test.tmxl` | the additions to the existing tests |
| `scripts/pass-test.ps1` | the hand-over on `tamxos-next` |

## The IOMMU driver

### The tables

`kernel/virt/iommu.tmxl` drives VT-d's DMA remapping in legacy mode on the
units of `virt_units` (M57). Its state is plain statics of the first
core; every public procedure is `in any` and runs on the first core
(`kmain`, `vm_start_linux`, `vm_end`, the shell). A unit is used only
when its `CAP` offers pass-through and four-level tables (SAGAW bit 2);
without such a unit `iommu_ready()` is false and nothing is switched on.

Each usable unit gets a root table, one page of 256 entries of 16
bytes, one per bus (bit 0 present, bits 63:12 the context table). Each
bus that holds a device of `pci_devices` gets a context table of 256
entries by `dev × 8 + func`: the low qword holds present (bit 0), the
translation type (bits 3:2, `10` pass-through, `00` second-level) and
the second-level root (bits 63:12); the high qword the address width
(bits 2:0) and the domain id (bits 23:8). Every function the PCI scan
found gets a pass-through entry in domain `IOMMU_DID_HOST` (1) with the
largest width SAGAW offers. A function the scan did not find stays
absent, so its DMA is blocked once its unit translates. The frames are
zeroed `PMM_OWN_KERNEL` pages from the hook `iommu_frame`.

### The register sequences

The registers are read and written through `iommu_reg_read(base, off,
bytes)` and `iommu_reg_write(base, off, bytes, v)`, uncached MMIO by
default. Every write of `GCMD` (0x18) is `(GSTS & 0x96FFFFFF) | bit`, so
a command never clears a one-shot bit by accident and keeps TE as it
is.

`iommu_init` (`in boot`, right after `virt_init`) does per unit:

1. translation off first when `GSTS.TES` is set;
2. `FECTL` (0x38) = IM, so fault events never raise an interrupt;
3. the caches flushed (`iommu_cache_flush`, `wbinvd`) when `ECAP.C` is
   0, as on QEMU's unit, since the unit then reads the tables from
   memory, not through the cache;
4. `RTADDR` (0x20) = the root table, `GCMD.SRTP` (bit 30) set and
   `GSTS.RTPS` awaited;
5. the invalidation: `GCMD.WBF` when `CAP.RWBF`, then `CCMD` (0x28) =
   ICC global, polled until bit 63 clears, then the IOTLB register at
   `ECAP.IRO × 16 + 8` = IVT global with drain read and write, polled
   the same way.

It leaves translation off and logs `iommu: <n> units ready` or `iommu:
none`. A command that does not finish within `IOMMU_POLLS` logs `iommu:
invalidation timed out`.

`iommu_give` and `iommu_take` change one context entry in four steps:
the low qword to 0 (not present), the invalidation, the high qword
written, the low qword written, the invalidation again. The
invalidations are always global, both the context cache and the
IOTLB; QEMU's unit is in caching mode (`CAP.CM`), so every change needs
one, and a real chipset accepts them. In `CCMD` the source id is in
bits 31:16 and the domain id in bits 15:0.

### The copy of the EPT

The IOMMU does not walk the guest's EPT tables: an EPT leaf carries the
memory type in bits 3 to 6, which a unit without memory type support
reserves (ADR 0089). `iommu_copy_ept(ept_root, taken)` walks the four
EPT levels once and builds second-level tables of its own. An entry
with any of bits 0 to 2 is present; a leaf becomes `(e &
0x000FFFFFFFFFF000) | 3` (read and write, `IOMMU_SL_RW`, the address
`IOMMU_SL_ADDR`), a directory entry the next copied table `| 3`; bits 2
to 11 and bit 52 are dropped. When a frame runs out, everything taken
is freed and the answer is 0. `iommu_sl_free(table, level)` frees the
copy's tables and never the guest's pages.

The copy is kept per device in `iommu_copies` (`IOMMU_COPIES` 8:
`host` the index in `pci_devices` plus one, `root`, `frames`;
`iommu_host_of`, `iommu_copy_drop`, `iommu_copy_frames`). A 256 MiB
guest's copy takes 131 frames for its RAM (128 page tables, a page
directory, a PDPT, a PML4), 133 with the MSI-X pages of the bus, and
one more page table per handed-over 2 MiB of BAR space. These frames
are the kernel's, not counted in the guest's `g.frames`.

### Translation per unit

`iommu_give(d, ept_root, did)` finds the device's unit
(`virt_unit_of`), takes the device's slot in `iommu_copies` or a free
one (`iommu: no room for another device`), makes the copy (`iommu:
no frames for the device's tables`), rewrites the context entry to
`root | 1` with width 2 (four levels, 48 bits) and the domain `did`,
then frees the copy of an earlier give of the same device and records
the new one, and switches translation on for that unit only
(`iommu_unit_enable`: `GCMD.TE`, `GSTS.TES` awaited, `iommu:
translation on, unit K`). A second unit, such as a graphics unit on a
real chipset, stays out of it. It is false when the unit has no
tables, the root is 0, or the did is 0, 1 or above 0xFFFF; when the
invalidation times out the new copy is kept, since the unit may be
walking it.

`iommu_take(d)` puts the entry back to pass-through in
`IOMMU_DID_HOST`, invalidates, then frees the copy; when the rewrite
fails the copy stays. Translation stays on for the machine's life.
`iommu_enable` turns every unit on (the shell's `iommu on`),
`iommu_disable` every unit off (`iommu: translation off`).
`iommu_domain_of(d)` is the device's did, plus `1 << 16` when its
entry translates, 0 when it has none.

### The faults

`iommu_faults(out, cap)` gives the text of `FSTS` (0x34; bit 1 PPF, bit
0 PFO) and of every fault recording register (at `CAP.FRO × 16`,
`CAP.NFR + 1` of them) with bit 127 set: `faults: N[, overflow]`, then
one line per record, `fault reason 0x05 read 00:03.0 at
0x0000abcde000` – the reason (bits 103:96), read or write (bit 126),
the source id (bits 79:64) as `bus:dev.fn` and the page (bits 63:12).
A record is cleared when it is read, writing 1 to its F bit, and the
status by writing its bits back; the last `IOMMU_FAULTS_KEPT` (8)
records are kept, so they keep showing. `iommu_fault_count()` counts
what was ever seen. Nothing polls the faults but the shell and the
test.

## The owners

`PciDevice.owner : u8` is appended: `PCI_OWNER_FREE` 0,
`PCI_OWNER_TAMXOS` 1, `PCI_OWNER_GUEST` 2 plus the guest's slot.
`pci_claim(d)` sets TamXOs' owner, `pci_set_owner(d, owner)` any.
Each driver claims where it has taken its device:

| Driver | Where |
| --- | --- |
| virtio-blk | `virtio_blk_init`, when the start succeeded |
| virtio-net | `virtio_net_init`, after the start succeeded |
| e1000 | `e1000_probe`, in its `if ok then` |
| igb | `igb_probe`, in its `if ok then` |
| Realtek | `rtl_probe`, in its `if ok then` |
| AHCI | `ahci_controller` after ABAR is mapped, every controller |
| NVMe | `nvme_setup` after `c.func`, every controller, so a reclaim claims again |
| xHCI | `xhci_setup` at its start, every controller |

The display adapter is claimed in `kmain` by `pci_claim_class(3)`
right after `pci_print`, since the framebuffer comes from the firmware.
`pci_print` adds ` owner <name>` to a boot log line only when the owner
is not free; the shell's `pci` names the owner on every line (`free`,
`tamxos`, `guest N`, `pci_owner_name`). `pci_find_bdf(bus, dev, func)`
finds a device, `pci_parse_bdf` reads `00:1f.3` (hex bus and device,
decimal function).

## The device model

### On the bus

`VM_PCI_DEVS` is 8 now. A Linux guest with a disk has 1 blk, 2
console, 3 net, 4 vsock, 5 shm; a handed-over device takes the first
free slot (`vmpass_free_slot`, `VM_PCI_DEVS` when none), at most
`VM_PASS_MAX` (2) per guest. `vmpci_add_pass(g, n)` marks the slot
`VM_PCI_PASS` (6), and its configuration bytes go to
`vmpass_cfg_byte`/`vmpass_cfg_write`. The virtio ports of such a slot
read all ones and take nothing.

### Attach and the BARs

`vmpass_attach(g, n, d)` (`in any`, first core, called after
`vmpci_setup` and `vmshm_make`) copies the real header into
`pass_hdr` and sizes the real BARs with the device's decode off: read,
write all ones, read the mask, write the value back; a 64-bit BAR is
kept whole at its lower index. Memory BARs are laid out from
`max(g.pass_mmio_next, VM_PASS_MMIO_BASE)` (`0xE8000000`; since
0.50.0 `0xC0000000`, largest first, ending below `VM_SHM_BASE`
`0xE0000000`, with the expansion ROM's shadow after them) upwards,
each aligned to its size and at least a page, ending below the MSI-X
pages at `0xFEB00000`; the second device follows the first, and
`pass_mmio_next` does not move back on detach. A BAR smaller than a
page sits at its real offset inside its page, so the other bytes of
that host page are visible too. Every page is mapped with
`ept_map_bits(g.ept, gpa, host, EPT_RWX | EPT_SHARED, &taken)`: no
memory type bits, so uncached, and `EPT_SHARED`, so `ept_free` never
hands device memory to the pmm; the tables taken count in `g.frames`.

The MSI-X hole: when the device has an MSI-X capability, only the pages
of its table (`pass_hole_lo` to `pass_hole_hi`) are left out of the
EPT, not the whole BAR, since QEMU's NVMe keeps its table inside BAR0.
The guest cannot reach the table.

An I/O BAR sits inside the device's block of 256 ports
(`VM_PASS_IO_STEP`), the first free of `0xC200` and `0xC300`, aligned
to its size; a larger I/O BAR is refused. The real device's command
register gets 0x407: memory, I/O and bus master on, INTx off. Attach is
false, with the reason in `vmpass_why`, when no slot is free, the
layout would reach `0xFEB00000`, a frame runs out, or the device has
neither MSI nor MSI-X.

### The configuration proxy

The guest sees bytes 0 to 0x3F from the header copied at attach, with
these differences:

| Offset | What the guest sees |
| --- | --- |
| 0x04 command | the guest's own (memory, I/O, bus master writable); not copied to the real device |
| 0x06 status | the capabilities bit only |
| 0x10 to 0x27 | `pass_bar[i]` with the real BAR's I/O bit or memory type bits; a write of all ones reads the size mask; the addresses never move |
| 0x34 | `VM_PASS_CAP_MSI` 0x50 |
| 0x3C, 0x3D | the line `irq_reg`, the pin 0 |
| 0x40 to 0xFF | the model's MSI capability at 0x50; zero inside the real function's capabilities; every other byte the real function's, read and written through ECAM (0.49.1) |

The MSI capability at 0x50 is the model's: id 5, next 0, control with
bit 7 (64-bit) set and bit 0 writable, the address at 0x54 and 0x58,
the data at 0x5C. The real device's PCIe, MSI-X and power management
capabilities are hidden. Every byte outside the header and the
capabilities is the device's own register space, which the guest's
driver reads and writes on the real function (since 0.49.1): the mask
`pass_own`, built at attach by `vmpass_own_build` from the capability
list with each capability's length by its id (`vmpass_cap_len`), marks
the model's bytes, and the rest goes through the function's ECAM
address `pass_ecam`, taken at attach, since the exit runs on a core,
where the `pci_cfg_*` hooks are out of reach; without ECAM those bytes
read zero and drop writes, as every byte above 0x3F did in 0.49.0. The
reason is the Lenovo's HD audio controller: Linux clears its no-snoop
bit there (`DEVC` at 0x78, bit 11), and with the write dropped the
controller's DMA bypassed the processor's caches while the driver
assumed coherent memory, which hung one start in three in the driver's
command ring.

### The interrupt

The real device's interrupt is set up once, at attach, not when the
guest writes its MSI: guest exits run on a core, where the `pci_cfg_*`
hooks, `pci_ecam_base` and `intr_msi_address()` (since M85c `arch_msi_address()`) are statics of the
first core, and the address would name the core's APIC. A device with
MSI gets the host message `intr_msi_address()` and
`intr_msi_data(VM_PASS_VECTOR_FIRST + k)` for the guest in slot `k`; a
device with MSI-X but no MSI (QEMU's NVMe) gets entry 0 of its real
table pointed at the same vector (`pci_msix_enable(d, 0, v)`). The
guest's writes only change the virtual capability and `pass_vector`,
which takes the low byte of the data; the guest's address is ignored.

The handlers `vmpass_irq0` to `vmpass_irq3` sit at vectors 53 to 56
(49 is the network, 50 xHCI, 51 and 52 the IPIs). Each calls
`vmpass_irq(k)` on the first core: `pass_pending` set with an atomic
store, `smp_wake(c)` (IPI 52) to each core whose `core_slots[c].held`
is the guest's entry, so a running guest exits its slice with an
external interrupt and `core_run_guest` (since M85d `virt_core_run`) re-enters through
`vmx_inject`, `vmint_poll` and `vmpass_poll`; `irq_wake()` for a halted
guest, which the first core polls through `proc_halt_wakes`; then
`intr_eoi_vector()`. `vmpass_poll(g)`, first in `vmint_poll`, takes the
flag with `atomic.swap` and, while the guest has MSI on, raises the MSI
vector of every handed-over device with `vmapic_request`; while the
guest leaves MSI off, it pulses the device's 8259 line instead
(`vmpic_set_line` high and low), the line the configuration proxy shows
as interrupt pin A: `VM_PASS_LINE_FIRST` 5 for the first device, 7 for
the second, both free of the guest's other devices. That is the legacy
fallback of a driver whose MSI self-test fails: QEMU's `e1000e` does not
implement the RXSEQ cause in its interrupt mask (all ones read back
`0x01F782D7`), the cause Linux's driver fires at itself, so on that
model the driver always falls back and, with pin 0 and no line, got
IRQ 0 and failed to open. Two devices
of one guest share one host vector (until 0.50.0, which gives each
device its own, `docs/kernel/m63-design.md`), so a driver may get an
interrupt it did not cause; `pass_vector` is the last vector the guest programmed.

### The I/O forward

`vmdev_in_at`/`vmdev_out_at` send the ports `0xC200` to `0xC3FF` to
`vmpass_io_in(g, n, off, size)` and `vmpass_io_out(g, n, off, size,
value)` (`vmpass_io_dev` finds the device), which reach the real port
`real_io_base + off` through a `port@` pointer of the access's width.
Host tests replace the ports through switches, not procedure values,
since a call through a value is not allowed on a core:
`vmpass_ports_fake`, `vmpass_port_answer`, `vmpass_port_seen`,
`vmpass_port_count` (statics `in core`).

### Detach

`vmpass_detach(g, n)` turns bus mastering off, MSI and MSI-X off, then
issues a function-level reset when the PCIe device capabilities offer
one (offset 4, bit 28; device control offset 8, bit 15) and waits 100
ms through the hook `vmpass_wait`. The BARs, the cache line register
and the interrupt line are written back from the saved header and the
command register gets its value from before the attach. The EPT leaves
of the BARs are cleared with `ept_unmap` (device memory, nothing is
freed) and the slot is zeroed.

### Deviations from the brief

- The MSI of the real device is programmed at attach, not on the
  guest's MSI write (the reason is above).
- The guest's command register is not mirrored to the real device,
  which keeps 0x407 while the guest holds it.
- A device with MSI-X but no MSI is accepted, through entry 0 of its
  real table.
- Only the MSI-X table's pages are left out of the EPT, not the BAR
  that holds it.
- Device pages carry `EPT_SHARED`, so `ept_free` leaves them alone.
- The port hooks are switches, and the reset wait is a hook.
- The `Guest` fields `pass_mmio_next`, `pass_host` and `pass_was_nvme`
  and the `VmPciDev` fields `pass_hdr`, `pass_host_bar`,
  `pass_hole_lo`, `pass_hole_hi`, `pass_cap_msi`, `pass_cap_msix`,
  `pass_pages` and `pass_msi_ctrl` were added beside the brief's.

## The hand-over

### vm_start_linux

`vm_start_linux(name, n, mib, uid, admin, devs, out)` takes a
`VmStartDevs` (`n`, `bdf : [u64; 2]` as `bus << 16 | dev << 8 | func`,
`failed`), 0 for none. After `vmpci_setup` and `vmshm_make`,
`vm_pass_give(g, k, i, bdf)` runs for each device in order and checks
everything before it changes anything:

| Check | Code | Message |
| --- | --- | --- |
| the function exists (`vm_pci_index`) | 10 `VM_START_NO_DEVICE` | `vm: no such device` |
| the owner is free, or it is TamXOs' own NVMe controller | 11 `VM_START_DEVICE_BUSY` | `vm: device <bdf> in use by <owner>` |
| the IOMMU is ready with a unit for the device | 12 `VM_START_NO_IOMMU` | `vm: no iommu for the device` |
| the device has MSI or MSI-X | 15 `VM_START_NO_MSI` | `vm: device <bdf> has no msi` |
| a free slot on the guest's bus (`vmpass_free_slot`) | 13 `VM_START_DEVICE` | `vm: device <bdf> cannot be handed over` |

Then `nvme_release` for an NVMe controller, `vmpass_attach` (13 when
it fails), `iommu_give(d, g.ept, IOMMU_DID_GUEST + k)` (14
`VM_START_IOMMU`, `vm: iommu refused the device`), `pci_set_owner(d,
PCI_OWNER_GUEST + k)`, recorded in `g.pass_host` and
`g.pass_was_nvme`. Only an attach or IOMMU failure undoes the release
of that device; devices given before it go back through `vm_end`. The
owner `in use by` names is the actual one, `tamxos` or `guest N`.

### vm_end

`vm_end` gives the devices back in reverse order before anything else,
before `ept_free`: `vm_pass_back` runs `vmpass_detach`, `iommu_take`,
sets the owner free and calls `nvme_reclaim` when it was TamXOs' NVMe.
If `iommu_take` fails there, the failure is logged and the context
entry still points at the copy, which then stays; bus mastering is
off by then.

### The NVMe release and reclaim

`nvme_release(d) -> bool` (`in any`, first core, enters `fs` itself
through `nvme_release_in`) refuses when the function has no controller
(`nvme_ctrl_of`), when it is released already, or when one of its disks
is the root or holds a mount (`nvme_ctrl_busy`, `nvme: controller
bb:dd.f is in use`). Otherwise it clears `CC.EN`, waits for `CSTS.RDY`
0 (a timeout logs `does not stop` and refuses), marks the controller
failed and `released`, sets its namespaces' sectors to 0, runs
`blkdev_refresh()` and logs `… released`.

The disk entry stays in place: mounts and cached device numbers
(`mnt_dev`, `ntfs_dev`, `ex_dev`, `e4_dev`, the FAT mount's device, the
root index) are positions in the disk table, so nothing is compacted
and no `blkdev_scan` runs. An NVMe entry with 0 sectors is away
(`blkdev_away`): `disks` leaves it out, `blkdev_find` does not find it
by name, and I/O to it fails.

`nvme_reclaim(d) -> bool` writes BAR0 to BAR5 back from `d.bar`, since
the function-level reset may have cleared them, sets memory, bus master
and INTx-disable in the command register, runs `nvme_setup` again on
the same controller index (its `pci_claim` makes the owner TamXOs'
again) and `blkdev_refresh()`. `nvme_add_namespaces` puts a namespace
seen before the release back into its old place (`nvme_disk_slot`), so
`nvme0` keeps its name.

## The shell

- `vm start <name> [<MiB>] [pci <bus:dev.fn>]...` names up to two
  devices (`shell_vm_start_devs`); a bdf not on the bus is `vm: no such
  device` before anything starts. `shell_vm_device_fail` prints the
  messages above. `SHELL_VM_USAGE` and the help line include `[pci
  <bdf>]`.
- The `vm` listing adds ` pci <bdf>[,<bdf>]` after `shm`.
- `pci` names the owner at the end of every line: `00:05.0 8086:10d3
  class 02/00 guest 0`.
- `iommu` (any user, `kernel/virt/shelliommu.tmxl`) prints one line per
  unit, `unit K at 0x… translation on|off, caching mode yes|no,
  domains: host pass-through N devices[, guest S bb:dd.f]`, then
  `faults: none` or the fault lines; `iommu: none` without a unit.
  `iommu on` and `iommu off` are for admins; `off` is refused while a
  guest holds a device (`iommu: a guest holds a device`).
- `disks` leaves out a disk that is away while a guest holds its
  controller, and lists it again with the same name after the guest.

## The container and the guest image

`docker/run-qemu.sh` takes a one-shot file `/data/passnic`, removed at
once like `/data/iommu`: it adds `-netdev user,id=net1 -device
e1000e,netdev=net1` after TamXOs' own card and logs `run-qemu: one-shot
second network card e1000e`. With `/data/iommu` beside it, the card is
behind QEMU's Intel IOMMU; TamXOs has no driver that takes an `e1000e`
as its second card, so `pci` lists it `free`.

`docker/guest/make-guest.sh` works the module list out from
`/lib/modules/<version>/modules.dep` at build time: for each wanted
module its dependencies in reverse order, as modprobe loads them, then
the module, duplicates skipped; names match with dashes or
underscores; `.ko.xz` is unpacked and plain `.ko` copied. A module built
into the kernel (`modules.builtin`) is skipped with a note; one that is
neither stops the build with `make-guest: module <m> missing in
Debian's kernel <version>`, and so does a missing `modules.dep` or an
unknown compression. After the modules of M60 and M61 come `e1000e`,
`nvme` with `nvme_core`, the codec drivers `snd_hda_codec_generic`,
`snd_hda_codec_realtek` and `snd_hda_codec_hdmi`, and `snd_hda_intel`
with `soundcore`, `snd`, `snd_timer`, `snd_pcm`, `snd_hwdep`,
`snd_hda_core`, `snd_hda_codec`, `snd_intel_sdw_acpi`,
`snd_intel_dspcfg` and whatever else `modules.dep` names. The codec
drivers come before the controller's driver: on a full system the
controller asks for them through `request_module` when it has found
its codecs, which the initramfs cannot answer, and the probe then ends
with `Cannot probe codecs, giving up` and no sound card. `/init` loads
them after the existing ones.

## Tests

- `kernel/virt/tests/iommu_test.tmxl` (1 to 24): a register model with
  QEMU-like `CAP` and `ECAP`, a DMAR table with one unit for all
  devices and one without pass-through; the tables built (every listed
  function in pass-through, the unlisted absent), the sequences of
  `iommu_init` and `iommu_enable` seen in the model, `iommu_give`
  rewriting one entry and invalidating, `iommu_take` restoring it, a
  fault record decoded, `iommu_ready` false without pass-through. 21
  to 24 run a real pmm over 600 frames with a guest EPT of 1 MiB, a
  shared page at 2 MiB and a device page at `0xFEB00000`: the copy
  takes 7 frames, each entry holds only bits 0 and 1 and the address,
  every EPT leaf is found again with its frame, unmapped addresses
  stay absent, a second give frees the first copy, and after the take
  `pmm_free_frames` is back and the EPT untouched.
- `kernel/virt/tests/vmpass_test.tmxl`: three model devices behind the
  `pci_cfg_*` hooks; the BARs probed and restored, laid out and
  aligned, the EPT leaves at the guest addresses without memory type
  bits, the MSI-X pages unmapped, the real command register; the
  guest's configuration reads (ids, status, BARs, size masks, the
  capability list ending at the MSI capability, the hidden ones zero);
  the MSI write taking `pass_vector`; the I/O forward through the port
  switches; `vmpass_irq` setting the flag and `vmpass_poll` injecting
  the vector; detach clearing the leaves and the slot; a device without
  MSI refused, one with MSI-X only accepted; two devices at once;
  `ept_free` leaving device pages alone.
- `kernel/tests/nvme_test.tmxl` (100 to 108): a release refused for the
  root and for a mount with no register touched, the disable sequence,
  the entry away, the name gone and I/O refused, a second release
  refused, the reclaim's command register and `nvme0` back with its
  data, a second reclaim refused.
- `kernel/tests/proc_test.tmxl` (453): the refusals without hardware
  and `vm_end` giving a device back. `kernel/tests/shell_test.tmxl`:
  the usage and help strings (83 help lines), the `pci` parsing, `vm:
  no such device`, the owner in the `pci` listing.
  `kernel/virt/tests/vmdev_test.tmxl`: the port past the bus is `0xC400`.
  `kernel/virt/tests/ept_test.tmxl`: `EPT_SHARED` at bit 52.
- `scripts/pass-test.ps1` (`tamxos-next` only) checks it live:
  1. the guest's files from the helper, whose module list must hold
     `e1000e`, `nvme_core`, `nvme` and `snd_hda_intel`, and `vm disk
     linux 64`;
  2. a restart with `/data/iommu` and `/data/passnic`: both `run-qemu:
     one-shot` lines, `SELFTEST OK`, `virt: iommu 1 units`, `iommu: 1
     units ready`;
  3. `pci` lists `8086:10d3 … free` and `1b36:0010 … tamxos` (both
     bdfs read from the lines), `iommu` shows `unit 0 at 0xfed90000
     translation off`, a pass-through count above 0 and `faults: none`;
  4. `vm start linux 256 pci <bdf>` to the prompt without an Oops;
     `iommu` translation on with `guest k <bdf>`, `pci` `guest N`, `vm`
     `pci <bdf>`; in the guest the card under `/sys/bus/pci/devices`,
     `eth1` bound to `e1000e`, a lease from `udhcpc -i eth1` within 20
     s, trixie's Release file through `wget` with `Codename: trixie`,
     `rx_bytes` above 10000, `/proc/interrupts` naming `eth1`; `faults:
     none`; after `vm stop` `pci` says free, the pass-through count is
     back and there are no faults;
  5. the NVMe: `disks` lists `nvme0`, `vm start … pci <nvme bdf>`
     makes `disks` lose it and `pci` name the guest; the guest finds
     `/dev/nvme0n1`, formats it with `mke2fs`, writes the marker
     `PASS-NVME`, unmounts and syncs; `faults: none`; after `vm stop`
     `pci` says `tamxos` and `disks` lists `nvme0` with the same
     sectors; a second guest reads `PASS-NVME`;
  6. in `finally` a plain restart: neither one-shot line, `virt: iommu
     none`, no `8086:10d3` in `pci`, `vm start linux` to the prompt and
     stopped, `version` answers.

  Section 5 formats the test disk `nvme.img` with ext2, so a TamXOs
  install left there by `disk-test` or `stick-test` is gone afterwards.

## Known limits of M62

Two devices per guest, one MSI vector per device: no MSI-X for the
guest, no multiple-message MSI, INTx only as a pulse of a line per host
message, no interrupt remapping, no
hot-plug and no hand-over to a running guest. Two devices of one guest
share one host vector (until 0.50.0), so each driver may see interrupts
the other caused; the guest's MSI address is ignored. A device behind a bridge is
covered only as the IOMMU's scopes name it; PCIe ACS is not checked.
Functions not in `pci_devices` have no context entry, so their DMA is
blocked once their unit translates: the overflow past 128 devices and
the requester-id aliases of conventional PCI bridges. RMRR devices are
covered only when they are in the table, which they normally are. The
IOMMU's copy is taken once at the hand-over; a later `ept_map` or
`ept_unmap` while the device is out is not seen until the device is
given again, and its frames are the kernel's, not the guest's. A BAR
whose host address is not page-aligned exposes the rest of its host
page; an I/O BAR above 256 ports is refused; guest changes to the real
device's state other than the MSI and command bits are not copied. The
reason `vmpass_attach` gives (`vmpass_why`) is neither printed nor
logged. A release does not check stepped jobs on the disk (`ext4
info`, `shrink`), only the root and mounts; `parts` still lists an away
NVMe entry as a disk of 0 MiB. If `iommu_take` fails at `vm_end`, the
context entry keeps pointing at the copy, which is not freed, with bus
mastering off. Translation, once on, stays on for the machine's life.
On the Lenovo (M710t, Kaby Lake PCH, one VT-d unit covering all
devices) the hand-over of the HD audio controller `00:1f.3`
(`8086:a2f0`, which TamXOs has no driver for) runs since 0.49.1: the
unit's translation goes on at the first `vm start … pci 00:1f.3` with
no fault, the guest's `snd_hda_intel` probes the codecs through the
IOMMU's copy of the EPT, binds the Realtek ALC662 and registers the
card `HDA Intel PCH` with its PCM devices, about 1300 interrupts pass
through the host vector during the probe, and after `vm stop` the
controller is free again, `iommu` still on with every device in
pass-through. Two things were missing in 0.49.0 and are in 0.49.1:
the codec drivers in the guest image, and the device's own
configuration registers for the guest (the no-snoop bit above), which
hung one start in three.

## What comes next

M63, the GTX 1650 in the guest: the card handed to the guest on the
big Lenovo the same way, with NVIDIA's Linux driver in the guest.
