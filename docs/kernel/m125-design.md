# M125 – Bluetooth (1.30.0)

The milestone of [roadmap 10](../roadmap10.md) brings Bluetooth to
TamXOs in parts on one branch. This page holds the details of each part
as it comes; ADR 0159 decides the stack's shape, ADR 0160 the chip's
patch, ADR 0161 pairing, the links and the paired devices, ADR 0162 the
gamepads for programs, ADR 0163 Bluetooth over a USB adapter.

| Part | State |
| --- | --- |
| The radio and HCI | reached: below |
| Pairing and devices | reached: [below](#pairing-and-devices) |
| The gamepad | reached: [below](#the-gamepad) |
| USB devices that come up the first time | reached: [m22-design.md](m22-design.md#notes-from-later-rounds) |
| Bluetooth over USB | reached: [below](#bluetooth-over-usb) |

The vendor's steps were learned from Linux's
`drivers/bluetooth/btbcm.c`, `drivers/bluetooth/hci_bcm.c`,
`drivers/bluetooth/hci_ldisc.c` (the flow control around power-up) and
`drivers/gpio/gpio-raspberrypi-exp.c`, and from BlueZ's
`tools/hciattach_bcm43xx.c`, not copied (ADR 0119).

## Files

| File | Holds |
| --- | --- |
| `kernel/bt/h4.tmxl` | H4: a packet cut from the byte stream by its header's length, `H4Rx`, `h4_rx_byte`, `h4_put` |
| `kernel/bt/hci.tmxl` | HCI: `hci_command`, `hci_event_read` with `HciEvent`, the return parameters of version, address and name |
| `kernel/bt/bcm.tmxl` | Broadcom's and Cypress' vendor part: the vendor opcodes, the patch file by subversion, the makers, the records of a `.hcd` file |
| `kernel/bt/bt.tmxl` | the domain `bt`: the transport, the start's steps, what the first core is asked for, `BtInfo`; once ready every packet goes to `link.tmxl` |
| `kernel/bt/link.tmxl` | the links: the queue of HCI commands, ACL data out and its reassembly in, the events after the start, security, the pairing window, the inquiry, the operations of the shell, `BtDevInfo`, `BtOpInfo`, `BtRadio` |
| `kernel/bt/l2cap.tmxl` | L2CAP: the signalling channel, the channels of a link, their configuration, frames |
| `kernel/bt/sdp.tmxl` | the SDP client: data elements, the requests, the responses, the HID record and the Device ID |
| `kernel/bt/dev.tmxl` | the paired devices with their keys and the devices found; the text of `/etc/bt-bonds`; addresses as text; the kind from the class of device |
| `kernel/bt/hid.tmxl` | where HID's channels arrive: `bt_hid_up`, `bt_hid_down`, `bt_hid_data`, `bt_hid_descriptor`; the pads' slots `BtPad`, `bt_pad_take`, a device's last report |
| `kernel/hidpad.tmxl` | a pad's HID reports, independent of the transport: `hp_parse` walks a report descriptor into `HpMap`, `hp_read` reads a report, `hp_ds4` the DualShock 4's layout |
| `kernel/pad.tmxl` | the pad layer: `PadState`, the words of `EV_PAD`, the first core's numbers of the pads, `pad_post` and the desktop's hook `pad_sink` |
| `kernel/bt/uart.tmxl` | the Pi's transport: the PL011, its pins, its interrupt and ring, H4 over it |
| `kernel/bt/usb.tmxl` | the USB transport: the records of the rings cut into packets, `btx_take`, `btx_send`, `btx_poll`, what the adapter is (`btx_clone`) |
| `kernel/bt/usbring.tmxl` | the shared part of the domains `usb` and `bt`: the adapter's words `btr_dev` and the rings `btr_rx` and `btr_tx` with `btr_put` and `btr_get` |
| `kernel/usb/bthci.tmxl` | the class driver in the domain `usb`: `bth_setup`, the transfers in as records, `bth_pump` with the commands and the ACL data out |
| `kernel/usb/usb.tmxl`, `kernel/usb/xhci.tmxl` | the kind `bluetooth` and its interface in `usb_parse_config`, the device's bcdDevice; `xhci_submit_bulk`, a bulk transfer reported through `xhci_done` |
| `kernel/bt/piconf.tmxl` | every `config.txt` an earlier `tamxlc sdcard` wrote, the current one, and `piconf_plan`, what the start does with the card's |
| `kernel/btcore.tmxl` | the first core: the offer, `bt_boot`, the check of `config.txt`, a USB adapter taken and let go (`btc_usb_watch`), `/etc/bt`, `/etc/bt-bonds`, the pump, `BT_ON`, the patch file, `bt_switch`, `bt_status`, the shell's `bt_go_*` and `bt_get_*` |
| `kernel/shellbt.tmxl` | the command `bt` with its words, `bt hid`, and the shell's mode `SHELL_INPUT_BT` |
| `programs/bluetooth/` | the desktop program Bluetooth (`main.tmxl`) and how it reads the shell's answers (`text.tmxl`) |
| `kernel/desktop.tmxl`, `kernel/deskshort.tmxl`, `kernel/deskcore.tmxl` | the icon of Bluetooth on a board with a Bluetooth chip, its key `bluetooth` in `~/.desktop`, its start; a window's `pad`, `desktop_pad`, `desktop_program_pad`, `desk_pad_in` |
| `kernel/proc.tmxl`, `lib/sys.tmxl` | `PROC_SYS_PAD` 73 and `PROC_EV_PAD` 15; `sys_pad`, `EV_PAD`, the `PAD_*` constants, `pad_axis` |
| `programs/pad.tmxl` | the test program: a pad's buttons, triggers and sticks on screen and in the log |
| `kernel/arch/a64/boot.tmxl` | `a64_bt_boot`: the node, its interrupt, the line `BT_ON`, the clock |
| `kernel/arch/a64/mbox.tmxl` | `arch_fw_gpio`: the firmware's GPIO expander (stand-ins on x86 and in host tests) |
| `kernel/domain.tmxl` | `domain bt` |
| `seed/src/sdcard.rs` | `config.txt` without `disable-bt`, the patches on the card |
| `scripts/pi-firmware.ps1` | the patches and their licence at the pinned release |

## The hardware

| What | Where |
| --- | --- |
| the radio's UART | the PL011 `serial@7e201000` at 0xFE201000, GIC SPI 121 (153), its node's child `bluetooth` (`brcm,bcm43438-bt`) with `max-speed` 3000000 and `local-bd-address`, which the firmware fills |
| its pins | GPIO 30 CTS0, 31 RTS0, 32 TXD0, 33 RXD0, all alt3; the firmware leaves them inputs, so the kernel sets them, with pull-ups on 30 and 33 |
| its clock | 48 MHz from the mailbox's clock 2 |
| its power | line 0 of the firmware's GPIO expander, named `BT_ON` in `gpio-line-names` of `raspberrypi,firmware-gpio`; the mailbox's tags 0x00030043 (get config), 0x00038043 (set config), 0x00038041 (set state) and 0x00030041 (get state) take the line as 128 + 0 |
| the console | the mini UART `serial@7e215040`, which `stdout-path` names once `disable-bt` is gone |

The firmware answers a tag that sets a line with status 0 in the first
word but leaves the tag's response bit clear, so `arch_fw_gpio`
checks that bit only for a tag that reads, and reads the line back
after setting it.

### The chips

| Board | Chip | ROM's Read Local Version | ROM's name | patch | after the patch |
| --- | --- | --- | --- | --- | --- |
| Pi 400 | CYW43456 | HCI 8, revision 0x0000, LMP 8, subversion 0x6606, maker 15 (Broadcom) | `BCM4345C5` | `BCM4345C5.hcd`, 235 records | HCI 9 (Bluetooth 5.0), revision 0x0454, LMP 9, name `BCM43456 37.4MHz Raspberry Pi BT` |
| Pi 4 Model B | CYW43455 | subversion 0x6119 (btbcm's table, not yet seen on a board) | `BCM4345C0` | `BCM4345C0.hcd`, 323 records | – |

The ROM answers with the address `aa:aa:aa:aa:aa:aa`, the same on every
board; the start writes the board's address from `local-bd-address`
with Write BD_ADDR and reads it back.

## The domain bt

```
domain bt                     the stack; enters no other domain
```

Everything of the stack is `in bt`. The first core enters it from the
main loop and from the shell; what lies outside it, the mailbox and the
files of `/boot`, the domain asks the first core for (`bt_want`).

### The transport

The stack knows no UART. A transport hands it HCI packets and takes its
own, behind the hooks of `kernel/bt/bt.tmxl`, which `bt_use` sets:

| Hook | Does |
| --- | --- |
| `bt_tr_send(kind, p, n) -> bool` | sends one packet of an H4 type (`H4_COMMAND`, `H4_ACL`, `H4_SCO`) with its header and payload; false when it does not go |
| `bt_tr_poll()` | hands every packet that arrived since to `bt_packet(kind, p, n)`, with the H4 type `H4_EVENT`, `H4_ACL` or `H4_SCO` |
| `bt_tr_rate(rate) -> bool` | sets the host side's rate; a transport of the kind `BT_TR_USB` has none, and its start skips the vendor's rate |
| `bt_tr_flush()` | forgets what was under way after the chip lost its power |
| `bt_tr_hold(hold)` | holds the controller's sending off while it powers up |
| `bt_tr_ver(v)` | learns from the chip's Read Local Version, as a USB adapter tells a clone by it; `bt_use` clears it |

`bt_use` takes the transport's kind, `BT_TR_UART` or `BT_TR_USB`. A USB
adapter keeps the packets' kinds: commands to the control endpoint,
events from the interrupt endpoint, ACL data on bulk, no rate, no
`BT_ON` and no hold ([below](#bluetooth-over-usb)). The layers above,
from HCI to HID, see only `bt_packet` and `bt_tr_send`.

### The Pi's transport

```
GIC SPI 153 ─► btu_irq (irq):      ICR, FIFO ─► btu_ring (shared, 4096 bytes), irq_wake
main loop  ─► bt_poll_first ─► enter bt ─► bt_pump ─► btu_poll: ring ─► h4_rx_byte ─► bt_packet
bt_send ─► btu_send: type byte, then the bytes, each once the FIFO has room
```

- `a64_bt_boot` masks the PL011's interrupts (`btu_quiet`) before it
  enables the SPI, since the handler touches the UART only after
  `btu_start` published its base.
- The UART runs 8N1 with its FIFOs at half, RTS and CTS by the
  hardware; `btu_set_rate` waits until it is no longer busy, then sets
  the divisor in 64ths of the 48 MHz clock (115200: 26 + 3/64, 3 Mbaud:
  exactly 1).
- **The hold:** a Broadcom chip that finds its CTS asserted when its
  power comes starts in autobaud mode, where it answers only HCI Reset
  and Download Minidriver and nothing else, Read Local Version neither.
  So RTS stays off (`BTU_CR_HELD`) from `BT_ON` low until the first
  command, as Linux's `hci_uart_set_flow_control` does around the
  power-up.
- A byte to send waits for room at most 4000000 spins of the flag
  register, then the packet counts as not sent.

### The start

| Step | Does | Then |
| --- | --- | --- |
| `BT_STEP_LOW` | the transport holds; asks for `BT_ON` low | 20 ms |
| `BT_STEP_HIGH` | asks for `BT_ON` high; the ring emptied, 115200 baud | 150 ms |
| `BT_STEP_RESET` | the hold ends; HCI Reset | 100 ms, as btbcm waits |
| `BT_STEP_VERSION` | Read Local Version: HCI, LMP, maker, subversion | |
| `BT_STEP_NAME` | Read Local Name, its printable start; a refusal does not end the start | |
| `BT_STEP_ADDR` | Read BD_ADDR | the patch, unless the chip runs it |
| `BT_STEP_PATCH` | asks the first core for `/boot/<name>` of the subversion | |
| `BT_STEP_PATCH_RATE` | Update UART Baud Rate (0xFC18) to the node's rate, then the UART | 20 ms |
| `BT_STEP_MINIDRIVER` | Download Minidriver (0xFC2E) | 50 ms |
| `BT_STEP_RECORD` | each record of the file as the command it is (Write RAM 0xFC4C, Launch RAM 0xFC4E last) | after Launch RAM the UART back at 115200, 250 ms, then Reset again |
| `BT_STEP_RATE` | Update UART Baud Rate to the node's rate, then the UART | 20 ms |
| `BT_STEP_WRITE_ADDR` | Write BD_ADDR (0xFC01) with the address of `local-bd-address`, when not all zero | |
| `BT_STEP_CONFIRM` | Read BD_ADDR | ready |

- Each command waits 2 s for its Command Complete with its opcode; a
  Command Status with an error, a status other than 0 or a Hardware
  Error ends the start with the reason and the chip's code.
- A patch without a file or with a damaged one leaves the chip on its
  ROM and the start goes on; a failure during the download leaves the
  patch stopped.
- The boot waits for the start up to 5 s (`btc_settle`), so its lines
  are in the boot log before the console's login; on the Pi 400 it took
  well below a second with the patch.
- `bt off` takes `BT_ON` low and ends the start; `bt on` starts again
  from `BT_ON` low, the patch included.

### What the first core is asked for

`bt_pump(now)` returns `BT_WANT_*` bits; `bt_poll_first` does them and
answers:

| Bit | First core | Answer |
| --- | --- | --- |
| `BT_WANT_LOW`, `BT_WANT_HIGH` | `arch_fw_gpio(line, 0 or 1)` | `bt_powered(high, ok, now)` |
| `BT_WANT_PATCH` | reads `/boot/` + `bt_patch_name` into frames of `pmm` | `bt_patch_give(found, mem, n, now)` |
| `BT_WANT_FREE` | frees those frames | `bt_patch_freed()` |
| `BT_WANT_SAVE` | writes `bt_bonds_save`'s text as `/etc/bt-bonds` | `bt_bonds_unsaved(now)` when it could not, which tries again after 30 s |

## Foreign input

- H4 keeps at most 1028 bytes, an ACL header and 1024 bytes of data; a
  longer packet is skipped to its end by the length its header gives
  and counted, a byte that starts no packet is junk.
- `hci_event_read` reads no field before the event's length and its
  code's size agree; Command Complete, Command Status and Hardware Error
  are read, every other code counts as not waited for.
- Return parameters are read only at their exact length with status 0.
- A patch file is taken only whole: at most 256 KiB of complete
  records, every one Write RAM with an address and data, Launch RAM with
  its address alone last.
- After the start every event is read only when its parameters have
  the length its code has (`hci_ev_len`); inquiry results and Number of
  Completed Packets only when their count and their bytes agree, an
  extended inquiry response's fields only within their lengths.
- ACL data is taken only with a header whose length matches the packet
  and a handle of a link that is up; L2CAP frames, signalling commands,
  configuration options and SDP data elements as below.

## config.txt

| Variant | Written by | Heading | `disable-bt` | `hdmi_force_hotplug=1` |
| --- | --- | --- | --- | --- |
| 1 | 1.12.0 to 1.13.1 | Raspberry Pi 400 | yes | no |
| 2 | 1.13.2 to 1.18 | Raspberry Pi 400 | yes | yes |
| 3 | 1.19.0 to 1.29 | Raspberry Pi 4 family | yes | yes |
| current | 1.30.0 | Raspberry Pi 4 family | no | yes |

`btc_config_check` runs once per start on a board with a Bluetooth
node: `/boot/config.txt` word for word one of the variants, with any
kernel name of up to 64 bytes of letters, digits, `.`, `-` and `_`,
becomes the current text with that name; the old one goes to
`/boot/config.bak` first, unless that file holds something else, and
the new one is read back. The FAT writer writes a new chain before the
directory entry points to it, so the other files of `/boot` stay as
they are. A file changed by hand stays; while the tree keeps the radio
off, `bt` says to remove `dtoverlay=disable-bt`.

## Pairing and devices

ADR 0161 decides this part. The order of a connection's events, the
inquiry results read as records and the event mask were learned from
Linux's `net/bluetooth/hci_event.c` and `hci_core.c`, the page without
an inquiry (page scan repetition mode R2, the packet types) from
`net/bluetooth/hci_conn.c`, the answer pending while authentication runs
and the configuration's options from `net/bluetooth/l2cap_core.c`, and
SDP before the HID channels, control before interrupt, from BlueZ's
`src/sdp-client.c` and `profiles/input/device.c`; nothing was copied
(ADR 0119).

### After the start

When the start reaches ready, `bt_link_ready` queues the setup:

| Command | Parameters |
| --- | --- |
| Set Event Mask (0x0C01) | `HCI_EVENT_MASK`: the default mask with the extended inquiry result, the key refresh and the events of Secure Simple Pairing, bit n for the event code n + 1 |
| Read Buffer Size (0x1005) | the controller's ACL packet length and number of buffers |
| Write Simple Pairing Mode (0x0C56) | on |
| Write Inquiry Mode (0x0C45) | 2: results with RSSI and extended inquiry responses |
| Write Class of Device (0x0C24) | 0x000104, a desktop computer |
| Write Local Name (0x0C13) | `TamXOs`, 248 bytes |
| Write Default Link Policy Settings (0x080F) | role switch and sniff, as Linux sets them |
| Write Scan Enable (0x0C1A) | as [the pairing window](#the-pairing-window) says |

The Pi 400 answers each with status 0.

### Commands and data

- **The queue:** `bt_hcmd(opcode, p, n, tag)` takes a command into 16
  slots of 264 bytes; one command waits for its Command Complete or
  Command Status at a time, sent once the controller's
  Num_HCI_Command_Packets is above 0, at most 2 s, then given up and
  counted. The tag says what the command is for, a link or a found
  device; a status other than 0 goes to `bt_q_failed`, which ends what
  waited for it (the inquiry, a page, a link's security, a name).
- **ACL out:** `bt_acl_send(li, cid, p, n)` sends an L2CAP frame as one
  ACL packet (boundary 0x02, the start of a flushable frame); no frame
  is cut into fragments, so a frame takes at most 160 bytes of payload
  and the controller's packet length. Up to 8 packets wait for the
  controller's buffers, which Read Buffer Size counts and Number of
  Completed Packets gives back; a link that ends gives back its packets
  in flight, as the specification says.
- **ACL in:** each link reassembles one frame of up to 1024 bytes from a
  start (boundary 0x02 or 0x00) with the L2CAP length and the
  continuations (0x01). A start of fewer than 4 bytes, a continuation
  without a start or past the frame, and a frame longer than 1024 bytes
  with its continuations are dropped and counted.

### The links

| State | |
| --- | --- |
| `BT_LINK_PAGING` | our Create Connection (0x0405) went out |
| `BT_LINK_ACCEPTING` | the device's Connection Request was accepted (0x0409, staying peripheral) |
| `BT_LINK_UP` | Connection Complete with a handle; security as below |
| `BT_LINK_CLOSING` | our Disconnect (0x0406) went out |

Every link that comes up asks for authentication (0x0411); the
controller asks for the link key, which only a paired device gets
(Link Key Request Reply, 0x040B), else the pairing runs; then
encryption (0x0413). Encryption Change with encryption on secures the
link once (`bt_link_secured`); a refusal, encryption off, a failed
authentication or 30 s without encryption end the link. A link nobody
asked for, or one whose operation was given up, is ended.

```
bt pair <address>: the pairing window opens
  Create Connection ─► Connection Complete ─► Authentication Requested
  Link Key Request ─► Negative Reply (not paired)
  IO Capability Request ─► NoInputNoOutput, no OOB, general bonding
  User Confirmation Request ─► Reply           (or PIN Code Request ─► 0000)
  Link Key Notification ─► kept in the table, /etc/bt-bonds written
  Authentication Complete ─► Set Connection Encryption ─► Encryption Change
  SDP: the HID service, the Device ID ─► HID control (0x11) ─► HID interrupt (0x13) ─► bt_hid_up
PS pressed later:
  Connection Request (paired) ─► Accept ─► Connection Complete ─► Authentication Requested
  Link Key Request ─► Reply with the key ─► Authentication Complete ─► encryption
  the device's L2CAP requests for 0x11 and 0x13, answered pending until then, are taken ─► bt_hid_up
```

What a link is for: `BT_JOB_PAIR` and `BT_JOB_CONNECT` open the HID
channels themselves after SDP, `BT_JOB_IN`, a device that connected by
itself, waits for the device to open them. SDP runs when the paired
device has no report descriptor yet. An operation of the shell has
steps (`BT_OPS_PAGING` to `BT_OPS_DONE` or `BT_OPS_FAILED` with the
reason and the chip's code), a deadline of 60 s for a pairing and 30 s
for a connection, and one runs at a time.

### The pairing window

| | Scan enable | Connection Request of a device not paired | IO Capability, User Confirmation, PIN Code Request | Link Key Notification of a new device |
| --- | --- | --- | --- | --- |
| window open, 2 minutes | inquiry and page scan (3) | accepted | NoInputNoOutput with general bonding; yes; 0000 | kept |
| closed, a device paired | page scan (2) | refused, reason 0x0F | negative, pairing not allowed (0x18) | ignored |
| closed, none paired | none (0) | refused | negative | ignored |

The window opens with `bt pair` and the program's Pair and closes two
minutes after the last of them; the log says both. A debug key (type 3)
is never kept. A changed combination key keeps the type of the key it
replaces.

### L2CAP

- The signalling channel (CID 1) reads each command only after its
  header and its length agree with what is left of the frame: connection
  and disconnection requests and responses, configuration, echo,
  information (no extended features), command reject; a command of the
  wrong length or an unknown code is rejected as not understood, one for
  a channel that does not exist as an invalid CID.
- Up to four channels per link, our identifier 0x0040 plus the link's
  index times four plus the channel's place; basic mode only, receiving
  an MTU of 672. Our configuration request names the MTU alone; theirs
  may name an MTU of at least 48, which is what we send at most, a flush
  timeout, QoS and FCS; another mode is answered unacceptable with basic
  mode, an MTU below 48 with 48, an unknown option that is no hint as
  unknown. An MTU of ours they refuse is tried again with theirs, up to
  three times.
- A device's channel request is taken for HID's control (0x11) and
  interrupt (0x13) only, from a paired device or one pairing in the
  window, one channel per protocol and identifier; SDP is not served
  (PSM not supported), a device neither paired nor pairing gets a
  security block. Until the link is encrypted the answer is pending
  with authentication pending.
- A channel that takes 20 s to open or to close ends. Data on a channel
  that is not open, or longer than our MTU, is dropped.

### SDP

After a link is encrypted, a paired device without a report descriptor
yet is asked over a channel to PSM 1, one query at a time, 15 s at
most:

1. a service search attribute request for the HID service (UUID 0x1124)
   with the attributes 0x0100 (the service's name) and 0x0206 (the HID
   descriptor list), at most 600 bytes per answer, continued while the
   answer carries a continuation state, up to 2048 bytes in all;
2. the same for the Device ID (UUID 0x1200) with the range 0x0201 to
   0x0202, vendor and product.

`sdp_de` reads a data element only within its container: a type or size
the specification does not have, or a length past the container, ends
the reading. The first report descriptor (type 0x22) of the descriptor
list is kept with the paired device, cut at 1024 bytes with `hid_cut`
set, the service's name when the device had none, and vendor and
product of two bytes each. An error response, a broken answer or one
too long ends that query; the link goes on to the HID channels anyway.

### The paired devices

`bt_bonds`, 8 entries of `BtBond`: the address, the link key and its
type, the class of device, the Device ID's vendor and product, the name
(48 bytes, bytes below a space become `?`, a UTF-8 character cut off at
the end goes), the report descriptor's length (its bytes in
`bt_bond_hid`, 1024 per entry) and the reports since the start.
`/etc/bt-bonds`, owned by the system with the bits 60:

```
tamxos bt bonds 1
dev 11:22:33:44:55:66 <32 hex digits of the key> 04 002508 054c 09cc Wireless Controller
hid 05010905a101...
```

- `btc_bonds_load` reads it once `/etc` is mounted, also after an
  unlock, into the table: a device paired already stays, a line that
  does not parse is skipped and counted (`bt` names them), a file with
  another first line is not read. A table that held a device before is
  written back with both.
- `bt_pump` asks for `BT_WANT_SAVE` while the table is newer than the
  file; `btc_bonds_write` writes it through `etc_write` once the file was
  read, and tries again after 30 s when it could not. The buffer of
  24 KiB is cleared after each read and write.

### For the gamepad

[The gamepad](#the-gamepad) fills in `kernel/bt/hid.tmxl`; the link layer calls:

| Procedure | When |
| --- | --- |
| `bt_hid_up(dev)` | both HID channels of paired device `dev` are open on an encrypted link |
| `bt_hid_data(dev, intr, p, n)` | a payload of `n` bytes, at most 672, on the interrupt channel (`intr`) or the control channel; a report starts with its HID header, 0xA1 for input data |
| `bt_hid_down(dev)` | either channel closed or the link ended |

It could send with `bt_hid_send(dev, intr, p, n)` and finds the report
descriptor with `bt_hid_descriptor(dev, &len)`; `bt_bonds[dev]` has the
vendor and product (`BT_NO_DEV` when the device has no Device ID) and
counts the reports for `bt`.

### The shell and the program

- The shell waits for `bt scan`, `bt pair <address>` and `bt connect`
  in the mode `SHELL_INPUT_BT`: `shell_pump` prints the devices found
  as their names settle, an operation's steps as they change, and the
  end with the prompt; q or Ctrl+C stops the waiting, an SSH session
  keeps its channel open meanwhile. Desktop shell windows are pumped in
  this mode as in `top`'s.
- The program Bluetooth runs `keymap`, `bt` and `bt list` in a hidden
  pane, every 3 s anew while nothing else runs, `bt scan` with the
  devices as they come, and the operations; it shows the radio, the
  window's seconds left, the paired devices with their state, the
  devices found that are not paired, the buttons On or Off, Search,
  Pair, Connect, Disconnect and Remove, enabled where they apply, and the
  last line of an operation. Rows and buttons grow in phone mode.
- It is embedded in the kernel; `kernel_bt_icon` shows its icon after
  the six fixed ones (and the installer's or the guests'), labelled
  `Blue-` and `tooth`, on a board with a Bluetooth node.

### On the Pi 400

The setup answered with status 0, `bt` said `not connectable, no device
is paired`; `bt scan` found nothing in a house without a visible device,
and a PC whose Bluetooth settings were open with its name and the kind
`computer`; `bt pair` made the Pi visible for 120 s, and the window
closed after two minutes, scan enable back to none; the kernel's
compiler on the Pi checked and started the program. A table of one
paired device in `/etc/bt-bonds` was read at the start and turned page
scan on, `bt connect` to it ran into the page timeout (0x04), and `bt
forget` wrote the file anew, owned by the system with the bits 60. The
program on the Pi's screen found the controller of the hand test, but
both pages to pair it timed out (0x04): the controller was still paired
with a PC nearby and, by that PC's record, connected to it at that time.
Pairing, connecting and reconnecting a controller wait for the hand test
of the milestone.

## The gamepad

ADR 0162 decides this part. The HID items and their usages were learned
from the HID specification 1.11 and its usage tables, the DualShock 4's
reports 0x01 and 0x11, its button order and that report 0x11 starts two
bytes later from Linux's `drivers/hid/hid-sony.c` and
`drivers/hid/hid-playstation.c`; nothing was copied (ADR 0119).

```
interrupt channel ─► bt_hid_data: counted, the last 64 bytes kept ─► 0xA1? ─► hp_read(map) ─► PadState, fresh when it changed
bt_pump: a pad fresh or gone ─► BT_WANT_PAD
first core: btc_pads ─► bt_pad_take ─► pad_post(PAD_SRC_BT, slot): a number 0 to 3 ─► pad_sink = desk_pad_in
desk: desktop_pad keeps the pad's words ─► EV_PAD to the top window's program when it asked (sys_pad)
```

### Which device is a pad

`bt_hid_up` gives a paired device one of four slots (`BtPad`) when
`bt_pad_map` finds a way to read it:

| Device | Read by | Buttons |
| --- | --- | --- |
| a descriptor with a pad's fields | `hp_parse`'s map | the DualShock 4's order when the Device ID is Sony's (054c) or the descriptor declares report 0x11 as the vendor's, else their HID order |
| no usable descriptor, Sony's Device ID | the DualShock 4's layout | its order |
| no descriptor, the class of a gamepad or joystick | the DualShock 4's layout | its order |
| anything else (a keyboard, a mouse) | – | – |

A fifth pad is logged and not read. The log names how a pad reads.

### The descriptor

`hp_parse` walks the items once: global (usage page, logical minimum and
maximum, report size, ID and count, push and pop four deep), local
(usages, up to 16 per main item, the last repeating, or a usage range;
a four-byte usage carries its page) and main (input, collection, end
collection; output and feature add nothing). It keeps each variable
input field of a wanted usage inside an application collection of a
joystick (0x04), gamepad (0x05) or multi-axis controller (0x08) of the
generic desktop page, at most 48, with its report ID, bit offset, size
of at most 32 bits and logical range, the maximum read unsigned when the
minimum is not negative; and for each of at most 16 input report IDs its
bits and whether it has the pad's fields or the vendor's (page 0xFF00
and above). Padding, arrays and fields outside such a collection only
move the offset.

| Usage | Becomes |
| --- | --- |
| X, Y | the left stick |
| Z, Rz | the right stick, when both are there; Rx and Ry are then the triggers L2 and R2 |
| Rx, Ry | the right stick, when Z and Rz are not both there |
| brake, accelerator (simulation page 0xC5, 0xC4) | L2, R2 |
| hat switch | the hat, eight ways over a logical range of 8 values, four over 4, none outside it |
| d-pad up, down, right, left (0x90 to 0x93) | the d-pad's bits |
| button 1 to 28 | the DualShock 4's order: square west, cross south, circle east, triangle north, L1, R1, L2, R2, Share, Options, L3, R3, PS, touchpad; otherwise button n is bit n - 1 up to 12 and bit n + 3 from 13, past the d-pad |

The walk ends early, keeping what it found and setting `cut`, at an item
cut off, a long item past the end, a report size above 255, a count
above 4096, more than 48 fields or 16 IDs, or a report of more than 8192
bits; a report ID of 0 or above 255 refuses the descriptor. A walk that
found no field is no pad's.

### The reports

`hp_read` reads an input report after HID's header 0xA1, its ID first
when the descriptor has IDs: each field of that ID whose bits all lie
in the report, sign-extended when its minimum is negative, clamped to
its range and scaled to the pad's (a range of one value reads the
middle). A report of an ID not declared or holding none of the pad's
fields is not read and counted (`not` in `bt`); one that changes nothing
is read but not passed on. Triggers that are only buttons read 0 or
32767. The hat sets the d-pad's bits, d-pad bits without a hat make it.

The DualShock 4's layout, `hp_ds4`:

| Report | Bytes from its ID |
| --- | --- |
| 0x01, at least 10 bytes | 1 left x, 2 left y, 3 right x, 4 right y (0 to 255), 5 the hat in bits 0 to 3 (8 at rest) with square, cross, circle and triangle in bits 4 to 7, 6 L1, R1, L2, R2, Share, Options, L3, R3, 7 PS in bit 0 and the touchpad's click in bit 1, 8 L2, 9 R2 (0 to 255) |
| 0x11, at least 12 bytes | the same from byte 3 |

The controller starts with report 0x01 and sends 0x11 only after a
feature report was read; TamXOs reads no feature report (ADR 0162) and
takes 0x11 when it comes. Its CRC is not checked.

### For programs

| | |
| --- | --- |
| `SYS_PAD` 73 | `sys_pad(on)`: the window's program takes the gamepads while its window is on top; false without a window |
| `EV_PAD` 15, `a` | buttons in bits 0 to 31 (`PAD_SOUTH` 1 to `PAD_TOUCH` 0x20000), hat in 32 to 35, the pad's number in 40 to 47, `PAD_STATE` 1 or `PAD_GONE` 2 in 48 to 55 |
| `EV_PAD` 15, `b` | left x, left y, right x, right y as signed 16-bit values from bit 0, -32767 to 32767, right and down positive |
| `EV_PAD` 15, `c` | L2 in bits 0 to 15, R2 in 16 to 31, 0 to 32767 |

The buttons' bits follow the W3C Gamepad API's standard mapping, so the
portal's runtime copies a browser's `buttons[k].pressed` to bit k
([wasm-design.md](wasm-design.md#the-gamepad)). `pad_axis(w, k)` reads
the k-th signed half of `b` or `c`. The desktop keeps each pad's last
words: a program that asks while on top, and a window that asked and
comes on top again, gets the state of every pad there at once; a window
that did not ask, or that lies below, gets nothing. A pad gone sends
`PAD_GONE` once and its number is free for the next.

### The shell

- `bt` adds to a connected gamepad's line its number, how its reports
  read and how many were read and not read: `gamepad 0 by its report
  descriptor with the DualShock 4's buttons, 9120 read, 0 not`.
- `bt hid <address>` prints a paired device's report descriptor and its
  last report (64 bytes at most, with its whole length) as hex, never
  its key.

### On the Pi 400 with the gamepad

The clone of the hand test gave a report descriptor of 442 bytes,
the DualShock 4's: report 0x01 of 9 bytes with X, Y, Z, Rz, the hat,
14 buttons, a constant of 6 bits, Rx and Ry, the vendor's input reports
0x11 to 0x19, each with an output report, and 34 feature reports; `hidpad_test` holds it. It sent
report 0x01 about 164 times a second at rest, without a feature request,
and came back by itself after `bt disconnect`, after a restart and on
PS, with no report broken, too long or lost.

## Bluetooth over USB

ADR 0163 decides this part. The USB transport of HCI was learned from
the Bluetooth Core Specification 5.4, Vol 4 Part B, the class driver's
transfers and the rules for clones of CSR's chip from Linux's
`drivers/bluetooth/btusb.c`; nothing was copied (ADR 0119).

```
xHCI ─► usb_done (domain usb) ─► interrupt endpoint ─► bth_put: record EVENT ──┐
                              └► bulk endpoint in ─► bth_done: record ACL ─────┤ btr_rx, 8 KiB, shared
bt_pump (domain bt) ─► btx_poll ─► an H4 receiver per kind ─► bt_packet ◄──────┘
bt_tr_send ─► btx_send ─► btr_tx, 8 KiB, shared ─► usb_poll ─► bth_pump ─► command: control endpoint
                                                                     └► ACL: bulk endpoint out
```

### The adapter

`usb_parse_config` drives the first interface of class e0, subclass 01,
protocol 01 in its alternate setting 0 that has an interrupt endpoint
in and bulk endpoints in and out, as the kind `bluetooth`; the SCO
interface beside it, of the same class with isochronous endpoints,
stays unused. After SET_CONFIGURATION `bth_setup` opens the endpoints
and gives the adapter a new number in `btr_dev`, with its vendor,
product and the device descriptor's bcdDevice. A second adapter is
listed with `, another adapter is used` and left alone; a device of
class e0 without both bulk endpoints stays `device class e0, not used`.

| Endpoint | Carries | Transfers |
| --- | --- | --- |
| control | HCI commands, the class request 0x20, bRequest 0, wIndex the interface (Vol 4 Part B 2.2.1) | one at a time through `xhci_control`, from `usb_poll`; one the endpoint refuses is counted |
| interrupt in | events | 64 bytes, the interface's function as for HID, submitted again from `usb_poll`; after three failures in a row it rests as a keyboard does |
| bulk in | ACL data | 1024 bytes straight into a buffer of its own (`xhci_submit_bulk`), again from `usb_poll`; a failure clears the endpoint's halt on the device, three in a row rest a second |
| bulk out | ACL data | one packet per transfer, the next record once it completed; a command behind it waits |
| isochronous (interface 1) | SCO | not used |

`xhci_submit_bulk` queues one Normal TRB straight from the caller's
buffer, which crosses no 64 KiB boundary, and its end comes through
`xhci_done` as an interrupt transfer's does, the IN data synced for a
device without coherency; one transfer per endpoint at a time, a halted
endpoint reset before the next, and the synchronous `xhci_bulk`
refuses an endpoint with one pending. The class driver's two buffers of
1024 bytes start at a multiple of their size, so neither crosses a 64
KiB boundary or shares a cache line.

### Between the domains

The domain `bt` enters no other domain and `usb` does not enter `bt`:
they meet in shared statics, read and written through atomics.

| Static | Holds |
| --- | --- |
| `btr_dev` | the adapter's number, new with each adapter and 0 before the first; whether it is there now; whether the domain `bt` takes its packets (`open`); vendor << 32, product << 16 and bcdDevice; transfers that failed; commands the control endpoint did not take |
| `btr_rx` | records from the adapter: kind (event or ACL), flags (the transfer ended short), length, bytes |
| `btr_tx` | records to the adapter: kind (command or ACL), length, bytes |

A record of at most 1028 bytes that does not fit is dropped and
counted. Until the domain takes the adapter, the class driver drops its
transfers, so the Pi, whose own chip is the transport, leaves a USB
adapter unused. `btr_get` takes a record only when its length fits the
caller's buffer and the ring; else it empties the ring.

### Packets from transfers

`btx_poll` hands each record's bytes to a receiver of H4, one for
events and one for ACL data, and puts the packet's type before each
packet's first byte, so H4's checks hold as on the UART: a packet may
span transfers and a transfer may hold several packets, as Linux's
btusb reads them; a packet of more than 1028 bytes is skipped by its
length and counted (`too long`). A short packet ends a USB transfer, so
a packet that a short transfer ends before its length is dropped and
counted (`cut off`), and the next transfer starts a packet again.

### The start and the switch

| | UART | USB |
| --- | --- | --- |
| `bt_start` | from `BT_ON` low | from HCI Reset, the ring of records emptied |
| the rate | 115200, then the node's | none |
| Read Local Version | the patch by the subversion | `bt_tr_ver`: what the adapter is, logged with its IDs and release |
| the patch | for Broadcom (15), Cypress (305) and Infineon (9) | for those makers too, so none for a CSR chip |
| the board's address | Write BD_ADDR from the device tree | none, the adapter's own |
| `bt off` | `BT_ON` low | HCI Reset, which ends the links and the scans (Vol 4 Part E 7.3.2), since the adapter's power stays |
| `bt on` | from `BT_ON` low | from HCI Reset |

The log says `bt: usb adapter 0a12:0001 release 8891, a CSR chip` after
the version and `bt: ready over USB, address …` at the end; `bt` says
`on, ready over USB` and the adapter's line, and its counts name `cut
off` and `usb errors`.

### The first core

`bt_boot` runs after the disks are mounted, so after the USB scan of
`input_init`: on a machine without a Bluetooth node it takes the
adapter the scan found (`btc_usb_watch`), with `BTC_NODE_USB`, which
makes `bt_board` true and shows the desktop's icon, then loads
`/etc/bt-bonds`, starts the chip or resets it as `/etc/bt` says and
pumps the start with `usb_poll` until it ends. The main loop runs
`bt_poll_first` after `input_poll`, so a transfer that `usb_poll` took
reaches the stack and the desktop in the same round. `bt_poll_first`
sends what the stack left for the adapter at once (`bth_pump`), takes
an adapter plugged in later and lets go of one unplugged: `bt_detach`,
the pads end for the pad layer, and `bt` says `no Bluetooth chip, the
usb adapter was unplugged`. A later adapter's
icon waits for the next start. The second `bt_boot` after an unlock
takes `/etc/bt`'s off and the paired devices, as on the Pi.

### Clones

0a12:0001 are CSR's IDs, which many sticks carry with another maker's
chip. `btx_clone` judges an adapter of these IDs by its Read Local
Version and bcdDevice with the rules of Linux's btusb:

| A genuine CSR chip | else |
| --- | --- |
| names CSR (10) as its maker | a clone: `its maker is not CSR` |
| gives its firmware build as HCI revision and as LMP subversion | a clone: `its HCI revision is not its LMP subversion` |
| has a build CSR made for the Bluetooth version it claims: 1.1 up to 0x034e, 1.2 up to 0x0529, 2.0 up to 0x0c5c, 2.1 up to 0x1899, 4.0 up to 0x22bb | a clone: `its firmware is older than the Bluetooth version it claims` |
| is not release 0134 with build 0x0c5c and Bluetooth 2.0, which passes the rest | a clone: `release 0134 with firmware 0x0c5c` |

What Linux does for a clone, and what TamXOs does:

| Linux's btusb | TamXOs |
| --- | --- |
| skips Read and Delete Stored Link Key | never sends them: the keys live in `/etc/bt-bonds` |
| skips Read and Write Default Erroneous Data Reporting, Set Event Filter's clear all, Read Voice Setting, Read Page Scan Type | never sends them |
| suspends the adapter once, since some clones (a Barrot 8041a02 of release 0134, a chip of release 7558) give no bulk data before | not done: the xHCI driver suspends no port; such a clone finds devices but cannot pair them, and `bt` names it a clone |
| sends HCI Reset at close for a CSR chip below release 0x117 | sends HCI Reset at every `bt off` |

Adapters whose chips want their maker's firmware first, as Intel's and
Realtek's do, get none over USB.

### On the Lenovo

The adapter on xHCI port 3 is a CSR8510 A10: maker 10, HCI 6 (4.0)
revision 0x22bb, LMP 6 subversion 0x22bb, release 8891, the build 8891
(0x22bb) in all three places, by Linux's rules a genuine CSR chip. Its
setup came up at the first try; the start and the setup after it
answered with status 0, `bt scan` found a PC nearby with its name and
the kind `computer`, `bt off` and `bt on` switched it, also across a
restart with `/etc/bt`, and `bt pair` opened the pairing window. Built
on the Lenovo, the image was byte for byte the seed's. Pairing and
playing with the controller wait for the hand test of the milestone.

## Tests

| Test | Checks |
| --- | --- |
| `kernel/bt/tests/h4_test.tmxl` | packets after junk, data packets, one too long skipped, the largest kept; events complete, cut off, too long, of another code; version, address, name; a command packed |
| `kernel/bt/tests/bcm_test.tmxl` | a patch of Write RAM and Launch RAM; files cut off, with another command, with Launch RAM misplaced or of another length, empty, too large; the subversions, the makers, the rate |
| `kernel/bt/tests/piconf_test.tmxl` | the current text word for word; every earlier variant found and replaced with its kernel's name; files changed by a byte, a line end, a line, without the kernel line; the plan for a missing file and for a `config.bak` that holds the same text or another |
| `kernel/bt/tests/bt_test.tmxl` | the start over a transport of the test with and without the patch, the hold, the rates, the address; no answer, a refusal, a hardware error, a damaged patch, `BT_ON` not switched, a transport that takes nothing, a rate the UART cannot make, off during the download; the ring through H4 across its end; the divisor |
| `kernel/bt/tests/link_test.tmxl` | over the controller of `radio.tmxl`: the setup; a device not paired refused outside the window with its questions; a pairing by Secure Simple Pairing to the key, encryption, SDP with a continuation, both HID channels and a report; no key in the log; the window closing; a disconnect; the device connecting back with its key, its channel pending until encryption; forgetting; an inquiry of the three kinds with names; a pairing by PIN; failed pages and authentication; a debug key; the ACL buffers; a hardware error |
| `kernel/bt/tests/l2cap_test.tmxl` | ACL of the wrong length or for no link, starts too short, continuations without a start or past their frame, a frame too long; commands cut off, longer than their frame, of the wrong length, unknown, two in a frame; connection requests for SDP, from a bad channel, not paired, twice; configuration options of every kind and broken; an MTU tried again; data not open or too long; disconnects, a reject, a timeout; pending in the window |
| `kernel/bt/tests/sdp_test.tmxl` | data elements of every type and size and the ones that do not exist, lengths past the bytes; the requests; responses whole, of the wrong length, another transaction, errors, counts and continuations past the PDU; HID records and Device IDs, broken nestings |
| `kernel/bt/tests/usb_test.tmxl` | the USB transport over the rings: the adapter taken by its number; the start without `BT_ON` from HCI Reset to ready, what the ring held before dropped, an event in two transfers and one of four, no patch for a CSR chip; a packet a short transfer cuts off, an ACL packet too long skipped across two transfers, two in one transfer; `bt off` with its HCI Reset; an adapter that left; a full ring, a record across its end; `btx_clone` on a genuine chip, a newer build, release 0100, and clones by maker, revision, builds and release 0134 |
| `kernel/tests/bthci_test.tmxl` | the class driver over a fake bus: the adapter's interface 0 with its three endpoints, not its SCO interface; events and ACL data in as records, flagged when short, none before the domain takes the adapter; commands as the class request with the interface, one refused; ACL data out one at a time with a command behind it; a failure with its halt cleared, the rest after three; a transfer the controller does not take; unplugged and plugged again; a second adapter; a device of class e0 without bulk endpoints |
| `kernel/bt/tests/dev_test.tmxl` | addresses as text, the kinds, names cleaned, the file written and read back, lines that do not parse, another first line, a ninth device, a table merged with the file, a forgotten key cleared |
| `kernel/tests/hidpad_test.tmxl` | the DualShock 4's descriptor and the clone's of 442 bytes walked; reports 0x01 and 0x11 by the descriptor and by the fixed layout alike, with and without the DualShock 4's order; a joystick without IDs with signed and 16-bit axes, a four-way hat, brake, accelerator and 16 buttons; descriptors cut off, with a long item, a report ID of 0, a size, a count and a report too large, 60 fields, 17 IDs, push and pop beyond their depth, fields outside a pad's collection and an array; reports cut off, too long, of an ID not declared, empty, with the hat at rest, a range of one value; the words of `EV_PAD`, the hat and the d-pad, the first core's numbers |
| `kernel/bt/tests/hid_test.tmxl` | which paired device is a pad and how it reads, by descriptor and Device ID, by class without a descriptor, a keyboard and a mouse none; a change waiting for the first core once, the same report again, the control channel, a report without the input header, cut off or of an ID not declared; report 0x11; a pad's end taken once, back before it was taken; a fifth pad; the copy for `bt hid` |
| `kernel/tests/xhci_test.tmxl` | `xhci_submit_bulk`: a transfer held by the device pending, a second one and a synchronous one refused, its bytes in the buffer, short, out, a stall and the reset before the next, none across 64 KiB, of no bytes or without a bulk ring |
| `kernel/tests/shell_test.tmxl` 268, 269, 270 | `bt` without a chip, the usage; with the test's controller `bt list`, `bt scan` waiting and printing, q, `bt pair` with and without an address and a failure, `bt connect`, `bt forget`, the window in `bt`, a user who is no admin; `bt hid` with and without a descriptor and a report, of a device not paired, without an address; a connected gamepad in `bt` with its number, its end freeing it; a USB adapter taken only once the boot step ran, `bt` starting from HCI Reset with its IDs, ready over USB with the chip and what the adapter is, unplugged, and the next one taken |
| `kernel/tests/desktop_test.tmxl` 83b | `EV_PAD` to no program before one asked, every pad at the call, each change, nothing to a window on top that did not ask, the states again on top, a pad's end, none after it, a number beyond the pads |
| `kernel/tests/apps_test.tmxl` 17 | how the program reads `bt`, `bt list` and `bt scan` |
| `kernel/tests/desktop_test.tmxl` 63e | the icon of Bluetooth, its label, its start and its key in `~/.desktop` |

| the seed's `sdcard` tests | `config.txt` without `disable-bt`, the same text as `piconf_test`'s |
| `scripts/pi-boot-test.ps1` | QEMU's raspi4b: the node, its interrupt and `BT_ON`, the patches on the card, `bt` (QEMU's mailbox switches no expander line, so the start fails at power on); an older `config.txt` replaced at the next start, kept as `config.bak`, every other file of `/boot` as it was |
| `scripts/pi-loop-test.ps1` | the netboot folder's `config.txt` without `disable-bt`, a patch over TFTP |
| the real Pi 400 | the chip with and without the patch, the console on the mini UART, the user's card's `config.txt` replaced; the setup after the start, `bt scan`, the pairing window, the program checked and started |
| the Lenovo | the CSR adapter as kind `bluetooth`, its start over USB, what it is, the setup after the start, `bt scan`, `bt off` and `bt on`, the pairing window |

Each rule of the pairing window, the keys, encryption before HID and
the lengths of foreign input was broken once on purpose, 28 changes in
all, and each made its test fail. So was each rule of the gamepad's
part, 29 changes: the descriptor's cut items, sizes, counts, bits,
fields, IDs and collections, the fixed layout's lengths and IDs, a
field outside its report, a range of one value, the input header, the
interrupt channel, a pad's end, the fifth pad, the copy of the last
report, and which window gets `EV_PAD`. So was each rule of Bluetooth
over USB, 38 changes: the start from HCI Reset, the ring emptied at the
start, `bt off`'s reset, the patch by maker, the cut and the skip of a
packet, nothing sent once the adapter left, the adapter taken by its
number, each rule of `btx_clone`, a full ring, the line of the ready
chip; the class driver's `open`, the short flag, the event transfer's
length, the command's request and its count, ACL data out one at a time,
the halt cleared, the rest, the adapter that left, the second adapter,
the bulk endpoints asked for, the completions routed, the kind's name;
`xhci_submit_bulk`'s buffer, one transfer per endpoint, the synchronous
one refused beside it, the 64 KiB boundary, the events of bulk rings;
the first core's wait for the boot step, the adapter let go, the shell's
line of an unplugged adapter.
