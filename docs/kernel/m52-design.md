# M52 – A scheduler on every core

ADR 0067 decides the shape; this page holds the details. Version 0.28.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/sched.tmxl` | `RunQueue`, `sched_setup`, `sched_lock`, `sched_push`, `sched_pop`, `sched_pop_first`, `sched_remove`, `sched_take`, `sched_waiting`, `sched_charge`, `sched_floor`; the statics `sched_q`, `sched_nq`, `sched_procs`, `sched_first_runs` and `sched_vmin` are `in core` |
| `kernel/proc.tmxl` | `Process.own`, `rq`, `run_us`, `window_us`, `vtime`, `weight`, `back_why`, `back_ret`, `back_trap`; `proc_place`, `proc_queue`, `proc_back`, `proc_roll_window`, `proc_note_latency`, `proc_sched_cores`; `proc_poll`, `proc_kill_index` and `proc_watchdog` reworked |
| `kernel/smp.tmxl` | `core_loop`, `core_run`, `core_arm`, `core_probe`, `core_trap`; `Core.busy_us`, `probe`; the mailbox's `go`, `done`, `slice`, `ticks` and `busy` are gone |
| `kernel/arch/x86/pit.tmxl` | `TIMER_STEPS`, `timer_tsc_ms` (since M85d read through `arch_cycles_per_ms`), `timer_us` (since M85d `arch_us`), `timer_since` (since M85d `arch_since`) (0 when the counter went back, as it may between virtual processors, at most a second), `timer_tsc_pit` |
| `kernel/irq.tmxl` | `irq_wake`, `irq_wake_key`, `irq_take_wait`, `irq_take_key` |
| `kernel/net/*.tmxl` | receive rings of 256 |
| `programs/par.tmxl` | `spin [threads]` |
| `scripts/sched-test.ps1` | the test |

## Who holds an entry

| `own` | Held by | Its state |
| --- | --- | --- |
| `SCHED_OWN_KERNEL` | the first core | anything but queued: running there, blocked, sleeping, done, between states |
| `SCHED_OWN_QUEUED` | queue `rq - 1` | `PROC_READY` |
| `SCHED_OWN_CORE` | processor `core` (0 the first) | `PROC_RUN` |
| `SCHED_OWN_BACK` | the way back | as it left the core |

Only the first core moves an entry out of `SCHED_OWN_KERNEL`, and only
under a queue's lock does an entry enter or leave a queue. `proc_poll`
queues every entry it holds that is ready. `proc_kill_index` sets
`kill_pending` first, then takes a queued entry out with
`sched_remove`. When that fails because a core took the entry
meanwhile, it raises `Core.stop` and wakes the core. A core checks
`kill_pending` before every slice and when it takes an entry.

## A core's loop

```
loop
    i = sched_take(me)            own queue, else the longest other
    none:  cli; sleep unless something waits now
    some:  copy ctx in; flush cr3
           repeat: arm the one-shot timer, 4 ms if others wait,
                   else 50 ms only to charge; enter; charge the
                   microseconds
           preempted and others wait: copy ctx out, push to own queue
           preempted alone: enter again
           anything else: copy ctx out, why, ret, trap and fault into
                   the entry, push to the back queue, IPI the first core
```

`core_trap` ends a slice on the timer, and on the wake IPI when another
entry waits or a kill is pending. A core whose queue does not exist yet
– between `smp_init` and `proc_sched_cores` – finds no work. The
selftest's probe goes through `Core.probe` instead of a queue.

## The first core's round

`proc_poll` rolls the second (`proc_roll_window`: the CPU shares from
`window_us`, the cores' loads from `busy_us`, the latency), takes back
what the cores sent (`proc_back` → `proc_after`), queues every ready
entry it holds (`proc_queue`: `sched_floor`, `proc_place`,
`sched_push`, a wake), raises `sched_vmin` to the least virtual time of
the entries that are ready or run, reaps, and then runs the best entry
of queue 0. Without its own entries, and only while
`sched_first_runs` is set, it takes one from the longest core queue. The
slice ends at the timer's second step after it began.

## Fair share

```
charge(i, us):  run_us += us, window_us += us
                program.vtime += us * 1024 / program.weight
key(i):         program.vtime
pick:           least key in the queue, the oldest among equals
floor(i):       program.vtime = max(program.vtime, sched_vmin - 4000)
new program:    vtime = sched_vmin, weight 1024; focus 2048
```

## Measured on tamxos-next

| | 1 core | 4 cores | 16 cores |
| --- | --- | --- | --- |
| `par spin 1` beside `par spin 16` | 49 % against 42 % | 99 % against 296 % | 100 % against 1401 % |
| TCP echo, median of 40, idle and under load | 2.32 and 2.99 ms | 2.62 and 2.99 ms | 1.89 and 1.53 ms |
| key presses, longest wait, idle and under load | 119 and 1984 µs | 284 and 1849 µs | 285 and 61 µs |
| 4 MiB scp round trip, retransmits idle and under load | 0 and 0 | 0 and 0 | 1 and 0 |

The sixteen cores are sixteen virtual processors on the server's four,
so their numbers show that the scheduler works there, not how fast.

## Tests

- `kernel/tests/proc_test.tmxl` 43 (`test_cores`, 433 to 440): placement
  on an idle core's queue, a core's take and push back, a service
  coming back and queued on the first core, which the core does not
  take, kills of a queued entry and of one a core runs, a fault coming
  back, the order by virtual time and the weight of the focus, and the
  floor. Section 11 checks that the first core's slice ends at the
  second step.
- `kernel/tests/e1000_test.tmxl`, `igb_test.tmxl` and `rtl_test.tmxl`
  check the rings of 256, their wrap-around and a full ring.
- `scripts/sched-test.ps1` on `tamxos-next`, in the instance's own size
  and with one and sixteen cores (`/data/machine`): the fair share of one
  thread against sixteen; the TCP echo, key presses through QMP and a
  4 MiB scp round trip idle and under full load.

## Notes from later rounds

- Rule: each queue and the back queue `sched_q[sched_nq]` is a lock by
  `atomic.cas` that no interrupt handler takes.
- The core's slices are `SCHED_CORE_SLICE` (4 ms) while something waits
  and `SCHED_CORE_ALONE` (50 ms) while nothing does; the long one is
  only there to charge the time, or `ps` undercounts a thread that
  never leaves its core. The focus weight 2048 comes with
  `PROC_EV_FOCUS`.
- The timer fires every 1 ms (`TIMER_STEPS` 10); `arch_ticks` still
  counts 10 ms. From eight cores on `sched_first_runs` is false.
- `cores` shows the queue lengths, `latency` and `keys` (reset on
  reading).
- Host tests that play a core set `lapic_write` and `lapic_read` to
  stubs and lay out queues with `sched_setup`.
- Call `scripts/sched-test.ps1` with `-Machines` from PowerShell, not
  through `pwsh -File`.
