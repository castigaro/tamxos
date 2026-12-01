# M26d – exFAT

An exFAT partition, most often a USB stick, appears under `/mnt/<name>`
to read and write (ADR 0040). User view: `mount` in
[shell.md](../guide/shell.md#mount-part-name-keep).

## Pieces

- `kernel/exfat.tmxl` – boot sector, FAT, allocation bitmap, up-case
  table, entry sets, streams, and the calls of the path layer.
- `kernel/mounts.tmxl` – exFAT candidates by the OEM name `EXFAT   `,
  with the serial at 0x64 as id and the label from the root's label
  entry; the kind `exfat` in `/etc/mounts`.
- `kernel/vfs.tmxl` – `vfs_mnt_exfat` sends reads, listings and changes
  to the module; `vfs_rd_*` treat it like the ext and NTFS readers for
  listings line by line.

## The volume

- **Boot sector.** Bytes per sector and sectors per cluster as powers of
  two, the FAT, the cluster heap, the cluster count and the root's first
  cluster; all positions are kept in 512-byte sectors of the partition.
- **Root.** The root is a chain from the boot sector; its entries name
  the allocation bitmap (type 0x81) and the up-case table (0x82). The
  table is unpacked into 65536 units: a unit 0xFFFF and a count skip
  that many identical units.
- **Bitmap.** One bit per cluster from cluster 2, read and written one
  sector at a time; the free count is taken at the mount and kept.
- **Streams.** A stream with `NoFatChain` lies in one run from its first
  cluster, any other follows the FAT; the last position of a chain is
  kept, so a file read in order walks its chain once. Bytes past the
  valid data length read as zeros.

## Entry sets

- **Reading.** A file entry (0x85) gives the count of the entries after
  it, its checksum over the whole set without its own two bytes, and the
  attributes; the stream extension (0xC0) the flags, the name's length
  and hash, the valid and the data length and the first cluster; the
  name entries (0xC1) 15 units each. A set whose checksum does not match
  is skipped.
- **Names.** Paths come as UTF-8 and become UTF-16; a lookup compares
  both names unit by unit through the up-case table. A name may hold
  what a long FAT name may.
- **Writing.** A new set takes the first run of free entries (a type
  below 0x80) of the directory; when there is none the directory grows
  by a zeroed cluster, a run turning into a chain when the cluster does
  not follow it, and its own stream entry in its parent gets the new
  size. Times are the CMOS clock as UTC, with their offsets marked
  valid.
- **Changes.** `mkdir` makes a directory of one zeroed cluster; `rm`
  marks a set's entries unused and frees its clusters; replacing a file
  rewrites the stream extension of its set with a new checksum and then
  frees the old clusters; `mv` writes a set with the old one's times and
  stream under the new name and then marks the old set unused. Every
  change sets the dirty flag in the boot sector first and clears it
  after the caches are written.

## Tests

- `kernel/tests/exfat_test.tmxl` on the fixture of
  `docker/dualboot/make-exfat-fixture.sh` (mkfs.exfat and Linux's
  driver): the scan with label and serial, names without case and with
  umlauts, a run and a chain, 300 long names; then directories, whole
  and streamed files, replacing, renaming, removing and a directory that
  grows; after each a check that every cluster has one owner, the bitmap
  and the free count agree, every set's checksum and hash are right and
  the dirty flag is clear.
- `scripts/exfat-test.ps1` (`tamxos-next`): an exFAT stick as `nvme0`
  made by Linux; `mount` with the label, reading, a 12 MB copy onto TamFS
  with the checksum Linux reads, `write`, `mkdir`, `mv`, `cp`, `cp -r`
  both ways, `rm` and `rmdir`; then `fsck.exfat -n` clean and Linux
  reading what TamXOs wrote.

## Notes from later rounds

- The mount kind is `MOUNTS_KIND_EXFAT` (4). The module holds one
  volume at a time: `exfat_use` mounts another one in its place, and
  refuses with `FAT_E_BUSY` while a stream is open.
- Entry sets take their times from the hook `ex_clock` (`fs_unix` by
  default); host tests replace it, since CMOS port I/O faults there.
- The fixture lies in `kernel/tests/data/exfat.idx` and `.dat`; rebuild
  it with `make-exfat-fixture.sh`. `exfat-test` makes and checks its
  stick with `make-disk.sh exfat-build` and `exfat-check`; the helper
  container needs `--privileged` for exFAT, since Linux's driver runs on
  a loop device.
- FAT32 gained long names the round before (M26c, 0.1.0, without a
  design page), which replaces the 8.3-only rule of M19:
  `fat_find_comp` finds a component by its long name or its 8.3 alias
  without case, `fat_insert_leaf` writes long entries before a unique
  alias like `LONGNA~1.TXT`, and an 8.3 name in lower case stays one
  entry with the NT case flags in byte 12 (`FAT_CASE_BASE` 0x08,
  `FAT_CASE_EXT` 0x10). `mv` and `cp -r` keep long names.
