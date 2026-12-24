# Roadmap 10 – Bluetooth and gamepads

TamX games on the Raspberry Pi 400 are to be played with a Bluetooth
gamepad, a controller that speaks like Sony's DualShock 4. TamXOs knew no
Bluetooth: the card kept the radio's Bluetooth part off and gave its
UART to the serial console. This roadmap brings a stack of TamXOs' own,
from the radio chip up to the gamepad as an input for programs. It
follows [roadmap 9](roadmap9.md), whose milestones from M108 on rest.

The user decided: Bluetooth is on by default and switches on and off;
the serial console moves to the mini UART; the chip's patch is built in
at once and tried first without, then with it. The whole of Bluetooth
is one milestone with one version, 1.30.0, whose parts come one after
the other on one branch, with the whole suite once before its merge.

## M125 – Bluetooth (under way)

### The radio and HCI (reached on the branch)

The Bluetooth part of the Pi's radio chip comes up: its PL011 on GPIO
30 to 33 with CTS and RTS, its power through the firmware's line
`BT_ON`, the chip's start from its ROM with HCI Reset, Read Local
Version, Read Local Name and Read BD_ADDR, the maker's patch when it
lies on the card, 3 Mbaud and the board's address. A domain `bt` holds
the stack behind a transport, H4 over the UART for now. `config.txt`
gives the PL011 to the radio, a card's earlier `config.txt` is replaced
at its start, and `bt`, `bt on` and `bt off` show and switch the chip
(ADR 0159, ADR 0160, [m125-design.md](kernel/m125-design.md)).

### Pairing and devices (reached on the branch)

Inquiry with names and classes, pairing with Secure Simple Pairing and
the PIN 0000 as the fallback, link keys in `/etc/bt-bonds`, every link
authenticated and encrypted, L2CAP with the channels of HID, an SDP
client for the HID service's report descriptor and the Device ID,
connections in and out behind a queue of HCI commands and the
controller's ACL buffers; the commands `bt scan`, `bt pair`, `bt
connect`, `bt disconnect`, `bt forget` and `bt list`, and the desktop
program Bluetooth with its icon. The Pi is visible only in a pairing
window of two minutes and connectable only for paired devices (ADR
0161, [m125-design.md](kernel/m125-design.md#pairing-and-devices)).

### The gamepad (reached on the branch)

HID reports on the interrupt channel read by the controller's report
descriptor from SDP, the DualShock 4's layout of its reports 0x01 and
0x11 as the fallback; a pad layer independent of Bluetooth with the
buttons in the order of the browser's standard gamepad, the event
`EV_PAD` and the service `sys_pad`, by which the program of the top
window takes the gamepads, as for touch; `bt` names a connected
gamepad, `bt hid` shows a device's descriptor and last report; the test
program `programs/pad.tmxl` (ADR 0162,
[m125-design.md](kernel/m125-design.md#the-gamepad)).

### USB devices that come up the first time (reached on the branch)

A fix of the USB devices that an xHCI port names but whose first setup
fails, which the Lenovo showed, so a Bluetooth adapter on USB is found
at the first try: a connection that held for 100 ms before its port is
reset, the first descriptor read at the default address, the recovery
times of USB 2.0 ([m22-design.md](kernel/m22-design.md#notes-from-later-rounds)).

### Bluetooth over USB (reached on the branch)

A second transport behind the same interface: HCI over USB, commands on
the control endpoint, events on the interrupt endpoint, ACL data on
bulk, for a Bluetooth adapter on a PC such as the Lenovo. A class
driver in the domain `usb` and the transport in `bt` meet in rings of
records, neither entering the other; bulk transfers wait for data
without holding the main loop; the start skips `BT_ON` and the rate,
`bt off` sends HCI Reset, and an adapter of CSR's IDs is told from the
clones that carry them by Linux's rules. On the Lenovo a CSR8510 comes
up with the rest of M125 as on the Pi (ADR 0163,
[m125-design.md](kernel/m125-design.md#bluetooth-over-usb)).

## How the parts run

One milestone on one branch: each part brings its design-page section
in both languages, its host tests and its test on the real machines,
then the next part builds on it. Tiers 1 and 2 run for every part, the
whole suite once before the merge, then the Lenovo and the Pi.
