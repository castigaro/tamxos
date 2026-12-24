# M91 – The Pi 400 starts (from 1.12.0)

The eighth round of [roadmap 8](../roadmap8.md) brings TamXOs onto the
Raspberry Pi 400:

- M91a brings the Pi's image, the SD card of `tamxlc sdcard` with the
  firmware at a pinned release, and on the Pi the device tree's
  addresses through its buses, the cores of the spin table, the
  watchdog and the firmware's screen (ADR 0139).
- M91b brings the loop over the network for later rounds (ADR 0141).

## M91a – The Pi starts from its SD card (1.12.0)

### Files

| File | Holds |
| --- | --- |
| `tamxos-pi.toml` | the Pi's image at 0x200000, the kernel at 0x203000 |
| `kernel/arch/a64/root_pi.tmxl` | the root of the Pi's kernel: `root.tmxl`'s with `load_pi.tmxl` |
| `kernel/arch/a64/load_virt.tmxl`, `load_pi.tmxl` | `KERNEL_LOAD` of each board |
| `boot/a64.asm` | the boot map turned around when the loader runs in the first GiB |
| `kernel/fdt.tmxl` | `fdt_translate`, `fdt_reg` through the buses' `ranges` |
| `kernel/arch/a64/uart.tmxl` | the mini UART beside the PL011 |
| `kernel/arch/a64/cores.tmxl` | the spin table |
| `kernel/arch/a64/psci.tmxl` | the watchdog's restart and power off |
| `kernel/arch/a64/mbox.tmxl` | the firmware's mailbox |
| `kernel/arch/a64/mmu.tmxl` | `a64_clean_poc`, moved from `cores.tmxl` |
| `kernel/arch/a64/boot.tmxl` | the watchdog and the mailbox in `arch_boot_firmware`, the firmware's screen in `arch_boot_runtime` |
| `seed/src/sdcard.rs` | `tamxlc sdcard` |
| `scripts/pi-firmware.ps1` | the firmware at its release, with SHA-256 |
| `scripts/write-stick.ps1` | an MBR image written as it is, SD cards |

### The card

`tamxlc sdcard tamxos-pi.toml` builds the image and writes
`build/tamxos-sd.img`:

| Sectors | Holds |
| --- | --- |
| 0 | the MBR: entry 1 type 0x0C, entry 2 type 0x7F |
| 8192 to 1056767 | FAT32 of 512 MiB, 4 KiB clusters, label `TAMXOS BOOT` |
| 1056768 to the end | TamFS, all zeros |

The FAT partition holds, in this order, `config.txt`, `start4.elf`,
`fixup4.dat`, `bcm2711-rpi-400.dtb`, `bcm2711-rpi-4-b.dtb`,
`LICENCE.broadcom`, `overlays/disable-bt.dtbo` and `tamxos-pi.img`, each
in one run of clusters. A name that is not 8.3 gets entries of its long
name before its short alias (`BCM271~3DTB`).

`config.txt` loads the image at 0x200000 and the device tree at
0x100000, below the image and its bss of about 100 MiB. It turns on the
UART and gives the header's pins 8 and 10 to the PL011 through
`dtoverlay=disable-bt`.

`scripts/write-stick.ps1 -Image build\tamxos-sd.img` lists USB disks
and SD cards (`BusType` USB or SD). It writes an image without a GPT
header in sector 1 as it is.

### The start on the Pi

| Step | On the Pi |
| --- | --- |
| loader | at 0x200000, the first GiB normal memory, the last device memory, EL2 to EL1 as on `virt` |
| `arch_boot_start` | the console of `stdout-path`: the PL011 (with the overlay) or the mini UART (QEMU) |
| `fdt_boot_info` | RAM from 0, the reservation of 0 to 0x1000 (the spin table) and the tree |
| `arch_boot_firmware` | no PSCI, the watchdog at 0xFE100000, the mailbox at 0xFE00B880 |
| `arch_boot_runtime` | the firmware's screen |
| `arch_boot_interrupts` | the GIC-400 at 0xFF841000, the virtual timer, a polled mini UART |
| `arch_boot_cores` | the spin table |

`fdt_translate(bus, addr)` walks from the bus up to the root. Each bus
with a non-empty `ranges` moves the address by the entry that holds it,
in its own, its parent's and its size cells. `/soc`'s ranges move
0x7E000000 to 0xFE000000, 0x7C000000 to 0xFC000000 and 0x40000000 to
0xFF800000.

### The spin table

| Step | What happens |
| --- | --- |
| `a64_smp_init` | every other core with `spin-table` and an 8-byte `cpu-release-addr`; without PSCI only then the cores start |
| `A64CoreBoot.spin`, `.mpidrs` (offsets 1072 and 1080) | 1 and each core's MPIDR, affinities 0 to 2 |
| `a64_core_on(k)` | maps page 0 when the release address lies there, writes the entry, cleans the word, unmaps the page, `sev` |
| `a64_core_entry` | with `spin` set, the index of its own MPIDR in `mpidrs` instead of x0 |
| `arch_core_restart` | false: a core of a spin table never waits there again |

### Watchdog and mailbox

| Register (u32 index) | Use |
| --- | --- |
| `PM_RSTC` (7) | full reset, the configuration bits cleared |
| `PM_RSTS` (8) | partition 63 (0x555) before a power off |
| `PM_WDOG` (9) | 10 ticks |

Every write carries the password 0x5A000000 in its top byte.

The mailbox's buffer is 16-byte aligned in the kernel's data. Its bus
address is its physical address plus 0xC0000000, written with channel 8
to the write register once the write status shows room. The answer is
read until channel 8 comes back. Before and after, `a64_clean_poc`
cleans and drops the buffer at the point of coherency.

| Tag | Words | Use |
| --- | --- | --- |
| 0x00040003 | 2 | the display's size |
| 0x00048003, 0x00048004 | 2 | the physical and the virtual size |
| 0x00048009 | 2 | the offset 0, 0 |
| 0x00048005 | 1 | 32 bits per pixel |
| 0x00048006 | 1 | pixel order 0, blue in the lowest byte |
| 0x00040001 | 2 | the buffer, aligned to 4096 |
| 0x00040008 | 1 | the pitch |

At boot, since 1.18.1, `a64_arm_full_clock` asks for the ARM clock's
most (0x00030004) and sets it (0x00038002, the clock id 3, the rate and
0 for the turbo), as Linux's cpufreq does: the firmware otherwise keeps
the clock at its least, 600 MHz on the Pi 400, once its start-up turbo
ends, and everything runs three times slower. It still caps the clock
on under-voltage or heat. The boot log says `kernel: arm clock 1800 of
1800 MHz`.

Since 1.18.0 the shell's `firmware` asks through `arch_fw_query`
(`kernel/fwstatus.tmxl`) at any time, not only at boot, since the
mailbox serves one caller at a time on the first core:

| Tag | Words | Use |
| --- | --- | --- |
| 0x00030046 | 2 | the throttle flags: bits 0 to 3 now, 16 to 19 since the start |
| 0x00030006 | 2 | the temperature of sensor 0 in thousandths of a degree |
| 0x00030002 | 2 | the ARM clock (id 3) as set |
| 0x00030047 | 2 | the ARM clock as measured |
| 0x00030004 | 2 | the ARM clock at most |

### Tests

- The seed's `sdcard` tests:
  - the MBR's two entries and a card too small;
  - the FAT32 volume read back by a FAT reader of the test, with the
    long names, the folder `overlays` and every file's bytes;
  - the short names, the aliases and `config.txt`.
- `fdt_test` 90 to 99 on `kernel/tests/data/pi.dtb`: the translated
  addresses of the UART, the GIC, the mailbox and the watchdog, an
  address outside the ranges, the spin table of a core, the memory and
  its reservation.
- `pi-boot-test` boots `tamxos-pi.img` in QEMU's `raspi4b` with the
  firmware's `bcm2711-rpi-4-b.dtb`, the mini UART on QEMU's second
  serial port:
  - the boot lines at the translated addresses and every selftest
    (14 checks, 6 skipped);
  - four cores through the spin table, `machine`, `cores`, hello on a
    core;
  - QEMU's picture of the firmware's screen;
  - a reboot through the watchdog;
  - and the card of `tamxlc sdcard`.
- `selfhost-test` builds `tamxos-pi.toml` on TamXOs and compares it
  with the seed's.

## M91b – The start over the network (1.14.0)

### Files

| File | Holds |
| --- | --- |
| `scripts/pi-eeprom.ps1` | the bootloader image with the new `bootconf.txt`, its signature and `recovery.bin` |
| `scripts/pi-tftp.ps1` | the TFTP server of the boot folder |
| `seed/src/sdcard.rs` | `tamxlc netboot`, `write_tree` |
| `scripts/pi-loop-test.ps1` | the test of the three |

### The bootloader's configuration

The image of rpi-eeprom (2026-11-17, 512 KiB) is a chain of sections:

| Offset in the section | Holds |
| --- | --- |
| 0 | the magic, big-endian: 0x55AAF00F for code, 0x55AAF11F for a modifiable file, 0x55AAFEEF for padding (all match the mask 0xFFFFF00F) |
| 4 | the length after these 8 bytes |
| 8 | a modifiable file's name, 12 bytes padded with zeros |
| 20 | 4 more bytes |
| 24 | the file's content |

The next section starts on the next 8-byte boundary. `bootconf.txt` is
the last section, at offset 449792 of this image; the last 4 KiB belong
to the bootloader. `pi-eeprom.ps1` keeps the image's own lines and sets:

| Key | Value | Why |
| --- | --- | --- |
| `BOOT_UART` | 1 | the bootloader logs on the serial port |
| `BOOT_ORDER` | 0xF21 | the card, then the network, then again (ADR 0150; 0xF12 before, which waited about 15 minutes for the network with the PC off) |
| `TFTP_IP` | the PC's address | the TFTP server without DHCP option 66 |
| `DHCP_TIMEOUT` | 60000 | 60 s for an address: with 10 s the first start got none behind a switch, which may hold a port for 30 s after the link comes up |
| `DHCP_REQ_TIMEOUT` | 4000 | a new request every 4 s, the bootloader's default |
| `TFTP_FILE_TIMEOUT` | 60000 | 60 s per file, for a kernel of 4 MB over the PC's Wi-Fi |
| `NET_BOOT_MAX_RETRIES` | 1 | one more try over the network |
| `NET_INSTALL_AT_POWER_ON` | 0 | no network install screen |

The script compares nothing but the changed section with the original:
the content, its length, and 0xFF behind it. `pieeprom.sig` holds the
image's SHA-256 and `ts: <seconds since 1970>`.

### The server

| Packet | Answer |
| --- | --- |
| RRQ with `blksize`, `tsize` | OACK with the size taken (8 to 65464) and the file's size, from a port of its own; DATA from block 1 after the ACK of block 0 |
| RRQ without options | DATA of 512 bytes from block 1 |
| an unknown or outside name | ERROR 1 `file not found` |
| a write | ERROR 4 `only reads` |

Each block waits a second for its ACK, five times. A name loses a
leading folder of eight hex digits, the Pi's serial number, and `..` is
refused.

On the real Pi 400 the first network start with the timeouts of 1.15.0 fetched
`start4.elf`, `fixup4.dat`, `config.txt`, the device tree, the overlay
and the 3.8 MB kernel in five seconds over the PC's Wi-Fi. The firmware
asks for most files twice: it reads block 1 for the size and stops,
then fetches the whole file, so the log shows `stopped at block 1`
before each transfer. It also asks for files the folder lacks
(`recovery.elf`, `dt-blob.bin`, `cmdline.txt`, `armstub8-gic.bin`),
which the server refuses.

### The loop

| Step | Command |
| --- | --- |
| the kernel into the folder | `seed\target\release\tamxlc.exe netboot tamxos-pi.toml` |
| the server, while the Pi is used | `scripts\pi-tftp.ps1` |
| the Pi starts it | `reboot` on the serial console |

### Tests

`pi-loop-test` writes the folder with `tamxlc netboot`, starts the
server as a job on a free port and reads through a client of its own:
- the kernel behind a serial number with `blksize` 1468 and `tsize`;
- a file without options, until M125 the overlay, since then a Bluetooth patch;
- a missing file and `../../secret.txt`, both refused;
- the server's log.

It runs `pi-eeprom.ps1 -TftpIp 192.0.2.1` and checks the configuration,
that only bytes from offset 449792 to the last 4 KiB change, and the
signature. The seed's `the_tree_holds_every_file_at_its_path` checks
`write_tree`.

## Notes from later rounds

- M125 (1.30.0): `config.txt` has no `dtoverlay=disable-bt` and the
  card no overlay; the PL011 goes to the radio's Bluetooth, and the
  serial console is the mini UART that `stdout-path` names, on the same
  pins at the same rate. A card's earlier `config.txt` is replaced at its
  start ([m125-design.md](m125-design.md)).
