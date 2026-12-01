# ADR 0046 – A prompt with the directory, scrollback and the clock

Status: accepted (M31)

## Context

Roadmap 2 starts with the small things that make the shell pleasant
before the desktop changes shape in M32: the prompt said `tamxos> `
wherever the user stood, the terminal threw away every line that left
the top of its window, the status bar counted the uptime in seconds,
and TamXOs never told the time although the CMOS clock has been read
since M25c for the file systems.

The pieces are small, but each touches a path that was fixed so far:
the prompt appears in every test and script, the terminal has one grid
and no history, the local keyboard yields no PageUp and no modifier
with Home and End, the PS/2 mouse runs in its three-byte mode, the HID
parser skips the wheel usage, and the desktop protocol has no wheel
event.

## Decision

- The prompt is `tamxos:<directory>$ `, with `#` for an admin and `~`
  for the user's home and what lies below it; tam's home is the root,
  so an admin at the root sees `tamxos:/# `. The shell keeps the
  resolved home beside the working directory. The tests expect the new
  prompt, and the scripts split a session's output at
  `^tamxos:\S*[$#] `.
- The clock lives in `kernel/clock.tmxl`: the uptime in words
  (`up 3 h 12 min`), the inverse of `rtc_days` for dates, and
  `/etc/timezone` as `+HH:MM`, `-HH:MM` or `utc`, read at boot like
  `/etc/keymap` and set by an admin with `timezone`. The RTC is read
  as UTC; the offset is a plain number without daylight-saving rules.
  `clock_source` is the RTC behind a hook, since the host tests cannot
  do port I/O. `date` prints the local time, `uptime -h` the words of
  the bar, and the bar shows them next to `HH:MM`.
- The terminal keeps the last 1000 lines that left its top in a ring of
  full-width rows (256 KiB, static like the other large arenas) and
  shows them through a view offset: the flush composes every cell from
  history and grid, the cursor hides while scrolled, a one-pixel marker
  in the window's right gap shows the position, and new output or a key
  returns the view to the end. The history goes with the session, like
  the grid.
- The scroll keys are xterm's: `ESC[5;2~` and `ESC[6;2~` for
  Shift+PageUp and Shift+PageDown, `ESC[1;5H` and `ESC[1;5F` for
  Ctrl+Home and Ctrl+End. The keymap marks Home, End, PageUp and
  PageDown with the modifier code; the desktop holds an escape sequence
  back from the shell until its final byte, acts on these four, and
  hands every other one to the shell unchanged. The browser and the
  native viewer send the same bytes.
- The wheel is one event of signed notches, positive towards the user:
  the PS/2 mouse is switched to IntelliMouse mode at boot (sample rates
  200, 100, 80, then the ID), the HID parser takes the wheel usage of a
  relative pointer and boot mice their fourth byte, and the desktop
  protocol gets the message `WHEEL` (0x15, one signed byte). Three
  lines per notch.

## Consequences

- Every shell transcript in the docs shows `tamxos:/# `; the course
  videos keep the old prompt until they are rendered again.
- The status bar's middle field is 22 characters wide, so the login
  field is narrower on small screens (14 characters at 640 pixels).
- `keymap_feed` yields up to 8 bytes; its callers pass a buffer of
  that size.
- A PS/2 mouse without a wheel keeps its three-byte packets: the probe
  fails harmlessly and the decoder stays in the three-byte mode.
- The scrollback belongs to the desktop's terminal; an SSH session
  scrolls in its client's own emulator as before.
