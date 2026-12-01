# Lesson 18 – Bounds

**Goal:** see how an index into an array stays inside it: what the
compiler proves on its own, the check it adds where it cannot, the line a
failed check prints, and how to write an index the compiler proves.

Reminder: lesson 7 declared arrays and showed that a constant index past
the end is a compile error; lesson 15 showed the sandbox of `run`, which
keeps every access inside the program's memory but not inside its array.
Index checks arrived with milestone M42 (ADR 0057): the seed `tamxlc`
has them, and on TamXOs the programs need a kernel built from M42
sources.

## The check

A computed index into an array is checked when the program runs:

```
-- Lesson 18: a table of squares filled by a loop the compiler proves and read at a number from outside, which it checks (result: 49).
const SIZE: u64 = 10
static squares : [u64; SIZE]

proc fill() in any
    for i in 0 .. SIZE do
        squares[i] <- i * i
    end
end

proc square(n: u64) -> u64 in any
    return squares[n]
end

proc kmain(u: u64) -> u64 in boot
    fill()
    return square(7)
end
```

The result is 7 × 7 = 49. Now ask for `square(12)`:

```
error: fault: index 12 out of range 10 at 18-squares.tmxl:12
```

The program ends at the first index that does not fit, and the line says
which index, how long the array is, and where: the file and the line of
`squares[n]`. On TamXOs `run 18-squares.tmxl` prints the same line in
place of `result:`, and a program started with `start` ends with it in
its `log`; `ps` shows `index`. Nothing is written past the array – before
M42 `square(12)` read whatever static lay behind `squares`.

- An index of `-1` in a signed type is a very large number for the
  check: it fails the same way.
- A pointer has no length, so `p[i]` with `p: @u64` stays unchecked, and
  so does `s.bytes[i]` of a `str` (lesson 5). Under `run` the sandbox of
  lesson 15 still keeps such an access inside the program's memory.

## What the compiler proves

The check costs two instructions, and where the compiler can see that an
index fits, it leaves them out. It proves an index in four cases.

**A `for` counter over the array's range.** In `fill`, `i` runs from 0
to `SIZE - 1`: the loop ends at a constant that is not larger than the
array, and the counter cannot be negative. `squares[i]` needs no check.
An end that is a variable, a constant larger than the array, or `i + 1`
instead of `i` gets the check again.

**A narrow type.** A `u8` is never above 255, so it fits any array of
256 or more:

```
-- Lesson 18: counts the bytes of a text in a table of 256, indexed by the byte itself, which the compiler proves (result: 3021).
static seen : [u64; 256]

proc count(s: str) in any
    for i in 0 .. s.len do
        b = s.bytes[i]
        seen[b] <- seen[b] + 1
    end
end

proc kmain(u: u64) -> u64 in boot
    count("hello world")
    return seen[108] * 1000 + seen[111] * 10 + seen[32]
end
```

"hello world" has three `l` (108), two `o` (111) and one space (32):
3021. `b` is a `u8`, and both `seen[b]` go without a check. The loop
over `s.len` has a variable end; it reads `s.bytes[i]`, which has no
bound anyway.

**A mask or a remainder.** `x & 7` is at most 7, `x % 8` too:

```
-- Lesson 18: a ring of eight values that keeps the newest, indexed through a mask the compiler proves (result: 680).
const RING: u64 = 8
static ring : [u64; RING]
static count : u64

proc put(v: u64) in any
    ring[count & (RING - 1)] <- v
    count <- count + 1
end

proc sum() -> u64 in any
    var s: u64 = 0
    for i in 0 .. RING do s <- s + ring[i] end
    return s
end

proc kmain(u: u64) -> u64 in boot
    for k in 1 .. 13 do put(k * 10) end
    return sum()
end
```

Twelve values go in, the ring keeps the last eight, 50 to 120: 680. The
mask `RING - 1` is a constant below 8, so `ring[...]` is proven; the
mask needs an unsigned value and works as a remainder only for a power
of two. `count % RING` would be proven as well, for any `RING`.

**A constant.** `squares[3]` is checked when compiling, as in lesson 7.

`tamxlc build` tells how many indexes of a whole kernel it checks and
how many it proves:

```
checker: 2313 index checks, 378 indexes proven in range
```

The proofs look at the index alone. `square(n)` cannot know that every
caller passes a small `n`, and a value computed two lines earlier is just
a value – the compiler follows no assignments.

## The end of an array

`&a[i]` is an address, not an access. It may also take `i` equal to the
length: the address just past the last element is the end of a range,
as in `mem.set(&buf[n], 0, 16 - n)` for an `n` from 0 to 16, which
clears the tail of `buf` and nothing when `n` is 16. A load, a store or
`&a[i].field` still needs `i` below the length.

## What to try

- Change `square(7)` to `square(10)`: 10 is the first index that does
  not fit an array of 10.
- In `18-ring.tmxl`, write `count % RING` instead of the mask: proven as
  well, and the result stays 680. Make `RING` 6: the mask `RING - 1`, 5,
  now gives the wrong slots and 380, the remainder the last six values
  and 570. Both stay in the array; only one is right.
- Write `for i in 0 .. SIZE + 1` in `fill`: the loop's end is larger
  than the array, and the eleventh round fails with `index 10 out of
  range 10`.
- On TamXOs, `start` the failing program and read `ps` and `log <id>`.

## Exercises

1. This program sums the marks of ten pupils, but it does not run. Save it
   as `18-marks.tmxl`, run it, and fix it with the help of the line it
   prints. Expected result: 45.

   ```
   const N: u64 = 10
   static marks : [u64; N]

   proc kmain(u: u64) -> u64 in boot
       var i: u64 = 0
       while i <= N do
           marks[i] <- i
           i <- i + 1
       end
       var s: u64 = 0
       for k in 0 .. N do s <- s + marks[k] end
       return s
   end
   ```

2. Count the keys 0 to 99 in a table of sixteen buckets, a key in the
   bucket of its value modulo 16, and return the count in bucket 3, with
   an index the compiler proves. Expected result: 7.
3. Count the different bytes of the text `"Programs keep their bounds"`
   with a table of 256 `bool`, indexed by each byte, and return how many
   entries are set. Expected result: 18.

Solutions: [appendix](appendix-solutions.md#lesson-18).

See also: [checker.md](../language/checker.md#constants-layouts-and-initializers) ·
[codegen.md](../language/codegen.md#index-checks) ·
[tooling.md](../language/tooling.md#the-compiler-on-tamxos) ·
`docs/decisions/0057-index-checks.md` · `docs/kernel/m42-design.md`
