# ADR 0042 – Writing NTFS as a rescue system

Status: accepted (M27); amends ADR 0039, which kept NTFS read-only

## Context

A PC whose Windows no longer starts holds its user's files on NTFS. A
rescue system must copy files off it, and sometimes onto it: a driver,
a fixed configuration, a document from a stick. ntfs-3g shows that a
writer without the NTFS journal can work, if it never meets a volume
whose journal still holds changes.

## Decision

- **Only a volume Windows left clean.** `ntfsw_probe` makes a mount
  read-only when Windows is hibernated or stopped with fast startup
  (`hiberfil.sys`), when `$Volume` carries the dirty flag, when
  `$LogFile` is neither empty nor marked clean, and for layouts the
  writer does not handle (NTFS other than 3.1, clusters above 4 KiB or
  larger than an index block, `$MFT` with an attribute list or a
  resident bitmap). The text of `mount` says which.
- **$LogFile emptied, as ntfs-3g does.** Before the first change of a
  mount the whole `$LogFile` is filled with `0xFF`, which Windows takes
  as an empty log and starts afresh; during each change `$Volume` is
  marked dirty, so that a crash sends Windows to `chkdsk`.
- **Every directory index written anew.** A change collects all entries
  of the directories it touches, sorts them through `$UpCase` and
  writes the B-tree from the leaves up: in the root while it fits there
  and the directory has no blocks, else in blocks of equal depth under a
  root with one entry. No split or merge is ever done in place; blocks
  no longer needed stay allocated and are marked free in the index
  bitmap.
- **Plain files and directories.** New records carry
  `$STANDARD_INFORMATION` with the security id of a sibling of the same
  kind (else the parent's), one POSIX `$FILE_NAME`, as Windows writes
  on a volume without short names (a Win32 name without its DOS name is
  an error to chkdsk), and a non-resident `$DATA`, or `$INDEX_ROOT` for a
  directory. Names that Windows refuses (`\ / : * ? " < > |`, control
  characters, a trailing dot or space, device names such as `CON`) are
  refused. Files with hard links or an attribute list are neither
  replaced, renamed nor removed. A renamed record's name takes its
  times, sizes and flags from its `$STANDARD_INFORMATION` and `$DATA`; a
  removed record leaves `$R` of `$Reparse` and `$O` of `$ObjId` too. The MFT grows by 64 records at a time.
- **No short names, no journal of changes.** New files get no DOS name
  and `$UsnJrnl` gets no records, as with ntfs-3g.

## Consequences

- `cp`, `cp -r`, `write`, `mkdir`, `rmdir`, `rm` and `mv` work on a
  Windows partition and a Windows stick.
- Windows' `chkdsk` is the reference: `scripts/chkdsk-test.ps1` lets
  Windows make the volume and check it after TamXOs wrote on it.
- A directory of more than 16384 names, or with more than 1 MiB of
  entries, cannot be changed.
