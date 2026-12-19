# Roadmap 8 – TamXOs on the Raspberry Pi 400

[roadmap7.md](roadmap7.md) ends with M83 and its fixes up to 1.4.2.
TamXOs runs on PCs and in QEMU, always on x86-64. This roadmap brings it
to a second machine, the Raspberry Pi 400 (BCM2711, four Cortex-A72
cores, 4 GB): first the compilers, then the kernel on ARM in QEMU's
`virt` machine, then the Pi's own devices, and last the Pi building
itself. The hypervisor and guests stay x86 (ADR 0119); sound comes to
the Pi through a USB sound card (M95, ADR 0143). The Raspberry Pi 5 and
a phone, once meant to follow the Pi 400, are dropped by the user's
decision of 2026-12-05: a Pi 5 would have to be bought first, and a
phone brings no use.

## M84 – The target in both compilers, version 1.5.0 (reached)

A manifest names its machine with `[kernel] target`, `x86_64` by default
or `aarch64`, and `tamxlc check` takes `--target`. Both checkers know the
target and refuse for aarch64 what only x86-64 has: `port@`, `guest@`,
`asm proc`, `handler` and the `cpu` intrinsics but `hlt`, `cli`, `sti`
and `pause`. A build for aarch64 checks its kernel and stops; no byte of
x86 code changes.

Test: `sema_tests.rs` and `build.rs` in the seed, `check_test` 52xx in
the compiler in TamXL; tier 1 on `tamxos-next` with `selfhost-test`.

Reached on 2026-12-01 (ADR 0119, `docs/kernel/m84-design.md`).

## M85 – The kernel split, x86 only, version 1.6.0 (reached)

`kernel/arch/x86/` takes the processor and PC layer (descriptor tables,
interrupts and APICs, timers, cores, the FPU, the MMU's control, the
gates, serial, PS/2, CMOS, ACPI, PCI ports, power, EFI runtime, fw_cfg),
`kernel/virt/` the hypervisor. Portable files call `arch_*` procedures by
name and never `use` a file under `arch/` or `virt/`; the root file of a
target chooses its files. Every portable file passes `tamxlc check
--target aarch64`; the whole suite runs, once under SeaBIOS too.

Four sub-rounds, each with the whole suite and the Lenovo: M85a puts
the small services behind `arch_*` names (serial output, ticks, the
clock, entropy, the core word), M85b attaches interrupts through
`irq_attach` instead of drivers' handlers, M85c moves the processor
layer under `kernel/arch/x86/` with a root file per target, stand-ins
for host tests and a seed test over `use` lines, M85d moves the
hypervisor under `kernel/virt/`.

Reached on 2026-12-03 with 1.6.6: M85a (ADR 0120), M85b with 1.6.1 (ADR 0121), M85c with 1.6.2 to 1.6.4 (ADR 0122 to ADR 0124), M85d with 1.6.5 and 1.6.6 (ADR 0125, ADR 0126); all in `docs/kernel/m85-design.md`.

## M86 – An AArch64 encoder and assembler in both compilers, version 1.7.0 (reached)

An encoder for the instructions the code generator and the kernel's
ARM code need, an assembler dialect beside the x86 one
(`docs/language/asm-a64.md`) and byte tests in both compilers, checked
against the encodings of the architecture manual and QEMU's decoder.

Two sub-rounds: M86a brings the encoder to both compilers and checks
its words against QEMU's decoder in the container, M86b the assembler
dialect on top of it and `asm proc` for aarch64.

Reached on 2026-12-03 with 1.7.1: M86a with 1.7.0 (ADR 0127), M86b (ADR 0128); both in `docs/kernel/m86-design.md`.

## M87 – The AArch64 code generator (reached)

The code generator becomes a lowering and one emitter per target. The
AArch64 emitter follows the x86 one's accumulator and stack, with
barriers for `mmio@`, exclusive loads for atomics and cache upkeep for
code written at run time. `tamxlc run --target aarch64` runs a host test
in QEMU, so every portable host test becomes an ARM test; the compiler
in TamXL emits the same bytes (`gen_a64_test`, `cross-selfhost-test`).

Three sub-rounds: M87a splits both code generators into a lowering and
an x86 emitter without changing a byte (ADR 0129), M87b brings the
seed's AArch64 emitter and `tamxlc run --target aarch64`, M87c brings
the emitter to the compiler in TamXL.

Reached on 2026-12-03 with 1.8.2: M87a with 1.8.0 (ADR 0129), M87b with 1.8.1 (ADR 0130), M87c (ADR 0131); all in `docs/kernel/m87-design.md`.

## M88 – TamXOs boots on ARM in QEMU (reached)

One core in QEMU's `virt` machine: the switch from EL2 to EL1, the MMU
and caches with the page tables' entry format behind helpers per
architecture in `paging.tmxl` and `winmap.tmxl`, exception vectors, the GIC, the generic timer, a serial
console with a shell, the device tree as `BootInfo`.

Three sub-rounds: M88a brings the loader `boot/a64.asm`, the AArch64
boot stub, the image of `tamxos-arm.toml` in both compilers and the
device tree as `BootInfo` up to the frame allocator (ADR 0132); M88b
the MMU with the kernel's own page tables; M88c the vectors, the GIC,
the timer and the shell.

Reached on 2026-12-03 with 1.9.2: M88a with 1.9.0 (ADR 0132), M88b with 1.9.1 (ADR 0133), M88c (ADR 0134); all in `docs/kernel/m88-design.md`. The shell of M88c is a serial shell of the ARM kernel's own; `main.tmxl` and the kernel's shell follow with M89.

## M89 – Processes and cores on ARM (reached)

Programs in the same windows as on x86, the service gates,
context switches with the FP state, pages on demand, more cores through
PSCI; `main.tmxl` and the kernel's shell in place of the serial shell of
M88c.

Three sub-rounds: M89a brings the portable kernel with `main.tmxl` and
the kernel's shell on the serial console (ADR 0135), M89b programs at
EL1 on SP_EL0, as x86 runs them in ring 0, with the gates, the FP state
and pages on demand, a RAM disk on a machine without a disk and a login
on the serial console (ADR 0136), M89c more cores through PSCI.

Reached on 2026-12-04 with 1.10.2: M89a with 1.10.0 (ADR 0135), M89b with 1.10.1 (ADR 0136), M89c (ADR 0137); all in `docs/kernel/m89-design.md`.

## M90 – Devices in QEMU and the instance `tamxos-arm` (reached)

PCIe from the device tree with the existing virtio and xHCI drivers, a
framebuffer, keys through fw_cfg, memory for DMA; a third instance
`tamxos-arm` on which the existing test scripts run, the self-build on
ARM included.

M90a brings PCIe from the device tree with the BARs assigned by
TamXOs, MSIs through the GICv2m frame, fw_cfg for the keys and the
ramfb screen. The instance `tamxos-arm` moves to M96: the Pi's first
start from its SD card, the goal the user set on 2026-12-04, needs none
of it.

Reached on 2026-12-04 with 1.11.0: M90a (ADR 0138, `docs/kernel/m90-design.md`).

## M91 – The Pi 400 starts (reached)

The tools of the loop: the Pi's firmware fetched at a pinned version,
`tamxlc sdcard`, a card that switches the Pi's EEPROM to booting over
TFTP, a TFTP server and a serial script on the development PC. On the
Pi: GPIO and the serial port, the GIC-400, the timer, the firmware's
mailbox for memory, the screen and clocks, the cores, a restart through
the watchdog; the console and the desktop on HDMI.

Two sub-rounds, the card first for the user's goal of 2026-12-04: M91a
starts the Pi from its SD card with the firmware, `tamxlc sdcard`, the
device tree's buses, the spin table, the watchdog and the firmware's
screen, tested in QEMU's `raspi4b`; M91b brings the loop over the
network once the first card ran on the Pi.

Reached on 2026-12-04 with 1.14.0: M91a with 1.12.0 (ADR 0139), M91b (ADR 0141); both in `docs/kernel/m91-design.md`. On the real Pi 400 the card started TamXOs with 1.13.1.

## M92 – The SD card as the disk (reached)

The SD controller (EMMC2), TamFS in an MBR partition of type 0x7F, the
FAT boot partition as `/boot`, keys from a setup block, the passphrase
on the serial console.

Reached on 2026-12-04 with 1.13.0 (ADR 0140, `docs/kernel/m92-design.md`): the card is the plain disk, the setup block gives tam's password and the host key. The passphrase is typed on the keyboard of M93, through the local prompt a PC has; until then a card stays plain.

## M93 – PCIe and USB: the keyboard (reached)

The PCIe root complex, the VL805 USB controller with the existing xHCI
driver, the built-in keyboard, a mouse and USB sticks; the local login.

Reached on 2026-12-04 with 1.15.0 (ADR 0142, `docs/kernel/m93-design.md`): on the real Pi 400, started over the network, the link comes up at gen 2 x1, the VL805 gets its firmware through the mailbox, and the user logged in on the desktop with the built-in keyboard and a Logitech mouse; a USB stick is listed and its GPT read. A boot with a TamXOs stick plugged in, which the card now comes before as the root, is tested only by `blkdev_test`.

## M94 – Ethernet (reached)

The GENET controller and its PHY: SSH, SFTP and the web desktop, kernel
updates over SFTP; the Pi joins the scripted tests.

Reached on 2026-12-04 with 1.16.0 (ADR 0144, `docs/kernel/m94-design.md`): on the real Pi 400 GENET comes up at 1000 Mbit/s with a lease from DHCP, SSH logs in with tam's key, scp and sftp move files, the web desktop comes over HTTPS, and the time comes from the gateway's NTP; `pi-net-test` checks it. A kernel goes over scp into TamFS and with `cp` onto `/boot`, since scp and sftp do not reach the mounts yet.

## M95 – USB sound (reached)

USB Audio Class (UAC1 and UAC2) with isochronous transfers in the xHCI
driver, behind the existing mixer `lib/audio` and the services of
`snd`: the user's small USB sound card on the Pi 400 and on PCs, tested
with QEMU's `usb-audio` in `snd-test` (ADR 0143).

Reached on 2026-12-04 with 1.17.0 (ADR 0143, `docs/kernel/m95-design.md`): UAC1 at 48 kHz stereo on isochronous OUT, the speakers are HD Audio's or the card's; the Razer card on the Pi and QEMU's `usb-audio` play the tone. UAC2 stays out until a card needs it. `tamxlc sdcard --timezone` came along. With 1.17.2 the card keeps 160 ms queued on an isochronous ring of 256 TRBs, since 32 ms ran dry on the Pi while another core drew the desktop. With 1.17.3 the event ring has 256 entries and the card interrupts on every 8th TD, since 1000 events a second overflowed the ring of 64 during a long wait of the main loop and the keyboard and mouse stopped.

## M96 – The Pi builds itself (reached)

The compiler in TamXOs builds the Pi's image byte for byte as the seed
does, the desktop's programs and TamX Invaders run, the README's word on
the X holds, and the user guide gains a page for the Pi. The instance
`tamxos-arm` of M90 runs the test scripts and the self-build on ARM in
QEMU. A performance pass of the AArch64 code generator, measured per
frame against `tamxos-next`, makes TamX Invaders smooth on the Pi: since
1.15.1 the screen is no longer the brake, the game's own f64 rendering
on the stack is.

M96a on 2026-12-05 with 1.17.0: on the real Pi 400 `selfhost-test` builds the x86 image, the UEFI loader, the ARM image and the Pi's image, each byte for byte as the seed, the Pi's in about 11 seconds; the README names the Pi. The performance pass (M96b) and the instance `tamxos-arm` (M96c) follow.

M96b on 2026-12-05 with 1.17.1: the AArch64 emitter of both compilers keeps the top of the machine in registers, an f64 in d0 or d1 (ADR 0145, [m96-design.md](kernel/m96-design.md)). On the real Pi at the same 600 MHz an integer loop of 20 million rounds takes 570 ms instead of 750 ms and an f64 loop 1300 ms instead of 4770 ms; at 1800 MHz 190 and 430 ms (`tamxos-next`: 170 and 260 ms). With 1.18.1 the kernel asks the Pi's firmware for the most ARM clock, which it otherwise keeps at 600 MHz after a start-up turbo; the first M96b figures had compared the two clocks.

Reached on 2026-12-05 with M96c (ADR 0146, [m96-design.md](kernel/m96-design.md)): the instance `tamxos-arm` runs the seed's ARM kernel in `qemu-system-aarch64` on the home server only while tests run; `smoke`, `ssh-test`, `sftp-test`, `dev-test`, `selfhost-test` and `cross-selfhost-test` pass on it, and it builds every image byte for byte as the seed.

## M97 – Images for download (1.19.0)

Ready images for download, which Raspberry Pi Imager, balenaEtcher,
Rufus or `dd` write: the Pi's card for the whole Pi 4 family (Pi 4 Model
B and Pi 400; on real hardware tested only on the Pi 400) and the PC's
live stick, without keys and without a password. The user decided on
2026-12-05 that the Pi has no password until someone sets one through
the shell, and that the downloads may carry the Pi's firmware with its
licence.

1.19.0 on 2026-12-05 (ADR 0147, [m97-design.md](kernel/m97-design.md)):
- A marked card's blank TamFS partition grows to the card's end at the
  first start, and a TamXOs disk's backup GPT moves to the medium's end.
- The Pi seeds its random pool, and with it the host key drawn at the
  first start, from the BCM2711's RNG200.
- `scripts/release-assets.ps1` builds `tamxos-pi4-sd.zip`,
  `tamxos-pc-stick.zip`, the tools for Windows and Linux, the VS Code
  extension and `SHA256SUMS`, whose names stay from release to
  release.
- The guide for the Pi covers the way from the download to remote
  access.

1.19.1 on 2026-12-05: a window that closed in full screen, such as TamX Invaders ending after F11, left its slot marked full, and the next window there opened without frame or bar; `desk_close` and every opening of a slot now clear it ([m82-design.md](kernel/m82-design.md)).

## M98 – The system volume (1.20.0)

A level from 0 to 100 and a mute for everything the speakers play,
HD Audio's and a USB sound card's, set with the shell's `volume` and the
bar's speaker button and kept in `/etc/volume`; the web desktop and the
viewer keep the browser's volume (castigaro/tamxos#3).

1.20.0 on 2026-12-06 (ADR 0148, [m98-design.md](kernel/m98-design.md)):
the kernel scales the speakers' samples in its sound path, with the
square of the level as the gain; the tone of `snd-test` plays at 30
through both devices.

## M99 – Headphones (1.21.0)

The HD Audio driver drove only its best pin, on the Lenovo the speaker,
so headphones in the jack stayed silent. Now every output of the codec
plays, and headphones in a jack that senses a plug mute the speaker.

1.21.0 (ADR 0149, [m99-design.md](kernel/m99-design.md)): up to four
output pins with their paths and converters on the one stream, the
headphone jack looked at every quarter second, `snd` with a line for
each output and the jack's state.

## M100 – Sound on time (1.22.0)

A game's sound came about 360 ms after the hit on the Lenovo, and the
viewers' lead grew after every stall. The rear line-out jack left the
speaker playing.

1.22.0 (ADR 0151, [m100-design.md](kernel/m100-design.md)): the HD Audio
driver fills silence only about 21 ms ahead and clears what the link
played, `snd` shows the lowest lead and the longest poll gap, the mixer
skips a part that would play late, the web desktop and the viewer keep
at most 0.3 s, and a plug in a line-out jack mutes the speaker.

1.22.1: the screen's RAM copy no longer leaks 3 MiB when the desktop
comes back from RAM after a viewer; no copy is taken there, and one a
change of the screen left behind is reused or given back
([m56a-design.md](kernel/m56a-design.md)).

## M101 – A calmer desktop (1.23.0)

After a restart the first local login left a shell window over the
icons, every shortcut opened a shell window, the pointer flickered over
TamX Puck's window, and moving that window broke its sound up.

1.23.0 (ADR 0152, [m101-design.md](kernel/m101-design.md)): keys are
dropped for half a second after a local login, shell windows open in
the middle, a shortcut that is a `start` begins its program without a
shell, drawing lifts the pointer only for its own rows, and the sound's
floor grows after an underrun.

## M102 – The framebuffer write-combining (1.24.0)

TamX Puck drew a frame in 6 to 9 ms on the Lenovo but needed 51 ms to
copy it into the framebuffer, which the firmware makes uncached: 16
frames a second, and stalls of the main loop while the desktop copied.

1.24.0 (ADR 0153, [m102-design.md](kernel/m102-design.md)): entry 1 of
the PAT becomes write-combining on every core, and the framebuffer's
pages take PWT. TamX Puck now runs at 62 to 80 frames a second on the
Lenovo, a frame copied in 4 ms.

1.24.1: a second start of the sound no longer counts the link position
the last stream left as an underrun, a floor grown to its largest lets
the sound in again, and a window that moves is drawn at its new place
alone, so the windows below no longer flash through it
([m101-design.md](kernel/m101-design.md)).

## M103 – Network services for programs (1.25.0)

Programs reached the network only through a Linux guest, and TCP to
the machine's own address went to the card and was lost. A duel of two
games on two machines and small tools need TCP of their own.

1.25.0 (ADR 0154, [m103-design.md](kernel/m103-design.md)): nine
services, 64 to 72, give programs TCP over IPv4 – listen from port 1024
on, accept, connect, send, receive, close in order or at once, a
socket's state and details, the machine's address – with handles of
the program that close at its end. Nothing waits. All programs hold at
most six of the 16 TCP slots and a program's port keeps one connection
waiting. A packet to the own address or to 127.0.0.1 goes through a
loop queue that the pump delivers, so two processes on one machine
talk. `net` shows the loop and every program's socket,
`programs/pingpong.tmxl` is the example, and the containers forward
TCP 7300.

1.25.1: the Pi's first program no longer halts the kernel. After a start
from the card GENET's MAC is still held in reset, and `genet_stop` read
and wrote its command register, which left a bus error pending until the
first core entered a program; the MAC in reset is now left alone, and
the selftest `serror` takes a pending bus error at boot and reports it
([m94-design.md](kernel/m94-design.md),
[m89-design.md](kernel/m89-design.md)).

## How the rounds run

As in roadmap 7: one milestone is one round and one pull request, with
the ADR and the design page first, the host tests and the scripts, the
tests of the round's tier, the docs in both languages, then the merge
and the Lenovo. From M91 on a finished round also goes to the Pi.

The language rounds M105 to M124 follow in [roadmap9.md](roadmap9.md).
