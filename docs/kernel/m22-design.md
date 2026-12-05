# M22 design – USB keyboard and mouse

M22 gives TamXOs the input path of a current PC: an xHCI host
controller, hubs, and HID keyboards, mice and tablets. A PC without a
PS/2 port can then log in on its own screen and use the desktop with
its own keyboard and mouse. QEMU emulates all of it (`qemu-xhci`,
`usb-kbd`, `usb-mouse`, `usb-tablet`, `usb-hub`), so the whole path is
tested end to end in the container. The decisions are in ADR 0033.

Three agents worked in parallel:
- A: `kernel/usb/xhci.tmxl` – the host controller;
- B: `kernel/usb/usb.tmxl` – enumeration, hubs and the device table;
- C: `kernel/usb/hid.tmxl` – HID reports turned into key bytes and
  pointer moves.

The lead did the wiring (`kernel/input.tmxl`, the console, the unlock
prompt, `main.tmxl`, the shell command `usb`), the container (a
one-shot USB set), `scripts/usb-test.ps1`, the docs and the deploy.
This page is the contract, updated to what was built.

Common rules:
- No new language feature, and the seed stays as it is.
- Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also
  run inside the live kernel, so they never touch a port, MMIO or a real
  device. Each part is tested against a model or stand-ins in memory,
  behind procedure statics, the way `kernel/ahci.tmxl` and
  `kernel/net/e1000.tmxl` do it.
- Code comments: one factual sentence.
- `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl` stay unchanged.
- `cd seed && cargo test`, every kernel host test (`tamxlc run` on each
  `kernel/**/tests/*_test.tmxl`) and `cargo run --release -- build
  ../tamxos.toml` pass.
- Everything is polled from the main loop. A controller's MSI on
  vector 50 only wakes the CPU from `hlt`, like the network cards'.
- Memory for the controller (contexts, rings, scratchpad pages) comes
  from statics aligned by hand or from `pmm_alloc_contiguous` at boot,
  always below 4 GiB, so a controller without 64-bit addressing works.
  The kernel's memory is identity mapped, so a static's address is its
  physical address.

## Numbers

- Up to 4 controllers, 16 device slots per controller, 32 devices in
  `usb.tmxl`'s table, hubs up to 5 tiers deep (the xHCI route string).
- Speeds are the xHCI default protocol speed IDs: 1 full, 2 low, 3 high,
  4 super, 5 super+.

## A – xhci.tmxl

```
proc xhci_init() -> u64 in boot                 -- sets up every xHCI (class 0x0C, 0x03, 0x30) up to 4; returns how many run
proc xhci_count() -> u64 in any
proc xhci_ports(c: u64) -> u64 in any           -- root ports of controller c, numbered 1 .. n
proc xhci_port_connected(c: u64, port: u64) -> bool in any
proc xhci_port_reset(c: u64, port: u64) -> u64 in any   -- resets a USB2 port (a USB3 port only waits for enabled); the speed, 0 on failure
proc xhci_port_changes(c: u64) -> u64 in any     -- bit (port - 1) for every root port of controller c (ports up to 64) whose connection changed since the last call
proc xhci_slot_enable(c: u64) -> u64 in any     -- Enable Slot; the slot ID, 0 on failure
proc xhci_slot_disable(c: u64, slot: u64) in any
proc xhci_address(c: u64, slot: u64, speed: u64, route: u32, root_port: u64, tt_slot: u64, tt_port: u64) -> bool in any
proc xhci_set_mps0(c: u64, slot: u64, mps: u64) -> bool in any   -- Evaluate Context with endpoint 0's packet size
proc xhci_set_hub(c: u64, slot: u64, ports: u64, mtt: bool, ttt: u64) -> bool in any
proc xhci_control(c: u64, slot: u64, request_type: u8, request: u8, value: u16, index: u16, buf: @u8, len: u64) -> i64 in any
proc xhci_open_interrupt(c: u64, slot: u64, address: u8, mps: u64, interval: u8, speed: u64) -> u64 in any  -- Configure Endpoint; the DCI, 0 on failure
proc xhci_submit(c: u64, slot: u64, dci: u64, buf: @u8, len: u64) -> bool in any   -- queues one Normal TRB with interrupt on completion
proc xhci_poll() in any                          -- drains every event ring
proc xhci_name(c: u64) -> str in any             -- "xhci"
proc xhci_ids(c: u64) -> u64 in any              -- PCI vendor ID << 16 | device ID, 0 for no such controller
proc xhci_selftest() -> bool in any             -- true without a controller; a halted or failed one is logged with its status
static xhci_done : proc(u64, u64, u64, u64, bool) = …   -- (c, slot, dci, bytes, ok) for each finished transfer outside endpoint 0
static xhci_read32 / xhci_write32 / xhci_map / xhci_clock / xhci_log / xhci_alloc / xhci_msi
```

- **Init.** Enable memory space and bus mastering, map BAR0 uncached.
  Take the controller from the BIOS through the USB Legacy Support
  capability (extended capability ID 1: set the OS-owned bit, wait up
  to a second for the BIOS-owned bit to clear, then clear the SMI
  enables). Stop it (RS=0, wait HCH), reset it (HCRST, wait for HCRST
  and CNR to clear). Read CAPLENGTH, HCSPARAMS1/2, HCCPARAMS1 (CSZ:
  64-byte contexts), DBOFF and RTSOFF. MaxSlotsEn = min(16, MaxSlots);
  DCBAA with the scratchpad array in entry 0 when HCSPARAMS2 asks for
  scratchpad pages; a command ring and one event ring segment (ERST of
  one entry) on interrupter 0, IMAN.IE and USBCMD.INTE set; Run. Log
  one line per controller:
  `usb: xhci 1b36:000d ports 8 slots 16 msi|polled`.
- **Rings.** 64 TRBs per ring with a Link TRB at the end that toggles
  the cycle bit. Commands and their completion events are matched by
  the TRB's address. Every wait has a deadline from the clock hook
  (commands 1 s, control transfers 1 s, a port reset 0.5 s) and a spin
  bound, so a dead controller never hangs the boot.
- **Address Device.** Input context with A0 and A1; slot context with
  route string, speed, context entries 1, root hub port number, and for
  a low- or full-speed device behind a high-speed hub its TT hub slot
  and port; endpoint 0 as Control with CErr 3, the packet size by speed
  (8 for low and full, 64 for high, 512 for super) and DCS 1.
- **Control.** Setup TRB (IDT, TRT by direction), a Data TRB when len >
  0, a Status TRB in the other direction with IOC, doorbell target 1.
  Returns the bytes moved (length minus the residual of a Short Packet
  event) or -1 on an error, a stall or the timeout. A stalled endpoint 0
  is brought back with Reset Endpoint and Set TR Dequeue Pointer.
- **Interrupt endpoints.** DCI = endpoint number × 2 + 1 for IN.
  Interval: low and full speed `bInterval` in frames becomes the
  exponent of 125 µs units (log2(bInterval × 8), clamped 3..10); high
  and super speed `bInterval - 1`, clamped 0..15. CErr 3, average TRB
  length and max ESIT payload the packet size.
- **Events.** Transfer events outside endpoint 0 call `xhci_done`; port
  status change events set the bit for `xhci_port_changes` and clear
  the port's change bits (writing PORTSC keeps PP and never writes 1 to
  PED); every handled event moves ERDP with EHB cleared.
- **Test** `kernel/tests/xhci_test.tmxl`: a model of the controller in
  memory that answers the register writes, reads the command ring and
  posts completion events, answers control transfers from a canned
  device descriptor, and completes an interrupt TRB with a report. It
  covers the BIOS handoff, reset and its timeout, the command ring
  wrapping through its Link TRB, a stall, a port reset per speed and a
  port change bit.

## B – usb.tmxl

```
proc usb_init() -> u64 in boot          -- xhci_init, then enumerates every connected root port; returns devices found
proc usb_poll() in any                  -- xhci_poll, hot plug on root ports and hubs, resubmits finished reports
proc usb_count() -> u64 in any
proc usb_line(i: u64, out: @u8, max: u64) -> u64 in any   -- one line of the shell command usb for device i
proc usb_has_keyboard() -> bool in any
proc usb_selftest() -> bool in any      -- every entry has a slot on a running controller, children sit one tier below a hub
proc usb_kind(i: u64) -> u64 in any     -- USB_KIND_NONE 0 (a free entry), KEYBOARD 1, MOUSE 2, TABLET 3, HUB 4, OTHER 5
proc usb_report_descriptor(i: u64, len: @u64) -> @u8 in any   -- a tablet's report descriptor as read at enumeration (up to 512 bytes)
static usb_report : proc(u64, @u8, u64) = …   -- (device index, report, bytes) for every HID report of a keyboard, mouse or tablet
static usb_attached : proc(u64) = …           -- device index of a keyboard, mouse or tablet that was just set up
static usb_removed : proc(u64) = …            -- device index of one that is about to be dropped
```

Device indices are stable while a device is attached and are reused
after its removal.

- **Enumeration** of a device at (controller, route, root port, speed,
  parent hub device, parent port): Enable Slot, Address Device, read
  the first 8 bytes of the device descriptor, Evaluate Context when
  `bMaxPacketSize0` differs (for super speed it is 2^n), then the full
  device descriptor and the configuration descriptor (9 bytes, then
  `wTotalLength` up to 512). Walk the interfaces: class 3 (HID) with
  boot subclass 1 and protocol 1 (keyboard) or 2 (mouse), or a HID
  interface without boot protocol (a tablet, whose report descriptor is
  read with GET_DESCRIPTOR 0x22 on the interface); class 9 is a hub.
  SET_CONFIGURATION, then for a boot keyboard or mouse SET_PROTOCOL 0
  (boot) and SET_IDLE 0, open the interrupt IN endpoint and submit its
  first report. Other devices are listed but not driven.
- **Hubs** (USB 2 and USB 3): `xhci_set_hub`, GET_DESCRIPTOR of the hub
  class (0x29, or 0x2A for a SuperSpeed hub after SET_HUB_DEPTH),
  PORT_POWER on every port, wait the power-on time, then per connected
  port PORT_RESET, wait for C_PORT_RESET, clear the change bits, read
  the speed from the port status, and enumerate the device with the
  route string extended by the port (4 bits per tier). The hub's
  interrupt endpoint reports changed ports; a change is handled in
  `usb_poll`. A low- or full-speed device behind a high-speed hub gets
  that hub's slot and port as its TT.
- **Hot plug.** A root port or hub port whose connection changed is
  reset and enumerated again when connected; a removed device and
  everything behind it is dropped (Disable Slot) and logged. Since
  0.70.2 a root port whose device failed its setup is tried again after
  0.5, 1 and 2 s, since 0.70.3 a hub port too (`usb_retry_note`, `usb_retry_poll`; `usb: trying again
  on …`, `usb: gave up on the device on …`), since a mouse on the Lenovo
  did not answer right after power-up and stayed dead until replugged.
- Log lines: `usb: keyboard 0627:0001 on xhci0 port 1`,
  `usb: mouse … on xhci0 port 2.3`, `usb: tablet …`, `usb: hub … ports 8`,
  `usb: device … class 08, not used`, `usb: removed … from port …`.
- **Test** `kernel/tests/usb_test.tmxl`: the xhci procedures replaced by
  a fake bus of devices (descriptors in memory): a keyboard and a
  tablet on root ports, a high-speed hub with a low-speed mouse behind
  it (TT), a mass storage device that is listed but not used, a device
  that stalls, removal of the hub and its mouse, a device plugged in
  later.

## C – hid.tmxl

```
proc hid_reset() in any
proc hid_keyboard_report(dev: u64, report: @u8, len: u64) in any   -- a boot keyboard report; the changes become scan code set 1 bytes
proc hid_key_byte(out: @u8) -> bool in any                          -- the next byte of that ring
proc hid_tick(now: u64) in any                                      -- key repeat: after 500 ms held, every 33 ms
proc hid_mouse_report(report: @u8, len: u64, out: @HidPointer) -> bool in any   -- a boot mouse report: dx, dy, buttons
proc hid_parse_pointer(desc: @u8, len: u64, out: @HidLayout) -> bool in any    -- a report descriptor with absolute X and Y
proc hid_pointer_report(layout: @HidLayout, report: @u8, len: u64, out: @HidPointer) -> bool in any
```

- **Keyboard.** The boot report is a modifier byte, a reserved byte and
  six key usages. Compared with the previous report of the same
  keyboard, every released key gives its break code and every new key
  its make code in scan code set 1, as the i8042 delivers it after its
  translation, so `keymap.tmxl` decodes both keyboards unchanged:
  `E0`-prefixed codes for the right Ctrl and Alt, the arrows, Insert,
  Delete, Home, End, Page Up/Down, keypad Enter and slash; modifiers
  (usages E0–E7) as left/right Shift, Ctrl, Alt and GUI. A report of
  rollover errors (usage 1 in every slot) is ignored. The newest held
  key repeats its make code after 500 ms, then every 33 ms, as a PS/2
  keyboard does in hardware. Up to 4 keyboards keep separate previous
  reports.
- **Mouse.** Boot report: buttons, dx, dy as signed bytes (a wheel byte
  is ignored).
- **Tablet.** A small report descriptor parser: global items (usage
  page, logical minimum/maximum, report size, report count, report ID),
  local items (usage, usage minimum/maximum), main item Input. It finds
  the bit offsets and sizes of the buttons (usage page 9), X (0x30) and
  Y (0x31) on the generic desktop page with the absolute flag, the
  logical maximum of each, and the report ID if any. The pointer report
  is then scaled by the lead to the screen.
- **Test** `kernel/tests/hid_test.tmxl`: reports to set 1 bytes (plain
  letters, Shift, right Alt, arrows, release order, rollover), key
  repeat timing, the mouse report, QEMU's `usb-tablet` report
  descriptor, a descriptor with a report ID, and malformed descriptors.

## Lead: the wiring

- `kernel/input.tmxl` merges the sources: key bytes from the PS/2 ring
  and then the USB ring through one `keymap.tmxl` decoder, mouse moves
  from PS/2 and USB mice, absolute positions from tablets scaled to
  the screen.
- `console.tmxl` runs when a PS/2 controller or a USB keyboard is there;
  the unlock prompt takes USB keyboards too and polls USB while it
  waits. `main.tmxl` runs `usb_init` after `ps2_init` (since M85c `arch_input_init`), before the disk.
- The shell command `usb` (any user) lists the controllers and devices.
- Container: `TAMXOS_USB=1` adds `qemu-xhci` with `usb-kbd`,
  `usb-tablet` and a `usb-hub` with a `usb-mouse` behind it and turns
  the i8042 off (`-machine q35,i8042=off`), like a PC without PS/2
  ports; a file `/data/usb` does the same for one start.
  `scripts/usb-test.ps1` boots that way, checks the boot lines and
  `usb`, logs in on the local console with the USB keyboard through
  QMP, drags the window with the tablet and with the mouse, plugs a
  second keyboard in at run time (`device_add`) and pulls it again,
  then boots normally.

## What was built

- `xhci.tmxl`: about 1150 lines; 390 KiB of statics (four 92 KiB DMA
  areas for DCBAA, contexts, the command ring, one 64-TRB event ring
  segment and the transfer rings), scratchpad pages from
  `pmm_alloc_contiguous`. Each slot has endpoint 0 and up to two
  interrupt endpoints; control transfers and reports go through bounce
  buffers. A command that times out takes its controller offline
  (`usb: xhci vvvv:dddd command timed out`). Interrupts: MSI, else
  MSI-X entry 0, since QEMU's `qemu-xhci` has only MSI-X.
- `usb.tmxl`: about 900 lines, 26 KiB of statics. `usb_done` hands a
  report to `usb_report` inside the event dispatch and resubmits at
  the end of `usb_poll`; a failed transfer is retried three times, then
  the device is logged as `stopped`. Only one interface per device is
  driven (keyboard before mouse before tablet before hub), always in the
  first configuration; a hub stays single-TT.
- `hid.tmxl`: about 580 lines. Key repeat after 50 ticks, then every 3
  (30 ms). Rollover reports (usages 1 to 3) are ignored; Pause gives
  its six-byte sequence once; `hid_forget` releases a pulled
  keyboard's keys.
- `input.tmxl`: the merge layer. Tablets are scaled with
  `(v × (size − 1) + max / 2) / max` to the framebuffer, whose size is
  the firmware's (1280×800 under OVMF).
- `run-qemu.sh`: QEMU numbers the USB 2 ports of `qemu-xhci` after its
  four USB 3 ports, so its ports 1 to 4 are xHCI ports 5 to 8, and the
  mouse behind the hub sits on `7.1`.
- `usb-test.ps1` sends its input events without a `device`: naming one
  aborts QEMU 10 with this display setup (`qemu-fixed-text-console`
  has no `device` property). With the i8042 off, QEMU routes keys to
  the USB keyboard, absolute moves to the tablet and relative moves to
  the mouse.
- The shell's `help` has one line more (`usb`), so course lesson 12
  and its episode count 52.

## Left for real hardware (M23)

- No warm reset of a USB 3 port that does not come up enabled.
- Max burst and multiplier of SuperSpeed interrupt endpoints stay 0.
- One event ring segment of 64 TRBs; a longer burst of unconsumed
  events would overflow it. It did with 1.17.2 on the Pi, where a sound
  card's 1000 events a second met a main loop waiting 170 ms and the
  keyboard's and mouse's completions were lost; since 1.17.3 the segment
  has 256 TRBs in a page of its own and a sound card interrupts on every
  8th TD ([m95-design.md](m95-design.md)).
- Only 4 KiB controller pages; no hand-back to the BIOS.
- A child of a USB 3 hub is taken as super speed, super+ behind a hub
  is not detected, hub ports above 15 are ignored.
- The keyboard of a combined keyboard-and-touchpad receiver works, its
  pointer does not; any HID interface without boot protocol is tried
  as a tablet.
- Keyboard LEDs stay off; a mouse wheel is ignored.
- Multi-TT hubs run single-TT.

## Results

- Host tests: `xhci_test`, `usb_test` and `hid_test` pass, with every
  other kernel test, `cargo test` and the build.
- `tamxos-next`: `usb-test.ps1` passes – the boot lines, `usb`, the
  login with the USB keyboard, a command typed with it, the window
  dragged with the tablet and with the mouse behind the hub, a second
  keyboard plugged in and pulled at run time, logout, and the normal
  boot without the USB set.

## Notes from later rounds

- 0.33.1: Intel's 7 to 9 series chipsets (Panther, Lynx and Wildcat
  Point) start with their USB ports on EHCI, which TamXOs does not
  drive. `xhci_init` hands every port the chipset allows to xHCI first,
  as Linux does (`xhci_intel_switchable`, `xhci_intel_switch`, the PCI
  registers 0xD0 to 0xDC: USB 2 route and mask, USB 3 enable and mask),
  and logs UHCI, OHCI and EHCI controllers, which have no driver
  (`xhci_note_old`), and a missing xHCI.
- 0.33.1: without a root disk no password could be kept, so
  `kernel_no_disk_console` in `kernel/main.tmxl` opens the console's
  session without one and sets `shell_no_disk`, and every shell says
  why; the shell command `bootlog` prints the boot log from memory.
