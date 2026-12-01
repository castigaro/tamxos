# M30 – Shrinking NTFS

Design of `kernel/ntfs_shrink.tmxl`, the shrink of an NTFS partition
from the live stick (ADR 0045), beside the ext4 shrink of M24b. The
shell's `shrink` picks it when the partition's first sector is an NTFS
boot sector; `ntfs info <part>` runs its check alone.

## Starting point

A Windows PC's disk is GPT with an EFI system partition, a Microsoft
reserved partition, the Windows volume and a recovery partition; an
older one is MBR with a system reserved partition and the volume. The
volume is NTFS 3.1 with 4 KiB clusters and 1 KiB records, its `$MFT`
near 3 GiB, its `$MFTMirr` in cluster 2; a volume ntfs-3g made has the
mirror in the middle of the volume.

The shrink reuses what M26 and M27 know: the reader's MFT with fixups,
run lists and attribute lists, and the writer's `ntw_maps` (the runs of
`$Bitmap`, of the bitmap of `$MFT` and of `$LogFile`), `ntw_log_clean`,
`ntw_protect` and `ntw_runs_encode`. From M24 it takes the undo log
(`sh_record_at`, `shrink_log_put`, `shrink_undo`, `shrinklog.tmxl`),
the stage constants, the partition table cut `sh_shorten` and the
messages in `e4_why`.

## When it refuses

`ns_open` mounts the volume with the reader and holds it (`ntfs_hold`:
no other NTFS volume takes its place in the reader until the shrink is
done). It refuses, before the check:

- a first sector that is not NTFS's (a BitLocker volume shows
  `-FVE-FS-` there, which `parts` names);
- `hiberfil.sys` that says Windows hibernated or stopped with fast
  startup, the dirty flag of `$Volume`, a `$LogFile` that is not clean,
  or a layout `ntw_maps` does not take.

`ntfs info` goes on with the check in these cases and reports the
reason under `shrink: refused`.

## The check

`ns_walk_record` reads every record of the MFT in order (256 per step
of the shell's pump) and, for each one in use, every non-resident
attribute's run list. Every cluster of a run becomes a bit in the owner
map `ns_own` (one bit per cluster, from `e4_take`); a cluster owned
twice, a run past the volume, a record that is not `FILE` while in use,
a bad fixup or a damaged run list stop the check. The walk counts the
clusters and records in use. Then `ns_bitmap_check` compares `$Bitmap`
with the owner map byte for byte, the bits past the last cluster masked
off: the first cluster where they differ is named, with the advice to
let Windows check the volume.

Extension records of a file with an attribute list are walked like base
records: each holds its own run list fragment with its own first VCN,
so a move is always a change to one attribute in one record.

## The plan

A shrink to a new size rounds the size down to whole MiB; the volume
then has `(sectors - 1) / spc` clusters, as Windows lays it out, with
the backup boot sector in the last sector of the partition.

During the walk, a run that reaches past the new end gives a *move*:
record, attribute offset, first VCN, old LCN and length of the part
past the end. Two attributes are cut before that: `$Bitmap`'s data to
the bytes the smaller bitmap needs (`align8(ceil(clusters / 8))`), and
`$BadClus:$Bad` to the new volume; what `$Bitmap` gives up is freed
after the comparison, and a bad cluster past the new end refuses the
shrink. The moves are at most 32768.

`ns_plan` finds a new place for every move below the new end in the
owner map: a free run of the whole length from a moving hint, else
pieces from the first free run on, each piece a move of its own. The
MFT (record 0) and `$MFTMirr` (record 1) take only one piece. A length
that found no whole run is remembered, so the search is not repeated
for longer ones. Without room the shrink refuses with the smallest size
it would take, the used clusters and a twentieth more.

`ns_fit` then rebuilds every changed record in memory (`ns_rebuild`):
a record whose new run lists do not fit is refused with the advice to
defragment the file in Windows first. Nothing is written until here.

## The copy

`ns_copy_step` copies the clusters of every move into their new place,
up to 256 KiB at a time, reads them back and compares. The new places
are free in the old volume, so the copy needs no undo record.

## The rewrite

`ns_write_step` writes the log header `WRITING` and then:

1. `ns_new_places`: the runs of `$MFT` and `$Bitmap` with the moves
   applied (`ns_apply_lcn`), the new places of the MFT's first cluster
   and of the mirror. From here records are read from where the
   rewrite puts them (`ns_mapped`), since the copy put them there.
2. The dirty flag of `$Volume` set.
3. Every changed record rebuilt (`ns_rebuild`): each attribute copied
   as it was, those with moves or a cut with their run list decoded,
   the moves applied (`ns_apply` splits the run that holds the old
   place around the moved piece), the runs cut and merged
   (`ns_cut`, `ns_merge`) and encoded anew; `$Bitmap` and `$Bad` get
   their new highest VCN and sizes. The record is protected with the
   next update sequence number and written; records 0 to 3 go to the
   mirror too.
4. `$Bitmap`'s contents: chunk by chunk (a cluster, or 4 KiB of a
   larger one) the bytes the owner map gives below the new end, ones
   past it; only chunks that differ are written.
5. The boot sector with the new sector count, the MFT's and the
   mirror's place, at the start and as the backup in the new last
   sector; the dirty flag cleared.

Every write goes through a queue of 16: a write that replaces sectors
the old volume uses (its old and new place are the same) gets an undo
record of the old contents first, all records of a batch in one write
to the log; a write into a moved cluster's new place needs none. The
batch counter serves `/var/shrink/stop-after` as in M24.

## The check of the result

The volume is mounted again at its new size (`ns_remount`): it must
mount, have the planned cluster count, not be dirty, map and have a
clean log. The walk and the bitmap comparison run again, and the
mirror must equal records 0 to 3. A failure undoes everything from the
log at once (`shrink_after_bad_check`). Then `sh_shorten` cuts the
partition's entry in sector 0 or in both GPT copies, and the log says
`COMPLETE`.

## `ntfs info`

```
tamxos:/# ntfs info nvme0p1
ntfs: reading every record and the bitmap; nothing is written
ntfs: checking the records, 50 %
ntfs nvme0p1: label "WINDOWS", 4096-byte clusters, 1024-byte records
  size 254 MiB, used 103 MiB, 60 of 128 records in use
  state: clean
  check: every cluster has one owner and $Bitmap agrees
  smallest size: 109 MiB, in whole MiB
  shrink: possible
```

## Tests

- `kernel/tests/ntfs_shrink_test.tmxl` runs on the host and on TamXOs
  over the NTFS fixture of M26 with `hiberfil.sys` cleared: 60 files
  of 74 and 49 clusters by turns are written through the writer and
  the smaller ones removed, so that files lie past the new end and the
  moves go into the holes in pieces. A digest of every stream of every
  record from 16 on is taken through the run lists; the shrink to
  16 MiB must keep it, move the mirror, leave the owner map and
  `$Bitmap` agreeing, write nothing past the new end, and keep sector 0
  but for the entry. Then a crash after every batch and at nine points
  within them, each followed by `shrink undo`, the digest and the check
  on the old size, and a shrink that then succeeds. Refusals: a size
  not smaller, one too small, one the data does not fit (nothing
  written), a hibernated volume, and a partition that is not NTFS.
- `scripts/ntfs-shrink-test.ps1` (`tamxos-next`): the helper builds a
  256 MiB NTFS disk with ntfs-3g whose files lie past 120 MiB with
  holes below; from the stick `parts`, `ntfs info`, the plan, a shrink
  stopped after two batches with the warning at the next boot and
  `shrink undo`, the shrink to 120 MiB, `install-part nvme0 rest` as a
  plan into the gap; `ntfsfix -n`, `ntfsresize --info` and the
  checksum of every file through ntfs-3g after the undo and after the
  shrink.
- `scripts/chkdsk-shrink-test.ps1` from an administrator PowerShell:
  Windows makes a GPT VHD with an EFI system partition like a PC's
  disk, fills its volume so that files lie past the new end, TamXOs on
  the stick shrinks it and plans `install-part` into the gap, and
  Windows attaches the disk again: `chkdsk` must find no problems, the
  volume must not be dirty, every file must read with its checksum,
  Windows must see the smaller partition and the gap, and it must grow
  the volume back into the gap with `chkdsk` clean again.

## Open points

- A volume whose `$MFT` or `$MFTMirr` lies past the new end in pieces
  is refused; moving them in pieces would need the MFT's first run
  split and the boot sector's `mft_lcn` is only its first cluster.
- A record too full for a longer run list is refused; splitting an
  attribute into an attribute list is not done.
- The owner map needs contiguous memory of one bit per cluster.

## Notes from later rounds

- `parts` names a BitLocker volume (`-FVE-FS-` in its first sector,
  `parts_bitlocker`); since M76a `shrink` refuses one.
- `scripts/ntfs-shrink-test.ps1` uses `make-disk.sh ntfs-shrink-build`
  and `ntfs-shrunk-check` of `docker/dualboot/`;
  `scripts/chkdsk-shrink-test.ps1` needs the user to confirm its UAC
  prompt.
