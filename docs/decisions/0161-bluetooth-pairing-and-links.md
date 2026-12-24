# ADR 0161 – Bluetooth: pairing, links and the paired devices

Status: accepted (1.30.0)

## Context

ADR 0159 brought the Pi's radio up to HCI; M125's second part has to
find, pair and connect a Bluetooth Classic game controller and keep it
paired across restarts, so that it comes back by itself when its PS
button is pressed. The plan of the milestone fixes the security rules:
the Pi is visible only in a pairing window of two minutes, connectable
outside it only for paired devices, Just Works and the PIN 0000 only in
the window, and the link keys live in a file under `/etc` that only the
system reads, never in a log. What the plan leaves open is decided
here: the file, the order of security on a link, the shape of L2CAP
and SDP, and how the shell and the desktop work the operations.

## Decision

- **The paired devices** live in `/etc/bt-bonds`, owned by the system
  with the bits 60, as the SSH host key: a text file whose first line
  is `tamxos bt bonds 1`, then per device a line
  `dev <address> <key, 32 hex digits> <key type> <class> <vendor>
  <product> <name>` with `-` for an unknown vendor or product, and
  after it a line `hid <report descriptor in hex>` when SDP found one.
  At most 8 devices, a name of 48 bytes, a descriptor of 1024 bytes.
  The first core reads it once `/etc` is there (again after an unlock)
  and writes it whenever the table changed, through `kernel/etc.tmxl`;
  the domain never touches a file. A file with another first line is
  not read, a line that does not parse is skipped and counted, a debug
  key is never kept. The buffer is cleared after every read and write;
  no key reaches the log, the boot log or the shell.
- **The pairing window** opens for two minutes with `bt pair` or the
  program's Pair: inquiry scan and page scan on. Outside it scan enable
  is page scan alone while a device is paired, nothing otherwise. A
  connection request from an address that is not paired is refused
  outside the window with reason 0x0F; IO capability, user
  confirmation and PIN requests are answered no. In the window this
  side answers NoInputNoOutput with general bonding (Just Works) and
  the PIN 0000 for controllers without Secure Simple Pairing.
- **Every link is authenticated and encrypted** before a HID channel
  opens: after Connection Complete this side asks for authentication,
  the controller's Link Key Request is answered from the table, then
  encryption is switched on. A device's channel request arrives
  answered pending (authentication pending) until the link is
  encrypted. A link that is not encrypted within 30 s ends.
- **HCI commands** go through a queue, one at a time, each sent when
  the controller's Num_HCI_Command_Packets allows, its Command Complete
  or Command Status ending the wait, 2 s at most. ACL data waits for
  the controller's buffers (Read Buffer Size, Number of Completed
  Packets); this side sends no frame larger than one ACL packet, at
  most 160 bytes of payload. Inquiry results are read as records one
  after the other, as Linux reads them.
- **L2CAP** runs in basic mode only, receiving an MTU of 672: the
  signalling channel and up to four channels per link, made by either
  side, configured with the MTU and nothing else; a mode other than
  basic is answered unacceptable. This side offers only HID's control
  (0x11) and interrupt (0x13) channels; it serves no SDP.
- **SDP** is a client: after the link is encrypted, a device without a
  report descriptor yet is asked for its HID service's name (0x0100)
  and descriptor list (0x0206), then for its Device ID's vendor and
  product (0x0201, 0x0202), with the continuations; what it finds is
  kept with the device. The HID layer gets the descriptor from there.
- **The operations:** `bt scan` (inquiry with names from the extended
  inquiry response or Remote Name Request), `bt pair [<address>]`,
  `bt connect`, `bt disconnect` (the link ends, the pairing stays),
  `bt forget` and `bt list`. Changes are for admins. The shell waits for
  a search, a pairing and a connection in a mode of its own until they
  end; q or Ctrl+C stops the waiting, not the operation.
- **The desktop program Bluetooth** works the same commands through a
  hidden shell pane, as the program for guest sets does, and is
  embedded in the kernel like the other desktop programs; its icon
  shows on a board with a Bluetooth chip.

## Consequences

- A controller paired once comes back by itself after a restart: the
  page scan takes its connection, the table its key.
- Pairing a new device needs a person at the machine or an admin's
  session; a device in the neighbourhood cannot pair or connect
  unasked, and one that spoofs a paired address fails authentication.
- Admins read `/etc/bt-bonds` as they read the host key; nobody else.
- Devices that need a PIN other than 0000, a passkey or a display
  cannot pair; a SDP server, LE and audio are not part of this.
- The behaviour learned from Linux's `net/bluetooth/hci_event.c`,
  `l2cap_core.c` and BlueZ's `src/sdp-client.c` and
  `profiles/input/device.c` is named on the design page, not copied
  (ADR 0119).
