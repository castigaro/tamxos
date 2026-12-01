# ADR 0110 – The raw mouse

Status: accepted (0.73.0)

## Context

A program window gets the pointer's position in its body
(`EV_MOVE`, `EV_DOWN`, `EV_UP`), bounded by the screen and by the
window. A game that turns with the mouse, a drawing tool that scrolls
endlessly or a guest's console needs the mouse's travel instead,
unbounded, with the buttons, and the pointer out of the way. Since M77
the keys come raw for a window that asks; the mouse should too.

## Decision

- **A window takes the mouse.** The service 60 `mouse_raw` sets it for
  the caller's window. While that window is on top, every movement and
  every button change goes to its program as `EV_MOUSERAW` 13: the
  travel since the last event in `a` and `b` (signed, right and down
  positive), the buttons in `c`. The desktop's pointer stays where it
  was and is hidden; the window gets no `EV_MOVE`, `EV_DOWN` or `EV_UP`
  meanwhile.
- **Whatever the source.** The mice (PS/2 and USB) give travel already;
  the absolute sources, the web page, the native viewer and USB
  tablets, give the travel from their last position.
- **The way out is the window's place.** When another window comes on
  top (Alt+Tab, a new window) or the window closes, the pointer comes
  back at once; when the program's window is on top again, it has the
  mouse again. The program can let go at any time.
- **The viewers lock their pointer.** The kernel tells every logged-in
  viewer with `CAPTURE` 0x1E (one byte) when the top window takes or
  lets go of the mouse. The page asks the browser for a pointer lock at
  the next click and sends the lock's travel as `MOUSE_REL` 0x1D (two
  big-endian i16 and the buttons); Esc in the browser frees the pointer.
  The native viewer keeps the hidden cursor in the middle of its window
  while it has the focus and sends each move's travel the same way.

## Consequences

- Games can turn with the mouse, locally and over both viewers;
  `programs/mouse.tmxl` shows what a program receives.
- A program that takes the mouse must offer its own way to let it go
  where that matters (a menu, a key); the desktop's own way is Alt+Tab.
- A viewer from before 0.73.0 ignores `CAPTURE` and sends positions, so
  its travel stops at the edges of its window.
