# ADR 0031 – The root disk is the boot disk

Status: accepted (after M20)

## Context

Since M20 the kernel took as its root the first disk in its table
(virtio, NVMe, SATA) that holds TamXOs. After `install-disk` a machine
has two such disks. When the firmware boots the second one, the kernel
still mounts the first: the files, the encryption and a later `install`
would then belong to another disk than the running kernel. On a real PC
(M23) that is the wrong disk.

## Decision

- **The boot path names the disk.** Stage 2 reads LBA 1 of the BIOS
  boot drive and, when it is a GPT header, passes its disk GUID. The
  UEFI loader asks the firmware for the device path of the device it
  was loaded from and passes the GPT partition GUID of its hard drive
  node. Both go into the BootInfo as `boot_match` and `boot_guid`, which
  takes the place of `reserved2` and grows the BootInfo to 840 bytes.
- **The kernel prefers that disk.** `blkdev_choose_root` takes the
  TamXOs disk whose GPT (primary, else backup) carries the GUID, as disk
  GUID or as a partition GUID. Without a hint, or when it names no
  TamXOs disk, the old rule stays: the first TamXOs disk, else `vd0`.
  The log says `, boot disk` when the hint decided.
- `install-disk` already gives each copy new GUIDs, so two clones never
  share a disk or partition GUID.
- **Test.** A one-shot boot from a test disk now keeps the virtio disk
  and the other test disk attached, with the chosen one first in the
  boot order, so the kernel has to find its boot disk among three TamXOs
  disks.

## Consequences

- The disk the machine booted from is the one TamXOs runs on, under the
  BIOS and under UEFI.
- QEMU's `fat:` drive, from which the bootstrap loader starts, has an MBR
  partition: no hint, the table order decides, which is `vd0`.
- An old-layout disk without a GPT gives no hint either.
