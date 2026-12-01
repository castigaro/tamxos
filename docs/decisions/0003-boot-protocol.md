# ADR 0003 – Boot: BIOS/MBR, own stage 2, identity-mapped long mode

Status: accepted (M0)

## Context

No external bootloader is allowed. QEMU boots the raw image through SeaBIOS.

## Decision

Stage 1 (512 bytes) loads stage 2 with `int 13h` LBA reads. Stage 2 collects
the E820 map, sets a VBE 32-bpp linear framebuffer, loads the kernel below
1 MiB, identity-maps the first 4 GiB with 2 MiB pages, enters long mode,
copies the kernel to 1 MiB and jumps to it with the boot-info address in
`rdi`. Details in `docs/boot/protocol.md`.

## Consequences

- Real-mode BIOS services give the framebuffer and the memory map without a
  single driver in M0.
- The 448 KiB kernel size limit of the staging buffer must be lifted with
  chunked loading before the kernel grows past it (expected around M3).
- UEFI boot is a later milestone; the kernel entry contract (boot info in
  `rdi`, identity-mapped low memory) stays the same.
