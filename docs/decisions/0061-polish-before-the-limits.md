# ADR 0061 – Polish before the limits

Status: accepted (M46)

## Context

After roadmap 3 the user tried TamXOs on the Lenovo and listed what
feels wrong to somebody who knows Windows or Linux: Files and Edit
cannot be maximized, the pointer flickers over Files, Tab at the login
switches the keyboard layout instead of moving to the password, the
mouse does nothing at the login, the empty desktop cannot be worked
with the keyboard, a USB mouse sometimes stops after a long idle time
until it is plugged in again, the machine has no name of its own, and
Edit and View cannot be opened from a shell. These come before lifting
the memory limits of programs.

## Decision

- **Resizable program windows.** A program whose pixels hold more than
  its window calls `sys_resizable(w, h)` (service 37); the desktop then
  draws the maximize button. A click asks the program with `EV_RESIZE`
  (event 10) to take the screen below the bar, up to that size, or its
  old size back; the program lays itself out for the new size, draws
  with rows of the new width and answers with `sys_resize(w, h)`
  (service 38), and only then does the window change. Files and Edit
  hold 1024 × 768 pixels and use it; larger screens wait for the end
  of the 6 MiB regions.
- **Redraw only what changed.** Files, like View before it, draws
  nothing for a plain move of the pointer.
- **Login like elsewhere.** Tab moves between the name and the password,
  a click on a field moves there, a button `log in` does what Enter
  does. The layout is the one `keymap` stored in `/etc/keymap`; the
  login no longer switches it.
- **The empty desktop with the keyboard.** With no window on top, Tab
  goes to the power button and on through the icons, Shift+Tab back,
  the arrows move between the icons, Enter and Space open, Esc lets go.
  Enter with nothing chosen still opens a shell window.
- **A USB input device rests instead of stopping.** After three failed
  transfers in a row a keyboard, mouse, tablet or hub interface rests
  for a second and is tried again, the rest doubling up to eight
  seconds, until a report comes or the device is unplugged. `usb`
  shows how often it rested.
- **A host name.** `/etc/hostname` holds up to 63 letters, digits and
  hyphens, `tamxos` without it. `hostname [<name>]` shows or sets it
  (admins); the prompt, the status bar, the start screen and the DHCP
  requests use it.
- **`edit` and `view` in the shell** start the editor and the viewer
  with the rest of the line as their arguments, as `start` would.

## Consequences

- The prompt starts with the host name; scripts and tests that match
  `tamxos:` keep working while the name is the default.
- A program that never answers `EV_RESIZE` keeps its size.
- A mouse that keeps failing costs a transfer every few seconds instead
  of none.
