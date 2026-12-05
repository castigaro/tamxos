# ADR 0140 – The SD card as the Pi's disk

Status: accepted (1.13.0)

## Context

After M91a the Raspberry Pi 400 starts TamXOs from the SD card of
`tamxlc sdcard`, but keeps its files on a RAM disk (ADR 0139). The card
already holds a partition of type 0x7F behind the firmware's FAT
partition, left zero for TamFS.

The card sits in the slot of EMMC2, an SD host controller after the
SDHCI 3.0 specification at 0xFE340000. Linux drives it through
`sdhci-iproc`, whose accessors for the BCM2711 reach every register in
32 bits. QEMU's `raspi4b` attaches `-drive if=sd` to the second SD
host at 0xFE300000 instead, where the Pi has its Wi-Fi chip.

The kernel's disks know two layouts: a whole disk (GPT or the legacy
layout from sector 8192) and a TamXOs partition behind stage 2 of an
x86 PC, which windows the device onto that partition. Neither reaches
the FAT partition that the Pi's firmware reads.

## Decision

- **The driver** (`kernel/sdhci.tmxl`, portable, in the domain `fs`)
  drives one card through the data port, without DMA:
  - It reaches every register in 32 bits; the transfer mode goes out
    with its command in one write, the block size with the count.
  - The setup: a full reset, 3.3 V, the clock at 400 kHz from the
    controller's base clock. The base clock comes from the capabilities,
    else from the firmware (clock 12 through the mailbox), else
    100 MHz.
  - Then CMD0, CMD8, ACMD41 until the card is ready (high capacity with
    CCS), CMD2, CMD3, CMD9 for the size from the CSD (version 1 or 2),
    CMD7, ACMD6 for four data lines, CMD16 for a card of standard
    capacity, and 25 MHz.
  - Reads and writes take up to 128 blocks per command (CMD17/18,
    CMD24/25 with CMD12 after a multi-block transfer). An error resets
    the command and data lines.
- **The architecture** offers the controllers: the aarch64 boot finds
  `brcm,bcm2711-emmc2` and then `brcm,bcm2835-sdhci` in the device tree
  and asks the firmware for their clocks (12 and 1).
  - `kmain` starts the card after NVMe on the first controller where one
    answers, as `mmc0`, a new kind of `blkdev`.
  - On the Pi that is EMMC2; in QEMU, where EMMC2 has no card, the
    second host.
- **The card as the root:** a disk whose MBR has a partition of type
  0x7F with the mark `TAMXOS-CARD` and 0x55 0xAA in its first sector is a
  card. `blkdev_choose_root` takes it after the disks of the firmware and
  the TamXOs disks, before `vd0`; since 1.15.0 a card in the machine's
  own SD slot comes before the TamXOs disks (ADR 0142).
  - The root is the whole device, unwindowed.
  - TamFS lies from sector 8192 of that partition to its end, through
    `gpt_card`, which `gpt_window` then uses.
  - The first FAT partition (0x0B or 0x0C) is `/boot`, TamXOs's own, as
    the ESP of a GPT disk is.
  - The card keeps its MBR: `gpt_setup` does not run.
- **Selftests:** the disk and the file system are tested on a machine
  without PCI when it has a disk.
- **The setup block:** `tamxlc sdcard --keys <.env>` writes the block of
  M52b eight sectors into TamFS: `user tam`, the hash string of
  `TAMXOS_PASSWORD`, `encrypt no`, `access 0`, `card yes` and `seed`
  with `TAMXOS_HOST_SEED`.
  - The first boot applies it as after an install from a stick. It
    writes the seed to `/etc/ssh/host_key`, and a card shows no icon for
    guest sets.
  - Without a password the card gets no block, and tam has none.

## Consequences

- On the Pi the files stay on the card, and `/boot` holds the firmware,
  `config.txt` and the kernel, so a new `tamxos-pi.img` can be copied
  there.
- The disk passphrase cannot yet be typed on the Pi: a card is plain
  (`encrypt no`). The prompt comes with the keyboard of M93, where the
  local prompt of a PC works as it is.
- The authorized key of tam comes with SSH on the Pi (M94).
- The SD card runs at 25 MHz with four lines; UHS needs the switch to
  1.8 V, which TamXOs does not make.
- Tests:
  - The seed's `sdcard` tests check the mark and the setup block.
  - `pi-boot-test` draws a password for each run and writes only its
    hash onto the card. It starts with the card attached, then checks
    `mmc0` on the second host, the root, the setup block, the formatted
    TamFS, `/boot`, the selftests of disk and file system, the login on
    the serial console, `disks`, `ls /boot`, and a file kept over the
    reboot.
