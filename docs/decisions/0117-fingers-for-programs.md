# ADR 0117 – Fingers for programs

Status: accepted (1.4.0)

## Context

The user wants TamX Invaders (tamxos-apps) to be playable on a phone.
The web desktop turned a touch into a mouse click (or, in its drag
mode, into a pressed mouse), a swipe into wheel steps, and knew only
one finger, so a game could not have a thumb stick and a fire button at
once. TamXOs had no way for a program to see fingers.

## Decision

- **`SYS_TOUCH_RAW` 63**, like the raw mouse of M79: a window's program
  asks for the viewers' fingers; while the window is on top it gets
  **`EV_TOUCH` 14** per finger change, the finger's number 0 to 9 in
  the low byte of `a` and the phase above it (1 down, 2 moved, 3 up),
  the place relative to the window's pixels in `b` and `c`.
- **The viewer protocol** gets `TOUCH` 0x1F from the page (number,
  phase, x and y as big-endian u16) and `TOUCH_WANTED` 0x20 to it (one
  byte), polled in `remote_serve` like `CAPTURE`. While it is wanted,
  the page sends every finger and makes neither the mouse nor the wheel
  of them; moves go at most 60 times a second per finger.
- **Nothing is stored for who has the fingers**: the window on top
  decides, as for the mouse.
- **The native viewer** needs nothing; it never sends fingers and
  ignores `TOUCH_WANTED`.
- **In full screen the whole window is its body**, for presses and
  pointer events too (a fix of M82 found on the way).

## Consequences

- `Window` gets `touch_raw` and `RemoteViewer` gets `touch`, appended.
- A program queue holds 32 events and drops the oldest; with moves
  limited at the page, two thumbs stay well inside it for a program
  that reads its events every frame.
- `programs/fingers.tmxl` shows the service and serves `desktop-test`.
