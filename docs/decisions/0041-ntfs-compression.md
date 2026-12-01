# ADR 0041 – Reading compressed NTFS files and CompactOS

Status: accepted (M26f); amends ADR 0039, which refused these files

## Context

Windows 10 and 11 pack many of their own files with CompactOS (the
Windows Overlay Filter, WOF): the data sits in a named stream
`WofCompressedData` in XPRESS or LZX, behind a reparse point. NTFS
compression (LZNT1) is still in use for folders that users compress. A
rescue system that refuses these files cannot copy them off a broken
Windows, and the coming NTFS write support (round 4) must not mistake
them for plain files.

## Decision

- **Decoders apart from NTFS.** `kernel/ntfs_lz.tmxl` holds LZNT1,
  XPRESS with Huffman codes (the MS-XCA variant), and LZX as WIM and WOF
  use it: one chunk at a time, the window as large as the chunk, the E8
  translation always on with a size of 12000000. Each takes the packed
  bytes and the expected length and refuses data that does not add up,
  so a damaged disk answers `damaged` rather than wrong bytes.
- **One read path for packed data.** `ntfs_data_open` tells plain data,
  LZNT1 compression units (flag `0x0001`, the unit size at attribute
  offset `0x22`) and WOF files (reparse tag `0x80000017`, provider 2)
  apart. Packed files are read through a cache of the last unit or chunk
  unpacked (up to 64 KiB), so reads in pieces unpack each unit once.
- **The WOF layout is the WIM resource.** The chunk table holds the end
  of every chunk but the last (4 bytes each, 8 for files above 4 GiB),
  counted from the end of the table; a chunk as long as its data is
  stored. The file's size is that of the unnamed stream, which stays
  sparse. Only provider 2 (a file packed in place) is read; WIM-backed
  files (provider 1) and other reparse points stay refused.
- **Test data from the reference tools.** Windows' `RtlCompressBuffer`
  made the LZNT1 and XPRESS vectors, wimlib the LZX resources and the
  WOF streams of the fixture, and ntfs-3g the compressed files.

## Consequences

- System files of a CompactOS Windows and compressed folders read like
  any other file under `/mnt`.
- Files that Windows itself packed are validated in the session of
  round 4, which builds an NTFS volume with Windows' own tools.
- Encrypted files (EFS) stay refused; they need the user's key.
