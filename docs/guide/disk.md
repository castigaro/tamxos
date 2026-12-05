# The disk: encryption and the journal

TamXOs keeps its files in TamFS 3 ([files.md](files.md)) on its own disk.
The disk can be plain or encrypted, and a journal keeps the file system
whole when the power goes or the container is killed. This page explains
when the disk gets encrypted, how it is unlocked at boot, the commands
`disk`, `disk check`, `encrypt` and `diskpass`, and what the encryption
and the journal protect, since M19 the partitions and the EFI system
partition, and since M20 the SATA and NVMe disks, `disks` and
`install-disk`. The format on the disk is in
[tamfs.md](../kernel/tamfs.md); the design decisions are ADR 0026, for
the partitions ADR 0029 and for the disk devices ADR 0030.

## Plain or encrypted

An encrypted disk seals every block of the file system with
ChaCha20-Poly1305 under a random master key. The master key is stored on
the disk, wrapped with a key that PBKDF2-HMAC-SHA256 derives from your
passphrase in 160000 iterations, about one second on the home server.
Without the passphrase the disk shows neither files nor names, and a
block changed behind TamXOs' back is noticed when it is read.

The choice is made when TamXOs meets a blank disk, which is what a new
container or a new PC has:

| Situation at the first boot | Result |
| --- | --- |
| `TAMXOS_DISK_PASSPHRASE` is set in the `.env` | the disk is encrypted with it: `disk: encrypted volume created from fw_cfg` |
| a stick (M52b), live or persistent | the disk stays plain; `encrypt` encrypts a persistent stick later |
| the first start of a system installed from a stick | as its owner chose at the install: encryption asks for the new passphrase on the screen, without the `[y/N]` question; else plain |
| no passphrase, a screen and a keyboard, no `.env` from the container (another real PC) | the screen asks `Encrypt the disk? [y/N]` |
| anything else, such as a container without the passphrase | the disk stays plain |

A plain disk can be encrypted later with [`encrypt`](#encrypt). An
encrypted disk cannot be turned back into a plain one.

## The passphrase in the `.env`

In the container the passphrase can come from `TAMXOS_DISK_PASSPHRASE` in
the `.env` ([users.md](users.md#the-env-values)). It is optional.

- It holds 8 to 128 printable ASCII characters, the ones the boot prompt
  can type. Spaces around it are dropped, and matching quotes around it
  are removed. Anything else is reported as `keys: TAMXOS_DISK_PASSPHRASE
  is malformed and ignored`.
- The kernel reads it at boot through fw_cfg, uses it once and wipes it.
  It never reaches the disk.
- On a plain disk it does nothing until you run `encrypt`.
- After `diskpass` the `.env` needs the new passphrase too.
  `scripts/deploy.ps1` copies the `.env` to the server.
- `scripts/init-env.ps1 -DiskPassphrase <text>` writes it; the script
  never makes one up by itself.

## Unlocking at boot

An encrypted disk is unlocked before the file system is mounted, in this
order:

1. With `TAMXOS_DISK_PASSPHRASE`: `disk: unlocked from fw_cfg`. A wrong
   one gives `disk: TAMXOS_DISK_PASSPHRASE rejected`, and TamXOs goes on
   to the prompt.
2. Without it, but with a key for `tam` in the `.env`
   (`TAMXOS_AUTHORIZED_KEY`, so on a container), the disk stays locked
   and the boot goes on for an unlock over SSH (M43): `disk: locked,
   unlock it over SSH with unlock` (see [Unlocking over
   SSH](#unlocking-over-ssh)).
3. With a screen and a PS/2 or USB keyboard, the prompt on the local
   screen: `disk: waiting for the passphrase on the local keyboard`, then
   `disk: unlocked from the keyboard` or `disk: left locked`.
4. Otherwise the disk stays locked: `disk: locked, no passphrase`.

A locked disk is not mounted at boot. TamXOs then reports `kernel: file
system locked` and runs without a file system, `tam` being its only user,
until a shell unlocks it.

The boot waits at the prompt as long as nobody answers. In the container
the prompt appears on QEMU's screen, which only the server reaches
([desktop.md](desktop.md#the-local-screen)); keep the right passphrase in
the `.env` there, or leave it out and unlock over SSH.

## Unlocking over SSH

A container whose `.env` holds tam's key but no `TAMXOS_DISK_PASSPHRASE`
boots with the disk locked and listens for SSH, so the passphrase never
has to lie on the server:

```
$ ssh -p 2223 tam@<homeserver>
TamXOs shell. Type help.
The disk is locked: unlock asks for its passphrase, poweroff turns the machine off.
tamxos:/# ls
the disk is locked: only unlock and poweroff work until it is unlocked
tamxos:/# unlock
disk passphrase:
unlocking the disk ...
unlock: the disk is unlocked; the boot goes on
```

- While the disk is locked every shell, over SSH or at the console, knows
  only `unlock`, `poweroff`, `help` and `version`; `tam` logs in with its
  key or its password from the `.env`.
- `unlock` reads the passphrase without echo. A wrong one answers
  `unlock: wrong passphrase` and the disk stays locked; try again.
- After the unlock the boot goes on as from the prompt: the file system
  is mounted, the users, the keys, the keymap, the time zone, the mounts
  and `/etc/access` are read (`disk: unlocked over a shell` and `kernel:
  boot finished after the unlock` in the boot log). Log in again to see
  your home.
- `ssh -p 2223 tam@<homeserver> unlock` with the passphrase on its input
  works too, for a script.
- A PC without a `.env` keeps the prompt on its own screen; it has no key
  for SSH before the disk is open.

## The boot prompt

The prompt is a plain screen, before the desktop starts:

```
TamXOs - disk passphrase:
Enter unlocks, Esc boots without the disk
```

- Nothing of what you type is shown, not even stars.
- Backspace deletes the last character, Ctrl-U the whole line.
- The keyboard follows the German layout (the default since 0.29.1),
  whatever `keymap` says, because `/etc/keymap` lies on the locked disk.
  Type the passphrase as a German keyboard would; on a US keyboard, for
  example, `y` and `z` swap.
- After a wrong passphrase the hint says `wrong passphrase, 2 tries left`,
  then `1 try left`. After the third, or on Esc, the disk stays locked.

On a real PC whose disk is blank, and which is neither a stick nor
installed from one, the boot asks first:

```
Encrypt the disk? [y/N]
y encrypts the new disk, any other key keeps it plain
```

On `y` it asks for the new passphrase (`New disk passphrase:`, 8 to 128
characters) and once more (`Repeat the disk passphrase:`); Esc keeps the
disk plain. The console then reports `disk: encrypted volume created from
the keyboard` or `disk: left plain`. A system installed from a stick
with encryption chosen skips the question and asks for the passphrase
right away.

## The commands

All four are for admins; others get `<command>: permission denied: for
admins only`. [shell.md](shell.md#the-disk) lists every answer.

### disk

Shows the root disk, the volume, the file system, the journal and the
partitions.

```
tamxos:/# disk
disk: root vd0 (virtio, 204833 sectors)
volume: encrypted, ChaCha20-Poly1305, PBKDF2-HMAC-SHA256 with 160000 iterations
volume: 15122 blocks, tag table 237 blocks
file system: TamFS 3, 14512 of 15120 blocks free, 756 kept for admins
journal: 256 blocks, 0 transactions replayed at mount
partitions: gpt, disk 204833 sectors
  1 BIOS boot  34-8191
  2 TamFS      8192-131071
  3 EFI system 131072-204799
```

A plain disk shows `volume: plain` in place of the two `volume` lines. A
disk without a partition table shows `partitions: none (legacy layout)`,
and a migrated disk that has not grown yet adds `partitions: pending,
the disk must grow to <n> sectors for the ESP` (see
[Partitions](#partitions-and-the-efi-system-partition)).

### disk check

Compares the bitmap of used blocks with the files and walks every
directory. A clean disk ends with `disk check: clean`. It only reports;
it repairs nothing.

```
tamxos:/# disk check
disk check: 132 files, 11 directories, 846 of 15120 blocks used
disk check: 0 blocks used but unreferenced, 0 referenced but free, 0 referenced twice, 0 broken directory entries, 0 broken inodes
disk check: clean
```

### encrypt

Encrypts a plain disk in place, with the files on it. It asks for a new
passphrase twice without echo, as `passwd` does, then converts the disk
block by block and prints a line at every tenth.

```
tamxos:/# encrypt
new disk passphrase:
retype new disk passphrase:
encrypt: converting 15122 blocks in place
encrypt: 10 %
…
encrypt: 100 %
encrypt: done; the next boot needs the passphrase, typed at the boot prompt or TAMXOS_DISK_PASSPHRASE in the .env
```

- The tag table and the header need the last blocks of the file system,
  238 on the container's disk, and the file system gives them up. When a
  file lies there, `encrypt` refuses with `encrypt: file system uses the
  blocks the tag table needs`.
- Over SSH the machine keeps serving while the conversion runs; the
  session that runs it ignores what you type until it ends. In the
  desktop terminal TamXOs does nothing else until the end.
- A conversion that stops – a crash, a reboot, a device error – resumes
  with the next `encrypt`, which needs no passphrase then; until then
  `disk` shows `volume: converting, N % encrypted; encrypt resumes it`.
- Before the next boot, put the passphrase into the `.env` of the
  container, or be ready to type it at the boot prompt.

### diskpass

Changes the passphrase. It asks for the old one and for the new one
twice, all without echo, and rewraps the master key; no data block is
touched, and it takes about two seconds.

```
tamxos:/# diskpass
old disk passphrase:
new disk passphrase:
retype new disk passphrase:
diskpass: passphrase changed; a TAMXOS_DISK_PASSPHRASE in the .env needs the new one too
```

A wrong old passphrase changes nothing: `diskpass: wrong passphrase,
nothing changed`.

## What encryption protects

Protected:
- the contents and the names of every file and directory, the free
  blocks and the journal, against anybody who reads the disk or a copy of
  the volume without the passphrase;
- every block against changes made behind TamXOs' back, and against
  blocks moved to another place. Such a block reads as `fs: block N
  failed authentication` on the console and as `input/output error` in
  the shell, never as garbage.

Not protected:
- anything while TamXOs runs: the key is in memory, and every user sees
  the files the permissions allow;
- a rollback: somebody who can write the disk can put back an older
  version of a block together with its old tag entry, or a whole older
  copy of the disk, and TamXOs does not notice;
- the kernel in the boot area, which is neither encrypted nor checked;
- the size of the disk and which blocks were written how often;
- the passphrase in the `.env` of the container: it lies on the same
  server as the disk, so it only protects a volume that is copied away
  without it;
- copies made before `encrypt`: the plain data can survive in backups
  of the volume or on an SSD;
- the network: the desktop crosses it encrypted only over HTTPS, not over
  plain HTTP and not in the native viewer
  ([login.md](login.md#https)).

## The journal and power loss

TamFS 3 writes every change first as one record into a journal of 256
blocks (on the container's disk), then into its place. The boot after a
crash finds a record that did not reach its place and writes it again;
the console reports `fs: journal replayed 1 transaction`, and `disk`
counts it.

- A command that changes files – `write`, `rm`, `mv`, `mkdir`, `rmdir`,
  `chmod`, `chown` – is there completely after a crash or not at all.
- A large write is committed in steps. A crash keeps the part written
  before it; an interrupted upload leaves the part of the file that
  arrived.
- Overwriting existing contents is not atomic: after a crash a file can
  hold part old, part new contents. Its size and its blocks stay
  consistent.
- `disk check` confirms afterwards that the file system is consistent.

A TamFS 2 disk is upgraded to TamFS 3 at its first boot with M17:
`fs: upgraded TamFS 2 to 3 (journal of 256 blocks)`. Without a free run
of blocks for the journal it stays TamFS 2 without one, and `disk` says
`journal: none, no space for one`.

## The admins' share

TamFS keeps 5 % of its data area, at most 1 GiB, for admins and the
system (M56c). A plain user who fills the disk is refused with `no space
left` while that share is still free, so the system still writes its
logs and `/etc`, and an admin can log in and clean up. `df` and `disk`
name the share as `kept for admins`; on the container's disk of 15120
blocks it is 756 blocks, from a disk of 20 GiB on it is 1 GiB.

```
tamxos:/# df
14873 of 15358 blocks free, 485 used, 767 kept for admins
```

A write refused at the share takes none of its blocks; a file it
created stays, empty. Programs asking `space` get the blocks they may
take, and `tamfs` leaves the share out of the free blocks a FUSE mount
gives to users ([host-tool.md](host-tool.md)).

## Partitions and the EFI system partition

Since M19 the disk has a GPT partition table, so the same disk boots
through a BIOS and through UEFI:

| Partition | Sectors | Content |
| --- | --- | --- |
| BIOS boot | 34–8191 | stage 2 and the kernel for the BIOS path |
| TamFS | from 8192 | the file system, plain or encrypted |
| EFI system (ESP) | 36 MiB at the end | FAT32 with `EFI/BOOT/BOOTX64.EFI`, the UEFI loader |

Sector 0 keeps stage 1 next to the protective partition entry, and the
table itself sits in sectors 1–33 and, as a backup, in the last 33
sectors.

- **A new disk** gets the whole layout at its first boot: the boot log
  shows `gpt: written`, then `esp: formatted` and `esp: mounted, <n> KiB
  free`. A new disk in the container is 256 MiB.
- **A disk from before M19** is migrated in place. Its file system or
  encrypted volume stays exactly where it is; TamXOs writes a partition
  table that puts the ESP behind the end of the disk and logs `gpt:
  written; the disk must grow to <n> sectors for the ESP`. On its next
  start the container grows the disk file (`run-qemu: disk grown to <n>
  bytes for the GPT`), and the boot after that writes the backup table
  (`gpt: backup written, esp ready`) and formats the ESP. Until then
  `disk` shows the partitions as pending. A real disk cannot grow, so
  there the migrated disk stays without an ESP and boots through the
  BIOS only.
- TamXOs writes a partition table only on a disk whose sector 0 holds its
  own boot code of M19 or later. A foreign disk is left alone (`gpt: no
  TamXOs boot sector, disk left alone`).
- **The ESP** appears in the shell as `/boot` (see
  [shell.md](shell.md#the-efi-system-partition-boot)). Everybody may
  read it, only admins may change it. `install` copies the UEFI loader
  there. The ESP is never encrypted, because the firmware must read the
  loader; keep nothing secret on it.
- **Firmware.** In the container `TAMXOS_FIRMWARE` chooses `bios`
  (SeaBIOS, the default) or `uefi` (OVMF). The boot log starts with
  `run-qemu: firmware bios` or `run-qemu: firmware uefi, loader from the
  disk`, and the kernel logs `kernel: firmware bios` or `kernel:
  firmware uefi`.

## Disk devices and install-disk

Since M20 TamXOs drives three kinds of disks: the virtio disk of the
container, SATA disks behind an AHCI controller and NVMe drives. The
design is in [m20-design.md](../kernel/m20-design.md), the decisions in
ADR 0030.

### The devices

Each disk gets a name by its kind, numbered from 0:

| Name | Kind | Hardware |
| --- | --- | --- |
| `vd0` | `virtio` | the container's disk |
| `nvme0`, `nvme1` … | `nvme` | NVMe namespaces |
| `sd0`, `sd1` … | `ahci` | SATA disks |

The boot log shows what the drivers found: `ahci: port 0 disk QEMU
HARDDISK, 524288 sectors` or `ahci: none`, `nvme: nvme0 namespace 1 QEMU
NVMe Ctrl, 524288 sectors` or `nvme: none`. A disk is used only with
512-byte sectors; one with 4096-byte sectors is named in the log (`…
sector size 4096, not offered`, `nvme: namespace N has 4096-byte
sectors, not offered`) and left out. The drivers wait for every command
and give up after 5 s.

### disks

Any user can list the devices, one line each: name, kind, size in
sectors and MiB, model (`-` for the virtio disk) and state.

```
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl blank
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK blank
```

| State | Meaning |
| --- | --- |
| `root` | the disk TamXOs runs from |
| `tamxos` | another disk that holds TamXOs |
| `gpt` | a foreign GPT, such as another system's |
| `mbr` | a foreign MBR partition table |
| `blank` | the first and the last MiB are all zero |
| `unknown` | anything else, or a disk that cannot be read |

Without any disk the answer is `disks: none`.

### The root disk

At boot TamXOs picks the root disk, the one its files, the encryption
and the ESP live on: the disk the firmware booted from, when it holds
TamXOs (a GPT with a TamFS partition, or TamXOs's own boot sector).
Stage 2 tells the kernel the GPT disk GUID of the BIOS boot drive, the
UEFI loader the GUID of the partition it was loaded from. Without that
hint, the first disk in the order of the table above that holds TamXOs
is taken, and when none does, `vd0`. The boot log says `kernel: root
disk sd0 (ahci, 524288 sectors, boot disk)` (without `, boot disk` when
the choice came from the table order), or `kernel: no root disk`, and
then TamXOs keeps its files on a RAM disk of an eighth of the memory, at
most 256 MiB, until it powers off (`kernel: files on a RAM disk of N
MiB, gone at power off`, since M89b; before, it ran without a file
system). Since no password could be kept, the console opens the session
without one (since 0.33.1),
and every shell starts with `No disk was found, so nothing is kept:
disks, usb, pci and bootlog show why.` A hint that names no TamXOs disk
adds `kernel: the boot disk is not among the TamXOs disks`. `disk` names
the root in its first line.

A blank SATA or NVMe disk never becomes the root and is never set up on
its own: only the container's virtio disk is formatted from blank. No
driver writes to any disk by itself.

### install-disk \<dev\> [erase]

Copies the running TamXOs onto another disk, so that the machine can
boot from it: the boot area, the TamFS partition and the ESP with the
loader. For admins only.

```
tamxos:/# install-disk sd0
install-disk: copying 100 MiB to sd0
install-disk: 10 %
…
install-disk: 100 %
install-disk: sd0 holds TamXOs; it boots from the BIOS and from UEFI
```

The safety rules:
- The target must be `blank` in `disks`. Any other disk is refused
  unless you add `erase`, which overwrites it completely; `erase`
  destroys whatever system was on it.
- The root disk itself is always refused, with or without `erase`.
- The root must have a complete GPT with an ESP (not pending).
- The target must hold the root's partitions and the backup table
  behind them.
- A refused command writes nothing.

What the copy does:
- It writes zeros over the target's first and last MiB, copies the
  sectors of the root up to the end of the ESP, then writes a new
  partition table with new GUIDs and a new disk signature for the
  target's size.
- An encrypted disk is copied as it is: the copy needs the same
  passphrase.
- From an installed system the copy carries the users, the SSH host key
  and the TLS key; to its clients it is the same machine.
- From a stick (M52b) the copy leaves out the stick's TamFS partition:
  the target gets a blank TamFS that fills the disk (0.53.0; the ESP
  moves to the disk's end, and the copy prints `install-disk: the new
  TamFS partition has <N> MiB`) with the setup block of its owner, named by `install-user` or asked before the copy
  ([shell.md](shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)),
  and no stick mode. Its first start creates the owner as the admin and
  makes its own SSH host key and TLS certificate.
- A copy of a running system keeps the partitions' sizes, since its
  TamFS is copied as it is; the rest of a larger disk stays unused.
- The copy runs in steps of 1 MiB. Over SSH other sessions keep
  working, but they answer `busy` to every command until it ends, and
  writes to the root fail with an input/output error meanwhile, so that
  the copy stays consistent. A running `encrypt` stops and resumes with
  the next `encrypt`.
- When the session that started it closes, the machine finishes the copy
  by itself and logs `install-disk: finished without its shell; the disk
  holds TamXOs`.
- A device error stops it: `install-disk: device error, stopped; the
  target is not usable until install-disk runs again`.

| Answer | Reason |
| --- | --- |
| `usage: install-disk <dev> [erase]` | no device, or a second word other than `erase` |
| `install-disk: sdX: no such device` | `disks` does not list it |
| `install-disk: vd0 is the root disk` | the target is the root |
| `install-disk: sd0 is not blank; add erase to overwrite it` | the target holds something |
| `install-disk: sd0 is too small; it needs N sectors` | the target is smaller than the root's partitions |
| `install-disk: the root disk has no complete GPT with an ESP` | the root has no partitions, or they are pending |
| `install-disk: a copy is running` | another `install-disk` has not ended |
| `install-disk: cannot sync the file systems` | TamFS or the ESP could not be written out first |
| `install-disk: permission denied: for admins only` | you are not an admin |

### An example session

On `tamxos-next`, whose container adds a SATA and an NVMe test disk
(`TAMXOS_TEST_DISKS=1`):

```
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl unknown
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK blank
tamxos:/# install-disk nvme0
install-disk: nvme0 is not blank; add erase to overwrite it
tamxos:/# install-disk nvme0 erase
install-disk: copying 100 MiB to nvme0
install-disk: 10 %
…
install-disk: 100 %
install-disk: nvme0 holds TamXOs; it boots from the BIOS and from UEFI
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl tamxos
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK blank
```

To boot from a test disk once, write `sata` or `nvme` into
`/data/boot-from` in the container and restart it: that start attaches
boots from that disk, with the virtio disk and the other test disk still
attached, and logs `run-qemu: one-shot boot from the nvme disk, the
other disks stay attached`. The kernel then logs `kernel: root disk
nvme0 (nvme, 524288 sectors, boot disk)`, although `vd0` comes first. The start after
it boots from `vd0` again. `scripts/disk-test.ps1 -Instance next` runs
all of this.

## Swap

Since M55 (ADR 0076) TamXOs can move pages of programs that wait to a
swap file, `/var/swap`, so that programs may together take more than the
RAM. The kernel sets the file up at boot after the file system: half the
RAM, at least 512 MiB, at most 8 GiB and never more than a quarter of
the free space. A removable root, a live stick and a volume below
16 GiB get none, unless [`swap on <MiB>`](shell.md#swap-on-miboff) names a
size; `swap off` switches it off and gives its blocks back at the next
boot. The boot log says which: `swap: on, 4096 MiB in /var/swap, 3
extents` or `swap: none, the volume is below 16 GiB`.

- **Sealed with a key of its own.** Every page is sealed with
  ChaCha20-Poly1305 under 32 random bytes drawn when swap starts, also on
  a plain disk; the key never leaves the RAM. After a restart or a power
  loss the file holds only pages of a key that is gone, and a page
  changed on the disk is noticed when it comes back, which ends its
  program.
- **Beside the file system.** The file's blocks belong to TamFS like any
  file's, but the pages go straight to their sectors, below the journal
  and the encrypted volume. Nothing may write, cut, rename or remove the
  file while swap is on, and [`encrypt`](#encrypt) refuses then: switch
  swap off and restart first.
- **What leaves.** Only pages of the memory programs asked for leave,
  from programs that wait, sleep or wait for input; the kernel, keys,
  DMA buffers, the programs' code and stacks and the pixels a window
  shows stay in RAM.

## Only blank disks are formatted

TamXOs formats a disk only when the first and the last block of its file
system area are all zero. A disk that does not mount and is not blank is
left alone: `kernel: file system unknown` on the console, `no file system`
in the shell. Its data stays, for example for a newer kernel or a rescue.
The same rule holds for the ESP: it is formatted only when blank, and an
ESP with an unknown file system is left alone (`esp: unknown file
system, left alone`). A blank SATA or NVMe disk is never formatted at
all; only `install-disk` writes to it
([above](#disk-devices-and-install-disk)).

**Warning:** a kernel from before M17 knows neither TamFS 3 nor the
encrypted volume, fails to mount such a disk and formats it, and a
kernel from before M19 knows no partition table and its image would
overwrite it. Never boot or `install` an older kernel on a disk that a
newer one has upgraded, encrypted or partitioned; `install` refuses an
image of the old layout on a partitioned disk (`install failed: the
image has the old layout and the disk a GPT`).
