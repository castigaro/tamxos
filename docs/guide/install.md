# From the sources to a PC

This page is the reference for putting TamXOs on a real PC: what the PC
needs, how the image is downloaded or built and written to a USB stick,
how to try it,
how to install it on a whole disk or next to another system, how to
update and remove it, and what to do when something goes wrong. The
[introduction](../intro/README.md) walks the same way step by step; the
pages linked below hold every detail of a command.

## Will it run on my PC?

TamXOs brings its own drivers, and there are few of them. Check the
tables first; the live stick then tells for sure without changing
anything on the PC ([stick.md](stick.md)).

### Firmware

| Firmware | Works | Notes |
| --- | --- | --- |
| UEFI | yes | Secure Boot must be off: the TamXOs loader is not signed |
| legacy BIOS (or UEFI with CSM) | yes | a BIOS that boots only an active MBR entry needs a stick built with `--active` |

### Hardware

| Part | Supported | Tested on real hardware |
| --- | --- | --- |
| processor | x86-64 with long mode, 4-level paging; any number of cores, TamXOs uses all of them (tested up to 64 in QEMU) | Intel Kaby Lake with 4 cores (Lenovo ThinkCentre M710t) |
| memory | 512 MiB or more, also above 4 GiB | 16 GiB |
| screen | the framebuffer the firmware sets up (VBE or GOP), up to 4096x2400, 32 bits per pixel; no graphics driver | onboard and NVIDIA cards through the firmware's framebuffer |
| disks | SATA through AHCI, NVMe, USB sticks with 512-byte blocks | a SATA SSD, USB sticks |
| network card | Intel 8254x, 82574L, 82579, I217/I218/I219 (e1000); Intel 82575/82576 to I350, I210/I211, I225/I226 (igb); Realtek RTL8111/8168, RTL8125 (rtl) | Realtek RTL8168G; the Intel cards only as QEMU's models |
| keyboard and mouse | PS/2, and USB through xHCI, also behind hubs | USB keyboards and mice |
| Bluetooth | a USB adapter of the Bluetooth class (HCI over USB), one at a time, plugged in at the start or later; searching, pairing, game controllers as on the Pi ([pi.md](pi.md#bluetooth-devices), [shell.md](shell.md#bt-onoffscanlistpair-addressconnectdisconnectforgethid-address)) | a CSR8510 A10 stick (0a12:0001) |
| sound | Intel HD Audio with every speaker, line out and headphone pin of its codec, a headphone or line-out jack that senses a plug muting the speaker; USB sound cards of the audio class ([shell.md](shell.md#snd)); the browser desktop and the viewer play it too ([login.md](login.md)) | the ThinkCentre's HD Audio (Realtek ALC662), locally and through the browser desktop; a USB sound card on the Pi 400 |
| not supported | Wi-Fi, Bluetooth built into the machine and adapters whose chips need their maker's firmware loaded (Intel, Realtek), graphics acceleration, USB 2-only controllers (EHCI), more than one network card at a time | |

Without a supported network card TamXOs runs all the same, only without
SSH and the browser desktop. The [shell guide](shell.md#network-cards)
lists the cards with their chips.

### The disk next to another system

| Situation | What TamXOs does | Tested |
| --- | --- | --- |
| MBR disk, the other system starts through the BIOS (Debian in legacy mode) | shrinks ext4, adds a TamXOs partition with its own boot area, GRUB chainloads it | on the Lenovo and in the container |
| GPT disk, the other system starts through UEFI | shrinks ext4, adds a TamFS partition, puts the loader into `\EFI\TamXOs` on the ESP, adds a firmware boot entry, GRUB chainloads the loader | in the container with OVMF only |
| the other file system is ext4 with 4096-byte blocks and `metadata_csum` (every current Debian or Ubuntu) | `shrink` can make room | yes |
| ext4 with `bigalloc`, `inline_data`, encryption, `meta_bg` and a few more ([shell.md](shell.md#ext4-info-part)) | refused, nothing written | in tests |
| btrfs, XFS, LVM, LUKS | refused; make room with the other system's own tools, then `install-part` fills the gap | – |
| Windows (NTFS) | `ntfs info` checks the volume and `shrink` makes room, as for ext4 ([dualboot.md](dualboot.md#next-to-windows)); Windows must be shut down fully, not hibernated and not with fast startup. A BitLocker volume is refused: decrypt it or shrink it in Windows' Disk Management, then `install-part` fills the gap. With BitLocker on, a change of the boot entries can make Windows ask for its recovery key at the next start; have it at hand | in the container with ntfs-3g, and against Windows' `chkdsk` on a VHD |
| an empty disk, or one whose contents you give up | `install-disk` puts TamXOs onto it | in the container, on QEMU's SATA and NVMe disks |

## The way in commands

### Without building: the ready stick image

Each release on GitHub carries `tamxos-pc-stick.zip`, a live stick of
1 GiB without keys, users or password, and `SHA256SUMS` with its
checksum (`Get-FileHash tamxos-pc-stick.zip` on Windows, `sha256sum` on
Linux). A stick of 2 GB or more takes it; everything on the stick is
lost:

- **balenaEtcher:** *Flash from file* with the ZIP, *Select target*
  with the stick, *Flash!*.
- **Rufus:** pick the image unzipped, `tamxos-<version>-pc-stick.img`;
  Rufus writes it in DD mode.
- **dd** on Linux, with the stick's device (`lsblk`):
  `sudo dd if=tamxos-<version>-pc-stick.img of=/dev/sdX bs=4M conv=fsync status=progress`.

These tools copy the image as it is, so its backup partition table lies
after 1 GiB, not at the stick's end. TamXOs moves it to the end at its
first start (1.19.0). Until then some UEFI firmware offers the stick
only as a legacy device. Start it that way once, or run `sudo sgdisk -e
/dev/sdX` on Linux. The stick's TamFS stays at about 1 GiB; an install
lays out the target disk at its full size. Then go on with step 3.

### 1. Build on the developer machine

You need git, Rust 1.98 or newer (`rustup`) and, for the scripts,
PowerShell 7. The seed compiler uses the standard library only, so
`cargo` downloads nothing.

```
git clone https://github.com/castigaro/tamxos
cd tamxos
cd seed
cargo build --release
cargo test
cd ..
seed\target\release\tamxlc.exe build tamxos.toml
seed\target\release\tamxlc.exe stick tamxos.toml
```

Run `tamxlc` from the repository root: it writes its output under
`build\` relative to the current directory.

| File | What it is |
| --- | --- |
| `build\tamxos.img` | the boot image: stage 1, stage 2 and the kernel, for `install` |
| `build\tamxos.efi` | the UEFI loader with the kernel inside |
| `build\tamxos.map`, `build\tamxos.lst` | addresses and listing, for debugging |
| `build\tamxos-stick.img` | the stick: GPT, BIOS boot partition, a blank TamFS partition, an ESP with the loader; no keys, no users, no password |

`stick` writes a live stick, whose session lives in RAM only;
`--persistent` writes one that keeps it on the stick
([stick.md](stick.md)). It also takes `--size <MiB>` (at least 43, 1024
by default) and `--active`.

### 2. Write the stick

On Windows, in an administrator PowerShell:

```
pwsh -File scripts\write-stick.ps1
```

It lists the USB disks, asks for the stick's number and writes only
after the number is typed a second time; `-List` only lists. It refuses
disks that are not USB disks, the disk Windows runs from and disks over
256 GiB, and at the end moves the backup partition table to the stick's
last sectors. The whole stick is overwritten.

On Linux, with the stick's device instead of `/dev/sdX` (check it with
`lsblk` – a wrong letter overwrites another disk):

```
sudo dd if=build/tamxos-stick.img of=/dev/sdX bs=4M conv=fsync status=progress
sudo sgdisk -e /dev/sdX
```

`sgdisk -e` moves the backup partition table to the end, as the script
does. Without it, UEFI firmware may offer the stick only as a legacy
device until TamXOs has moved the table itself at its first start.

### 3. Boot the stick and try it

Secure Boot off, the stick in, the firmware's boot menu (often F12, F11,
F8 or Esc) and the USB entry, with "UEFI" where there is a choice. The
session opens by itself as `tam` without a password, with the German
keyboard layout (`keymap us` switches to US;
[stick.md](stick.md#the-first-start)); Enter opens a shell window.
Then:

| Command | Shows |
| --- | --- |
| `disks` | the disks with kind, size, model and state |
| `parts` | partitions, file systems and free gaps of every disk |
| `net` | the network card, its link and the address from DHCP |
| `usb` | the USB controllers and devices |
| `cat /boot/BOOTLOG.TXT` | the boot log of this start |
| `stick` | the kind of stick, and the RAM a live session takes |

Without a password every way of remote access stays closed. To log in
from another computer, give the stick's admin a name and a password with
`stick persist`, which also makes the stick persistent, then open a way
with `access ssh on`: `ssh <user>@<address>`, and the desktop at
`http://<address>/` or `https://<address>/` after `access web on`
([login.md](login.md)). Nothing on the PC's own disks changes while
TamXOs runs from the stick.

### 4. Install

The icon Install on the stick's desktop does this step for you, page by
page and without the commands below (0.69.0,
[stick.md](stick.md#installing-with-the-installer)); the commands stay
for a BIOS PC next to Linux and for those who want each step by hand.

An install from the stick has an owner: the admin of the installed
system, with a name and a password of its own; `tam` is no longer given.
Once the install would write, it asks:

```
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]: s
```

The name has 1 to 16 bytes of `a`–`z`, `0`–`9`, `_` and `-` and starts
with a letter. The access answer takes any of `s` (SSH), `w` (web
desktop) and `v` (viewer), or `none`; Enter keeps SSH. `install-user`
names the owner beforehand, with a PBKDF2 hash string instead of the
password for a one-shot `ssh` or a script
([shell.md](shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)).

The install writes a setup block into the new TamFS area: the name, the
password's hash (never the password), the choices, and the session's
`/etc/keymap`, `/etc/timezone`, `/etc/hostname` and `/etc/screen`. The
installed system's first start reads and wipes it, formats its TamFS,
creates `/etc/users` with that name as the admin (number 1), writes
those files and `/etc/access`, makes its own SSH host key and TLS
certificate, and asks nothing – except, when encryption was chosen, the
new disk passphrase twice, on the PC's screen. Its boot log says
`kernel: setup block of the install found` and `users: created
/etc/users with <name> from the install`. None of the stick's users and
files, and not its mode, reach the installed system.

**On a whole disk.** `install-disk <disk> erase` copies the boot area
and the ESP from the stick onto the disk and gives it a blank TamFS
that fills the disk (0.53.0): the TamFS partition reaches from the boot
area to the ESP, which goes to the disk's end, and the copy says
`install-disk: the new TamFS partition has <N> MiB`; the disk then
starts on its own through the BIOS and UEFI. It destroys everything on
that disk ([disk.md](disk.md#install-disk-dev-erase)).

**Next to another system.** Back up the other system's data first.
Then, from the stick:

1. `ext4 info <part>` or `ntfs info <part>` – checks the other
   system's file system and tells how small it can become.
2. `shrink <part> <size>` prints the plan; the same with `<part>` as
   the last word shrinks it. It keeps an undo log on the stick.
3. Start the other system once to see that it is well, and shut it down
   cleanly.
4. `install-part <disk> <size>|rest` prints the plan; the same with the
   new partition's name as the last word asks for the owner, as above,
   and writes it.
5. Next to Linux, add the printed `menuentry` to `/etc/grub.d/40_custom`
   in the other system and run `update-grub`. Next to Windows, the
   firmware's boot entry that `install-part` added starts TamXOs; on
   firmware that starts only "Windows Boot Manager" one `bcdedit` line
   in Windows lets that entry start TamXOs's loader
   ([dualboot.md](dualboot.md#next-to-windows)). On a UEFI PC the
   loader offers the other system in its boot menu (since 0.34.0).
6. To start TamXOs without choosing it in GRUB's menu each time, make
   it GRUB's default ([dualboot.md](dualboot.md#7-start-tamxos-without-choosing)).

[dualboot.md](dualboot.md) is the whole walk-through with the output of
each step, for an MBR disk, for a GPT disk and next to Windows.

## Updating TamXOs on the PC

TamXOs builds and installs itself. Copy the sources into the home of
the admin that the install named (`<user>` below; its home is `/`),
build, install and restart:

```
scp -O tamxos.toml <user>@<address>:tamxos.toml
scp -O -r boot kernel <user>@<address>:
ssh <user>@<address> "mkdir clients"
ssh <user>@<address> "mkdir clients/web"
scp -O clients/web/index.html <user>@<address>:clients/web/index.html
ssh <user>@<address> "mkdir docs"
ssh <user>@<address> "mkdir docs/guide"
scp -O docs/guide/shell.md <user>@<address>:docs/guide/shell.md
ssh <user>@<address> "build tamxos.toml"
ssh <user>@<address> "install tamxos.img"
ssh <user>@<address> "reboot"
```

A `mkdir` of a directory that exists already only says so. `build`
takes a few seconds. `install`
writes where this installation boots from: the boot area of a whole
disk and its ESP, the boot area of a TamXOs partition next to Linux, or
only `\EFI\TamXOs\TAMXOS.EFI` on an ESP shared with another system
([shell.md](shell.md#install-image--admins)). A kernel that does not
start leaves the PC without TamXOs until the stick or the other system
puts a good one back, so try new kernels on the stick or in the
container first.

From 0.37.0 on, the first boot of an update sets up a swap file of half
the RAM when the TamXOs partition holds at least 16 GiB, with a quarter
of the free space at most ([disk.md](disk.md#swap)); `swap off` takes
it away again, `swap on 1024` sets a size.

## Removing TamXOs again

**From a whole disk:** the disk holds nothing else; give it to the
other system's installer or wipe it there.

**Next to Debian on an MBR disk**, in Debian as root:

1. Remove the TamXOs block from `/etc/grub.d/40_custom` and run
   `update-grub`.
2. Delete the TamXOs partition (type `7f`, usually number 3) with
   `fdisk /dev/sda`.
3. If you want the room back for Debian: grow its partition into the
   gap with `parted` or `growpart`, then `resize2fs`. This works when the
   gap lies directly behind it.

**Next to a system on a GPT disk**, as root in that system:

1. Remove the GRUB entry and run `update-grub`.
2. `efibootmgr` lists the firmware entries; `efibootmgr -b <number> -B`
   deletes the one called "TamXOs".
3. Delete the directory `EFI/TamXOs` on the ESP (usually
   `/boot/efi/EFI/TamXOs`).
4. Delete the TamFS partition with `gdisk` or `fdisk`.

## When something goes wrong

| What you see | What helps |
| --- | --- |
| the boot menu does not list the stick | Secure Boot off; boot mode UEFI or Auto; on a legacy-only BIOS a stick built with `--active` |
| a `J` in the top left corner, then nothing | the BIOS started stage 1; the lines below it (`stage2: …`) tell where it stopped |
| the boot stops after some log lines | the last lines on the screen, or `BOOTLOG.TXT` on the stick's FAT32 partition, read on another computer |
| `net` shows `fixed 10.0.2.15` | no answer from DHCP: the card is not in the list, the cable has no link, or the card's driver failed; the `net:` and card lines of the boot log tell which |
| `ssh` says `Host key verification failed` | the address belonged to another system before. With two systems on one PC, give TamXOs its own name for the key: `ssh -o HostKeyAlias=tamxos <user>@<address>`, or a `Host` block with `HostKeyAlias` in `~/.ssh/config` |
| GRUB's menu does not appear | hold Shift (BIOS) or press Esc (UEFI) right after power-on; in Debian, `GRUB_TIMEOUT_STYLE=menu` and a `GRUB_TIMEOUT` above 0 in `/etc/default/grub`, then `update-grub` |
| GRUB has no TamXOs entry | `grep TamXOs /boot/grub/grub.cfg` must show it; else the block in `/etc/grub.d/40_custom` was not saved, or `update-grub` did not run |
| the other system's screen turns black while it starts | a graphics driver of that system takes over the console; add `nomodeset` to its kernel line in GRUB (`e`) for that start |
| a shrink stopped in the middle | the next start of the stick names it; `shrink undo <part>` puts the file system back |
| `install-part: name the owner first: …` in a one-shot `ssh` | a password cannot be asked there; run `install-user <name> <hash>` first, or type the install in a session |
| the installed system asks for a new disk passphrase at its first start | encryption was chosen at the install; type the passphrase twice, Esc keeps the disk plain |

The boot log lies in `/boot/BOOTLOG.TXT` on the stick and on a whole
disk, in `/var/log/BOOTLOG.TXT` on a TamXOs partition next to Linux, and
in `/boot/EFI/TamXOs/BOOTLOG.TXT` on an ESP shared with another system.
