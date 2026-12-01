# ADR 0037 – Mounts under /mnt and cp

Status: accepted (M25b)

## Context

M25 showed one ext partition read-only at `/mnt`, and only `cat` over
SSH got a file out of it. From TamXOs the user wants to reach the local
disks at any time: Debian's partition, a USB stick from Windows, more
than one at once, mounted again after a restart, and files copied
between them and TamFS. On a PC where TamXOs runs from the stick
nothing can be pasted, so the commands must not need long arguments
such as UUIDs.

## Decision

- **Up to four mounts at `/mnt/<name>`.** `kernel/mounts.tmxl` keeps
  the table; `/mnt` itself lists them. The ext reader of M25 stays
  read-only; FAT32 mounts read and write through the FAT code of `/boot`.
  Only admins reach `/mnt`, as before.
- **FAT volumes take turns.** `fat.tmxl` keeps one volume's state in
  statics. `fat_save` and `fat_restore` hand that state between the ESP
  at `/boot` and the FAT mounts, so the FAT code stays as it is; the
  ext reader reloads its superblock when another ext mount is used.
- **The shell asks.** `mount` without arguments lists the partitions
  that hold ext2, ext3, ext4 or FAT32 and asks for a number, a name
  (the label in lower case is offered) and whether to keep the mount.
  `mount <part> [<name>] [keep]` does the same in one line.
- **`/etc/mounts` names file systems, not disks.** Each kept mount is a
  line with its name, `ext` or `fat` and the UUID or the FAT serial. The
  boot mounts the ones whose file system it finds; a USB stick plugged
  in later is added to the disk table and mounted then, and a stick that
  is pulled takes its mount with it.
- **`cp` copies files between TamFS, `/boot` and `/mnt`** as a stepped
  job of 64 KiB pieces, like `shrink`, so the network keeps running. A
  FAT target gets its clusters at the start and its directory entry at
  the end, so a failed copy leaves the old file.

## Consequences

- Debian's files and a stick's files reach TamFS and back without
  another computer, and the mounts come back by themselves.
- NTFS, exFAT, FAT16, long FAT names, writing ext4 and copying whole
  directories are left for later rounds; writing ext4 is next.
- The self-hosted compiler needed room for more symbols and procedures
  once the kernel grew past 8192 symbols.
