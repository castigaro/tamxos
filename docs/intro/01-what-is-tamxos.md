# Part 1 – What TamXOs is

TamXOs is an operating system written from scratch. "From
scratch" is meant literally: the kernel, the language it is written in,
the compiler for that language, the assembler, the machine-code encoder
and the bootloader are all part of the project. Nothing of Linux, no C
library and no outside bootloader is inside.

The X in the names stands for cross, as in cross-platform or cross
compiler: TamXOs is a cross operating system, and TamXL, the TamX
Language, the language it is written in.

## The idea

Most operating systems are written in C and built with tools that are
older than the systems themselves. TamXOs asks what happens when you
start over with a language made for a kernel. That language is
**TamXL** (files `.tmxl`). Its type checker knows things a C compiler
does not:

- whether a pointer leads into memory, into a device's registers or to a
  physical address that must not be read directly,
- whether a procedure may run inside an interrupt handler,
- which values are secret and must not decide a branch.

New ideas go into the type checker; the code generator stays simple.
The [language manual](../language/overview.md) and the
[course](../course/README.md) describe TamXL.

## How it builds itself

A system written in its own language has a chicken-and-egg problem: the
first compiler cannot be written in that language yet. TamXOs solves it
in two steps:

1. **The seed compiler `tamxlc`**, written in Rust with nothing but its
   standard library, compiles the kernel on your computer and writes a
   disk image.
2. **The kernel contains a compiler of its own**, written in TamXL. On a
   running TamXOs, the shell command `build tamxos.toml` compiles the
   kernel again, and the result is the same image, byte for byte.
   `install` puts it in place, and the next start runs the kernel that
   TamXOs built itself.

So after the first image, TamXOs no longer needs your computer to build
new versions of itself.

## What TamXOs can do

- **A shell** with files, directories, users, owners and permissions,
  reachable on the PC's own screen and over **SSH** from any normal SSH
  client, with `scp` and `sftp` for files.
- **A desktop** with terminal windows and programs – a file manager, an
  editor, a picture viewer, a calculator and a clock – on the PC's
  screen and in a web browser over HTTP or HTTPS (TLS 1.3 with its own
  certificate), and in a small native viewer.
- **Its own file system**, TamFS, with a journal against power loss and,
  if you want, encryption with a passphrase.
- **Its own network stack**: Ethernet, ARP, IPv4, ICMP, UDP, TCP, DHCP.
- **Drivers** for SATA (AHCI) and NVMe disks, USB keyboards, mice,
  tablets and sticks through xHCI, PS/2, Intel e1000 and igb network
  cards and Realtek RTL8111/8168 and RTL8125, and the PC's firmware:
  BIOS and UEFI, ACPI, APIC and HPET.
- **Partition tools** that let it live next to Linux or Windows: `parts`
  lists the disks, `ext4 info` and `ntfs info` check a Linux or a
  Windows file system, `shrink` makes room, `install-part` moves in.

## What it cannot do

TamXOs is not a replacement for Windows or Linux. There is no Wi-Fi, no
driver of its own for graphics cards (the screen is the framebuffer the
firmware sets up) and no web browser. Its own programs are TamXL
programs, which `run` and `start` compile and run; programs made for
other systems, and devices it has no driver for, such as a graphics
card, run in a Linux guest that its hypervisor starts.

## What the project holds

| Folder | Content |
| --- | --- |
| `seed/` | the seed compiler `tamxlc` in Rust: encoder, assembler, TamXL front end, code generator, image and stick writer |
| `boot/` | stage 1 (the first sector), stage 2 and the UEFI loader, in the project's own assembler |
| `kernel/` | the operating system in TamXL; `kernel/tamxl/` is the compiler inside the kernel; `kernel/tests/` the tests |
| `clients/` | the web page of the browser desktop and the native viewer |
| `docker/` | the container in which QEMU plays the PC, for development |
| `scripts/` | deploying to the development server, the tests, writing the stick |
| `docs/` | this introduction, the user guide, the language manual, the course, the designs and decisions, the roadmap |
| `editors/` | a VS Code extension for TamXL |

## Where it runs

During development TamXOs runs in a container on a server, where the
emulator QEMU plays the PC. On a real PC it runs from a **live stick**:
the stick holds the loader and the kernel, the session lives in RAM,
and the PC's own disks stay untouched. From there it can move onto the
PC's disk, onto a disk of its own or next to Linux.

The [roadmap](../roadmap.md) tells the story milestone by milestone, from
the first boot in the container to the PC.

## What you have now

You know what TamXOs is and what to expect from it.

**Next:** [Part 2 – Building it and the stick](02-build-and-stick.md).
