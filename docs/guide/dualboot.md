# Next to Debian

TamXOs can live on a PC's internal disk next to the Linux system
already on it, and boot from there without the live stick. Debian's
GRUB menu then offers both: Debian stays its first entry, TamXOs comes
below it. This page is the walk-through for a disk with an MBR
partition table whose Linux boots through the BIOS, the layout of a
Debian installed in legacy mode; [a PC that boots through
UEFI](#on-a-uefi-pc-with-a-gpt-disk) follows the same steps with a few
differences, and [a PC with Windows](#next-to-windows) too, with
`ntfs info` for its NTFS volume. The design is in
[m24-design.md](../kernel/m24-design.md) and
[m30-design.md](../kernel/m30-design.md).

## Before you start

Check first that TamXOs can work with the disk and its file system:
the [installation reference](install.md#the-disk-next-to-another-system)
lists the partition tables, start modes and file systems, and which of
them are tested on a real PC.

- Back up the data of the other system. TamXOs checks every checksum
  before it changes anything and keeps an undo log, but a backup is the
  only protection against a mistake in that.
- Shut the other system down cleanly; do not hibernate it. A file
  system that Linux did not unmount cleanly is refused.
- The disk needs a free primary slot in its MBR. Debian's usual layout
  takes two: its root and the extended partition with the swap.
- You need root in the other system for the GRUB entry (`su -` or
  `sudo`).

## 1. Boot the stick and look at the disks

Write a stick with this version ([stick.md](stick.md)), boot the PC
from it and start the session with Enter. `parts` shows the disks:

```
tamxos:/# parts
sd0 ahci 228936 MiB mbr signature 1a2b3c4d
  sd0p1 2048-466862079 227953 MiB linux active ext4 label "" uuid 0f1e…
  sd0p2 466864126-468860927 975 MiB extended
  sd0p5 466864128-468860927 975 MiB swap swap
  free primary slots: 3 4
ub0 usb 1024 MiB root gpt disk 5c0a…
…
```

The internal disk is the one with `mbr`; the stick is `root`. A line
`free …` means there is a gap already; then go on with step 4.

## 2. Check Debian's file system

`ext4 info` reads the whole file system, checks it and tells how small
it can become. It writes nothing:

```
tamxos:/# ext4 info sd0p1
…
  check: every checksum matches and every block has one owner
  smallest size: 22528 MiB, in steps of 2048 MiB
  shrink: possible
```

A file system it refuses tells why, for instance a journal that needs
recovery after Linux was switched off; start Linux once, shut it down
and try again.

## 3. Make the gap

`shrink` takes Debian's partition's new size and first prints its plan:

```
tamxos:/# shrink sd0p1 60G
shrink: sd0p1 from 227953 MiB to 61440 MiB, in whole steps of 2048 MiB; a free gap follows it
shrink: nothing written; to check and shrink, repeat the command with sd0p1 as its last word
```

Leave Debian room to grow; 20 GiB for TamXOs is plenty. Then repeat the
command with the partition's name:

```
tamxos:/# shrink sd0p1 60G sd0p1
…
shrink: sd0p1 is now 61440 MiB and checks out; the free gap behind it takes TamXOs with install-part
```

The shrink checks the file system again, moves what lies behind the new
end into free places, rewrites the metadata with an undo log on the
stick, checks the result and only then shortens the partition. On a
large disk it takes a few minutes. If the PC stops in the middle, the
next boot of the stick says `shrink: unfinished on sd0p1, run shrink
undo sd0p1`; `shrink undo sd0p1` then puts the file system back as it
was, and you can start the shrink again.

## 4. Install into the gap

`install-part` first prints its plan and writes nothing:

```
tamxos:/# install-part sd0 rest
install-part: new partition sd0p3 (slot 3, type 0x7f) at sectors 125831168-466862079, …
install-part: nothing written; to go ahead, repeat the command with sd0p3 as its last word
```

Instead of `rest` a size such as `20G` leaves the rest of the gap free.
Check the plan, then repeat the command with the new partition's name.
Before it writes, it asks for the owner of the installed system: a user
name, its password twice, whether to encrypt the disk, and which ways
of remote access to open (Enter keeps SSH). Enter at the name stops
without writing. The name is free; `tam` is no longer given:

```
tamxos:/# install-part sd0 rest sd0p3
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]:
install-user: bob owns the next install, plain, access ssh
…
install-part: sd0p3 holds TamXOs; add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
```

Note the entry; it names the partition by its number. In a one-shot
`ssh host "install-part …"` no password can be asked; name the owner
first with `install-user <name> <hash>`
([shell.md](shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)).

## 5. Add the entry to GRUB

Pull the stick and start the other system as usual. As root, append the
entry to `/etc/grub.d/40_custom` and update GRUB:

```
su -
nano /etc/grub.d/40_custom
update-grub
```

## 6. Start TamXOs

At the next start GRUB's menu lists TamXOs below Debian. Pick it with
the arrow keys and Enter. The first start reads the setup block that
`install-part` left, formats the TamFS partition, creates `/etc/users`
with the owner as the admin, takes the stick session's keyboard layout,
time zone, host name and screen mode, opens the chosen ways of remote
access and asks nothing – except the new disk passphrase twice when you
chose encryption. Then the desktop shows the login: the owner's name
and password. The boot log is in `/var/log/BOOTLOG.TXT`, since the disk
has no EFI system partition for TamXOs.

From TamXOs, `mount sd0p1 debian` shows Debian's files at `/mnt/debian`
to read and write, and `cp` copies them onto TamFS or a USB stick and
back
([shell.md](shell.md#mount-part-name-keep)); `mount sd0p1 debian keep`
mounts it again at every boot.

## 7. Start TamXOs without choosing

GRUB starts its first entry, Debian, unless told otherwise. To make
TamXOs the system that starts by itself, set in Debian, as root,
`GRUB_DEFAULT=saved` in `/etc/default/grub` (Debian's own default is
`0`), then:

```
update-grub
grub-set-default TamXOs
```

GRUB keeps the choice in `/boot/grub/grubenv`. Debian stays in the menu
for the five seconds before it starts TamXOs; picking it once does not
change the default. `grub-set-default 0` makes Debian the default again.

Where `/etc/default/grub` says `GRUB_DEFAULT=saved` already, this works
from TamXOs too, without starting Debian: write a `grubenv` of exactly
1024 bytes that holds the line `saved_entry=TamXOs` (the rest of it
padded with `#`, as GRUB's own file is), copy it over with `scp -O`, then
`mount sd0p1 debian`, `cp grubenv /mnt/debian/boot/grub/grubenv` and
`umount debian`.

## On a UEFI PC with a GPT disk

A PC whose Linux starts through UEFI has a GPT disk with an EFI system
partition (ESP, FAT32) that holds GRUB. The steps are the same, with
these differences:

- Boot the stick through UEFI, so TamXOs can add a boot entry to the
  firmware. `parts` shows the disk as `gpt`, the ESP as `esp vfat`, and
  Debian's root usually as `sd0p2`; use that name with `ext4 info` and
  `shrink`. The shrink shortens the entry in both copies of the GPT.
- `install-part` takes a free GPT entry, `sd0p4` for instance. The
  partition holds only TamFS; the loader with the kernel goes to
  `\EFI\TamXOs\TAMXOS.EFI` on the ESP, next to Debian's
  `\EFI\debian`. Under UEFI it also adds the firmware boot entry
  "TamXOs" at the end of `BootOrder`, so Debian still starts first:

```
tamxos:/# install-part sd0 rest sd0p4
install-part: new partition sd0p4 (GPT entry 4, TamFS) at sectors 4720640-7864319, 1535 MiB: TamFS, formatted at its first boot; the loader goes to \EFI\TamXOs\TAMXOS.EFI on sd0p1
install-part: sd0p4 holds TamXOs and sd0p1 its loader \EFI\TamXOs\TAMXOS.EFI
install-part: firmware boot entry Boot0004 "TamXOs" is in BootOrder; bootnext 0004 starts it once
install-part: for a UEFI GRUB, add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root 1A2B-3C4D
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
```

- TamXOs now starts in three ways: from GRUB's entry once you added it
  as in step 5, from the firmware's boot menu (the key for it differs
  from PC to PC, often F12), or once through `bootnext 0004` from the
  stick. From TamXOs on the disk, `bootnext` with Debian's number
  starts Debian once.
- When the loader finds GRUB of Debian, Ubuntu or Fedora, or Windows'
  boot manager, on its ESP, it shows a boot menu first (since 0.34.0):
  TamXOs starts after 5 s (`bootmenu` changes it), the arrows, a digit or Enter pick another
  system, which the loader then starts itself ([The boot menu](#the-boot-menu)).
- On such a disk the boot sectors and the ESP belong to Debian. TamXOs
  writes only its partition and `\EFI\TamXOs` on the ESP; the boot log
  is `/boot/EFI/TamXOs/BOOTLOG.TXT`, and `install` of a new kernel
  replaces only `\EFI\TamXOs\TAMXOS.EFI`.

## Next to Windows

A Windows PC's disk is GPT and starts through UEFI, with an EFI system
partition, a small Microsoft reserved partition, the Windows volume
(NTFS) and a recovery partition behind it. The steps are those of the
UEFI PC above, with `ntfs info` in place of `ext4 info`:

- Shut Windows down fully first. Fast startup and hibernation leave a
  memory image in `hiberfil.sys`, and TamXOs then refuses the volume:
  turn fast startup off in the power options (`powercfg /h off` in an
  administrator prompt turns hibernation off altogether), or hold Shift
  while you click "Shut down". A volume that Windows did not shut down
  cleanly is refused too; let Windows check it (`chkdsk /f`) and shut it
  down again.
- A volume BitLocker encrypts shows as `bitlocker` in `parts` and
  cannot be shrunk from the stick: turn BitLocker off for it in
  Windows, or shrink it in Windows' Disk Management and let
  `install-part` fill the gap. Have the recovery key at hand either
  way; a changed boot order can make Windows ask for it once.
- `ntfs info sd0p3` checks the volume and tells the smallest size:

```
tamxos:/# ntfs info sd0p3
…
ntfs sd0p3: label "Windows", 4096-byte clusters, 1024-byte records
  size 487000 MiB, used 91020 MiB, 310221 of 324096 records in use
  state: clean
  check: every cluster has one owner and $Bitmap agrees
  smallest size: 95572 MiB, in whole MiB
  shrink: possible
```

- `shrink sd0p3 400G` prints the plan, `shrink sd0p3 400G sd0p3`
  shrinks: Windows' files that lie past the new end move into free
  clusters below it, the volume is checked again, and the entry in
  both GPT copies is shortened. The gap behind it is between the
  Windows volume and the recovery partition; `install-part sd0 rest
  sd0p5` fills it and adds the firmware boot entry "TamXOs". Leave
  Windows room: it needs free space to run.
- Windows has no GRUB. TamXOs starts from the firmware's boot menu
  (often F12), once through `bootnext` from the stick or from TamXOs
  itself, or by default when you move its entry before "Windows Boot
  Manager" in the firmware's setup. `bootnext` with Windows' number
  starts Windows once from TamXOs. Started that way, TamXOs's loader
  shows its boot menu, from which Windows starts too.
- Some firmware, older Lenovo ThinkCentres among them, ignores every
  entry not named "Windows Boot Manager" or "Red Hat Enterprise Linux":
  its boot menu shows no "TamXOs", and it never starts that entry. On
  the mini PC that TamXOs was tested on, renaming the entry was enough:
  in Windows, in an administrator command prompt (`cmd`, not
  PowerShell), `bcdedit /enum firmware` lists the firmware's entries,
  and

```
bcdedit /set {<the TamXOs entry's identifier>} description "Red Hat Enterprise Linux"
bcdedit /set {fwbootmgr} displayorder {<the same identifier>} /addfirst
```

  make the firmware start it, first in the boot order; the F12 menu
  still does not list it. Where that does not help, let Windows' own
  entry start TamXOs's loader, whose boot menu starts Windows in turn:

```
bcdedit /set {bootmgr} path \EFI\TamXOs\TAMXOS.EFI
```

  `bcdedit /set {bootmgr} path \EFI\Microsoft\Boot\bootmgfw.efi` undoes
  it. Suspend BitLocker before, if it is on. Large Windows updates can
  set the path back; the PC then starts Windows directly until you run
  the line again. A menu entry in Windows' boot manager (`bcdedit
  /copy`) does not work: it starts no EFI program but Windows' own and
  answers `0xc000007b`.
- Windows keeps its own `C:` and sees nothing of TamXOs but a partition
  of a kind it does not know; leave that partition alone in Disk
  Management. From TamXOs, `mount sd0p3 win` shows the Windows files
  under `/mnt/win` to read and write ([shell.md](shell.md#mount-part-name-keep)).

## The boot menu

Since 0.34.0 TamXOs's UEFI loader looks for the loaders of other systems
on the ESP it was started from: Windows' boot manager and GRUB of
Debian, Ubuntu or Fedora. With none of them it starts TamXOs at once;
with one or more it shows:

```
TamXOs boot menu

 > 1  TamXOs
   2  Windows

TamXOs starts in 5 s; arrows, a digit or Enter choose
```

Any key stops the countdown. The arrows move the selection, Enter starts
it, and a digit starts its entry at once. The loader starts the other
system's loader itself; when that ends, the menu comes back. The menu
writes nothing and keeps no choice: TamXOs is always the default. Under
the BIOS, through GRUB's entry on an MBR disk, there is no menu.

The countdown is 5 s. `bootmenu 10` (admins, in TamXOs, 1 to 60
seconds) changes it in the loader on the ESP at once, with no new
install; `/etc/bootmenu` keeps the choice, so every later `install`
writes it into the new loader too. `bootmenu` alone shows the seconds
of the installed loader.

## What TamXOs does and does not touch

- `parts`, `ext4 info` and `ntfs info` only read.
- `shrink` writes only inside Debian's or Windows' partition and that
  partition's entry in sector 0, each block's old contents first into
  the undo log on the stick: `/var/shrink/<partition>.log` on a
  persistent stick, the unused TamFS partition on a live one.
- `install-part` writes only its own partition: the boot area in its
  first 4 MiB and TamFS behind it. `install` of a new kernel writes that
  boot area.
- In sector 0 they change only the entries named above. GRUB's code
  there and in the sectors before the first partition is never written.
- On a GPT disk `shrink` and `install-part` change only their entry in
  both copies of the GPT, the backup first; sector 0 with its protective
  MBR stays. On the ESP `install-part` writes only `\EFI\TamXOs`, and
  in the firmware only its own `Boot####` and the end of `BootOrder`.
