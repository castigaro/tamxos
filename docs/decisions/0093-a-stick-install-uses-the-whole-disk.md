# ADR 0093 – A stick install uses the whole disk

Status: accepted (0.53.0)

## Context

`install-disk <disk> erase` from a live stick (M52b, ADR 0068) copied
the stick's partition table as it was: the installed system got a
TamFS partition of the stick's size, with the ESP right behind it and
the rest of the disk unused. On the big Lenovo that would have meant a
TamFS of one gigabyte on a 240 GB disk; the user wants TamXOs to own
that disk, and the guests' images (the gpu set with its models and the
course videos) need the room.

## Decision

- **A fresh install lays the target out for its whole size.** When the
  copy comes from a stick (`setup_fresh`), the TamFS partition keeps
  its start and ends 1 MiB aligned right below the ESP, which moves to
  the disk's end in front of the backup GPT (`setup_grown_esp`,
  `setup_esp_shift`, `setup_fs_new_hi` in `kernel/setup.tmxl`); the
  ESP's sectors are copied to their new place, the first and the last
  4 KiB block of the new TamFS area are zeroed so that the first start
  formats it, and the setup block goes where it went before. The copy
  of a running system stays as it was, since its TamFS is copied raw
  and carries its size inside.
- **The TamFS may only grow.** A target of the stick's size, a source
  whose TamFS does not end at its ESP or one with a partition of
  another kind keep the stick's layout; a smaller target is refused as
  before.
- **The shell says what it made:** `install-disk: the new TamFS
  partition has <N> MiB` before the line that the disk holds TamXOs.

## Consequences

- An install from any stick fills the disk; the stick's own size no
  longer matters beyond holding the loader, the kernel and the ESP.
- The new area is zeroed only at its ends: old data in the middle of an
  erased disk stays until the file system reuses those blocks, as it did
  for the stick-sized area before.
- An install that chose encryption encrypts the whole disk at its first
  start, which takes longer on a large disk.
- `kernel/tests/setup_test.tmxl` checks the layout on a RAM disk several
  times the stick's size; `stick-test` installs onto the 256 MiB test
  disk and gets about 215 MiB of TamFS instead of the stick's 160.
