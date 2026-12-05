# M90 – Devices on ARM in QEMU and the instance `tamxos-arm` (from 1.11.0)

The seventh round of [roadmap 8](../roadmap8.md) gives TamXOs on ARM
the devices of QEMU's `virt` machine:

- M90a brings PCIe from the device tree with BARs assigned by TamXOs,
  MSIs through the GICv2m frame, fw_cfg for the keys and the ramfb
  screen; the existing drivers for virtio, e1000 and xHCI run unchanged
  (ADR 0138).
- The instance `tamxos-arm` with the test scripts and the self-build on
  ARM moved to M96, since the Pi's first start from its SD card needs
  none of it.

## M90a – Devices on ARM (1.11.0)

### Files

| File | Holds |
| --- | --- |
| `kernel/fdt.tmxl` | `fdt_phandle`, `fdt_pci_range`, `fdt_pci_irq` |
| `kernel/pci.tmxl` | `PciWindows`, `pci_assign`, `pci_endpoints`, ECAM on a machine without ports |
| `kernel/fwcfg.tmxl` | fw_cfg's directory and items behind the hooks of an architecture |
| `kernel/arch/x86/fwcfg.tmxl` | the ports 0x510 and 0x511 behind those hooks |
| `kernel/arch/a64/fwcfg.tmxl` | the registers of the device tree behind those hooks, the DMA write |
| `kernel/arch/a64/pio.tmxl` | the I/O window behind `arch_io_*` |
| `kernel/arch/a64/gic.tmxl` | the GICv2m frame, `arch_irq_attach` for vectors, `arch_irq_line_on`, `arch_msi_*`, `a64_gic_attach` |
| `kernel/arch/a64/boot.tmxl` | fw_cfg in `arch_boot_firmware`, ramfb in `arch_boot_runtime`, the host bridge in `arch_boot_pci` |
| `kernel/main.tmxl` | the selftests skipped without a PCI function beyond bridges |

### The host bridge

`arch_boot_pci` runs before `kmain`'s scan:

1. The GICv2m frame of the tree, whose type register names its SPIs
   (on `virt` 64 from 80): `pci: msi through the gicv2m frame at …`.
2. The node `pci-host-ecam-generic`: its `reg` is ECAM, `bus-range`
   its buses, of which the first 16 are mapped.
3. `pci_use_ecam`, which on a machine without ports keeps ECAM when the
   window reads a function at the first bus.
4. The windows from `ranges` (space 1 I/O, 2 32-bit memory), each below
   4 GiB: `pci: i/o window at …`, `pci: memory window at …`.
5. `pci_scan`, then `pci_assign` with the windows and
   `a64_pci_line`, which asks `fdt_pci_irq`.

| `virt` | Value |
| --- | --- |
| ECAM | 0x4010000000, 256 MiB |
| I/O window | ports 0 to 0xFFFF at 0x3EFF0000 |
| 32-bit memory window | 0x10000000, 0x2EFF0000 bytes |
| INTx | SPI 3 to 6 (GIC 35 to 38), rotated by slot |
| GICv2m | 0x08020000, SPIs 80 to 143 |

### BARs

`pci_assign(w, line_of)` handles every type-0 function of the table:

- Decoding goes off, then each BAR is probed with all ones.
- An I/O BAR takes the next piece of the I/O window from 0x1000, a
  memory BAR, 64-bit ones too, the next piece of the memory window, at
  least a page. Each piece is aligned to its size, and a BAR that does
  not fit gets 0.
- The pin's GIC number from `line_of` goes into the line register, 0xFF
  for none.
- I/O and memory decoding go on where a BAR got an address; the table
  takes the BARs and the line back.

`pci_endpoints` counts the functions that are no bridge; without one
the selftests of the card, the disk and the file system are skipped.

### Ports and interrupts

| Name | On aarch64 |
| --- | --- |
| `arch_io_read*`, `arch_io_write*` | the byte, word or dword at the I/O window's CPU address plus the port; outside the window all ones and nothing |
| `arch_irq_attach(v, p)` | keeps p for vector v from `IRQ_BASE` on; with a GICv2m frame also attaches p to SPI first + v − `IRQ_BASE`, edge-triggered |
| `arch_msi_ok` | a GICv2m frame exists |
| `arch_msi_address` | the frame plus 0x40 (`MSI_SETSPI_NS`) |
| `arch_msi_data(v)` | that SPI |
| `arch_irq_line_on(line, v)` | attaches what v holds to the INTx line, level-triggered |
| `a64_gic_attach(id, p)` | the GIC number itself, for the timer, the UART and the SGIs |

The vectors of the drivers lie from 43 to 64 (virtio-net 43 and 48,
e1000 49, xHCI 50), so SPIs 91 to 112.

### fw_cfg

`kernel/fwcfg.tmxl` holds what both machines share: the signature, the
file directory at selector 0x19 and the items. Two hooks,
`fwcfg_select_hook` and `fwcfg_byte_hook`, reach the device:

| Machine | Selection | Byte |
| --- | --- | --- |
| x86 | port 0x510, 16 bits | port 0x511 |
| aarch64 | the register at 8, big-endian | the register at 0 |

`a64_fwcfg_write(name, data, len)` writes a file by DMA:
- It needs the DMA bit in item 1.
- A record of control, length and address, all big-endian, gets
  control = selector << 16 | select | write.
- Its address goes into the DMA register, high half first.
- The record's control reads 0 when done and has bit 0 set on an error.

### The screen

With the file `etc/ramfb` of 28 bytes, `arch_boot_runtime` takes the
frames for 1280x800 pixels and writes, big-endian:

| Offset | Field |
| --- | --- |
| 0 | the address, 8 bytes |
| 8 | the format XRGB8888 (0x34325258) |
| 12 | flags 0 |
| 16 | width 1280 |
| 20 | height 800 |
| 24 | stride 5120 |

The BootInfo then names that RAM as its framebuffer with 32-bit pixels,
and `fb_init` draws on it as on the framebuffer of the firmware. There
are no further modes.

### Tests

- `pci_test` 30 to 40: BARs of a fake function (I/O of 64 bytes,
  32-bit memory of 256 bytes, 64-bit memory of 16 KiB, an unimplemented
  BAR, 32-bit memory of 1 MiB), its INTx line, decoding, windows that
  run out, `pci_endpoints`.
- `fdt_test` 70 to 81: the three windows of `virt`'s host bridge, its
  INTx lines per slot and pin, `fdt_phandle`.
- `fwcfg_test` (moved from `kernel/arch/x86/tests/`) 20 to 26: the
  signature, the directory walk and a file read through fake hooks.
- `arm-boot-test`:
  - At EL2 with 4 cores it starts with a blank virtio disk, virtio-net,
    the keys from fw_cfg, ramfb and the xHCI with a keyboard and a
    tablet, and checks the lines of PCI, the disk, DHCP, the keys, the
    screen and USB with every selftest.
  - It logs in over SSH with tam's key. Through QMP it sends a key and a
    move of the tablet, whose first reports reach the USB drivers, and
    takes QEMU's picture of the screen, the local login.
  - It finds the programs written with `append` on the disk after the
    reboot.
  - At EL1 with 2 cores it starts with e1000 and the disk, and at EL2
    with 1 core without devices, where the card, disk and file-system
    selftests are skipped.
