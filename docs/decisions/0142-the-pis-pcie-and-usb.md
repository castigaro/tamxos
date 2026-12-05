# ADR 0142 – The Pi's PCIe and USB

Status: accepted (1.15.0)

## Context

After M92 the Raspberry Pi 400 starts TamXOs from its SD card and keeps
its files there, but takes input only on the serial console: its
built-in keyboard, a mouse and USB sticks sit on USB (ADR 0139, ADR
0140).

The Pi's USB 2 and USB 3 ports and the keyboard hang off a VIA VL805,
an xHCI controller behind the BCM2711's PCIe root complex:

- The root complex is Broadcom's `brcm,bcm2711-pcie` at 0xFD500000. It
  has no ECAM: the root port's own configuration space lies at the start
  of its registers; a function beyond it is reached through an index
  register (bus, device, function) and a data window, and only with the
  link up, since an access without it aborts.
- After its reset the controller needs its PHY powered, its inbound and
  outbound windows set, the class of a bridge for its root port, and
  PERST# released; then the link comes up within 100 to 200 ms.
- The device tree's `ranges` put the bus addresses 0xC0000000 to
  0xFFFFFFFF at the CPU addresses 0x600000000 to 0x63FFFFFFF.
  `dma-ranges` in the file let devices reach the first 3 GiB of RAM at
  bus address 0; on the Pi 400 the firmware rewrites it at boot to all
  4 GiB at bus address 0x400000000. The node has no `dma-coherent`: DMA
  misses the CPU's caches.
- The Pi 400 keeps the VL805's firmware in no EEPROM of its own, and
  PERST# loses it. The Pi's firmware loads it when the kernel names the
  controller's PCI address with the mailbox tag 0x00030058.
- QEMU's `raspi4b` emulates no PCIe and drops the node from the device
  tree it hands over.

The registers and the steps were learned from Linux's
`drivers/pci/controller/pcie-brcmstb.c` and
`drivers/reset/reset-raspberrypi.c`, not copied (ADR 0119).

## Decision

- **The root complex** (`kernel/arch/a64/pcie.tmxl`; `boot.tmxl` brings
  it up when the device tree names `brcm,bcm2711-pcie`):
  - the bridge's reset and PERST#, the PHY on, the bus's settings (128
    byte bursts, unsupported requests read as all ones);
  - inbound window BAR2 at bus address 0 over the RAM below the
    outbound window's bus address (3 GiB), rounded up to a power of two
    (4 GiB), BAR1 and BAR3 off; an entry of `dma-ranges` at bus address
    0 can only lower the limit, and one elsewhere is ignored, since it
    would need an offset in every DMA address;
  - the root port shows class 0x060400;
  - outbound window 0 from the device tree's 32-bit memory range;
  - PERST# off, 100 ms, then up to 100 ms more for the link.
- **Configuration access** goes through `pci.tmxl`'s hooks
  `pci_cfg_read` and `pci_cfg_write`: bus 0 holds only the root port at
  the registers' base, a bus beyond it only device 0.
- **The bus behind it:** `pci_bridge_open` gives the root port buses 1
  to 1 and the memory window over the whole outbound range, closes its
  I/O and prefetchable windows and turns on its memory decoding and bus
  mastering. `pci_scan` and `pci_assign` then work as on QEMU's `virt`
  (ADR 0138).
- **Bus and CPU addresses differ:** `pci_use_offset` sets what a memory
  BAR's bus address is short of its CPU address; `pci_bar_address`
  returns the CPU address.
- **DMA** (`pci_use_dma`, `pci_dma_prepare`, `pci_dma_sync`): devices
  reach only the RAM below the end of `dma-ranges`, and on a host
  without `dma-coherent`:
  - the memory a driver keeps for its controller is mapped as the
    architecture wants it (`arch_dma_flags`: normal non-cacheable on
    aarch64, none on x86, whose devices snoop) and its lines written
    back and dropped (`arch_dma_clean`);
  - a buffer a transfer reads or writes in place has its lines written
    back and dropped before the transfer and after one into it; it
    takes whole 64-byte lines that nothing else shares, or the write-back
    of a neighbour's line overwrites what the device wrote.
- **The xHCI driver** readies its memory (the controllers' 400 KiB and
  the scratchpad pages) through the hook `xhci_dma_prep` and a bulk
  transfer's buffer through `xhci_dma_sync`; `kmain` points both at
  `pci.tmxl`. Control and interrupt transfers already go through its
  bounce buffers. Without MSI the controller is polled, as before.
- **The VL805's firmware:** after `pci_assign` the boot asks the
  firmware to load it for every xHCI beyond the root port and waits a
  millisecond; if the load cleared the BARs, they are written again.
- **The mailbox** buffer takes whole cache lines and the call reads away
  answers left in the mailbox and takes only the answer naming its
  buffer: a status word in the buffer's first line made its write-back
  overwrite the firmware's answer code on the real Pi.
- **The USB storage driver** keeps its CBW, CSW, sense data and data on
  64-byte lines of their own.
- The selftest `nic` is skipped when no network card is on PCI, as on
  the Pi, whose Ethernet sits elsewhere (M94).
- **A card of any size:** `scripts/write-stick.ps1` grows the card's
  TamFS partition to the end of the card it writes and zeroes the
  partition's last 4 KiB, so the first start formats the whole card;
  the image stays 1 GiB.
- **The root disk:** a marked card in the machine's own SD slot (kind
  `mmc`) comes before a TamXOs disk in `blkdev_choose_root`. A TamXOs
  stick plugged into the Pi, readable now, would else become the root,
  and its blank area would be formatted; a card in a USB reader keeps
  its place after the TamXOs disks (ADR 0140).
- The keyboard, the mouse and USB sticks then work through the existing
  HID and mass-storage drivers, and with the keyboard the local login of
  the desktop.

## Consequences

- The Pi takes input from its own keyboard and mouse and reads and
  writes USB sticks.
- MSI through the bridge's own MSI controller stays out; polling is
  enough for HID and storage.
- A function beyond the root port reached by two cores at once could
  mix their index writes; configuration access happens at boot and
  from the shell's `pci`.
- Tests: `pcie_test` over a register block in RAM, `pci_test` (the
  bridge's window, the offset, the DMA limit, the count of a class),
  `fdt_test` (the Pi's PCIe node behind the `scb` bus); `pi-boot-test`
  checks that QEMU, without the node, boots without USB; the real Pi
  over the network (ADR 0141): link at gen 2 x1, the VL805, its hub
  2109:3431, the keyboard 04d9:0007 and a Logitech receiver 046d:c52b,
  the login on the desktop with keyboard and mouse.
