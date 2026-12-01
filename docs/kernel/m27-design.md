# M27 – Writing NTFS

Design of `kernel/ntfsw.tmxl`, the NTFS writer beside the reader of M26
(ADR 0042). The path layer calls it for every change under an NTFS
mount whose read-only code is `NTW_OK`.

## When it writes

`ntfsw_probe` runs at the mount and gives `NTW_OK` or a reason:

- `NTW_RO_HIBER` – `hiberfil.sys` starts with `hibr` or `wake`.
- `NTW_RO_DIRTY` – the dirty flag of `$Volume`, or a `$LogFile` whose
  first restart page neither is all `0xFF` nor has an empty client list
  or the clean flag (`0x0002`) in its restart area.
- `NTW_RO_FORMAT` – NTFS other than 3.1, clusters above 4 KiB or
  above the index block size, `$MFT` with an attribute list or a
  resident `$BITMAP`, `$Bitmap` or `$LogFile` resident, `$UpCase` not
  128 KiB.

`ntw_maps` maps, once per mount (`ntfs_gen`), the runs of `$Bitmap`,
of the bitmap of `$MFT` and of `$LogFile`, and reads `$UpCase`.

## A change

`ntw_begin` empties `$LogFile` with `0xFF` at the first change of a
mount and sets the dirty flag of `$Volume` (record 3, written to
`$MFTMirr` too). `ntw_end` writes the two bitmap caches out, makes the
reader forget its cached lookup and data, clears the dirty flag unless
the disk failed, and flushes the disk.

- **Clusters.** `ntw_alloc` takes the clusters right after a stream's
  last run when they are free, else one free run found once around the
  volume from a hint, else up to 256 runs; `ntw_runs_append` lengthens
  the last run when the new one follows it.
- **Records.** `ntw_mft_alloc` takes the first free record from 24 on
  whose record is not in use, with its old sequence number; without one
  `ntw_mft_grow` adds 64 records, formatted as free ones, grows the
  bitmap of `$MFT` within its clusters or by one, and rewrites both
  attributes in record 0 and its mirror. A record is written with a new
  update sequence number (`ntw_protect`).
- **Attributes.** `ntw_attr_cut` and `ntw_attr_put` edit a record in
  memory, the latter in the order of types with the next instance
  number; `ntw_res_attr` and `ntw_nonres_attr` build attributes, the
  run list encoded with the fewest signed bytes.

## Directories

`ntw_collect` reads every entry of a directory, from its root and every
block its `$I30` bitmap marks used, without child pointers, and sorts
them (merge sort over offsets) by the names in upper case through
`$UpCase` and then exactly. A change drops the entries of a record
(`ntw_drop`, its DOS name too) and adds one (`ntw_add`).

`ntw_dir_write` writes the list back. A directory without blocks keeps
its entries in the root while they fit in the record. Otherwise
`ntw_tree` builds the B-tree from the leaves up: `ntw_pack` fills
blocks, each entry that does not fit goes one level up with the block
before it as its child, and the last block of a level keeps at least
one entry; the levels repeat until one block remains, which the root's
end entry points to. A dry run counts the blocks; missing ones are
allocated after the last run of `$INDEX_ALLOCATION`, the attributes and
the index root change in the record first, then the blocks are written,
then the record.

## Operations

`ntfsw_mkdir`, `ntfsw_remove` (an empty directory or a file with one
name and no attribute list; records below 24 are refused),
`ntfsw_stream_begin`/`put`/`end` (the clusters are taken at the begin,
the record and the entry at the end, a file of the same name goes
then), `ntfsw_write_file` and `ntfsw_rename` (the record loses its names
and gets one POSIX name whose times, sizes and flags come from its
`$STANDARD_INFORMATION` and `$DATA`, the entry leaves the old directory and enters
the new one, a file of the new name goes; a directory cannot move below
itself). Names are checked by `ntw_set_name`. New records take the
security id of a sibling of the same kind (`ntw_sec_pick`). A removed
record with a reparse point or an object id leaves `$R` or `$O` too:
`ntw_view_drop` rewrites that view index with the same writer
(`ntw_ix`), its keys compared as runs of 32-bit numbers.

## Tests

- `kernel/tests/ntfsw_test.tmxl` on the M26 fixture with its
  `hiberfil.sys` cleared: the refusal while hibernated, directories,
  files whole and in pieces, a replaced file and its clusters, a broken
  copy, names Windows refuses and one with umlauts, 800 names in one
  directory read back in order, the MFT grown, moves, a change of case,
  a replaced target, a directory that cannot go below itself, and at
  the end every cluster and record given back but what the MFT and the
  fixture's index blocks keep.
- `scripts/ntfsw-test.ps1` (`tamxos-next`): a disk made by ntfs-3g,
  written by TamXOs (`mkdir`, `write`, a 12 MB `cp`, `cp -r` of 500
  files both ways, `mv`, `rm`, `rmdir`), read back by ntfs-3g with every
  checksum, `ntfsfix` clean, and read-write again after a restart.
- `scripts/chkdsk-test.ps1` (administrator PowerShell on the developer
  machine): Windows formats a VHD and writes a compressed folder,
  CompactOS files in LZX, XPRESS 4K and 16K and 1000 files; TamXOs reads
  them with their checksums and writes, copies, moves and removes;
  Windows' `chkdsk` finds no problems and Windows reads every file.

## Notes from later rounds

- `vfs_nt_change` in the path layer routes the changes to the writer.
- Rule: every change rewrites the indexes it touches from the sorted
  list (`ntw_collect`, `ntw_dir_write`); never split or merge index
  blocks in place.
- Records with hard links or an attribute list are never changed.
- New names are POSIX names, since `chkdsk` wants a DOS name beside
  every Win32 name; a renamed record takes its sizes from the record
  (`ntw_dup`).
- `scripts/ntfsw-test.ps1` gets its disk from `make-disk.sh ntfs-tree`;
  `scripts/chkdsk-test.ps1` needs the user to confirm its UAC prompt.
