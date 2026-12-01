# ADR 0059 – A viewer, a calculator and a clock

Status: accepted (M44)

## Context

Roadmap 3 asks for three more programs on the toolkit of M35: a viewer
for text files and pictures that the file manager opens, a calculator
with the keys and the mouse, and a clock with the date, the zone of
`/etc/timezone` and a stopwatch. Each one should be embedded like the
file manager and reachable from the desktop. The language has no
floats, generated code never uses them, and a program has 6 MiB for its
code, its statics and its stack.

## Decision

- **Three programs, one directory each**: `programs/view/` (`main.tmxl`,
  `image.tmxl`), `programs/calc/` (`main.tmxl`, `calc.tmxl`, `num.tmxl`)
  and `programs/clock/` (`main.tmxl`, `civil.tmxl`). The parts without a
  window are host-tested by `kernel/tests/apps_test.tmxl`; the window
  procedures stay in `main.tmxl`. The kernel embeds all seven files like
  those of the file manager, and the desktop gets three icons more:
  `View`, `Calc` and `Clock`.
- **The viewer reads the file whole, up to 2.5 MiB**, in pieces of
  256 KiB, and decides by the first bytes: `BM` is a BMP (1, 4, 8, 24 or
  32 bits, no compression, rows from the bottom or the top, bit fields of
  eight bits per channel), `P2`, `P3`, `P5` and `P6` are PGM and PPM up
  to a largest sample of 255. Pixels are read from the file's bytes when
  they are drawn; a text PNM is first packed into bytes in place. The
  picture is fitted to the window (never enlarged), `+` and `-` step
  through 1/16 to 8, and arrows or a drag move it. Anything else is
  text, as UTF-8, or hex with `h`; a picture that does not parse is
  shown as hex with the reason.
- **The file manager starts the viewer.** F3, Enter and a double click
  on a file start `/programs/view/main.tmxl` with the path, like F4
  starts the editor; its own text view of 64 KiB is gone.
- **The calculator counts in millionths.** A number is a sign and a
  magnitude below 10^18: twelve digits before the point and six after.
  Products are formed from the parts before and after the point so that
  nothing leaves 64 bits, quotients by long division, both rounded half
  up at the sixth place; an overflow or a division by zero is an error
  that the next key clears. It works left to right like a pocket
  calculator: `2 + 3 × 4 =` gives 20.
- **The clock asks the kernel for the time** (`sys_time` UTC and local)
  and works out the date itself; the offset is the difference of the
  two, the zone's name comes from `/etc/timezone`, read again every ten
  seconds. The stopwatch counts the uptime in milliseconds and keeps up
  to 99 laps. The program sleeps 50 ms between looks at the time.
- **Each program writes what it shows to its log** (`calc: = 42`,
  `clock: lap …`, `view: image …`), which `scripts/apps-test.ps1` reads
  over SSH after driving the programs through QMP.
- **Programs started by `spawn` and `spawn_with` take the names `start`
  gives them** (`proc_name_of`): a `main.tmxl` is named after its
  directory, so `ps` shows `view` instead of `main.tmxl`.

## Consequences

- A larger picture than 2.5 MiB, a compressed BMP and 16-bit PNM
  samples are refused with a message; PNG and JPEG are not read.
- The calculator has no precedence and no memory keys; twelve digits
  before the point are its limit.
- The clock shows the zone's name only; the abbreviation such as CET is
  the shell's `date`.
- The test is one script for the three programs instead of one per
  program: they share the login and the throwaway user.
