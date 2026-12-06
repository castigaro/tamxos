# M82 – Full screen, a row copy and where the session is shown (1.3.0)

A program window can cover the whole screen, the desktop copies a
window's pixels a row at a time, and a program can ask where the
session is shown, so a game plays full screen on F11 and sends its
sound to the device the user looks at. The decision is ADR 0116; the
user guide is [programs.md](../guide/programs.md) and
[desktop.md](../guide/desktop.md#windows).

## Files

| File | Holds |
| --- | --- |
| `kernel/fb.tmxl` | `fb_row`: n pixels of one row as n calls of `fb_pixel` would write them |
| `kernel/desktop.tmxl` | `desk_blit` row by row; the window's `full`, `full_x`, `full_y`, `full_pw`, `full_ph` (appended); `desk_program_full`, `desk_full_on`, `desktop_program_full`, `desktop_where`; the status bar's painters skip under a full window |
| `kernel/deskcore.tmxl` | `desk_prog_full` and `desk_where` into the domain `desk` |
| `kernel/proc.tmxl` | `PROC_SYS_FULLSCREEN` 61, `PROC_SYS_PLACE` 62, `PROC_PLACE_LOCAL`, `_VIEWERS`, `_PHONE` |
| `lib/sys.tmxl` | `sys_fullscreen`, `sys_fullscreen_toggle`, `sys_screen_size`, `sys_place`, `SYS_PLACE_*` |

## The row copy

- `fb_row(x, y, px, n)` is the third place beside `fb_pixel` and
  `fb_read` that touches `fb_base` (CONTRIBUTING). It cuts the run at
  the screen's right edge and writes each pixel once at scale 1 and as
  a block of four at scale 2. On the device surface (M69) it grows the
  share job's rectangle once; otherwise it copies the run into the RAM
  copy (M56a) and marks each tile it crosses dirty, raising its
  generation once.
- The viewers only compare generations, so one step per run instead of
  one per pixel changes nothing they see.
- `desk_blit` calls it for every row of a window's clipped body; it is
  the only blit of program pixels, also inside `desk_draw_frame`.
- `fb_rect` fills whole rows through it with a run of its colour
  (`fb_run`, refilled only when the colour or the width grows), so the
  desktop's background, the bar and the black bands of a full-screen
  window fill a row at a time too.
- On `tamxos-next` TamX Invaders' 1024 × 640 window now flushes in 8 to
  9 ms instead of 19, and full screen at 1280 × 800 in 9 ms.

## Full screen

- `sys_fullscreen(true)` asks for it, `sys_fullscreen_toggle()` turns it
  the other way, `sys_fullscreen(false)` ends it; the answer is the
  window's state after the call. Only a resizable window
  (`sys_resizable`) can.
- **On** (`desk_program_full`): the window comes on top, unminimized
  first; its corner and size go into `full_x`, `full_y`, `full_pw` and
  `full_ph`, and it covers the screen from (0, 0) with the screen's
  rectangle. The program gets `EV_RESIZE` with the screen's size cut to
  its pixels' area, as for maximize, and takes it with `sys_resize`
  (`desktop_program_resize` allows up to the whole screen then). Pixels
  smaller than the screen sit in the middle; `desk_draw_frame` fills the
  rest black.
- **Off**: the window goes back to its corner with its frame and asks
  for its old size.
- It ends by itself when another window comes on top
  (`desk_order_push`: Alt+Tab, a new window, a dialog), when the window
  is minimized, and when the screen changes (`desktop_screen_changed`,
  phone mode included).
- It also ends when the window closes, for example when its program
  exits in full screen: `desk_close` clears `full` and repaints the
  desktop with the bar. Every opening of a window slot clears `full`
  as well (1.19.1). Before that, the next window in the slot opened
  without its frame on black, with no bar.
- While the window on top is full (`desk_full_on`), `desk_draw_status`
  and the painters of the bar's parts (address, uptime, clock, field,
  power button, minimized windows) draw nothing, and `desktop_repaint`
  paints from row 0. Leaving clears the uptime's and clock's last texts,
  so the bar comes back whole.
- The kernel's keys (F12, Ctrl+Alt+Delete, Alt+Tab, Alt+F4, Ctrl+Alt+F9)
  are taken before a window's raw keys, so full screen never locks the
  user in. F11 is the program's.
- `sys_screen_size` (the service with 3) names the screen's size, also
  before the program has a window, so a program can reserve pixels for a
  picture without bars.

## Where the session is shown

- `sys_place` answers `SYS_PLACE_VIEWERS` while viewers hold the session
  (the monitor shows the login screen then, M69), else
  `SYS_PLACE_LOCAL`, with `SYS_PLACE_PHONE` added in phone mode (M66);
  0 without a session (`desktop_where`).
- A program sends its sound with it: to `SYS_AUDIO_VIEWERS` while the
  session is the viewers', to the speakers while it is the machine's own
  screen. The answer changes when a viewer takes the desktop or a local
  login takes it back, so a program asks again now and then.

## Tests

- `fb_row_test`: a row through `fb_row` leaves the same pixels, RAM copy,
  device rectangle and changed tiles as through `fb_pixel`: inside, cut
  at the edge, outside, empty, with the RAM copy, at scale 2 and on the
  device surface; a rectangle through `fb_rect` the same as pixel by
  pixel, also cut and in two colours one after the other.
- `desktop_test` 82: full screen on, the size asked for, the picture in
  the middle on black, no bar, back with the bar, and the end when a
  shell window comes on top; since 1.19.1 also a window closed in full
  screen, after which the bar is back, and a slot left full that opens
  framed; 64 and 65 the place in phone mode and for
  viewers.
- On `tamxos-next`: tier 1 with `desktop-test`, `console-test`,
  `files-test`, `edit-test`, `apps-test`, `native-test`, `usb-test`,
  `desk-load-test` and `pass-test`.
