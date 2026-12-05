# Reading a TamXOs disk on another computer

`tamfs` is a small program for Windows and Linux that reads the disk of
a TamXOs machine without TamXOs: to get files off a PC that no longer
boots, off a disk taken out of it, or off a copy of the container's
disk. It lists, prints and copies out files and checks the file system,
and on Linux it mounts the file system as a folder (M45); it never
writes to the disk. Like the seed compiler it is written in
Rust with the standard library only (ADR 0043).

## Building it

Each release since 1.19.0 carries the program ready: `tamfs-windows.zip`
with `tamfs.exe` and `tamfs-linux.zip` with `tamfs`, a static Linux
program. To build it yourself:

```
cd tools/tamfs
cargo build --release
```

The program is `tools/tamfs/target/release/tamfs.exe` on Windows and
`tools/tamfs/target/release/tamfs` on Linux. `cargo test` runs its
tests. A Linux program can also be built on Windows, as one file that
needs no libraries on the Linux machine, once Rust has the target for
it:

```
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl --config 'target.x86_64-unknown-linux-musl.linker="rust-lld"'
```

It lands in `tools/tamfs/target/x86_64-unknown-linux-musl/release/tamfs`.

## What it reads

`tamfs` takes a disk image, a file system image or a drive:

- a whole disk of TamXOs, as an image or as the drive itself: it finds
  the TamFS partition in the GPT;
- a disk of the layout before M19, without a GPT: TamFS from sector
  8192 to the end;
- a file that holds only the file system or the encrypted volume.

Drives need administrator rights: on Windows `\\.\PhysicalDrive1` from
an administrator PowerShell (the numbers are in the Disk Management or
in `Get-Disk`), on Linux `/dev/sdb` with `sudo`. Reading never changes
the drive.

The disk of a container lies in its Docker volume as
`tamxos-disk.img`; `docker inspect tamxos --format "{{range .Mounts}}{{.Name}}{{end}}"`
names the volume. Stop the container before copying, so that the copy
is whole:

```
docker stop tamxos
docker run --rm -v <volume>:/data -v /tmp:/out debian:trixie-slim cp /data/tamxos-disk.img /out/
docker start tamxos
```

The copy holds everything on the disk, the keys in `/etc` too; delete it
when you are done.

## An encrypted disk

An encrypted disk ([disk.md](disk.md)) needs its passphrase, from the
first line of a file or from the variable `TAMFS_PASSPHRASE`; without
either, `tamfs` asks for it on the terminal without showing it:

```
tamfs --passphrase-file pass.txt disk.img info
```

A wrong passphrase answers `wrong passphrase`, a block changed behind
TamXOs' back `block N failed authentication`. A disk in the middle of
`encrypt` is read too: the blocks that are not converted yet are still
plain.

## Commands

| Command | What it does |
| --- | --- |
| `tamfs <disk> info` | the partition, whether the volume is encrypted, the file system with its free blocks and those kept for admins, the inodes and the journal |
| `tamfs <disk> ls [-l] [<path>]` | the entries of a directory (the root without a path), directories with a slash; `-l` adds the permission bits, the owner's user number and the size |
| `tamfs <disk> cat <path>` | a file to the standard output |
| `tamfs <disk> get <path> <target>` | copies a file or a whole directory; into `<target>` when that is a directory that exists |
| `tamfs <disk> check` | checks the bitmap against the inodes and the directories, as `disk check` does; it ends with `check: clean` or lists the faults |
| `tamfs <disk> mount [--allow-other] <dir>` | Linux only: shows the file system read-only in the folder `dir` until it is unmounted |

```
> tamfs --passphrase-file pass.txt D:\rescue\disk.img ls /home/testuser
Fotos/
Brief.txt 2048
2 entries
> tamfs --passphrase-file pass.txt D:\rescue\disk.img get /home/testuser D:\rescue
copied 214 files in 6 directories, 81234567 bytes, to D:\rescue\testuser
```

- Paths are those of TamXOs, with slashes, `..` taken as text.
- Names on TamFS may hold characters that Windows refuses, such as `:`
  or `?`, or end in a dot or a space; `get` writes them with `_` instead
  and lists each one as `renamed for this system: …`.
- When TamXOs stopped in the middle of a change, its journal may hold the
  newest change; `tamfs` lays it over the disk in memory, as a mount
  would, and `info` says `its newest record replayed in memory`.
- Exit codes: 0 when all went well, 1 when `check` found faults, 2 for
  any error.

## Mounting it on Linux

`mount` shows the whole file system in an empty folder, so that any
program can read it: a file manager, `cp -r`, `grep`. It speaks the
Linux kernel's FUSE protocol on `/dev/fuse` itself (ADR 0060) and
stays in the foreground until the folder is unmounted:

```
$ mkdir ~/rescue
$ tamfs disk.img mount ~/rescue
passphrase of the disk:
tamfs: mounted read-only at /home/testuser/rescue; unmount with fusermount3 -u /home/testuser/rescue or umount /home/testuser/rescue
```

In a second terminal the files are there; `fusermount3 -u ~/rescue`
ends it, and `tamfs` returns.

- **Who may mount**: root mounts directly; any other user needs
  `fusermount3` (or `fusermount`), which comes with the package `fuse3`
  and is installed on most desktops. A drive such as `/dev/sdb` needs
  read access for the user, or `sudo`.
- **Who may look**: only the user who mounted, as with every FUSE
  mount. `--allow-other` lets everybody in; for a user other than root
  it needs `user_allow_other` in `/etc/fuse.conf`.
- **What it shows**: every file and directory with its size; everything
  belongs to the user who mounted, the permission bits are TamFS's
  owner bits for that user and its others' bits for everybody else,
  without write bits; the times are 0 (1970), since TamFS keeps none
  that mean a date. `df` shows the size and the free blocks; what a user may take leaves out
  the blocks TamXOs keeps for admins ([disk.md](disk.md#the-admins-share)).
- **Read only**: writing, deleting or renaming answers `Read-only file
  system`.
- Windows has no FUSE; there `mount` says so, and `ls`, `cat` and `get`
  do the work.
