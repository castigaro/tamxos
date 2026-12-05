# ADR 0138 – Devices on ARM in QEMU

Status: accepted (1.11.0)

## Context

After M89, TamXOs on ARM runs programs on every core of QEMU's `virt`
machine, but it has no devices beyond the UART, the GIC, the timer and
the PL031 clock: no disk, no network, no keys, no screen and no input
(ADR 0135 to ADR 0137). Its drivers for virtio, e1000, xHCI and the
rest are portable, but on x86 they lean on the firmware and on ports:
- The firmware assigns the BARs and the INTx lines.
- Configuration space and the legacy virtio interface go through I/O
  ports.
- MSIs go to the local APIC.
- fw_cfg sits at ports 0x510 and 0x511.
- The screen is what the BIOS or UEFI set up.

The `virt` machine has none of these. It names everything in its
device tree:
- a PCIe host bridge `pci-host-ecam-generic` with ECAM, an I/O window,
  a 32-bit and a 64-bit memory window in `ranges`, and its INTx lines in
  `interrupt-map`;
- a GICv2m frame `arm,gic-v2m-frame` that turns an MSI's data into an
  SPI;
- fw_cfg as `qemu,fw-cfg-mmio`, whose file `etc/ramfb` gives the screen
  of `-device ramfb` when it is written by DMA.

With `-kernel` nothing runs before TamXOs to set up the devices.

## Decision

- **The device tree** (`kernel/fdt.tmxl`) gains three portable
  helpers:
  - `fdt_phandle` finds the node of a phandle;
  - `fdt_pci_range` gives a host bridge's windows;
  - `fdt_pci_irq` gives the GIC number of a function's pin through
    `interrupt-map` and its mask, in the parent's cells.
- **ECAM** (`arch_boot_pci` on aarch64):
  - The host bridge's ECAM is mapped for its first 16 buses. Without
    firmware nothing numbers the buses behind bridges, so bus 0 is all
    there is.
  - `pci_use_ecam` keeps ECAM on a machine without configuration ports
    when the window reads a function.
- **BARs** (`pci_assign`, portable):
  - The first scan is followed by an assignment of every BAR of every
    type-0 function. An I/O BAR comes from the I/O window from port
    0x1000 on, a memory BAR (64-bit ones too) from the 32-bit window.
    Each BAR is aligned to its size, and memory BARs are at least a
    page.
  - Each function's INTx line, the GIC number of its pin, goes into its
    line register.
  - Decoding is turned on where a BAR got an address. `kmain`'s scan
    then reads the table as on x86.
  - Both windows must lie below 4 GiB, where the identity map holds
    device memory, and the memory window's bus and CPU addresses must
    be the same.
- **Ports:** `arch_io_*` reach the I/O window: port p is the byte at
  the window's CPU address plus p. The legacy virtio interface works
  unchanged.
- **Interrupts:** `arch_irq_attach` on aarch64 takes the vectors of
  portable drivers from `IRQ_BASE` on.
  - With a GICv2m frame, vector v is the frame's first SPI plus v minus
    `IRQ_BASE`, edge-triggered. `arch_msi_address` and `arch_msi_data`
    give its register and that SPI.
  - `arch_irq_line_on` leads an INTx line, level-triggered, to what the
    vector holds.
  - The aarch64 layer attaches its own interrupts (the timer, the UART,
    the SGIs) by their GIC numbers with `a64_gic_attach`.
- **fw_cfg** (`kernel/fwcfg.tmxl`, portable) holds the directory walk
  behind two hooks, a selection and a byte read.
  - x86 sets them to its ports, aarch64 to the registers of the device
    tree (a big-endian selector at 8, the data at 0).
  - The keys arrive through `opt/tamxos/keys` as on x86.
- **The screen:** with `etc/ramfb`, `arch_boot_runtime` takes 1280x800
  pixels of contiguous RAM and writes its address, the format XRGB8888
  and its size by fw_cfg's DMA. It hands the screen to `fb_init` as the
  BootInfo's framebuffer.
- **Selftests:** a machine without a PCI function beyond its bridges,
  as `virt` without devices, skips the selftests of the card, the disk
  and the file system as before M90 without PCI.

## Consequences

- On ARM in QEMU the disk (virtio-blk, formatted when blank), the
  network (virtio-net or e1000), SSH with the keys of fw_cfg, the
  desktop on ramfb and the USB keyboard and tablet work as on x86.
- The Pi 400's PCIe has a window whose bus and CPU addresses differ,
  and MSIs of its own. Those come with M93.
- Tests:
  - `pci_test` covers the BARs from the windows, a window that runs out
    and the functions beyond bridges.
  - `fdt_test` covers the windows and the INTx lines of the virt
    machine's host bridge.
  - `fwcfg_test`, now portable, covers the directory walk through fake
    hooks.
  - `arm-boot-test`:
    - starts with a blank virtio disk, virtio-net, the keys, ramfb,
      the xHCI with a keyboard and a tablet;
    - logs in over SSH;
    - sends a key and a move of the tablet through QMP, which reach the
      USB drivers, and takes QEMU's picture of the screen;
    - finds the programs on the disk after a reboot;
    - starts at EL1 with e1000 and the disk, and once without devices.
