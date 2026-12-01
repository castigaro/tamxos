# ADR 0082 – Reading the virtualization hardware

Status: accepted (0.42.0)

## Context

Roadmap 5 (ADR 0081) builds a hypervisor that hands devices to a Linux
guest. Before any of it runs, TamXOs has to know what each machine
offers: VT-x and whether the firmware left it usable, EPT with its page
sizes, VPID and unrestricted guests, and the IOMMUs (Intel VT-d) with
the devices each one translates. The PCs differ, and QEMU offers
nested VT-x on the home server but an IOMMU only when asked for.

## Decision

- **Read, never switch.** `kernel/virt.tmxl` reads CPUID leaf 1 and,
  only when it names VMX, the MSRs that exist with it: feature control,
  VMX basic, the processor-based and secondary controls, EPT and VPID
  capabilities. Nothing is enabled; `VMXON` comes with M58.
- **The DMAR table as the source of the IOMMUs.** The ACPI walk keeps
  the table's address; `virt_parse_dmar` takes the host address width,
  the interrupt remapping flag, up to 8 units (DRHD) with their device
  scopes and up to 8 reserved regions (RMRR). Each unit's version,
  capability and extended capability registers are read through an
  uncached map of its block.
- **Which unit covers a device**: an endpoint scope naming it, else a
  bridge scope whose secondary to subordinate buses hold it, else the
  segment's unit for all other devices. Paths deeper than one element
  and the isolation between devices behind one unit (PCIe ACS) wait for
  M62, which hands devices over.
- **Pure decoding.** `virt_decode` and `virt_parse_dmar` take values and
  bytes, so host tests check them without CPUID, MSRs or port I/O; the
  bridge's bus numbers come through the hook `virt_bridge_buses`.
- **An IOMMU in the container for one start.** A file `/data/iommu`
  adds QEMU's `intel-iommu` with interrupt remapping, which needs the
  split interrupt controller, so the default machine stays as it was.

## Consequences

- The boot log has `virt:` lines, `virt` in the shell shows the same
  with every PCI device's unit, and `scripts/virt-test.ps1` checks both
  on the nested machine and with the IOMMU.
- A firmware that locks VMX off shows `vmx off in the firmware`; TamXOs
  cannot change that, only the firmware setup can.
- The Lenovos' answers decide how M62 and M63 hand devices over.
