# Roadmap 3 – loose ends and the open options

[roadmap2.md](roadmap2.md) ends with version 0.14.0: a desktop with
windows, programs as processes on every core of the machine, a file
manager and an editor. It left a list of options that no milestone
took up, among them three carried over from the first roadmap, and the
last rounds left a few loose ends behind.

This roadmap finishes those before anything new: first the loose ends,
then the screen and the font, then the language, the disk, the
programs and the host tool. The rules stay: every milestone ends with
a state that boots on `tamxos-next`, passes its tests, is described in
the docs in both languages, and reaches `tamxos` and the Lenovo after
the merge.

## The list, sorted

1. **Loose ends of M36 and M37** – a core that faults in its own code
   stays dead until the next boot; the fuzz tests of the web server and
   SSH are larger than a process region and stay on the first core;
   the headless Edge step of `tls-test` fails on the developer machine;
   *added*: `/etc/timezone` holds a fixed offset only, so the clock
   misses the change to and from daylight saving time.
2. **The screen from the firmware** – every PC gets 1024×768 today;
   the resolution should come from the UEFI GOP modes or the BIOS's VBE
   modes.
3. *Added*: **Remote access by choice** – the web desktop, the viewer and
   SSH listen on every machine; a fresh installation should open none of
   them until its user chooses, SSH recommended, and each should be
   switched from the shell and kept across reboots.
4. **Umlauts** – a font with the Latin-1 characters, so that ä, ö, ü
   and ß show in the shell, the windows and the editor and can be
   typed on the German layout.
5. **Bounds checks in the language** – today an index is checked only
   against the program's region, not against its array.
6. **Unlocking the disk over SSH** – a locked disk waits for the
   passphrase from the `.env` or the machine's own keyboard.
7. **More programs** – a viewer for images and text, a calculator, a
   clock.
8. **FUSE on the host tool** – `tamfs` reads a TamXOs disk on Windows
   and Linux, but cannot mount it.

## M38 – Loose ends, version 0.15.0 (reached in the container)

- **A core comes back**: a core that faulted in its own code is
  started again with INIT and SIPI on the first core's next round, its
  mailbox cleared; the boot log and `top` say how often. A core that
  faults three times stays off.
- **Kernel tests on a core, all of them**: `start -t` loads a test that
  is larger than a process region into the run buffer, which `test`
  uses, one such test at a time; the fuzz tests of the web server and
  SSH then run on a core like the network's.
- **`tls-test` in Edge**: find why headless Edge no longer loads the
  page over HTTPS from the developer machine and fix the script or the
  server, whichever is wrong.

- **Time zones with daylight saving time**: `timezone Europe/Berlin`
  names a zone; the kernel knows the rules of the zones it lists in
  `timezone -l` (the European Union's last Sundays of March and
  October at 01:00 UTC, the United States', and the fixed ones) and
  switches on its own; `date` and the status bar show the zone's
  abbreviation (`CET`, `CEST`). A fixed offset like `+01:00` keeps
  working. The Lenovo and both instances get `Europe/Berlin`.

Test: a host test of the switch at both edges of a few years;
`scripts/smp-test.ps1` with a kernel fault forced on a core
through a test hook and the core back afterwards; `dev-test` with all
three fuzz tests on cores; `tls-test` green.

Reached in the container (ADR 0053, `docs/kernel/m38-design.md`): a
core that faults in its own code is started again on its old stack,
twice at most; `cores` lists the cores and `cores fault <n>` forces a
fault for the test. `start -t` puts a test that does not fit a region
into the run buffer, so all three fuzz tests run on a core. `tls-test`
reads the page in Edge through the DevTools protocol, since Edge 156 no
longer prints `--dump-dom`. `timezone Europe/Berlin` and 32 other zones
switch to and from daylight saving time on their own; the Lenovo and
both instances use `Europe/Berlin`.

## M39 – The screen from the firmware, version 0.16.0 (reached in the container)

- **UEFI**: the loader lists the GOP modes and picks the largest one up
  to 1920×1080 with 32-bit pixels, else the current one.
- **BIOS**: stage 2 lists the VBE modes and picks the same way, else
  1024×768.
- **The desktop follows**: the start screen, the status bar, windows,
  dialogs and the console take their size from the BootInfo; the
  browser and the native viewer get the size in their first message.
  `screen` in the shell names the mode and the modes on offer.

Test: the platform and UEFI tests with a larger QEMU display; the
Lenovo's own screen in its native resolution.

Reached in the container (ADR 0054, `docs/kernel/m39-design.md`): both
loaders list every mode with 32-bit pixels from 640×480 to 1920×1200 in
the BootInfo and set the largest (QEMU: 1920×1200 under OVMF and
SeaBIOS); the kernel and both viewers already followed any size up to
that. *Added*: at that size the 8×8 text is small, so `screen <W>x<H>`
(admins) chooses the mode of the next boot, kept in `/etc/screen` and
patched into stage 2 and the loader on the ESP, also by every later
`install`; `screen auto` goes back to the largest.

## M40 – Remote access by choice, version 0.17.0 (reached in the container)

- **`/etc/access`** names the ways that listen: `ssh`, `web` (HTTP and
  HTTPS), `viewer` (5900) and `echo` (7, for tests); `access` in the
  shell shows them and `access <way> on|off` switches one at once
  (admins); connections already open stay.
- **A fresh machine opens none**: a system without the file opens SSH
  alone when it was set up from a `.env` (the container) or its `tam`
  already has a password (installed before M40), and nothing otherwise,
  writing `none` at once; the console's first start asks after tam's
  password, recommending SSH.
- **The container for development** keeps SSH open; tests open the web
  desktop, the viewer or the echo with `scripts/access.ps1` and close
  them again. The container `tamxos` is gone; `tamxos-next` is the
  development machine, and every finished round goes to the Lenovo.

Reached in the container (ADR 0055, `docs/kernel/m40-design.md`): the
listeners follow `access_apply`, the console's first start has the step
`remote access s w v`, and an SSH session closing SSH must add `force`.

## M41 – Umlauts, version 0.18.0 (reached in the container)

- **The font** gets the Latin-1 characters 160 to 255, drawn in the
  same 8×8 cells; the kernel's terminal, windows and the toolkit draw
  UTF-8 as those glyphs.
- **Typing**: the German layout sends ä, ö, ü, Ä, Ö, Ü and ß as UTF-8,
  the console and both viewers too; the shell's line editor and the
  editor move over a character, not a byte.
- **Files**: names and contents keep their UTF-8; `ls` and the file
  manager show it.
- *Added*: **larger text on large screens** – from a width of 1600
  pixels the kernel draws each glyph twice as large (16×16 cells, the
  terminal rows 20 pixels), so the native resolution stays readable;
  `screen` names the scale.

Test: a host test of the font and the line editor; the console test
types an umlaut through QMP; the editor saves one.

Reached in the container (ADR 0056, `docs/kernel/m41-design.md`): text
stays UTF-8 and a cell holds the Latin-1 byte of a character, `?` for
anything beyond; `cat` passes UTF-8 too; the euro sign, which Latin-1
lacks, stays unsent. From 1600 pixels on every pixel is drawn as 2×2,
so the desktop and the viewers see half the size.

## M42 – Bounds checks in the language, version 0.19.0 (reached in the container)

- **The checker proves what it can**: a constant index, a `for` loop
  over the array's own range and a value of an index type below the
  length need no check.
- **Everything else is checked**: an index outside the array ends a
  program with `fault: index <i> out of range <n>` and its line; in the
  kernel it halts with the same line on the serial port.
- **Both compilers** and the language manual; a course lesson, since
  this is a language feature, with its videos.

Test: seed and host tests for the proofs and the checks; the course's
examples keep their results; the kernel's size and speed before and
after.

Reached in the container (ADR 0057, `docs/kernel/m42-design.md`): about
2300 checks and 380 proven indexes in the kernel, which grew by 4.5 %
and builds itself as fast as before; the line names the file's base
name, and `&a[i]` may point just past the end. Lesson 18 of the course
and episode 19 of its videos.

## M43 – Unlocking the disk over SSH, version 0.20.0 (reached in the container)

- A locked disk starts the network and SSH without a file system; tam's
  key from the `.env` may log in to a shell that knows only `unlock`,
  which reads the passphrase without echo, and `poweroff`.
- After the unlock the boot goes on as from the local prompt.

Test: `crypt-test` without the passphrase in the deployed `.env`,
unlocked over SSH.

Reached in the container (ADR 0058, `docs/kernel/m43-design.md`):
`scripts/unlock-test.ps1` boots the encrypted disk of `tamxos-next` once
without the passphrase and unlocks it over SSH. The boot does not wait
but goes on locked, and `unlock` in any shell finishes it from the main
loop. Unlocking a PC without a `.env` over SSH, which needs its own keys
outside the encrypted disk, was dropped as not needed: the Lenovo's disk
is plain.

## M44 – More programs, version 0.21.0 (reached)

- **A viewer** for text files and images (BMP and PPM), opened from the
  file manager.
- **A calculator** with the keys and the mouse.
- **A clock** with the date, the time zone of `/etc/timezone` and a
  stopwatch.
- Each one a program under `programs/`, embedded like the file manager
  and reachable from the desktop.

Test: a QMP script per program in the manner of `files-test`.

Reached (ADR 0059, `docs/kernel/m44-design.md`): `View` reads up to
2.5 MiB and shows BMP (1 to 32 bits, no compression), PPM and PGM fitted
to the window with zoom from 1/16 to 8, everything else as text or hex;
the file manager's F3, Enter and double click start it. `Calc` counts in
millionths without floats, twelve digits before the point, left to
right. `Clock` shows the time, the date, the zone with its offset and a
stopwatch with laps. All three are embedded and have desktop icons; one
script, `scripts/apps-test.ps1`, drives them through QMP and reads their
logs.

## M45 – FUSE on the host tool (reached)

- `tamfs mount <disk> <dir>` on Linux speaks the kernel's FUSE protocol
  on `/dev/fuse` itself, std only like the rest of the tool, read-only
  first; an encrypted disk asks for its passphrase.
- Windows keeps `tamfs ls`, `cat` and `get`.

Test: `scripts/tamfs-test.ps1` mounts the copy of the `tamxos-next`
disk on the home server and compares files.

Reached (ADR 0060, `docs/kernel/m45-design.md`): `tamfs <disk> mount
[--allow-other] <dir>` answers the FUSE requests of a read-only file
system itself; root mounts through `mount(2)`, any other user through
`fusermount3`, which hands over the descriptor of `/dev/fuse`. An
encrypted disk without a passphrase file asks on the terminal, on
Windows too. The test builds the Linux tool on Windows (target
`x86_64-unknown-linux-musl`, `rust-lld`) and mounts the encrypted copy
in the helper container as root and as a plain user, with every
checksum, a refused write and the end after unmounting. With M45
roadmap 3 is complete.

## After roadmap 3: M46 – Polish before the limits, version 0.22.0 (reached)

What the user found on the Lenovo before the memory limits of programs
go (ADR 0061, `docs/kernel/m46-design.md`): Files and Edit can be
maximized (`sys_resizable`, `EV_RESIZE`, `sys_resize`); Files no longer
redraws for a plain move of the pointer; Tab at the login moves between
name and password, the mouse clicks the fields and a `log in` button,
and the layout stays the stored one; the empty desktop answers Tab,
the arrows, Enter, Space and Esc; a USB keyboard, mouse, tablet or hub
rests after errors and is tried again instead of stopping; `hostname`
names the machine in the prompt, the status bar and DHCP; `edit` and
`view` open the programs from a shell.

[roadmap4.md](roadmap4.md) takes up those limits: memory, processors,
threads, the scheduler, the kernel on all cores and swap.

## How the rounds run

As in roadmap 2: one milestone is one round and one pull request, with
the ADR and the design page first, the host test and the script on
`tamxos-next`, the whole suite before the PR, the docs in both
languages, then the merge, `tamxos` and the Lenovo. The user's part:
try each round on the Lenovo's own screen, and change the order of
this list whenever another item matters more.
