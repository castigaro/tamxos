# ADR 0045 – Shrinking NTFS from the stick

Status: accepted (M30)

## Context

M24 made room for TamXOs next to Debian by shrinking an ext4 partition
from the live stick, with an undo log on the stick and a check before
and after. A PC with Windows holds an NTFS volume instead, and until
now the guide sent the user to Windows' Disk Management to shrink it.
TamXOs already reads NTFS (M26) and writes it (M27): the MFT with its
fixups, run lists, `$Bitmap`, `$LogFile`, the dirty flag and the
mirror are known. ntfsresize, the tool GParted uses, shows that a
shrink needs no more than a relocation of the clusters past the new
end and a rewrite of a few system files.

## Decision

- **One `shrink` for both file systems.** `shrink <part> <size>
  [<part>]` looks at the partition's first sector: an NTFS boot sector
  takes the shrink to `kernel/ntfs_shrink.tmxl`, everything else to
  the ext4 shrink. The rules of M24 stay: only from the stick, only a
  primary MBR or a GPT partition, never the root disk, the plan
  without the last word, the undo log `/var/shrink/<part>.log` and
  `shrink undo`. `ntfs info <part>` is the counterpart of `ext4 info`.
- **The check is an owner map.** Every MFT record in use is read, the
  runs of every non-resident attribute are decoded, and every cluster
  gets exactly one owner in a bitmap in memory; then that bitmap must
  equal `$Bitmap` bit for bit. A volume where they disagree, a run
  past the volume or a record that does not read is refused with the
  advice to let Windows check it. The check runs before the shrink,
  again on the result, and alone as `ntfs info`.
- **Relocation by pieces, metadata by rewriting records.** What lies
  past the new end moves into free clusters below it, in one piece
  where there is one, else in pieces, with the first free run from a
  moving hint; the MFT and `$MFTMirr` move only in one piece. Each
  move is a change to the run list of one attribute in one record
  (base or extension record alike, so attribute lists need no special
  handling); a record whose new run list does not fit is refused
  before anything is written. `$Bitmap` is cut to the new size with
  its tail bits set, `$BadClus:$Bad` to the new volume, the boot
  sector gets the new sector count and the places of the MFT and the
  mirror, and its backup goes to the new last sector. `$Volume` is
  dirty during the rewrite and clean after it, as in M27, so Windows
  does not have to check the volume.
- **The undo log of M24.** The data copy goes into clusters the old
  volume does not use and needs no log. Every rewrite that replaces
  sectors the old volume uses goes into the log first, in batches of
  16 writes; a write into a moved cluster's new place needs none. The
  log, `shrink undo`, the boot-time warning and the partition table
  cut (MBR, or both GPT copies) are the ones of M24.
- **Windows' layout.** The new partition size is whole MiB; the boot
  sector says one sector less, with the backup boot sector in that last
  sector, as Windows' own format lays a volume out.

## Consequences

- A Windows PC takes TamXOs without Disk Management: `ntfs info`,
  `shrink`, `install-part`, as on a Debian PC.
- The check holds one bit per cluster in memory: a 2 TB volume with
  4 KiB clusters needs 64 MiB, the same as the ext4 checker.
- A volume that Windows hibernated, left dirty or holds a BitLocker
  volume is refused, as it is for writing; `parts` names BitLocker.
- Files are never defragmented, only moved; a volume whose records are
  too full for a longer run list must be defragmented in Windows
  first.
- The shrink is checked against ntfs-3g in the container and against
  Windows' `chkdsk` on a VHD, like the writer of M27.
