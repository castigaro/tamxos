# M32 – Windows

Design of the window layer of roadmap 2 (ADR 0047): windows with the
usual controls in depth order, the terminal as a component, dialogs,
the desktop with its icon and the power menu, and the chords that the
console recognises below the byte level.

## The pieces

- `kernel/draw.tmxl`: `Rect` with `rect_clip`, `rect_union`,
  `rect_contains` and `rect_overlaps`, and `draw_fill`, `draw_glyph`,
  `draw_bytes`, `draw_text` that draw clipped to a rectangle. A glyph
  wholly inside the clip takes `fb_char`; one on its edge goes pixel by
  pixel through the font table.
- `kernel/term.tmxl`: the `Term` record (grid, shadow, cursor, escape
  parser, history ring and view) and the `term_*` procedures of M4 and
  M31 with the terminal as their first argument. `term_flush(t, clip,
  force)` draws the changed cells, or with `force` every cell touching
  the clip; `term_changed_rect` tells where the next flush would draw;
  `term_invalidate` forgets the screen after a move.
- `kernel/dialog.tmxl`: the `Dialog` record with up to eight rows of
  text or buttons, the selection the arrows and Tab move, `dialog_draw`
  for the rows, `dialog_key`, `dialog_seq` and `dialog_hit`.
- `kernel/desktop.tmxl`: the windows, the status bar, the pointer, the
  session and the input.

## Windows

`Window` holds `used`, `kind` (`DESK_KIND_SHELL` or `DESK_KIND_DIALOG`),
`min`, `max`, the outer rectangle `x`, `y`, `w`, `h`, the grid `cols`
and `rows`, the wanted geometry of the next redraw, the geometry before
a maximize, the title, and for a shell window `term`, `shell` and the
escape sequence held back from the shell (`key_seq`, `key_n`,
`key_at`); a dialog window holds `dialog`. `desk_wins` has eight of
them, `desk_order` the shown ones bottom to top, `desk_count` their
number. `desk_top()` is the window with the focus and the keyboard;
minimized windows are not in the order.

A shell window's output hook is one of `desk_write_0` to
`desk_write_7`, since a shell knows only a procedure without arguments
of its own; `desk_write(i, …)` feeds the terminal and flushes.

Geometry: the first shell window opens at (16, 32) with the screen's
default grid (80×24 at most), every further one 24 pixels further right
and down while that fits, else at the default corner again; since M101
the first opens in the middle of the screen ([m101-design.md](m101-design.md)). The frame
is as in M4 (border, 12 px title bar, 6 px bottom bar with the orange
handle), the title bar now ends with three 10 px buttons: minimize,
maximize and close. The focused window's title bar is `0x2A3A55` with
orange text, the others `0x1F2A3F` with grey text.

## Drawing

Two paths keep the depth order right without an overlay buffer:

- The window on top draws its changed cells straight into the screen
  (`desk_flush_win` with `term_flush(t, screen, false)`), as before.
- Everything else is a damage rectangle: `desk_paint_rect(r)` clips r
  to the screen, lifts the pointer if it lies inside, fills the
  background below the bar, draws the icon, then every window that
  reaches into r in depth order (frame, then `term_flush` with `force`,
  or the dialog's rows), all clipped to r, and the status bar if r
  touches it. A window below the top with new output repaints
  `term_changed_rect` of its terminal; a move or resize repaints the
  union of the old and the new rectangle; a raise repaints the raised
  window's rectangle and the old top's title bar; a close or minimize
  repaints the vacated rectangle and the new top's title bar.

The pointer stays as in M4: hidden while drawing under it, shown
afterwards with its save-under. The boot log overlay hides the desktop
as before; `desktop_repaint` draws the bar and then the whole area
below it through `desk_paint_rect`.

## Presses and drags

`desk_press` runs on the left button's press. A dialog on top takes
every click alone: its title bar starts a move, a click on an enabled
button row chooses it, anything else does nothing. Otherwise the
topmost window under the pointer (`desk_win_at`) comes to the front
(`desk_raise`), and the hit decides: a title button minimizes,
maximizes or closes, the rest of the title bar starts a move, the
bottom bar of a terminal window a resize, the body nothing more. A
press on the bar hits the power button or one of the minimized
windows' buttons; a press on the desktop selects the icon, a second
within 40 ticks opens a shell window.

Drags work as in M4 with the dragged window in `desk_drag_win`: the
wanted geometry follows the pointer with the clamps, `desk_apply`
draws at most every four ticks, the release draws and logs
`desktop: window at X,Y size CxR`. Maximize fills the screen below the
bar and remembers the geometry before it; a resize by hand ends the
maximized state.

## The status bar

Left to right: version, the console's field, the uptime and the clock
in the middle, the buttons of the minimized windows (up to four, each
with the window's title, between the clock and the address), the
address, and the power button at the right end. A click on a minimized
window's button brings it back on top; the power button opens the power
menu.

## Dialogs

`desk_open_dialog(purpose)` fills a `Dialog`, makes a window of kind
`DESK_KIND_DIALOG` for it, centred below the bar, and puts it on top.
The power menu (`DESK_DLG_POWER`) has the buttons log out, restart,
shut down and cancel; restart and shut down are enabled for admins only
(`desktop_user_admin`). Restart and shut down open a second dialog that
asks once more; its restart or shut down logs `kernel: reboot requested
by <user>` or `kernel: power off requested by <user>` and calls
`power_request_reboot` or `power_request_off` with half a second, like
the shell's commands. Log out calls `desktop_end_session`.

Keys for a dialog: Up, Down, Left, Right and Tab move between the
enabled buttons, Enter chooses, Escape cancels; the mouse chooses by a
click on a button.

## Keys and chords

`desktop_key` takes bytes for the window on top. A plain byte goes to
the dialog or the shell at once; an escape sequence is held in the
window's `key_seq` until its final byte: `ESC[20;7~` opens the
emergency shell, a dialog takes the arrows, a shell window the scroll
keys of M31, and the rest goes on to the shell in order. A sequence
held longer than 20 ticks is released by `desktop_tick`, so a lone
Escape reaches a dialog or the shell. Without a window, Enter opens a
shell. `exit` in a shell closes its window; `logout` ends the session.

The console recognises the chords from the scan codes: `console_scan`
asks `console_chord_of` for a pressed plain key while Alt (not AltGr)
is held: Tab gives `DESK_CHORD_NEXT`, F4 `DESK_CHORD_CLOSE`, and with
Ctrl as well F9 gives `DESK_CHORD_EMERGENCY`; the keymap yields no bytes
for these keys with Alt held, and the chord goes through
`console_chord_out` to `desktop_chord`, while the console is logged in
and the boot log is not up. `desktop_chord`: NEXT raises the window at
the bottom (a rotation through the windows, not while a dialog is on
top), CLOSE closes the window on top, EMERGENCY opens a shell on top of
everything. The browser sends Ctrl+Alt+F9 as the bytes above from its
`keydown`; the native viewer from `WM_SYSKEYDOWN` with `GetKeyState`
for Ctrl and Alt.

## The session

`desk_session_start` records the user and draws the icon; no window
opens. `desk_session_stop` closes every window (the shells logged out),
clears the order and repaints the desktop. `desktop_join`,
`desktop_leave` and `desktop_end_session` work as before.

## Tests

- `kernel/tests/desktop_test.tmxl`: the groups of M4 and M31 on the
  first window (Enter after the join), and the new ones: the second
  window cascaded and dim, a click and Alt+Tab moving the focus, output
  of the window below drawn only where it shows, Alt+F4 and the close
  button, minimized buttons in the bar and maximize on the 640 px
  screen, a modal dialog with Escape through the timeout, the power
  menu for a user and for an admin with the confirmation, and the
  emergency shell over a dialog.
- `kernel/tests/console_test.tmxl`: the three chords as scan codes with
  the held modifiers, a plain Tab as a byte, and no chords while locked.
- `scripts/console-test.ps1` and `scripts/desktop-test.ps1` press Enter
  after the login and drag the first window as before;
  `scripts/native-test.ps1` sees the empty desktop's tiles.

## Open points

- Programs (M34) need a window of their own kind with a pixel buffer;
  the damage repaint draws it like a terminal.
- Alt+Tab and Alt+F4 are not reachable from the browser or the native
  viewer, since the host takes them; the mouse serves there.
- Windows cannot be resized at their left or top edge.

## Notes from later rounds

- Rule: never draw a window over one above it. Only the top window
  draws its cells directly; everything else goes through
  `desk_paint_rect` in depth order.
- Since M53d `desktop_mouse` and `desktop_tick` run in the domain
  `desk` (see the M53d design).
