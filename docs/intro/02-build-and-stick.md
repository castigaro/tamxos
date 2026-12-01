# Part 2 – Building it and the stick

In this part you build the seed compiler, the TamXOs image and the stick
image on your own computer, and write the stick. The examples use
Windows; the Linux commands follow where they differ.

## What you need

- **git**, to fetch the sources.
- **Rust 1.98 or newer**, installed with [rustup](https://rustup.rs). The
  seed compiler uses only Rust's standard library, so the build downloads
  nothing else.
- **PowerShell 7** on Windows, for the scripts (`pwsh`).
- **A USB stick of 1 GB or more** whose contents you do not need: it is
  overwritten completely.

## 1. Fetch the sources

```
git clone https://github.com/castigaro/tamxos
cd tamxos
```

All later commands run from this folder, the repository root.

## 2. Build the seed compiler

```
cd seed
cargo build --release
cargo test
cd ..
```

`cargo build` makes `seed\target\release\tamxlc.exe` (`tamxlc` on Linux).
`cargo test` is optional: it runs the encoder, assembler, compiler and
execution tests without any emulator and should end with `test result:
ok`.

## 3. Build the image

```
seed\target\release\tamxlc.exe build tamxos.toml
```

```
kernel: 3230 procedures, 1645 statics, text 1209240 bytes, …
wrote build\tamxos.img (1391104 bytes: stage1 512, stage2 8 sectors, kernel 2675 sectors) and build\tamxos.efi (1374208 bytes)
```

The numbers differ with every version. The manifest `tamxos.toml` names
the boot code and the kernel's sources; `tamxlc` writes under `build\`
of the folder you call it from, which is why it runs from the root:

- `build\tamxos.img` – stage 1 for the first sector, stage 2 and the
  kernel; TamXOs's `install` command puts it into place.
- `build\tamxos.efi` – the UEFI loader, a program the firmware starts,
  with the kernel inside it.
- `build\tamxos.map` and `build\tamxos.lst` – addresses and a listing of
  the machine code, for when something has to be debugged.

You do not need the image for the stick; the next command builds it
again. It is what you will use later to update an installed TamXOs.

## 4. Build the stick image

```
seed\target\release\tamxlc.exe stick tamxos.toml
```

```
wrote build\tamxos-stick.img (live stick of 1024 MiB: …)
```

This writes `build\tamxos-stick.img`, 1 GiB, a **live stick**: TamXOs
keeps everything of a session – users, settings, files – in the PC's
RAM and writes none of it to the stick, so every start begins fresh.
With `--persistent` the command writes a **persistent stick** instead,
which keeps the session on the stick from start to start. Both are laid
out like a TamXOs disk:

| Part | Content |
| --- | --- |
| sector 0 | stage 1 and a protective partition table |
| GPT | the partition table, at the start and as a copy at the end |
| BIOS boot partition | stage 2 and the kernel, for PCs that start through the BIOS |
| TamFS partition | blank; a persistent stick formats it at its first start and keeps its files there; a live one uses it only for the undo log of a `shrink` |
| EFI system partition | FAT32 with `\EFI\BOOT\BOOTX64.EFI`, for PCs that start through UEFI |

The stick holds no keys, no users and no password: TamXOs makes its own
SSH host key and certificate when it starts, and the session opens
without a password. More options change the image:

- `--persistent` writes a persistent stick, as above.
- `--size <MiB>` makes it larger (at least 43 MiB); the TamFS partition
  grows with it.
- `--active` marks the protective partition entry as active. Some older
  BIOSes start only a disk with an active entry; strict UEFI firmware, on
  the other hand, then no longer lists the stick. Use it only when the
  normal stick does not show up on a legacy-only PC.

## 5. Write the stick

### On Windows

Plug the stick in, open PowerShell **as administrator** in the
repository root, and run:

```
pwsh -File scripts\write-stick.ps1
```

The script lists the USB disks with number, size and name, asks for the
number of the stick and writes only after you type that number a second
time. It refuses everything that is not a USB disk, the disk Windows
runs from and disks over 256 GiB. At the end it moves the copy of the
partition table to the last sectors of the stick; without that, UEFI
firmware may offer the stick only as an old-style device. `-List` only
shows the disks.

### On Linux

Find the stick's device with `lsblk` (for example `/dev/sdb`) and check
it twice: `dd` overwrites whatever device you name.

```
sudo dd if=build/tamxos-stick.img of=/dev/sdX bs=4M conv=fsync status=progress
sudo sgdisk -e /dev/sdX
```

`sgdisk -e` (from the `gdisk` package) moves the copy of the partition
table to the end of the stick, as the Windows script does.

## What you have now

A stick that starts TamXOs on a PC, through UEFI or the BIOS, without
touching the PC's disks.

**Next:** [Part 3 – Trying it on a PC](03-try-on-a-pc.md).
