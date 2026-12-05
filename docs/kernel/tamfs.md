# TamFS 3 – the on-disk format

TamFS 3 is the file system of TamXOs since M17 (ADR 0026), implemented in
`kernel/fs.tmxl` with the journal and the check in `kernel/fsjournal.tmxl`
and the directory helpers in `kernel/fsdir.tmxl`. It is TamFS 2 of M16
(ADR 0023) plus a metadata journal, and it upgrades TamFS 2 and the flat
TamFS 1 of M6a in place. The file system lies on the plain disk or in the
optional encrypted volume of `kernel/crypt.tmxl`, whose format is at the
[end of this page](#the-encrypted-volume). This page describes the
formats and the rules that keep them consistent; the user's view is in
[docs/guide/files.md](../guide/files.md) and
[docs/guide/disk.md](../guide/disk.md). Where this page and the code
disagree, the code is right.

## Disk layout

Since M19 (ADR 0029) the disk is a GPT disk that boots through a BIOS
and through UEFI. `kernel/gpt.tmxl` reads and writes the partition table;
the details are in [m19-design.md](m19-design.md). Since M20 (ADR 0030)
"the disk" is the root disk that `kernel/blkdev.tmxl` picks – the
virtio disk, a SATA or an NVMe disk – and the layout and the formats
are the same on each; `install-disk` copies them raw onto another disk
([m20-design.md](m20-design.md)).

| Sectors | Content |
| --- | --- |
| 0 | protective MBR with stage 1 |
| 1–33 | primary GPT: header, 128 entries |
| 34–8191 | BIOS boot partition: stage 2, the kernel, the install marker in 8191 |
| 8192 – … | TamFS partition: the file system, plain or in the encrypted volume |
| aligned to 2048 | EFI system partition (ESP), FAT32, 73728 sectors (36 MiB) |
| last 33 | backup GPT |

- The TamFS partition has the type GUID
  `54616D58-4F53-5446-5333-000000000001`. `gpt_window` points the file
  system at it: `fs_set_base(gpt_fs_start)` and `blk_sectors` at its end.
  So the file system and the volume see exactly their partition, and
  everything before and behind it (boot area, ESP, backup GPT) passes
  the volume unencrypted.
- A disk without a GPT keeps the layout of M16 to M18: the file system
  from sector 8192 to the end of the device.
- **New disks.** On a blank disk with TamXOs's stage 1 in sector 0, the
  first boot writes the full layout: the ESP at the end, TamFS from 8192
  up to it. Only the container's virtio disk is set up from blank; a
  blank SATA or NVMe disk never becomes the root. Then the file system is formatted as before, and the ESP
  too (`esp: formatted`).
- **Migration.** On a disk of the old layout with a file system or a
  volume, TamXOs leaves the TamFS area exactly where it is,
  `[8192, device end)`, and writes only a primary GPT that places the
  ESP and the backup behind the end of the device (`gpt: written; the
  disk must grow to <n> sectors for the ESP`). In the container
  `run-qemu.sh` grows the disk file to fit on the next start, and the
  boot after it writes the backup (`gpt: backup written, esp ready`) and
  formats the ESP. Not a sector of the file system or the volume moves.
  On real hardware the disk cannot grow, and it keeps its TamFS without
  an ESP.
- TamXOs writes a GPT only when sector 0 holds its own stage 1 of the
  new layout (bytes 0x1BE–0x1FD zero). A foreign disk, or a boot area
  still of the old layout, is left alone.

## Overview

- Blocks of 4 KiB. The file system starts at the TamFS partition's first
  sector, 8192 (4 MiB) of the root disk, so block `n` lies at sector
  `8192 + 8n`. `fs_format` gives it the rest of the partition, or the
  volume blocks of an encrypted volume, at most 2^32 − 1 blocks, since
  block numbers are stored as `u32`.
- Block 0 holds the superblock, blocks 1 to `bitmap_blocks` the block
  bitmap, everything behind it is the data area. The inode table,
  directories, indirect extent blocks, the journal and file data are all
  allocated from the data area through the bitmap.
- The inode table is itself a file whose inode lives in the superblock.
  Inode `n` is the 128 bytes at byte `n · 128` of that file. Inode 0 is
  reserved, inode 1 is the root directory.
- A file maps its blocks through extents: 8 in the inode, up to 341 more
  in one indirect extent block.
- A directory is a file of 64-byte entries.
- All integers are little-endian. The layouts below are the records
  `TamSuper`, `TamInode`, `TamExtent` and `TamDirEntry` of `kernel/fs.tmxl`,
  `TamJournalHead` of `kernel/fsjournal.tmxl` and `CryptHeader` and
  `CryptEntry` of `kernel/crypt.tmxl`, which have no padding.

## Superblock

Block 0. The rest of the block after byte 256 is zero.

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 8 | `magic` | `TAMFS003` (`TAMFS002` on a TamFS 2 disk) |
| 8 | 8 | `block_count` | blocks of the file system, superblock included |
| 16 | 8 | `bitmap_block` | always 1 |
| 24 | 8 | `bitmap_blocks` | `ceil(block_count / 32768)`; TamFS 3 may keep more after `fs_tail_free` |
| 32 | 8 | `data_block` | first block of the data area, `1 + bitmap_blocks` |
| 40 | 8 | `root` | inode of the root directory, always 1 |
| 48 | 8 | `generation` | incremented and written at every mount |
| 56 | 8 | `journal_start` | first block of the journal; 0 on TamFS 2 |
| 64 | 8 | `journal_blocks` | length of the journal in blocks, 0 for none |
| 72 | 8 | `journal_head` | journal block at which recovery starts |
| 80 | 8 | `journal_seq` | sequence number of the record expected at the head |
| 88 | 40 | `reserved` | zero |
| 128 | 128 | `table` | the inode of the inode table (kind 1, file) |

`fs_mount` accepts the superblock only when:
- the magic is one of the two and the blocks fit on the device;
- `bitmap_block` and `root` have these values, `bitmap_blocks` covers
  `block_count` (exactly on TamFS 2), and `data_block` is
  `1 + bitmap_blocks` and lies below `block_count`;
- the table inode is a file whose size is a non-zero multiple of 4096
  with at most 349 extents, and inode 1 is a directory;
- a journal has at least 32 blocks, lies in the data area inside the file
  system, and its head does not lie behind its end.

A disk that fails stays unmounted. `kmain` formats only a blank area
([below](#format)); anything else is reported as `kernel: file system
unknown`, and TamXOs boots without a file system.

## Block bitmap

One bit per block of the file system, set for a used block. Block `b` is
bit `b mod 8` (least significant first) of byte `(b mod 32768) / 8` in
bitmap block `b / 32768`. The superblock, the bitmap blocks and the
journal are marked used and never freed; the allocator only hands out
blocks of the data area.

## Inode

128 bytes, in the inode table and, for the table itself, in the
superblock.

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 1 | `kind` | 0 free, 1 file, 2 directory |
| 1 | 1 | `mode` | permission bits: owner read, write, search in bits 5–3, others in bits 2–0 |
| 2 | 2 | `extents` | extents in use, 0 to 349 |
| 4 | 4 | `owner` | user number; 0 is the system |
| 8 | 8 | `size` | bytes |
| 16 | 8 | `stamp` | `fs_clock` at the last change of the content |
| 24 | 4 | `parent` | inode of the directory that holds the entry; the root's parent is 1 |
| 28 | 4 | `indirect` | block of the indirect extent block, 0 for none |
| 32 | 96 | `ext` | 8 extents of 12 bytes |

- A free inode is all zero. `fs_ialloc` takes the lowest free slot above
  1, zeroes it and sets kind, the default mode (`64` for a file, `75` for
  a directory, octal), the caller's user number as owner, the stamp and
  the parent.
- `fs_clock` is `arch_ticks` in the kernel: timer ticks since boot at 100 Hz,
  not a wall-clock time.
- `parent` is kept on create and move; path resolution handles `..`
  textually and does not read it. The table inode has owner 0, mode 0 and
  parent 0.

## Extents

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 4 | `logical` | first file block the extent maps |
| 4 | 4 | `start` | first device block |
| 8 | 4 | `count` | number of blocks |

- Extents are sorted by `logical` and do not overlap. File blocks that no
  extent covers are holes and read as zeros; growing a file with
  `fs_truncate` or writing past its end leaves such holes.
- Extents 0 to 7 lie in the inode. Extents 8 to 348 lie in the indirect
  extent block, 341 of 12 bytes from offset 0; its last four bytes are
  unused. The indirect block is allocated when the ninth extent is needed
  and freed when the extents fit in the inode again.
- When a block is appended that continues the last extent on the device,
  the extent grows; two neighbouring extents that continue each other are
  merged. One extent covers at most 2^24 blocks.
- A file holds at most 2^24 blocks, 64 GiB (`FS_MAX_SIZE`), in at most 349
  extents. A write that would need more fails with `FS_E_NO_SPACE`.

## Inode table

The table is the file described by `table` in the superblock. Its size is
always a multiple of 4096, 32 inodes per block. When no inode is free,
`fs_table_grow` appends zeroed blocks: as many as the table already has, at
most 64 at a time, or one when free space is short. The table never
shrinks, and freed inodes are reused from the lowest number. A freshly
formatted disk has one table block, the first block of the data area, with
the root in slot 1.

## Directories

A directory is a file of 64-byte entries, 64 per block:

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 4 | `inode` | inode of the entry; 0 marks a free slot, which is all zero |
| 4 | 1 | `kind` | 1 file, 2 directory, the same as the inode's |
| 5 | 1 | `len` | length of the name, 1 to 58 |
| 6 | 58 | `name` | the name, zero-filled behind `len` bytes |

- Names may hold any byte except `/` and zero; `.` and `..` cannot be
  names, since path normalization consumes them. Paths have at most 255
  bytes.
- There are no `.` and `..` entries. The directory's size is 64 bytes
  times the number of slots up to and including the last one in use;
  free slots before it stay.
- A new entry takes the first free slot, or a new slot at the end. Freeing
  the last slot shrinks the directory past all free slots at its end and
  releases the blocks behind the new size.
- Entries stay in slot order, and `fs_list` reports them in that order.
  `fsdir_list`, which SFTP uses, puts the directories first, sorted by
  name, and then the files in slot order.

## Allocation

`fs_alloc(goal, want)` takes, in this order: the goal block, which is the
block that would continue the file's extent, when it is free; else the
start of the first free run of `want` blocks (at most 256) within 65536
blocks of a next-fit position; else the first free block found. A run
keeps a file that is written in one go in one extent.

Before a call changes anything it checks that the data blocks, the new
directory blocks, a possible indirect block and a growth of the inode
table fit into the free blocks, and fails with `FS_E_NO_SPACE` otherwise,
so a write that does not fit leaves the file system unchanged.

## Permissions

`fs_as(uid, admin)` sets the credential for every following call and
`fs_as_system()` returns to user 0; the shell, scp, SFTP and the compiler
commands set it for their session before they act. User 0 and admins pass
every check. Everybody else is checked against the owner bits when the
user owns the inode, else against the other bits:

- reading a file needs read; writing or truncating it needs write;
- creating, deleting or renaming an entry needs write on its directory;
- listing a directory needs read;
- every directory along a path needs search;
- `fs_chmod` needs the owner or an admin, `fs_chown` an admin.

`fs_write`, `fs_truncate` and `fs_rename` create missing directories on the
way, owned by the caller with default bits, after checking write on the
deepest directory that exists. `fs_stat` needs search along the path only,
so sizes and owners are visible without read permission; `fs_size` needs
read. `fs_count` and `fs_name` walk only directories the caller may list
and search.

Failures leave a code for `fs_error()`: `FS_E_NOT_FOUND`, `FS_E_DENIED`,
`FS_E_EXISTS`, `FS_E_NOT_EMPTY`, `FS_E_NO_SPACE`, `FS_E_NOT_DIR`,
`FS_E_IS_DIR`, `FS_E_NAME`, `FS_E_IO`, whose texts `fs_error_text` returns
("no such file or directory" and so on). A change that needs more
metadata blocks than one transaction holds also fails with
`FS_E_NO_SPACE`. The procedures themselves are listed in
[m16-design.md](m16-design.md#tamfs-2-agent-f-kernelfstmxl-kernelfsdirtmxl-their-tests)
and [m17-design.md](m17-design.md#the-journal-and-tamfs-3-agent-b-kernelfstmxl-possibly-kernelfsjournaltmxl-tests).

## Transactions

Every public procedure starts with `fs_begin` and ends with `fs_end` or
`fs_done`. The superblock, one bitmap block, one inode-table block and one
indirect extent block are cached while a call runs. At its end `fs_sync`
hands them to the current transaction, in the order bitmap, indirect
block, table block, superblock, and commits it, so every change is on the
disk when the call returns. One call is one transaction: `fs_write`,
`fs_truncate`, `fs_delete`, `fs_rename`, `fs_mkdir`, `fs_rmdir`,
`fs_chmod`, `fs_chown`, the upgrade to TamFS 3 and `fs_tail_free`.

- **Metadata** goes through the transaction: the superblock, the bitmap,
  the inode table, indirect extent blocks, directory blocks, and the
  zeroed tail of the last block that `fs_truncate` keeps.
- **File data** is written to its home block at once, before the commit
  (ordered mode). A crash therefore never leaves metadata pointing at
  blocks that were never written. An overwrite of existing data is not
  atomic: after a crash the file can hold part old, part new contents.
- A data block goes through the transaction instead when a crash could
  otherwise clobber what committed metadata still names: a block that is
  already in the transaction, a block that the transaction freed (32 runs
  of freed blocks are remembered; beyond that every data write of the
  transaction is journaled), and a block of the newest record in the
  journal.
- A transaction holds at most 126 blocks, or the journal's length minus
  2. A larger change is split where the file system is consistent between
  two steps (`fs_tx_point`):
  - `fs_write` works in steps of 16 blocks;
  - releasing blocks goes in steps of at most 32768 blocks or 8 extents;
  - every directory that `fs_create_path` creates on the way ends a step.

  The steps are committed once they fill half of a transaction. A crash
  then keeps a prefix of the change: a long write keeps its first part,
  a truncate or a delete stops with a smaller file.
- A transaction of one block that differs from its home in at most one
  sector is written in place, since a sector write is atomic, and needs
  no record.

Reads go through a block cache, direct mapped by sector: a static base
of 256 blocks (1 MiB), grown from frames in powers of two up to a
hundredth of the RAM and back to the base at yellow (ADR 0077); a block of the current transaction is read from the transaction.
A write home goes to the device first and then into the cache; journal
writes bypass the cache. After a failed device access the call drops every
cached block and the open transaction, reloads the state from the disk
with recovery, and fails with `FS_E_IO`; when the reload fails, the file
system is unmounted.

On a TamFS 2 disk that kept no journal, metadata is written in place as
before M17, and a crash between the writes of one call can leave the
bitmap, the inodes and the directories out of step.

## Journal

The journal is a run of `journal_blocks` blocks from `journal_start` on.
`fs_journal_size` gives a file system 1/64 of its blocks, at least 256
and at most 8192, but never more than 1/8 of the blocks; below 32 blocks
it gets none. The container's 64 MiB disk has 256.

A record takes `n + 2` consecutive journal blocks for a transaction of
`n` blocks, `1 <= n <= 126`:

| Block | Content |
| --- | --- |
| descriptor | a `TamJournalHead` with the magic `TAMJDESC`, then the `n` home block numbers as `u64` from byte 24; zero behind them |
| `n` images | the new contents of the home blocks, in the order of the list |
| commit | a `TamJournalHead` with the magic `TAMJCOMT`, the same `seq` and `count`, then from byte 24 the SHA-256 over the first `24 + 8n` bytes of the descriptor and the `n` images; zero behind it |

`TamJournalHead`:

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 8 | `magic` | `TAMJDESC` or `TAMJCOMT` |
| 8 | 8 | `seq` | sequence number of the record, one more than the record before it |
| 16 | 8 | `count` | `n`, the number of images |

A commit (`fs_tx_commit`):

1. When the record does not fit behind the current position, the journal
   wraps: the superblock at home first gets the head 0 with the current
   sequence number, then the record starts at block 0 of the journal.
2. The descriptor, the images and the commit block are written, 64
   blocks per device request.
3. The images are written home, the superblock first, so an upgrade to
   TamFS 3 is never left half switched. This is the checkpoint.
4. The position moves behind the record and the sequence number grows by
   one. The home blocks of this newest record are remembered: an in-place
   write to one of them first moves the head stored at home behind the
   record, so recovery never replays an older image over it.

Since the checkpoint follows the commit at once, only the newest record
can be ahead of its home blocks. Recovery (`fs_j_recover`, at every mount
and every reload):

1. Follow the chain from `journal_head`: a descriptor with the expected
   sequence number and a count that fits, and a commit block with the
   same sequence number and count, then the next record.
2. Check the last record of the chain: its SHA-256, and that every home
   block lies inside the file system and outside the journal. A record
   that fails is discarded, and the next commit overwrites it.
3. If the record is whole and one of its home blocks differs from its
   image, write the images home again. The console reports `fs: journal
   replayed 1 transaction`, and `disk` counts it.
4. The mount then moves the head behind the chain and writes it with the
   new generation, which retires every record.

## Format

`fs_format`:
1. Writes a zero block 0, so a half-written file system never mounts.
2. Zeroes the journal, which lies right behind the first table block.
3. Writes that table block with the root in slot 1, a directory owned by
   user 1, `tam`, with the bits `75`.
4. Writes the bitmap with blocks 0 to the end of the journal marked used.
5. Writes the superblock: magic `TAMFS003`, generation 0, `journal_head`
   0 and `journal_seq` 1.
6. Mounts the new file system.

`kmain` formats only a blank area. `fs_area_blank` reads the first and
the last 4 KiB block behind the boot area past the cache, and both must
be all zero. On an encrypted volume these are the volume's first and last
block, which read as zeros until they are written. Every other disk that
does not mount is left alone.

## Upgrade from TamFS 2

`fs_mount` mounts a `TAMFS002` disk and then calls `fs_upgrade3`:

1. Compute the journal length with `fs_journal_size` and look for the
   first free run of that many blocks in the data area.
2. Without such a run, keep the disk as TamFS 2 and use it without a
   journal. The console says `fs: TamFS 2 kept without a journal, no free
   run of N blocks`, or `fs: TamFS 2 kept without a journal, the file
   system is too small for one`. The next mount tries again.
3. Zero the run, mark it used, and set the magic `TAMFS003`, the journal
   fields, head 0 and sequence number 1 in the cached superblock.
4. Commit that as the first transaction of the new journal: the record
   goes to the journal, then the superblock home, then the bitmap.

Crash safety:
- A crash before the record is complete leaves the TamFS 2 disk; the
  zeroed run was free.
- A crash after the superblock reached home leaves a TamFS 3 disk whose
  recovery replays the record and so writes the bitmap.
- A device failure ends with `fs: upgrade of TamFS 2 to 3 failed` and a
  reload.

On success the console reports `fs: upgraded TamFS 2 to 3 (journal of N
blocks)`.

## Upgrade from TamFS 1

TamFS 1 (`TAMFS001`, M6a) has the same block size, the same superblock
position and the same bitmap at block 1, followed by a fixed table of 256
inodes in 8 blocks; each inode holds a name of up to 55 bytes with
slashes, 12 direct block numbers and one indirect block of 1024 numbers.
Its bitmap marks every block before its data area used, the old inode
table included. `fs_mount` finds the old magic and calls `fs_upgrade`:

1. Check the old superblock against the TamFS 1 layout; a mismatch counts
   as no file system.
2. Count the files, the directories their names imply and the runs of
   consecutive blocks of every file. A file of more than 349 runs stops
   the upgrade with `fs: cannot upgrade TamFS 1 to 2: <name> lies in N
   pieces, at most 349 fit`.
3. Compute the blocks the new metadata needs – the inode table for files,
   directories and the root, one block per directory plus room for all
   entries, one indirect block per file with more than 8 runs, and one
   spare – and stop with `fs: cannot upgrade TamFS 1 to 2: N free blocks
   needed, M free` when the bitmap has fewer free.
4. Build the new superblock in memory only, with the old generation plus
   one. As user 1 with admin rights, grow the new inode table, set up the
   root and add every old file: its directories are found or created, its
   inode gets extents that point at the old data blocks, holes stay holes,
   the old size and stamp are kept. A component `.` or `..` gets a leading
   `_`; a file whose name is needed as a directory gets `~` appended until
   the name is free. Every new block comes from the bitmap, so it was free
   in TamFS 1.
5. Flush the bitmap, the indirect blocks and the table, then write the new
   superblock. This write is the switch.
6. Free the old indirect blocks and the 8 blocks of the old inode table,
   which now lie in the data area, flush again, report `fs: upgraded TamFS
   1 to 2 (N files, M directories)` and mount. The mount then continues
   with the [upgrade to TamFS 3](#upgrade-from-tamfs-2).

Crash safety follows from the order:

- Before step 5 the disk is a valid TamFS 1 disk: its superblock, inode
  table and data are untouched, and the new structures lie only in blocks
  that TamFS 1 did not use. The next boot upgrades again; blocks the
  interrupted attempt marked used stay used, a loss of space but not of
  data.
- After step 5 the disk is a valid TamFS 2 disk. A crash before step 6
  completes leaves the old table and indirect blocks marked used.
- A refusal in step 2 or 3 happens before any write. A device or
  allocation failure in steps 4 and 5 ends with `fs: upgrade of TamFS 1 to
  2 failed, the disk is unchanged`.

After a refusal or failure the mount fails. The area is not blank, so
`kmain` does not format it (`kernel: file system unknown`), and
`fs_format` itself refuses such a disk as well (`fs: not formatting a
TamFS 1 disk that could not be upgraded`). The kernel runs without a file
system, and a kernel from before M16 can still read the disk.

A kernel from before M16 does not know `TAMFS002`, and one from before
M17 knows neither `TAMFS003` nor the encrypted volume. Such a kernel fails
to mount the disk and formats it. A deploy must therefore never put an
older bootstrap image onto an upgraded disk; a kernel from before M19
knows no GPT, and its image of the old layout would overwrite the
partition table of a migrated disk.

## The encrypted volume

`kernel/crypt.tmxl` puts an optional encrypted volume into the area
behind the boot area (ADR 0026). It sits behind the `blk_read` and
`blk_write` hooks of `kernel/blk.tmxl`, so the file system on top sees an
ordinary, smaller device. An area of `a` blocks of 4 KiB (at most
2^32 − 1) is laid out from its end backwards:

| Blocks | Content |
| --- | --- |
| `0` to `v − 1` | the volume blocks; block `n` lies at sector `8192 + 8n` |
| `v` to `v + t − 1` | the tag table, `t = ceil((a − 1) / 65)` blocks |
| `a − 1` | the header in its first sector; the rest of the block is zero |

The volume has `v = a − 1 − t` blocks, at least 64, and the file system
on it has `v` blocks. The container's 64 MiB disk has `a = 15360`,
`t = 237` and `v = 15122`, an overhead of 1.6 %.

### Header

The record `CryptHeader`, 176 bytes; the rest of the sector is zero.

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 8 | `magic` | `TAMCRYPT` |
| 8 | 4 | `version` | 1 |
| 12 | 4 | `cipher` | 1, ChaCha20-Poly1305 |
| 16 | 4 | `kdf` | 1, PBKDF2-HMAC-SHA256 |
| 20 | 4 | `flags` | 0 |
| 24 | 8 | `iterations` | PBKDF2 iterations, 160000 for a new header (about 1 s on the home server) |
| 32 | 8 | `area_blocks` | `a` |
| 40 | 8 | `volume_blocks` | `v` |
| 48 | 8 | `tag_start` | first block of the tag table, equal to `v` |
| 56 | 8 | `tag_blocks` | `t` |
| 64 | 16 | `salt` | the PBKDF2 salt |
| 80 | 12 | `wrap_nonce` | the nonce of the wrapped master key |
| 92 | 4 | `pad` | 0 |
| 96 | 32 | `wrapped_key` | the master key, encrypted |
| 128 | 16 | `wrap_tag` | the tag of the wrapped key |
| 144 | 8 | `progress` | volume blocks encrypted so far; `v` once the volume is whole |
| 152 | 8 | `seq` | incremented at every header write |
| 160 | 16 | `mac` | the MAC of the header |

- The key-encryption key is PBKDF2-HMAC-SHA256 of the passphrase with
  `salt` and `iterations`, 32 bytes. It seals the master key under
  `wrap_nonce`, with bytes 0 to 79 of the header (magic to salt) as the
  associated data. Every wrap, also the one of `diskpass`, takes a fresh
  salt and nonce from the random pool.
- `mac` is the tag of an AEAD seal under the master key over an empty
  message, with the nonce `FF FF FF FF` followed by `seq` as 8 bytes and
  bytes 0 to 159 of the header as the associated data. Block numbers stay
  below `0xFFFFFFFF`, so this nonce never meets a block's.
- `crypt_detect` looks only for the magic. An unlock checks the fields
  against the area, unwraps the key (a failure is `wrong passphrase`) and
  then checks `mac` (a failure is `volume header was changed`).
- The header is one sector, so writing it is atomic.

### Tag table

64 entries of 64 bytes per block, 8 per sector; entry `n` belongs to
volume block `n`. The record `CryptEntry`:

| Offset | Size | Field | Content |
| --- | --- | --- | --- |
| 0 | 16 | `tag` | the tag of the current version |
| 16 | 8 | `counter` | the write counter of the current version |
| 24 | 16 | `prev_tag` | the tag of the version before |
| 40 | 8 | `prev_counter` | its write counter, 0 for none |
| 48 | 16 | `reserved` | zero |

Counter 0 with an all-zero tag means that the block was never written; it
reads as zeros.

### Blocks

- Block `n` is sealed with the master key, the nonce `n` as 4 bytes
  followed by the write counter as 8 bytes, and `n` as 8 bytes as the
  associated data. A block moved to another number fails.
- A write increments the counter. It first writes the sector of the tag
  table that holds the entry, with the new tag and counter as current and
  the old ones as previous, then the block.
- A read checks the current tag and, when that fails, the previous one.
  A crash between the two writes therefore still reads the old block,
  and the next write keeps that version as the previous one.
- A block that fails both is an I/O error, and the console reports `fs:
  block N failed authentication`.
- Requests below the area (the boot area, the GPT, `install`) and
  behind it (the ESP, the backup GPT) pass through
  unchanged. Requests inside it must be whole aligned 4 KiB blocks of the
  volume. Up to 16 tag blocks are cached; tag writes go through at once.

### Creation and conversion

- `crypt_create` sets up a volume on a blank area: it zeroes the tag
  table, takes a random master key and salt, and writes the header with
  `progress = v`. `kmain` then formats TamFS 3 on the volume.
- `crypt_convert_begin` encrypts a mounted plain file system in place. It
  needs the last `t + 1` blocks of the file system free; `fs_tail_free`
  checks that and shrinks the file system by them in one transaction.
  Then it zeroes the header block, writes the header with `progress = 0`
  and attaches the volume.
- `crypt_convert_step` takes each plain block from `progress` on, writes
  its entry with counter 1 and no previous version, then the sealed
  block. The header stores the progress every 256 blocks and at the end.
- While a conversion is unfinished, blocks below the progress point are
  decrypted and blocks above it pass through in clear.
- After a crash, `crypt_unlock` starts from the stored progress and moves
  it over every block that already authenticates, since such a block was
  sealed after the last header write. The shell's `encrypt` then resumes
  the conversion.
- A volume is never converted back to plain.

## The host tool

`tools/tamfs` reads this format on another computer, read only: the
partition, the encrypted volume, the newest journal record in memory
and the check (ADR 0043, [the guide](../guide/host-tool.md)). A change
of the format changes it too.

## Tests

The host tests in `kernel/tests/` run TamFS against a RAM disk behind the
hooks of `kernel/blk.tmxl`:
- `fs_test.tmxl` (the basic calls), `fs_dir_test.tmxl` (directories,
  more than 256 files), `fs_big_test.tmxl` (files larger than 4 MiB,
  many extents), `fs_perm_test.tmxl` (every permission rule under `fs_as`
  and every error code), `fs_upgrade_test.tmxl` (the upgrades of TamFS 1
  and TamFS 2 disks built in the test), `fs_base_test.tmxl` (the offset
  behind the boot area) and `fsdir_test.tmxl`.
- `fs_crash_test.tmxl` crashes a write, a write that creates its
  directories, an append, a rename across directories, a `mkdir`, a
  delete and a truncate after every number of device writes; the failing
  write is dropped, torn after its first half or written without its
  middle third (the harness `fs_crash.tmxl`). After every remount
  `fs_check` and the image check of `fs_check.tmxl` find no fault, and
  the operation is there completely or not at all.
- `fs_journal_test.tmxl` covers the prefix rule for split changes,
  in-place commits after a record, many wraps of the journal, the replay
  message, `fs_tail_free`, `fs_area_blank`, every fault `fs_check`
  counts, and a file system too small for a journal.
- `aead_test.tmxl` checks ChaCha20-Poly1305 against the vectors of RFC
  8439 sections 2.8.2 and A.5.
- `crypt_test.tmxl` covers the layout, round trips, the pass-through of
  the boot area, flipped bits in a block, a tag and the header, a crash
  between the tag and the block write, passphrases and their change, the
  file system on top of a volume, and a conversion crashed at several
  points.
- `unlock_test.tmxl` covers the line editor of the boot prompt, its
  decision tree and its drawing.

`fs_selftest` runs at every boot and creates, reads, overwrites and
deletes a file and a directory.
