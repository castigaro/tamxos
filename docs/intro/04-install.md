# Part 4 – Installing it

So far TamXOs ran from the stick. In this part it moves onto the PC's
disk, so that it starts without the stick. There are two ways:

- **a whole disk of its own** – simple, but everything on that disk is
  lost;
- **next to the system that is there**, for example Debian – TamXOs
  makes room by shrinking Linux's file system and moves into the gap,
  and Linux's boot menu offers both.

Both run from the stick, and only after you typed the target's name a
second time. **Back up the data of the PC first.** TamXOs checks a great
deal before it writes and keeps an undo log, but only a backup protects
against a mistake in those checks.

## The owner of the installed system

The installed system gets an owner of its own: its admin, with a name
and a password you choose; `tam` is no longer given. Once an install
would write, it asks:

```
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]:
install-user: bob owns the next install, plain, access ssh
```

Enter at the name stops without writing. The last question names the
ways in that listen on the installed system: `s` for SSH, `w` for the
web desktop, `v` for the viewer, or `none`; Enter keeps SSH. With `y`
for encryption, the installed system asks for its new disk passphrase at
its first start. `install-user` asks the same beforehand
([shell.md](../guide/shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)).

The install takes along only these answers and the session's keyboard
layout, time zone, host name and screen mode – the password as a hash,
never as text. The installed system's first start sets itself up from
them and asks nothing else; it makes its own SSH host key and
certificate.

## A whole disk

`disks` shows the disks. A disk in the state `blank` can take TamXOs
directly; any other needs the word `erase`, which overwrites it
completely:

```
tamxos:/# install-disk sd0 erase
install-disk: copying 1024 MiB to sd0
…
install-disk: sd0 holds TamXOs; it boots from the BIOS and from UEFI
```

Before the copy it asks for the owner, as above. The copy takes the
stick's boot area and loader along and gives the disk a blank file
system of the size of the stick's; none of the stick's users or files
go with it, and the rest of a larger disk stays unused. Pull the stick,
restart, and the PC starts TamXOs from its disk, with the login of its
owner. [disk.md](../guide/disk.md#install-disk-dev-erase)
has the details.

## Next to Linux

This is the way for a PC that should keep its Linux. It needs a Linux
whose root is an ext4 file system (as on every current Debian or Ubuntu)
and works for two kinds of PCs:

- an **MBR disk whose Linux starts through the BIOS** (Debian installed
  in legacy mode) – the way the project's own test PC is set up;
- a **GPT disk whose Linux starts through UEFI** – the common modern PC;
  so far tested only in the emulator.

[dualboot.md](../guide/dualboot.md) shows every step with its full
output. In short:

1. **Check.** `parts` names the Linux partition, for example `sd0p1`,
   and `ext4 info sd0p1` checks its whole file system. It reads every
   inode, directory and bitmap and ends with `shrink: possible` or the
   reason it is not. Linux must have been shut down cleanly, not
   hibernated.

2. **Shrink.** Choose Linux's new size and leave it room to grow:

   ```
   tamxos:/# shrink sd0p1 100G
   shrink: sd0p1 from 227953 MiB to 102400 MiB, in whole steps of 2048 MiB; a free gap follows it
   shrink: nothing written; to check and shrink, repeat the command with sd0p1 as its last word
   tamxos:/# shrink sd0p1 100G sd0p1
   …
   shrink: sd0p1 is now 102400 MiB and checks out; the free gap behind it takes TamXOs with install-part
   ```

   It checks again, copies what lies behind the new end into free
   places, rewrites the file system's metadata – every old block into
   the undo log on the stick first – checks the result and only then
   shortens the partition. If the PC stops in the middle, the next start
   of the stick says so, and `shrink undo sd0p1` puts everything back.

3. **Look at Linux once.** Pull the stick, start Linux, see that it
   runs as before, shut it down cleanly, and start the stick again.

4. **Move in.** `install-part sd0 32G` shows the plan for a TamXOs
   partition of 32 GiB in the gap (`rest` takes all of it); repeated
   with the new partition's name as the last word, it asks for the
   owner, as above, and writes:

   ```
   tamxos:/# install-part sd0 32G sd0p3
   user name on the installed system (Enter to stop): bob
   …
   install-part: sd0p3 holds TamXOs; add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
   menuentry "TamXOs" {
       insmod part_msdos
       insmod chain
       set root=(hd0,msdos3)
       chainloader +1
   }
   ```

   On a GPT disk the entry looks different and the loader goes onto the
   disk's EFI system partition; under UEFI TamXOs also adds itself to
   the firmware's boot menu.

5. **Tell GRUB.** In Linux, as root, append the printed block to
   `/etc/grub.d/40_custom` and run `update-grub`:

   ```
   sudo tee -a /etc/grub.d/40_custom <<'EOF'
   menuentry "TamXOs" {
       insmod part_msdos
       insmod chain
       set root=(hd0,msdos3)
       chainloader +1
   }
   EOF
   sudo update-grub
   ```

6. **Start it.** At the next start GRUB lists TamXOs below Linux. The
   first start from the disk formats TamXOs's partition, creates the
   owner and asks nothing – only the new disk passphrase, if you chose
   encryption. Then you log in with the owner's name and password.
   Linux stays GRUB's default.

## Keeping it up to date

An installed TamXOs builds itself. Copy the new sources onto it, run
`build tamxos.toml` and `install tamxos.img` in its shell, and `reboot`;
the [installation reference](../guide/install.md#updating-tamxos-on-the-pc)
lists the commands. `install` writes only where this installation starts
from; next to Linux it never touches Linux's partitions.

## Removing it again

TamXOs keeps to its own partition, its GRUB entry and, on a GPT disk, its
folder `\EFI\TamXOs` and its firmware entry. Removing it means deleting
those in Linux; the [installation reference](../guide/install.md#removing-tamxos-again)
lists the steps, including how to give the room back to Linux.

## What you have now

TamXOs on your PC, started from its own disk or from GRUB next to Linux,
updated by itself. The [user guide](../guide/README.md) describes what
to do with it, and [the course](../course/README.md) teaches the language
to write programs and kernel commands for it.
