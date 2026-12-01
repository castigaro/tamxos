# Lesson 6 – Records and pointers

**Goal:** group data in records, reach it through pointers, return several
values through out-parameters, and understand why a TamXL pointer type
names the *space* its target lives in.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1). Statics are global variables (lesson 3).

## Records

A record lists named fields:

```
-- Lesson 6: records in statics and locals, fields through pointers, procedures that take @R (result: 750).
record Rect
    x : u32
    y : u32
    w : u32
    h : u32
end

static screen : Rect

proc rect_area(r: @Rect) -> u64 in any
    return r.w as u64 * r.h as u64
end

proc rect_move(r: @Rect, dx: u32, dy: u32) in any
    r.x <- r.x + dx
    r.y <- r.y + dy
end

proc rect_contains(r: @Rect, px: u32, py: u32) -> bool in any
    return px >= r.x and px < r.x + r.w and py >= r.y and py < r.y + r.h
end

proc kmain(u: u64) -> u64 in boot
    screen.w <- 640
    screen.h <- 480
    if rect_area(&screen) != 307200 then return 1 end
    var win: Rect                 -- a local record starts zeroed
    win.w <- 30
    win.h <- 20
    rect_move(&win, 100, 50)      -- &win is a frame@Rect, handed to a @Rect parameter
    if not rect_contains(&win, 110, 60) then return 2 end
    if rect_contains(&win, 99, 60) then return 3 end
    return rect_area(&win) + win.x as u64 + win.y as u64
end
```

- Fields are laid out in order without padding: `x` at offset 0, `y` at 4,
  `w` at 8, `h` at 12; the record is 16 bytes. Lesson 8 shows `align`.
- Records are never values. They live in statics (`screen`), in locals
  declared with a record type (`var win: Rect`, zero-filled) or behind
  pointers. A record cannot be passed, returned, bound with `=` or assigned
  as a whole (`records and arrays cannot be assigned as a whole`).
- Procedures take a pointer to the record, `r: @Rect`, and reach the fields
  with the same dot: `r.w`. On a record place it is `screen.w` or `win.w`.
- The fields are `u32`, so `r.w as u64 * r.h as u64` widens before
  multiplying – 640 × 480 would still fit a `u32`, but the habit avoids
  wrapping where it would not.

## Pointers

`@T` is a pointer to a `T` in ordinary memory. The operations:

| Expression | Meaning |
| --- | --- |
| `&place` | the address of a local, parameter, static, field, element or dereference |
| `p^` | the value `p` points to; `p^ <- v` stores through it |
| `p.f` | field `f` of the record `p` points to |
| `p[i]` | the element `i` places after `p^` (scaled by the element size) |
| `0` | the null pointer, the only integer that becomes a pointer in a procedure |
| `p == q`, `p != q` | comparison of two pointers of the same type |

There is no pointer arithmetic with `+` and no conversion between pointers
and integers with `as`. Out-parameters are the usual way to return more
than one value: the caller passes the address of its variable, the callee
stores through it.

```
-- Lesson 6: pointers to locals and statics, out-parameters, the null pointer and frame@ (result: 4722).
static counter : u64

proc swap(a: @u64, b: @u64) in any
    t = a^
    a^ <- b^
    b^ <- t
end

-- Divides a by b and writes quotient and remainder through out-parameters; false when b is 0.
proc divmod(a: u64, b: u64, q: @u64, r: @u64) -> bool in any
    if b == 0 then return false end
    q^ <- a / b
    r^ <- a % b
    return true
end

-- Adds one to the target; the null pointer 0 is ignored.
proc bump(p: @u64) in any
    if p == 0 then return end
    p^ <- p^ + 1
end

proc kmain(u: u64) -> u64 in boot
    var x: u64 = 1
    var y: u64 = 2
    swap(&x, &y)
    if x != 2 or y != 1 then return 1 end
    var q: u64 = 0
    var r: u64 = 0
    if not divmod(47, 10, &q, &r) then return 2 end
    if divmod(1, 0, &q, &r) then return 3 end
    bump(&counter)                -- &counter is a plain @u64: counter is a static
    bump(0)
    p = &x                        -- a frame@u64: usable here, never stored in a static
    p^ <- p^ * 10
    return q * 1000 + r * 100 + x + y + counter
end
```

## frame@: pointers to locals

`&x` of a local or a parameter has the type `frame@u64`, not `@u64`. Such a
pointer is valid only while the procedure runs, and the checker keeps it
inside: it may be bound (`p = &x`), dereferenced, indexed and passed to a
`@T` parameter (`swap(&x, &y)`), but it cannot be stored in a static, in a
field or through another pointer, and it cannot be returned. Returning
`&x` is `a frame@ pointer to a local cannot be returned`. `&counter` of the
static `counter` is a plain `@u64` and may go anywhere.

`tamxlc build` and the shell's `check` and `build` print how many `frame@`
pointers were handed to `@T` parameters, so the use of this escape stays
visible from build to build.

## Spaces: why port@ and mmio@ exist

The part before `@` is the pointer's *space*. `@T` is short for `mem@T`.
The space says where the bytes live, and therefore which machine code an
access becomes:

| Type | Space | Access |
| --- | --- | --- |
| `@T` = `mem@T` | RAM | ordinary loads and stores |
| `frame@T` | locals and parameters | like `mem@`, but may not leave the procedure |
| `port@T` | x86 I/O ports | `in` and `out` instructions with the width of `T` |
| `mmio@T` | device registers in memory | every access emitted once, in source order |
| `phys@T` | physical addresses | no access at all until mapped and converted |

The syntax is the same for all of them – `com1[5]`, `fb[i] <- rgb` – and
the space chooses the instruction. Because the space is part of the type, a
port number can never be used as a RAM address by accident: an `mmio@u32` is
not a `@u32`, and no pointer is an integer.

```
-- Lesson 6: pointer types of the port and mmio spaces, declared but never used by this host program (result: 0).
const LSR_THR_EMPTY: u8 = 0x20

static com1 : port@u8 = 0x3F8        -- I/O port base of the first serial port
static fb : mmio@u32                 -- device memory; set at run time in the kernel

-- Writes one byte to the serial port: com1[5] becomes an in instruction, com1[0] an out instruction.
proc serial_putc(c: u8) in any
    while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
    com1[0] <- c
end

-- Sets one pixel: every mmio@ access is emitted once and in order.
proc fb_plot(stride: u64, x: u64, y: u64, rgb: u32) in any
    fb[y * stride + x] <- rgb
end

proc kmain(u: u64) -> u64 in boot
    return 0
end
```

This program compiles and returns 0, but `kmain` calls neither procedure.
A program run by `tamxlc run` or by the shell's `run` must never touch
hardware: on the developer machine `in` and `out` fault in a normal
process, and on TamXOs the program would talk to the real devices of the
running kernel. The kernel's drivers use these spaces; programs and tests
replace the hardware with RAM (lesson 9).

## trust

`trust T expr` reinterprets a word as another pointer or integer type: from
a number to a pointer, from a pointer to a number, or from one space to
another. It is the only way across, it is never needed for ordinary code,
and the compiler counts every use – the `checked:` line ends with
`N trust casts`. Keep it at the edge where an address enters the typed
world, such as a packet buffer that is viewed as a header (lesson 8), and
nowhere else.

## What to try

- Declare `static keep : @u64` and write `keep <- &x` in `kmain` of
  `06-pointers.tmxl`. Read the message.
- Let `divmod` accept the null pointer for `r` when the caller does not
  want the remainder: store through `r` only when `r != 0`.
- Add a field `color : u8` to `Rect`; the program still returns 750.

## Exercises

**6.1** Declare `record Time` with `u8` fields `h`, `m` and `s`, a static
`now : Time`, `time_seconds(t: @Time) -> u64` and
`time_add(t: @Time, secs: u64)`, which wraps around midnight. Set `now` to
23:59:30, add 45 seconds and return `time_seconds(&now)`. Expected result:
15.

**6.2** Write `min_max3(a: u64, b: u64, c: u64, lo: @u64, hi: @u64)` that
stores the smallest and the largest value through the two out-parameters.
Call it with 42, 7 and 19 and return `hi * 100 + lo`. Expected result: 4207.

**6.3** Declare `record Node` with `value : u64` and `next : @Node`, three
static nodes with the values 10, 20 and 30, and link them at run time. Walk
the list from the first node until the null pointer and return the sum of
the values plus the number of nodes. Expected result: 63.

Solutions: [appendix](appendix-solutions.md#lesson-6).

See also: [types.md](../language/types.md#pointers-and-spaces) ·
[types.md](../language/types.md#records) ·
[expressions.md](../language/expressions.md#places-access-and-the-address-operator) ·
[expressions.md](../language/expressions.md#trust)
