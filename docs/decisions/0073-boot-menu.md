# ADR 0073 – A boot menu in the UEFI loader

Status: accepted (0.34.0)

## Context

TamXOs was installed next to Windows on a mini PC (a Lenovo of the
Intel 7 series). `install-part` put the loader at
`\EFI\TamXOs\TAMXOS.EFI` on Windows' ESP and added the firmware entry
"TamXOs", but the PC never started it: its firmware lists and starts
only entries named "Windows Boot Manager" (and "Red Hat Enterprise
Linux"), a known fault of Lenovo firmware of that time. A menu entry in
Windows' boot manager pointing at the loader failed with `0xc000007b`:
Windows' boot manager starts only Windows' own boot applications, no
other EFI program, and GRUB fails the same way. TamXOs had no way to
start on that PC except from the stick.

## Decision

- **The loader carries the menu.** `boot/uefi.asm` looks on its own ESP
  for the loaders of Windows (`\EFI\Microsoft\Boot\bootmgfw.efi`),
  Debian, Ubuntu and Fedora (`\EFI\<name>\grubx64.efi`) through the
  firmware's file system protocol. With none of them it starts TamXOs
  at once, as before; with one it shows a text menu on the firmware's
  console with TamXOs first, counts down 3 s and starts TamXOs, or the
  entry chosen with the arrows, a digit or Enter.
- **Other systems start through the firmware.** The chosen loader gets
  the ESP's device path with a file node, then `LoadImage` and
  `StartImage`; when it fails or returns, the menu waits again without
  a countdown. The firmware's loader accepts any EFI program, so
  Windows' boot manager and GRUB start unchanged.
- **Firmware with that fault gets a name it accepts.** On the mini PC,
  `bcdedit /set {<entry>} description "Red Hat Enterprise Linux"` in
  Windows made the firmware start TamXOs's entry (still not listed in
  its F12 menu); the guide gives it first.
- **Firmware that starts only Windows' entry starts TamXOs through it.**
  `bcdedit /set {bootmgr} path \EFI\TamXOs\TAMXOS.EFI` makes the entry
  "Windows Boot Manager" start TamXOs's loader, whose menu starts
  `bootmgfw.efi` for Windows; no Windows file changes. The guide
  describes it and its undo.
- **The menu stays in the loader.** No configuration file, no choice
  kept between starts: the list comes from what is on the ESP, and the
  default is TamXOs. The loader grows from one page to two (5676
  bytes); the kernel follows at the next 4 KiB as before.

## Consequences

- A PC with TamXOs alone on its ESP (the container, a stick, an
  installed disk of its own) shows no menu and starts as fast as
  before; a shared ESP adds the 3 s.
- GRUB's entry that chainloads TamXOs shows the menu once more, which
  then counts down to TamXOs.
- Large Windows updates can set `{bootmgr}`'s path back; the PC then
  starts Windows directly until the `bcdedit` line is run again. With
  BitLocker on, the changed path asks for the recovery key once unless
  BitLocker is suspended first.
- The seed's host test runs the menu against fake firmware tables
  (files on the ESP, keys, the device path handed to `LoadImage`), and
  `dualboot-test -Uefi` presses a key in the real menu under OVMF to
  start Debian's GRUB.
