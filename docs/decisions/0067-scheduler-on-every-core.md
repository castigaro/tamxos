# ADR 0067 – A scheduler on every core

Status: accepted (M52)

## Context

Until M51 the first core scheduled everything. Every round of its main
loop scanned the cores' mailboxes, took back what each core had run for
a slice of 20 ms, and handed the next ready entry to every idle core,
even when no other entry waited. It also ran programs itself, in slices
of 20 ms, during which the kernel's own work waited. The choice was a
round robin over the process table, so a program with sixteen threads
got sixteen shares against one for a program with one thread. Roadmap 4
asks for a fair share per program, for 1 ms slices where the kernel
shares a core, for no fixed tick on program cores, and for the kernel to
stay quick under full load.

## Decision

- **A run queue per processor.** The first core's queue is index 0 and
  core k's is k + 1, plus one queue of entries going back to the first
  core. A queue is a lock taken with `atomic.cas` and a list of entry
  indexes; no interrupt handler takes a lock. An entry is held by
  exactly one party, recorded in `Process.own`: the first core, a queue,
  a core, or the way back.
- **Cores schedule themselves.** A core takes the best entry of its own
  queue, else the best one in its own code from the longest other queue.
  It runs it in slices of 4 ms of a one-shot timer while something else
  waits, and in steps of 50 ms that only charge its time while nothing
  does. A preempted entry goes
  back into the core's own queue. A service, a return, a fault or a kill
  sends the entry back to the first core with an IPI. The first core no
  longer scans the cores; it only empties the way back and watches for a
  core that died.
- **The first core places.** An entry that becomes ready on the first
  core – woken, after a service, newly started – goes to the queue of
  the processor with the fewest entries, its last one among equals. An
  entry that must go on in kernel code goes to queue 0, and so does
  everything when no core takes programs. The core it went to gets an
  IPI, which also ends the slice of an entry that runs without a timer.
- **The fair share is a virtual time per program.** Every microsecond
  an entry runs is added to its program's virtual time, divided by the
  program's weight. A queue gives the entry whose program has the least
  virtual time, the oldest among equals. A program's threads share one
  virtual time, so sixteen threads count as one program. A program that
  waited is raised to the least virtual time of those that want to run,
  less 4 ms, so it cannot take the processors for long. The focused
  window's program has twice the weight. Time a service spends for a
  program on the first core is charged to it, since the first core
  measures the whole slice.
- **Time from the time stamp counter.** The counter is measured against
  the HPET or the PIT at boot (`timer_tsc_ms`), and all accounting is in
  microseconds. `ps` and `top` show the same percentages as before.
- **A tick of 1 ms steps.** The system timer fires ten times per tick of
  10 ms. `pit_ticks` keeps its rate, so nothing that counts ticks
  changes. The first core ends a program's slice at the second step,
  after 1 to 2 ms. On fewer than eight cores the first core takes
  programs from the cores' queues between its rounds; from eight on it
  keeps to the kernel.
- **Rings of 256.** The receive rings of virtio-net, e1000, igb and
  RTL8169 hold 256 buffers instead of 32. Every device that wakes the
  kernel notes when, and `cores` shows the longest wait of the last
  second and of the last key presses.

## Consequences

- A program of one thread beside one of sixteen gets half of one core,
  and a whole core of four or of sixteen. The TCP echo, key presses and an scp round
  trip stay as quick under full load as idle (`scripts/sched-test.ps1`).
- The first core still runs every service. A long service, such as
  compiling, delays programs that wait for one; M53 spreads the kernel
  over the cores.
- A core that dies while it holds a queue's lock would leave the lock
  taken. The cores' own code is short and takes locks only in the queue
  procedures, which do not fault.
- Idle, the first core wakes a thousand times a second instead of a
  hundred. The program cores take no interrupts when idle and twenty a
  second when they run an entry alone; without those, a thread that never
  leaves its core would be charged nothing until it did, and `ps` showed
  the sixteen threads on sixteen cores at a third of their time.
