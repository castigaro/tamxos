# ADR 0049 – Programs as processes

Status: accepted (M34)

## Context

`run` compiles a program into the run area and calls it inside the
kernel's main loop: the kernel waits until the program returns, faults
or hits the ten-second limit (ADR 0016). Nothing else happens while it
runs, a program cannot open a window, and two programs cannot run at
once. Roadmap 2 asks for programs as processes: started from the disk,
time-sliced, each in its own memory, reaching the kernel only through
`sys.*`, with windows the desktop shows, and with `ps`, `kill`, `top`
and `log` in the shell.

The kernel has one core and one loop (`kmain`) that polls every driver;
the main loop is the only place where a program may run, as with `run`.
Interrupt handlers run on whatever stack is current, there is no ring 3
and no TSS, and the compiler's sandbox mode bounds every data access of
a restricted program to `[sys_low, sys_high)` but not its stack.

## Decision

- **One generic entry into the kernel.** The intrinsic `sys.call(n, p,
  b, c) -> u64` calls through the fifth built-in slot `sys_call`; `p`
  is any pointer into memory. A new service is a number in
  `kernel/proc.tmxl` and a wrapper in `lib/sys.tmxl`, never a change
  to the compilers. `sys.write` stays and goes to the process's log.
- **Regions.** The run area of 192 MiB is split: the lower 144 MiB stay
  the buffer of `run` and `test`, the upper 48 MiB are eight regions of
  6 MiB, one per process. A region holds the program's code and data
  at its bottom, a stack of 1 MiB at its top, and the program's own
  buffers between them; `sys_low` and `sys_high` are the region's
  bounds. A stack overflow is not caught: it stays inside the area and
  can reach only the region below or the idle run buffer, never the
  kernel's memory.
- **Switching.** A process runs on its own stack; the kernel enters it
  from the main loop (`proc_enter`, one slice per loop round) and comes
  back the way `run` does, through `proc_ctx.kernel_rsp` and
  `proc_ctx.recover_rip`. Four ways lead back: the program's entry
  returned (`proc_returned`, the exit code in `rax`), a fault or a
  failed range check (`proc_recover`, `proc_trap`), a blocking service
  (`proc_yield_now` saves the callee-saved registers and a return
  address), and the timer: `proc_watchdog` on the tick after the slice
  of 2 ticks (20 ms) copies the whole interrupt frame into the
  process's context and points the frame at the kernel. `proc_resume`
  restores a context with `iretq`, so registers, flags, stack and
  instruction pointer change at once. A tick that finds the process
  inside a kernel service (its `rip` outside the region) does not
  preempt; services are short.
- **Services run on the process's stack in kernel code**, like
  `run_write` today: `proc_service(n, p, b, c)` checks every pointer
  and length against the region, enters the file system with the
  process's user and leaves it again, and never blocks the kernel. A
  service that has to wait (an event, a sleep, a yield) marks the
  process and calls `proc_yield_now`; it continues when the scheduler
  resumes the process.
- **Services of M34**: `exit`, `yield`, `sleep`, `time`, `window`,
  `flush`, `event`, file `read`, `write`, `stat`, `list`, `mkdir`,
  `remove`, `rename`, `errno`, `clip_put`, `clip_get`, `spawn`,
  `kill`, `args`. Files are TamFS paths resolved against the working
  directory the process was started in, with the user's rights; `/boot`
  and `/mnt` wait for the file manager's round.
- **Windows.** A process has at most one window; the pixel buffer is a
  static array in the program's own region, which the desktop blits
  (`DESK_KIND_PROGRAM`). The window has a title bar with minimize and
  close, moves like a shell window and is not resized: the program owns
  the buffer's size. Keys, mouse and the close button become events in
  the process's ring of 32; a process that ignores the close event is
  killed after a second. When the process ends, its window goes.
- **The shell**: `start <path>` compiles a file or a directory's
  `main.tmxl` in the restricted mode into a free region and reports the
  id; `ps`, `kill <id>`, `log <id>` and `top` (refreshing every second
  until `q`; one snapshot from `ssh host top`). Ended processes keep
  their slot, state and log until a new start needs it.
- **Library.** `lib/sys.tmxl` wraps every service with typed records
  and constants. The kernel embeds it: `use "/lib/sys.tmxl"` reads the
  disk's copy when there is one and the kernel's otherwise, so no
  upload is needed.
- **Clipboard.** One buffer of 4 KiB in the kernel; programs put and
  get it, Shift+Insert pastes it into a shell window.

## Consequences

- A program never holds the machine: the main loop serves drivers,
  SSH and the desktop between slices, and `version` answers while a
  program loops forever.
- Services take the kernel's time on the process's stack, so a long
  service (a large file read) delays the loop as a shell command does
  today; the time limit of `run` does not apply to processes.
- The process regions take 64 MiB of the run area; the kernel's own
  tests under `test` keep 144 MiB, which the largest of them, `proc_test`
  with its ESP in RAM, needs most of.
- `kernel/tests/proc_test.tmxl` runs programs on the host through real
  yields and resumes, and simulates preemption and faults with frames
  as `run_test` does; `scripts/proc-test.ps1` starts programs over SSH.
- Open: a TSS with an interrupt stack would turn a stack overflow of a
  program into a caught fault; several windows per process; `/boot`
  and `/mnt` in the file services.
