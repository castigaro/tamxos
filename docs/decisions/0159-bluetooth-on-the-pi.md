# ADR 0159 – Bluetooth on the Pi: the radio's UART, the domain bt and HCI

Status: accepted (1.30.0)

## Context

TamX games on the Pi 400 are to be played with a Bluetooth gamepad.
TamXOs knew no Bluetooth: the card's `config.txt` had
`dtoverlay=disable-bt`, which gave the PL011 to the serial console on
the header and kept the radio's Bluetooth part off. Milestone M125 of
[roadmap 10](../roadmap10.md) brings Bluetooth in parts; this ADR decides
the first, the chip up with its HCI basics.

What the hardware and the firmware give:

- The radio, a Cypress (now Infineon) chip of the BCM4345 family, has its
  Bluetooth part on the BCM2711's PL011 at 0xFE201000, wired to GPIO 30
  to 33 (CTS, RTS, TXD, RXD in alt3), and its power on the line `BT_ON`
  of the firmware's GPIO expander, which the mailbox sets.
- Without `disable-bt` the firmware's device tree has a node
  `brcm,bcm43438-bt` under that PL011 with `max-speed` 3000000 and the
  board's address in `local-bd-address`, and its `stdout-path` names the
  mini UART, which then serves the header's pins 8 and 10 at 115200 baud
  with `enable_uart=1`; the kernel takes the UART `stdout-path` names
  since M91a.
- The chip starts from its ROM at 115200 baud and speaks HCI over H4.
  Its vendor commands load a patch into its RAM and change its rate.
- An update replaces only `tamxos-pi.img`; the cards in use keep their
  `config.txt`.

## Decision

- **The console moves to the mini UART:** `tamxlc sdcard` writes
  `config.txt` without `dtoverlay=disable-bt` and puts no overlay on the
  card; pins, rate and cable stay. At its start on a Pi, TamXOs compares
  `/boot/config.txt` with every text an earlier `tamxlc sdcard` wrote,
  the kernel's name aside: word for word one of them, it writes the old
  one as `/boot/config.bak` and the new text as `config.txt`, reads it
  back and logs it; Bluetooth comes after the next restart. A file
  changed by hand, or a `config.bak` that holds something else, stays,
  and `bt` names the change needed.
- **A domain `bt`** holds the stack, as `net` holds the network's:
  - the transport carries HCI packets between the stack and the
    controller behind four operations (send a packet of an H4 type, hand
    what arrived to `bt_packet`, set the host side's rate, forget what is
    under way), so a USB transport can come later without a change
    above it;
  - the Pi's transport is H4 over the PL011 at 115200 and then the
    node's 3 Mbaud with CTS and RTS; its receive interrupt moves the
    bytes into a ring that the main loop drains in the domain, the
    sending waits for room in the FIFO;
  - every packet from the radio is foreign input: H4 keeps a packet only
    when it fits, an event is read only when its lengths agree, and a
    patch file is checked whole before its first record goes out.
- **The start**, a step machine that the first core pumps and that asks
  it for what lies outside the domain (`BT_ON` through the mailbox, the
  patch file from `/boot`): `BT_ON` low, high, then HCI Reset, Read Local
  Version, Read Local Name, Read BD_ADDR; the patch the chip's LMP
  subversion names when it lies on the card (ADR 0160); the rate, the
  board's address with the vendor's Write BD_ADDR, the address read
  back. The boot waits for the start up to 5 s, so its lines reach the
  boot log.
- **On by default:** `bt on` and `bt off` switch `BT_ON`, admins only,
  and `/etc/bt` keeps the choice; `bt` shows the state, the chip's
  version, maker and address, the patch and `config.txt`.
- **Not yet:** no scan is on, neither inquiry nor page; pairing, the
  connections and the gamepad follow in M125's later parts.
- The vendor's steps were learned from Linux's
  `drivers/bluetooth/btbcm.c` and `hci_bcm.c`, BlueZ's
  `hciattach_bcm43xx.c` and `drivers/gpio/gpio-raspberrypi-exp.c`, not
  copied (ADR 0119).

## Consequences

- The PL011 belongs to the radio: the console on the header is the mini
  UART, whose rate hangs on the VPU's clock, which `enable_uart=1` holds.
- A card from before 1.30.0 restarts twice after its update: once for
  the kernel, once for its new `config.txt`.
- Interrupts of a device beside PCI reach a driver on the Pi for the
  first time; the GIC's SPI for the PL011 is attached at boot.
- The x86 kernel carries the domain and the command, which says that the
  machine has no Bluetooth chip, until the USB transport comes.
