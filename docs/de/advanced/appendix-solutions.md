*Deutsche Fassung von [docs/advanced/appendix-solutions.md](../../advanced/appendix-solutions.md); das englische Original ist maßgeblich.*

# Lösungen

## Lektion 1

### Übung 1.1

Der Checker sagt

```
error: 01-exercise-1.tmxl:15: cannot call 'hit' (context any) from context worker: it uses the static 'hits'
```

`hits` ist ein gewöhnliches Static, und vier Threads würden gleichzeitig
dazu addieren. Kennzeichnen Sie es als `shared` und zählen Sie mit
`atomic.add`; `kmain` liest es mit `atomic.load`:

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

Vier Threads zu je 100 Treffern: 400. Eine Sperre geht auch – ein
geteiltes `u64` `lock`, `hits` `guarded by lock` und `locked lock do hits
<- hits + 1 end` –, kostet für ein einzelnes Wort aber mehr.

### Übung 1.2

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

Jedes Stück zählt in eine lokale Variable und addiert einmal an seinem
Ende: eine atomare Operation pro Stück statt einer pro Primzahl. Die
Stücke nahe 10000 brauchen länger als die nahe 0, was `par_for`
ausgleicht, indem es den nächsten Index dem Thread gibt, der gerade frei
ist.

### Übung 1.3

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

Die Zahlen der beiden Sender kommen gemischt an, aber der Summe ist das
gleich. Die erste 0 sagt nur, dass ein Sender fertig ist; der Empfänger
hört bei der zweiten auf.

## Lektion 2

### Übung 2.1

Der Checker sagt

```
error: 02-exercise-1.tmxl:18: cannot call 'add' (context any) from context worker: it uses the static 'points'
```

`points` gehört der Domain, und `add` benutzt es außerhalb der Domain.
Lassen Sie `add` um die Addition herum `scores` betreten; dann gehört der
Code, der `points` anfasst, der Domain, und `add` bleibt vom Worker aus
aufrufbar:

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

Vier Threads zu 100 Punkten: 400. Einmal um die ganze Schleife herum
einzutreten ergibt dieselben 400, aber dann addieren die Threads
nacheinander.

### Übung 2.2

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

Wie viele Teile die Käufer bekommen, hängt davon ab, welche Regale sie
zuerst versuchen: 600 Versuche treffen ab und zu geleerte Regale. Was
genommen wurde und was übrig ist, ergibt trotzdem die 400 Teile, da jedes
Nehmen in der Domain geschieht.

### Übung 2.3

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

`place` läuft in `orders` und betritt `stock`, also muss `orders` nach
`stock` kommen. Andersherum deklariert – `domain stock after orders` und
`domain orders` – sagt der Checker „domain orders cannot enter stock,
which does not come before it (domain orders after stock)“. Drei Kunden
mit 20 Bestellungen zu zwei Teilen: 120 Teile, weniger als die 1000 im
Lager.
