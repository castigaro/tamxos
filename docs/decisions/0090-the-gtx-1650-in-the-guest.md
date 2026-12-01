# ADR 0090 – The GTX 1650 in the guest

Status: accepted (0.50.0)

## Context

M62 (ADR 0089) hands a PCI function to a guest: its registers in the
guest's address space, its DMA through the IOMMU on a copy of the
guest's EPT, its interrupts through a host vector, the configuration
space proxied. The Lenovo's HD audio controller was the first real
device. M63 of roadmap 5 asks for the big one: the Lenovo's GTX 1650
(`01:00.0`, TU117, with its HDMI audio function `01:00.1`), which only
NVIDIA's driver with the signed GSP firmware can start, so it runs in
the guest, and `nvidia-smi` answers through the connector. The card is
also the Lenovo's only display device while the firmware keeps the
Intel graphics off, so a guest that owns the card leaves TamXOs without
a screen unless something changes.

## Decision

- **The screen goes with the card.** The Lenovo's firmware runs one
  video device: with the Intel graphics selected it switches the card's
  slot off, so the roadmap's first way is closed there, and the setting
  stays on Auto with the card as the boot display. When a guest takes
  the card, TamXOs releases its screen: the desktop moves into a memory
  picture that the web desktop and the native viewer keep showing, the
  card's function becomes free, and the monitor is the guest's, whose
  console is meant to come up on the card through NVIDIA's DRM driver
  (not yet: its modules need ACPI tables in the guest). After the
  guest ends the local screen stays dark until a reboot, since TamXOs
  has no driver to set a mode on the card; the released state lasts
  for the uptime. `kmain` still claims only the display function whose
  BAR holds the firmware framebuffer, so a machine whose firmware keeps
  the Intel graphics on would hand the card over without losing a
  screen. The roadmap's third way, the guest showing TamXOs' frames,
  builds on the same console and is left to a later round.
- **NVIDIA's open kernel module with the GSP firmware in the guest**,
  not nouveau: the roadmap asks for `nvidia-smi`, and M64's model server
  in the guest needs NVIDIA's user space anyway. A second guest image
  `gpu` carries the modules built against Debian's guest kernel, the
  Turing GSP firmware and `nvidia-smi`; the `linux` image of M59 to M62
  stays as it is, so every test keeps its guest.
- **The window of handed-over devices moves to `0xC0000000` up to
  `0xE0000000`**, BARs placed largest first, since the card's 256 MiB
  BAR cannot be aligned in the old window above `0xE8000000` without
  reaching the virtio pages at `0xFEB00000`. No BAR goes above 4 GiB.
- **The expansion ROM is shadowed once at attach.** The firmware
  assigned the card's ROM an address with decode off; the model turns
  decode on for the copy, reads the ROM into frames of the guest, turns
  it off, and serves the copy at a fixed guest address behind the BARs,
  register 0x30 answering like a BAR that never moves. The NVIDIA
  driver and the GSP firmware read the video BIOS; a device without a
  ROM shows none.
- **A host vector per handed-over device** (53 to 60) instead of one
  per guest, so the card's messages inject only the card's vector and
  the audio function's only its own.
- **Reset as in M62.** The card offers a function-level reset, which
  the detach uses; the audio function does not and is left to its
  driver, as the PCH's HD audio was. A secondary bus reset through the
  root port is the fallback for a card that does not come back.

## Consequences

- On the Lenovo `nvidia-smi` in the guest names the GTX 1650 with
  4096 MiB through the connector, the card and its audio function come
  back free after the guest, and the IOMMU reports no fault.
- A hypervisor that hands devices over must honor the guest's PAT: the
  EPT leaves of guest RAM carry write-back without "ignore PAT" since
  0.50.0 and the guest's PAT is loaded at entry, found when the GSP's
  DMA self-check read a page the guest had mapped uncached. Devices
  whose DMA snoops, like the PCH's HD audio, never showed it.
- While a guest drives the card, TamXOs' desktop is reached through
  the web desktop and the native viewer; the monitor belongs to the
  guest and shows nothing until the guest has ACPI tables for the DRM
  console's modules. The guide says so for a PC whose only display
  device goes to a guest.
- The guest's view of the card lacks the PCIe capability (hidden since
  M62) and the extended configuration space; whether NVIDIA's driver
  needs either is what the live round shows, and a read-only copy of
  the capability is the answer if it does.
- Limits of M63: two devices per guest (the card and its audio
  function fill them), guests up to 1 GiB (M64 raises it for a model
  server), the ROM shadow taken once (a ROM the firmware left without
  an address is not read), no interrupt remapping, no hot-plug, no
  console on the monitor, the PCIe capability hidden (the driver warns
  `Unable to get PCI port handles` and goes on).
