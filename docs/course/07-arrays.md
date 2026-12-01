# Lesson 7 – Arrays

**Goal:** store many values in arrays, pass them to procedures, and build
two data structures the kernel uses everywhere: a stack and a ring buffer.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1). Records and pointers are lesson 6: a procedure takes
`@T`, reaches fields with `p.f` and elements with `p[i]`.

## Array types

`[T; N]` is `N` values of type `T` stored back to back. `N` must be a
compile-time constant (a literal or a constant, lesson 8).

- **Statics** may have an initializer if the elements are integers:
  `static primes : [u64; 8] = [2, 3, 5, 7, 11, 13, 17, 19]`. Missing items
  are 0; without an initializer the whole array is 0.
- **Locals** are declared without a value and start zeroed:
  `var squares: [u64; 10]`. The zeroing happens every time the `var`
  statement runs, also in each round of a loop. `var b: [u8; 4] = ...` is
  the error
  `records and arrays cannot be initialized; declare them without a value`.
- `a[i]` reads and `a[i] <- v` writes element `i`; the index may have any
  integer type. A constant index past the end is a compile error ("index
  8 is out of range for [u64; 8]"); a computed one is checked when the
  program runs, and one past the end stops it with `fault: index 8 out of
  range 8` and the line (lesson 18).
- Arrays are not values: they cannot be assigned, compared, passed or
  returned as a whole. A procedure takes a pointer to the first element and
  a count, `a: @u64, n: u64`, and the caller passes `&a[0]` – or `&a[3]` for
  the part starting at element 3.
- Records may contain arrays and arrays may hold records.

```
-- Lesson 7: static and local arrays, indexing and passing an array as a pointer and a count (result: 5).
static primes : [u64; 8] = [2, 3, 5, 7, 11, 13, 17, 19]
static data : [u64; 8] = [4, 8, 15, 16, 23, 42, 7]    -- the missing last item is 0

proc sum(a: @u64, n: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. n do
        s <- s + a[i]
    end
    return s
end

-- Index of the largest of the n values at a (the first one on ties).
proc max_index(a: @u64, n: u64) -> u64 in any
    var best: u64 = 0
    for i in 1 .. n do
        if a[i] > a[best] then best <- i end
    end
    return best
end

proc kmain(u: u64) -> u64 in boot
    if sum(&primes[0], 8) != 77 then return 100 end
    if data[7] != 0 then return 101 end
    var squares: [u64; 10]        -- a local array starts zeroed
    for i in 0 .. 10 do
        squares[i] <- i * i
    end
    if sum(&squares[0], 10) != 285 then return 102 end
    if sum(&squares[3], 2) != 9 + 16 then return 103 end
    return max_index(&data[0], 8)
end
```

`max_index` returns the position of 42, which is 5.

## A stack

A stack in a fixed array needs the array and a count. Wrapped in a record,
one procedure works for any number of stacks:

```
-- Lesson 7: a fixed-size stack in a record that refuses to overflow (result: 36).
const STACK_MAX: u64 = 8

record Stack
    items : [u64; STACK_MAX]
    count : u64
end

static st : Stack

-- Pushes v; false when the stack is full.
proc stack_push(s: @Stack, v: u64) -> bool in any
    if s.count == STACK_MAX then return false end
    s.items[s.count] <- v
    s.count <- s.count + 1
    return true
end

-- Pops the top value into out; false when the stack is empty.
proc stack_pop(s: @Stack, out: @u64) -> bool in any
    if s.count == 0 then return false end
    s.count <- s.count - 1
    out^ <- s.items[s.count]
    return true
end

proc kmain(u: u64) -> u64 in boot
    for v in 1 .. 9 do
        if not stack_push(&st, v) then return 100 end
    end
    if stack_push(&st, 9) then return 101 end
    var top: u64 = 0
    var total: u64 = 0
    if not stack_pop(&st, &top) or top != 8 then return 102 end
    total <- top
    while stack_pop(&st, &top) do
        total <- total + top
    end
    if st.count != 0 then return 103 end
    return total
end
```

`stack_push` returns `false` instead of writing past the end, and
`stack_pop` returns `false` on an empty stack and hands the value out
through a pointer. This is the kernel's style: a table is a static array
with a count, and running out of room is reported, never silently
overwritten. The loop `while stack_pop(&st, &top) do` uses the `bool`
result as its condition.

## A ring buffer

A ring buffer is a queue in a fixed array: new bytes go in behind the
newest, old bytes come out at the front, and both positions wrap around the
end of the array. The kernel's network stack keeps received TCP data in
such a ring.

```
-- Lesson 7: a ring buffer of bytes whose positions wrap around the end of the array (result: 2345).
const RING_SIZE: u64 = 4

record Ring
    data  : [u8; RING_SIZE]
    head  : u64       -- position of the oldest byte
    count : u64       -- number of bytes stored
end

static ring : Ring

-- Appends c behind the newest byte; false when the ring is full.
proc ring_put(r: @Ring, c: u8) -> bool in any
    if r.count == RING_SIZE then return false end
    r.data[(r.head + r.count) % RING_SIZE] <- c
    r.count <- r.count + 1
    return true
end

-- Removes the oldest byte into out; false when the ring is empty.
proc ring_get(r: @Ring, out: @u8) -> bool in any
    if r.count == 0 then return false end
    out^ <- r.data[r.head]
    r.head <- (r.head + 1) % RING_SIZE
    r.count <- r.count - 1
    return true
end

proc kmain(u: u64) -> u64 in boot
    r = &ring
    var c: u8 = 0
    if not ring_put(r, 1) or not ring_put(r, 2) or not ring_put(r, 3) then return 100 end
    if not ring_get(r, &c) or c != 1 then return 101 end
    if not ring_put(r, 4) or not ring_put(r, 5) then return 102 end
    if ring_put(r, 6) then return 103 end
    var digits: u64 = 0
    while ring_get(r, &c) do
        digits <- digits * 10 + c as u64
    end
    return digits
end
```

The ring holds 4 bytes. After 1, 2, 3 are put in and 1 is taken out, 4 and
5 fit – 5 lands in `data[0]`, because `(1 + 3) % 4` is 0 – and 6 does not.
The remaining bytes come out as 2, 3, 4, 5, and the result reads them as
the decimal number 2345.

## What to try

- Change `data` in `07-arrays.tmxl` so that the largest value comes first;
  `max_index` returns 0.
- Push 8 values onto the stack and pop 9 times; the ninth `stack_pop`
  returns `false`.
- Make the ring hold 8 bytes by changing `RING_SIZE` alone (the array
  length in the record follows it), and find the line of `kmain` whose
  expectation no longer holds.

## Exercises

**7.1** Write `reverse(p: @u64, n: u64)` that reverses `n` values in place,
apply it to the static array `[1, 2, 3, 4, 5]` and return the elements read
as one decimal number. Expected result: 54321.

**7.2** Sort the static array `[9, 4, 7, 1, 8, 2, 6, 3]` with insertion sort
(take each element and move it left past every larger one) and return the
elements read as one decimal number. Expected result: 12346789.

**7.3** Use a stack of bytes to check brackets: `balanced(s: str) -> bool`
is true when every `(`, `[` and `{` in `s` is closed by the matching bracket
in the right order; other bytes are ignored. Return how many of
`"(a[b]{c})"`, `"([)]"`, `"(("` and `""` are balanced. Expected result: 2.

Solutions: [appendix](appendix-solutions.md#lesson-7).

See also: [types.md](../language/types.md#arrays) ·
[declarations.md](../language/declarations.md#static) ·
[style.md](../language/style.md#memory-static-buffers)
