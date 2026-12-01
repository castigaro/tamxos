# ADR 0053 – Loose ends and time zones

Status: accepted (M38)

## Context

M37 left three loose ends: a core that faults in its own code stays
dead until the next boot; the fuzz tests of the web server (106 MB) and
SSH (9 MB) do not fit a process region of 6 MiB, so `start -t` could not
put them on a core; and the headless Edge step of `tls-test` failed on
the developer machine. On the night of the first M38 round the clocks
went back from summer time, and TamXOs, whose `/etc/timezone` holds a
fixed offset only, kept the old hour.

## Decision

- **A core comes back.** When the first core takes the answer of a
  core marked dead, it logs the fault and starts the core again with
  INIT and SIPI on its old stack, its mailbox empty. After the third
  fault a core stays off until the next boot. `cores` lists every core
  with its state, load and restarts; `cores fault <n>` (admins) makes a
  core read page 0 in its own idle loop, for the test, as `netloss`
  serves the network tests.
- **The run buffer is lent to one large test.** `start -t` loads a
  test into a process region first; when it does not fit, it compiles
  it again into the run buffer that `test` uses and marks the buffer
  lent until the process ends. `run` and `test` refuse the buffer
  meanwhile. One such test at a time is enough for the fuzz tests.
- **Edge through its DevTools protocol.** Edge 156 no longer writes
  `--dump-dom` to its output on Windows, whichever way it is started;
  screenshots still work. `tls-test` starts Edge with
  `--remote-debugging-port`, finds the page in `/json` and reads
  `document.documentElement.outerHTML` with `Runtime.evaluate` over a
  WebSocket of .NET; no tool is added.
- **Time zones by name with their rules.** `kernel/clock.tmxl` knows 33
  zones with their standard offset, a rule (none, the European Union's,
  the United States') and their abbreviations, and works out the offset
  for every instant: the EU switches on the last Sundays of March and
  October at 01:00 UTC, the US on the second Sunday of March at 02:00
  standard time and the first Sunday of November at 02:00 daylight
  time. `/etc/timezone` holds a zone's name or, as before, a fixed
  offset; `date` and `timezone` add the abbreviation, `timezone -l`
  lists the zones. The zones of the southern hemisphere with daylight
  saving time are left out; a fixed offset serves them.

## Consequences

- A fault in a core's own code costs a restart, not the core.
- All three fuzz tests run on a core; while the large one runs, `run`
  and `test` wait for it.
- `tls-test` passes again with the Edge of the developer machine.
- The clock follows the seasons in Europe and the United States
  without a hand; a new zone or rule is a change to the kernel, not to
  a file, since TamXOs has no time zone database.
