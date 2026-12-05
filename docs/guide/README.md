# TamXOs user guide

This guide is for people who use TamXOs: log in, work in the shell, keep
files and manage users. To get TamXOs onto a PC, start with the
[introduction](../intro/README.md). It does not explain how TamXOs is built; for that
see the [language manual](../language/overview.md), the
[course](../course/README.md) and [CONTRIBUTING.md](../../CONTRIBUTING.md). Where the guide and the
system disagree, the system is right.

## Pages

| Page | Content |
| --- | --- |
| [login.md](login.md) | SSH with keys and passwords, one command over SSH, the desktop in the browser and over HTTPS, the native viewer, the host key, the second instance `tamxos-next` |
| [desktop.md](desktop.md) | the terminal window, moving and resizing it, program windows, the local screen with its login and keyboard layout, the shared desktop session and `logout` |
| [shell.md](shell.md) | every shell command with its arguments, an example and its errors; programs as processes with `start`, `ps`, `kill`, `log` and `top` |
| [editor.md](editor.md) | the editor `Edit`: the tree, tabs, keys and mouse, the colours, check, run and test with the problems and the debug console, the terminal pane |
| [filemanager.md](filemanager.md) | the file manager `Files`: two panes over `/`, `/boot`, `/mnt` and the home, its keys and mouse, copies with progress, properties, bookmarks |
| [programs.md](programs.md) | the viewer `View` for texts and BMP, PPM and PGM pictures, the calculator `Calc`, the clock `Clock` with its stopwatch, and where the chat and the video player went |
| [guests.md](guests.md) | the hypervisor's Linux guests: the guest's files and their upload, `vm start` with memory, disk, network and shared memory, the connector (`vm ask`, `vm stream`), handing devices over with `pci` and `iommu`, the graphics card's guest, what to do when something fails |
| [users.md](users.md) | users and roles, homes, `/etc/users`, passwords and `passwd`, keys in `~/.ssh/authorized_keys`, the TLS certificate in `/etc/tls`, what admins may do, the `.env` values |
| [files.md](files.md) | TamFS 3: directories, paths, permission bits, `scp` and `sftp`, limits, the upgrade from TamFS 1 |
| [disk.md](disk.md) | the encrypted disk: when it is chosen, `TAMXOS_DISK_PASSPHRASE`, the boot prompt, `disk`, `disk check`, `encrypt`, `diskpass`, what is protected, the journal and power loss, the partitions and the EFI system partition, the SATA and NVMe disks, `disks` and `install-disk` |
| [install.md](install.md) | from the sources to a PC: supported hardware and disks, building, the stick, trying, installing on a whole disk or next to Linux, updating, removing, fixes |
| [pi.md](pi.md) | TamXOs on the Raspberry Pi 4 family (Pi 4 Model B and Pi 400): what you need, the download, writing the card with Raspberry Pi Imager, balenaEtcher or dd, the first start without a password, users, remote access, the serial console, updates, building the card yourself, fixes |
| [stick.md](stick.md) | the live and the persistent stick for a real PC: building and writing it, booting from it, the first start, the `stick` command, `BOOTLOG.TXT` |
| [dualboot.md](dualboot.md) | TamXOs next to Linux or Windows on an MBR or a GPT disk: `parts`, `ext4 info` or `ntfs info`, `shrink`, `install-part`, the GRUB or firmware entry, what TamXOs touches |
| [host-tool.md](host-tool.md) | `tamfs` on Windows or Linux: building it, a disk image or a drive, the passphrase of an encrypted disk, `info`, `ls`, `cat`, `get`, `check`, and `mount` through FUSE on Linux |

## Where TamXOs runs

TamXOs runs as a Docker container on a server; QEMU is the machine. The
container forwards five ports, and QEMU shows the machine's own screen on
a sixth that only the server itself can reach. The project's development
runs in `tamxos-next`; the ports of `tamxos` are those of the Compose
file, and `tamxos-arm` runs the ARM kernel in QEMU's `virt` machine only
while tests run. Since M40 only SSH listens until `access` opens the other ways
([shell.md](shell.md#access-way-onoff--admins)).

| Service | `tamxos` | `tamxos-next` | `tamxos-arm` |
| --- | --- | --- | --- |
| SSH, `scp`, `sftp` | 2222 | 2223 | 2224 |
| desktop in the browser | 8080 | 8081 | 8082 |
| desktop over HTTPS (TLS 1.3) | 8444 | 8445 | 8446 |
| native viewer `tamxos-view` | 5900 | 5901 | 5902 |
| TCP and UDP echo | 7007 | 7008 | 7009 |
| local screen (VNC, server only) | 5910 | 5911 | 5912 |

Each instance has its own disk, so users, passwords and files of one are
not seen by the other.

## A first session

```
ssh -p 2222 tam@<host>
```

```
TamXOs shell. Type help.
tamxos:/# whoami
tam
tamxos:/# pwd
/
tamxos:/# ls -l
drwxr-x tam                    192 course
drwxr-x system                 128 etc
drwxr-x system                  64 home
-rw-r-- tam                      8 note.txt
4 entries
tamxos:/# exit
bye
```

Replace `<host>` with the name or address of the server. `tam` is the first
admin and exists on every installation; other users get their names from an
admin ([users.md](users.md)). The listing shows what lies on your disk, so
yours differs.

## Words used in this guide

- **user**: a name in `/etc/users` with a number, a role, a home directory
  and a password or none.
- **admin**: a user with the role `admin`; admins pass every permission
  check and may use the commands marked "admins".
- **home**: the directory a session starts in, `/` for `tam`,
  `/home/<name>` for everybody else.
- **the system**: user number 0, the owner of `/etc` and `/home`; nobody
  logs in as the system.
