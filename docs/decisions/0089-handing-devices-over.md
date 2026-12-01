# ADR 0089 – Handing devices over

Status: accepted (0.49.0, the configuration bytes 0.49.1)

## Context

M57 read the IOMMUs, M58 to M61 built a hypervisor whose guest sees
only devices the hypervisor models in software: virtio disk, console,
network, vsock and a shared memory. M62 of roadmap 5 asks for a real
device in the guest: its registers in the guest's address space, its
DMA on guest-physical addresses through the IOMMU, its interrupts at
the guest's virtual CPU, and the device back with TamXOs when the guest
ends. The first device is a second network card inside QEMU's emulated
IOMMU on `tamxos-next`, then the NVMe test disk, which TamXOs' own
driver holds, then a device on the Lenovo. M63 hands the GTX 1650 over
the same way.

## Decision

- **The IOMMU's tables are a copy of the guest's EPT, made at the
  hand-over.** VT-d's second-level format matches EPT in its address
  and permission bits, but the memory type an EPT leaf carries in bits
  3 to 6 is reserved for an IOMMU without memory type support, which
  client chipsets lack, so sharing the tables would work in QEMU and
  fault on the Lenovo. `iommu_give` walks the guest's four EPT levels
  once and writes second-level tables with read, write and the address
  only; the guest's memory is complete at that point (the EPT is built
  whole at the start, the device's own BARs are mapped before), so the
  copy never goes stale, and `iommu_take` frees it. A 256 MiB guest
  costs about 130 pages. The share marker of M61 moves from bit 11,
  which the IOMMU reserves, to bit 52 all the same, so a shared table
  stays possible on a chipset that supports memory types.
- **Every device of TamXOs in pass-through, translation on with the
  first hand-over.** `kernel/iommu.tmxl` builds a root table and a
  context table per bus with a pass-through entry for every function
  the PCI scan found and no entry for the rest, at boot, with
  translation off. The first hand-over rewrites one entry to the
  guest's tables and switches translation on for the unit the device
  belongs to; it stays on while a guest holds a device, and `iommu off`
  may switch it off afterwards. So TamXOs' own disks, cards and
  controllers keep working unchanged, an unknown device's DMA is
  blocked once its unit translates, a separate graphics unit of a real
  chipset stays out of it, and the risky step, translation on a real
  chipset, happens at an admin's command, not at boot. Every change is
  followed by the context-cache and IOTLB invalidations that QEMU's
  caching mode demands and a real chipset tolerates.
- **Interrupts through a host vector, not through interrupt
  remapping.** The guest never writes an interrupt message itself: the
  device's MSI-X table is not mapped and its capability hidden, its MSI
  capability is proxied, so the hypervisor chooses the message, a
  compatibility-format MSI to a vector of its own (53 plus the guest's
  slot), whose handler injects the guest's vector into the virtual APIC
  of M59b and wakes the guest's core, or pulses the guest's interrupt
  line while the guest's driver leaves MSI off, since a driver whose
  MSI self-test fails falls back to a line. The IOMMU's interrupt remapping
  would have moved every MSI and every I/O APIC line of the host into
  remapping tables too, with the x2APIC mode's extended interrupt mode
  on top, for a protection the proxy already gives. It stays for a round
  that needs it.
- **The device model proxies the configuration space and maps the
  BARs.** `kernel/vmpass.tmxl` puts the device on the guest's bus of
  M60a: the header from the real device, the BARs at guest addresses
  of the model's choosing with the memory BARs mapped uncached in the
  EPT, so the guest's driver reaches the registers without an exit, the
  I/O BAR forwarded port by port, bus master always on and INTx always
  off on the real device. No instruction decoder is needed, since no
  register access traps. The bytes outside the header and the
  capabilities are the device's own registers and go to the real
  function through ECAM (0.49.1): a driver sets device-specific bits
  there, such as the HD audio controller's no-snoop bit, and a dropped
  write there left that controller's DMA bypassing the caches.
- **Ownership is explicit.** Every driver claims its device
  (`PciDevice.owner`); `pci` shows it; only a free device is handed
  over, with one exception in this round: the NVMe driver releases a
  controller that holds no root and no mount and takes it back when the
  guest ends, so the roadmap's sentence, a driver that stops and comes
  back, is true for one driver. A device without an MSI capability is
  refused, since the guest's interrupt path needs one.
- **A device belongs to a guest from its start to its end.**
  `vm start <name> [<MiB>] [pci <bus:dev.fn>]` names up to two devices;
  `vm end` gives them back in reverse order: bus master off, MSI off, a
  function-level reset when the device offers one, the EPT leaves
  cleared, the context entry back to pass-through, the owner free. No
  hot-plug, no hand-over to a running guest.

## Consequences

- A Linux guest drives a real `e1000e` with its own driver through the
  IOMMU and a real NVMe controller on the test machine; `disks` loses
  `nvme0` while the guest holds it and lists it again afterwards.
- The IOMMU's translation, once on, stays on for the machine's life; a
  device the PCI scan did not find cannot DMA any more. `iommu` shows
  the state and the fault records, which is where a device's wrong
  address shows up.
- Limits of M62: two devices per guest, one MSI vector per device (no
  MSI-X, no multiple-message MSI, a line pulsed per message as the
  legacy fallback), no interrupt remapping, no
  hot-plug, devices behind a bridge only as the IOMMU's scopes name
  them (PCIe ACS is not checked).
- On the Lenovo the HD audio controller, which TamXOs has no driver
  for, is a guest's sound card since 0.49.1: the Realtek codec behind
  it, the first real chipset with translation on, no fault.
