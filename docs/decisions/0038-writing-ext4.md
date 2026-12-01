# ADR 0038 – Writing ext4 through its journal

Status: accepted (M25c)

## Context

M25b mounts Debian's ext4 at `/mnt/<name>` read-only. The user wants to
create, copy and remove files on Linux partitions from a TamXOs session
as on any other disk, and later to use the live stick as a rescue
system. A Linux file system must not be damaged by that, not even when
the power goes in the middle of a change, and Linux must find it clean
afterwards.

## Decision

- **Every change is one jbd2 transaction.** `kernel/ext4w.tmxl` builds
  the changed metadata blocks of one command (bitmaps, descriptors,
  inodes, directory and extent blocks, the superblock) in memory, writes
  them into the file system's own journal with a commit block, then into
  place, and empties the journal again. The format is jbd2's with
  checksums v3, so a transaction that a crash leaves behind is replayed
  by Linux at its next mount, by `e2fsck`, or by TamXOs when it mounts
  the partition again. File data goes into blocks that nothing names
  yet, before the commit, as in jbd2's ordered mode.
- **Only what Linux writes the same way.** Writing needs ext4 with
  4096-byte blocks, extents, `metadata_csum` and an internal journal,
  the features the checker of M24b knows, a clean superblock and an
  empty journal. Anything else stays read-only with the reason in
  `mount`: a file system that Linux has mounted or hibernated, one with
  errors or orphans, or a journal in another format. A journal that
  Linux never mounted gets checksums v3 as the kernel gives them.
- **Owner and group of the directory.** New files get mode 644 and
  directories 755, with the owner and group of the directory they are
  made in, so a file copied into `/home/<user>` belongs to that user;
  a set-group-ID directory passes that bit on.
- **Indexed directories keep their index.** A new entry goes into the
  leaf its hash leads to (legacy, half MD4 or TEA, signed or unsigned,
  as `ext4fs_dirhash`), and a full leaf splits by hash while its index
  node has room. Directories without an index grow by a block.
- **Limits instead of rare cases.** A change holds at most 512 blocks,
  a new file at most 1360 extents, an extent tree grows by one leaf
  where its parent has room; beyond that the command answers that the
  change is too large. Files with block maps, inline data, encryption
  or the immutable and append-only flags are refused.

## Consequences

- `write`, `mkdir`, `rmdir`, `rm` and `cp` work on ext4 mounts, and a
  crash at any write of a change leaves the old or the new state.
- A rescue session from the stick can copy files onto a Linux
  partition and take them off again.
- TamXOs gets a wall clock, the CMOS clock read as UTC, for the times of
  inodes and commits.
- NTFS, renaming, links, attributes and changing owners stay for later
  rounds.
