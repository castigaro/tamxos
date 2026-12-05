# M93 – PCIe and USB on the Pi (1.15.0)

The tenth round of [roadmap 8](../roadmap8.md) brings up the Raspberry
Pi 400's PCIe root complex and the VL805 USB controller behind it, so
the existing xHCI, HID and mass-storage drivers reach the built-in
keyboard, a mouse and USB sticks (ADR 0142).

The registers and steps were learned from Linux's
`drivers/pci/controller/pcie-brcmstb.c` and
`drivers/reset/reset-raspberrypi.c`, not copied (ADR 0119).

## Files

| File | Holds |
| --- | --- |
| `kernel/arch/a64/pcie.tmxl` | the BCM2711's root complex: its registers, the configuration access, `a64_pcie_start` |
| `kernel/arch/a64/boot.tmxl` | `a64_pcie_boot` from the device tree, the VL805's firmware (`a64_pcie_vl805`), the branch in `arch_boot_pci` |
| `kernel/pci.tmxl` | `pci_bridge_open`, `pci_use_offset` and the CPU address in `pci_bar_address`, `pci_use_dma`, `pci_dma_prepare`, `pci_dma_sync` |
| `kernel/fdt.tmxl` | `fdt_pci_dma_range`, both through `fdt_pci_window` |
| `kernel/usb/xhci.tmxl` | the hooks `xhci_dma_prep` and `xhci_dma_sync` |
| `kernel/usb/msc.tmxl` | the controller's buffers on 64-byte lines (`msc_dma`, `msc_buf`) |
| `kernel/arch/a64/mbox.tmxl` | the buffer on whole lines, stale answers read away, only the own answer |
| `kernel/main.tmxl` | points both hooks at `pci.tmxl`; `nic` skipped without a network card on PCI |
| `kernel/blkdev.tmxl` | `blkdev_card_root`: the card in the SD slot before the TamXOs disks |
| `kernel/arch/a64/mmu.tmxl`, `kernel/arch/x86/mmu.tmxl`, `kernel/arch/test/arch.tmxl` | `arch_dma_flags`, `arch_dma_clean` |

## The device tree

The node `/scb/pcie@7d500000` sits on the `scb` bus, whose `ranges`
translate its `reg` 0x7D500000 to 0xFD500000 (0x9310 bytes of
registers).

| Property | Value on the Pi 400 | Use |
| --- | --- | --- |
| `ranges` | 32-bit memory at bus 0xC0000000, CPU 0x600000000, 1 GiB | the outbound window and the BARs |
| `dma-ranges` | in the file bus 0 at CPU 0, 3 GiB; at boot the firmware writes bus 0x400000000 at CPU 0, 4 GiB | at most a lower DMA limit |
| `interrupts` | SPI 148 (`pcie`, `msi`) | not used |
| `interrupt-map` | INTA at SPI 143 | not used: the controller is polled |
| `dma-coherent` | absent | DMA misses the caches |

QEMU's `raspi4b` emulates no PCIe and drops the node before it hands
the tree over; the boot then says `pci: no host bridge in the device
tree`.

## The root complex

Registers by their byte offset from the base:

| Offset | Register | Use |
| --- | --- | --- |
| 0x0000 | the root port's configuration space | bus 0, device 0 |
| 0x00BC | the root port's link status (PCIe capability at 0xAC) | speed and width in the log |
| 0x0188 | inbound byte order | BAR2 little-endian (bits 2 and 3 clear) |
| 0x043C | the root port's class | 0x060400, a PCI-to-PCI bridge |
| 0x4008 | the bus's settings | SCB access, unsupported requests read as all ones, 128-byte bursts, RCB modes, SCB0's size in bits 27 to 31 |
| 0x400C, 0x4010 | outbound window 0: the bus address | 0xC0000000 |
| 0x402C + 8k | inbound windows BAR1 to BAR3: low word with the size field in bits 0 to 4, high word | BAR2 only |
| 0x4068 | state: root mode 0x80, data link up 0x20, PHY link up 0x10 | |
| 0x4070 | outbound window 0: base and limit in MiB, bits 4 to 15 and 20 to 31 | |
| 0x4080, 0x4084 | the MiB's upper bits of base and limit | 6 for 0x600000000 |
| 0x4204 | the PHY: bit 27 powers it down | cleared |
| 0x8000 | data window of a function beyond the root port | |
| 0x9000 | index: bus in bits 20 to 27, device 15 to 19, function 12 to 14 | |
| 0x9210 | resets: bit 1 the bridge, bit 0 PERST# | |

`a64_pcie_start(base, cpu, bus, size, dma)`:

1. the bridge in reset and PERST# asserted, 200 µs, the bridge out of
   reset, the PHY on, 200 µs;
2. the bus's settings;
3. BAR1 off, BAR2 at bus address 0 with the size of the RAM of
   `dma-ranges` rounded up to a power of two, BAR3 off; the size field
   is 0x1C to 0x1F for 4 to 32 KiB and 1 to 21 for 64 KiB to 64 GiB;
4. the state must say root mode, else `pcie: the controller is not in
   root mode`;
5. SCB0's size as log2 of the window less 15 (17 for 4 GiB);
6. the class, the outbound window, the byte order;
7. PERST# off, 100 ms, then the link polled every 5 ms for up to
   100 ms; both link bits, else `pcie: the link stays down`.

The waits count microseconds of `a64_pcie_clock`, `arch_us` unless the
host test sets its own.

## Configuration access

`a64_pcie_boot` points `pci_cfg_read` and `pci_cfg_write` at
`a64_pcie_cfg_read` and `a64_pcie_cfg_write`:

- bus 0: device 0, function 0 is the root port at the base plus the
  offset; every other device and function reads all ones;
- a bus beyond: device 0 only, as behind a PCIe port; the index takes
  the bus and function, the data window the offset;
- nothing beyond 4 KiB, and nothing beyond the root port while the link
  is down, since such an access aborts.

The index and the data window are two accesses; configuration access
happens at boot and from the shell's `pci`.

## The bus behind the bridge

`a64_pcie_boot(node)` after `a64_pcie_start`:

1. `pci_bridge_open(0, 0, 0, 1, 1, 0xC0000000, 0x100000000)`: buses 1
   to 1, the memory window over the outbound range (base 0xC000, limit
   0xFFF0 at 0x20), the I/O window at 0x1C and the prefetchable window
   at 0x24 closed (base above limit), memory decoding and bus mastering
   on;
2. `pci_scan`, which finds the root port and the VL805 (1106:3483) on
   bus 1;
3. `pci_use_offset(0x540000000)` and `pci_use_dma(0xC0000000, true)`:
   devices reach the RAM below the outbound window's bus address, the
   most an inbound window at bus address 0 gives; an entry of
   `dma-ranges` at bus address 0 can only lower it, one elsewhere would
   need an offset in every DMA address and is ignored;
4. `pci_assign` from the window [0xC0000000, 0x100000000), no INTx line;
5. for every xHCI beyond the root port the mailbox tag 0x00030058 with
   its address `bus << 20 | dev << 15 | func << 12` (0x100000), a
   millisecond's wait, and the BARs written again if they read
   differently afterwards;
6. one line: `pcie: link up at gen G xW, memory window at …, dma below
   …, N functions, B bars assigned, L usb firmware loaded`; before it
   one line per entry of `ranges` and `dma-ranges`.

## DMA without coherency

`pci_dma_prepare(addr, size)` (memory a driver keeps for its
controller):

- false when the range ends beyond `pci_dma_end` (devices reach only
  the first 3 GiB);
- on a host whose DMA misses the caches: the pages mapped again at
  their identity address with `PAGE_WRITE | PAGE_NO_EXEC | PAGE_GLOBAL`
  and `arch_dma_flags()`, then `arch_dma_clean`, so no dirty line
  written back later overwrites what the device wrote.

`pci_dma_sync(addr, size)` (a buffer a transfer reads or writes in
place): the same limit, and `arch_dma_clean` before the transfer and
after one into the buffer.

| Name | aarch64 | x86 | Stand-in |
| --- | --- | --- | --- |
| `arch_dma_flags()` | `PAGE_WRITE_THROUGH`, which the entry format makes normal non-cacheable (AttrIndx 2 of the loader's MAIR) | 0: devices snoop | 0 |
| `arch_dma_clean(addr, len)` | `dc civac` over the range, then `dsb sy` (`a64_clean_poc`) | nothing | nothing |

The xHCI driver:

- `xhci_init` readies the controllers' memory, `XHCI_MAX_CTRLS ×
  XHCI_AREA` bytes from the page-aligned start of `xhci_dma`: only pages
  wholly inside the static, so no neighbour whose atomics need cacheable
  memory turns non-cacheable;
- `xhci_scratchpads` readies its pages;
- `xhci_bulk` syncs the caller's buffer before the transfer and after
  one in; control and interrupt transfers go through bounce buffers in
  the controllers' memory;
- an `mmio@` store is preceded by `dmb oshst`, so the TRBs reach memory
  before the doorbell.

A buffer synced with `pci_dma_sync` takes whole 64-byte lines that
nothing else shares: the write-back after a transfer into it would
otherwise write a neighbour's dirty line, with the old bytes of the
buffer, over what the device wrote. The USB storage driver keeps its
CBW, CSW, sense data and data in `msc_dma` at 64-byte boundaries
(`msc_buf`).

## The mailbox

The firmware writes its answer into the mailbox buffer in RAM. On the
real Pi the call failed in some builds with the answer code 0 and the
tags filled: `a64_mbox_last`, which the call writes while it waits, lay
in the buffer's first cache line, and the clean after the answer wrote
that line back with the old code. Since 1.15.0:

- the buffer starts on a 64-byte boundary of `a64_mbox_room` with at
  least a line behind it, so it shares no line;
- the call reads away answers left in the mailbox before it writes;
- only the answer naming its buffer counts.

## The root disk

`blkdev_choose_root` takes a marked card in the machine's own SD slot
(kind `mmc`, `blkdev_card_root(true)`) after the disk the firmware
booted from and before any TamXOs disk; a card on another kind of disk
comes after them (`blkdev_card_root(false)`). On the real Pi a TamXOs
live stick, readable since this round, showed up as `ub0` with a blank
TamFS area, which the old order would have made the root and formatted
(`blkdev_test` 22).

## A card of any size

`scripts/write-stick.ps1` writes an SD card's image of 1 GiB onto a
larger card and then grows the partition of type 0x7F to the card's
end: the MBR entry's size, and the partition's last 4 KiB zeroed, so
the TamFS area is blank and the first start formats the whole card
(`Grow-CardPartition`). The image's first block of TamFS is blank
already. `-TargetFile` does the same into a file; `pi-boot-test`
boots a card of 2 GiB grown so (TamFS 1064960-4194303).

## The selftest

`nic` is skipped with `no network card on pci` when no function of
class 2 is on PCI (`pci_count_class`), as on the Pi, whose bus holds
only the USB controller; the Pi's Ethernet comes with M94.

## On the real Pi 400

Started over the network (ADR 0141):

```
pcie: range of space 2: bus 0x00000000c0000000 cpu 0x0000000600000000 size 0x0000000040000000
pcie: dma-range of space 2: bus 0x0000000400000000 cpu 0x0000000000000000 size 0x0000000100000000
pcie: bridge at 0x00000000fd500000 size 0x0000000000009310
pcie: link up at gen 2 x1, memory window at 0x0000000600000000 for bus 0x00000000c0000000, dma below 0x00000000c0000000, 2 functions, 1 bars assigned, 1 usb firmware loaded
usb: xhci 1106:3483 ports 5 slots 16 polled
usb: hub 2109:3431 on xhci0 port 1 ports 4
usb: keyboard+mouse 046d:c52b on xhci0 port 1.1
usb: keyboard+tablet 04d9:0007 on xhci0 port 1.4
```

The keyboard is 04d9:0007 behind the VL805's hub; the mouse came
through a Logitech receiver. The user logged in on the desktop with
both. `SELFTEST OK (17 checks, 3 skipped)`.

A card of 59.5 GiB written with `write-stick.ps1` came up with
`root disk mmc0 (mmc card, TamFS 1064960-124735487, …)`, formatted its
TamFS at the first start and set up 1977 MiB of swap, since the volume
is above 16 GiB.

## Tests

- `kernel/arch/a64/tests/pcie_test.tmxl` over 0x9310 bytes of RAM: the
  configuration access of the root port, of bus 1 and 2 with the link
  up and down, the size fields, and the registers `a64_pcie_start`
  leaves with a link that comes up, one that stays down and a controller
  out of root mode.
- `pci_test` 41 to 48: the CPU address of a BAR, the root port's
  buses and windows, the DMA limit, the count of a class.
- `blkdev_test` 22: the card in the SD slot stays the root beside a
  TamXOs stick, which is the root without it.
- `fdt_test` 100 to 104 on the fixture `pi.dtb`, which gains the PCIe
  node behind the `scb` bus.
- `pi-boot-test`: QEMU drops the node, and the boot goes on without USB.
- The real Pi over the network (ADR 0141).

## 1.15.1 – The screen on the Pi

TamX Invaders ran on the Pi but slowly. Two causes on aarch64:

- The identity map gives every 2 MiB block outside the RAM as device
  memory (`arch_mmu_device_unless_ram`). The firmware's framebuffer lies
  in the VideoCore's memory beyond the ARM's RAM, so every pixel store
  was a device write that waits for its answer, four per logical pixel
  at scale 2. `a64_mbox_screen` now maps the framebuffer again as normal
  non-cacheable memory (`PAGE_WRITE_THROUGH`), which buffers and merges
  the stores; the display reads the RAM past the caches anyway.
- `fb_base` is an `mmio@u32`, and the AArch64 code generator puts
  `dmb oshst` before every `mmio@` store. `fb_pixel` and `fb_row` now
  store through `fb_mem()`, the same address as a plain pointer, so no
  barrier stands between two pixels. x86 generates the same stores for
  both spaces.

QEMU's `raspi4b` and `virt` (ramfb in RAM) showed neither. On the real
Pi the game then ran better, but not yet smoothly; the rest is its own
f64 rendering in the code of the AArch64 generator, for M96.
