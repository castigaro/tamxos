# Solutions

## Lesson 1

### Exercise 1.1

The checker says

```
error: 01-exercise-1.tmxl:15: cannot call 'hit' (context any) from context worker: it uses the static 'hits'
```

`hits` is a plain static, and four threads would add to it at once.
Mark it `shared` and count with `atomic.add`; `kmain` reads it with
`atomic.load`:

```
-- Advanced exercise 1.1: four threads count their hits into a shared static with atomic.add, which the checker accepts (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const HITS: u64 = 100

static hits : u64 shared
static ids : [u64; THREADS]

proc hit(n: u64) -> u64 in any
    for k in 0 .. n do atomic.add(&hits, 1) end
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
    return atomic.load(&hits)
end
```

Four threads of 100 hits: 400. A lock works as well – a shared `u64`
`lock`, `hits` `guarded by lock`, and `locked lock do hits <- hits + 1
end` – but costs more for a single word.

### Exercise 1.2

```
-- Advanced exercise 1.2: par_for counts the primes below 10000 in chunks of 500, each chunk adding its count to a shared total (result: 1229).
use "/lib/thread.tmxl"

const LIMIT: u64 = 10000
const CHUNK: u64 = 500

static primes : u64 shared

proc is_prime(n: u64) -> bool in any
    if n < 2 then return false end
    var d: u64 = 2
    while d * d <= n do
        if n % d == 0 then return false end
        d <- d + 1
    end
    return true
end

proc count_chunk(i: u64) in any
    var c: u64 = 0
    for n in i * CHUNK .. i * CHUNK + CHUNK do
        if is_prime(n) then c <- c + 1 end
    end
    atomic.add(&primes, c)
end

proc chunk(i: u64) in worker
    count_chunk(i)
end

proc kmain(u: u64) -> u64 in boot
    chunks = LIMIT / CHUNK
    if not par_for(chunks, chunk) then
        for i in 0 .. chunks do count_chunk(i) end
    end
    return atomic.load(&primes)
end
```

Each chunk counts into a local and adds once at its end: one atomic
operation per chunk instead of one per prime. The chunks near 10000 take
longer than those near 0, which `par_for` evens out by handing the next
index to whichever thread is free.

### Exercise 1.3

```
-- Advanced exercise 1.3: two threads send the odd and the even numbers from 1 to 100 through one channel, each followed by a 0, and the first thread adds up until it has seen both zeros (result: 5050).
use "/lib/thread.tmxl"

const LAST: u64 = 100

static pipe : Chan shared

-- Sends first, first + 2, ... up to LAST, then 0.
proc sender(first: u64) -> u64 in worker
    var v = first
    while v <= LAST do
        chan_send(&pipe, v)
        v <- v + 2
    end
    chan_send(&pipe, 0)
    return 0
end

proc kmain(u: u64) -> u64 in boot
    odd = thread_start(sender, 1)
    even = thread_start(sender, 2)
    if odd == 0 or even == 0 then
        return LAST * (LAST + 1) / 2     -- no threads: the sum without the channel
    end
    var sum: u64 = 0
    var zeros: u64 = 0
    while zeros < 2 do
        v = chan_recv(&pipe)
        if v == 0 then zeros <- zeros + 1 else sum <- sum + v end
    end
    thread_join(odd)
    thread_join(even)
    return sum
end
```

The numbers of the two senders arrive mixed, but the sum does not care.
The first 0 only says that one sender is done; the receiver stops at
the second.

## Lesson 2

### Exercise 2.1

The checker says

```
error: 02-exercise-1.tmxl:18: cannot call 'add' (context any) from context worker: it uses the static 'points'
```

`points` is the domain's, and `add` uses it outside the domain. Let `add`
enter `scores` around the addition; then the code that touches `points`
is the domain's, and `add` stays callable from the worker:

```
-- Advanced exercise 2.1: four threads add their points inside the domain scores, which add enters itself (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const TIMES: u64 = 100

domain scores
static points : u64 in scores
static ids : [u64; THREADS]

proc add(n: u64) -> u64 in any
    for k in 0 .. n do
        enter scores do
            points <- points + 1
        end
    end
    return n
end

proc player(n: u64) -> u64 in worker
    return add(n)
end

proc kmain(u: u64) -> u64 in boot
    for t in 0 .. THREADS do ids[t] <- thread_start(player, TIMES) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else add(TIMES) end
    end
    var got: u64 = 0
    enter scores do
        got <- points
    end
    return got
end
```

Four threads of 100 points: 400. Entering once around the whole loop
gives the same 400, but then the threads add one after the other.

### Exercise 2.2

```
-- Advanced exercise 2.2: four threads take items from eight shelves inside the domain stock; what was taken and what is left add up to the 400 items there were (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const TRIES: u64 = 150
const SHELVES: u64 = 8

domain stock
static shelf : [u64; SHELVES] in stock
static taken : u64 in stock
static ids : [u64; THREADS]

-- Takes one item from shelf s when it holds one.
proc take(s: u64) in stock
    i = s % SHELVES
    if shelf[i] > 0 then
        shelf[i] <- shelf[i] - 1
        taken <- taken + 1
    end
end

proc left() -> u64 in stock
    var n: u64 = 0
    for i in 0 .. SHELVES do n <- n + shelf[i] end
    return n
end

proc shop(t: u64) -> u64 in any
    for k in 0 .. TRIES do
        enter stock do
            take(t + k * 3)
        end
    end
    return t
end

proc buyer(t: u64) -> u64 in worker
    return shop(t)
end

proc kmain(u: u64) -> u64 in boot
    enter stock do
        for i in 0 .. SHELVES do shelf[i] <- 50 end
    end
    for t in 0 .. THREADS do ids[t] <- thread_start(buyer, t) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else shop(t) end
    end
    var sum: u64 = 0
    enter stock do
        sum <- taken + left()
    end
    return sum
end
```

How many items the buyers get depends on which shelves they try first:
600 tries meet emptied shelves now and then. What was taken and what is
left still add up to the 400 items, since every take happens inside the
domain.

### Exercise 2.3

```
-- Advanced exercise 2.3: an order takes its items from the stock, so orders comes after stock and enters it; three threads place 20 orders of two items each (result: 120).
use "/lib/thread.tmxl"

const THREADS: u64 = 3
const ORDERS: u64 = 20

domain stock
domain orders after stock
static items : u64 in stock
static placed : u64 in orders
static ids : [u64; THREADS]

proc take(n: u64) -> bool in stock
    if items < n then return false end
    items <- items - n
    return true
end

proc place(n: u64) in orders
    var ok = false
    enter stock do
        ok <- take(n)
    end
    if ok then placed <- placed + n end
end

proc customer(t: u64) -> u64 in any
    for k in 0 .. ORDERS do
        enter orders do
            place(2)
        end
    end
    return t
end

proc shopper(t: u64) -> u64 in worker
    return customer(t)
end

proc kmain(u: u64) -> u64 in boot
    enter stock do
        items <- 1000
    end
    for t in 0 .. THREADS do ids[t] <- thread_start(shopper, t) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else customer(t) end
    end
    var got: u64 = 0
    enter orders do
        got <- placed
    end
    return got
end
```

`place` runs inside `orders` and enters `stock`, so `orders` must come
after `stock`. Declared the other way round – `domain stock after
orders` and `domain orders` – the checker says "domain orders cannot
enter stock, which does not come before it (domain orders after
stock)". Three customers of 20 orders of two items: 120 items, fewer
than the 1000 in stock.
