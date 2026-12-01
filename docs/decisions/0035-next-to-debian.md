# ADR 0035 – Next to Debian

Status: accepted (M24)

## Context

The Lenovo ThinkCentre M710t runs TamXOs from the live stick (M23),
while Debian lives on its internal disk. That disk has an MBR
partition table and Debian boots through the BIOS: `sda1` is the ext4
root (223 GB, 17 GB used), `sda2` an extended partition holding the
swap `sda5` (1 GB), and GRUB sits in the MBR and the sectors after it.
There is no free space and no ESP.

TamXOs should move onto that disk next to Debian and boot without the
stick, chosen in Debian's GRUB menu. The user wants TamXOs itself to
inspect the disks, make room and install, from the stick, rather than
a foreign partition tool.

Changing a disk that holds another system is the most dangerous thing
TamXOs has done so far: a bug can destroy Debian. Every decision below
serves that risk first.

## Decision

- **A partition tool in the kernel**, run from the live stick:
  `parts` lists every disk with its partition table (MBR with its
  logical partitions, or GPT), every partition's type, file system and
  label, and the free gaps; `ext4 info` shows what TamXOs knows about
  an ext4 partition. Both only read.
- **Shrinking ext4 in TamXOs.** `shrink` makes an ext4 partition
  smaller: it moves the blocks and inodes beyond the new end into free
  space before it, rewrites the metadata, then shortens the partition
  entry. It refuses anything it does not fully understand: features
  outside a fixed list, a file system that is not clean, a journal
  that needs recovery, orphans, a hibernated swap, LVM, LUKS, RAID and
  any other file system. It needs `metadata_csum`, so every block it
  reads proves itself, and cuts the file system at whole flex groups, so
  the bitmaps and inode tables of the groups that stay never move. The
  result is checked from scratch before the partition entry changes; if
  it fails, the undo log puts the old file system back at once.
- **Write-ahead undo log on the stick.** Before `shrink` overwrites a
  sector in place it saves the old content in a log file on the stick
  and flushes it. Moved data only goes into blocks that were free, so
  the old file system stays readable until the end. An interrupted
  shrink is rolled back with `shrink undo`; TamXOs refuses to touch the
  disk again until that has run.
- **One TamXOs partition with its own boot area.** `install-part`
  creates a primary MBR partition of type `0x7F` in the gap. It holds
  what a whole TamXOs disk holds in sectors 0–8191 – stage 1 as its
  boot sector, stage 2, the kernel and the marker – at the same
  offsets, relative to the partition's start, and TamFS from offset
  8192 on.
- **Stage 1 and stage 2 learn a base.** Stage 1 carries the
  partition's first sector in a field that `install-part` and `install`
  fill; stage 1 and stage 2 add it to every sector they read. On a
  whole TamXOs disk the base is 0 and nothing changes. Stage 2 passes
  the disk's MBR signature and the base in the BootInfo, so the kernel
  takes this partition's disk as its root (ADR 0031 for MBR).
- **Booting through GRUB.** Debian's GRUB chainloads the partition's
  boot sector. `install-part` prints the menu entry; the user adds it
  in Debian as root and runs `update-grub`. TamXOs never writes
  Debian's files, and Debian stays the default entry.
- **Shared-disk rule.** On a disk with foreign partitions TamXOs
  writes only inside its own partition. Sector 0 changes only in its
  partition table, and only through `install-part` and `shrink`; the
  sectors between the MBR and the first partition, where GRUB lives,
  are never written. `install` of a new kernel writes the partition's
  boot area; `install-disk` refuses such a disk as a target.
- **UEFI and GPT as well (M24c).** On the common modern PC, whose
  system boots through UEFI from a GPT disk, `install-part` adds a
  TamFS partition to the GPT, copies the loader with the kernel to
  `\EFI\TamXOs\TAMXOS.EFI` on the existing ESP, adds a firmware boot
  entry through the UEFI runtime services (called in physical mode,
  never after `SetVirtualAddressMap`) and appends it to `BootOrder`,
  and prints the entry for a UEFI GRUB. On such a disk TamXOs writes
  only below `\EFI\TamXOs` on the ESP.
- **Windows makes its own room.** TamXOs does not shrink NTFS; Windows'
  Disk Management shrinks its volume, then `install-part` fills the
  gap. btrfs, LVM and encrypted disks are refused.
- **Explicit and typed.** Every changing command names the disk and
  the partition, prints its plan and asks for the partition's name to
  be typed again. It runs only while TamXOs booted from the stick,
  never on its own root disk, and never on its own initiative.

## Consequences

- Making room needs no other tool, but the shrink is the largest and
  riskiest piece of code in TamXOs. It is tested on real ext4 images
  that `mkfs.ext4` makes in a container on the home server, checked
  with `e2fsck -fn` and compared file by file, long before the Lenovo.
- The user still keeps a backup of Debian's data; the undo log protects
  against an interrupted shrink, not against a bug that the checks did
  not catch.
- On the Lenovo the firmware's boot menu keeps showing only the disk;
  TamXOs is chosen in GRUB. On a UEFI PC it appears in the boot menu
  and in GRUB.
- The UEFI path is tested only in the container until a UEFI PC with
  Linux on it is at hand.
- TamXOs on this disk has no ESP, so the boot log is kept in TamFS.
- TamXOs gains an ext4 reader as a by-product; mounting Debian's files
  read-only is a small later step.
