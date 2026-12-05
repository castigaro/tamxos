# M31 – Shell and status bar

Design of the first round of roadmap 2 (ADR 0046): the prompt with the
working directory, the clock in the status bar with `date` and
`timezone`, the uptime in words, and the terminal's scrollback with its
keys and the mouse wheel.

## The prompt

`shell_prompt` writes `tamxos:`, then the working directory and `# ` or
`$ `. The `Shell` record keeps `home` and `home_len` beside `cwd`,
resolved by `shell_set_user` through `path_resolve` like the working
directory, so the comparison is byte for byte: when `cwd` starts with
`home` and either ends there or goes on with `/`, the prompt writes `~`
and the rest; else `/` and the whole path. A logged-out shell has no
home and prints `tamxos:/$ `. tam's home is the root, so an admin at
the root sees `tamxos:/# `.

The prompt reaches SSH sessions and the desktop through the same
`write` hook, so the tests and the scripts changed with it:
`kernel/tests/shell_test.tmxl` and `setup_test.tmxl` expect
`tamxos:/# `, `tamxos:~$ ` for bob and dan and `tamxos:/$ ` after a
logout; the scripts that split a session's output at prompt lines
match `^tamxos:\S*[$#] `, `ssh-test.ps1` expects `tamxos:/# `, and
`help <command>` prints `docs/guide/shell.md`, whose transcripts show
the new prompt.

## The clock

`kernel/clock.tmxl` builds on `rtc.tmxl` and the file system:

- `clock_source` is a hook that defaults to `arch_clock_read`; host tests put a
  stand-in there, because port I/O faults on the host. `clock_local`
  adds the offset of `/etc/timezone` and answers 0 while the RTC shows
  no date or the offset would reach below 1970.
- `clock_civil` turns seconds since 1970 into year, month, day, hour,
  minute and second with the inverse of `civil_days` (the civil-from-days
  algorithm); `clock_format_hm` and `clock_format_date` print `HH:MM`
  and `YYYY-MM-DD HH:MM:SS`, `clock_format_tz` the offset.
- `clock_format_uptime` prints `up 37 s`, `up 12 min`, `up 3 h 12 min`
  or `up 2 d 3 h`, at most 14 characters, so the bar's field of 16
  holds it.
- `/etc/timezone` holds `+HH:MM` and a line end, written as the system
  with the bits 64 like `/etc/keymap`; `clock_tz_parse` takes `+HH:MM`,
  `-HH:MM` and `utc` up to 14 hours either way and answers the minutes
  with the bit `CLOCK_TZ_WEST` for the west. `clock_load` runs after
  `keymap_load` and logs `clock: timezone +02:00 from /etc/timezone` or
  `clock: utc`, then the date.

The shell's `uptime -h`, `date` and `timezone` use these; `timezone`
with an argument needs an admin and writes the file through
`clock_tz_set`. The desktop draws the uptime with `clock_format_uptime`
and the clock right of it: the middle field of the bar is
`DESKTOP_MID_CHARS` = 16 + 1 + 5 characters wide and centred, and
`desk_draw_clock` redraws the characters that changed once per second,
`--:--` without a date.

## The scrollback

`term_scroll` copies the row that leaves the top into `term_hist`, a
ring of `TERM_HIST_LINES` = 1000 rows of `TERM_MAX_COLS` = 256 bytes
(256 KiB, static like the other large arenas), with `term_hist_n` rows
kept and `term_hist_head` the next slot. `term_view` is the number of
history rows shown above the grid, 0 for the live view.

`term_flush` composes every cell through `term_view_char`: the first
`term_view` rows come from the history, counted back from the head, the
rest from the grid shifted down; the cursor is drawn only in the live
view. `term_draw_marker` paints the one-pixel gap between the grid and
the right border: black in the live view, else an orange thumb whose
place and height follow the view's position in history plus grid, at
least one row high. `term_scroll_view` moves the view by a count of
lines and clamps it to the history; a resize, new output
(`desktop_term_write`) and a key for the shell (`desk_key_shell`) set
the view back to 0, and the end of a session (`desktop_term_clear`)
forgets the history, so the next user never sees it.

## Keys and the wheel

`keymap_feed` yields up to 8 bytes. `keymap_extended` knows PageUp
(E0 49) and PageDown (E0 51) and marks Home, End and both pages with
the xterm modifier code of the held Shift and Ctrl keys: `ESC [ 1 ; m
H`, `ESC [ 5 ; m ~` and so on, plain `ESC [ H` and `ESC [ 5 ~` without
a modifier. The arrows stay plain, since the shell uses them.

`desktop_key` collects an escape sequence in `desk_key_seq` instead of
passing its bytes on at once: ESC waits for the next byte, ESC and
anything but `[` go to the shell together, and a CSI sequence is held
until its final byte (0x40 to 0x7E) or eight bytes. `desk_scroll_key`
acts on `ESC[5;2~` (a page up), `ESC[6;2~` (a page down), `ESC[1;5H`
(the oldest line) and `ESC[1;5F` (the end); every other sequence goes
to the shell in order, so the arrows, Home, End and Delete work as
before and a plain PageUp is swallowed by the shell as it was.

The wheel is signed notches, positive towards the user:

- `ps2_init` (since M85c `arch_input_init`) sends the IntelliMouse probe after the defaults: the
  sample rates 200, 100 and 80, then the ID; 3 means four-byte packets.
  `ps2_mouse_wheel` tells `console_init`, which calls
  `mouse_set_wheel`, and `mouse_feed` reads the fourth byte as the
  signed wheel travel.
- `hid_parse_pointer` records the wheel usage (0x38) of a relative
  pointer's report in `HidLayout.wheel_off`, `wheel_size` and
  `wheel_min`, and `hid_pointer_report` reads it with the sign turned,
  since HID counts notches away from the user; `hid_mouse_report` takes
  the fourth byte of a boot report the same way. `InputPointer` carries
  the wheel to `console_mice`.
- `console_mice` sends a notch through `console_wheel_out` after the
  travel gathered so far; `desktop_wheel` moves the view by three lines
  per notch.
- The desktop protocol gets `WHEEL` (0x15) with one signed byte. The
  browser sends it from the `wheel` event (one notch per 100 pixels, or
  per three lines or one page in the other delta modes, at most eight)
  and the keys with their modifiers; the native viewer sends
  `WM_MOUSEWHEEL` as notches of 120 and the navigation keys with
  `GetKeyState` for Shift and Ctrl.

## Tests

- `kernel/tests/clock_test.tmxl`: the calendar against `civil_days` at
  the epoch, leap days and the century, the formats, the uptime words,
  the offsets the parser takes and refuses, the local time from a
  stand-in clock, and `/etc/timezone` on a RAM disk.
- `kernel/tests/shell_test.tmxl`: the prompt at the root, below the
  home and after a logout, `uptime -h`, `date` and `timezone` with a
  stand-in clock, the refusal for a user.
- `kernel/tests/desktop_test.tmxl`: the uptime words and the clock in
  the bar, and the scrollback: thirty lines, the keys, the wheel, the
  marker, the return on output and keys, and the forgotten history.
- `kernel/tests/keymap_test.tmxl`: the pages and the modifiers, the
  four-byte mouse packets; `kernel/tests/hid_test.tmxl`: the wheel in
  three descriptors and in reports; `kernel/net/tests/remote_test.tmxl`:
  the `WHEEL` message.
- `scripts/ssh-test.ps1` runs `uptime -h`, `date` and `timezone`;
  `scripts/console-test.ps1` expects `ps2: keyboard ok, mouse ok,
  wheel` from QEMU's mouse.

## Open points

- The desktop's history is not shared with an SSH session, which
  scrolls in its client's emulator.
- Daylight-saving rules are not stored; the offset is set by hand.
