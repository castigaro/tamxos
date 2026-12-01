# M26f – Compressed NTFS files and CompactOS

Design of the reading of LZNT1-compressed files and files that CompactOS
packed with XPRESS or LZX (ADR 0041). It extends the NTFS reader of M26
(`docs/kernel/m26-design.md`).

## Decoders

`kernel/ntfs_lz.tmxl` has three procedures, each for one buffer:

- `lznt1(src, n, dst, cap)` – chunks of up to 4 KiB, each with a 16-bit
  header (bit 15: packed; the low 12 bits: its length minus 3); a packed
  chunk holds flag bytes for eight tokens each, a back reference splits
  its 16 bits by the position in the chunk. A header of 0 ends the
  stream. It gives the bytes written, or `LZ_NONE`.
- `xpress_huff(src, n, dst, out)` – blocks of 64 KiB, each starting with
  256 bytes of 4-bit code lengths for 512 symbols, decoded through a
  table of 15 bits; symbols above 255 are matches with an optional
  length byte and word. True when exactly `out` bytes came out.
- `lzx(src, n, dst, out)` – one chunk as WIM and WOF pack it: verbatim,
  aligned and stored blocks, a main tree of 496 symbols (30 offset
  slots for a window of 32 KiB), a length tree, the pretree for the
  lengths, the three repeated offsets, and the E8 translation undone at
  the end. A stored block starts at the next 16-bit word.

## Read path

`ntfs_data_open` sets `ntfs_store`:

- `NTFS_STORE_PLAIN` – as in M26.
- `NTFS_STORE_LZNT1` – a non-resident `$DATA` with flag `0x0001`; the
  unit is `cluster << cu` bytes (`cu` from offset `0x22`, at most
  64 KiB). `ntfs_lznt1_unit` counts the clusters present at the unit's
  start: all of them mean stored, none mean zeros, a part means LZNT1
  from those clusters. The part past the initialized size reads as
  zeros.
- `NTFS_STORE_WOF` – reparse tag `0x80000017` with WOF version 1,
  provider 2 and file provider version 1; algorithm 0, 1, 2, 3 are
  XPRESS 4K, LZX 32K, XPRESS 8K, XPRESS 16K. `ntfs_data` then maps the
  stream `WofCompressedData`; `ntfs_data_size` is the size of the
  unnamed stream. `ntfs_wof_chunk` reads the two table entries around
  the chunk, takes a chunk as long as its data as stored, and unpacks the
  others.

`ntfs_read` copies from `ntfs_unit`, which holds the unit or chunk
numbered `ntfs_unit_no`; a failed unpack clears the number. Attribute
names are compared as ASCII strings (`ntfs_attr_named`, the attribute
list too), so `$I30` and `WofCompressedData` take the same path.

## Tests

- `kernel/tests/ntfs_lz_test.tmxl`: text, noise and mixed data packed by
  Windows' `RtlCompressBuffer` as LZNT1 and XPRESS, and two WIM
  resources by wimlib in LZX (machine code of the project's own over
  five chunks with E8 calls, the start of `tamxos.efi` that
  `make-ntfs-fixture.sh lzx` takes, and text), all byte for byte; broken data and a short target
  refused.
- `kernel/tests/ntfs_test.tmxl` on the fixture of
  `docker/dualboot/make-ntfs-fixture.sh`: a compressed file of units
  that compress and units stored whole, and CompactOS files in XPRESS
  4K, LZX 32K and XPRESS 16K, which `wof_file` builds from a wimlib
  resource (`attr` writes the named stream, `setfattr` the reparse
  point), read in pieces against `ntfs-*.raw`.
- `scripts/ntfs-test.ps1` (`tamxos-next`): a 6 MB compressed file and
  two CompactOS files copied from the NTFS disk onto TamFS and back with
  the checksums of their originals.
