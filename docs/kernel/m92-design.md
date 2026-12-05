# M92 – The SD card as the Pi's disk (1.13.0)

The ninth round of [roadmap 8](../roadmap8.md) makes the SD card of
`tamxlc sdcard` the Raspberry Pi 400's disk: TamFS in its partition of
type 0x7F, the firmware's FAT partition as `/boot`, and the first admin
and the host key from a setup block (ADR 0140).

## Files

| File | Holds |
| --- | --- |
| `kernel/sdhci.tmxl` | the SDHCI 3.0 driver: setup, reads and writes through the data port, the controllers the architecture offers |
| `kernel/blkdev.tmxl` | the kind `mmc`, the card's mark, `blkdev_card_part`, `blkdev_use_card`, the card in `blkdev_choose_root` |
| `kernel/gpt.tmxl` | `gpt_card`, the card's window in `gpt_window` |
| `kernel/main.tmxl` | `sdhci_init` after NVMe, `gpt_card` instead of `gpt_setup`, the disk selftests without PCI |
| `kernel/setupblock.tmxl` | the lines `seed` and `card` |
| `kernel/arch/a64/boot.tmxl` | the two SD hosts of the device tree with their clocks, `a64_mbox_clock` |
| `seed/src/sdcard.rs` | the card's mark, `--keys` and the setup block |

## The driver

Every register is reached in 32 bits (u32 indices):

| Index | Offset | Register |
| --- | --- | --- |
| 1 | 0x04 | block size (512) and block count |
| 2 | 0x08 | argument |
| 3 | 0x0C | transfer mode, command in the upper half: one write sends it |
| 4 to 7 | 0x10 | the response |
| 8 | 0x20 | the data port |
| 9 | 0x24 | present state: command and data inhibit |
| 10 | 0x28 | host control (four lines) and power (3.3 V, on) |
| 11 | 0x2C | clock control, timeout, the resets |
| 12 to 14 | 0x30 | interrupt status, its enable (all) and its signal (none) |
| 16 | 0x40 | capabilities: the base clock in MHz |

`sdhci_start(base, clock)` resets the controller, powers the card,
runs the clock at 400 kHz and walks the card through its states:

| Command | Response | What it gives |
| --- | --- | --- |
| CMD0 | none | idle |
| CMD8 0x1AA | R7 | a card of version 2 when the pattern comes back |
| CMD55 + ACMD41 | R3 | ready; bit 30 a card of high capacity |
| CMD2, CMD3 | R2, R6 | the card's address |
| CMD9 | R2 | the CSD and the size: version 2 (C_SIZE + 1) × 1024 sectors, version 1 from C_SIZE, C_SIZE_MULT and READ_BL_LEN |
| CMD7 | R1b | selected |
| CMD55 + ACMD6 2 | R1 | four data lines |
| CMD16 512 | R1 | only for a card of standard capacity |

Then 25 MHz. A card of standard capacity takes byte addresses, one of
high capacity block addresses. The divider of SDHCI 3.0 has 10 bits;
the base clock comes from the capabilities, else from the firmware,
else 100 MHz.

`sdhci_rw` sends CMD17 or CMD24 for one block and CMD18 or CMD25 with
CMD12 after the last for up to 128. It waits for the buffer's ready bit
before each block, moves 128 words through the data port and waits for
the transfer's end. An error or a timeout resets the command and data
lines and fails the call.

| Line of the boot | Meaning |
| --- | --- |
| `kernel: sd controller emmc2 at …`, `kernel: sd controller at …` | the controllers offered |
| `kernel: sd card at 0x… with N sectors` | the first controller with a card |
| `kernel: sd card: no card answered` and the like | why the last one failed (`sdhci_why`) |

## The card as the root

`tamxlc sdcard` writes `TAMXOS-CARD` at offset 0 and 0x55 0xAA at 510
of the first sector of the partition of type 0x7F (sector 1056768 of a
card of 1024 MiB). `blkdev_choose_root` tries, in this order:
1. the TamXOs partition stage 2 booted from;
2. the disk the firmware booted from;
3. a card in the machine's own SD slot (kind `mmc`), since 1.15.0;
4. any TamXOs disk;
5. a card elsewhere, as in a USB reader;
6. `vd0`.

Before 1.15.0 a TamXOs stick plugged into the Pi beside its card came
before the card, and its blank area would have been formatted as the
root (M93).

| Part | Of a card of 1024 MiB |
| --- | --- |
| the root | `mmc0`, the whole disk |
| TamFS | sectors 1064960 to 2097151, the partition from its sector 8192 on |
| `/boot` | sectors 8192 to 1056767, the first FAT partition (0x0B or 0x0C) |
| the setup block | 8 sectors into TamFS, sector 1064968 |

`kernel_disk_boot` calls `gpt_card` instead of `gpt_setup`, so the MBR
stays, and `gpt_window` sets the window. `esp_init` mounts `/boot`
without the jail of a shared disk.

Since 1.19.0 `blkdev_use_card` first grows a blank TamFS partition at
the end of the MBR to the card's end, for an image that Raspberry Pi
Imager, balenaEtcher or `dd` copied as it is (M97, ADR 0147,
[m97-design.md](m97-design.md)).

## The setup block

With `--keys <.env>` the card gets the block of M52b, read and wiped by
the first boot:

```
TAMXOS-SETUP 1
user tam
hash <TAMXOS_PASSWORD>
encrypt no
access 0
card yes
seed <TAMXOS_HOST_SEED>
```

`seed` goes to `/etc/ssh/host_key` and `card yes` leaves out the icon
for guest sets. Without a password in the file the card gets no block.

## Tests

- The seed's `sdcard` tests: the mark and its sector's end, the block at
  its place, the block's lines, the refusal of a plain password and of a
  bad seed.
- `pi-boot-test`:
  - It draws a password for each run and writes its hash and a seed
    into the card's block, then starts with `-drive if=sd`.
  - It checks the controllers, `mmc0` on the second host, the root's
    line, the block, the format, `/boot`, `SELFTEST OK (16 checks,
    4 skipped)`, the login, `disks`, `ls /boot` and hello on the card
    after the reboot.

## 1.13.1 – Fixes from the first start on the Pi

The first start of a card on a real Pi 400 came to the serial shell but
found no board, GIC, timer, mailbox or card:

- **The frame table over the device tree:** `pmm_place` put the frame
  table at the first free RAM from 1 MiB on and avoided only the kernel
  and the memory map. The Pi's firmware puts the tree at 0x100000
  (`device_tree_address`), so the table overwrote it right after
  `pmm_init`. QEMU puts it at 128 MiB. The table now moves past every
  range the map does not give as usable (`pmm_test` 54).
- **The paging selftest on real caches:** it wrote through a device
  mapping of a frame and read back through the cached identity map,
  which returns the stale line on a Cortex-A72. Its page now takes the
  normal memory type.
- ACMD41 gets two seconds.

## 1.13.2 – The screen on the Pi

On the Pi the screen came the second time, with the display on from the
start; at the first start the firmware gave none, since it found no
display.

- `config.txt` gains `hdmi_force_hotplug=1`, so the firmware drives HDMI
  even when the display is off or not yet seen at power on.
- When the firmware gives no screen, the line names how the mailbox
  call ended (`answered`, `no answer`, `no room to write`), the
  firmware's code and what came back: size, depth, buffer and pitch.
