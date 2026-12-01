# ADR 0033 – USB keyboard and mouse

Status: accepted (M22)

## Context

TamXOs took its local input from the i8042 PS/2 controller. Current PCs
seldom have PS/2 ports; their keyboards and mice are USB devices behind
an xHCI host controller, often behind a hub, and the firmware's PS/2
emulation for USB keyboards stops once an operating system takes the
controller. QEMU emulates the xHCI controller (`qemu-xhci`), keyboards,
mice, tablets and a full-speed hub.

## Decision

- **Three layers.** `kernel/usb/xhci.tmxl` drives the controller (BIOS
  handoff, reset, rings, slots, control and interrupt transfers, root
  ports), `kernel/usb/usb.tmxl` enumerates devices and hubs and keeps
  the device table with hot plug, `kernel/usb/hid.tmxl` turns HID
  reports into input. Each layer reaches the one below through
  procedure statics, so its host test runs against a model or a fake
  bus.
- **Boot protocol for keyboards and mice.** Keyboards and mice are put
  into the HID boot protocol, whose reports have a fixed layout, so no
  report descriptor is needed for them. Tablets have no boot protocol;
  a small report descriptor parser finds their absolute X and Y and
  their buttons.
- **The keyboard speaks scan code set 1.** USB key reports become the
  scan code set 1 bytes the i8042 delivers, with key repeat done in
  software, so the existing decoder `keymap.tmxl` with its layouts
  serves PS/2 and USB keyboards alike. `kernel/input.tmxl` merges the
  sources for the console and the unlock prompt.
- **Polling.** The main loop polls the event rings; a controller's MSI
  on vector 50 only wakes the CPU from `hlt`.
- **Fixed limits.** Four controllers, sixteen slots each, 32 devices,
  hubs to the five tiers the route string allows. Memory is static or
  taken at boot, below 4 GiB.
- **Test.** The container attaches a USB set for one start (`/data/usb`
  or `TAMXOS_USB=1`), and `scripts/usb-test.ps1` logs in with the USB
  keyboard, drags the window with the tablet and the mouse behind the
  hub, and plugs a keyboard in and out at run time.

## Consequences

- A PC without PS/2 can unlock its disk, log in and use the desktop
  with its USB keyboard and mouse.
- Only HID keyboards, mice and tablets are driven; other devices are
  listed. Keyboard LEDs (Caps Lock) stay off, and a mouse wheel is
  ignored.
- QEMU's hub is a full-speed hub, so the transaction translator of a
  high-speed hub with a low-speed device behind it is tested only on
  the host until the real PC (M23).
