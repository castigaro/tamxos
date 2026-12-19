# Lesson 4 – Control flow

**Goal:** make decisions with `if`, repeat work with `while`, `loop` and
`for`, leave loops early, and write recursive procedures.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1); procedures, parameters and `return` are lesson 3.

## bool and conditions

`bool` has the values `true` and `false`. Comparisons (`==`, `!=`, `<`,
`<=`, `>`, `>=`) produce a `bool`, and `and`, `or` and `not` combine them.
`and` and `or` evaluate their right operand only when the left one does not
decide the result, so `j > 0 and a[j - 1] > v` never reads in front of
the array `a` when `j` is 0 (arrays are lesson 7).

Conditions must be `bool`. An integer is not a truth value: `if n then` is
`condition must be bool, found u64`; write `if n != 0 then`. `b as u64`
turns a `bool` into 0 or 1.

## if, elif, else

`if condition then ... elif condition then ... else ... end`, with any
number of `elif` branches and one optional `else`. `then` stands on the
line of its condition. Short forms fit on one line:
`if n == 0 then return 1 end`,
`if a > b then big <- a else big <- b end`.

Each branch is a block with its own scope: `x = 2` inside a branch makes a
new `x` that hides the outer one until the branch ends.

## Three loops

| Loop | Form | Runs |
| --- | --- | --- |
| `while` | `while condition do ... end` | while the condition holds, tested before each round |
| `loop` | `loop ... end` | until a `break` or `return` leaves it |
| `for` | `for i in a .. b do ... end` | for `i = a, a + 1, ..., b - 1` |

`break` leaves the innermost loop, `continue` starts its next round (in a
`for` loop the counter advances first). A label before a loop lets
`break` and `continue` name an outer one
([statements.md](../language/statements.md#break-and-continue)).

About `for`:

- The range is half-open: `0 .. 3` runs for 0, 1 and 2, and `5 .. 5` not
  at all.
- The counter has the type of `a`. A literal start is a `u64`, so with a
  `u32` limit `n` you write `for i in 0 as u32 .. n do`; otherwise the
  compiler says `expected u64, found u32`.
- `a` and `b` are evaluated once, before the first round. The counter
  cannot be changed in the body. The step is 1; `..=`, `by` and `reverse`
  give an inclusive end, another step and the way down
  ([statements.md](../language/statements.md#for)).

This example computes the same sum three times:

```
-- Lesson 4: one sum computed with for, while and loop, using continue and break (result: 233168).

-- Sum of the numbers below limit that 3 or 5 divide.
proc sum_for(limit: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. limit do
        if i % 3 != 0 and i % 5 != 0 then continue end
        s <- s + i
    end
    return s
end

proc sum_while(limit: u64) -> u64 in any
    var s: u64 = 0
    var i: u64 = 0
    while i < limit do
        if i % 3 == 0 or i % 5 == 0 then
            s <- s + i
        end
        i <- i + 1
    end
    return s
end

proc sum_loop(limit: u64) -> u64 in any
    var s: u64 = 0
    var i: u64 = 0
    loop
        if i == limit then break end
        if i % 3 == 0 or i % 5 == 0 then s <- s + i end
        i <- i + 1
    end
    return s
end

proc kmain(u: u64) -> u64 in boot
    a = sum_for(1000)
    if a != sum_while(1000) or a != sum_loop(1000) then
        return 1
    end
    return a
end
```

## Early returns and recursion

`return` may stand anywhere, also inside loops. A procedure may call
itself; there is no limit other than the stack.

```
-- Lesson 4: prime numbers with while and early returns, and a recursive gcd (result: 25).
proc is_prime(n: u64) -> bool in any
    if n < 2 then return false end
    var d: u64 = 2
    while d * d <= n do
        if n % d == 0 then return false end
        d <- d + 1
    end
    return true
end

-- Greatest common divisor by Euclid's rule, written recursively.
proc gcd(a: u64, b: u64) -> u64 in any
    if b == 0 then return a end
    return gcd(b, a % b)
end

proc kmain(u: u64) -> u64 in boot
    if gcd(84, 36) != 12 then return 1000 end
    var count: u64 = 0
    for n in 0 .. 100 do
        if is_prime(n) then count <- count + 1 end
    end
    return count
end
```

`is_prime` stops at the first divisor it finds; `gcd` uses
gcd(a, b) = gcd(b, a mod b) until `b` is 0. The program checks `gcd` first
and returns 1000 if it is wrong – a number no correct prime count can have –
and otherwise the count of primes below 100.

One syntax trap: a bare `return` (without a value) must be followed by a
newline or `end`. `if c then return else x <- 1 end` does not parse,
because the parser tries to read `else` as the value. Put the `return` on
its own line.

## What to try

- In `04-loops.tmxl`, change `continue` to `break` and predict the result:
  `sum_for` now stops at `i = 1`, and the cross-check makes the program
  return 1.
- Write `if count then` in `04-primes.tmxl` and read the message.
- Make `gcd` iterative with a `while` loop.

## Exercises

**4.1** Compute the factorial of 10 twice: once with a `for` loop and once
with a recursive procedure. Return 1 if they differ, otherwise the value.
Expected result: 3628800.

**4.2** The Collatz rule replaces `n` by `n / 2` when `n` is even and by
`3 * n + 1` when it is odd. Count the steps from 27 to 1 using `loop` and
`break`. Expected result: 111.

**4.3** Find the 100th prime number. Use `is_prime` from the example, a
`loop`, `continue` and `break`. Expected result: 541.

Solutions: [appendix](appendix-solutions.md#lesson-4).

See also: [statements.md](../language/statements.md) ·
[types.md](../language/types.md#bool) ·
[expressions.md](../language/expressions.md#comparisons-and-logic)
