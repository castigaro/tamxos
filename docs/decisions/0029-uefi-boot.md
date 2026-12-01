# ADR 0029 – UEFI boot and a GPT disk

Status: accepted (M19)

## Context

Current PCs boot through UEFI, many without a BIOS compatibility mode,
and their firmware looks for a loader on an EFI system partition (ESP)
of a GPT disk. Until M18 TamXOs had an MBR, a 4 MiB boot area without a
partition table and a TamFS behind it, and it booted through SeaBIOS
only. The disks of both instances hold data, one of them encrypted
(ADR 0026), and must survive the change.

## Decision

- **One disk for both firmwares.** The layout:
  - a protective MBR whose code is still stage 1;
  - GPT at LBA 1–33;
  - a BIOS boot partition 34–8191 with stage 2, the kernel and the
    install marker;
  - the TamFS partition from 8192;
  - an ESP of 36 MiB in FAT32;
  - the backup GPT at the end.
  SeaBIOS runs stage 1 as before, and OVMF reads the ESP.
- **An own loader in PE32+.** `boot/uefi.asm` is assembled by the seed
  and by the port and wrapped as `tamxos.efi`, an EFI application, with
  the kernel inside it. The ESP holds only `EFI/BOOT/BOOTX64.EFI`. The
  loader:
  - places the kernel at its load address;
  - takes the framebuffer from GOP and the RSDP from the configuration
    table;
  - converts the UEFI memory map to E820 entries;
  - exits the boot services and jumps into the kernel with the same
    BootInfo as stage 2.
  The kernel stays one image for both paths.
- **The migration keeps TamFS where it is.**
  - On a disk of the old layout, TamXOs writes a primary GPT whose TamFS
    partition is exactly the old area, and places the ESP and the backup
    GPT behind the end of the disk.
  - In the container `run-qemu.sh` grows the disk file to fit, and the
    next boot writes the backup and formats the ESP.
  - Nothing of the TamFS area or the encrypted volume moves. The volume
    sees only its partition through `blk_sectors`.
  - A foreign disk is never touched.
- **A small path layer.** `/boot` is the ESP in FAT32, readable by
  everybody and writable by admins. `install` copies `tamxos.efi`
  there. Short 8.3 names only; long names are read through their alias.
- **The bootstrap under UEFI.** Until TamXOs installs its own loader,
  `run-qemu.sh` lets OVMF boot the bootstrap loader from a read-only FAT
  drive (QEMU's `fat:`). This mirrors the bootstrap image that the
  BIOS path writes into the boot area.
- **OVMF in the container**, from the Debian package `ovmf` (ADR 0022),
  with `TAMXOS_FIRMWARE=uefi`. `tamxos-next` switches; `tamxos` keeps
  SeaBIOS until a later decision.

## Consequences

- TamXOs boots on UEFI-only machines, the precondition for M23, and the
  same disk still boots through a BIOS.
- An image of the old layout would overwrite the GPT; `install` and
  `run-qemu.sh` refuse it on a GPT disk. Kernels before M19 do not know
  the GPT, so a migrated disk needs a bootstrap of M19 or later.
- Limits:
  - On real hardware a disk cannot grow, so a migrated disk there keeps
    its pending GPT without an ESP; a fresh install has the full layout.
  - The ESP has no owners or permissions, and FAT names are 8.3 for
    writing.
  - `scp`, `sftp`, `run` and `build` work on TamFS only.
  - Secure Boot stays off, since the loader is not signed.
