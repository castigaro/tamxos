# M83 – Fingers for programs (1.4.0)

A program can take the web desktop's fingers, every finger on its own,
so a game can have a thumb stick and buttons on a phone. The decision is
ADR 0117; the user guide is [programs.md](../guide/programs.md). The raw
mouse of M79 ([m79-design.md](m79-design.md)) is the model.

## Files

| File | Holds |
| --- | --- |
| `kernel/desktop.tmxl` | the window's `touch_raw` (appended), `desktop_program_touch_raw`, `desk_touch_top`, `desktop_touch_wanted`, `desktop_touch`; `desk_hit` and `desk_program_pointer` for full-screen windows |
| `kernel/deskcore.tmxl` | `desk_prog_touch_raw`, `desk_remote_touch` into the domain `desk` |
| `kernel/proc.tmxl` | `PROC_SYS_TOUCH_RAW` 63, `PROC_EV_TOUCH` 14 |
| `kernel/net/remote.tmxl` | `REMOTE_MSG_TOUCH` 0x1F in, `REMOTE_MSG_TOUCH_WANTED` 0x20 out, the viewer's `touch` (appended), `remote_touches`, `remote_touch_sent` |
| `lib/sys.tmxl` | `sys_touch_raw`, `EV_TOUCH`, `TOUCH_DOWN`, `TOUCH_MOVE`, `TOUCH_UP` |
| `clients/web/index.html` | `touchRaw`, `touchSlot`, `sendTouch`, `touchWanted` |
| `programs/fingers.tmxl` | a window that takes fingers, draws them and logs press and release |

## The way of a finger

- **The page**: while `touchWanted` (set by `TOUCH_WANTED`), the touch
  handlers call `touchRaw` first and return: `preventDefault` keeps the
  browser from making mouse events of the touch, every changed touch
  gets a number 0 to 9 (`touchSlot`, kept while the finger is down), and
  `TOUCH` goes out with the phase and the place in the desktop's pixels,
  as `sendMouseAt` computes it. Moves of a finger go at most 60 times a
  second; a press and a release always go. The canvas keeps
  `touch-action: none` (the class `drag`) while fingers are wanted.
- **The server**: `remote_handle_message` takes `TOUCH` of 7 bytes from
  a logged-in viewer, counts it and calls `desk_remote_touch`.
- **The desktop**: `desktop_touch` sends `EV_TOUCH` to the program of the
  top window when it asked for fingers (`desk_touch_top`), with the place
  relative to `desk_body_rect`, so a full-screen window counts from its
  picture in the middle; other fingers are dropped.
- **Told to the viewers**: `remote_serve` asks `desktop_touch_wanted`
  with `desktop_captured` on every pass and sends `TOUCH_WANTED` 1 or 0
  when it changed, keeping `v.touch` only when the message found room.
  A focus change needs nothing else.

## Full screen

- `desk_hit` answers `DESK_HIT_BODY` for any point of a full-screen
  window, so a press at the top no longer moves or closes it, and
  `desk_program_pointer` counts from `desk_body_rect` instead of a frame
  and title bar.

## Tests

- `remote_test` 4e: `TOUCH` from a logged-in viewer counts, a short one
  does not; `TOUCH_WANTED` 1 once when a window takes fingers, 0 when it
  lets them go.
- `desktop_test` 83: in full screen a press at the top hits the body, a
  pointer event and the fingers count from the picture; no `EV_TOUCH`
  before the window asked, `EV_TOUCH` with number and phase after it,
  none to a window below another.
- `desktop-test`: `programs/fingers.tmxl` started from the viewer's
  shell window makes the server send `TOUCH_WANTED` 1, three `TOUCH`
  messages reach it as press, move and release, and its end sends
  `TOUCH_WANTED` 0; with tier 1 and the desktop group on `tamxos-next`.

## Later: the key bar for programs (1.4.2)

The bar below the web desktop's picture sent only key bytes, and a
window with raw keys gets none, so TamX Invaders on a phone could not
reach F11 for full screen. Each key of the bar now sends `KEYCODE` down
and up before its bytes, as a keyboard does (`sendScancode` with the
names of `SCANCODES`, Shift+Insert inside a Shift), and the desktop
gives a window the one or the other. F11 joins the F keys behind `Fn`;
F12 stays out, since it stays the desktop's (the boot log on the local
keyboard).

Test: by hand in Edge's phone emulation on `tamxos-next`, F11 of the
bar puts TamX Invaders on the whole screen; tier 1 with `desktop-test`
and `tls-test`.
