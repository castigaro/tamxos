# Working on TamXOs

TamXOs is an operating system written from scratch in its own
language (TamXL, spoken "TamX Language", `.tmxl` files; its compiler is
`tamxlc`); the X stands for cross, as in cross-platform. This page holds the rules of the repository, its layout, how
to build, test and deploy it, and the invariants that a change elsewhere
can break. Each subsystem has a design page; [docs/kernel/index.md](docs/kernel/index.md)
lists them with their files and tests.

## Rules

- **Language:** code, identifiers, keywords, comments, commit messages,
  PR and issue texts and the ADRs under `docs/decisions/` are English.
  Every other page under `docs/`, this page and the README are written in
  English first and have a German counterpart under `docs/de/` with the
  same relative path (the README as `docs/de/README.md`, this page as
  `docs/de/CONTRIBUTING.md`); a change to one side is a change to both.
- **From scratch:** the only external toolchain is Rust for the seed
  compiler under `seed/`, std only, no crates. No bootloader, assembler,
  linker, libc or runtime from outside. Allowed runtime pieces: Docker,
  QEMU, SeaBIOS, OVMF (UEFI firmware for QEMU, ADR 0022), the browser
  (as the desktop client runtime) and guest systems that the hypervisor
  runs (a Linux with a vendor's driver and firmware, ADR 0081), built
  outside the repository, and the Raspberry Pi's boot firmware and
  bootloader at pinned releases, fetched by `scripts/pi-firmware.ps1`
  and `scripts/pi-eeprom.ps1` and never in the repository (ADR 0139,
  ADR 0141), though the Pi's downloadable card image carries the boot
  firmware with its licence (ADR 0147), and the patch of the Pi's
  Bluetooth chip at a pinned release, fetched by
  `scripts/pi-firmware.ps1`, never in the repository, which the card
  carries with its licence for the chip it belongs to (ADR 0160);
  foreign drivers run only inside such guests. Node runs the tests of the VS Code extension and of the
  seed's `wasm32` target (ADR 0158).
  Undocumented hardware of a vendor may be learned from Linux's sources,
  never copied, and the design page names them (ADR 0119).
- **Novelty lives in the type checker**, never in the code generator: a
  language feature is a rule of the checker and a lowering onto the
  emitters' operations (ADR 0129). A new emitter operation comes only
  where a feature cannot be lowered onto the existing ones, or with the
  optimizer, and always in both emitters of both compilers.
- **Features come complete.** The language grows by the rounds of
  roadmap 9 (ADR 0155), not by counting call sites: a feature enters both
  compilers in one round, at the level of the common systems languages
  (C, Rust, Go, Zig), with its tests, its bytes in `gen_test` and
  `gen_a64_test` and its pages of the language manual; its ADR names
  what it leaves out and why. Code that does not use a new feature
  compiles to the same bytes as before, the optimizer's rounds excepted.
  A feature outside roadmap 9 comes by the user's decision.
- **No implicit allocation.** The language never allocates implicitly.
  Generated code uses SSE only for `f64` and `f32`, only `xmm0` and `xmm1`
  and only within one operation, on AArch64 only d0, d1, s0 and s1, an
  `f64` also between operations of straight-line code but never across
  a label, branch or call (ADR 0145); a manifest build refuses floating
  point, so the kernel and its interrupt stubs never touch SSE (ADR
  0111).
- **File names:** none is a Windows device name (`con`, `prn`, `aux`,
  `nul`, `com1` to `com9`, `lpt1` to `lpt9`), with or without an
  extension; Windows refuses to copy such a file.
- **Line endings:** LF; `*.ps1` and `*.cmd` CRLF with UTF-8 BOM
  (`.gitattributes` enforces it).
- **Git:** work on branches, PR to `main`, merge commits (no squash, no
  rebase). Commit messages: a short English subject line, the body says
  why.
- **Version:** `VERSION` in `kernel/main.tmxl`, with `SHELL_VERSION` in
  `kernel/shell.tmxl` and `DESKTOP_VERSION` in `kernel/desktop.tmxl`
  alike; the middle number goes up with a round that adds features, the
  last with one that only fixes (the first became 1 with the names and
  the first public release, ADR 0112). Scripts read it from
  `kernel/main.tmxl`.
- **Version numbers in texts get fewer:** ideally a version number
  stands in one place, the constants above. Docs, comments, tests and
  scripts name a version only where something really depends on it,
  such as a program that "needs TamXOs 1.4.0 or later". A change adds
  no others and drops the ones in the text it rewrites.
- **Decisions** go to `docs/decisions/` as short ADRs. `docs/roadmap.md`
  and its successors change when a milestone changes.
- **Docs stay current in both languages** with every round: the user
  guide (`docs/guide/`, with `install.md`), the introduction, the design
  pages and the roadmap. The course (`docs/course/`, eighteen lessons)
  and the series for the advanced (`docs/advanced/`, threads and domains)
  are complete: no new lessons or videos. A change that breaks or
  contradicts them is still fixed there, and a new language feature is
  specified in the language manual (`docs/language/`) and named in the
  overview of the advanced series. The course's examples and solutions
  keep compiling with the results the lessons state; the programs of the
  series for the advanced give the same result under
  `tamxlc run --restricted` (one thread, since every service answers 0)
  and under `start`.
- **Code comments:** one factual sentence. None in publicly served files
  (the web client's HTML, CSS and JavaScript).
- **No personal data:** no real names, host names, addresses of a home
  network or machine paths in the repository; environment values live in
  the untracked `scripts/site.env` and `.env`.
- **License:** TamXOs is GPL-3.0-or-later (`LICENSE`); `lib/` and the
  examples and solutions of the course and of the series for the
  advanced are MIT (`LICENSE-MIT`), so that programs under any license
  can use them (ADR 0115). Code copied from an MIT part into the system
  becomes GPL; code of the system goes into an MIT part only by the
  user's decision, and no foreign code enters either part.

## Layout

- `seed/` – the seed compiler `tamxlc` in Rust: x86 encoder, AArch64
  encoder (`seed/src/a64/`, M86), assembler for both, TamXL front end,
  code generator (a lowering and an emitter per target in
  `seed/src/lang/codegen/`, ADR 0129), image writer, the writers of
  the stick and of the Pi's SD card (`seed/src/stick.rs`,
  `seed/src/sdcard.rs`), the QEMU harness of `tamxlc run --target aarch64` (`seed/src/qemu.rs`), and
  the WebAssembly emitter and module writer for programs in a browser
  (`seed/src/lang/codegen/wasm.rs`, `seed/src/wasm/`, ADR 0158).
  `cargo test` runs everything without QEMU.
- `boot/` – stage 1 (MBR), stage 2 and the UEFI loader `uefi.asm` in the
  project's own assembler dialect, and the aarch64 loader `a64.asm` in
  its AArch64 dialect (M88a).
- `kernel/` – the operating system in TamXL; `kernel/tamxl/` is the
  compiler written in TamXL (M6b), a port of the seed on static arenas;
  `kernel/tests/` and the `tests/` folders beside the subsystems hold the
  host tests, `kernel/tests/data/` their fixtures; `kernel/arch/x86/`
  holds the x86 layer (descriptor tables, interrupts and APICs, timers,
  PS/2, CMOS, ACPI, PCI's ports, the reset, the EFI runtime, fw_cfg, the
  saved registers and the interrupt frame, the MMU's control, port I/O)
  with its provider `arch.tmxl`, the switch to processes, the gates and
  the calls into the run area in `switch.tmxl`, the start of the cores in
  `cores.tmxl`, the provider `kernel.tmxl` that adds both, the x86 steps
  of the boot in `boot.tmxl`, the kernel's root `root.tmxl` and its host
  tests in `tests/`; `kernel/arch/test/arch.tmxl` holds the stand-ins for
  host tests and `kernel/arch/test/boot.tmxl` those of the boot steps (M85,
  ADR 0120, ADR 0122 to ADR 0124, ADR 0126); `kernel/arch/a64/` holds the
  aarch64 layer (the PL011, the core word, the MMU and the entry format
  in `pte.tmxl`, the vectors, the GIC, the generic timer, PSCI, the
  contexts, the PL031, the PCIe host bridge's I/O window in `pio.tmxl`,
  fw_cfg, the Pi's mailbox in `mbox.tmxl` and what aarch64 lacks), the
  switch and the cores with the provider `kernel.tmxl`, the aarch64 steps
  of the boot in `boot.tmxl` with the host bridge, the Pi's PCIe bridge
  of `pcie.tmxl` and the screens of ramfb and of the Pi's firmware, the root `root.tmxl` of the ARM kernel
  for QEMU's `virt`, which `tamxos-arm.toml` names, and `root_pi.tmxl`
  for the Raspberry Pi 400, which `tamxos-pi.toml` names, each with its
  board's `KERNEL_LOAD` (`load_virt.tmxl`, `load_pi.tmxl`) (M88a, M89a,
  M90a, M91a, ADR 0132, ADR 0135, ADR 0138, ADR 0139); `kernel/virt/`
  holds the
  hypervisor (VMX, EPT, the exits, the guests' devices and memory, the
  guests' services in `vmsys.tmxl`, the desktop through a guest, the
  IOMMU, the machine's virtualization features, the records of
  `guest.tmxl`) with its shell commands `vm`, `virt` and `iommu`, its
  provider `hyp.tmxl`, `none.tmxl` for no hypervisor and its host tests
  in `tests/` (M85d, ADR 0125, ADR 0126); `kernel/bt/` holds the
  domain `bt`, Bluetooth's stack behind a transport, with H4 over the
  Pi's PL011 or a USB adapter's transfers (`usb.tmxl`, whose class
  driver is `kernel/usb/bthci.tmxl`, the rings between them in
  `usbring.tmxl`), HCI, pairing, L2CAP, SDP and HID, and
  `kernel/btcore.tmxl` its part on the first core; `kernel/pad.tmxl` is
  the gamepads' layer for programs and `kernel/hidpad.tmxl` reads a
  gamepad's HID reports, both independent of Bluetooth (M125, ADR 0159,
  ADR 0161, ADR 0162, ADR 0163).
- `lib/` – the program library that the kernel embeds and serves to
  `use "/lib/..."` when the disk has no copy: `sys.tmxl` (the services
  behind `sys.call`, M34), `ui/` (the toolkit: `ui.tmxl`, `keys.tmxl`,
  `widgets.tmxl`, `utf8.tmxl`), `tamxl/lexer.tmxl` (the copy of the
  compiler's lexer that the editor colours with), `alloc.tmxl` (blocks
  from a grant), `thread.tmxl` (the lock behind `locked` and `enter`, a
  channel, `par_for`), `guest.tmxl` (asking a guest), `audio/` (the mixer
  `mix.tmxl` and the FM synthesizer `opl.tmxl`) and `math.tmxl` (the
  functions of C99's `math.h` for `f64` and `f32`). A `use` path with a
  leading slash starts at the disk's root on TamXOs and at the working
  directory under `tamxlc`.
- `programs/` – programs for `start`. Embedded in the kernel and started
  from desktop icons: `files/` (file manager), `edit/` (editor),
  `view/`, `calc/`, `clock/`, on a stick `install/` (the installer)
  and `guests/` (guest sets from the stick), and on a board with a
  Bluetooth chip `bluetooth/`. Started from the disk:
  `hello`, `pixels`, `keys`, `fm`, `mouse`, `floats`, `par`, `ask`,
  `stream`, `tone`, `fingers`, `pad` (gamepads), `pingpong` (TCP
  between programs) and the
  load programs of the tests. The upload
  scripts copy every directory under `programs/`, its `*.tmxl` and the
  pictures for shortcuts (`*.ppm`). Games and apps beyond the system,
  such as the chat and the video player, live in the repository
  `tamxos-apps` (ADR 0114).
- `docs/` – introduction (`docs/intro/`), user guide (`docs/guide/`,
  `install.md` for a real PC), language manual (`docs/language/`),
  course (`docs/course/`), series for the advanced (`docs/advanced/`),
  boot protocol, design pages (`docs/kernel/`), decisions
  (`docs/decisions/`) and the roadmaps (`docs/roadmap.md` up to M30,
  `roadmap2.md` M31 to M37, `roadmap3.md` M38 to M46, `roadmap4.md` M47
  to M56, `roadmap5.md` M57 to M66, `roadmap6.md` M67 to M75,
  `roadmap7.md` M76 to M83, `roadmap8.md` M84 to M104, `roadmap9.md`
  M105 to M124, `roadmap10.md` from M125 on).
- `docker/` – the container that runs TamXOs (`Dockerfile`, `compose.yml`,
  `run-qemu.sh`), `guest/` (the small Linux guest `linux` and its
  daemon `tamxd`) and `dualboot/` (the helper that builds Debian-like disks and
  the file-system fixtures).
- `scripts/` – deploy, bootstrap, stick and test scripts (PowerShell 7);
  `course-video/` turns the course into narrated videos; `wasm/` runs
  programs as WebAssembly modules in Node.
- `clients/` – the browser desktop client (`web/index.html`) and the
  native viewer (`native/`, Rust std only, `tamxos-view.exe`).
- `tools/tamfs/` – the host tool `tamfs` (Rust std only): reads a TamFS
  disk on Windows or Linux and serves it through FUSE on Linux.
- `editors/vscode/` – the VS Code extension for TamXL (grammar, theme,
  snippets, IntelliSense, diagnostics from `tamxlc check`), plain
  JavaScript without npm dependencies; `node --test editors/vscode/test`
  runs its tests, `editors/vscode/install.ps1` installs it.

## Building

- `cd seed && cargo test` – encoder, assembler, parser, checker, code
  generator and host-execution tests (Windows and Linux, no QEMU), and
  `split_tests.rs`, which keeps the kernel split (ADR 0124).
- `cd seed && cargo build --release`, then from the repository root
  `seed/target/release/tamxlc build tamxos.toml` – writes
  `build/tamxos.img`, `build/tamxos.efi` (the UEFI loader, from the
  manifest's `[efi]` section), `build/tamxos.map` and `build/tamxos.lst`
  below the working directory; `--no-kernel` builds the boot code alone.
- `tamxlc run <file.tmxl>` runs a program or a host test on the
  developer machine; every host test (`*_test.tmxl` under `kernel/`
  and `lib/`) ends with `result: 0`, and the course's
  `docs/course/examples/10-buggy_test.tmxl` fails on purpose.
- `tamxlc check --target aarch64 <file.tmxl>` checks a file for the ARM
  of the Raspberry Pi 400 and generates its AArch64 code (ADR 0119, ADR
  0130); `tamxlc run --target aarch64` runs it in QEMU's `virt` machine
  on the developer machine (QEMU for Windows from its installer, or
  `TAMXLC_QEMU`). `tamxlc build tamxos-arm.toml` writes the aarch64
  image `build/tamxos-arm.img`, the loader `boot/a64.asm` and the ARM
  kernel, which QEMU starts with `-M virt -kernel` (ADR 0132). A
  portable kernel file checks with a provider of the `arch_*` names as a
  second root: `tamxlc check --target aarch64 kernel/fs.tmxl
  kernel/arch/test/arch.tmxl`. `kernel/main.tmxl` checks with the root
  `kernel/arch/x86/root.tmxl`, which `tamxos.toml` names.
- `tamxlc stick tamxos.toml [--size <MiB>] [--active] [--persistent]`
  writes the live stick image `build/tamxos-stick.img`;
  `scripts/write-stick.ps1` writes it from an administrator PowerShell
  onto a USB disk after its number is typed twice.
- `scripts/pi-firmware.ps1` fetches the Raspberry Pi's firmware into
  `build/pi-firmware`; `tamxlc sdcard tamxos-pi.toml [--firmware <dir>]
  [--size <MiB>] [--keys <.env>]` writes the Pi's SD card
  `build/tamxos-sd.img`, with `--keys` a setup block of tam's password
  and the host key (ADR 0140), which
  `scripts/write-stick.ps1 -Image build\tamxos-sd.img` writes onto an SD
  card, its TamFS partition grown to the card's end (ADR 0139,
  `docs/guide/pi.md`). `tamxlc netboot tamxos-pi.toml`
  writes the same files into `build/pi-boot`, which
  `scripts/pi-tftp.ps1` serves to the Pi's start over the network;
  `scripts/pi-eeprom.ps1` writes the bootloader's configuration for it
  (ADR 0141).
- `scripts/bootstrap.ps1` – the seed builds the bootstrap image and
  loader into `build/bootstrap/`; `-Publish` releases both on GitHub as
  `bootstrap-…`.
- `tamxlc build --target wasm32 <file.tmxl> -o <file.wasm>`, run from
  the repository root, writes a program's WebAssembly module, checked
  and guarded as `start` runs it (the seed only, ADR 0158,
  [wasm-design.md](docs/kernel/wasm-design.md));
  `node scripts/wasm/run.mjs <file.tmxl>` runs a program or host test as
  a module like `tamxlc run`, and `node --test scripts/wasm/run.test.mjs`
  compares the two on small programs; both need the seed's release
  build.
- `clients/native` and `tools/tamfs`: `cargo build --release`, std only
  like the seed.

## Deploying to a Docker host

- Copy `scripts/site.env.example` to `scripts/site.env` (never committed)
  and fill in the SSH alias of the Docker host, the key for `tam` and the
  trees of the instances; copy `.env.example` to `.env` or run
  `scripts/init-env.ps1` (see Secrets).
- `scripts/deploy.ps1` copies the tree, the bootstrap image
  (`-Bootstrap <file>` or the newest `bootstrap-` release of the
  repository) and the `.env` to the Docker host, starts the container
  and lets TamXOs build, install and boot its own kernel (`-NoSelfBuild`
  skips that, `-Reinstall` puts the bootstrap back into the boot area).
  It, `selfhost-test`, `dev-test` and `install-test` send only the files
  whose SHA-256 differs from the list `/.tree.sha256` that the last
  upload left on TamXOs (`scripts/sendtree.ps1`); deleting that file
  makes the next upload send everything.
- Two instances: `tamxos` (ports 2222→22, 8080→80, 8444→443, 5900→5900,
  7007→7, 7300→7300 for programs) and `tamxos-next` (2223, 8081, 8445,
  5901, 7008, 7301;
  `docker/instance-next.env`: 3 GiB, 4 cores, UEFI, the test disks).
  Every script targets `tamxos-next` unless it gets `-Instance ""`.
- A third, `tamxos-arm` (2224, 8082, 8446, 5902, 7009, 7302;
  `docker/instance-arm.env`: `TAMXOS_ARCH=aarch64`, 2 GiB, 2 emulated
  cores, no restart), runs the seed's ARM kernel in
  `qemu-system-aarch64` with its own disk only while tests run:
  `deploy.ps1 -Instance arm` builds `tamxos-arm.img` with the seed and
  starts it, `deploy.ps1 -Instance arm -Down` stops it, its disk kept.
  `smoke`, `ssh-test`, `sftp-test`, `dev-test` (the portable host tests),
  `selfhost-test` and `cross-selfhost-test` take `-Instance arm`
  (M96c).
- A second Docker host on the developer machine runs an instance like
  `tamxos-next` for the lane local of `scripts/suite.ps1`: WSL2 with
  Docker Engine, systemd and an sshd that takes keys only, named by
  `TAMXOS_LOCAL_ALIAS`, `TAMXOS_LOCAL_HOST`, `TAMXOS_LOCAL_TREE` and
  `TAMXOS_LOCAL_WSL` in `scripts/site.env`. Every script reaches it
  through `-RemoteAlias` and `-ServerHost`. WSL needs NAT networking with
  `localhostForwarding`, since mirrored networking does not pass the
  ports Docker publishes, and it ends a distribution once no session is
  open, so the runner keeps one open and stops the container afterwards.
  Its forwarding carries TCP only, so the tests of the UDP echo
  (`echo-test`, `nic-test`) stay in the server lane.
- The container runs QEMU's q35 machine (`TAMXOS_MACHINE`, `pc` for
  i440fx) with `TAMXOS_MEM`, `TAMXOS_SMP`, `TAMXOS_FIRMWARE` (`bios` or
  `uefi`), `TAMXOS_NIC`, `TAMXOS_USB`, `TAMXOS_STICK`, `TAMXOS_SCREEN` and
  `TAMXOS_TEST_DISKS`. Files in its volume change one start:
  `/data/machine` (memory, cores, CPU flag), `/data/firmware`,
  `/data/nic`, `/data/usb`, `/data/stick`, `/data/screen`, `/data/iommu`,
  `/data/passnic`, `/data/hda` and `/data/boot-from`. The image also
  carries `qemu-system-aarch64`, whose decoder `a64-decode-test` uses
  (M86).
- QEMU's screen is on VNC display `:10` on the host's loopback (port
  5910, 5911 for `tamxos-next`), QMP on `127.0.0.1:4444` inside the
  container, which the console tests use through `docker exec`.
- The volume holds a GPT disk: protective MBR with stage 1, the GPT, a
  BIOS boot partition 34–8191 (stage 2, kernel, the marker in 8191),
  TamFS from 8192, a 36 MiB FAT32 ESP and the backup GPT; new disks are
  256 MiB. `run-qemu.sh` installs the bootstrap image when it changed, on
  `TAMXOS_REINSTALL=1`, or when TamXOs never installed its own build.
- There is no CI and no Rust on the Docker host: the seed builds the
  bootstrap image on the developer machine, TamXOs builds every kernel
  after it.

## Secrets

Key material never enters the repository. The untracked `.env` holds
`TAMXOS_HOST_SEED`, `TAMXOS_AUTHORIZED_KEY` (the Ed25519 public keys
allowed to log in as `tam`, separated by spaces) and `TAMXOS_PASSWORD`
(the PBKDF2 hash string `pbkdf2-sha256$<iterations>$<salt>$<hash>` of
`tam`'s password, or `*` for none; it seeds `/etc/users` only when
TamXOs creates that file), optionally `TAMXOS_DISK_PASSPHRASE` (8 to 128
printable ASCII characters; it unlocks the encrypted disk at boot and
encrypts a blank one; without it a locked disk waits at the local
prompt, or, with `tam`'s key in the `.env`, for `unlock` over SSH). The
image carries no keys: `deploy.ps1` copies the `.env` to the Docker host,
Compose mounts it as the secret `tamxos_env`, and `run-qemu.sh` hands it
to QEMU as the fw_cfg file `opt/tamxos/keys`, which the kernel reads at
boot. `scripts/init-env.ps1` creates a fresh one (`-Password <text>` or
`-KeyOnly`; `-DiskPassphrase <text>`, never generated by default).

## Testing

The scripts under `scripts/*-test.ps1` exercise one area each on a
running instance from the developer machine; the first line of each
script says what it checks. Which tests a round runs, in three tiers:

1. **Always:** `cargo test` in `seed/`, every `*_test.tmxl` through
   `tamxlc run` locally, `node --test editors/vscode/test` (its tests
   count the uses of kernel files, so a new `use` changes them), then on `tamxos-next` `smoke`, `dev-test` (every
   host test on TamXOs itself) and `selfhost-test` (the image and the
   aarch64 image built on TamXOs, byte for byte the seed's).
2. **By area**, the scripts of what changed:
   - compiler front end or checker (`seed/src/lang`, `kernel/tamxl`
     outside the code generator): `run-safety-test`, `proc-test`;
   - processes, services, threads, `lib/sys.tmxl`, `lib/thread.tmxl`,
     shares: `proc-test`, `smp-test`, `threads-test`, `run-safety-test`,
     `files-test`, `edit-test`, `apps-test`, `share-test`, `guest-test`,
     and `sockets-test` for the network services;
   - desktop, console, input, drawing, dialogs, `lib/ui`, `lib/audio`,
     `programs/`: `desktop-test`, `console-test`, `files-test`,
     `edit-test`, `apps-test`, `native-test`, `usb-test`,
     `desk-load-test`, `pass-test` for the screen's release, and
     `guest-test` for the programs that ask a guest;
   - USB: `usb-test`, `stick-test`; the Pi's PCIe bridge and DMA without
     coherency (`kernel/arch/a64/pcie.tmxl`, `pci_dma_*`): `pi-boot-test`
     and a start of the real Pi over the network;
   - Bluetooth and gamepads (`kernel/bt/`, `kernel/btcore.tmxl`,
     `kernel/shellbt.tmxl`, `kernel/pad.tmxl`, `kernel/hidpad.tmxl`,
     `a64_bt_boot`, `arch_fw_gpio`, the card's `config.txt` and patches):
     `pi-boot-test`, `pi-loop-test` when the netboot folder changes, and
     the real Pi 400 through `bt`, the program Bluetooth and
     `programs/pad.tmxl`; for the USB transport and its class driver
     (`kernel/bt/usb.tmxl`, `kernel/bt/usbring.tmxl`,
     `kernel/usb/bthci.tmxl`, `xhci_submit_bulk`) `usb-test` and the
     Lenovo with its USB adapter through `usb` and `bt`;
   - the live stick, the setup block, installs from a stick, users:
     `stick-test`, `dualboot-test`, `disk-test`, `install-test`,
     `users-test`, `console-test`, and `installer-test` for the installer;
   - network stack and card drivers: `echo-test`, `ssh-test`,
     `sftp-test`, `net-load-test`, `tls-test`, `nic-test`, `native-test`,
     `desktop-test`, `net-cores-test`, `sockets-test`, and `vm-linux-test` for
     `nic_promisc` and `vmtap`; the Pi's GENET and the time over the
     network (`kernel/net/genet.tmxl`, `kernel/net/sntp.tmxl`):
     `pi-net-test` against the real Pi (`TAMXOS_PI_HOST`), and the
     self-build on the Pi with `selfhost-test -ServerHost <pi> -Port 22
     -Instance ""`;
   - SSH, users, keys, logins: `ssh-test`, `sftp-test`, `auth-test`,
     `users-test`, `unlock-test`;
   - TLS and the web desktop: `tls-test`, `desktop-test`;
   - file system, journal, encryption: `storage-test`, `sftp-test`,
     `users-test`, `reboot-test`, `crypt-test`, `fs-threads-test`,
     `diskshare-test`, `tamfs-test`;
   - disk drivers, `blkdev`, install, GPT, ESP: `disk-test`,
     `storage-test`, `uefi-test`, `stick-test`, `install-test`,
     `reboot-test`, `pass-test`, and `pi-boot-test` for `sdhci.tmxl` and
     the card;
   - partitions, ext4, mounts, NTFS, exFAT, shrink: `mount-test`,
     `ntfs-test`, `ntfsw-test`, `ntfs-shrink-test`, `exfat-test`,
     `dualboot-test`, whichever the change reaches;
   - ACPI, power, platform: `platform-test`, `reboot-test`;
   - virtualization, `virt.tmxl`, the IOMMU: `virt-test`;
   - the hypervisor and guests (`vmx`, `ept`, `vmexit`, `vm`, `vmpci`,
     `vmvirtio`, `vmblk`, `vmdisk`, `vmnet`, `vmtap`, `guestmem`,
     `vmvsock`, `vmshm`, `vmpass`): `vm-test`, `vm-linux-test`,
     `guest-test`, `pass-test`, `virt-test`, `smp-test`, `cores-test`,
     `proc-test`, and `desktop-test` when the display's hand-over changes;
   - memory, machine sizes, program windows, the memory services, pages
     on demand, `winmap`, swap, the caches: `memory-test`,
     `windows-test`, `reserve-test`, `pages-test`, `swap-test`,
     `cache-test`, and `arm-boot-test` for `paging.tmxl`, `winmap.tmxl`
     and the entry format;
   - cores, APICs, ACPI's MADT: `cores-test`, `smp-test`;
   - the scheduler, `sched.tmxl`, the timer, network rings: `sched-test`,
     `smp-test`, `threads-test`, `proc-test`;
   - domains, `kernel/compiler.tmxl`, kernel jobs on cores:
     `selfhost-test`, `build-load-test`, `fs-threads-test`,
     `run-safety-test`, `proc-test`, `smp-test`, `threads-test`;
   - sound and USB sound cards (`kernel/snd/`, `kernel/usb/uac.tmxl`,
     the isochronous part of `kernel/usb/xhci.tmxl`, `kernel/volume.tmxl`):
     `snd-test`, `usb-test`;
   - the AArch64 encoder and assembler (`seed/src/a64`, `seed/src/asm`,
     `kernel/tamxl/a64.tmxl`, `kernel/tamxl/asm.tmxl`): `a64-decode-test`;
   - the code generator (`seed/src/lang/codegen`, `kernel/tamxl/gen*.tmxl`):
     `arm-host-test` on the developer machine, which needs QEMU there,
     `cross-selfhost-test`;
   - the ARM boot (`boot/a64.asm`, `kernel/arch/a64/`, `kernel/fdt.tmxl`,
     `kernel/serterm.tmxl`, `tamxos-arm.toml`, the aarch64 image in either
     compiler, `tamxos-pi.toml`, `seed/src/sdcard.rs`): `arm-boot-test`
     and `pi-boot-test` on the developer machine, `arm-host-test`, and
     `pi-loop-test` for `tamxlc netboot`, `pi-tftp.ps1` and
     `pi-eeprom.ps1`;
   - PCI and fw_cfg (`kernel/pci.tmxl`, `kernel/fwcfg.tmxl`, the
     `fwcfg.tmxl` of either architecture): `nic-test`, `disk-test`,
     `usb-test`, `pass-test`, `ssh-test`, `auth-test`, `arm-boot-test`;
   - the instance `tamxos-arm` (the aarch64 branch of
     `docker/run-qemu.sh`, `docker/instance-arm.env`, `deploy.ps1
     -Instance arm`): `smoke`, `ssh-test`, `sftp-test`, `dev-test`,
     `selfhost-test` and `cross-selfhost-test` with `-Instance arm`,
     then `deploy.ps1 -Instance arm -Down`;
   - docs only: tier 1 is enough.
3. **The whole suite** (the scripts of tiers 1 and 2 that run on
   `tamxos-next` without a person, with `memory-test`, `cores-test` and
   `windows-test`) only once per milestone, on its last step before that
   step's merge; a public release and a fix round need no other run.
   `scripts/suite.ps1` runs it from the list `scripts/suite.txt` in two
   lanes side by side: lane server on `tamxos-next` and lane local on a
   second Docker host on the developer machine (see Deploying), which
   takes the compiler and disk scenarios; without that host every script
   runs on `tamxos-next`. Each lane deploys first, the timing tests end
   the server lane, and the logs, with the seconds since the script's
   start on every line, and `summary.txt` go to `build/suite/<time>/`;
   `-Only`, `-From` and `-SkipDeploy` run a part, and a second run beside
   a running one is refused. `desk-load-test` runs `console-test` and
   `apps-test` under load, so the list has no line of their own. It
   takes about 45 minutes with both lanes and about two hours on
   `tamxos-next` alone, so it is announced with its time before it
   starts. It includes
   one start through
   SeaBIOS (`/data/firmware` with `bios`): under UEFI the kernel's region
   is reserved, under the BIOS it is usable RAM. A step inside a
   milestone that touches what every test stands on – `boot/`, the boot
   sequence in `kernel/main.tmxl` and `kernel/arch/x86/boot.tmxl`,
   paging, `pmm`, `memory`, interrupts and timers (`idt`, `intr`,
   `lapic`, `ioapic`, `pit`, `hpet`), `smp` and
   `kernel/arch/x86/cores.tmxl`, the scheduler in `proc.tmxl` and the
   gates in `kernel/arch/x86/switch.tmxl`, the code generator or the
   assembler of either compiler, `tamxos.toml` or `docker/` – runs tiers
   1 and 2 and the core set `memory-test`, `cores-test`, `smp-test`,
   `sched-test` and `reboot-test`.

Constraints of the scripts:

- `console-test` and `desktop-test` never run at the same time on one
  instance; `files-test`, `edit-test` and `apps-test` never beside them
  or each other.
- `crypt-test` needs `TAMXOS_DISK_PASSPHRASE` in the local and the
  deployed `.env` and leaves the disk encrypted; `unlock-test` needs that
  encrypted disk.
- `sched-test` runs with `-Machines` from PowerShell, not through
  `pwsh -File`.
- `chkdsk-test` and `chkdsk-shrink-test` run from an administrator
  PowerShell; a person confirms the UAC prompt.
- `uefi-test` runs before every rollout onto a real PC, against a fresh
  `build/tamxos.efi` built from the repository root.
- Tests that need the web desktop, the viewer or the echo open their way
  with `scripts/access.ps1` and close it again; `tamxos-next` keeps SSH
  only.
- An Edge window left at the login form of `tamxos-next` takes a viewer
  slot and fails the four-viewer step of `desktop-test`.

## Invariants

Rules that a change in one place can break somewhere else:

- **Both compilers give the same bytes.** `selfhost-test` compares the
  kernel image; `kernel/tamxl/tests/gen_test.tmxl` holds the seed's bytes
  of every code-generator snippet (also every floating-point form), so a
  change to code generation regenerates them with a scratch tool over the
  seed library. `kernel/tamxl/tests/a64_test.tmxl` holds every vector of
  `seed/src/a64/tests.rs`, so a change to the AArch64 encoder changes
  both, regenerated by a scratch tool, and runs `a64-decode-test`.
  `kernel/tamxl/tests/gen_a64_test.tmxl` holds the seed's AArch64 bytes
  of the snippets in `gen_snippets.tmxl`, written by the seed's ignored
  test `dump_gen_snippets` through a scratch generator, and
  `cross-selfhost-test` compares the AArch64 image of every portable
  host test on TamXOs with the seed's (ADR 0131).
- **Words for atomics lie on 8-byte boundaries.** AArch64's exclusive
  loads fault on a word off its boundary and records have no padding,
  so a record whose words atomics reach keeps its `bool` and narrow
  fields after the words (`Process`, `Core`); a check for aarch64
  refuses an atomic on a field off its boundary (ADR 0130). Such a
  record is a multiple of 8 bytes long, padded at its end, since tables
  hold one entry after the other; `align_test` checks it (ADR 0136).
- **Fixed tables of the self-hosted compiler** (`kernel/tamxl/strings.tmxl`
  32768 names, `gen.tmxl` 32768 symbols, 16384 procedures, 8192
  statics, 16384 blobs and 131072 fixups, `check.tmxl` the same
  procedures, statics and blobs, 32768 parameters and 131072 calls,
  `ast.tmxl` 786432 nodes, `asm.tmxl` 32769 name slots, `source.tmxl`
  512 files per program and 512 KiB per file): when a deploy
  answers `too many …` or `file too large`, raise them and deploy with `-Bootstrap` from
  `scripts/bootstrap.ps1`, since the running kernel builds with its old
  limits. A symbol is a procedure, a static, an interrupt handler or a
  string literal, each literal one of its own and a string constant one
  for all its uses, so the host test with the most literals,
  `shell_test`, reaches the limit first; `dev-test` answered `too many
  symbols` for it at 16384 (M103), which M106 doubled. The table of
  capacities in [m6b-design.md](docs/kernel/m6b-design.md) holds every
  table with its peak use and the program that sets it; a round keeps it
  current and raises a table above 70 % before it runs full. Each MiB of
  the tables is a MiB more bss in the kernel and in every host test that
  includes the kernel.
- **A bootstrap is needed** when the language or either assembler gains
  something the running kernel does not know (new instructions, `domain`,
  frozen statics, `guest@`, `fxsave`, `sys_index` and the like): deploy
  with `-Bootstrap`, and roll out onto a real PC by installing the seed's
  `build/bootstrap/tamxos.img` first.
- **Boot code bytes:** a change to `boot/stage2.asm` regenerates the bytes
  and symbols in `kernel/tamxl/tests/asm_test.tmxl` from the seed's
  `build/tamxos.img` (offset 34 × 512); a change to `boot/uefi.asm`
  changes `UEFI_LOADER_FNV` in `seed/src/asm/tests.rs` and the symbol
  offsets in `asm_test.tmxl`.
- **Declaration counts:** `kernel/tamxl/tests/front_test.tmxl` counts the
  declarations of `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl`.
- **The lexer copy:** `lib/tamxl/lexer.tmxl` follows
  `kernel/tamxl/lexer.tmxl`; `kernel/tests/edit_test.tmxl` keeps them in
  step, so a change to keywords, punctuation or literals changes both.
  `kernel/utf8.tmxl` and `lib/ui/utf8.tmxl` must stay alike too.
- **Uploads for a build on TamXOs** include `clients/web/index.html`,
  `docs/guide/shell.md` (which `help <command>` prints), `lib/`,
  `programs/` and every `boot/*.asm`, or the new kernel embeds old copies
  or has no `tamxos.efi`; `dev-test` also uploads `kernel/tests/data/`.
- **Disks are never formatted unless blank:** TamXOs formats only a blank
  file-system area (its first and last 4 KiB block all zero); a disk that
  does not mount is left alone. A blank SATA or NVMe disk is never set up
  or written on its own. Only a marked card's blank TamFS partition at
  the end of its MBR grows to the card's end first, and only a TamXOs
  disk's backup GPT moves to the medium's end (ADR 0147).
- **Disk formats and bootstraps:** a kernel older than a disk's format
  formats nothing but cannot read it; publish a new bootstrap release
  before a change of the disk format, and never deploy an older bootstrap
  image to an instance whose disk was upgraded.
- **Only `fb_pixel`, `fb_row` and `fb_read` touch `fb_base`.** The
  screen's release to a guest, the RAM copy, phone mode and the local
  login screen all rely on it; `fb_row` writes a run exactly as that many
  calls of `fb_pixel` would (M82). Both store through `fb_mem()`, a plain
  pointer, since an `mmio@` store on aarch64 carries a barrier (M93b).
- **Record layouts used by assembly:** the order of the first fields of
  `Core`, of `ProcCtx` (`kernel/arch/x86/ctx.tmxl`), of `RunContext` and
  `IndexFault` (`kernel/tamxl/run.tmxl`) and of the `SmpBoot` block at
  `0x8F00` is used by the `asm` procedures of
  `kernel/arch/x86/switch.tmxl` and `cores.tmxl` and the trampoline, the
  order of every field of the aarch64 `IrqFrame` by the vectors of
  `kernel/arch/a64/vectors.tmxl`, and the order of the aarch64 `ProcCtx`,
  of `Core`'s fields up to `index`, of `RunContext` and of `A64CoreBoot`
  by `kernel/arch/a64/switch.tmxl` and `cores.tmxl` (ADR 0136, ADR
  0137); fields of shared records such as
  `Guest`, `VmNet`, `VmTap`, `RemoteViewer`, `Window` and `FbInfo` are only
  appended.
- **Host code never does port I/O:** host tests fault on CMOS reads,
  `users_init` and, with the x86 provider, `serial_*`; the testable parts
  sit behind hooks (`clock_source`, `ex_clock`, `hostname_read` and the
  like).
- **One provider of the `arch_*` names per program:** portable files
  call `arch_*` procedures and the hypervisor's names by name and never
  `use` a file under `kernel/arch/` or `kernel/virt/`; every host test
  uses one provider: the stand-ins `kernel/arch/test/arch.tmxl`, the x86
  layer `kernel/arch/x86/arch.tmxl`, or `kernel/arch/x86/kernel.tmxl`,
  which adds the switch, the cores and the hypervisor
  (`kernel/virt/hyp.tmxl`), when it reaches `proc.tmxl`, `smp.tmxl` or
  `tamxl/run.tmxl`. `kernel/virt/none.tmxl` gives the hypervisor's names
  without one. The kernel's root `kernel/arch/x86/root.tmxl` uses
  `main.tmxl`, `kernel.tmxl` and `boot.tmxl`, and so does the ARM
  kernel's root `kernel/arch/a64/root.tmxl` with the aarch64
  `kernel.tmxl`, which adds the switch, the cores and
  `kernel/virt/none.tmxl` (M89a). Besides the providers only the roots, the files
  under `kernel/arch/x86/` and `kernel/arch/a64/` and their tests `use`
  a file there; a host test of portable code takes the stand-ins where
  its uses allow and then never reaches an x86 file that defines an
  `arch_*` name, a test of x86 code lies in `kernel/arch/x86/tests/`.
  `arch.tmxl` stays closed over a small part of the kernel: x86 code that
  reads the process table, the cores or the run area goes into
  `switch.tmxl` or `cores.tmxl` behind `kernel.tmxl`, what reaches the
  whole kernel, as the boot steps do, into `boot.tmxl`. Portable code
  reads the saved registers and the interrupt frame only through
  `arch_ctx_*` and `arch_frame_*`. `seed/src/split_tests.rs` fails when a
  portable file `use`s a file under `kernel/arch/` or `kernel/virt/` or
  does not check for aarch64 together with `kernel/arch/test/arch.tmxl`,
  `kernel/arch/test/boot.tmxl` and `kernel/virt/none.tmxl` (ADR 0120, ADR
  0122 to ADR 0124, ADR 0126).
- **The host tool follows the disk format:** `tools/tamfs` reads TamFS
  and the encrypted volume (its `crypto.rs` takes SHA-256, HMAC and
  PBKDF2 from `clients/native` and adds ChaCha20-Poly1305), so a change of
  either format changes it too; `scripts/tamfs-test.ps1` copies the test
  instance's disk with its keys, only into the temp folder, and deletes
  it afterwards.
- **The kernel never uses floating point;** every program entry lies
  inside an FPU load and save pair (`arch_fpu_load`/`arch_fpu_save`,
  `arch_core_fpu_load`/`arch_core_fpu_save`).
- **Scripts match the prompt** `^tamxos:\S*[$#] ` and need the default
  host name.

### Rules of the subsystems

Each rule is explained on the design page of its subsystem.

- **Disks shared with other systems:** TamXOs writes only its own
  partition and its entry in sector 0, never the sectors before the first
  partition; a shared GPT disk's ESP is never formatted and takes writes
  only below `/boot/EFI/TamXOs` (`kernel/parts.tmxl`, `kernel/gpt.tmxl`).
- **Services:** a new service changes `PROC_SYS_*` in `kernel/proc.tmxl`
  and `SYS_*` in `lib/sys.tmxl`, never the compilers. Every service that
  touches program memory checks the range with `proc_range_ok` against
  `Process.low`/`high` first, since that call also brings the pages back;
  code already inside `fs` uses `proc_range_ok_fs`, `proc_path_fs` and
  `proc_req_done_fs`.
- **Domain borders:** domain code logs through `kernel/klog.tmxl`, never
  `serial_*`; code outside `fs` reaches `/etc` only through
  `kernel/etc.tmxl`, code outside `net` the network only through
  `kernel/net/sock.tmxl`.
- **Memory:** every `pmm` allocation names an owner, and its free names
  the same; the memory map is read only through `boot_map_count` and
  `boot_map_at`; only `pmm_alloc_promised_as` takes promised frames.
  Entries of the page tables are read and written only through the
  `arch_pte_*` procedures with the flags of `kernel/page_flags.tmxl`
  (ADR 0133). Page-table walkers expect a huge PDPT entry
  (`paging_split_giant`), and
  every change below the program windows goes through the domain `win`
  (`kernel/winmap.tmxl`); its `WIN_SHARED` entries are freed only by
  `share_unmap_at` with the last window.
- **Every TamFS block** is taken through `fs_take`, or the admins' share
  leaks (`kernel/fs.tmxl`).
- **Sleeping and locks:** code that checks for work and then halts does
  so with interrupts off and `sti; hlt`; no interrupt handler takes a run
  queue's lock (`kernel/sched.tmxl`).
- **Unlock:** everything `kernel_after_unlock` runs stays callable twice
  (`kernel/main.tmxl`).
- **Foreign file systems:** the NTFS writer rewrites an index from its
  sorted list and never splits or merges index blocks in place
  (`kernel/ntfsw.tmxl`); `fat_mount` is never called beside the ESP
  without `mounts_fat_release` first.
- **Code is read-only:** nothing writes into code or string bytes; the
  pages below the first string are read-only under `CR0.WP`
  (`kernel/paging.tmxl`).
- **The hypervisor:** the first core never executes a VMX instruction,
  and every guest slice ends with `vmclear` (`kernel/virt/vmx.tmxl`).
  `kernel/virt/vmint.tmxl` alone decides a guest's interrupts, and
  `kernel/virt/guestmem.tmxl` alone reads and writes guest memory: one `trust
  guest@` per guest object per handling, never twice for one address,
  a chain copied once with `vmvq_chain` and checked whole. Below 4 GiB the
  guest's map never moves (devices from `0xC0000000`, the share at
  `0xE0000000`, MSI-X pages at `0xFEB00000`), and `shm` sizes are powers
  of two. The hypervisor stays compatible with the guests that exist;
  a change that breaks them comes as an issue in the repository
  `tamxos-apps`, where the guest sets beyond `linux` live
  (`docs/kernel/m58-design.md`).
- **Devices:** every driver calls `pci_claim` where it takes its device;
  a device the PCI scan did not find cannot DMA once its IOMMU unit
  translates; every `GCMD` write is `(GSTS & 0x96FFFFFF) | bit`
  (`kernel/virt/iommu.tmxl`). A driver declares no `handler`: it attaches its
  interrupt with `arch_irq_attach` at boot, before it turns the interrupt
  on, and the arch part sends the EOI (`kernel/arch/x86/irqs.tmxl`, ADR
  0121).
- **Taps:** the network pump is a tap ring's only producer and
  `vmtap_recv` its only consumer; `net_poll` calls `vmtap_input` before
  `net_rx_hook`; every card driver brings a `promisc` operation
  (`kernel/net/vmtap.tmxl`, `kernel/net/nic.tmxl`).
- **vsock:** a data packet is cut to the room of the guest's receive
  chain (`vmvsock_room`, `vmvsock_pick`), since Linux offers buffers below
  4 KiB (`kernel/virt/vmvsock.tmxl`).
- **Forwarded ports:** TamXOs' own ports (22, 80, 443, 5900, 7) are never
  forwarded into a guest (`vmfwd_reserved` in `kernel/virt/vmfwd.tmxl`,
  which asks `sock_reserved` of `kernel/net/sock.tmxl`).
- **Programs' sockets:** a program reaches TCP only through the services
  64 to 72 (`kernel/netsys.tmxl`) with handles of its own that close at
  its end; it listens from port 1024 on, never on TamXOs' own ports
  (`sock_reserved`), and all programs together hold at most
  `TCP_PROG_MAX` TCP slots; a packet to the own address goes through
  IP's loop queue and is delivered by the pump, never from inside
  `ip_send` (`kernel/net/ip.tmxl`).
- **Keys:** the kernel's chords (F12, Ctrl+Alt+Delete, Alt+Tab, Alt+F4,
  Ctrl+Alt+F9) are taken before `desktop_key_raw`, and a window with raw
  keys gets no key bytes (`kernel/console.tmxl`, `kernel/desktop.tmxl`).
- **The installer reads the shell:** a change to the English answers of
  `machine`, `disks`, `parts`, `pci`, `install-disk`, `install-part`, the
  `install-user` dialog or `ntfs info`/`ext4 info` changes
  `programs/install/probe.tmxl` and `apps_test` 15 too.
- **DMA without coherency (the Pi):** memory a device reads or writes
  while the CPU runs is readied with `pci_dma_prepare` or is a buffer of
  whole 64-byte lines that nothing else shares, synced with
  `pci_dma_sync`; the firmware's mailbox buffer takes whole lines too
  (`kernel/pci.tmxl`, `kernel/arch/a64/mbox.tmxl`).
- **Bluetooth:** the layers above the transport reach the controller only
  through `bt_tr_send` and `bt_packet`, never a UART, so a USB transport
  fits beneath them; every packet from the radio is read only after its
  lengths agree; RTS stays off while the chip powers up
  (`kernel/bt/bt.tmxl`, `kernel/bt/uart.tmxl`). The domains `usb` and
  `bt` meet only in the rings and the adapter's words of
  `kernel/bt/usbring.tmxl`, through atomics, and neither enters the
  other (ADR 0163). HCI commands go through
  the queue (`bt_hcmd`); the chip is visible and answers a pairing only
  in the pairing window; a HID channel opens only on an encrypted link;
  link keys go only into `/etc/bt-bonds`, written by the first core,
  never into a log (`kernel/bt/link.tmxl`, ADR 0161).
- **Gamepads:** the words of `EV_PAD` keep their places, since the
  portal's WebAssembly runtime builds them from the browser's Gamepad
  API too; a field is only added in bits that are 0 today. A report's
  field is read only when the report holds all of its bits, and a pad
  reaches only the program of the top window that asked with `sys_pad`
  (`kernel/pad.tmxl`, `kernel/hidpad.tmxl`, ADR 0162).
- **Boot tags:** `screen_apply` and `bootmenu` search for `TXSM` and
  `TXBM` only in the first 42 sectors and the first 64 KiB of the loader,
  since the kernel carries the tags too (`kernel/install.tmxl`).

[docs/kernel/index.md](docs/kernel/index.md) names the design page of
each subsystem; read it before changing that subsystem.
