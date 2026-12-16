# ADR 0141 – The Pi's start over the network

Status: accepted (1.14.0); its boot order changed by ADR 0150

## Context

After M92 the Raspberry Pi 400 starts TamXOs from its SD card and keeps
its files there (ADR 0139, ADR 0140). Each new kernel had to reach the
card by hand: the card out of the Pi, into the PC, the file copied, the
card back. The next rounds (PCIe and the keyboard, Ethernet) can only be
tested on the real Pi, since QEMU's `raspi4b` has neither.

The Pi's bootloader lives in an EEPROM and can start over the network:
- `BOOT_ORDER` names the order of the boot modes; mode 2 is the network.
- With `TFTP_IP` it takes the firmware, `config.txt` and the kernel
  from that TFTP server and its own address from the network's DHCP.
- It puts its serial number before every name, as a folder.
- Its configuration is the file `bootconf.txt` inside the EEPROM image
  of github.com/raspberrypi/rpi-eeprom. An image `pieeprom.upd`, its
  SHA-256 in `pieeprom.sig` and `recovery.bin` on the boot partition
  make the bootloader flash it at the next start.
- With `BOOT_UART=1` it logs its steps on the serial port.

## Decision

- **The bootloader's configuration** (`scripts/pi-eeprom.ps1`):
  - It fetches the image `pieeprom-2026-11-17.bin` and `recovery.bin`
    of rpi-eeprom at commit 439fc2e9, each with its SHA-256, into
    `build/pi-eeprom-src`.
  - It replaces `bootconf.txt` with the image's own lines plus
    `BOOT_UART=1`, `BOOT_ORDER=0xf12` (the network, then the card, then
    again), `TFTP_IP` (the PC's address on the network with the default
    gateway, or `-TftpIp`), `DHCP_TIMEOUT=60000`,
    `DHCP_REQ_TIMEOUT=4000`, `TFTP_FILE_TIMEOUT=60000`,
    `NET_BOOT_MAX_RETRIES=1` and `NET_INSTALL_AT_POWER_ON=0`.
  - The update follows the layout `rpi-eeprom-config` documents. Each
    section is a big-endian magic and length on an 8-byte boundary. A
    modifiable file has a 12-byte name and 4 more bytes before its
    content. The new length is the content plus 16; then 0xFF up to
    8 bytes, a padding section up to the next section unless the file is
    the last, and 0xFF up to the last 4 KiB.
  - The script reads the result back and writes `pieeprom.upd`,
    `pieeprom.sig` (the SHA-256 and `ts: <seconds>`) and `recovery.bin`
    into `build/pi-eeprom`. Neither the image nor the PC's address
    enters the repository.
  - The bootloader image and `recovery.bin` become allowed runtime
    pieces, as the firmware of ADR 0139.
- **The boot files:** `tamxlc netboot <manifest> [--firmware <dir>]
  [--out <dir>]` writes the card's boot partition as a folder,
  `build/pi-boot` by default, with the same `config.txt`.
- **The server** (`scripts/pi-tftp.ps1`): a read-only TFTP server on
  UDP port 69 serving that folder.
  - It speaks TFTP with the options `blksize` and `tsize` and answers
    each read from a port of its own.
  - It drops a leading serial number (eight hex digits) and refuses
    names outside its folder.
  - It turns off Windows' report of an ICMP port unreachable as a reset
    of the next receive.
  - It logs each transfer.
- **The loop:** a new kernel goes into the folder with `tamxlc netboot`,
  and a `reboot` on the serial console starts it. The card stays the
  disk and the fallback when the PC is off.
- **The user's steps, once:**
  - a firewall rule for UDP 69 from the local subnet;
  - a network cable to the Pi;
  - the three files of `build/pi-eeprom` onto the card's boot partition
    for one start.

## Consequences

- Kernels reach the Pi without the card leaving it, so the rounds of
  PCIe, the keyboard and Ethernet can be tested on the real Pi.
- A new address of the PC needs the EEPROM step again. With the PC off,
  the Pi starts from its card after the network's timeouts.
- Tests: `pi-loop-test` on the developer machine:
  - It writes the folder with `tamxlc netboot`.
  - It fetches the kernel through the server with `blksize` and `tsize`
    behind a serial number, and an overlay in 512-byte blocks.
  - It checks that a missing file and a path outside the folder are
    refused, and that the server logs.
  - It checks that `pi-eeprom.ps1` changes only `bootconf.txt` of the
    image and signs it.
  - The seed tests `write_tree`.
