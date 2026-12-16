# ADR 0150 – The Pi starts from its card first

Status: accepted; changes the boot order of ADR 0141

## Context

ADR 0141 set the Pi's bootloader to `BOOT_ORDER=0xf12`: the network
first, then the card. With the PC's TFTP server off, the bootloader
asks for seven files over the network and waits `TFTP_FILE_TIMEOUT`
(60 s) for each, then tries once more (`NET_BOOT_MAX_RETRIES=1`). Its
serial log on the Pi 400 shows the card's turn after about 15 minutes.
After a power cut the Pi sat on the bootloader's screen that long, and
it looked hung.

Kernels now reach the card over the network without the card leaving
the Pi: `scp` into TamFS, then `cp` to `/boot` (`docs/guide/pi.md`).

## Decision

- `scripts/pi-eeprom.ps1` writes `BOOT_ORDER=0xf21`: the card first,
  then the network, then again.
- The other keys stay as ADR 0141 set them, so the network still serves
  when the card does not start, for example with the card out of the
  Pi.
- New kernels go onto the card with `scp` and `cp`. The TFTP server and
  `tamxlc netboot` stay for a Pi without its card.

## Consequences

- After a power cut or a `reboot` TamXOs starts from the card within
  seconds.
- `pi-loop-test` checks the new order.
- The EEPROM step of ADR 0141 (the three files of `build/pi-eeprom`
  on the card's boot partition for one start) brings the new order to
  a Pi. Over SSH they reach `/boot` the same way as a kernel.
