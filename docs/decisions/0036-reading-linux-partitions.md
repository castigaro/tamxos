# ADR 0036 – Reading Linux partitions

Status: accepted (M25)

## Context

Since M24 TamXOs lives next to Debian on the Lenovo. It can check
Debian's ext4 completely and shrink it, but it cannot show a single file
of it: copying a document from Debian or reading a configuration file
means starting Debian. The checker of M24b already knows the on-disk
format – superblock, group descriptors, inodes with their checksums,
extent trees and directories – so reading files needs little more.

## Decision

- **A read-only reader, separate from the checker.** `kernel/mnt.tmxl`
  keeps its own state and small block caches, so a mounted partition
  and a running `ext4 info` or `shrink` never share buffers. It reads
  inodes, extent trees and the block maps of ext2 and ext3, and
  directories by a linear walk, which covers indexed directories too.
  It never writes.
- **One mount at `/mnt`.** `mount <part>` (admins) shows one ext2, ext3
  or ext4 partition read-only at `/mnt`; `umount` takes it away. The
  path layer sends `/mnt` paths to the reader as it sends `/boot` paths
  to FAT, so `ls`, `cat` and `hexdump` work there unchanged. While
  nothing is mounted, `/mnt` stays an ordinary TamFS path.
- **Admins only.** The files keep the other system's owners and
  permission bits, which do not map onto TamXOs's users, so only admins
  read under `/mnt`.
- **Checked as far as cheap.** With `metadata_csum` every inode's
  checksum is checked, and extent headers, directory records and block
  numbers are checked for sense; anything else is the checker's job
  (`ext4 info`).
- **Refused rather than guessed.** Compression, an external journal,
  `meta_bg` and `dirdata` refuse the mount; inline data and encrypted
  files refuse the read. A journal that still holds changes is named at
  the mount, and the files show the state before them. Symbolic links
  are shown with their target, not followed.

## Consequences

- Debian's files can be read from TamXOs without starting Debian; with
  scp or sftp unaware of `/mnt`, getting a file to another computer
  still takes `cat` over SSH.
- Writing to ext4, following links, and files with inline data are left
  for later rounds.
- `shrink` refuses a mounted partition, so the reader never sees the
  file system change under it.
