# ADR 0047 – Windows

Status: accepted (M32)

## Context

The desktop of M4 had one terminal window, drawn straight into the
framebuffer by the terminal code itself, with a shell that started at
boot before anybody had logged in. Roadmap 2 wants programs with a
window each (M34), a file manager and an editor (M35, M36), a start
screen with a login dialog (M33), and the usual controls on every
window. The single window, its global terminal state and the
auto-started shell stand in the way of all of them.

The framebuffer knows no clipping, no overlay buffer and no blit; the
pointer's save-under is the only piece of screen that is kept aside.
Every pixel write bumps a tile generation that the remote viewers send,
so a full repaint on every change would flood them.

## Decision

- The terminal is a component: `kernel/term.tmxl` holds a `Term`
  record (grid, shadow, cursor, escape parser, history, view) and the
  procedures take it as their first argument. `kernel/draw.tmxl` adds
  rectangles and drawing clipped to one, so a terminal can be
  repainted within the part of it that shows.
- The desktop keeps up to eight `Window` records, each with its kind,
  geometry, title and, for a shell window, its own terminal, its own
  `Shell` and its own held-back escape sequence. `desk_order` lists
  the windows that show, bottom to top; the top one has the focus and
  the keyboard. Minimized windows are used but not in the order.
- Drawing takes two paths. The window on top draws its changed cells
  straight away, as before. Everything else goes through a damage
  rectangle: `desk_paint_rect` fills the background, draws the icon and
  then every window that reaches into the rectangle in depth order,
  clipped to it. A window below the top that has output computes the
  rectangle of its changed cells and repaints that; a move, resize,
  raise, minimize or close repaints the union of the old and the new
  place. No window ever draws over one above it.
- Dialogs are windows of their own kind: `kernel/dialog.tmxl` holds the
  rows (text and buttons) and the selection, the desktop draws the
  frame and routes keys and clicks. A dialog on top is modal: clicks
  elsewhere do nothing, keys go to it. The power menu and the two
  confirmations are such dialogs, centred on the screen.
- A session begins with the empty desktop and the icon. Enter or a
  double click opens a shell window; every further one opens cascaded
  by 24 pixels. `exit` closes its window, `logout` ends the session.
  The session's end closes every window and logs its shell out.
- The chords Alt+Tab, Alt+F4 and Ctrl+Alt+F9 cannot be bytes, so the
  console recognises them below the byte level from the scan codes and
  the held modifiers and hands them to `desktop_chord`; the browser
  and the native viewer send Ctrl+Alt+F9 as xterm's `ESC[20;7~`, which
  the desktop treats the same way. The emergency shell opens on top of
  everything, a dialog included.
- An escape sequence held back from the shell is released after 20
  ticks, so a lone Escape reaches a dialog or the shell.
- The title bar carries three buttons; the bottom bar keeps the orange
  handle and resizes in both directions, as before.

## Consequences

- `desk_wins` holds eight terminals with their histories, about
  2.6 MiB of static memory; the kernel's static arenas were already of
  that order.
- The shell's singletons (one copy job, one check or shrink, the run
  target) stay as they are: shell windows share them like SSH sessions
  do, and a second long job is refused as before.
- Tests and scripts that typed into the auto-started shell press Enter
  after the login first; `scripts/console-test.ps1` and
  `scripts/desktop-test.ps1` do so, the log line
  `desktop: window at X,Y size CxR` keeps its form.
- Remote viewers need no protocol change: they see the picture.
- A terminal window below another repaints its changed rectangle
  through the depth order on every output, which costs more than the
  top window's direct draw; output to a background window is rare.
