# ADR 0116 – Full screen, a row copy for the flush, where the session is shown

Status: accepted (1.3.0)

## Context

TamX Invaders (tamxos-apps) wants to play full screen on F11, not from a
menu, and its sound came from the PC's speakers while the user played
on a phone. A window could only be maximized below the status bar, a
program could not learn where the session is shown, and the desktop
copied a window's pixels to the screen one call of `fb_pixel` at a
time, so a big window's flush was slow.

## Decision

- **Full screen is a service for the programs that want it** (the
  user's choice, not a desktop key for every window):
  `SYS_FULLSCREEN` 61 with 1 on, 0 off, 2 the other way and 3 the
  screen's size. Only a resizable window can; it covers the whole screen
  without frame and status bar, takes the screen's size through
  `EV_RESIZE` and `sys_resize` like a maximize, and ends full screen by
  itself when another window comes on top, when it is minimized or when
  the screen changes. The kernel's keys stay the desktop's.
- **`fb_row`** copies a run of pixels of one row exactly as that many
  calls of `fb_pixel` would, with the scale, the device surface, the RAM
  copy and the viewers' tiles taken once for the run. It becomes the
  third place allowed to touch `fb_base`; `desk_blit` uses it (the
  user's choice).
- **`SYS_PLACE` 62** tells a program where the session is shown: the
  machine's own screen, the viewers, and phone mode on top.

## Consequences

- The rule of CONTRIBUTING reads "Only `fb_pixel`, `fb_row` and
  `fb_read` touch `fb_base`"; the release to a guest, the RAM copy,
  phone mode and the device surface keep working since `fb_row` goes
  the same ways as `fb_pixel`.
- `Window` gets `full`, `full_x`, `full_y`, `full_pw` and `full_ph`,
  appended.
- Pixels smaller than the screen sit in the middle on black, so any
  resizable program can go full screen; `sys_screen_size` lets one
  reserve enough for a picture without bars.
- The status bar's painters skip while a full-screen window is on top.
