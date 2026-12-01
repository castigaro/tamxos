# ADR 0040 – Reading and writing exFAT

Status: accepted (M26d)

## Context

Most USB sticks above 32 GB and most SD cards come formatted as exFAT,
which TamXOs did not show at all. A stick is the way files reach a PC
that runs TamXOs from the stick, and the way they leave it.

## Decision

- **A module of its own.** `kernel/exfat.tmxl` reads and writes exFAT:
  the boot sector, the FAT, the allocation bitmap and the up-case table
  found in the root, files in one run without a chain (`NoFatChain`) or
  in a chain, and directories of entry sets (file, stream extension and
  names). It keeps one volume at a time and mounts another when a
  different exFAT mount is used, like the ext and NTFS readers.
- **Sets stay sound.** Every set written carries its checksum and the
  name hash over the up-case table; names compare in upper case through
  that table, so umlauts match in either case. A change sets the
  volume's dirty flag in the boot sector, which the boot checksum leaves
  out, and clears it at its end.
- **New files in one run.** A file gets one run of clusters without a
  chain when the bitmap has one, else a chain over free clusters; a
  directory that grows past a run gets a chain. A file written in pieces
  takes its clusters at the start and goes into its directory at the
  end, replacing the old file then, so a failed copy leaves the old one.
- **The same calls as the other mounts.** `mount` lists exFAT with its
  label, `/etc/mounts` keeps it by serial, and `ls`, `cat`, `cp`, `cp
  -r`, `write`, `mkdir`, `rmdir`, `rm` and `mv` work on it.

## Consequences

- Sticks from Windows and cameras work in both directions without a
  second computer.
- Linux's exfat driver and `fsck.exfat` serve as the reference in the
  tests, through a privileged helper container with a loop device.
- Timestamps come from the CMOS clock, taken as UTC; times in other
  zones and the TexFAT extensions are left out.
