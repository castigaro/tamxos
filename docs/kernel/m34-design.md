# M34 – Programs as processes

Design of the process layer of roadmap 2 (ADR 0049): regions, the
scheduler, the services behind `sys.call`, program windows, the shell
commands and the library.

## The pieces

| File | Holds |
| --- | --- |
| `kernel/proc.tmxl` | the process table, the regions, the context switch, the scheduler, the services, the event rings, the logs and the clipboard |
| `kernel/tamxl/run.tmxl` | `run_load_into`: compiles a program into any buffer and fills its slots; `run` and `test` keep their buffer |
| `kernel/desktop.tmxl` | `DESK_KIND_PROGRAM`: windows that blit a process's pixels and turn input into events |
| `kernel/shell.tmxl` | `start`, `ps`, `kill`, `top`, `log`, the paste of the clipboard |
| `kernel/main.tmxl` | splits the run area, chains the hooks, embeds the library, steps the scheduler in the loop |
| `lib/sys.tmxl` | the typed wrappers of the services and their records |
| `programs/` | sample programs: `hello.tmxl`, `pixels.tmxl` |

## Regions

`proc_init(base, cap, region)` takes the whole run area and keeps the
upper `PROC_MAX` = 8 regions of `region` bytes (6 MiB in the kernel, 256
KiB with stacks of 64 KiB in the host test, which sets `proc_stack_size`) for processes; the rest below them goes to
`run_set_buffer` for `run` and `test`. A region holds, from its bottom:
the blob and the bss of the program, a guard of 4 KiB of zeros, free
space for the program's own buffers (the pixel buffer is a static of
the program and therefore part of the bss), and the stack of 1 MiB at
the top. `sys_low` and `sys_high` are the region's bounds, so the
sandbox checks of the restricted mode keep every data access inside.

`run_load_into(root, len, restricted, base, cap, write, call, trap)`
compiles the program into `[base, base + cap)` and fills the slots:
`sys_services` with `write`, `sys_call` with `call`, `sys_trap` with
`trap`, `sys_low` and `sys_high` with the bounds. `run_load` calls it
with the run buffer and the run module's own targets; `proc_start`
with the region and `proc_write`, `proc_service`, `proc_trap`.

## Processes

`Process`: `used`, `state` (`PROC_READY`, `PROC_RUN`, `PROC_SLEEP`,
`PROC_WAIT`, `PROC_DONE`), `pid` (counts up from 1 and never repeats
while the kernel runs), `uid`, `admin`, the region's `base` and `cap`,
`blob`, `bss`, the name (the file's stem, at most 24 bytes), the
working directory it was started in, the saved context `ctx`
(`ProcCtx` (since M85c in `kernel/arch/x86/ctx.tmxl`): every general register, `rip`, `rflags`, `rsp`, `cs`, `ss`,
and `fresh` for a context that has never run), the slice accounting
(`ticks` all in all, `window_ticks` and `cpu_pct` for the last
second), the sleep deadline, the exit code and the outcome
(`PROC_END_EXIT`, `PROC_END_FAULT`, `PROC_END_BOUNDS`,
`PROC_END_KILLED`), the event ring (32 entries of four words), the
window index or `DESK_NONE`, the log ring of 4 KiB, the last file
error and the arguments of `start`.

Eight entries; `proc_start` takes a free one, else the oldest `DONE`
one, else answers `too many processes`.

## Switching

All ways back into the kernel end at `proc_ctx.recover_rip` on
`proc_ctx.kernel_rsp`, with `proc_why` saying why:

- `proc_enter(c)` (since M85c `arch_enter` in `kernel/arch/x86/switch.tmxl`) saves the callee-saved registers and the kernel stack
  like `run_call` (since M85c `arch_run_call` in `kernel/arch/x86/switch.tmxl`), loads `rsp`, `rip`, `rflags`, `cs` and `ss` of the
  context into an `iretq` frame on the kernel stack, restores the
  general registers from the context and executes `iretq`. A fresh
  context has `rip` at the program's entry, `rsp` at the stack top
  with the address of `proc_returned` as the return address, and
  `rflags` = 0x202.
- `proc_returned` (asm) keeps `rax` as the exit code, sets `proc_why`
  to `PROC_WHY_RETURNED` and jumps back.
- `proc_trap` (asm) keeps `rax` as the refused address, sets
  `PROC_WHY_BOUNDS` and jumps back.
- `proc_recover(f)` in the exception hook: with a process current and
  `f.rip` inside its region it records vector, error, `rip` and `cr2`,
  sets `PROC_WHY_FAULT` and rewrites the frame onto the kernel stack
  (`run_unwind` does the same for `run`); otherwise it hands the frame
  to `run_recover`.
- `proc_watchdog(f)` in the timer hook: counts the tick for the current
  process and, once `arch_ticks() >= proc_slice_end` and `f.rip` lies in
  the region, copies the frame into the context (`fresh` false), sets
  `PROC_WHY_PREEMPTED` and rewrites the frame; without a current process
  it calls `run_watchdog`.
- `proc_yield_now()` (since M85c `arch_yield`) (asm) is called by a blocking service on the
  process's stack: it stores `rbx`, `rbp`, `r12` to `r15`, the stack
  pointer and the address of its own `.resume` label into the context
  with `rflags` 0x202 and the kernel's selectors, sets
  `PROC_WHY_BLOCKED` and jumps back. Resumed through `proc_enter`, it
  executes `ret` and the service goes on.

`proc_poll()` runs from the main loop once per round: it wakes sleepers
whose deadline passed, rolls the CPU window every 100 ticks, picks the
next `READY` process after the last one that ran (round robin), sets
`proc_current`, `proc_slice_end = arch_ticks() + PROC_SLICE` (2 ticks),
enters it and afterwards acts on `proc_why`: `RETURNED` ends it with
the exit code, `FAULT` and `BOUNDS` write a line into the log and end
it, `PREEMPTED` and `BLOCKED` keep it (`READY`, or `SLEEP`/`WAIT` as the
service said). `proc_ready()` tells the loop whether to skip `hlt`.

Ending a process (`proc_end`) closes its window through the desktop
hook, keeps the entry as `DONE` with its log, and lets `ps` show the
outcome.

## Services

`proc_service(n, p, b, c) -> u64` is the target of the `sys_call` slot
and runs on the process's stack. `proc_in_region(p, len)` checks every
pointer; a bad one fails the call with `SYS_FAIL` (all ones) and the
error `SYS_E_ARG`, never the process. The numbers are the constants
`SYS_*` in `lib/sys.tmxl` and `PROC_SYS_*` in the kernel:

| n | Call | Arguments | Result |
| --- | --- | --- | --- |
| 1 | `exit` | `b` exit code | does not return |
| 2 | `yield` | | 0 |
| 3 | `sleep` | `b` milliseconds | 0 |
| 4 | `time` | `b` 0 uptime in ms, 1 UTC seconds, 2 local seconds | the time |
| 5 | `window` | `p` `@WinReq` | 1, or 0 without a session or buffer |
| 6 | `flush` | `b` x<<32 \| y, `c` w<<32 \| h | 0 |
| 7 | `event` | `p` `@Event`, `b` 1 waits | 1 with an event, 0 without |
| 8 | `read` | `p` `@FileReq` | bytes read or `SYS_FAIL` |
| 9 | `write` | `p` `@FileReq` | 0 or `SYS_FAIL` |
| 10 | `stat` | `p` `@StatReq` | 0 or `SYS_FAIL` |
| 11 | `list` | `p` `@ListReq` | 1 with an entry, 0 at the end, `SYS_FAIL` |
| 12 | `mkdir` | `p` path, `b` length | 0 or `SYS_FAIL` |
| 13 | `remove` | `p` path, `b` length | 0 or `SYS_FAIL` |
| 14 | `rename` | `p` `@RenameReq` | 0 or `SYS_FAIL` |
| 15 | `errno` | | the last file error of this process |
| 16 | `clip_put` | `p` bytes, `b` length | bytes kept |
| 17 | `clip_get` | `p` buffer, `b` capacity | bytes copied |
| 18 | `spawn` | `p` path, `b` length | the new id or 0 |
| 19 | `kill` | `b` id | 0 or `SYS_FAIL` |
| 20 | `args` | `p` buffer, `b` capacity | the arguments of `start` as bytes |

File paths are resolved against the process's working directory with
`path_resolve` and go to TamFS through `fs_*` after `users_enter(uid,
admin)`; `users_leave` follows every call. `WinReq` carries the pixel
pointer, width, height, title and its length; the pixels must lie in
the region and the window must fit the screen below the status bar.
`Event` has `kind`, `a`, `b`, `c`: `EV_KEY` (the byte), `EV_MOVE`,
`EV_DOWN`, `EV_UP` (x, y in the window's body, the buttons), `EV_WHEEL`
(the notches), `EV_CLOSE` and `EV_FOCUS` (1 or 0). A full ring drops
the oldest event.

## Windows

A `Window` of `DESK_KIND_PROGRAM` holds `pid`, `pixels`, `pw` and `ph`;
its outer size is the pixels plus the border and the title bar.
`desk_draw_frame` blits the rows inside the clip through `fb_pixel`
after the border and the title with its two buttons; `desk_hit` knows
minimize and close and the title bar, the body is the program's.
`desktop_program_open(pid, pixels, w, h, title, len)`,
`desktop_program_flush(i, x, y, w, h)` (the top window blits straight
away, one below is repainted through `desk_paint_rect`) and
`desktop_program_close(i)` are the entries the process layer calls
through hooks `proc_win_open`, `proc_win_flush`, `proc_win_close`;
`proc_event(pid, kind, a, b, c)` is the way back. A press in the body
sends `EV_DOWN`, motion with a button held or not `EV_MOVE`, the
release `EV_UP`; keys of the window on top are `EV_KEY` bytes
(sequences are released byte by byte); the close button sends
`EV_CLOSE` and notes the tick, and `desktop_tick` kills the process
when it still lives a second later. Alt+F4 does the same. A program
window is placed like a shell window and dragged by its title bar.

## The shell

- `start <path> [<args>]`: the path names a `.tmxl` file or a
  directory with `main.tmxl`; the rest of the line is the argument
  string `args` returns. The shell compiles in the restricted mode with
  the checker's line `checked: …` and reports `started 3 hello`.
- `ps`: `  ID USER     STATE    CPU   MEM NAME` with the state
  `running`, `ready`, `sleep`, `wait`, `done <code>`, `fault`,
  `bounds` or `killed`, the CPU share of the last second in percent
  and the memory as blob plus bss plus stack in KiB.
- `kill <id>`: own processes, admins any; `killed 3`.
- `log <id>`: the log, `fault: #PF at 0x… (address 0x…)` after a fault.
- `top`: clears the screen and shows `load`, the memory from `pmm` and
  the heap, and the `ps` table, again every second until `q`, Esc or
  Ctrl+C; the shell's input mode `SHELL_INPUT_TOP` takes the keys and
  `shell_pump` redraws, called from SSH's step and, for shell windows,
  from `desktop_tick`. A one-shot shell (`ssh host top`) prints one
  snapshot.
- Shift+Insert in a shell window feeds the clipboard to the shell as
  typed bytes.

## The library

`lib/sys.tmxl` declares the records `WinReq`, `Event`, `FileReq`,
`StatReq`, `ListReq` and `RenameReq`, the constants `SYS_*`, `EV_*` and
`SYS_FAIL`, and one procedure per service, all `in any`:
`sys_exit(code)`, `sys_yield()`, `sys_sleep(ms)`, `sys_uptime_ms()`,
`sys_window(req)`, `sys_flush(x, y, w, h)`, `sys_event(e, wait)`,
`sys_read(req)`, … The kernel embeds the file and `shell_src_read`
serves it under `lib/sys.tmxl` when the disk has no such file, so
`use "/lib/sys.tmxl"` always resolves.

## Tests

`kernel/tests/proc_test.tmxl` holds a pool of two regions of 2 MiB and
a RAM volume, compiles programs through a read hook as `run_test` does,
and checks: a program that writes and exits, two programs that yield to
each other with their logs interleaved, a sleep that wakes at its tick,
`kill` of a looping program while the other goes on, a simulated fault
frame and a simulated preemption frame (the context equals the frame,
the frame points at the kernel), the window hooks and the events, the
file calls with the user's rights, the clipboard, the shell's `start`,
`ps`, `kill`, `log` and `top` once. `scripts/proc-test.ps1` uploads
programs, starts a loop without yields, sees `version` answer and `ps`
and `top` show it, kills it, reads its log, starts a faulting program
and reads the fault from its log.

## Open points

- A TSS with an interrupt stack for `#DF` would catch a stack overflow
  of a program.
- Several windows per process, a resize event with a buffer the
  program hands over again.
- `/boot` and `/mnt` in the file services, for the file manager.

## Notes from later rounds

- Rule: the asm procedures use the field offsets of `ProcCtx`, so the
  record's order stays.
- `proc_leave(why)` (since M85c `arch_leave`) (asm) is the way back for a service that does not
  return to the program, beside `proc_returned`, `proc_trap` and
  `proc_yield_now`.
- A new service changes `PROC_SYS_*` in the kernel and `SYS_*` in
  `lib/sys.tmxl`, never the compilers.
- A close event left unanswered for `DESK_CLOSE_GRACE` ticks kills the
  process, and `desk_session_stop` kills every process with a window
  when the session ends. `top` is also pumped from `ssh_step`.
  Shift+Insert arrives as `ESC[2;2~`; the clipboard is `proc_clip_*`.
- The host test resumes through a real `iretq` with the host's
  selectors (`proc_selectors` (since M85c `ctx_selectors` in `kernel/arch/x86/ctx.tmxl`, read by `arch_ctx_init`)); `users_init` faults on the host, so
  tests do not call it.
- Since M49 the regions are windows, pointers are checked with
  `proc_range_ok` and every core has a TSS with interrupt stacks (see
  the M49 design).
