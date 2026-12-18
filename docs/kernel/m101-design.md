# M101 – A calmer desktop (1.23.0)

No shell after the first login, shell windows in the middle, shortcuts
that start without a shell, a pointer that stays on the screen over a
program's window, and sound that survives a stalled main loop
(ADR 0152).

## Files

| File | Holds |
| --- | --- |
| `kernel/console.tmxl` | `CONSOLE_QUIET_TICKS`, `console_quiet_until`, the drop in `console_key` |
| `kernel/desktop.tmxl` | `desk_shell_center` and the middle in `desk_place_shell`, `desk_report_opened`, `desk_ptr_band`, `desk_paint_clip` and the bands in `desk_paint_rect` and `desktop_program_flush` |
| `kernel/deskcore.tmxl` | `desk_shortcut_start`, `desk_start_proc`, the order in `desk_shortcut_run` |
| `kernel/snd/hda.tmxl` | `floor`, `underruns` and `late` in `HdaCtrl`, the growth in `hda_poll` |
| `kernel/shellsnd.tmxl` | `silence ahead` and `underruns` in the timing line |
| `console_test` 19, 44, `desktop_test` 68, 69, `deskcore_test` 11, `hda_test` 5, 6 | the tests |

## Keys after a local login

`console_submit` sets `console_quiet_until` to the console's clock plus
`CONSOLE_QUIET_TICKS` (50, half a second at 100 Hz) once the user is in.
`console_key` drops every byte until then. A session that the console
starts without a password, as on a stick, has no quiet time.

## Shell windows

```
desk_place_shell
  grid: (screen width - 48) / 8 columns, (height - 80) / row rows, at most 80×24
  x0 = (screen width - window width) / 2
  y0 = bar + (screen height - bar - window height) / 2
  each shell window already open moves it one cascade step (24 px) right and down
  past the screen's edge: back to x0, y0
```

Host tests set `desk_shell_center` to false and keep the corner (16, 32).
`desk_open_shell` logs `desktop: window opened at X,Y size CxR`;
`console-test`, `desktop-test` and `usb-test` take the test's window as
the last one moved, else the first one opened, and drag it to (16, 32)
before their own moves.

## Shortcuts

```
desk_shortcut_run(k, uid)
  the command of shortcut k
  desk_shortcut_start: "start " <path> [<args>]?
    path_resolve(home, path); vfs_boot refuses; a directory gets /main.tmxl
    proc_name_of names it; desk_start_proc(path, name, uid, admin, home, args)
    PROC_START_OK ──► done, no window
  otherwise ──► desktop_open_shell_for(uid) and the command into its shell
```

## The pointer

`desk_ptr_band(c, k, out)` cuts the rectangle `c` at `ptr_y` and
`ptr_y + PTR_H`: band 0 above, band 1 the pointer's rows, band 2 below.
`desk_paint_rect` and the top window's branch of `desktop_program_flush`
draw the three bands in order, with `desktop_pointer_hide` and
`desktop_pointer_show` around band 1 only. With the pointer on the bar
(`ptr_y < DESKTOP_STATUS_H`), `desk_paint_rect` lifts it for the whole
rectangle as before. For TamX Puck's 1024×640 picture the pointer is
gone for 12 rows instead of 640.

Since 1.24.1 a window on top that only moves (`desk_apply` with its size
unchanged) is drawn at its new place alone (`desk_paint_top`), and only
the parts of its old place that it left (`rect_minus`, at most four) are
repainted in depth order. Before, the union of both places was painted
from the background up, so a shell window below flashed through TamX
Puck's window at every step of a move. `desktop_test` 70 and 71 cover
it; `desk_paint_px` counts what `desk_paint_clip` painted.

## The sound's floor

```
hda_poll
  played > fill (an underrun):
    floor = min(HDA_AHEAD, floor + (played - fill) + HDA_CHUNK)
    fill = played; underruns += 1; late = true
  filling: while late and fill - played < floor, silence first
```

| Stream | Floor |
| --- | --- |
| start | `HDA_FLOOR`, 4096 bytes, 21 ms |
| after an underrun | grown by the shortfall and 4096 bytes |
| at most | `HDA_AHEAD`, 57344 bytes, 300 ms |

`snd` prints `timing: lowest lead <ms> ms, longest poll gap <ms> ms,
silence ahead <ms> ms, underruns <n>`.

Since 1.24.1 every start resets the stream descriptor, so the link
position begins at 0 again; a stop had left it where it stood, and the
next start counted that as an underrun and grew the floor to its
largest. The fill also ends `late` before it stops at `HDA_AHEAD`, so a
floor that grew that far does not keep the sound out for good.
`hda_test` 17 and 18 cover both.

## Tests

- `console_test` 19: an Enter right after the login does not reach the
  desktop; after `CONSOLE_QUIET_TICKS` keys do. 44 waits the quiet time
  before its keys.
- `desktop_test` 68: with the corner off a shell window opens in the
  middle, cascaded as far as it fits, and logs its place. 69: the
  bands around the pointer, above, inside and below the rectangle.
- `deskcore_test` 11: `start /games/fly fast 2` reaches the stand-in for
  `proc_start` as `games/fly`, `fly` and `fast 2` without a window; a
  failing start and `start -t` open a shell window.
- `hda_test` 5: an underrun grows the floor and puts its silence ahead
  of the next sound. 6: a new stream starts at the little floor, and
  the wrap of the buffer passes without an underrun.
- On the Lenovo: no shell after the first login, TamX Puck from its
  icon without a shell, the pointer steady over its window, and `snd`'s
  timing while its window is moved.
