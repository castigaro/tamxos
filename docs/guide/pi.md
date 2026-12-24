# TamXOs on the Raspberry Pi 4 family

TamXOs runs on the Raspberry Pi 4 family: the Pi 4 Model B and the Pi
400, both with the BCM2711 and four Cortex-A72 cores. It starts from an
SD card and keeps its files there. On real hardware it has so far been
tested only on the Pi 400; the Pi 4 Model B has the same chip without
the built-in keyboard and should behave alike.

The card holds the Pi's own firmware, which loads TamXOs, and a
partition for TamXOs' files. This page covers:

- downloading and writing the card;
- the first start;
- users, passwords and remote access;
- updates;
- building the card yourself.

## What you need

| Part | Notes |
| --- | --- |
| a Raspberry Pi 4 Model B (1 to 8 GB) or a Pi 400 | only the Pi 400 with 4 GB is tested on real hardware; the Pi 5 is not supported |
| an SD card of 2 GB or more | the image is 1 GiB, which a card sold as 1 GB does not hold; TamXOs takes the whole card at its first start |
| a display on micro-HDMI port 0 (the one next to the power socket) | |
| a USB keyboard for the Pi 4 Model B | the Pi 400 has its own; a USB mouse helps on the desktop |
| a power supply of 5.1 V and 3 A | a weaker one makes the firmware slow the Pi down |
| Ethernet (optional) | for SSH, the web desktop and the time; there is no Wi-Fi |
| a USB-to-serial adapter for 3.3 V (optional) | for the boot lines and a console without a display |

## What works and what does not yet

| Works | Not yet |
| --- | --- |
| the start from the SD card, all four cores | Wi-Fi |
| the desktop on HDMI with its local login | sound over HDMI or the headphone jack |
| the Pi 400's keyboard, USB keyboards, a USB mouse and USB sticks | a disk passphrase: the card stays plain |
| sound through a USB sound card of the audio class | a clock that keeps the time while the Pi is off: the time comes over the network after each start |
| the files on the card, `/boot` with the firmware and the kernel | |
| Ethernet with DHCP, SSH and SFTP, the web desktop, the time from the network | |
| `build tamxos-pi.toml`: the Pi builds its own image, byte for byte as the seed does, in about 11 seconds | |
| the serial console on the header's pins 8 and 10 at 115200 baud | |
| restart through the watchdog | |
| the Bluetooth chip with its maker's patch; searching, pairing and connecting devices (`bt`, the program Bluetooth) | |
| a Bluetooth game controller in programs that ask for it (`sys_pad`, `programs/pad.tmxl`) | the controller's light, rumble and motion |

## Downloading the image

The release page of TamXOs on GitHub carries the file
`tamxos-pi4-sd.zip`, which holds one image,
`tamxos-<version>-pi4-sd.img`, of 1 GiB. `SHA256SUMS` beside it gives
the checksum of the ZIP and of the image. To check the ZIP on Windows:

```
Get-FileHash tamxos-pi4-sd.zip
```

On Linux or macOS: `sha256sum tamxos-pi4-sd.zip` (macOS: `shasum -a 256
tamxos-pi4-sd.zip`). The value must equal the line of `SHA256SUMS`.

The image holds the Raspberry Pi's boot firmware (`start4.elf`,
`fixup4.dat` and the device trees), which Broadcom allows to pass on in
this form. Its licence, `LICENCE.broadcom`, lies beside it on the card's
boot partition. So do the patches of the Bluetooth chips of the Pi 400
and the Pi 4 Model B (`BCM4345C5.hcd`, `BCM4345C0.hcd`), which Cypress
allows to pass on unchanged for its chips; their licence is
`LICENSE.cypress`. Everything else on the card is TamXOs, under the
GPL.

The image holds no keys: no password, no host key. TamXOs draws its host
key at the first start, and nobody can log in over the network until
you open a way in.

## Writing the card

Everything on the card is lost. Any of these tools does it:

- **Raspberry Pi Imager:** under *Choose OS* take *Use custom* and pick
  `tamxos-pi4-sd.zip`, under *Choose Storage* the card, then *Next*.
  Answer *No* when the Imager offers to apply OS customisation settings,
  since those are meant for Raspberry Pi OS.
- **balenaEtcher:** *Flash from file* with `tamxos-pi4-sd.zip`, *Select
  target* with the card, then *Flash!*.
- **dd** on Linux or macOS, after unzipping. Name the card's whole device
  (`lsblk` on Linux, `diskutil list` on macOS), not a partition, and
  check it twice:

  ```
  unzip tamxos-pi4-sd.zip
  sudo dd if=tamxos-<version>-pi4-sd.img of=/dev/sdX bs=4M conv=fsync status=progress
  ```

- **From the sources on Windows:** `scripts\write-stick.ps1 -Image
  <image>` from an administrator PowerShell (see *Building the card
  yourself*).

The tools write the image's 1 GiB. TamXOs grows its partition to the
card's end at the first start.

## The first start

Put the card into the Pi, connect the display to HDMI 0 (and Ethernet if
you have it), then switch the Pi on. The firmware shows its rainbow, then
TamXOs:

1. grows its partition to the end of the card and formats it;
2. draws the host key for SSH and keeps it in `/etc/ssh/host_key`;
3. draws its desktop.

The first start takes a few seconds longer than the later ones.

The card has no password, so the desktop opens tam's session without a
login, and so does the serial console. tam is the admin. Every way in
over the network is closed: `access` shows
`access ssh off, web off, viewer off, echo off`. Nothing is sent
outside the local network: DHCP asks for an address, and the time comes
from the NTP server the DHCP lease names, or else from the gateway.

`df` shows the free blocks of TamFS, which now spans the whole card;
`disks` names the card `mmc0`.

## A password and other users

In a shell window or on the serial console, as tam:

```
passwd
```

The shell asks twice for tam's new password, at least 8 characters,
and shows nothing of what you type. From then on the desktop and the
serial console ask for the login.

More users:

```
useradd bob
passwd bob
users
```

`useradd` adds a user with the role `user` and the home `/home/bob`;
`passwd bob` gives bob a password, and `users` lists everybody. `userdel
bob` removes a user again. [users.md](users.md) covers roles, homes and
keys.

## Remote access

Every way in stays closed until an admin opens it; the choice holds
across restarts.

| Command | Opens |
| --- | --- |
| `access ssh on` | SSH on port 22, with `scp` and `sftp` |
| `access web on` | the desktop in the browser over HTTP (80) and HTTPS (443) |
| `access viewer on` | the native viewer on port 5900 |
| `access ssh off` | closes it again, `web` and `viewer` alike |

`net` shows the Pi's address. From a PC on the same network, as tam with
the password set above:

```
ssh tam@<address>
```

Instead of a password, an Ed25519 key can log in: its `ssh-ed25519` line
goes into `~/.ssh/authorized_keys` of the user's home, for tam
`/.ssh/authorized_keys` ([login.md](login.md)).

## Bluetooth devices

The desktop shows the icon `Blue-tooth` on the Pi (M125), and on a PC
with a USB Bluetooth adapter plugged in at its start, where all of this
section holds too ([install.md](install.md#hardware)). The program
Bluetooth switches Bluetooth on and off, lists the paired devices and
whether they are connected, and searches, pairs, connects, disconnects
and removes them, with the mouse, the keys (arrows, Tab, Enter, Delete,
S for search, Esc) or a finger in the web desktop on a phone; the shell's
`bt` does the same ([shell.md](shell.md#bt-onoffscanlistpair-addressconnectdisconnectforgethid-address)).
Changes are for admins.

To pair a game controller such as a DualShock 4 or one that copies it:

1. Hold Share and PS on the controller until its light flashes quickly.
   PS is the round button between the sticks, on some clones a house.
2. Press Search in the program (`bt scan`); the controller shows as a
   gamepad, often named `Wireless Controller`.
3. Choose it and press Pair (`bt pair <address>`). The Pi connects,
   pairs without a PIN, or with 0000 for a controller that wants one,
   reads its HID service and opens its channels.

A controller still paired with another machine nearby, such as a PC
whose Bluetooth is on, may connect to that machine instead and then does
not answer the Pi (`the device does not answer`, 0x04): switch Bluetooth
off there or remove the controller there, then start again at step 1.

Afterwards the controller comes back by itself: press PS and it
connects within a few seconds, also after a restart of the Pi.
Disconnect ends the connection and keeps the pairing, Remove forgets the
device; a controller paired with another machine since must be paired
again. Its light shows the colour the controller picks itself, red on
some clones, since TamXOs sets none: steady while it is connected,
flashing while it searches or waits to be paired.

A connected controller is a gamepad for programs that ask for one (ADR
0162): `bt` shows it as `gamepad 0`, and `start /programs/pad.tmxl` in
a shell window of the desktop opens a window that shows its sticks,
triggers and buttons and writes each change to the program's log
(`log <id>`). Up to four controllers work at once, numbered 0 to 3 in
the order they connect; a program that did not ask gets nothing from
them ([programs.md](programs.md)). `bt hid <address>` prints a
controller's report descriptor and its last report, which helps with a
clone whose buttons come out wrong.

The Pi is visible to other devices only for two minutes after Pair or
`bt pair`, the pairing window; outside it only paired devices may
connect, and any other connection or pairing is refused. The keys of the
paired devices stay in `/etc/bt-bonds`, which only the system and
admins read.

## The serial console (optional)

Before the desktop appears, the boot lines go only to the serial
console. It also serves when no display or keyboard answers.

It needs a USB-to-serial adapter for 3.3 volts:

- its ground on pin 6;
- its receive line on pin 8 (TX of the Pi);
- its transmit line on pin 10 (RX of the Pi).

A terminal program on the PC opens the adapter's port at 115200 baud,
8 bits, no parity. Since 1.30.0 the Pi's mini UART serves these pins,
and its PL011 belongs to the Bluetooth chip; the cable and the settings
stay.

## Updating TamXOs

The card's first partition, `TAMXOS BOOT`, is FAT32 and readable on any
PC. It holds `config.txt`, the firmware and `tamxos-pi.img`, the kernel.
TamXOs shows it as `/boot`.

A newer TamXOs only needs a new `tamxos-pi.img` there; the files on the
card stay. The new kernel comes from the boot partition of the new
image:

- on Linux, mount it read-only:
  `sudo mount -o loop,ro,offset=4194304 tamxos-<version>-pi4-sd.img /mnt`;
- on Windows, a program such as 7-Zip opens the image.

Then copy `tamxos-pi.img` onto the card's `TAMXOS BOOT` from a PC and
restart the Pi with `reboot`. Over the network, `scp` and `sftp` do not
reach `/boot`, so the kernel goes into TamFS first and `cp` puts it
there:

```
scp -O tamxos-pi.img tam@<address>:
ssh tam@<address> cp /tamxos-pi.img /boot/tamxos-pi.img
```

Writing the whole image again also works, but it starts afresh and the
files on the card are lost. Copy them off first, with `scp` or onto a
USB stick.

`config.txt` tells the firmware where to load the kernel and gives the
header's pins to the serial console, the PL011 to the Bluetooth chip:

```
arm_64bit=1
kernel=tamxos-pi.img
kernel_address=0x200000
device_tree_address=0x100000
enable_uart=1
disable_overscan=1
hdmi_force_hotplug=1
```

**From before 1.30.0:** the card's old `config.txt` still has the line
`dtoverlay=disable-bt`, which keeps Bluetooth off. At its first start
the new kernel finds the file as an earlier `tamxlc sdcard` wrote it,
writes the text above and keeps the old one as `/boot/config.bak`;
`bt` says that Bluetooth comes after the next restart, so restart once
more. A `config.txt` changed by hand stays as it is: remove the line
`dtoverlay=disable-bt` yourself, then restart.

The Bluetooth chip runs better with its maker's patch, which an older
card lacks. It comes from a new card image's boot partition, or from
`build\pi-firmware` after `scripts\pi-firmware.ps1` (`BCM4345C5.hcd` for
the Pi 400, `BCM4345C0.hcd` for the Pi 4 Model B), and goes onto the
card like the kernel:

```
scp -O BCM4345C5.hcd tam@<address>:
ssh tam@<address> cp /BCM4345C5.hcd /boot/BCM4345C5.hcd
ssh tam@<address> bt on
```

`bt on` starts the chip again with the patch; `bt` then shows
`patch /boot/BCM4345C5.hcd loaded`.

## Building the card yourself

On the developer machine, in PowerShell, from the repository's root:

1. Fetch the Pi's firmware at the release TamXOs uses. It lands in
   `build\pi-firmware` and is checked by its SHA-256:

   ```
   scripts\pi-firmware.ps1
   ```

2. Build the card's image, 1024 MiB unless `--size` says otherwise:

   ```
   seed\target\release\tamxlc.exe sdcard tamxos-pi.toml
   ```

   With `--keys .env` the card also takes tam's password and the host
   key of the `.env`, the values of `scripts/init-env.ps1`, and opens
   SSH; that is for development. With `--timezone Europe/Berlin` the
   clock shows that zone.

3. Put the card into a card reader, then write the image from an
   administrator PowerShell. Everything on the card is lost:

   ```
   scripts\write-stick.ps1 -Image build\tamxos-sd.img
   ```

   The script lists the USB disks and SD cards and writes only after
   the card's number is typed a second time.

`scripts\release-assets.ps1` builds the downloads of a release in
`build\release`: the two images without keys, the viewer, `tamfs` and
`tamxlc` for Windows and Linux, the VS Code extension, and `SHA256SUMS`.

## Starting over the network (for development)

The Pi's bootloader looks at the card first, so TamXOs starts within
seconds after a power cut. When the card does not start, for example
when it is out of the Pi, the bootloader takes the firmware and the
kernel from the development PC over the network. Set it up once:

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

A new kernel goes onto the card over the network, as under *Updating
TamXOs*: `scp` into TamFS, `cp` to `/boot`, then `reboot`. For a start
without the card, run `scripts\pi-tftp.ps1`; `tamxlc netboot` puts a new
kernel into `build\pi-boot`. When the PC gets a new address, repeat
step 3 and 4.

## When something goes wrong

| What you see | What helps |
| --- | --- |
| only the rainbow, nothing more | `config.txt` or `tamxos-pi.img` is missing on the card; write it again |
| nothing at all on the display | the firmware finds no `start4.elf`: the card was not written or is broken; or the display hangs on HDMI 1 |
| the screen stays black for a few seconds | the display needs time to take the signal; the serial console shows `kernel: firmware screen WxH` once the Pi gives it |
| the Pi 4 Model B does not react to keys | plug the keyboard into a USB port directly, not through a hub without power |
| `df` shows only about 1 GiB | the card held TamXOs' files already before this start, or something lies behind TamXOs' partition; TamXOs grows only a blank partition at the end of the card |
| `ssh` is refused | the way is closed: `access ssh on`; and tam needs a password (`passwd`) or a key |
| garbled characters on the serial console | the terminal is not at 115200 baud, or the adapter is for 5 volts |
| `bt` says `failed at …: no answer from the chip` | `bt on` tries again; after an update from before 1.30.0 the card needs its restart for the new `config.txt` |
| everything turns three times slower after a while | `firmware` shows the clock and its cap: `under-voltage` wants a stronger supply (5.1 V, 3 A) or a sound card on a powered hub, the temperature limit more air |
