# M57 – What the machines can

ADR 0082 decides the shape; this page holds the details. Version 0.42.0,
the first milestone of roadmap 5. M57 only reads what the processor and
the IOMMU offer; nothing is switched on.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/virt.tmxl` | `virt_read_cpu`, `virt_decode`, `virt_parse_dmar`, `virt_unit_of`, `virt_read_units`, `virt_init` and the boot lines |
| `kernel/arch/x86/acpi.tmxl` | `acpi_dmar_addr`: the ACPI walk keeps where the DMAR table lies |
| `kernel/virt/shellvirt.tmxl` | the shell command `virt` |
| `docker/run-qemu.sh` | a file `/data/iommu` adds `intel-iommu,intremap=on` with `kernel-irqchip=split` for one start |
| `kernel/virt/tests/virt_test.tmxl` | the decoding and a DMAR table built in memory |
| `scripts/virt-test.ps1` | the test on `tamxos-next` |

## The processor

CPUID leaf 1, ECX bit 5 says VMX. Only then are the MSRs read, since
they fault without it:

| MSR | What `virt_decode` takes from it |
| --- | --- |
| `0x3A` feature control | bit 0 locked, bit 2 VMX outside SMX; usable when unlocked or bit 2 set |
| `0x480` VMX basic | bits 30:0 the VMCS revision, 44:32 its size, bit 55 the true controls |
| `0x482` processor-based controls | bit 63: the secondary controls may be used |
| `0x48B` secondary controls | allowed-1 bits 33 EPT, 37 VPID, 39 unrestricted guest |
| `0x48C` EPT and VPID | bits 6 four levels, 14 write-back, 16 2 MiB pages, 17 1 GiB pages |

`0x48B` is read only when bit 63 of `0x482` allows it, `0x48C` only
when EPT or VPID is allowed.

## The DMAR table

| Offset | Field |
| --- | --- |
| 36 | host address width minus 1 |
| 37 | flags, bit 0 interrupt remapping |
| 48 | remapping structures: type (u16), length (u16), body |

Type 0 (DRHD, a unit): flags at 4 (bit 0: all devices of the segment
the other units leave), segment at 6, register base at 8, device scopes
from 16. Type 1 (RMRR, a reserved region): segment at 6, base at 8,
limit at 16, device scopes from 24. Other types are skipped. A device
scope: kind at 0 (1 endpoint, 2 bridge, 3 I/O APIC, 4 HPET), length at
1, start bus at 5, path of device and function pairs from 6.

| Limit | Value |
| --- | --- |
| units | 8 (`VIRT_UNITS`) |
| device scopes | 64 (`VIRT_SCOPES`) |
| reserved regions | 8 (`VIRT_RESERVED`) |

Each unit's register block is mapped uncached for its version (offset
0, bits 7:4 major, 3:0 minor), capabilities (8; bit 10: four-level
tables) and extended capabilities (16; bit 1 queued invalidation, bit 3
interrupt remapping, bit 6 pass-through).

## Which unit covers a device

`virt_unit_of(bus, dev, func)`: an endpoint scope with a path of one
element that names the device; else a bridge scope whose secondary to
subordinate buses (read through `virt_bridge_buses`, PCI offset 0x18)
hold the device's bus; else segment 0's unit for all devices; else
`VIRT_NONE`. QEMU's IOMMU names each device in its scopes, real PCs
often give one unit the integrated graphics and another all the rest.

## What the machines answered

| Machine | VT-x | EPT | IOMMU |
| --- | --- | --- | --- |
| `tamxos-next` (nested in KVM on an i5-4570) | yes, VMCS 4096 bytes | 4 levels, write-back, 2 MiB, 1 GiB; VPID, unrestricted | none; with `/data/iommu` one unit at `0xfed90000`, version 1.0, interrupt remapping, queued invalidation, pass-through, 9 scopes covering all 8 devices |

| big Lenovo (M710t, GTX 1650) | yes, VMCS 1024 bytes, revision 4 | 4 levels, write-back, 2 MiB, 1 GiB; VPID, unrestricted | none until VT-d was switched on in the firmware; then one unit at `0xfed90000`, version 1.0, for all devices, interrupt remapping, queued invalidation, pass-through, width 39 bits, a reserved region `0xde0bf000` to `0xde0defff` for the USB controller `00:14.0`; the GTX 1650 (`01:00.0`) and its HDMI audio (`01:00.1`) behind the root port `00:01.0` |

The mini PC was switched off during this round.

## Tests

- `kernel/virt/tests/virt_test.tmxl`: a Haswell-like set of MSR values, VMX
  locked off, no secondary controls, no VMX; a DMAR table with an
  endpoint unit, a bridge unit, a unit for all devices and a reserved
  region; each device's unit; tables cut short or of another signature;
  a scope running past its unit; no unit for all devices.
- `scripts/virt-test.ps1` (`tamxos-next`): the boot lines and `virt` on
  the nested machine, a start with the IOMMU whose unit and devices the
  boot log and `virt` name while every selftest passes and SSH answers,
  and the plain machine again.
