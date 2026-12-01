# ADR 0030 – AHCI, NVMe and installing onto a disk

Status: accepted (M20)

## Context

The container gives TamXOs one virtio disk. A real PC has SATA disks
behind an AHCI controller, or NVMe drives, and TamXOs has to be put onto
one of them to boot without the container (M23). Writing to the wrong
disk of a real PC destroys another system, so every step that writes
needs a rule.

## Decision

- **Two polled drivers.** `kernel/ahci.tmxl` and `kernel/nvme.tmxl`
  offer the same small interface and wait for each command by polling,
  with a timeout. They use bounce buffers, so callers keep any buffer,
  and they accept only disks with 512-byte sectors. Interrupts can come
  later; the main loop already polls.
- **A device table.** `kernel/blkdev.tmxl` lists the virtio disk, the
  NVMe namespaces and the SATA disks as `vd0`, `nvme0`, `sd0`. It picks
  the root disk: the first one that holds TamXOs (a GPT with the TamFS
  type, or TamXOs's stage 1). Everything above the block hooks (GPT, the
  encryption, TamFS, the ESP) stays the same on any root.
- **Only the container's disk is set up from blank.** A blank AHCI or
  NVMe disk never becomes the root, and no driver writes on its own.
- **`install-disk` clones the running system.** It copies the boot
  area, the TamFS partition (an encrypted one as ciphertext, with its
  header) and the ESP sector by sector onto another disk. Then it writes
  a new GPT with new GUIDs for that disk's size. The target must be
  blank, or the admin adds `erase`. The copy runs in steps, and TamFS
  writes wait until it ends.
- **Tests in QEMU.** `tamxos-next` gets a SATA and an NVMe test disk.
  A file `boot-from` makes one start boot from one of them alone.

## Consequences

- TamXOs can be installed onto, and boot from, the disk types of
  current PCs, through the BIOS and through UEFI.
- Limits:
  - The copy keeps the root's partition sizes; the rest of a larger
    disk stays unused until TamFS can grow.
  - The clone carries the host key, the TLS key and the users, so it is
    the same machine to its clients.
  - Disks with 4096-byte logical sectors are not used.
  - With several TamXOs disks the table order decides the root, not the
    disk the firmware booted from (lifted by ADR 0031).
  - There are no interrupts, no TRIM and no hot plug.
