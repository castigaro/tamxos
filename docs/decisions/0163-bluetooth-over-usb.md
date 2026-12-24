# ADR 0163 – Bluetooth over USB: a class driver in usb, rings to bt

Status: accepted (1.30.0)

## Context

The Lenovo has no Bluetooth of its own; a USB adapter of CSR's IDs
0a12:0001 is plugged in, a class you find on many cheap sticks, often
clones of CSR's chip under its IDs. ADR 0159 made the stack's transport
exchangeable for this: above `bt_tr_send` and `bt_packet` nothing knows
how packets travel. The Bluetooth Core Specification (5.4, Vol 4 Part
B) carries HCI over USB on an interface of class e0, subclass 01,
protocol 01: commands as a class request on the control endpoint,
events on an interrupt endpoint, ACL data on bulk endpoints, SCO on
isochronous ones. Two things stood in the way:

- The domain `bt` enters no other domain, and USB lives in the domain
  `usb`, entered from the main loop on the first core.
- The xHCI driver had bulk transfers only as synchronous calls of up to
  5 s for storage, while an adapter's ACL data comes whenever a device
  sends it.

## Decision

- **A class driver in the domain usb** (`kernel/usb/bthci.tmxl`): the
  enumeration drives the first such interface in its alternate setting
  0 that has an interrupt endpoint in and bulk endpoints in and out, as
  the kind `bluetooth`; the SCO interface stays unused, a second adapter
  is listed and left alone. Commands go one at a time through
  `xhci_control`, events come in transfers of 64 bytes, ACL data in
  transfers of 1024 bytes and out one packet per transfer.
- **Asynchronous bulk transfers in xHCI:** `xhci_submit_bulk` queues one
  Normal TRB straight from the caller's buffer, which crosses no 64 KiB
  boundary, and reports its end through `xhci_done` as an interrupt
  transfer does; one per endpoint at a time, a halted endpoint reset
  before the next. The synchronous `xhci_bulk` refuses an endpoint with
  one pending.
- **Rings between the domains** (`kernel/bt/usbring.tmxl`): two rings
  of records (kind, flags, length, bytes) and the adapter's identity
  (a number new with each adapter, whether it is there, whether the
  domain `bt` takes its packets, its IDs and bcdDevice) are shared
  statics, read and written through atomics; neither domain enters the
  other. The class driver puts each transfer from the adapter into one
  ring, flagged when it ended short, and sends what the other ring holds
  from `usb_poll`; the domain's transport fills that ring and drains the
  first from `bt_pump`.
- **The transport of the domain** (`kernel/bt/usb.tmxl`) cuts events and
  ACL data out of the transfers with a receiver of H4 each, the type put
  before each packet, so H4's checks of the lengths hold: a packet may
  span transfers and a transfer hold several, as Linux's btusb reads
  them, and a packet that a short transfer ends before its length is
  dropped and counted, since a short packet ends a USB transfer.
- **The start without the Pi's steps:** `bt_use` takes the transport's
  kind, UART or USB. A USB adapter has no rate, no line `BT_ON` and no
  hold: its start begins at HCI Reset, `bt off` sends HCI Reset, which
  ends its links and scans, since its power stays, and `bt on` starts
  from the reset again. The Broadcom patch goes only to a chip whose
  maker in Read Local Version is Broadcom, Cypress or Infineon.
- **Clones:** the transport judges an adapter of CSR's IDs by its Read
  Local Version and bcdDevice with the rules of Linux's btusb (the
  maker, the HCI revision against the LMP subversion, the firmware build
  against the Bluetooth version it claims, release 0x0134), and `bt`
  and the boot log name what it is. Linux's quirks for clones skip
  commands that TamXOs never sends; its suspend of a clone once, which
  some clones need before their bulk endpoint gives data, is not done.
- **The first core** takes an adapter the USB scan found when the boot
  step runs on a machine without a Bluetooth node, and later in the main
  loop one plugged in or let go; the desktop's icon comes with an
  adapter present at the start. The steps were learned from the
  specification and from Linux's `drivers/bluetooth/btusb.c`, not
  copied (ADR 0119).

## Consequences

- The Lenovo has Bluetooth: `bt`, `bt on` and `bt off`, the pairing
  window, the paired devices in `/etc/bt-bonds`, the program Bluetooth
  and the gamepads work there as on the Pi.
- A clone that delivers no ACL data before a suspend finds devices but
  cannot pair them; `bt` names it a clone.
- Adapters whose chips need their maker's firmware first, such as
  Intel's and Realtek's, start on their ROM, if at all; no firmware is
  loaded over USB.
- An adapter plugged in after the start works, but its desktop icon
  waits for the next start.
