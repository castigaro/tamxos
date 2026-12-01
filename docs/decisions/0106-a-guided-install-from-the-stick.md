# ADR 0106 – A guided install from the stick

Status: accepted (0.69.0)

## Context

Installing TamXOs from the live stick takes shell commands that one
learns from the guides: `install-disk nvme0 erase` for a whole disk, or
`ntfs info`, `shrink … <part>` and `install-part … <part>` beside
Windows or Linux, each confirmed by repeating a name, and
`install-user` for the owner. That suits the developer, not someone
who got a stick and wants TamXOs on the PC in front of them. The user
asked for an icon on the stick's desktop that leads through the install
without the docs, checks whether guests will run and says which BIOS
setting is missing. Guest sets on a second partition of the stick were
to be taken over after the install (M76b), so an install from the stick
must leave such a partition alone; today `install-disk` copies every
partition of the stick raw.

## Decision

- **A program over the existing commands.** `programs/install/` is a
  window of `lib/ui` with a page per question: language and keyboard,
  this PC, the disk, the whole disk or beside the other system, the
  room for TamXOs, the owner, a summary with a box to tick, then the
  progress. It runs the same shell commands the guides name in a
  hidden shell pane and reads their answers; the kernel gains no install
  service of its own, so the shell and the installer cannot drift.
- **The pane gives its text back.** A program's shell pane (ADR 0051)
  keeps its output as text as well (16 KiB by position) and the service
  `shell` answers `SHELL_OP_READ` with the bytes since the last read.
- **One command for the facts.** `machine` prints the firmware, the
  cores, the memory, whether VT-x is ready, off in the firmware or
  missing, and the IOMMU units ready, one per line, for the installer's
  check page.
- **Beside only on UEFI PCs.** The first round offers the whole disk
  and, on a UEFI PC with a GPT disk and one EFI partition, the place
  beside Windows or Linux (a free gap, else the largest NTFS or ext
  partition shrunk); a BIOS PC beside Linux and a hand-picked partition
  point to the guide. BitLocker, a hibernated Linux and Windows' fast
  startup are named in plain words; `shrink` now refuses BitLocker
  itself.
- **Install anyway without VT-x.** The hypervisor is part of the
  kernel, so nothing is installed for it; with VT-x or VT-d off in the
  firmware the check page says which setting to turn on, and guests
  run once it is on, without a new install.
- **The stick's own partitions only.** From a stick `install-disk`
  copies the BIOS boot partition, the TamFS and the ESP and leaves
  every other partition out (`setup_counts`), so the target's TamFS
  still fills the disk and a partition of guest sets stays on the stick.
- **German and English.** The installer asks for the language first;
  its words come from one table. The font shows Latin-1, so the texts
  use plain dashes and quotes.

## Consequences

- A stick's desktop shows a seventh icon, Install, before the user's
  shortcuts; a running system shows the six as before.
- The installer follows the shell's English answers; a change of their
  wording changes `programs/install/probe.tmxl` and `apps_test` 15.
- The install's progress is the shell's: the percentage of
  `install-disk`, the last line of a shrink.
- Left out: a BIOS PC beside Linux, a hand-picked partition, setting
  TamXOs first in the firmware's boot order (the installer sets
  `bootnext` once), and the guest sets, which M76b takes over.
