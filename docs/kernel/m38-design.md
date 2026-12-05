# M38 – Loose ends and time zones

ADR 0053 decides the shape; this page holds the details. Version 0.15.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/clock.tmxl` | the zone table, `clock_dst_at`, `clock_offset_at`, `clock_local_at`, names in `/etc/timezone` |
| `kernel/smp.tmxl` | `smp_restart`, the kept stack, `crash` and `core_fault_now` (since M85c `arch_fault_now` in `kernel/arch/x86/cores.tmxl`) |
| `kernel/proc.tmxl` | the restart in `proc_cores`, `start -t` into the run buffer (`proc_lent`) |
| `kernel/tamxl/run.tmxl` | `run_too_large`, `run_lent`, `run_buffer_base` |
| `kernel/shell.tmxl` | `cores`, `timezone -l` and zones, `date` with the abbreviation, `top` with `off` and restarts |
| `kernel/tests/clock_test.tmxl` | sections 15 to 18: zones, the EU and US switches, `/etc/timezone` with a name |
| `scripts/smp-test.ps1` | `fuzz_web_test` from the run buffer, a forced fault and the restart |
| `scripts/tls-test.ps1` | Edge through the DevTools protocol |

## Time zones

A zone is an index into `clock_zone_name`, `clock_zone_std` (minutes
east of UTC), `clock_zone_rule` and `clock_zone_abbr`; `clock_zone` is
the index plus one, 0 for a fixed offset in `clock_tz_abs` and
`clock_tz_west`, which keep their meaning for fixed offsets and hold the
standard offset of a zone. `clock_offset_at(t)` gives the offset in
minutes at the instant `t`: the fixed one, or the zone's with an hour
more while `clock_dst_at` holds. The rules use the day numbers of
`civil_days` and the weekday `(d + 4) % 7` (day 0, 1970-01-01, was a
Thursday):

- EU: from `sunday_before(March 31)` to `sunday_before(October 31)`,
  each at 01:00 UTC;
- US: from `sunday_before(March 14)` at 02:00 standard time to
  `sunday_before(November 7)` at 02:00 daylight time, both turned into
  UTC with the zone's offset.

`clock_local`, the status bar and `sys_time(TIME_LOCAL)` go through
`clock_local_at`, so every reader of the local time follows the switch.
`/etc/timezone` takes up to 39 bytes; `clock_tz_read` tries an offset
first, then a zone's name.

## A core comes back

`core_trap` marks a core `CORE_DEAD` after a fault in its own code and
raises `done`. `proc_cores` first takes back a process the core held,
then logs the fault and calls `smp_restart`: below `SMP_RESTARTS` (2)
restarts it empties the mailbox and runs `smp_start_one` again, which
reuses `Core.stack`; the block in the trampoline's page still holds
`cr3`, the GDT and the entry. `smp_start_one` and `smp_wait` are `in
thread` now, so the main loop may call them; a restart holds the loop
for a few ticks. `cores fault <n>` sets `Core.crash`; the core's idle
loop calls `core_fault_now`, which reads address 0.

## The run buffer for a large test

`run_load_into` sets `run_too_large` when the program does not fit.
`proc_start_as` with `PROC_SPAWN_TEST` then compiles once more into
`run_buffer_base()` with `run_buffer_cap()` while no other process holds
it, sets `proc_lent` and `run_lent`, and gives the process that range as
its region; `proc_end` gives it back. `run_load` refuses while
`run_lent` is set.

## Open points

- Zones of the southern hemisphere with daylight saving time, and rules
  that changed in the past, are not known; TamXOs has no time zone
  database.
- One large test at a time.

## Notes from later rounds

- The zone table holds 33 zones (`CLOCK_ZONES`, `clock_zone_*`);
  `timezone -l` lists them.
- Edge 156 no longer prints `--dump-dom`, so `tls-test` starts headless
  Edge with `--remote-debugging-port` and reads the page through the
  DevTools protocol's `Runtime.evaluate`.
- Since M48 the cores start at once through `smp_start_cores` (with
  `smp_wait`, both `in thread`).
- M49 made every window as large as the RAM, so `start -t` no longer
  lends the run buffer; the section above describes M38 only.
