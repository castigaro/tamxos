# M26 – Reading NTFS

A Windows partition appears under `/mnt/<name>` read-only (ADR 0039).
User view: `mount` in [shell.md](../guide/shell.md#mount-part-name-keep).

## Pieces

- `kernel/ntfs.tmxl` – the reader: boot sector, MFT records, runs,
  attribute lists, directory indexes, names, links, and the calls of the
  path layer.
- `kernel/mounts.tmxl` – NTFS candidates by the OEM name `NTFS    ` of
  the boot sector, with the serial as id and the label from `$Volume`;
  the kind `ntfs` in `/etc/mounts`; the read-only reason from
  `ntfsw_probe` since M27 (`docs/kernel/m27-design.md`).
- `kernel/vfs.tmxl` – `vfs_rd_*` send paths of an ext or NTFS mount to
  its reader; changes on NTFS are refused.
- `kernel/shell.tmxl` – listings go through `vfs_rd_*`; `mount` warns
  about a hibernated or dirty volume.

## The volume

- **Boot sector.** Bytes per sector (512 to 4096), sectors per cluster
  (a power of two, or 2 to the power of its negation above 0x80), the
  total sectors, the MFT's first cluster, and the sizes of a record and
  an index block from their size codes (clusters when positive, else 2
  to the power of the negation).
- **MFT.** The first records are read through a run of 16 records at the
  MFT's cluster; record 0, `$MFT`, then gives the runs of the whole
  table. Each record and index block gets its update sequence applied:
  the last two bytes of every 512-byte sector must hold the sequence
  number and get their saved bytes back.
- **Attributes.** A resident value is copied, a non-resident one gives
  its run list: per run a length and a signed offset to the last
  cluster, an offset of zero bytes meaning a hole. The data size and the
  initialized size come from the piece that starts at VCN 0; bytes past
  the initialized size read as zeros.
- **Attribute lists.** When a record holds `$ATTRIBUTE_LIST`, the pieces
  of a stream are taken from every record it names, in VCN order; the
  index root of a large directory may lie in another record that way.
- **State.** The dirty flag of `$Volume`'s information, and the first
  four bytes of `hiberfil.sys` (`hibr` or `wake` without case), set
  `ntfs_dirty` and `ntfs_hibernated` for the warning of `mount`.

## Directories

- **Walk.** `ntfs_dir_start` takes the index root of `$I30` and, when
  the root has children, the runs of the index allocation;
  `ntfs_dir_step` walks the B-tree in order with a stack of up to eight
  levels: an entry with a child is entered first, the last entry of a
  node only leads to its child. Index blocks lie at VCN times the
  cluster size, or times 512 when a block is smaller than a cluster.
- **Entries.** Each key is a `$FILE_NAME`: the record number in the low
  48 bits of the reference, the name in UTF-16 and its namespace.
  Listings leave out DOS names (namespace 2) and records below 24; a
  lookup takes every name, comparing ASCII letters without case.
- **Lines.** As the ext reader writes them: `name size` with the size of
  the record's own `$DATA`, `name/`, and `name -> target` for a
  symbolic link (tag `0xA000000C`) or a junction (`0xA0000003`), the
  target being the print name.

## Files

`ntfs_data_open` maps the unnamed `$DATA` of a record once for reads in
pieces. A reparse point other than a link or CompactOS, and encryption, answer
`not supported`; compressed and CompactOS files are read as M26f
(`docs/kernel/m26f-design.md`) describes. Whole clusters in a row are read in one call;
holes and the part past the initialized size are zeros.

## Tests

- `kernel/tests/ntfs_test.tmxl` on the fixture of
  `docker/dualboot/make-ntfs-fixture.sh` (mkntfs and ntfs-3g): the scan
  with label and serial, the mount and the hibernation, a resident file
  by its name in other case, a hard link, umlauts, files of 300 and 320
  clusters in 126 pieces, a hole, a directory of 300 names whose index
  root lies in another record through an attribute list, a symbolic link
  made as Windows makes it, the system files left out, compressed and CompactOS
  files (M26f), changes refused, and the admin right.
- `scripts/ntfs-test.ps1` (`tamxos-next`): an NTFS disk made by ntfs-3g
  as `nvme0` with a hibernated Windows; `mount` with the label and the
  warning, a name without case, 500 entries, umlauts, a 12 MB copy onto
  TamFS with the checksum of `ntfscat`, refused changes, and the volume
  unchanged afterwards.

## Notes from later rounds

- An NTFS mount is the kind `MOUNTS_KIND_NTFS` of `kernel/mounts.tmxl`.
- The fixture is `kernel/tests/data/ntfs.idx` and `ntfs.dat`;
  `scripts/ntfs-test.ps1` gets its disk from `make-disk.sh ntfs-build`
  in `docker/dualboot/`. Both run the helper with FUSE for ntfs-3g:
  `--device /dev/fuse --cap-add SYS_ADMIN --security-opt
  apparmor=unconfined`.
