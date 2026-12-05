# TamXOs on the Raspberry Pi 400

The Raspberry Pi 400 starts TamXOs from an SD card (M91a) and keeps
its files there (M92); its keyboard, a mouse and USB sticks work
through PCIe and USB (M93). The card holds the Pi's own firmware, which
loads TamXOs, and a partition for TamXOs' files. This page tells how to write the card and what the Pi
does with it.

## What works and what does not yet

| Works | Not yet |
| --- | --- |
| the start from the SD card, all four cores | a disk passphrase: the setup block carries none, so the card stays plain |
| the desktop on HDMI with its local login | sound over HDMI or the headphone jack of other models |
| the Pi 400's keyboard, a USB mouse and USB sticks on the USB ports | |
| sound through a USB sound card of the audio class (M95) | |
| the files on the card, `/boot` with the firmware and the kernel | |
| `build tamxos-pi.toml`: the Pi builds its own image, byte for byte as the seed does, in about 11 seconds | |
| the serial console on the header's pins 8 and 10 at 115200 baud | Wi-Fi |
| restart through the watchdog | a clock that keeps the time while the Pi is off: the time comes over the network after each start |
| Ethernet with DHCP, SSH and SFTP (SSH is open on a card written with `--keys`), the web desktop after `access web on`, the time from NTP | |

Before the desktop's login, the boot lines appear only on the serial
console, which also serves when the keyboard does not answer. It needs
a USB-to-serial adapter for 3.3 volts: its ground on pin 6, its receive
line on pin 8 (TX of the Pi), its transmit line on pin 10 (RX of the
Pi). A terminal program on the PC opens the adapter's
port at 115200 baud, 8 bits, no parity.

## Writing the card

On the developer machine, in PowerShell, from the repository's root:

1. Fetch the Pi's firmware at the release TamXOs uses. It lands in
   `build\pi-firmware` and is checked by its SHA-256:

   ```
   scripts\pi-firmware.ps1
   ```

2. Build the card's image, 1024 MiB unless `--size` says otherwise.
   With `--keys .env` the card takes tam's password and the host key of
   the `.env`, the values of `scripts/init-env.ps1`; without it tam has
   no password:

   ```
   seed\target\release\tamxlc.exe sdcard tamxos-pi.toml --keys .env
   ```

   It answers with a line like
   `wrote build\tamxos-sd.img (SD card of 1024 MiB: boot partition FAT32 8192-1056767 with config.txt, the firmware and tamxos-pi.img of N bytes, TamFS 1056768-2097151, setup block with tam's password)`.

3. Put the card into a card reader, then write the image from an
   administrator PowerShell. Everything on the card is lost:

   ```
   scripts\write-stick.ps1 -Image build\tamxos-sd.img
   ```

   The script lists the USB disks and SD cards. It writes only after
   the card's number is typed a second time. It writes the image's
   1 GiB and then grows TamXOs' partition to the end of the card, so
   TamFS takes the whole card at the first start.

## Starting the Pi

Put the card into the Pi 400, connect the display to the micro-HDMI
port HDMI 0 and switch the Pi on. The Pi's firmware shows its
rainbow, then TamXOs writes its boot lines to the serial console and
draws its desktop on the display. The first start formats TamFS on the
card and takes the setup block. With the serial adapter, the console
asks for the login, tam and the password of the `.env`, or opens a
session as tam right away when the card has no password.

The first partition of the card, `TAMXOS BOOT`, is FAT32 and readable
on any PC. It holds `config.txt`, the firmware and `tamxos-pi.img`, the
kernel. `config.txt` tells the firmware where to load the kernel and
gives the header's pins to the serial console:

```
arm_64bit=1
kernel=tamxos-pi.img
kernel_address=0x200000
device_tree_address=0x100000
enable_uart=1
dtoverlay=disable-bt
disable_overscan=1
hdmi_force_hotplug=1
```

TamXOs shows this partition as `/boot`. A newer kernel goes onto the
card by copying a new `tamxos-pi.img` there, from TamXOs or from a PC.
Writing the whole card again starts afresh and loses the files.

## Starting over the network (for development)

During development the Pi takes the firmware and the kernel from the
development PC over the network, so a new kernel needs no card swap.
The card stays its disk, and the Pi starts from it when the PC is off.
Set it up once:

1. Allow TFTP from the local network, in an administrator PowerShell:

   ```
   New-NetFirewallRule -DisplayName "TamXOs TFTP" -Direction Inbound -Protocol UDP -LocalPort 69 -RemoteAddress LocalSubnet -Action Allow
   ```

2. Connect the Pi's Ethernet port to the same network as the PC.
3. Write the bootloader's new configuration, which names the PC as the
   TFTP server, and the boot files:

   ```
   scripts\pi-eeprom.ps1
   seed\target\release\tamxlc.exe netboot tamxos-pi.toml
   ```

4. Copy the three files of `build\pi-eeprom` (`recovery.bin`,
   `pieeprom.upd`, `pieeprom.sig`) to the card's `TAMXOS BOOT`, put the
   card back and switch the Pi on. The screen turns green while the
   bootloader writes its EEPROM, then the Pi starts again.

From then on, start `scripts\pi-tftp.ps1` while working with the Pi. A
new kernel goes into `build\pi-boot` with `tamxlc netboot`, and `reboot`
on the serial console starts it. When the PC gets a new address, repeat
step 3 and 4.

## When something goes wrong

| What you see | What helps |
| --- | --- |
| only the rainbow, nothing on the serial console | `config.txt` or `tamxos-pi.img` is missing on the card; write it again |
| nothing at all on the display | the firmware finds no `start4.elf`: the card was not written or is broken; or the display hangs on HDMI 1 |
| the screen stays black for a few seconds | the display needs time to take the signal; the serial console shows `kernel: firmware screen WxH` once the Pi gives it |
| garbled characters on the serial console | the terminal is not at 115200 baud, or the adapter is for 5 volts |
| everything turns three times slower after a while, programs and drawing alike | the ARM runs at 600 MHz; before 1.18.1 the firmware fell back to it after its start-up turbo, since then `firmware` shows a cap: `under-voltage` wants a stronger supply (5.1 V, 3 A) or a sound card on a powered hub, the temperature limit more air |
