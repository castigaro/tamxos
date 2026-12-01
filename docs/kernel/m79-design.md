# M79 – The raw mouse (0.73.0)

The mouse's travel and buttons for a program window that takes the
mouse: the decision is ADR 0110; this page is how it is built.

## The kernel

- **The service.** `PROC_SYS_MOUSE_RAW` 60 (`SYS_MOUSE_RAW` and
  `sys_mouse_raw(on) -> bool` in `lib/sys.tmxl`, `EV_MOUSERAW` 13) needs
  a window (`PROC_E_STATE` without) and calls the hook
  `proc_win_mouse_raw`, which `desktop_init` points at
  `desk_prog_mouse_raw` (`kernel/deskcore.tmxl`, inside `enter desk`),
  which calls `desktop_program_mouse_raw(i, on)`: it sets the appended
  `Window.mouse_raw`, cleared in `desktop_program_open`.
- **Who has the mouse.** `desk_capture_top` (`kernel/desktop.tmxl`) is
  the top window when it is a program window with `mouse_raw`, else
  `DESK_NONE`; `desktop_captured` says whether there is one. Nothing
  else is stored: a change of the top window changes the answer at once.
- **The pointer.** `desk_capture_sync` compares the answer with
  `desk_captured_was` and hides the pointer when a program took the
  mouse or shows it when none has it; `desktop_pointer_show` draws
  nothing while `desk_captured_was` is set, so repaints leave it hidden.
  The two mouse entries and `desktop_tick` call it.
- **The travel.** `desktop_mouse_move(dx, dy, buttons)`, the entry of
  the mice, and `desktop_mouse(x, y, buttons)`, the entry of the viewers
  and tablets, call `desk_capture_send(i, dx, dy, buttons)` while a
  program has the mouse, which queues `PROC_EV_MOUSERAW` with the travel
  as two's-complement words and the buttons, nothing when neither
  changed, and keeps `desktop_buttons` current so that the desktop sees
  no stale press afterwards. `desktop_mouse` always keeps the last
  absolute position in `desk_abs_x`, `desk_abs_y` (`desk_abs_ok`) and
  takes the travel from it.
- **The viewers.** `REMOTE_MSG_MOUSE_REL` 0x1D (`kernel/net/remote.tmxl`)
  carries dx and dy as big-endian i16 and the buttons; a logged-in
  viewer's message of 6 bytes goes to `desk_remote_mouse_rel` (`in
  thread`, `desktop_mouse_move`) and counts in `remote_mouse_rels`.
  `remote_serve` reads `desktop_captured` in the same `enter desk` as
  `fb_geom` and, when it differs from the appended
  `RemoteViewer.capture` (false at attach), sends `REMOTE_MSG_CAPTURE`
  0x1E with 1 or 0 and counts it in `remote_captures_sent`.

## The viewers

- **The page.** `clients/web/index.html` keeps `captureWanted` from
  `MSG_CAPTURE`, asks `canvas.requestPointerLock()` at a press while it
  is set and leaves the lock when it is cleared. While the canvas holds
  the lock, `mousemove` adds `movementX`/`movementY` scaled to desktop
  pixels into `relX`/`relY`, and `sendRel` sends the whole part at most
  60 times a second, at once with a button change, keeping the rest.
- **The native viewer.** `clients/native` parses `Capture(bool)` and
  posts `WM_APP_CAPTURE`; `App::clip` hides the cursor, clips it to the
  client area (`ClipCursor`) and puts it in the middle (`SetCursorPos`
  through `ClientToScreen`); `on_locked_move` sends the travel from the
  middle scaled to desktop pixels with its remainder in `rel_rest` and
  puts the cursor back; a button sends `mouse_rel(0, 0, buttons)`.
  `WM_KILLFOCUS` lets the cursor go, `WM_SETFOCUS` takes it again while
  the capture is wanted, `WM_MOVE` and `WM_SIZE` clip again.

## Using it

A program calls `sys_mouse_raw(true)` after `sys_window` and reads
`EV_MOUSERAW` with `ev.a as i64` and `ev.b as i64`;
`programs/mouse.tmxl` moves a cross by the travel, logs `mouse: <x> <y>
buttons <b>` at every button change and `mouse: total …` when Esc is
released.

## Tests

- Host: `desktop_test` 68 (the travel goes to the program only after it
  asked, from the mice and from positions, buttons alone count, the
  pointer stays hidden and in place, Alt+Tab gives it back and takes it
  again, letting go shows it), `remote_test` 4d (a relative travel
  counts after the login, a short one does not, `CAPTURE` 1 once when a
  program takes the mouse and 0 when it lets go; its helpers
  `desk_test_capture` and `desk_test_close` in
  `kernel/tests/desk_outside.tmxl` mark the desktop ready around the
  window and unready again), the native viewer's
  `relative_travel_and_capture`.
- Live: `apps-test` section 9 starts `mouse.tmxl`, moves the PS/2
  mouse by 60, 20 through QMP, clicks, moves by -10, 5 and presses Esc,
  and finds `mouse: 60 20 buttons 1`, `mouse: 60 20 buttons 0` and
  `mouse: total 50 25 buttons 0`.
