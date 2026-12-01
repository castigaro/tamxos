# ADR 0104 – The desktop at one place at a time

Status: accepted (0.67.0)

## Context

TamXOs has one desktop session, which the local screen and up to four
viewers (browsers and the native viewer) shared: the monitor showed
what the browser showed, a video opened on the phone played on the
monitor too, and with M69 the guest's viewer carried that picture to
the monitor as well. The user wants the monitor to show the login
screen while a browser has the desktop, and a login at the monitor to
log the browser out. M66's phone shape was also published into a
region sized for the device, so the monitor showed it unreadably.

## Decision

- **One place at a time.** The place that logged in last has the
  desktop. While a viewer has it, the monitor shows the local login
  screen (the bar, the logo and the login dialog); a login there takes
  the desktop over and logs every viewer out (`LOGIN_FAIL` with the new
  reason `REMOTE_LOGIN_TAKEN` 4, "the local screen took the desktop").
  A viewer logging in while the console is in locks the console, whose
  join goes with it; the session goes on in the viewer with its
  windows.
- **Two surfaces, one painter.** The desktop moves into RAM of its
  logical size (`fb_local_on`, the machinery of M66's phone mode),
  unchanged for the viewers, and the device keeps its memory. Between
  `fb_dev_begin` and `fb_dev_end` the screen's fields point at the
  device, so the desktop's own painters draw the login screen there at
  the device's scale; the pixels drawn grow a rectangle for the share
  job and leave the desktop's tiles alone. No second drawing code.
- **The guest's viewer shows the device.** When the display is a
  guest's (M69), the released frames are the device surface: the share
  job publishes the login screen's rectangle from them while a viewer
  has the desktop, and the whole desktop again afterwards; the region
  takes the device's logical size then. A desktop that changed its size
  (a phone's shape) gets a new region of that size.
- **Keys and the mouse as before.** The console's login line takes the
  keys while a session is open elsewhere, as it did; the mouse works
  the login dialog only on the start screen.

## Consequences

- Only one place sees the session; a video opened in the browser
  neither shows nor sounds at the monitor unless `sound=lenovo` asks
  for the speakers.
- `screen` adds `, the login screen shows while 1 viewer has the
  desktop`; the log says `desktop: the monitor shows the login screen
  for a viewer`, `desktop: the local login took the desktop from N
  viewers` and `console: local logout, a viewer took the desktop`.
- The last viewer leaving takes the phone's shape with it, so the
  desktop is the device's again (before, it stayed the phone's until a
  mouse logged in).
- Left out: a choice to mirror the session at both places; the mouse on
  the device's login dialog; the first-start dialogs, which never meet
  a viewer.
