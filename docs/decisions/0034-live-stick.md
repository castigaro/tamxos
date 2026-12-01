# ADR 0034 – The live stick

Status: accepted (M23)

## Context

The first real PC to run TamXOs still holds a Linux system, and
TamXOs should never put that at risk. The PC boots through UEFI, has
no serial port and possibly no PS/2 port, and nobody has written a
`.env` for it.

## Decision

- **Everything on the stick.** TamXOs boots from a USB stick and keeps
  its loader, kernel, TamFS and boot log there. The PC's own disks are
  only read; TamXOs never writes to a disk that does not hold TamXOs.
  Installing next to Linux or Windows is the next round (M24).
- **USB mass storage** through the Bulk-Only Transport and SCSI, on
  the xHCI driver of M22 (`kernel/usb/msc.tmxl`); the stick becomes the
  disk `ub0` and, as the disk the firmware booted from (ADR 0031), the
  root.
- **The image comes from the seed.** `tamxlc stick` writes the GPT
  layout TamXOs sets up itself, with the loader on the ESP and a blank
  TamFS area that TamXOs formats at the first boot. It carries no keys,
  users or certificates; each stick makes its own at its first boot.
- **The boot log** is mirrored onto the screen until the desktop takes
  over, and written to `BOOTLOG.TXT` on the stick's ESP, which any PC
  can read.
- **First start at the console.** Without a `.env` tam has no
  password, so the local console offers to set one before the first
  login.
- **Writing the stick** from Windows with `scripts/write-stick.ps1`,
  which writes only to a USB disk and only after its number is typed
  again.

## Consequences

- A PC can try TamXOs by booting the stick from its firmware's boot
  menu, with Secure Boot off, and go back to its own system by pulling
  the stick.
- The image is a fixed 1 GiB by default; a larger stick keeps the rest
  unused. `write-stick.ps1` moves the backup GPT to the stick's end,
  since real UEFI firmware rejects a GPT whose backup is not there.
- A stick plugged in after the boot is seen by USB but not added as a
  disk; sticks with 4096-byte blocks and UAS-only devices are not
  used.
