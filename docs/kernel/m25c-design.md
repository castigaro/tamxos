# M25c – Writing ext4

An ext4 mount under `/mnt/<name>` takes `write`, `mkdir`, `rmdir`, `rm`
and `cp`. Each command is one transaction through the file system's own
journal (ADR 0038). User view: `mount` and `cp` in
[shell.md](../guide/shell.md#mount-part-name-keep).

## Pieces

- `kernel/ext4w.tmxl` – the writer: opening a change, the transaction
  and its journal, the replay, allocation, extent trees, directory
  entries with the directory hashes, and the changes themselves.
- `kernel/ext4.tmxl` – the checker of M24b lends its geometry, its
  descriptors in memory, its workspace and its checksums.
- `kernel/mnt.tmxl` – the reader looks up paths; `mnt_forget` drops what
  it cached once a change is in place.
- `kernel/vfs.tmxl` – changes under an ext mount go to the writer.
- `kernel/mounts.tmxl` – the replay and the check whether a mount is
  written happen at `mount`; the table keeps the reason as `ro_code`.
- `kernel/arch/x86/rtc.tmxl` – the CMOS clock as seconds since 1970, read as UTC.

## A change

- **Opening.** `e4w_begin` takes the checker's state for the volume the
  reader uses: the superblock and geometry of `e4_open_geometry`, the
  descriptors of `e4_open_gdt`, 2 MiB for the transaction, and the
  journal. It refuses, with the reason as the text of `read-only file
  system`, a superblock without the clean flag or with `needs_recovery`,
  errors or orphans, and a journal that is not empty. Only one change is
  open at a time; `ext4 info` and `shrink` wait for it, and it for them.
- **Reading.** `e4w_get` reads a block as the change left it so far,
  from the transaction or from the disk; inodes, bitmaps and directory
  blocks all go through it.
- **Allocation.** Blocks come in runs from the group of the parent
  directory on, inodes from its group; a group whose block bitmap was
  never set up gets one from the descriptors, checked against its free
  count, and a group that takes its first inode gets its block bitmap
  set up too, as the kernel does it. The descriptor's counts, flags and
  `itable_unused` change with each.
- **Sealing.** The bitmap checksums go into the descriptors, every
  changed descriptor block and the superblock with the free counts summed
  from the descriptors into the transaction.
- **Commit.** In this order, each followed by a flush: the data blocks
  of new files; the superblock on the disk with `needs_recovery` and its
  old counts; the journal superblock with the log's start; a descriptor
  block with one tag per block (a block that starts with the journal's
  magic is escaped) and the copies; the commit block. Then the blocks go
  into place, the journal superblock gets start 0 and the next sequence,
  and `needs_recovery` goes off. Tags, descriptors and the commit carry
  CRC-32C checksums v3 with the journal's UUID as seed.
- **Crash test.** A file `/var/ext4/crash-next` on TamFS makes the next
  change stop after its commit block and holds further changes on that
  partition until it is mounted again.

## Replay

When the partition is mounted, a superblock with `needs_recovery` and
the clean flag – what a crash of TamXOs leaves, since Linux clears the
flag while it has the file system mounted – gets its journal replayed:
a first pass finds the last whole transaction, checking every
descriptor's and commit's checksum, a second writes each tagged block
into place after checking its own; a revoke block, which only Linux
writes, leaves the journal to Linux. Then the journal is emptied and the
flag goes off.

## Files and directories

- **New inodes** get mode 644 or 755, the owner and group of the
  directory, the times of the clock, a random generation, an extra size
  of 32 and an empty extent tree.
- **Writing in pieces.** `e4w_stream_begin` takes every data block of
  the file at once; `e4w_stream_put` writes the pieces into them;
  `e4w_stream_end` builds the extent tree (up to four extents in the
  inode, else up to four leaves of 340), then creates the inode and its
  entry, or puts the new tree into the old inode and frees the old
  blocks, in one transaction. A file stopped half-way leaves nothing.
- **Directories.** `e4w_dir_find` and `e4w_dir_unlink` walk every leaf
  block, the entry before a removed one taking its space. Without an
  index, a new entry goes where an entry has room behind it, else into
  a new block at the end. With an index, the hash of the root's version
  (and the unsigned variant the superblock asks for) leads through one
  or two levels to the leaf; a full leaf splits by hash into a new
  block, its entries sorted, the cut moved to a change of hash, and the
  index node takes the new leaf behind the old one.
- **Extent trees** grow at their right end: the last extent grows, a
  free slot takes a new one, a full root moves its four extents into a
  leaf, and a full leaf gets a sibling while its parent has room.
- **Removing** frees the tree's data and node blocks, gives back the
  attribute block or lowers its count, clears the inode with its
  deletion time and frees it; a file with a second name only loses one.
  A directory must hold nothing but `.` and `..`, and its parent loses a
  link.

## Tests

- `kernel/tests/ext4w_test.tmxl` on the ext4 fixture of M24b: every name
  of its indexed directory lies in the leaf the hash leads to; a
  directory, a file, directories on the way of a path, a streamed 3 MiB
  file, 250 entries that split the indexed directory's leaves, replacing
  files, removing files, links and directories; after each the full
  check of `ext4.tmxl`. Then a change cut off after each of its writes
  in turn: the next mount finds the file whole or not at all, and the
  check passes; and the crash test's own stop with the replay at the
  next mount.
- `scripts/mount-test.ps1` (`tamxos-next`) writes the Debian test disk
  from a session: a directory, files, a copy of 12 MB within it, a
  replaced file, 300 entries in an indexed directory of 400, removals;
  a crash after a commit, which `e2fsck -E journal_only` replays on a
  copy and TamXOs at its next mount; then `e2fsck -fn` clean, debugfs
  reading the files, and the new ones owned by uid and gid 1000 like
  `/home/user`.

## Notes from later rounds

- Only ext4 with 4096-byte blocks, extents, `metadata_csum`, a journal
  and a clean superblock is written; `e4w_probe` gives the reason code,
  which the mount keeps in `Mount.ro_code` and `mount` shows
  (`e4w_ro_text`).
- The writer borrows the checker's state (`e4_open_*`, `e4_take`), so it
  and `ext4 info` or `shrink` exclude each other: `e4w_busy` tells the
  checker, the hook `e4w_others` the writer.
- Names a developer looks for: `e4w_dirhash` (the directory hashes of
  every version), `e4w_recover` (the replay), which `mounts_attach`
  calls at the mount.
