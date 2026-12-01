# M44 – A viewer, a calculator and a clock

ADR 0059 decides the shape; this page holds the details. Version 0.21.0.

## The pieces

| File | What |
| --- | --- |
| `programs/view/image.tmxl` | `VwImage`, `vi_sniff`, `vi_parse` (BMP and PNM), `vi_pixel`, `vi_error_text` |
| `programs/view/main.tmxl` | the window of 800×480: the path field, the text view, the picture with zoom and position |
| `programs/calc/num.tmxl` | `CalcNum` (sign and millionths), `cn_add`, `cn_mul`, `cn_div`, `cn_format`, `cn_parse` |
| `programs/calc/calc.tmxl` | `Calc`, the keys `calc_key`, the display texts, the button layout and `calc_button_at` |
| `programs/calc/main.tmxl` | the window of 336×346: the display and twenty buttons |
| `programs/clock/civil.tmxl` | `cv_date` (days to the civil date and weekday), the names, `cv_time`, `cv_watch`, `cv_offset` |
| `programs/clock/main.tmxl` | the window of 464×304: the time at scale 6, the date, the zone, the stopwatch with three buttons and the laps |
| `lib/ui/ui.tmxl` | `ui_glyph_big` and `ui_text_big`: glyphs with every font pixel a square |
| `lib/ui/widgets.tmxl` | `ui_text_draw` shows UTF-8; only control bytes become dots |
| `programs/files/main.tmxl` | `fm_start_on_cursor`: F3, Enter and a double click start the viewer, F4 the editor |
| `kernel/proc.tmxl` | `proc_name_of`, used by `spawn`, `spawn_with` and the shell's `start` |
| `kernel/main.tmxl`, `kernel/desktop.tmxl` | the seven files embedded, six icons |
| `kernel/tests/apps_test.tmxl` | the host test |
| `scripts/apps-test.ps1` | the QMP test on `tamxos-next` |

## The viewer

`view_read` stats the path, refuses a directory and reads up to
`VIEW_MAX` (2.5 MiB) in pieces of `VIEW_PIECE` (256 KiB) into
`view_buf`. `vi_sniff` looks at the first two bytes:

| Bytes | Kind | Taken |
| --- | --- | --- |
| `BM` | BMP | header of 40 bytes or more; 1, 4 and 8 bits with a palette of up to 2^bpp entries; 24 bits; 32 bits plain or with bit fields of eight set bits per channel; a negative height for rows from the top |
| `P5`, `P6` | PGM, PPM | binary, a largest sample up to 255, comments with `#` |
| `P2`, `P3` | PGM, PPM | text; the samples are packed into one byte each in place, behind the reading |

A row of a BMP is padded to four bytes. `vi_pixel` gives `0xRRGGBB` for a
point counted from the top left; a palette index beyond the palette is
black, a PNM sample is scaled to 255.

On screen the picture has `view_num / view_den` of its size. Fit takes
the larger of `800 / width` and `456 / height` that shows all of it, or
1 for a picture that fits; the steps are 1/16, 1/8, 1/4, 1/2, 1, 2, 4
and 8. A step keeps the picture's point in the middle of the window.
`view_draw_image` works out the source column of every screen column
once per drawing, and the source row per row; outside the picture the
window is `UI_PANEL_DIM`. A plain move of the pointer does not redraw.

The status line names the file, its size and kind and the zoom, or the
lines and bytes of a text, or a message: `not shown as a picture: …`
with `vi_error_text`, `too large for the viewer, which reads 2.5 MiB`,
`the first 2.5 MiB are shown`.

| Key | Picture | Text |
| --- | --- | --- |
| `+`, `=`, `-` | zoom step | |
| `f`, `1` | fit, actual size | |
| arrows, PageUp, PageDown, Home | move by 48 px, by a window, to the top left | scroll |
| drag with the left button, wheel | move | wheel scrolls |
| `h` | | text or hex |
| `o`, Ctrl+O | the path field, starting in the file's directory | the same |
| F10, Esc, `q` | quit | quit |

Started without arguments the viewer opens with the path field in the
working directory; Enter opens, Esc quits. A relative path starts at the
working directory.

## The calculator

`CalcNum` holds `neg` and `mag`, the value times 10^6, with `mag <
10^18`. `cn_mul` splits both into `h = mag / 10^6` and `l = mag % 10^6`:

```
a × b / 10^6 = ah·bh·10^6 + ah·bl + al·bh + al·bl / 10^6
```

with `ah·bh < 10^12` checked first, so that no term leaves 64 bits;
`cn_div` takes the whole part, then six digits of long division and a
seventh for rounding. Both round half up.

`Calc` keeps the entry being typed (up to 20 bytes, at most twelve
digits before the point and six after), the value shown, the left side
`acc` and the pending operation. An operation key applies the pending
one when an operand was given since, and only replaces it otherwise;
`=` without a new operand repeats the left side (`5 + =` is 10). `%`
divides by 100, and after `+` or `-` takes that share of the left side
(`200 + 10 % =` is 220). The keys of the state machine are bytes:
digits, `.`, `+ - * /`, `=`, `%`, and `s` (sign), `b` (back), `c` (clear),
`e` (clear entry).

| Key | Does |
| --- | --- |
| `0`–`9`, `.` or `,` | the entry |
| `+`, `-`, `*` or `x`, `/` | an operation |
| `=` or Enter | the result |
| `%` | percent |
| Backspace | the last character of the entry |
| Delete | clears the entry (CE) |
| Esc | clears everything (C) |
| F9 or `n` | changes the sign |
| Ctrl+C, Ctrl+V | copies the display, pastes a number |
| F10, `q` | quits |

## The clock

`cv_date` is H. Hinnant's `civil_from_days` on unsigned numbers from
1970; the weekday is `(days + 4) % 7` with 0 for Sunday. The main loop
takes the events without waiting, redraws the time when the local second
changed and the stopwatch when its tenth changed, reads `/etc/timezone`
again every 10 s and sleeps 50 ms. The offset `cv_offset_minutes(local,
utc)` is rounded to whole minutes, since the two readings may straddle a
second.

The stopwatch keeps `clock_banked_ms` and, while running,
`clock_started_ms` from `sys_uptime_ms`; a lap stores the reading (up to
99, the last six shown with the time since the lap before). Space or
Enter starts and stops, `l` takes a lap, `r` resets; the three buttons
do the same with the mouse.

## The logs

| Program | Lines |
| --- | --- |
| calc | `calc: ready`, `calc: = <display>` after each result, `calc: error` |
| clock | `clock: <yyyy-mm-dd hh:mm:ss> <zone> UTC±hh:mm` at the start, `clock: started`, `clock: lap <reading>`, `clock: stopped <reading>`, `clock: reset` |
| view | `view: image <name> <w>x<h> <kind> fit <n>%`, `view: text <name> <n> lines`, `view: zoom <n>%`, `view: zoom fit`, `view: not a picture <name>` |

## Tests

- `kernel/tests/apps_test.tmxl`: the numbers (format, parse, sums,
  products, quotients, rounding, the limits), the keys of the calculator
  in sequences, its buttons under the mouse, the calendar at the epoch,
  a leap day, the end of 2000 and 25 October 2026, the texts, a 24-bit
  BMP from the bottom and the top, palettes of 8 and 1 bits, 32 bits
  with bit fields, the refusals, PPM and PGM in binary and text form.
- `kernel/tests/ui_test.tmxl` 16: big glyphs and UTF-8 text at a scale.
- `scripts/apps-test.ps1` (`tamxos-next` only, not beside
  `console-test`, `desktop-test`, `files-test` or `edit-test`): a
  throwaway user at the console types six calculations and checks the
  log; the clock's date against the shell's `date` and its zone against
  `/etc/timezone`, a stopwatch with a lap; the viewer on a BMP sent with
  `scp`, `+`, a PPM and a text through `o`; the file manager filtered to
  the BMP with F3; every program ends with 0.
