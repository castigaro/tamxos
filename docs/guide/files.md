# Files and directories

TamXOs keeps its files on its own disk in its own file system, TamFS 3:
directories, an owner and permission bits for every file and directory,
files of up to 64 GiB, and a journal. This page describes it from the
user's side; encryption and the journal are in [disk.md](disk.md), the
on-disk format is in [tamfs.md](../kernel/tamfs.md).

## The tree

| Path | Owner | Content |
| --- | --- | --- |
| `/` | `tam` | the root and the home of `tam`: the sources, `tamxos.toml` and the images that `build` writes |
| `/etc` | system | `users` ([users.md](users.md#users)) and `ssh/host_key` |
| `/home` | system | the homes, one per user except `tam`; the first `useradd` creates it |
| `/home/<name>` | the user | the user's own files |
| `/boot` | – | the EFI system partition in FAT32 with the UEFI loader, readable by everybody, changed by admins ([shell.md](shell.md#the-efi-system-partition-boot)); since M19 |

Each instance has its own disk, so `tamxos` and `tamxos-next` hold
different files ([login.md](login.md#the-second-instance-tamxos-next)).

## Paths

- Components are separated by `/`. A path that starts with `/` is
  absolute; any other path is relative.
- In the shell a relative path starts at the working directory, in `scp`
  and `sftp` at your home. `~` and `~/…` start at your home in the shell
  and in `scp`.
- `.` is the directory itself and `..` its parent; `..` at the root stays
  at the root. Neither can be a name.
- A name has 1 to 58 bytes and may hold any byte except `/` and the zero
  byte. Names are case-sensitive. The shell splits arguments at spaces, so
  names with spaces are awkward there.
- A whole path has at most 254 bytes after it has been resolved against
  the working directory or the home.

Directories hold no `.` and `..` entries, and `ls -l` does not show them.

## Permissions

Every file and directory has an owner and six permission bits, written as
two octal digits: the first for the owner, the second for everybody else.

| Digit | File | Directory |
| --- | --- | --- |
| 4 | read the content | list the entries |
| 2 | change the content | create, delete and rename entries |
| 1 | – | search: reach the entries by name |

So `64` is `rw-r--` (the owner reads and writes, the others read), `60` is
`rw----` and `75` is `rwxr-x`. `ls -l` prints the bits as these letters,
behind `d` for a directory or `-` for a file.

- A new file belongs to the user who creates it with the bits `64`, a new
  directory with `75`. `write`, `scp` and `sftp` create missing
  directories on the way the same way.
- The owner gets the owner bits only, even when the second digit allows
  more. Everybody else gets the second digit.
- The system and admins pass every check.
- `chmod` changes the bits; only the owner and admins may. `chown` gives a
  file or directory to another user; only admins may.

What each action needs:

| Action | Needs |
| --- | --- |
| read a file: `cat`, `hexdump`, download, the compiler's sources | read on the file |
| change a file: `write`, an upload over it | write on the file |
| create, delete or rename an entry: `write` of a new file, `mkdir`, `rm`, `rmdir`, `mv`, an upload of a new file | write on the directory that holds it |
| list a directory: `ls -l`, `sftp ls` | read on the directory |
| reach anything below a directory, `cd` into it | search on every directory along the path |

`ls` without `-l` shows only the files you may read in directories you may
list. Deleting a file needs write on its directory, not on the file.

The file system checks all of this itself, for the user of the session, so
every way in – the shell, `scp`, `sftp`, the desktop terminal and the
compiler commands – obeys the same rules. SFTP clients see every file as
`0644` and every directory as `0755` with zero times, and their `chmod`
succeeds without changing anything; use `chmod` in the shell.

## Copying files

`scp` and `sftp` work with their defaults; both use TamXOs's SFTP server.
`scp -O` uses the classic scp protocol instead. Paths on TamXOs are
relative to your home.

```
scp -P 2222 report.txt bob@<host>:
scp -P 2222 report.txt bob@<host>:notes/report.txt
scp -P 2222 bob@<host>:notes/report.txt .
scp -P 2222 -r project bob@<host>:
scp -P 2222 tam@<host>:/etc/users users.txt
```

The first line copies into `/home/bob`, the second into
`/home/bob/notes/`, creating `notes` when it is missing. The last one works
for admins only; anybody else is refused.

- An upload over an existing file needs write permission on it, an upload
  of a new file write permission on the directory. The classic protocol
  reports a refusal as `scp: <path>: permission denied`; SFTP answers with
  the status `Permission denied`.
- `scp -O` uploads files and trees (`-r`, up to 8 levels deep) but
  downloads single files only. The default `scp` copies trees in both
  directions.

`sftp` starts in your home:

```
sftp -P 2222 bob@<host>
sftp> pwd
Remote working directory: /home/bob
sftp> mkdir notes
sftp> put report.txt notes/report.txt
sftp> ls -l notes
```

It knows `ls`, `cd`, `pwd`, `get`, `put`, `mkdir`, `rmdir`, `rm` and
`rename`. TamFS has no symbolic links.

## Limits

| What | Limit |
| --- | --- |
| block | 4 KiB |
| name | 1 to 58 bytes |
| path | 254 bytes after resolving |
| file | 64 GiB, stored in at most 349 contiguous pieces; a file that is split into more pieces cannot grow (`no space left`) |
| files and directories | no fixed number; the table of them grows with the disk's use |
| file system | 4294967295 blocks (16 TiB) |
| disk of the container | 256 MiB when the container creates it (since M19): the 4 MiB boot area, 55040 blocks of 4 KiB for TamFS and the 36 MiB ESP at the end; encryption takes 1.6 % of the TamFS blocks. A disk created before M19 has 64 MiB (15358 blocks, 256 of them for the journal) and grows by the ESP at its migration ([disk.md](disk.md#partitions-and-the-efi-system-partition)) |
| `cat` | 64 KiB of output; `hexdump` 256 bytes |
| `scp -O` | trees of up to 8 levels when uploading, single files when downloading |
| SFTP | 256 entries per directory listing, 8 open files or directories per session |

`df` shows the free and used blocks of the disk.

Every change reaches the disk before the command answers. The journal
keeps the file system consistent when the machine crashes or the
container stops in the middle of a write; [disk.md](disk.md#the-journal-and-power-loss)
says what survives.

## The upgrade from TamFS 1

Kernels before M16 kept a flat file system, TamFS 1: up to 256 files of up
to 4 MiB, names with slashes but no directories, no owners. The first boot
of an M16 kernel converts such a disk in place, and the serial console
(`docker logs tamxos`) reports it:

```
fs: upgraded TamFS 1 to 2 (212 files, 31 directories)
```

- The data stays where it is. Only the bookkeeping is written anew, into
  free blocks, and the disk switches to TamFS 2 when all of it is written.
  A crash before the switch leaves a TamFS 1 disk that the next boot
  upgrades again.
- Every old name with slashes becomes a path: `kernel/net/tcp.tmxl` becomes
  the file `tcp.tmxl` in the directories `kernel` and `kernel/net`.
- Everything belongs to `tam` afterwards, files with the bits `64`,
  directories with `75`.
- A component `.` or `..` of an old name gets a leading `_`. A file whose
  name is also needed as a directory (`a` beside `a/b`) gets a `~`
  appended.

The same boot then gives the disk a journal and makes it TamFS 3
([disk.md](disk.md#the-journal-and-power-loss)).

When the upgrade cannot work, TamXOs leaves the TamFS 1 disk as it was,
does not format it and runs without a file system (`kernel: file system
unknown`). The console names the reason:

```
fs: cannot upgrade TamFS 1 to 2: 9 free blocks needed, 3 free
fs: cannot upgrade TamFS 1 to 2: <name> lies in 400 pieces, at most 349 fit
fs: upgrade of TamFS 1 to 2 failed, the disk is unchanged
```

A kernel from before M16 can still use such a disk, for example to
delete files and make room.

**Warning:** a kernel from before M16 does not know TamFS 2, and one
from before M17 does not know TamFS 3. Such a kernel cannot mount an
upgraded disk, formats it and loses every file. Never boot an older
kernel on an upgraded disk: do not deploy an older bootstrap image to
that instance, and do not `install` an older image. Before the first boot
of a new milestone on a disk you care about, copy its files off with
`scp`.
