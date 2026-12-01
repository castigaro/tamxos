# ADR 0081 – Foreign drivers in a guest

Status: accepted (roadmap 5)

## Context

TamXOs drives what it can drive with its own code: disks, network
cards, USB and the screen the firmware set up. Devices whose vendors
publish no usable documentation, or which start only with signed
firmware, stay dark: the GeForce GTX 1650 of the big Lenovo beyond its
framebuffer, sound chips, wireless cards. Three ways were weighed:

- **Own drivers.** Right where documentation exists (Intel HD Audio, an
  Intel display engine); impossible for NVIDIA's computing and video
  units, which run only NVIDIA's signed firmware.
- **Foreign drivers inside TamXOs.** Porting the Linux driver would need
  a C compiler for kernel C, a Linux interface inside the kernel and the
  closed user-space libraries – foreign and partly closed code in the
  kernel itself, against the project's core rule.
- **Foreign drivers in a guest.** A hypervisor of TamXOs' own runs a
  minimal Linux, hands it the device through the IOMMU, and TamXOs
  programs reach the driver through a connector. Known as driver
  domains (Xen, Qubes OS, L4 and Genode).

## Decision

- TamXOs gets its own hypervisor (VT-x, EPT, VT-d) and runs foreign
  drivers only inside guests. Guest systems – a Linux kernel, its
  initramfs, the vendor's driver and firmware in it – are allowed
  runtime pieces like QEMU and OVMF: data that TamXOs loads, never code
  that runs in TamXOs.
- The guest image is built outside TamXOs in a helper container
  (`docker/guest/`) and never enters the repository.
- The boundary between TamXOs and a guest is typed: guest memory is a
  space of its own, and its rules live in the checker, as every novelty
  of TamXL does.
- Own drivers stay the way where documentation allows it; a guest is
  the way for what cannot be written.

## Consequences

- Roadmap 5 (`docs/roadmap5.md`) replaces the list of desktop and
  program items gathered after roadmap 4; those items wait.
- The big Lenovo's only display is the GTX 1650, so handing it to a
  guest takes TamXOs' picture away until M63 finds a way to share it.
- A device in a guest belongs to the guest alone while it runs;
  TamXOs' own driver stops and takes it back afterwards.
- Licences of the guest's parts (NVIDIA's firmware in particular) are
  checked before an image is shared beyond the user's machines.
