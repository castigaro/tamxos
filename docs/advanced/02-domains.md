# Lesson 2 – Domains

**Goal:** keep the data that threads share in a domain, a part of the
program that one thread at a time runs; enter it from threads, let one
domain enter another in an order the checker keeps, and read the
checker's messages when code reaches into a domain from outside.

What you need: [lesson 1](01-threads.md) of this series – threads,
workers, `shared` and `locked`. Domains arrived with milestone M53 (ADR
0069): the seed `tamxlc` knows them, and on TamXOs the programs need a
kernel built from M53 sources.

## From locks to domains

Lesson 1 guarded each static with a lock of its own: `count` was
`guarded by lock`, and every use stood inside `locked lock`. That works
for one counter. A bank with four accounts and a rule – no account
below zero – needs the accounts and the procedures that change them to
belong together, and lesson 1 ended with what the checker does not see:
two locks taken in different orders.

A **domain** groups statics *and* procedures. One thread at a time is
inside it, so its code needs no lock and no atomics: it reads and writes
its statics like a program of one thread. The checker makes every way
in explicit and keeps the order between domains.

```
-- Advanced 2: four threads move money between four accounts inside the domain bank; no account goes below zero and the money stays the same (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const MOVES: u64 = 1000

domain bank
static balance : [u64; 4] in bank

-- Moves n from account a to the next one, when a has enough.
proc transfer(a: u64, n: u64) in bank
    from = a % 4
    to = (a + 1) % 4
    if balance[from] >= n then
        balance[from] <- balance[from] - n
        balance[to] <- balance[to] + n
    end
end

proc money() -> u64 in bank
    return balance[0] + balance[1] + balance[2] + balance[3]
end

-- One mover's work; every move enters the bank on its own.
proc moves_of(t: u64) -> u64 in any
    for k in 0 .. MOVES do
        enter bank do
            transfer(t + k, 1 + k % 7)
        end
    end
    return t
end

proc mover(t: u64) -> u64 in worker
    return moves_of(t)
end

static ids : [u64; THREADS]

proc kmain(u: u64) -> u64 in boot
    enter bank do
        for i in 0 .. 4 do balance[i] <- 100 end
    end
    for t in 0 .. THREADS do ids[t] <- thread_start(mover, t) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else moves_of(t) end
    end
    var total: u64 = 0
    enter bank do
        total <- money()
    end
    return total
end
```

- `domain bank` declares the domain. `static balance : [u64; 4] in bank`
  puts the accounts into it, `proc transfer(...) in bank` the procedure
  that changes them.
- `enter bank do … end` runs its body inside the bank. Inside, the
  checker treats the code as the bank's: `transfer` and `money` may be
  called, `balance` read and written. Another thread that reaches `enter
  bank` waits until the first one is out.
- Values come out through locals of the code around: `total` is declared
  before the `enter` and set inside.
- Every move enters the bank on its own, so the four threads take turns
  move by move. Whatever the order, no account goes below zero, and the
  400 that were there stay there.
- `enter` is made of two calls, `domain_enter` and `domain_leave` from
  `lib/thread.tmxl`, the same lock that `locked` uses; a program with
  domains `use`s that file.

Start it on TamXOs as in lesson 1:

```
tamxos:/# start adv/02-bank.tmxl
checked: 70 procedures, 19 statics, text 10102 bytes, 0 trust casts
started 1 02-bank
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   1 tam      done 400   0%     0K 02-bank  cpu1
```

## What stays outside

The checker refuses every way into the domain but `enter`:

| Change to `02-bank.tmxl` | Message |
| --- | --- |
| `return total + balance[0]` at the end of `kmain` | `02-bank.tmxl:52: static 'balance' is in domain bank and can only be used there; enter bank first` |
| `transfer(t, 1)` as the first line of `mover` | `02-bank.tmxl:35: cannot call 'transfer' (context bank) from context worker` |
| `return t` inside the `enter` of `moves_of` | `return cannot leave enter bank; the domain would stay taken` |
| `enter bank` inside `transfer` | `domain bank is entered already here` |

`break` and `continue` cannot leave an `enter` either. The other way
round holds too: the bank's code reaches no plain static of the program.
`ids` belongs to `kmain`; in `transfer` it would be "static 'ids' is not
in domain bank and cannot be used there". Only a static that nothing
changes – a table or a name fixed at its declaration – is read
everywhere: it is frozen, and no thread can see it change.

## Helpers

An `any` procedure can serve a domain when it reaches nothing else. The
checker works out what every `any` procedure reaches – the domains whose
statics it uses, and the program's plain statics – and checks each call
against the place it comes from:

```
proc fee(n: u64) -> u64 in any       -- reaches nothing: fine in bank
    return n / 10
end

static fees : u64
proc counted_fee(n: u64) -> u64 in any
    fees <- fees + 1                 -- reaches a plain static
    return n / 10
end
```

`transfer` may call `fee`. A call of `counted_fee` from `transfer` is
"cannot call 'counted_fee' (context any) from domain bank: it uses the
static 'fees'"; put `fees` into the bank instead (`static fees : u64 in
bank`), and `counted_fee` then belongs to the bank's helpers. An `any`
procedure that uses the bank's statics may in turn be called only inside
the bank.

`moves_of` is an `any` procedure too, and it *enters* the bank. Code
inside an `enter` is the domain's, which the lock keeps to one thread at
a time, so `moves_of` stays worker-safe and the worker may call it.

## Two domains in order

A program may have several domains, up to 63. When code of one enters
another, the order matters: a thread inside `bank` that waits for
`ledger` while another inside `ledger` waits for `bank` would wait
forever. So every domain says which domains its code may enter, with
`after`, and the checker refuses the rest:

```
-- Advanced 2: the bank notes every move in the domain ledger, which it may enter since it comes after it; the ledger counts as many moves as the bank made (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const MOVES: u64 = 500

domain ledger
domain bank after ledger
static balance : [u64; 4] in bank
static made : u64 in bank
static noted : u64 in ledger

proc note(from: u64, n: u64) in ledger
    noted <- noted + 1
end

proc transfer(a: u64, n: u64) in bank
    from = a % 4
    to = (a + 1) % 4
    if balance[from] >= n then
        balance[from] <- balance[from] - n
        balance[to] <- balance[to] + n
        made <- made + 1
        enter ledger do
            note(from, n)
        end
    end
end

proc money() -> u64 in bank
    return balance[0] + balance[1] + balance[2] + balance[3]
end

proc moves_of(t: u64) -> u64 in any
    for k in 0 .. MOVES do
        enter bank do
            transfer(t * 3 + k, 1 + k % 9)
        end
    end
    return t
end

proc mover(t: u64) -> u64 in worker
    return moves_of(t)
end

static ids : [u64; THREADS]

proc kmain(u: u64) -> u64 in boot
    enter bank do
        for i in 0 .. 4 do balance[i] <- 100 end
    end
    for t in 0 .. THREADS do ids[t] <- thread_start(mover, t) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else moves_of(t) end
    end
    var total: u64 = 0
    var bank_made: u64 = 0
    enter bank do
        total <- money()
        bank_made <- made
    end
    var ledger_noted: u64 = 0
    enter ledger do
        ledger_noted <- noted
    end
    if bank_made != ledger_noted then return 0 end
    return total
end
```

- `domain bank after ledger` lets code of the bank enter the ledger,
  never the other way round. Inside `transfer` the thread holds the bank
  and enters the ledger for one note.
- Each `enter` stands alone in `kmain`: it enters the bank, comes out,
  and then enters the ledger.
- How many moves succeed depends on the order the threads took; that
  the ledger noted every one of them does not. The program returns the
  money when the counts agree, and 0 when they do not.

The order is checked where it would go wrong:

| Change to `02-ledger.tmxl` | Message |
| --- | --- |
| `domain ledger after bank` and `domain bank` | `02-ledger.tmxl:24: domain bank cannot enter ledger, which does not come before it (domain bank after ledger)` |
| `domain ledger after bank`, `bank after ledger` left | `02-ledger.tmxl:7: the order of the domains has a cycle through 'ledger'` |
| `domain bank after vault` | `unknown domain 'vault' after after` |

`after` closes over itself: `domain c after b` with `domain b after a`
lets `c` enter `a` too. An `any` procedure that enters a domain carries
that to its callers, so the order also holds through helpers.

## Domains, locks and atomics

| | atomics | `locked` | domain |
| --- | --- | --- | --- |
| guards | one word | the statics `guarded by` one lock | the statics *and* procedures `in` it |
| the checker sees | every use through `&` | every use outside `locked` | every use and call outside `enter`, the order between domains |
| costs | one instruction | a lock per `locked` | a lock per `enter` |
| best for | counters | a few statics | a part of the program with its rules |

All three mix: a domain's code may use shared statics through atomics
and guarded ones inside `locked`.

## Inside the kernel

Domains are how TamXOs itself moves onto all cores. Since M53 the
kernel's compiler is the domain `compile`: its tables, its arenas and
its procedures are in it, and the shell reaches it only through `enter
compile`. That is why a `build` can run on a core of its own while the
first core goes on serving the network and the desktop – `cores` then
shows that core as `job`. The file system, the network and the desktop
followed as `fs` (M53b), `net` (M53c) and `desk` (M53d): a program's
file calls run on its own core inside `fs`, any core pumps the network,
and a program on a core draws its window there.

## What the checker does not see

- **Data behind a pointer.** A pointer handed into a domain reaches what
  it points to, unchecked, as in lesson 1.
- **Time inside.** One thread at a time is inside a domain; the others
  wait. Keep `enter` blocks short – a move, not a whole loop – or the
  threads run one after the other.
- **Faults** end the program as in lesson 1, with every thread; a domain
  needs no cleaning up.

## What to try

- Move the `for` loop of `moves_of` into the `enter`: the result stays
  400, but the threads now wait for each other a thousand moves long.
- Put `sys_print("bank\n")` into `transfer`: services stay usable inside
  a domain.
- In `02-ledger.tmxl`, declare `domain audit after bank` and let `kmain`
  enter `audit`, and inside it `bank`: `audit` may enter the bank and,
  through `after`, the ledger too.
- Run the examples with `tamxlc run --restricted` on the developer
  machine: the same results, on one thread.

## Exercises

1. This program does not compile. Make it compile with an `enter`,
   without changing what it counts. Expected result: 400.

   ```
   use "/lib/thread.tmxl"

   const THREADS: u64 = 4
   const TIMES: u64 = 100

   domain scores
   static points : u64 in scores
   static ids : [u64; THREADS]

   proc add(n: u64) -> u64 in any
       for k in 0 .. n do
           points <- points + 1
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

2. Put eight shelves of 50 items each into a domain `stock`. Four threads
   try 150 times each to take one item from shelf `(t + 3k) % 8`, when it
   holds one, and the domain counts what was taken. Return what was
   taken plus what is left. Expected result: 400.
3. A shop has the domains `stock` (1000 items) and `orders`. Placing an
   order of two items enters `orders`, and from there `stock` to take the
   items; three threads place 20 orders each. Declare the domains so
   that this compiles, and return the items ordered. Expected result:
   120.

Solutions: [appendix](appendix-solutions.md#lesson-2).

See also: [declarations.md](../language/declarations.md#domain) ·
[statements.md](../language/statements.md#enter) ·
[types.md](../language/types.md#domains) · `lib/thread.tmxl` ·
`docs/decisions/0069-domains.md` · `docs/kernel/m53-design.md`
