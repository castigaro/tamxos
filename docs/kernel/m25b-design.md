# M25b – Mounts under /mnt and cp

Up to four partitions of other systems appear at `/mnt/<name>`: ext2,
ext3 and ext4 read-only through the reader of M25, FAT32 read and write
through the FAT code of `/boot`. `cp` copies files between TamFS,
`/boot` and `/mnt` (ADR 0037). User view: `mount`, `umount` and `cp` in
[shell.md](../guide/shell.md#mount-part-name-keep).

## Pieces

- `kernel/mounts.tmxl` – the table of mounts, the scan for partitions
  that hold a file system a mount can show, the turns of the FAT
  volumes, `/etc/mounts`, and the mounts at boot and on hot plug.
- `kernel/mnt.tmxl` – the ext reader of M25 without a name of its own:
  `mnt_mount` takes a volume, `mnt_use` takes it again when another ext
  mount was used meanwhile, and the last path looked up is kept, so a
  file read in pieces is looked up once.
- `kernel/fat.tmxl` – `fat_save` and `fat_restore` hand the state of a
  mounted volume over; `fat_stream_begin`, `fat_stream_put` and
  `fat_stream_end` write a file in pieces.
- `kernel/vfs.tmxl` – `/mnt` lists the mounts, `/mnt/<name>/…` goes to
  the mount's reader; `boot_stream_begin`, `boot_stream_put` and
  `boot_stream_end` write a file in pieces under `/boot` or on a FAT
  mount.
- `kernel/blkdev.tmxl` – `blkdev_add_plugged` appends USB disks that
  came after the boot, `blkdev_gone` tells a pulled one.
- `kernel/shell.tmxl` – `mount` with its list and its dialog, `umount`
  and `cp` as a stepped job.

## Mounts

- **Candidates.** `mounts_scan` walks every disk: the entries of a GPT,
  the primary and logical partitions of an MBR, or the whole disk
  without a table. The first 4 KiB of each tell ext (`0xEF53` at 1080,
  with UUID and label) or FAT32 (`FAT32   ` at 82, with serial and
  label). The ESP that `/boot` shows is no candidate.
- **Names.** 1 to 24 letters, digits, `-`, `_` and `.`, not `.` or
  `..`. The suggestion is the label in lower case with other characters
  as dashes, else the partition's name, with a digit when it is taken.
- **Paths.** `vfs_mnt_rest` splits `/mnt/<name>/<rest>`; `/mnt` alone is
  the list of mounts, a name without a mount answers `no such file or
  directory`. While nothing is mounted, `/mnt` is an ordinary TamFS
  path, as in M25.
- **FAT turns.** Context 4 is the ESP, 0 to 3 are the mounts. Before
  another volume is used, the one in use is synced, its disk flushed and
  its state saved; then the other's state comes back with the hooks of
  its disk (`mounts_fat_rd`, `mounts_fat_wr` over `blkdev`), or the raw
  root device for the ESP. `install-part` releases the volume in use
  before it mounts the ESP of the target disk itself, and refuses that
  ESP while it is mounted under `/mnt`.
- **`/etc/mounts`.** Lines `<name> <ext|fat> <hex id>`, owned by the
  system with the bits 64; lines it does not understand are dropped.
  `mount … keep` adds or replaces a line, `umount` drops it, and the file
  is removed with its last line. At boot, `mounts_boot` mounts each
  entry whose kind and id a candidate has; `mounts_poll` in the main
  loop takes away the mounts of pulled USB disks and tries the missing
  entries again once a disk was plugged in.

## Writing in pieces

- **FAT.** `fat_stream_begin` checks the parent directory and the free
  space and allocates the whole chain; every piece but the last is a
  whole number of clusters. `fat_stream_end` looks the directory up
  again, since the volume may have been used meanwhile, then points the
  entry to the new chain and frees the old one; on a failure it frees
  the new chain and the old file stays.
- **cp.** The source is read and the target written in pieces of 64
  KiB, one piece per step of the shell's pump, with the rights of the
  session's user for TamFS. A target on TamFS is truncated first; a
  directory as target takes the source's last name. One copy runs at a
  time; a session that goes away ends its copy, and a target on FAT then
  keeps its old contents.

## Tests

- `kernel/tests/mnt_test.tmxl` on the ext4 fixture of M24b: the scan
  finds the ext4 partition with its UUID, a mount at `/mnt/x`, names
  refused, a second mount of the same partition refused, `/mnt` listing
  the mounts, everything of M25 below `/mnt/x`, and a refused volume
  answering `damaged` until it is sound again.
- `kernel/tests/mounts_test.tmxl` on two FAT32 partitions of a RAM disk
  and a TamFS RAM disk: names, the suggestion, files on both volumes
  read while they take turns, a file in pieces with reads from the other
  volume between them, the free clusters, an aborted piece write, a
  piece that is no whole number of clusters, the files after umount and
  mount, and `/etc/mounts` with its owner and bits, mounting again by
  serial, dropped lines and the file removed with its last entry.
- `scripts/mount-test.ps1` on `tamxos-next`: the helper builds the
  Debian test disk as `sd0` and a FAT32 stick (`mkfs.vfat`, one file
  from `mcopy`) as `nvme0`; the running TamXOs lists both, mounts ext4
  at `/mnt/debian` and compares with `debugfs`, mounts the stick with
  `keep`, writes and copies Debian's kernel copy onto it and files back
  to TamFS, refuses an ext target, a directory and the same file, mounts
  the stick again after a restart, mounts it through the dialog in an
  interactive session, and leaves `e2fsck -fn` and `fsck.fat -n` clean
  with the copy's checksum equal to Debian's file.

## Notes from later rounds

- Rule: never call `fat_mount` beside the FAT turns without
  `mounts_fat_release` first, as `install-part` does; otherwise the
  saved state of the volume in use is lost.
- The dialog of an interactive `mount` is the input mode
  `SHELL_INPUT_ASK`; `cp` is the shell job `SHELL_JOB_COPY`.
