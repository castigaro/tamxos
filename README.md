*Deutsche Fassung: [docs/de/README.md](docs/de/README.md)*

<p align="center"><img src="docs/assets/logo.svg" width="288" alt="TamXOs"></p>

# TamXOs

TamXOs is an operating system built from scratch: its own kernel, its
own systems language (TamXL, `.tmxl` files), its own assembler and
machine-code encoder, its own bootloader. The only external pieces are Rust
for the seed compiler, Docker and QEMU as the machine, SeaBIOS and OVMF as
firmware and a browser as the remote-desktop client.

The X in the names stands for cross, as in cross-platform or cross
compiler: TamXOs is a cross operating system, and TamXL, the TamX
Language, the language it is written in. It runs on x86-64 PCs and on
the Raspberry Pi 4 family (Pi 4 Model B and Pi 400, aarch64; on real
hardware tested so far only on the Pi 400), and each builds the images
of both byte for byte as the seed compiler does.

It ships as a Docker container that boots the kernel in QEMU, and it
installs on a PC from a USB stick, alone or next to Linux or Windows,
and on a Pi of the Pi 4 family from an SD card ([docs/guide/pi.md](docs/guide/pi.md)).
Each release carries ready images for both, `tamxos-pi4-sd.zip` and
`tamxos-pc-stick.zip`, which Raspberry Pi Imager, balenaEtcher, Rufus or
`dd` write; they hold no keys and no password, and TamXOs takes the
whole card at its first start.
Remote access is the kernel's own job: an SSH-compatible server and a
browser desktop over HTTP and WebSocket run on the kernel's own network
stack.

## What TamXOs can do

TamXOs runs in a Docker container, on PCs, alone or next to Linux and
Windows, and on the Raspberry Pi 4 family with the Pi 400's keyboard, USB, Ethernet
and a USB sound card. In short:

- **Kernel in TamXL** with interrupts, paging over all RAM, a frame table
  sized from the machine with a reserve for the system (`mem`), memory
  for programs charged when asked for and filled on first use, a sealed
  swap file beside the RAM, caches sized from the RAM that go back
  under pressure, memory programs share, screens up to 4K, PCI, ACPI,
  APICs,
  HPET and MSI-X on QEMU's q35 and on real PCs, memory above 4 GiB,
  `reboot` and `poweroff`.
- **Its own network stack** over virtio-net, Intel e1000/e1000e/igb and
  Realtek RTL8111/8168/8125: Ethernet, ARP, IPv4, ICMP, UDP, TCP, DHCP.
- **SSH server** on port 22 (2222 in the container) with public keys and passwords, four
  sessions at a time, `scp`, `scp -r` and `sftp`.
- **Desktop** with a terminal window in the browser (HTTP on port 80,
  HTTPS with TLS 1.3 on 443; 8080 and 8444 in the container), in the
  native viewer `clients/native` (5900)
  and on the machine's own screen with a PS/2 or USB keyboard and
  mouse; one shared session with a login.
- **Remote access by choice**: SSH, the web desktop and the viewer listen
  only as `/etc/access` and the `access` command say; a stick opens none
  without a password, and an install from it asks which to open,
  recommending SSH.
- **TamFS 3**: directories, owners, permission bits, a journal and an
  encrypted volume (ChaCha20-Poly1305) unlocked at boot; users with
  roles and PBKDF2 passwords in `/etc/users`, and a share of the disk
  kept for admins.
- **Boot** through the BIOS and UEFI from the same GPT disk with the
  project's own stage 1, stage 2 and `BOOTX64.EFI`; virtio, AHCI, NVMe
  and USB disks; `install-disk` clones the system onto another disk.
- **The live stick** boots a PC without touching its disks or leaving
  anything on itself – the session lives in RAM unless the stick was
  written `--persistent` or `stick persist` keeps it – and the
  partition tools install TamXOs next to Linux or Windows: ext4 and
  NTFS are checked and shrunk in place, GRUB or the firmware boots
  both ([docs/guide/dualboot.md](docs/guide/dualboot.md)).
- **Mounts** read ext2/3/4, NTFS (compressed files too) and exFAT and
  write ext4, NTFS, exFAT and FAT32 under `/mnt`.
- **Self-hosting**: the TamXL compiler written in TamXL runs on TamXOs
  (`build tamxos.toml`), makes the same image as the Rust seed byte for
  byte and installs it (`install tamxos.img`); `run` and `test` run
  programs and the kernel's tests on TamXOs.
- **Hardening**: non-executable data, read-only code, fuzz tests of the
  network, the web server and SSH.
- **Desktop with windows**: shell windows with scrollback, a start
  screen with the logo and the login dialog, and programs as processes
  (`start`, `ps`, `kill`, `top`, `log`) in time slices with their own
  memory, services through `sys.call` and windows of their own
  ([docs/roadmap2.md](docs/roadmap2.md)).
- **A toolkit and a file manager**: `lib/ui/` draws lists, fields,
  menus and dialogs with the kernel's font into a program's window, and
  `Files` is a two-pane manager over `/`, `/boot`, the mounts and the
  home ([docs/guide/filemanager.md](docs/guide/filemanager.md)).
- **An editor**: `Edit` writes TamXL programs on TamXOs with a tree,
  tabs, undo, the compiler's colours, check, run and test with the
  fault's line, and a terminal pane
  ([docs/guide/editor.md](docs/guide/editor.md)).
- **A viewer, a calculator and a clock**: `View` shows texts and BMP,
  PPM and PGM pictures, `Calc` counts in decimals without floats,
  `Clock` shows the time, the zone and a stopwatch
  ([docs/guide/programs.md](docs/guide/programs.md)).
- **Several cores**: every core schedules programs and their threads,
  and the kernel moves onto the cores part by part: the type checker's
  domains say which data each part reaches; the compiler builds on a
  core of its own, the file system with the disks serves programs'
  file calls on their own cores, any core drives the network, its
  cards and TLS, so transfers keep their pace while every core runs
  programs, and the desktop draws program windows on their cores and
  reads the keyboard and the mouse on any core.
- **Floating point**: programs compute with `f64` and `f32` as in C and
  Rust, the two compilers fold alike, the kernel keeps every program's
  SSE state, and `lib/math.tmxl` brings the functions of C's `math.h`
  ([docs/language/types.md](docs/language/types.md#floating-point)).
- **Programs for games**: raw keys, the raw mouse and a sound kit in
  `lib/audio/` (a mixer and an FM synthesizer) let programs react to
  every key and play sound.
- **Network for programs**: programs listen, connect and talk TCP over
  IPv4 without waiting, two on one machine over 127.0.0.1, with sockets
  of their own that close at their end
  ([docs/guide/programs.md](docs/guide/programs.md)).
- **Sound** through a driver of TamXOs' own for Intel HD Audio.
- **A hypervisor of its own** on VT-x with EPT and the IOMMU: `vm` runs
  Linux guests with virtio disks, network and vsock, hands them real
  devices such as a graphics card, forwards ports into them, and
  programs talk to a guest through `lib/guest.tmxl` (ADR 0081). The
  small guest `linux` comes from `docker/guest/`; the program Guests
  brings further guest sets from a stick.
- **Shortcuts on the desktop** with icons, a menu and a grid, and a
  phone mode that fits the desktop to a phone's screen.
- **A guided install**: the program Install on the stick sets TamXOs
  up on a PC step by step.
- **Tools and docs**: `tools/tamfs` reads a TamXOs disk on Windows or
  Linux and mounts it read-only on Linux through FUSE; the [introduction](docs/intro/README.md), the
  [user guide](docs/guide/README.md), the language manual
  `docs/language/`, the course `docs/course/` and its sequel for the
  advanced, `docs/advanced/`, exist in English and German (`docs/de/`).

The roadmaps, [docs/roadmap.md](docs/roadmap.md) to
[docs/roadmap8.md](docs/roadmap8.md), record how TamXOs got there, one
milestone at a time.

TamXOs ships only what an operating system needs (ADR 0114). Games and
apps beyond it, such as the chat with a language model and the video
player with the graphics card guest they use, live in the repository
`tamxos-apps`; each has a page that says what it needs and how to
install it.

## Build

The seed compiler needs Rust 1.98 or newer and nothing else. The SSH host
key, the login keys and the password hash come from an untracked `.env`;
create it once with `scripts/init-env.ps1` (or copy `.env.example`). They
reach the kernel at boot and never enter the image.

Login: the users live in `/etc/users` on the TamXOs disk; the first boot
creates it with the admin `tam`, whose home is `/` (an install from the
stick names its admin itself). The Ed25519 keys in
`TAMXOS_AUTHORIZED_KEY` (several, separated by spaces) log in as `tam`, and
every user may log in with the `ssh-ed25519` lines of
`~/.ssh/authorized_keys` in the own home, so a new key is added with
`scp -O ~/.ssh/id_ed25519.pub tam@<host>:.ssh/authorized_keys` (merge it
into an existing file first). `TAMXOS_PASSWORD` holds the PBKDF2 hash
string of `tam`'s password (`scripts/init-env.ps1 -Password <text>`) or `*`
for none (`-KeyOnly`). It only seeds `/etc/users` when TamXOs creates the
file; afterwards `passwd` in the shell changes passwords, and admins add
users with `useradd` ([docs/guide/users.md](docs/guide/users.md)). The
desktop needs a user with a password.

```
cd seed
cargo test
cargo run --release -- build ../tamxos.toml
```

This writes `build/tamxos.img` (raw disk image), `build/tamxos.efi` (the
UEFI loader with the kernel), `build/tamxos.map` (symbol map) and
`build/tamxos.lst` (listing).

## Run

The container needs no Rust. It boots a bootstrap image, built by the seed
and published as the asset of a GitHub release tagged `bootstrap-…`, with
KVM, and hands the `.env` to the kernel as QEMU's firmware configuration
file `opt/tamxos/keys`. `scripts/deploy.ps1` copies the tree, the bootstrap
image and the `.env` to the Docker host, starts the container, uploads the
sources to TamXOs, lets it build and install its own kernel and restarts
it, so the running kernel is the one TamXOs built (ADR 0021):

```
scripts/bootstrap.ps1
scripts/deploy.ps1 -Bootstrap build/bootstrap/tamxos.img
```

The first line has the seed build `build/bootstrap/tamxos.img`. Without
`-Bootstrap` the deploy script downloads the newest bootstrap release with
`gh`; `scripts/bootstrap.ps1 -Publish` creates one. The image carries no
keys, so the same image serves every installation. `scripts/smoke.ps1`
checks the boot markers.

`scripts/site.env` (a copy of `scripts/site.env.example`) names the
Docker host and the trees. Two instances can run there: every script
targets `tamxos-next` (ports 2223, 8081, 8445 and 5901), where a new
round runs first, unless it gets `-Instance ""` for `tamxos` (2222,
8080, 8444 and 5900).

## Layout

See [CONTRIBUTING.md](CONTRIBUTING.md) for the directory layout, the project rules, building and testing,
`docs/guide/README.md` for using TamXOs and `docs/language/overview.md`
for the language.

## License

TamXOs is free software under the GNU General Public License, version 3
or (at your option) any later version; see [LICENSE](LICENSE). The
license covers the code, the docs and the course alike, except for the
parts below. Whoever passes on TamXOs or a changed version of it passes
on its source under the same license.

What programs build on is MIT instead, so that programs under any
license can use it: `lib/` and the examples and solutions of the course
and of the series for the advanced; see [LICENSE-MIT](LICENSE-MIT) and
ADR 0115.

Copyright © 2026 The TamXOs Authors.
