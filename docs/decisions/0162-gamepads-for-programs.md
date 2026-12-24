# ADR 0162 – Gamepads for programs

Status: accepted (1.30.0)

## Context

ADR 0161 brought a Bluetooth game controller up to its two HID channels;
M125's third part has to turn its reports into input that programs can
read, first for TamX games on the Pi 400. The controller the user owns
is a clone of Sony's DualShock 4 that gives Sony's Device ID (054c:09cc)
and the DualShock 4's report descriptor over SDP; clones can differ, so
the plan asks for the descriptor to decide and for the DualShock 4's
layout only as a fallback. Programs ask for touch with `SYS_TOUCH_RAW`
and get `EV_TOUCH` (ADR 0117); the gamepad is to follow that pattern.
The TamX games also run in the portal's WebAssembly runtime, which will
deliver the same event from the browser's Gamepad API, so the event's
words have to be fixed and written down. A later USB gamepad is to feed
the same layer.

## Decision

- **A pad layer of its own** (`kernel/pad.tmxl`), independent of
  Bluetooth: `PadState` holds the buttons as bits, the hat, two sticks
  and two triggers; the first core numbers the pads 0 to 3 by their
  source and key there and hands each change to the desktop through a
  hook. Bluetooth is its first source.
- **The buttons in the order of the W3C Gamepad API's standard
  mapping**: bit 0 south (cross, A), 1 east (circle, B), 2 west
  (square, X), 3 north (triangle, Y), 4 L1, 5 R1, 6 L2, 7 R2, 8 select
  (Share), 9 start (Options), 10 L3, 11 R3, 12 to 15 the d-pad up, down,
  left, right, 16 home (PS), 17 the touchpad's click. A browser's
  `buttons[k].pressed` is bit k, so the runtime copies them.
- **`EV_PAD` 15** with three words:
  - `a`: the buttons in bits 0 to 31, the hat in bits 32 to 35 (0
    centred, 1 north, clockwise to 8 north-west), the pad's number in
    bits 40 to 47, and in bits 48 to 55 `PAD_STATE` 1 (the pad's state,
    it is there) or `PAD_GONE` 2 (it went away, everything else 0);
  - `b`: the sticks as signed 16-bit values from -32767 to 32767, right
    and down positive: left x in bits 0 to 15, left y 16 to 31, right x
    32 to 47, right y 48 to 63;
  - `c`: the triggers from 0 to 32767, L2 in bits 0 to 15, R2 in 16 to
    31; the bits above are 0.
  The hat and the d-pad's bits always agree. A browser's axis value v
  becomes `round(v * 32767)`, a trigger's button value the same.
- **`SYS_PAD` 73**, as `SYS_TOUCH_RAW`: a window's program asks with
  `sys_pad(true)`; while its window is on top it gets every change, at
  the call and whenever the window comes on top again the state of each
  pad that is there. A program that never asks gets nothing, and the
  desktop keeps no other use of the pads.
- **Reading the reports** (`kernel/hidpad.tmxl`, transport-independent):
  the report descriptor is walked once for the input fields of an
  application collection of a joystick, gamepad or multi-axis
  controller: X and Y the left stick; Z and Rz the right stick with Rx
  and Ry the triggers when both are there, else Rx and Ry the right
  stick; brake and accelerator triggers too; the hat, the d-pad usages
  and up to 32 buttons. A device that is the DualShock 4's, by Sony's
  vendor ID or by a descriptor that declares report 0x11 as the
  vendor's, gets the DualShock 4's button order, and its report 0x11 is
  read by the DualShock 4's layout. A device with no usable descriptor
  reads by that layout too when it is Sony's or a gamepad or joystick
  by its class without a descriptor. Any other pad's buttons keep their
  HID order, the d-pad's four bits left out.
- **No feature request.** The DualShock 4 sends report 0x01 with sticks,
  buttons and triggers by itself (on the Pi 400 about 164 a second at
  rest); TamXOs does not ask for report 0x11, whose more frequent
  reports carry motion and the touchpad, which no program needs yet,
  and reads 0x11 whenever a controller sends it. Its CRC is not checked,
  since clones are known to get it wrong and the radio's own checks
  already guard the bytes.
- **Foreign input:** every field is read only when the report holds all
  of its bits; a report of an ID the descriptor does not declare, or
  with none of the pad's fields, is not read and counted. The walk ends
  at an item cut off, a report size above 255, a count above 4096 or a
  report longer than 8192 bits, keeps at most 48 fields and 16 report
  IDs, and refuses a report ID of 0.
- **Coalescing:** the domain keeps each pad's last state and tells the
  first core only of a change; the first core takes the newest state
  per round of its loop. A program's queue of 32 events drops the
  oldest, and every event carries the whole state, so none is lost that
  matters.

## Consequences

- `Window` gets `pad`, `BtDevInfo` the pad's fields, both appended.
- `bt` names a connected gamepad with its number and how its reports
  read; `bt hid <address>` prints a device's report descriptor and last
  report as hex, never its key, so a clone's bytes can be looked at.
- `programs/pad.tmxl` shows the service.
- Lightbar, rumble, motion and the touchpad's fingers are left out:
  nothing needs them, and an output report would have to be right for
  each clone.
- The d-pad and confirm as keys for the desktop and its menus are left
  for later: a key a program did not ask for would change programs that
  never asked for a gamepad.
- A USB gamepad needs only a source that walks its descriptor with
  `hp_parse` and posts with `pad_post`; the browser's runtime builds the
  same words from `navigator.getGamepads()`.
