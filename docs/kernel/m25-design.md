# M25 – Reading Linux partitions

TamXOs shows an ext2, ext3 or ext4 partition read-only at `/mnt`, so
that the files of the system next to it can be read without starting
that system (ADR 0036). User view: `mount` and `umount` in
[shell.md](../guide/shell.md#mount-part-name-keep).

## Pieces

- `kernel/mnt.tmxl` – the reader: superblock, group descriptors,
  inodes with their checksums, extent trees and block maps, directories,
  path lookup and listings. Its state and caches are its own, apart
  from the checker of `kernel/ext4.tmxl`.
- `kernel/vfs.tmxl` – `/mnt` next to `/boot`: `vfs_mnt_rest` finds the
  part below `/mnt` while a partition is mounted; `boot_kind`,
  `boot_size`, `boot_read` and `boot_list` hand such paths to the
  reader, and `boot_mkdir`, `boot_remove` and `boot_write_file` refuse
  them with `read-only file system`. `vfs_boot` is true for both, so
  every command that works on TamFS only refuses `/mnt` as it refuses
  `/boot`, naming the right one.
- `kernel/shell.tmxl` – `mount [<part>]` and `umount`; a listing of a
  directory under `/mnt` goes entry by entry, so a large one fits;
  `ls /` shows `mnt/`; `shrink` refuses a mounted partition. Before
  every command the shell sets `mnt_allowed` to whether the session's
  user is an admin.
- `kernel/fat.tmxl` – the error codes `FAT_E_READ_ONLY`,
  `FAT_E_NO_MOUNT`, `FAT_E_DAMAGED`, `FAT_E_UNSUPPORTED` and
  `FAT_E_NOT_FILE` with their texts, since the shell reports `/mnt` and
  `/boot` alike.

## The reader

- **Mount.** The superblock at byte 1024 of the partition must carry
  the magic `0xEF53`, a block size of 1 to 64 KiB, an inode size that is
  a power of two from 128 to 1024, a descriptor size that is a power of
  two (32 without `64bit`), and a block count that fits the partition.
  The incompatible features compression, `journal_dev`, `meta_bg` and
  `dirdata` refuse it; `needs_recovery` is named. The root directory,
  inode 2, must read as a directory.
- **Inodes.** The descriptor of the inode's group gives the inode table;
  one block of descriptors and one block of the table stay cached. With
  `metadata_csum` the checksum covers the whole inode with its checksum
  fields counted as zero, seeded from the UUID or `s_checksum_seed` and
  the inode's number and generation, as in the checker.
- **Mapping.** With the `extents` flag the tree is walked from the inode
  to the leaf that holds the logical block, at most five levels; an
  unwritten extent and a gap read as zeros. The last leaf extent found
  is kept, so a file read in order walks the tree once per extent.
  Without the flag, the 12 direct blocks and the single, double and
  triple indirect blocks of ext2 and ext3 are followed.
- **Files.** A read copies block by block up to the inode's size.
  Inline data and the encryption flag answer `not supported`.
- **Directories.** The records of every data block are walked in order;
  entries with inode 0, `.` and `..` are skipped. This covers indexed
  directories, whose index lives in records the walk skips. A record
  whose length does not fit its block answers `damaged`.
- **Links.** A target shorter than 60 bytes sits in the inode where the
  block map would be; a longer one is read as file contents. Links are
  shown, never followed.

## Tests

- `kernel/tests/mnt_test.tmxl` on the ext4 fixture of M24b
  (`kernel/tests/data/ext4.idx`/`.dat`): refusals before and at the
  mount, the path layer with and without a mount, admins only, kinds and
  sizes, a one-block file, a 300-block file read at its last block, in
  its middle and across a block boundary, a sparse file whose holes read
  as zeros, a directory and a link that are no file, listings with
  sizes, both symbolic links and all 120 entries of the indexed
  directory, the fallback listing of `boot_list`, writes refused, a
  flipped byte in an inode caught by its checksum, `meta_bg` refused,
  and `/mnt` back to TamFS after `umount`.
- `scripts/mount-test.ps1` on `tamxos-next`: the helper of
  `docker/dualboot/` builds the Debian test disk as `sd0`; the running
  TamXOs mounts `sd0p1` and must show `/etc/os-release` as `debugfs`
  does, the 400 entries of an indexed directory, the size of a file and
  a symbolic link as `debugfs` gives them, and the kernel's `MZ` header
  through `hexdump`; `write` and `cd` under `/mnt` are refused, `umount`
  gives `/mnt` back, and `e2fsck -fn` still finds the file system clean.
