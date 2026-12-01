# ADR 0039 – Reading NTFS

Status: accepted (M26)

## Context

The live stick should reach the files of a Windows PC as it reaches
Debian's: mount the Windows partition under `/mnt`, look around and copy
documents onto the stick or TamFS. Writing NTFS comes later; a first
round only reads, and must never change the volume Windows uses.

## Decision

- **A reader of its own.** `kernel/ntfs.tmxl` reads the boot sector, the
  MFT with its update sequences, attributes resident and in runs, holes,
  attribute lists that spread a file over several records, and
  directories as their B-trees of `$I30` index entries, in order. Names
  come from UTF-16 as UTF-8 and match without case for ASCII letters, as
  Windows compares them; DOS names find a file but are not listed, and
  the system files below record 24 are left out of listings.
- **The same calls as the ext reader.** A mount of kind `ntfs` goes
  through `ntfs_kind`, `ntfs_size`, `ntfs_read` and `ntfs_list_*`, which
  `vfs.tmxl` and the shell reach like `mnt_*`; `/etc/mounts` keeps it by
  the volume's serial, and `mount` shows its label.
- **Read-only, and honest about Windows' state.** Every change on an
  NTFS mount answers `read-only, TamXOs does not write NTFS yet`. When
  `hiberfil.sys` says that Windows hibernated or stopped with fast
  startup, or `$Volume` is marked dirty, `mount` warns that files may
  show an older state.
- **Refuse what is not plain data.** Files that NTFS compresses or
  encrypts, and files behind a reparse point other than a symbolic link
  or junction (CompactOS, OneDrive placeholders), answer `not supported`
  instead of showing wrong bytes. Symbolic links and junctions show
  their target and are not followed.

## Consequences

- Documents and pictures of a Windows partition reach TamFS or a stick
  with `cp`, also when Windows does not start any more.
- NTFS compression (LZNT1), CompactOS (XPRESS, LZX), alternate data
  streams and writing are left for later rounds; writing must refuse a
  hibernated Windows or one with fast startup.
