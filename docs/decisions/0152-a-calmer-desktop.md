# ADR 0152 – A calmer desktop

Status: accepted (1.23.0)

## Context

Four things showed on the Lenovo's monitor:

- After a restart, the first local login left a shell window open over
  the icons. The first check of the password reads `/etc/users` from the
  disk and takes a moment. A key typed meanwhile, or a repeat of the
  Enter that sent the password, reached the fresh desktop, where Enter
  opens a shell. Shell windows opened in the top left corner, over the
  icons.
- Every shortcut, also `start /programs/tamxpuck`, opened a shell window
  that ran its command (M65b, ADR 0095). The fixed icons start their
  programs without one.
- The pointer flickered over a program's window. The desktop lifts the
  pointer while it draws under it, and for TamX Puck's picture of
  1024×640 that took 51 ms of every 62 ms frame.
- Moving TamX Puck's window broke its sound up. The main loop stalled
  for up to 146 ms while the desktop drew, and since M100 the HD Audio
  driver keeps only about 80 ms ahead.

## Decision

- **Quiet after a local login.** For half a second after the console
  logs a user in (`CONSOLE_QUIET_TICKS`), it drops key bytes instead of
  handing them to the desktop.
- **Shell windows in the middle.** The first shell window opens in the
  middle of the screen below the bar, every further one a cascade step
  of 24 pixels on while it fits, else in the middle again. Each opening
  logs `desktop: window opened at X,Y size CxR`, apart from the end of a
  move, which logs `desktop: window at X,Y size CxR`.
- **A shortcut that starts, starts.** A shortcut whose command is
  `start <path> [<args>]` begins its program the way a fixed icon does.
  The path is taken from the user's home, a directory means its
  `main.tmxl`, and the home is the working directory. Any other command,
  `start -t`, a path on the boot partition, or a start that fails (such
  as a program that does not compile) runs in a shell window as before,
  which shows why.
- **The pointer is lifted only for its own rows.** Drawing a rectangle
  that the pointer lies in is split into three bands: the rows above
  the pointer, its own 12 rows, and the rows below. The pointer is
  lifted and drawn again around the middle band alone. A rectangle while
  the pointer lies on the status bar is still drawn whole with the
  pointer lifted, since the bar draws whole.
- **The sound's floor grows after an underrun.** When the link overtook
  the fill, the silence floor grows by what the link played beyond it
  plus a chunk of 4 KiB, up to `HDA_AHEAD`. Silence of the new floor goes
  ahead of the next sound. Every stream starts at 21 ms again. `snd`'s
  timing adds `silence ahead` and `underruns`.

## Consequences

- A key typed within half a second after a local login is lost; nobody
  aims that fast at a desktop that has just appeared.
- A shortcut's program prints nowhere a user sees, and a failing start
  still opens a shell with the error.
- On a machine whose main loop stalls, the sound's delay grows once, to
  the longest stall seen, and stays there until the next stream; on one
  that does not, it stays at about 80 ms.
- The stall itself and TamX Puck's 16 frames a second come from writing
  the uncached framebuffer. The next milestone maps it write-combining.
- `console_test` 19 and 44, `desktop_test` 68 and 69, `deskcore_test` 11
  and `hda_test` 5 and 6 cover the changes.
