# Lesson 1 – Threads

**Goal:** let one program use every core: start threads and wait for
them, share data between them the way the checker accepts, guard data
with a lock, spread a loop with `par_for` and pass values through a
channel – and read the checker's messages when a thread would race.

What you need from the course: procedures and their contexts (lesson
3), pointers and `&` (lesson 6), arrays (lesson 7), procedure values
(lesson 9) and programs started with `start` (lesson 17). Threads
arrived with milestone M51 (ADR 0066): the seed `tamxlc` knows the
language, and on TamXOs the programs need a kernel built from M51
sources.

## One program, many cores

A program started with `start` runs on one core at a time, even on a
machine with four. A thread is a second line of execution in the same
program: it shares the program's code, statics and heap, but has a stack
of its own. The kernel runs the threads of a program on all cores at
once. A program may have up to 64 threads.

Threads come from `lib/thread.tmxl`, which uses `lib/sys.tmxl` itself:

```
-- Advanced 1: a sum of squares in two halves, the upper one on a thread of its own and the lower one on the first thread (result: 332833500).
use "/lib/thread.tmxl"

const N: u64 = 1000

-- The squares from lo up to hi, without hi.
proc squares(lo: u64, hi: u64) -> u64 in any
    var s: u64 = 0
    for i in lo .. hi do s <- s + i * i end
    return s
end

-- The entry of the second thread: the upper half.
proc upper(half: u64) -> u64 in worker
    return squares(half, N)
end

proc kmain(u: u64) -> u64 in boot
    half = N / 2
    id = thread_start(upper, half)
    low = squares(0, half)
    var high: u64 = 0
    if id != 0 then
        high <- thread_join(id)
        sys_print("halves: on two threads\n")
    else
        high <- squares(half, N)     -- no thread: the first one does both
    end
    return low + high
end
```

- A thread starts in a procedure of the context `worker` that takes one
  `u64` and returns one. `thread_start(upper, half)` runs `upper(half)`
  on a thread of its own and gives its id at once, while the first thread
  goes on with the lower half.
- `thread_join(id)` waits until the thread has ended and gives what its
  entry returned.
- `thread_start` gives 0 when no thread could start. Under `tamxlc run`
  on the developer machine every service answers 0, so there the program
  takes the `else` and does both halves itself. The result is the same
  everywhere, as it should be: threads change how fast, never what.

Upload the file as in the [course README](../course/README.md#running-the-examples)
and start it:

```
tamxos:/# start adv/01-halves.tmxl
checked: 66 procedures, 16 statics, text 8764 bytes, 0 trust casts
started 1 01-halves
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   1 tam      done 332833500  0%     0K 01-halves  cpu1
tamxos:/# log 1
halves: on two threads
```

`ps` shows a program once, whatever its number of threads. While
threads run, the name says how many beside the first: `01-halves +1`.

## The context worker

`worker` is a context like `boot`, `thread` or `any`, and the checker
holds a worker procedure to rules of its own:

- only a thread starts it, and only workers call it: `kmain` cannot
  call `upper`.

  ```
  error: 01-halves.tmxl:21: cannot call 'upper' (context worker) from context boot
  ```

- it may call `any` procedures only when they are *worker-safe*: they
  touch no static that threads could race on, and call only worker-safe
  procedures themselves. The checker works this out for every `any`
  procedure. Give `squares` a static counter `calls <- calls + 1`, and
  the call from `upper` fails with the reason:

  ```
  error: 01-halves.tmxl:17: cannot call 'squares' (context any) from context worker: it uses the static 'calls'
  ```

That is why the work sits in `squares`, an `any` procedure, and the
worker is a thin entry around it: the first thread calls the same
procedure without a thread when none could start. Services such as
`sys_print` and `sys_sleep` are worker-safe; a worker may print and
sleep.

## Shared statics and atomics

Threads that write the same word at the same time lose updates: both
read 5, both write 6. TamXL does not let that compile. A static that
threads share is marked `shared`, and is then used only through its
address, with the atomic operations:

| Operation | Does |
| --- | --- |
| `atomic.load(&x)` | reads `x` |
| `atomic.store(&x, v)` | writes `v` |
| `atomic.swap(&x, v)` | writes `v`, gives the old value |
| `atomic.add(&x, v)` | adds `v`, gives the old value |
| `atomic.cas(&x, old, new)` | writes `new` only if `x` holds `old`; `true` if it did |

Each happens as one step on all cores: no thread sees half of it. They
work on 64-bit integers behind a `@T` or `frame@T`.

```
-- Advanced 1: eight chunks of a sum spread over the cores by par_for, each added to a shared total with atomic.add (result: 170346800).
use "/lib/thread.tmxl"

const CHUNKS: u64 = 8
const SIZE: u64 = 100

static total : u64 shared

-- Adds the squares of chunk i to the total.
proc add_chunk(i: u64) in any
    var s: u64 = 0
    for k in i * SIZE .. i * SIZE + SIZE do s <- s + k * k end
    atomic.add(&total, s)
end

proc chunk(i: u64) in worker
    add_chunk(i)
end

proc kmain(u: u64) -> u64 in boot
    atomic.store(&total, 0)
    if par_for(CHUNKS, chunk) then
        sys_print("total: on ")
        sys_print_dec(sys_cores())
        sys_print(" cores\n")
    else
        for i in 0 .. CHUNKS do add_chunk(i) end
    end
    return atomic.load(&total)
end
```

`par_for(n, f)` runs `f(i)` for every `i` from 0 to `n - 1`, on as many
threads as the machine has cores (`sys_cores()`), and returns when all
are done; `false` when no thread started. Each thread takes the next
index until none is left. The `f` of `par_for` takes an index and
returns nothing.

The checker holds the marks in every context, not only in workers – the
first thread runs beside its threads too:

- `total <- total + s` instead of `atomic.add`:

  ```
  error: 01-total.tmxl:13: shared static 'total' is used only through its address, as in atomic.add(&total, 1)
  ```

- `static total : u64` without `shared`: `add_chunk` is no longer
  worker-safe, and the call from `chunk` fails with `it uses the static
  'total'`.

A shared static cannot be a pointer; share what it points to instead.
`atomic.add` on one word is the fastest way to share a count; anything
larger than a word needs a lock.

## Locks

A lock is a shared `u64`. A static marked `guarded by` the lock may be
used only inside `locked` of it, where one thread at a time holds the
lock:

```
-- Advanced 1: four threads count to 1000 each under one lock; the first thread counts for those that did not start (result: 4000).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const TIMES: u64 = 1000

static lock : u64 shared
static count : u64 guarded by lock
static ids : [u64; THREADS]

proc count_up(n: u64) -> u64 in any
    for k in 0 .. n do
        locked lock do
            count <- count + 1
        end
    end
    return n
end

proc counter(n: u64) -> u64 in worker
    return count_up(n)
end

proc kmain(u: u64) -> u64 in boot
    for t in 0 .. THREADS do
        ids[t] <- thread_start(counter, TIMES)
    end
    for t in 0 .. THREADS do
        if ids[t] != 0 then
            thread_join(ids[t])
        else
            count_up(TIMES)
        end
    end
    var got: u64 = 0
    locked lock do got <- count end
    return got
end
```

- `locked lock do … end` takes the lock, runs the body and gives the lock
  back. Inside, `count` is an ordinary static: read it, write it, as
  often as you like. Another thread that reaches `locked lock` waits.
- `ids` is neither shared nor guarded. Only `kmain` uses it, and the
  checker sees that no worker reaches it.
- `locked` is made of two calls, `lock_take(&lock)` and `lock_give(&lock)`
  from `lib/thread.tmxl`, so a program that uses it must `use` that file.
  A free lock costs one atomic operation; only a thread that has to wait
  calls the kernel, which lets it sleep.

The checker keeps the lock honest:

| Code | Message |
| --- | --- |
| `got <- count` outside `locked` | `static 'count' is guarded by 'lock' and can only be used inside locked lock` |
| `return n` inside `locked` | `return cannot leave locked lock; the lock would stay taken` |
| `locked lock` inside `locked lock` | `lock 'lock' is already held here` |

`break` and `continue` cannot leave `locked` either. `shared`, `guarded`,
`by` and `locked` are words only in these places; they stay usable as
names.

## Channels

A channel passes words from one thread to another in order. `Chan`
holds up to 64 words behind a lock of its own; `chan_send` waits while
it is full, `chan_recv` while it is empty:

```
-- Advanced 1: a thread sends the numbers 1 to 100 through a channel and a 0 at the end, the first thread adds up what arrives (result: 5050).
use "/lib/thread.tmxl"

const LAST: u64 = 100

static pipe : Chan shared

proc producer(last: u64) -> u64 in worker
    for v in 1 .. last + 1 do chan_send(&pipe, v) end
    chan_send(&pipe, 0)
    return last
end

proc kmain(u: u64) -> u64 in boot
    id = thread_start(producer, LAST)
    var sum: u64 = 0
    if id == 0 then
        for v in 1 .. LAST + 1 do sum <- sum + v end     -- no thread, no channel
        return sum
    end
    loop
        v = chan_recv(&pipe)
        if v == 0 then break end
        sum <- sum + v
    end
    thread_join(id)
    return sum
end
```

The channel is a shared record, used through `&pipe`. The 0 at the end
tells the receiver that nothing more comes. Without a thread the program
cannot use the channel: a send into a full channel would wait for a
receiver that never comes, so it adds the numbers itself.

## When a thread fails

- A thread that returns ends alone; its result waits for `thread_join`.
- A thread that faults – a division by zero, a page fault, an index out
  of range – ends the whole program with every thread. `ps` shows the
  program's state, `fault`, and `log` the fault line of lesson 15 of the
  course.
- `kill <id>` ends a program with all its threads; the id of one of its
  threads works too.
- A program that ends from `kmain` ends its threads with it. Join your
  threads before you return.

## What the checker does not see

The marks cover statics by name. Two things stay your job:

- **Data behind a pointer.** A worker that writes through a `@u64` it
  was handed is not checked; two threads writing the same word that way
  still race. Hand each thread its own part, or guard the data by a lock
  you always take.
- **The order of locks.** A thread that holds lock `a` and waits for `b`,
  while another holds `b` and waits for `a`, waits forever. Take locks
  always in the same order, or one at a time.

## What to try

- Put `sys_sleep(3000)` into `upper` and start `01-halves.tmxl`; `ps`
  shows `01-halves +1` in the state `wait` while the first thread joins.
- Divide by a variable that is 0 in `upper`: `ps` shows `fault`, and
  `log` the line `fault: #DE at …`. The first thread ended with it.
- Make `CHUNKS` 64 in `01-total.tmxl`: more chunks than cores, still the
  same total – `par_for` hands out indexes until none is left.
- Run the examples with `tamxlc run --restricted` on the developer
  machine: the same results, on one thread.

## Exercises

1. This program does not compile. Make it compile with `shared` and an
   atomic operation, without changing what it counts. Expected result:
   400.

   ```
   use "/lib/thread.tmxl"

   const THREADS: u64 = 4
   const HITS: u64 = 100

   static hits : u64
   static ids : [u64; THREADS]

   proc hit(n: u64) -> u64 in any
       for k in 0 .. n do hits <- hits + 1 end
       return n
   end

   proc hitter(n: u64) -> u64 in worker
       return hit(n)
   end

   proc kmain(u: u64) -> u64 in boot
       for t in 0 .. THREADS do ids[t] <- thread_start(hitter, HITS) end
       for t in 0 .. THREADS do
           if ids[t] != 0 then thread_join(ids[t]) else hit(HITS) end
       end
       return hits
   end
   ```

2. Count the primes below 10000 with `par_for`, in 20 chunks of 500
   numbers, each chunk adding its count to a shared total. Without
   threads the first thread counts the chunks itself. Expected result:
   1229.
3. Start two threads that send the odd and the even numbers from 1 to
   100 through one channel, each followed by a 0. The first thread adds
   up what arrives until it has seen both zeros. Expected result: 5050.

Solutions: [appendix](appendix-solutions.md#lesson-1).

See also: [declarations.md](../language/declarations.md) ·
[statements.md](../language/statements.md) ·
[intrinsics.md](../language/intrinsics.md) · `lib/thread.tmxl` ·
`docs/decisions/0066-threads.md` · `docs/kernel/m51-design.md`
