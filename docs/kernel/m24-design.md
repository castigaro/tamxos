# M24 design – next to Debian

M24 moves TamXOs from the live stick onto the internal disk of a PC
that already runs Debian, without the stick afterwards and without a
foreign partition tool. Booted from the stick, TamXOs lists the disks,
shrinks Debian's ext4 partition, creates its own partition in the gap
and installs its boot code there; Debian's GRUB then offers it. The
decisions are in ADR 0035.

The target is the Lenovo's disk as Debian reports it:

```
sda    223,6G  MBR, Debian boots through the BIOS
├─sda1 222,6G  ext4  0x83  /       (17 GB used)
├─sda2     1K        0x5           extended
└─sda5   975M  swap  0x82  [SWAP]
```

M24 has three rounds, each merged on its own:
- **M24a – install into a gap:** `parts`, MBR support in the kernel,
  the partition boot area with a base in stage 1 and stage 2,
  `install-part`, the GRUB entry and booting from the internal disk.
  Tested on a disk whose gap the test makes beforehand.
- **M24b – make the gap:** `ext4 info`, `shrink` and `shrink undo`.
- **M24c – UEFI and GPT:** the same for the common modern PC, whose
  system boots through UEFI from a GPT disk: `install-part` on GPT,
  the loader on the shared ESP, a firmware boot entry and the entry
  for a UEFI GRUB. Tested in the container with OVMF.

Windows' NTFS is not shrunk by TamXOs: Windows makes room itself
("Shrink Volume" in its Disk Management), then `install-part` fills
the gap. btrfs, LVM and encrypted disks are refused.

## Starting point

- The kernel reads a GPT (`kernel/gpt.tmxl`), finds its TamFS
  partition by type and maps the file system onto it; without a GPT it
  uses the window from sector 8192 to the end. It knows no MBR
  partitions yet.
- Stage 1 reads stage 2 from sector 34, stage 2 the kernel after it
  and the marker in sector 8191, all from the start of the disk.
  Stage 2 passes the GPT disk GUID (ADR 0031); `kernel/blkdev.tmxl`
  makes that disk the root.
- `install <image>` writes sectors 34–8191 of the root and `install-disk`
  clones a whole TamXOs disk onto a blank one. Both stay; `install-part`
  is new and never touches anything outside its gap and sector 0's
  partition table.
- The block drivers (AHCI, NVMe, USB, virtio) have a flush.

## M24a – install into a gap

### `parts`

Any user. For every disk: name, size, partition table (`mbr`, `gpt`,
`hybrid`, `none`) and the MBR signature or GPT disk GUID; per
partition its name as TamXOs calls it (`sd0p1`, `sd0p5` for the first
logical one), first and last sector, size, type (MBR id or GPT GUID
with a short name: `linux`, `swap`, `extended`, `esp`, `lvm`, `raid`,
`tamxos`, `ntfs`, …), the boot flag, and what the first sectors hold
(`ext4` with its label and UUID, `vfat` with its serial, `swap` with
`hibernated` when the signature is `S1SUSPEND`, `luks`, `lvm`,
`btrfs`, `xfs`, `ntfs`, `tamxos`, `unknown`). Then the free gaps of
1 MiB and more, aligned to 1 MiB, with the primary slots still free on
an MBR disk. Read only, and the first tool the Lenovo runs.

### The partition boot area

A TamXOs partition is laid out like the first 8192 sectors of a whole
TamXOs disk, relative to its first sector *base*:

| Offset | Content |
|---|---|
| 0 | stage 1 as the partition's boot sector |
| 1–33 | zero |
| 34 – | stage 2, then the kernel |
| 8191 | the install marker |
| 8192 – end | TamFS |

Stage 1 gets a field `part_base` (8 bytes before `kernel_sectors`),
0 on a whole disk. Stage 1 reads stage 2 from `base + 34`; stage 2
reads the kernel from `base + 34 + stage2_sectors`, keeps the limit at
`base + 8191` and passes, when `base` is not 0, `boot_match = 3`, the
MBR signature from sector 0 of the boot drive and `base` in
`boot_guid`. The kernel then takes the disk with that signature and a
TamXOs partition at `base` as its root, and maps TamFS to
`base + 8192` up to the partition's end. Stage 1 does not rely on what
GRUB passes in `DS:SI`; the base is written into it.

`install <image>` on such a root writes the image's sectors 34–8191
from `base + 34` on and patches `part_base` into the image's stage 1
before it writes `base + 0`.

### `install-part <disk> <size>|rest`

Admins, only while the root is the stick (`ub0` …) and `<disk>` is not
the root. The disk must have an MBR (GPT disks: see M24c) with a
free primary slot and a gap of at least the size plus 4 MiB. It:

1. prints the plan (gap, new partition and its slot, size) and stops
   there, unless the new partition's name is the command's last word –
   the confirmation works over `ssh host "<command>"` as well;
2. writes the boot area – the running kernel's image with `part_base`
   patched in – and zeroes the first and last 4 KiB of the TamFS part,
   so that the first boot formats it (the rule from M17), and reads
   both back;
3. writes the new entry, type `0x7F`, not active, 1 MiB aligned, into
   the free slot of sector 0, changing nothing else in that sector;
4. prints the GRUB entry (below).

The stick's TamFS is not cloned: the new install makes its own host
key and certificate, and its first start asks for the keyboard layout
and tam's password, as on the stick.

### The GRUB entry

```
menuentry "TamXOs" {
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
```

with the partition number filled in. The user adds it in Debian as
root (`su -`) to `/etc/grub.d/40_custom` and runs `update-grub`; GRUB's
menu then offers Debian first and TamXOs below it.

### On a shared disk

A disk is **shared** when it holds partitions that TamXOs did not
create. On a shared root:
- the boot log goes to `/var/log/BOOTLOG.TXT` in TamFS, since there is
  no ESP;
- `install <image>` writes only the partition's boot area;
- no command writes outside the TamXOs partition; sector 0 changes only
  in its partition table, and only through `install-part` and `shrink`;
  sectors 1 to the first partition, where GRUB lives, are never
  written;
- `install-disk` refuses the disk as a target.

## M24b – make the gap

`kernel/ext4.tmxl` reads and checks, `kernel/shrink.tmxl` plans and
rewrites, `kernel/shrinklog.tmxl` keeps the undo log in TamFS on the
stick. Both run as stepped jobs from the shell's pump, so the main loop
keeps serving the network and the console; a shrink whose SSH session
goes away runs on from the main loop.

### `ext4 info <partition>`

Any user, read only. The check reads the superblock, every group
descriptor, every bitmap of a group in use, every inode slot ever set
up with its extent tree or block maps, every attribute block, every
directory block (leaves and htree nodes), the journal superblock and
the orphan file, and stops at the first fault:

- every checksum: superblock, descriptors, bitmaps, inodes, extent
  blocks, directory leaf tails, htree tails, attribute blocks and
  orphan blocks, all CRC-32C (`kernel/crc32c.tmxl`) with the seed of
  the UUID or of `metadata_csum_seed`;
- every block claimed exactly once, by the metadata of a group or by
  one inode, and no data in a group marked `BLOCK_UNINIT`; the claims
  must equal every block bitmap bit for bit, and the free counts of
  every group must match;
- every used inode slot in its bitmap and with links, no inode with
  links outside it, the directory counts per group, the reference
  counts of attribute blocks, the resize inode pointing at exactly the
  reserved descriptor blocks, and the journal copy in the superblock;
- every directory entry naming an inode in use.

It needs 4096-byte blocks, `metadata_csum`, `extent` and `filetype`,
and reads `has_journal`, `ext_attr`, `resize_inode`, `dir_index`,
`orphan_file`, `64bit`, `flex_bg`, `metadata_csum_seed`,
`sparse_super`, `large_file`, `huge_file`, `dir_nlink` and
`extra_isize`; any other feature stops the check. A superblock that is
not clean, has errors, needs recovery or lists orphans stops it before
it starts: Linux has to clean up first. A journal that is not empty
only refuses the shrink.

The smallest size is the fewest whole flex groups whose blocks hold the
metadata of that many groups and the used data blocks with a tenth to
spare, whose inodes hold the used inodes with a tenth to spare, and
whose bitmaps and inode tables lie inside them.

### `shrink <partition> <size> [<partition>]`

Admins, only from the stick, only a primary MBR partition, never on the
root disk, not while a swap on the disk holds a hibernation image or
an unfinished log names the disk. The size is the partition's new size;
it is rounded down to whole flex groups, so that the bitmaps and inode
tables of the kept groups stay where they are. The confirmation is the
partition's name as the last word. The steps:

1. **Check and plan**, as `ext4 info` does, with the new end in view.
   Every used inode of a removed group gets a free slot in a kept
   group: first among the slots set up, then behind them (the slots in
   between are zeroed later), then in groups never used. Every extent,
   tree node and attribute block reaching past the end gets free blocks
   below it: an extent in one run if there is one, else in pieces while
   its leaf has room for more entries. Blocks below the end that a moved
   extent leaves are freed afterwards. Moves are runs of old block, new
   block and length, sorted by the old block.
2. **Copy.** The moved blocks are copied into their new places, which
   were free, and read back. The old file system is still unchanged.
3. **Rewrite, logged.** Directories first (entries renumbered, leaf and
   htree checksums for the directory's new number), then the inodes
   with blocks past the end and the moved inodes (extent leaves with new
   places and pieces, tree nodes with checksums for the new number,
   attribute blocks with checksums for their new place, orphan blocks
   likewise, the journal's copy in the superblock), the slots that come
   into use zeroed before. Then the bitmaps of the changed groups, the
   descriptors with new counts, flags and checksums into every kept
   copy, the resize inode rebuilt for the new count of descriptor
   blocks (the reserve grows by the freed ones, as resize2fs does), and
   the superblock copies, the primary last.
4. **Check again** from scratch at the new size. If it fails, the undo
   log puts the old file system back at once.
5. **Shorten the partition**: its entry's sector count in sector 0,
   logged as well. The log is marked complete and kept.

On the Lenovo the gap lies between the new end of `sda1` and the
extended partition `sda2`, which stays where it is with the swap.

### The undo log

`/var/shrink/<partition>.log` on the stick's TamFS. A 512-byte header
(`JXSHRINK`, version, phase, MBR signature, partition number, first
sector, old and new sector counts, old and new block counts, CRC-32)
is written with the phase `planned` before step 1, so a stick that
cannot hold the log stops the shrink before anything happens, and
`writing` before step 3. From offset 4096 come the records: `TXUR`, the
sector count, the first sector of the disk, the CRC-32 of the old
contents, the CRC-32 of the head, and the old contents. Writes are
queued in batches of 64 blocks; before a batch reaches the disk, the
old contents of every queued block that the old file system used go
into the log in one write, which the store flushes. Blocks of step 2
and moved blocks written in step 3 are not logged, since they were
free.

At every boot each log in `writing` prints `shrink: unfinished on
<partition>, run shrink undo <partition>`, and `shrink` and
`install-part` refuse that disk. `shrink undo` reads the valid records
from the start, stops at the first damaged one, which belongs to a
batch that never reached the disk, writes them back newest first,
flushes and marks the log `undone`.

A file `/var/shrink/stop-after` with a number makes the next shrink
halt the machine after that many batches, without another write; the
dual-boot test uses it to crash a shrink in the middle.

## M24c – UEFI and GPT

### `install-part` on a GPT disk

The same command, on a disk whose primary and backup GPT are both valid,
describe the same table and keep their entry arrays outside the usable
area, with exactly one ESP holding FAT32 and no TamFS partition yet. It
needs the stick's loader `/boot/EFI/BOOT/BOOTX64.EFI` and takes the
first free entry and the first 1 MiB aligned gap of the size. It:

1. prints the plan and asks for the new partition's name to be typed
   again;
2. copies the stick's loader with the kernel to `\EFI\TamXOs\TAMXOS.EFI`
   on the disk's ESP, creating the directories, and reads it back; the
   FAT layer is pointed at the other disk for that through the hooks
   `fat_dev_read` and `fat_dev_write`, and the stick's ESP is mounted
   again afterwards;
3. zeroes the first and last 4 KiB of the new partition;
4. reads both GPT copies again, adds the entry "TamXOs" of the TamFS
   type with a new partition GUID, and writes the backup array and
   header first, then the primary ones, each read back, with new CRCs;
5. adds the firmware boot entry (below), if TamXOs started through UEFI;
6. prints the entry for a UEFI GRUB:

```
menuentry "TamXOs" {
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root XXXX-XXXX
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
```

with the ESP's volume serial filled in. The partition has no boot
area; the kernel lives in the loader. The loader goes first, since on
its own it changes nothing for the other system, while a table entry
without a loader would leave a partition that nothing starts.

### `shrink` on a GPT disk

`parts_resolve` takes a GPT partition as a primary one and names the
disk by the CRC-32 of its disk GUID in place of the MBR signature, for
the undo log and the check at boot. The last step shortens the entry in
the backup array and header first, then in the primary ones, every
sector logged before it is written, so `shrink undo` puts both copies
back. A hibernated swap is looked for in the GPT's partitions as well.

### Booting from the shared ESP

The loader starts from `\EFI\TamXOs\TAMXOS.EFI` and passes the ESP's
partition GUID; the kernel takes that disk as its root and finds the
TamFS partition by type, as on its own GPT disks. `gpt_init` calls the
disk shared when its sector 0 does not hold TamXOs's stage 1
(`gpt_shared`). On such a disk TamXOs:

- never formats the ESP, and lets `write`, `mkdir`, `rmdir` and `rm`
  work only below `/boot/EFI/TamXOs`, for every user;
- writes the boot log to `/boot/EFI/TamXOs/BOOTLOG.TXT`;
- lets `install <image>` copy only the `.efi` next to the image to
  `/boot/EFI/TamXOs/TAMXOS.EFI`, never the boot sectors, the marker in
  sector 8191 or `\EFI\BOOT\BOOTX64.EFI`;
- refuses `install-disk`, whose source would be the other system's
  boot sectors.

### The firmware boot entry

The loader passes the UEFI system table in the BootInfo (`efi_system`
at offset 840; stage 2 leaves it out and the kernel reads it only
under UEFI). `efirt_set` copies it and the reserved ranges above 4 GiB
before pmm may reuse the BootInfo's page; `efirt_init` maps those
ranges, checks the signatures of the system and runtime tables and logs
`kernel: uefi runtime services at …`. The runtime services' memory
(types 5 and 6) is reserved as before, and the 4 GiB below are identity
mapped. `kernel/arch/x86/efirt.tmxl` calls `GetVariable` and `SetVariable` in
physical mode – TamXOs never calls `SetVirtualAddressMap` – through the
`asm proc` `efirt_call` with the Microsoft x64 convention: interrupts
off, SSE allowed in CR0 and CR4 for the call and restored afterwards,
a 16-byte aligned stack with 32 bytes of shadow space and the fifth
argument above it.

`install-part` writes `Boot####` as the entry whose description is
"TamXOs", else as the first free number: `EFI_LOAD_OPTION` with
`LOAD_OPTION_ACTIVE`, the description "TamXOs" and a device path of a
hard-drive node (ESP partition number, first sector, size, partition
GUID, GPT signature) and a file node `\EFI\TamXOs\TAMXOS.EFI`. It
appends the number to `BootOrder` unless it is there, so the system
that started first so far still does, and the firmware's boot menu
offers TamXOs. `bootnext` lists `BootOrder`, `BootNext` and the
entries; `bootnext <entry>` (admins) sets `BootNext` for one restart,
for the test and for going back to the other system once.

## Tests

- Host tests for the MBR and its logical partitions, the partition
  boot area and the base in stage 1 and stage 2 (the asm port compared
  byte for byte, as now).
- `kernel/tests/ext4_test.tmxl` on the fixture
  `kernel/tests/data/ext4.idx` and `ext4.dat` (its nonzero sectors),
  which `docker/dualboot/make-fixture.sh` makes with `mkfs.ext4` and
  `debugfs`: 32 MiB in 8 groups of 1024 blocks, flex groups of 2, 64
  inodes per group, the Debian features, files, directories, an htree
  directory, hard and symbolic links, attributes in the inode and in
  blocks, devices, holes, a preallocated and a fragmented file, the
  journal in the middle, and inodes and blocks in the groups a shrink
  to 16 MiB removes. The test checks it, shrinks it, checks the result
  and compares a digest of every inode's contents and every directory
  entry; it refuses a flipped byte, a journal that needs recovery and a
  size below the smallest without writing; it crashes the shrink after
  every batch and at eight points of its writes and checks that
  `shrink undo` brings back every used block and that a new shrink
  then succeeds.
- `scripts/dualboot-test.ps1` on `tamxos-next`, switched to SeaBIOS for
  the test: a helper container on the server (Debian with `e2fsprogs`,
  `fdisk` and GRUB, test tooling only) makes a 4 GiB test disk like the
  Lenovo's – MBR, GRUB, an ext4 root up to the extended partition with
  swap, holding the files of a Debian container and, through a filler
  and `debugfs seti`, files with inodes and blocks beyond 2 GiB – and
  keeps a checksum of every file. TamXOs, booted from the stick image,
  runs `parts` and `ext4 info`; a shrink stopped after three batches
  must be named at the next boot, block `shrink` and `install-part`
  and be undone by `shrink undo` to a disk that `e2fsck -fn`, every
  file's checksum and the checksums of sector 0, GRUB's sectors and the
  swap find unchanged. `shrink sd0p1 2048M` then makes the gap, with
  the same checks and entry 1 at 4194304 sectors, `install-part` fills
  it, and the instance starts from the test disk: GRUB's entry, read
  from the shrunk ext4, must boot TamXOs with its root there, and the
  default entry must still reach Debian's kernel.

- `kernel/tests/partgpt_test.tmxl` on sparse RAM disks: a PC's GPT disk
  with a FAT32 ESP and a stick set up as at boot. It checks the plan and
  its refusals (a damaged backup, two ESPs or none, an ESP that is not
  FAT32, a size too small or too large), then `install-part`: both GPT
  copies with the new entry and the old ones unchanged, sector 0 kept,
  the partition's ends zeroed, the loader on the disk's ESP next to
  Debian's files, the stick's ESP mounted again, `Boot0001` byte for
  byte behind Debian's `Boot0000` in `BootOrder` through a RAM store of
  variables, `BootNext` and the listing. It shortens a GPT entry as the
  shrink does and undoes it to the same bytes, finds a hibernated swap,
  and boots the disk as shared: the root window, the jail on the ESP
  and an ESP that is never formatted.
- `scripts/dualboot-test.ps1 -Uefi` runs under OVMF with a GPT test
  disk – an ESP with GRUB for UEFI, an ext4 root, swap – and checks
  `parts`, `ext4 info`, the shrink of `sd0p2` with `e2fsck`, every file
  and `sgdisk -v`, `install-part` with `\EFI\TamXOs\TAMXOS.EFI` equal to
  the stick's loader, `fsck.fat` and an untouched rest of the ESP, the
  new `Boot####` and `BootNext` in `/data/ovmf-vars.fd` through
  `virt-fw-vars`, a restart through `BootNext` without the stick with
  the ESP shared, and the starts through GRUB's TamXOs and Debian
  entries. The firmware's variables are put back at the end.

## On the Lenovo

1. Back up Debian's data.
2. Boot the stick, run `parts` and send the output.
3. `ext4 info sd0p1`, `shrink sd0p1 <size>`, then `install-part`
   ([dualboot.md](../guide/dualboot.md)).
4. In Debian as root: add the GRUB entry, `update-grub`.
5. Pull the stick and pick TamXOs in GRUB's menu.

## Open points

- A UEFI path for an MBR disk (an ESP of type `0xEF` in the last
  primary slot) is not planned; M24c covers UEFI on GPT disks.
- M24c is tested only in the container until a UEFI PC with Linux on
  it is at hand.
- An ext4 that sits inside LVM or LUKS is refused.

## Notes from later rounds

- `kernel/mbr.tmxl` reads MBR tables with logical partitions and gaps;
  `kernel/parts.tmxl` holds `parts` and `install-part`.
- Stage 1 carries the tag `TXPB` at `0x1A4` and `part_base` right after
  it at `0x1A8`; the tag tells `install` and `install-part` that this
  stage 1 reads `part_base`. Stage 2 passes `boot_match` 3
  (`BOOT_MATCH_MBR`, `BLKDEV_BOOT_MBR` in `kernel/blkdev.tmxl`).
- A shrink whose shell went away runs on from `shell_shrink_poll`.
- A file `/data/firmware` with `bios` or `uefi` picks the container's
  firmware for one start; the dualboot test switches to SeaBIOS that
  way.
- The ext4 fixture is rebuilt with `docker/dualboot/make-fixture.sh`
  after a change, never by hand.
