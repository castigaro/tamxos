# The live stick

TamXOs runs on a real PC straight from a USB stick, and the PC's own
disks are not changed. Pulling the stick and restarting brings the PC
back to its own system.

There are two kinds of stick (M52b):

- A **live stick**, the default, keeps the session – users, settings and
  files – in RAM only. Nothing of it is written to the stick, so after a
  restart or on another PC it starts fresh.
- A **persistent stick** keeps the session on its own TamFS partition,
  from start to start.

Neither asks for a password at its first start.

## What the PC needs

- UEFI firmware with **Secure Boot off** (the TamXOs loader is not
  signed); a PC with legacy BIOS boot works too.
- A USB port that the firmware can boot from, and a screen.
- A USB or PS/2 keyboard; a mouse is optional.
- A network card from the list in [shell.md](shell.md#network-cards)
  for SSH and the desktop in the browser.
- For a live stick, RAM for what the session writes; a few hundred MiB
  are plenty for trying it.

The [installation reference](install.md#will-it-run-on-my-pc) lists the
supported hardware and what of it has run on a real PC, and the
[introduction](../intro/README.md) walks from building the stick to
installing TamXOs.

## Making the stick

The stick is overwritten completely; save what is on it first. Any
stick of 1 GB or more works.

1. Build the image on the developer machine, from the repository root:

   ```
   seed\target\release\tamxlc.exe stick tamxos.toml
   ```

   This writes `build\tamxos-stick.img`, a live stick (`wrote
   build\tamxos-stick.img (live stick of 1024 MiB: …)`). With
   `--persistent` it writes a persistent stick instead (`persistent
   stick of 1024 MiB`). `--size <MiB>` makes it larger, at least 43;
   `--active` marks its MBR entry active for a BIOS that boots only such
   a disk, and strict UEFI firmware then no longer lists the stick. The
   image holds no keys, users, passwords or certificates.

2. Write it in an administrator PowerShell:

   ```
   pwsh -File scripts\write-stick.ps1
   ```

   The script lists the USB disks (`-List` only lists them), asks for
   the number of the stick and writes only after that number is typed
   a second time. It refuses disks that are not USB disks, the disk
   Windows runs from, and disks over 256 GiB. At the end it moves the
   backup partition table to the stick's last sectors; without that,
   UEFI firmware offers the stick only as a legacy device, and the
   legacy boot does not start TamXOs on every PC.

3. To carry guest sets along (0.70.0), give the script a folder with
   them: `pwsh -File scripts\write-stick.ps1 -GuestsFrom <folder>`. It
   makes an exFAT partition `TAMXGUEST` in the stick's free room and
   copies the folder onto it; [guests.md](guests.md#guest-sets-on-the-stick)
   tells what the folder holds.

## Booting from the stick

1. Plug the stick in and switch the PC on.
2. Open the firmware's boot menu (often F12, F11, F8 or Esc right after
   power-on) and choose the USB stick, usually listed with its brand and
   "UEFI".
3. The boot log runs over the screen until the desktop appears.

If the menu only lists the stick without "UEFI", set the firmware's
boot mode to UEFI or Auto ("Legacy only" hides the UEFI entry). On the
legacy path a `J` in the top left corner shows that the BIOS started
the stick; a blinking cursor without it means it did not. After the `J`
stage 2 writes its steps below it (`stage2: start` to `stage2: video
mode`); the last line shown tells where a hanging boot stopped.

The boot log names the kind of stick: `kernel: live stick, the session
lives in RAM, up to <N> MiB` or `kernel: persistent stick`. A live stick
formats its TamFS in RAM at every start; a persistent one formats its
TamFS partition at its first start. Each makes its own SSH host key and
TLS certificate, a live stick at every start.

## The first start

The start screen shows no dialog: as soon as the desktop is up, the
session opens by itself as the admin `tam`, without a password, and the
boot log says `console: session without a password on the stick`. After
`logout` it opens again by itself. The keyboard layout is German (`de`);
`keymap us` in a shell switches to US ([shell.md](shell.md#keymap-usde)).
The power button and Ctrl+Alt+Delete shut the machine down
([desktop.md](desktop.md#dialogs-and-the-power-button)).

No stick asks for a password or offers to encrypt itself. While the
stick's admin has no password, every way of remote access – SSH, the
desktop in the browser, the viewer – stays closed on a real PC. Every
start goes this way while the admin has no password: on a live stick
always, on a persistent one until `stick user` gives the admin a
password. A persistent stick whose admin has a password shows the
normal login instead.

## Installing with the installer

The stick's desktop has a seventh icon, Install (0.69.0). It starts a
program that leads through the install page by page, with the mouse or
the keyboard (Enter goes on, Esc back, Tab and Space on the user's
page):

1. **Language and keyboard**: German or English, QWERTZ or QWERTY.
2. **This PC**: UEFI or BIOS, the cores and the memory, whether
   virtualization is ready for guests, and the BIOS setting to turn on
   when it is off ("Intel Virtualization Technology", and "VT-d" for a
   graphics card in a guest). TamXOs installs either way; guests run
   once the setting is on, without a new install.
3. **The disk**: every disk but the stick, with its size, its model and
   what is on it.
4. **The way**: the whole disk, whose contents are erased, or beside
   Windows or Linux on a UEFI PC. Beside takes a free gap when there is
   one, else the largest Windows or Linux partition is made smaller;
   the installer measures how far and offers the room for TamXOs in
   steps of 4 GiB. It names what stands in the way: BitLocker, Windows'
   fast startup or hibernation, a hibernated Linux, a BIOS PC (then the
   install next to another system works by hand, see
   [dualboot.md](dualboot.md)).
5. **Your user**: name, password twice, encryption, SSH.
6. **Summary**: what is erased or made smaller; the box must be ticked.

Then the installer works and ends with a button that restarts the PC;
pull the stick first. Beside another system the next start takes
TamXOs once, later starts the other system as before, and the
firmware's boot menu offers both. The installer runs the same commands
as below; [install.md](install.md) shows them.

## The stick command

`stick` shows the kind of stick and, on a live one, how much RAM the
session takes:

```
tamxos:/# stick
stick: live, the session lives in RAM: 12 MiB of up to 983 MiB
```

or `stick: persistent, the session lives on the stick`. The admin
changes the kind with:

| Command | Does |
| --- | --- |
| `stick persist` | live stick only: asks for a user name and a password (twice), gives them to the admin, copies the session from RAM onto the stick and goes on there |
| `stick user` | persistent stick only: the same naming, without copying |
| `stick live erase` | persistent stick only: the next start is live and wipes the stick's TamFS partition |

After `stick persist` or `stick user` the console wants the login with
that name and password, and the ways of remote access can be opened
with `access` ([login.md](login.md)), at the address that `net` shows.
On a persistent stick with a password, `encrypt` encrypts its TamFS
partition as on a disk ([disk.md](disk.md#encrypt)). `stick live erase`
loses every file and user on the stick; `stick live` alone only
explains that. [shell.md](shell.md#stick-persistuserlive-erase--admins)
has every answer.

## What is kept on a live stick

- The boot log: `BOOTLOG.TXT` on the stick's EFI partition, as below.
- The undo log of `shrink`, written raw into the stick's unused TamFS
  partition, so that a crash during a shrink can still be undone at the
  next start. Only one shrink can be unfinished at a time on a live
  stick.
- Nothing else. The RAM disk takes memory only for what is written; a
  write fails when it would eat into the admins' memory reserve.

An install from the stick takes the session's keyboard layout, time
zone, host name and screen mode along, but none of its users or files
([install.md](install.md#4-install)).

The container instances on the home server are no sticks: they start
from their disk with `tam` and the keys of the `.env`, as before.

## The boot log

`BOOTLOG.TXT` in the root of the stick's EFI partition holds the log of
the last boot, saved after the boot and again when new lines arrive. In
TamXOs it is `/boot/BOOTLOG.TXT` (`cat /boot/BOOTLOG.TXT`); on another
PC the stick shows up as a small FAT32 drive with that file. When a
boot goes wrong, this file or a photo of the screen tells where.

When a PC does not find the stick it booted from (its USB controller
unseen, for example), the boot log says `kernel: no root disk`. The
console then opens a session without a password, which keeps nothing,
and `bootlog` in its shell prints the whole log, with `disks`, `usb`
and `pci` beside it (since 0.33.1).

## What the stick does not do

- It does not write to the PC's own disks on its own; `disks` lists
  them as `gpt`, `mbr` or `unknown`. Only `install-disk <dev> erase`,
  typed by an admin, overwrites one of them – never use it on a disk
  whose system you want to keep.
- Its mode never reaches an installed system: an installed system has
  no stick mode, and `stick` there answers `stick: not running from a
  stick of M52b or later`.
- A second stick plugged in after the boot is not added as a disk.
- Sticks with 4096-byte blocks and UAS-only devices are not used.
