# ADR 0139 – The Pi 400 starts from its SD card

Status: accepted (1.12.0)

## Context

After M90a, TamXOs on ARM runs in QEMU's `virt` machine with its
devices (ADR 0138). The user's goal of 2026-12-04 is a first SD card
that starts TamXOs on the Raspberry Pi 400. Roadmap 8 planned M91 as a
start over the network first; the card the user writes comes first now,
and the loop over the network follows.

The Pi differs from `virt` in its start and in its devices:
- **Its firmware:** the VideoCore's firmware reads a FAT partition of
  the card: `start4.elf`, `fixup4.dat`, the device tree of the board,
  its overlays and `config.txt`. It loads the kernel image where
  `kernel_address` says, and the device tree where
  `device_tree_address` says. It enters the kernel at EL2 with the tree
  in x0, as QEMU's `-kernel` does.
- **Its RAM** starts at 0, the spin table of the other cores at 0xD8 in
  the first page, which the tree reserves. The devices lie in the last
  GiB.
- **Its device tree** names the devices by bus addresses (0x7E000000)
  that the `ranges` of the bus `/soc` move to 0xFE000000.
- **Its cores** start through a spin table, without PSCI: each waits at
  its `cpu-release-addr` and jumps, without an argument, to the address
  written there.
- **No PSCI** to restart or turn off; the watchdog of the power manager
  restarts.
- **Its screen** comes from the firmware through the mailbox.
- **The console:** `stdout-path` names the mini UART, unless
  `dtoverlay=disable-bt` gives the header's pins to the PL011.

QEMU's `raspi4b` machine emulates the SoC with `-kernel` and the
firmware's device tree of the Pi 4 Model B, but not the firmware
itself, PCIe or Ethernet.

## Decision

- **The firmware** of the release 1.20260915 of
  github.com/raspberrypi/firmware is fetched by
  `scripts/pi-firmware.ps1`:
  - `start4.elf`, `fixup4.dat`, `bcm2711-rpi-400.dtb`,
    `bcm2711-rpi-4-b.dtb`, `LICENCE.broadcom` and
    `overlays/disable-bt.dtbo`;
  - each with its SHA-256, into `build/pi-firmware`, never into the
    repository.
  - It becomes an allowed runtime piece, as SeaBIOS and OVMF are.
- **The image:** `tamxos-pi.toml` builds the kernel of
  `kernel/arch/a64/root_pi.tmxl`, the same kernel as `virt`'s, loaded at
  0x200000. Each root names its board's `KERNEL_LOAD` (`load_virt.tmxl`,
  `load_pi.tmxl`).
- **The loader:** when it runs in the first GiB, the boot map makes that
  GiB normal memory and the last device memory.
- **`tamxlc sdcard <manifest> [--firmware <dir>] [--size <MiB>]`**
  writes `build/tamxos-sd.img`, 1024 MiB by default:
  - an MBR;
  - a FAT32 partition (type 0x0C) from sector 8192 of 512 MiB with
    4 KiB clusters and long names, holding `config.txt`, the firmware
    and the image;
  - a partition of type 0x7F for TamFS behind it, left zero.
  - `config.txt`:

    ```
    arm_64bit=1
    kernel=tamxos-pi.img
    kernel_address=0x200000
    device_tree_address=0x100000
    enable_uart=1
    dtoverlay=disable-bt
    disable_overscan=1
    ```

    The device tree lies below the kernel, out of the way of its bss.
  - `scripts/write-stick.ps1 -Image build\tamxos-sd.img` writes the
    card, an MBR image as it is, onto an SD card in a USB or built-in
    reader.
- **The device tree:** `fdt_reg` translates a node's address through
  the `ranges` of every bus above it. An empty or missing `ranges` keeps
  it.
- **The console** is the PL011 or the mini UART that `stdout-path`
  names. The mini UART keeps the firmware's speed and is polled.
- **The cores:** without PSCI, every other core with
  `enable-method = "spin-table"` and a `cpu-release-addr` starts through
  its spin table.
  - `A64CoreBoot` gains `spin` and the cores' MPIDRs: a core of a spin
    table finds its index there, since it enters without one.
  - The first core writes the entry's address to the release address,
    through a mapping of page 0 that is gone again after. It cleans the
    word to the point of coherency and sends `sev`.
  - Such a core cannot start again after a fault.
- **Restart and power off:** without PSCI, the watchdog of
  `brcm,bcm2835-pm-wdt` resets the machine. Power off first sets the
  partition 63 in the reset status, in which the firmware halts. The
  registers are those that Linux's `bcm2835_wdt.c` names.
- **The screen:** with the mailbox `brcm,bcm2835-mbox`,
  `arch_boot_runtime` asks the firmware through the property channel 8:
  - The display's size comes first, 1280x800 when it names less than
    800x600.
  - Then 32 bits per pixel, pixel order 0 (blue in the lowest byte),
    the buffer and its pitch.
  - The buffer's bus address less its top two bits is the framebuffer.
    The mailbox buffer is cleaned to the point of coherency before and
    after, since the firmware reads and writes it in RAM.
- **Tests:** `pi-boot-test` on the developer machine boots
  `tamxos-pi.img` in QEMU's `raspi4b` with the firmware's
  `bcm2711-rpi-4-b.dtb` and writes the card.

## Consequences

- The card starts TamXOs on the Pi 400 with the desktop on HDMI and the
  serial console on the header's pins 8 and 10 (115200 baud). The files
  live on a RAM disk until M92 makes the TamFS partition the disk
  (ADR 0140).
- The keyboard of the Pi 400 sits behind PCIe and the VL805 (M93); until
  then the serial console is the only input.
- The Pi has no clock that keeps the time while it is off.
- The loop over the network (an EEPROM card for TFTP, a TFTP server and
  a serial script on the development PC) follows after the first card,
  as M91b.
- Tests:
  - `sdcard` tests in the seed read the card back through a FAT reader
    of their own.
  - `fdt_test` covers a tree laid out like the Pi's, written by a
    scratch tool.
  - `pi-boot-test` checks:
    - the lines of the boot at the translated addresses;
    - the four cores of the spin table;
    - the firmware's screen;
    - hello on a core;
    - QEMU's picture of the screen;
    - a reboot through the watchdog.
  - `selfhost-test` also compares the Pi's image built on TamXOs.
