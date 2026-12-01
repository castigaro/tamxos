# ADR 0066 – Threads

Status: accepted (M51)

## Context

Since M37 programs run on every core, but each program is a single
thread: a program that wants to use four cores has to be four programs.
Roadmap 4 wants threads that share a program's window, and it wants the
checker in charge of the hard part: a race on shared data is to be a
compile error, without retrofitting locks onto code that was never
written for them. Two things stood in the way: the language had no way
to say which data threads share, and the kernel's services read request
records from program memory while the program kept running, which with
threads lets another thread change a pointer between the service's check
and its use.

## Decision

- **Atomics as intrinsics.** `atomic.load`, `store`, `swap`, `add` and
  `cas` on a `@T` or `frame@T` of a 64-bit integer type, the same bytes in
  both compilers (`gen_test`); in a run program they check the word's
  range and its alignment like any access.
- **A context for threads.** A thread starts in a procedure `in worker`.
  Worker code reaches only statics marked `shared`, and those only
  through their address; statics marked `guarded by` a shared `u64` only
  inside `locked` of that lock; and it calls only worker procedures and
  worker-safe `any` procedures, worked out after every body as for
  `core`. The marks hold in every context, so the first thread cannot
  race its own threads either. A race on a named static is a compile
  error; data reached through pointers is not covered, and neither is
  the order in which locks are taken.
- **`locked m do ... end`** is a statement the parser turns into calls of
  `lock_take(&m)` and `lock_give(&m)` around the body; the checker holds
  the lock lexically, refuses `return`, `break` and `continue` out of it
  and a lock taken twice. The code generator only emits two calls, so
  the novelty stays in the checker. `shared`, `guarded by` and `locked`
  are words only in their places, so no keyword changes and the editor's
  copy of the lexer stays as it is.
- **A thread is an entry of the process table.** It shares its
  program's window, code, heap and log, and has a stack of 256 KiB of its
  own in one of 64 slots below the program's stack, each with an
  unmapped guard page beneath it; the slots are mapped when first used
  and kept until the window goes back. The scheduler and the cores take
  threads as they take programs, so threads run on every core with no
  change to the switching code.
- **Services work on the program.** A service called by a thread uses
  its program's entry for memory, files, the window and the log, and
  the thread's own entry for blocking and for a copy of the request
  record: every service with a record copies it into the calling entry
  first and back afterwards, so another thread cannot change a pointer
  or a length after the check.
- **Five services**: start a thread (`entry` must lie in the program's
  code), join one (its entry's result), wait while a word holds a value,
  wake the program's threads waiting on a word, and the number of cores.
  Waiting needs no lock in the kernel: every service runs on the first
  core one at a time, so a wake cannot fall between the check of the
  word and the wait.
- **One program, one fate.** A thread that returns ends alone; an exit
  or a fault in any thread ends the program with every thread, and the
  program's entry keeps the report. `kill` of a thread's id ends its
  program. `ps` shows a program once, its threads' CPU added up and their
  number after the name.
- **`lib/thread.tmxl`**: the lock (Drepper's three-state futex lock on
  wait and wake), `thread_start`, `thread_join`, a channel of 64 words,
  and `par_for`, which spreads an index range over as many threads as
  there are cores.

## Consequences

- A program can use every core; `programs/par.tmxl` sums 60 million
  terms in 240 ms on four cores against 670 ms on one, and 64 threads
  count to an exact total under one lock.
- The share of the processor is still per entry, so a program with four
  threads gets four shares; M52 makes it fair per program.
- Events go to a program's first thread; a waiting call from another
  thread is refused.
- A thread's result is kept until its slot is taken again; joining a
  thread whose slot went to another start fails.
