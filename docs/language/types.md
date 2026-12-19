# Types

Every TamXL value is one 64-bit machine word. Types decide how many bytes a
load or a store moves, whether a load sign-extends, which operators apply
and what the checker allows. Three labels sit on top of this conventional
core: the **space** of a pointer (where its bytes live), the **context**
of a procedure (when it may run) and the **secret** label of a value
(whether the time the code takes may depend on it). Arenas join the first
two: an arena is a space, and its **lifetime** is a context. This page
lists every type; the rules that use them are in [checker.md](checker.md)
and the machine code in [codegen.md](codegen.md).

## Overview

| Type | Size in memory | Value type | Notes |
| --- | --- | --- | --- |
| `u8` `u16` `u32` `u64` | 1, 2, 4, 8 | yes | unsigned integers |
| `i8` `i16` `i32` `i64` | 1, 2, 4, 8 | yes | signed integers (two's complement) |
| `f32` `f64` | 4, 8 | yes | IEEE 754 binary32 and binary64 (ADR 0111); only in programs |
| named type `N` | that of its base | yes | `type N = u64` or `type N = f64`: a type that does not mix with its base |
| `bool` | 1 | yes | `false` = 0, `true` = 1 |
| `u16be` `u32be` | 2, 4 | no | big-endian storage, read and written as `u16`/`u32` |
| `secret T` | that of `T` | yes | an integer or `bool` that must not steer branches, indices or divisions |
| `space@T` | 8 | yes | pointer into a space, see below |
| `A@T` | 8 | yes | pointer into the arena `A`, see [Arenas and lifetimes](#arenas-and-lifetimes) |
| `secret@T` | 8 | yes | pointer to `secret T` elements in RAM, the same as `@secret T` |
| `str` | 8 | yes | pointer to a length-prefixed byte block |
| `proc(...) -> R in ctx` | 8 | yes | address of a procedure |
| record `R` | sum of its fields | no | lives in memory only |
| union `U` | 8, or 16 when a case has a payload | no | a tag and one payload; lives in memory only |
| `[T; N]` | `N * sizeof(T)` | no | lives in memory only |

**Value types** can be held in a local, passed as an argument, returned,
compared and used in expressions. Records, unions, arrays and the
big-endian types exist only in memory (statics, locals of such a type, the
targets of pointers) and are reached through places such as `r.f`, `a[i]`
or `p^`.

There is no `void` type to write: a procedure without `-> T` returns
nothing, and using such a call as a value is the error "a value is
needed here, found unit".

## Integers

- A value of an integer type is kept normalized in its 64-bit word: `u8`,
  `u16` and `u32` are zero-extended, `i8`, `i16` and `i32` are
  sign-extended, `u64` and `i64` use all bits.
- Arithmetic is done in 64 bits and the result is normalized to the operand
  type, so every operation wraps: `200 + 100` as `u8` is 44.
- Both operands of an arithmetic, bitwise or comparison operator must have
  the same type; there are no implicit widenings. Convert with `as`
  ([expressions.md](expressions.md#conversions-with-as)). Shifts are the
  exception: the shift count may have any integer type.
- For `i8`, `i16`, `i32` and `i64`, comparisons, `/`, `%` and `>>` are
  signed; for the unsigned types they are unsigned.
- Literals have no type of their own; they take the type the context
  expects and must fit it ("literal 300 does not fit u8"). Without an
  expected type a literal is a `u64`.
- `i8` holds -128 to 127 and `i16` -32768 to 32767 (M107, ADR 0157).
  They take part in everything `i32` does: named types, `secret`, fields,
  arrays, statics, union payloads, pointer targets other than `port@`,
  `for` counters and `match`. An `i8` or `i16` index is checked, since
  it may be negative.

## Floating point

`f64` and `f32` (M80, ADR 0111) are the IEEE 754 binary64 and binary32
formats.

- A value is kept as its bit pattern in its 64-bit word: `f64` uses all
  64 bits, `f32` the low 32 with zeros above. Loads and stores move 8 and
  4 bytes; both are value types and may stand in records, arrays, statics
  and behind pointers.
- `+`, `-`, `*` and `/` round to nearest-even in the operand's format: an
  `f32` operation rounds to `f32` at once, never through `f64`.
  Subnormals, signed zeros, infinities and NaNs behave as IEEE 754
  specifies; an invalid operation such as `0.0 / 0.0` gives the
  processor's default NaN, and a NaN operand passes through, quieted.
- Comparisons follow IEEE 754: a NaN is unequal to everything, itself
  included, so `x != x` is true for a NaN and every ordered comparison
  with it is false; `-0.0 == 0.0`.
- Both operands must have the same type; `f32` and `f64` do not mix, and
  neither does an integer, so `x + 1.0` or `x * 2` (a literal) but
  `x + n as f64` for an integer `n`.
- There is no `%`, no bitwise operator and no shift on floating point,
  and a floating-point value is no index, no `for` counter and no
  `atomic` word. The remainder is `math_fmod` of
  [`lib/math.tmxl`](../../lib/math.tmxl).
- `float.sqrt`, `float.bits`, `float.from_bits` and the flags and the
  rounding mode of MXCSR are intrinsics ([intrinsics.md](intrinsics.md#float)).
- A kernel build from a manifest refuses floating point ("floating point
  is only for programs"), so the kernel and its interrupt entries never
  touch the SSE registers; every program may use it, also in the
  restricted mode of `run` and `start`. The kernel keeps an FXSAVE area
  per process and thread, so each keeps its own registers and rounding
  mode ([docs/kernel/m80-design.md](../kernel/m80-design.md)).
- `secret` does not apply: floating-point instructions take longer for
  some operands, so a secret value would leak its time.

```
type Meter = f64

proc hypot(x: Meter, y: Meter) -> Meter in any
    return float.sqrt(x as f64 * x as f64 + y as f64 * y as f64) as Meter
end
```

## Named integer types

`type BlobIndex = u64` declares a distinct integer type (ADR 0015). It
has the width and signedness of its base type and compiles to the same
code, but it is a type of its own: a `u64` is not a `BlobIndex`, and a
`BlobIndex` is neither a `u64` nor a `ProcIndex` declared over `u64` as
well. The distinction is enforced where typed values meet (parameters,
results, fields, elements, operands); indexing an array accepts any
integer, because arrays carry no index type.

```
type BlobIndex = u64
type ProcIndex = u64

static blob_lens : [u64; 64]

proc blob_len(b: BlobIndex) -> u64 in any
    return blob_lens[b]                -- a named type indexes like any integer
end

proc demo(p: ProcIndex, b: BlobIndex) -> u64 in any
    next = b + 1                       -- the literal adapts: next is a BlobIndex
    -- blob_len(p) is "expected BlobIndex, found ProcIndex"
    return blob_len(next) + blob_len(p as BlobIndex)
end
```

- The base is one of `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32` and
  `i64`, or `f32` or `f64` for a named floating-point type
  ([declarations.md](declarations.md#type)).
- Operators work between two values of the same named type and between a
  named value and a literal; arithmetic, bitwise and shift results keep
  the named type, comparisons give `bool`. A named value and a value of
  its base type do not mix ("+ needs two integers of the same type, found
  BlobIndex and u64", "expected u64, found BlobIndex").
- `as` converts between a named type and any integer type in both
  directions, `trust` likewise; both normalize to the base type.
- Literals take a named type where it is expected and must fit its base
  type ("literal 300 does not fit u8" for a type over `u8`).
- A named type may stand wherever an integer type may: fields, array
  elements, statics with initializers, parameters, results, constants
  (a constant of a named type is still an integer constant, so it may be
  an array length), union payloads, pointer targets and `secret BlobIndex`.
  A named value may be an index, a shift amount and a `for` counter.
- Messages print the name; `sizeof(BlobIndex)` is `sizeof(u64)`.

The code generator sees only the base type, so a program compiles to the
same bytes as the same program with every named type replaced by its base.

A named type may also stand over `f32` or `f64` (`type Meter = f64`); it
then follows the rules of [floating point](#floating-point) and does not
mix with its base or another named type.

## bool

`bool` occupies one byte and holds 0 or 1. Conditions of `if`, `elif` and
`while` must be `bool`; integers are not truth values (`if n then` is
"condition must be bool, found u64"; write `if n != 0 then`). `bool`
supports `and`, `or`, `not`, `==` and `!=`; `b as u64` gives 0 or 1. There is
no conversion from an integer to `bool` other than a comparison.

## Pointers and spaces

A pointer type is written `space@T`; `@T` is short for `mem@T`. The space is
part of the type: pointers of different spaces never convert into each
other or into integers, except through `trust`
([expressions.md](expressions.md#trust)), which the compiler counts.

| Space | Meaning | Access |
| --- | --- | --- |
| `mem` | ordinary RAM | `p^`, `p[i]`, `p.f` load and store with the width of the target type |
| `port` | an x86 I/O port number | `p[i]` and `p^` become `in`/`out` on port `p + i * sizeof(T)`; `T` must be `u8`, `u16` or `u32` |
| `mmio` | memory-mapped device registers | like `mem`; every access in the source is emitted exactly once and in source order |
| `phys` | a physical address | cannot be dereferenced, indexed or used for fields; map it and convert with `trust` |
| `frame` | the address of a local or parameter | like `mem` inside the procedure, but it may not leave the frame (below) |
| `guest` | an address in the memory of a guest of the hypervisor | no access at all; `&p.f` and `&p[i]` give addresses that a procedure reads once ([below](#guest-pointers)) |
| an arena name | an element of that arena | like `mem`, in procedures of the arena's lifetime ([below](#arenas-and-lifetimes)) |

```
static com1 : port@u8 = 0x3F8          -- arch/x86/uart.tmxl: COM1 base port

proc serial_putc(c: u8) in any
    while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end   -- in al, dx on 0x3FD
    com1[0] <- c                                            -- out dx, al on 0x3F8
end
```

```
static fb_base : mmio@u32                                      -- fb.tmxl
fb_init_raw(trust mmio@u32 info.fb_addr, info.fb_pitch, info.fb_width, info.fb_height)
fb_base[y * fb_stride + x] <- rgb
```

Indexing a `port@` pointer is scaled by the element size like every other
pointer: for `vio16 : port@u16`, `vio16[6]` is port `base + 12`. The seed
emits no optimizer, so in practice every memory access is emitted once and
in order; `mmio@` states that this must stay so for device memory.

Operations on pointers:

| Expression | Type | Meaning |
| --- | --- | --- |
| `p^` | `T` | the value `p` points to |
| `p[i]` | `T` | the element at `p + i * sizeof(T)`; `i` may be any integer type |
| `p.f` | type of `f` | field `f` of the record `p` points to (no `^` needed) |
| `&place` | `space@T` | address of a place; the space comes from the place |
| `p == q`, `p != q` | `bool` | only for two pointers of the same type |
| `0` | any pointer type | the null pointer; the only integer literal that becomes a pointer inside a procedure |

There is no pointer arithmetic with `+`; `&p[i]` computes an element
address, and `trust` converts to and from `u64` where address arithmetic is
needed. Pointer indexing is never bounds-checked by the checker; programs
started with `run` are checked against their memory at run time
([codegen.md](codegen.md#sandbox-checks)).

### frame@ pointers

`&x` of a local or a parameter has the type `frame@T`. Such a pointer can be
bound with `=`, held in a `var` local (declared `frame@T` or inferred),
dereferenced and indexed like `@T`, and passed where a `@T` parameter is
expected; the compiler counts these hand-overs, and `tamxlc build` and the
shell commands `check` and `build` print the count. It cannot be stored into a static, into a record field or through
another pointer, and it cannot be returned. `trust @T &x` is the explicit
escape. `&` of a static, of a field reached through a pointer or of an
element of a static array keeps the space of that place, usually `@T`.

```
proc first(p: @u8) -> u8 in any
    return p^
end

proc sum_two() -> u8 in any
    var buf: [u8; 4]
    buf[1] <- 7
    q = &buf[1]                   -- frame@u8
    return first(q) + first(&buf[0])
end
```

`frame@T` may also be written in the type of a local or a parameter.

### guest@ pointers

`guest@T` is the address of a `T` in the memory of a guest of the
hypervisor (ADR 0088), not an address of this kernel: nothing loads or
stores through it. `p^`, `p.f`, `p[i]` and a store through it are
"guest@ addresses cannot be dereferenced; read them through a
procedure". What is allowed is the address of a field or an element,
`&d.addr`, `&t[i]`, `&r.ring[k]`, of type `guest@F`, handed to a
procedure that copies the value out once (the kernel's
`guestmem.tmxl`: `gm_rd64(g, &d.addr, &v)`, `gm_copy_in(g, b, &buf[0],
n)`), which converts it with `trust` for the walk of the guest's page
tables.

A `guest@` binding is used once. Every occurrence of its name (as an
argument, in `trust`, bound to another name) uses it whole; `&p.f`
uses the field `f`, `&p[2]` the element 2, `&p[k]` with any other index
every element; a second use of the same place, or of a place inside a
used one, is "guest@ pointer 'd' was already used; a place in the guest
is read once". Distinct fields and distinct constant indexes are
distinct places; the operands of `==` and `!=` use nothing. So a value
is read from the guest once and used as a copy afterwards: the classic
double fetch, a descriptor checked and then read again for the transfer
while the guest changes it in between, is a compile error.

A use inside a loop entered after the binding is "guest@ pointer 'd' is
used in a loop it was bound outside; bind it in the loop or index it
with the loop's counter", unless a `for` counter of every such loop
indexes the path: `&t[i]` inside `for i in 0 .. n do` reads each element
once. A `var` binding assigned anew starts fresh, so a chain is walked
with one `var d: guest@Desc` bound anew per descriptor.

```
record Desc
    addr : u64
    len : u32
    flags : u16
    next : u16
end

proc rd64(p: guest@u64, v: @u64) -> bool in any    -- the one reader of a u64
    h = trust @u64 p                                -- the kernel walks the guest's pages here
    v^ <- h^
    return true
end

proc sum(t: guest@Desc, n: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. n do
        var a: u64 = 0
        if rd64(&t[i].addr, &a) then s <- s + a end  -- element i, once per round
    end
    return s
end
```

`guest@` pointers live only in locals and parameters: not in statics,
record fields, union payloads, constants or arrays, not behind another
pointer ("guest@ pointers live only in locals and parameters"), not
returned ("a guest@ pointer cannot be returned"), not stored outside a
local ("a guest@ pointer cannot be stored outside a local; bind it with
= or pass it as an argument"); `&p` of one is "the address of a guest@
pointer cannot be taken"; `mem.copy` and `sys.call` do not take one; a
run program may not name the space ("guest@ is not allowed in a run
program"). A `guest@` pointer is made only by `trust guest@T` from a
`u64` (counted like every `trust`) or arrives as a parameter. The code
generator treats it as an address like `mem@`; the rules live in the
checker alone ([checker.md](checker.md#guest-reads)).

## str

`str` is a pointer to a built-in record that lives in read-only data:

```
record str          -- built in; not declarable
    len   : u64
    bytes : [u8; 0]  -- len bytes follow
end
```

- `s.len` is the length in bytes, `s.bytes[i]` the byte at `i` (no bounds
  check). `s[i]` is the error "index the bytes of a str with s.bytes[i]".
- `&s.bytes[0]` is a `@u8` to the first byte, the usual way to pass string
  data to procedures that take a pointer and a length.
- The data is not NUL-terminated.
- `str` values come from string literals, `embed`, and `str` constants and
  statics. `trust` cannot produce a `str`, but `trust @u8 s` turns one into
  a plain pointer (to the length word).
- `==` and `!=` compare the pointers, not the bytes. Two literals with the
  same text are two different blocks.
- The checker does not stop a store into `s.bytes[i]`; string data is meant
  to be read only.

```
proc serial_puts(s: str) in any          -- serial.tmxl
    for i in 0 .. s.len do
        serial_putc(s.bytes[i])
    end
end
```

## Records

A record lists named fields in declaration order. There is no implicit
padding: each field starts where the previous one ends, unless `align N`
before it moves it to the next multiple of `N` (a power of two). The size of
the record is the end of its last field; there is no tail padding.

```
record GdtPointer          -- gdt.tmxl: the 10-byte operand of lgdt
    limit : u16            -- offset 0
    base  : u64            -- offset 2
end
```

```
record Header
    tag : u8               -- offset 0
    align 8
    length : u64           -- offset 8
    flags : u16            -- offset 16; size 18
end
```

Fields may have any type with a size: integers, `bool`, the big-endian
types, pointers, `str`, procedure types, other records (embedded by value)
and arrays. A record may not contain itself, directly or through other
records ("record 'A' contains itself").

Records are never values. They live in statics, in locals declared with a
record type (zero-initialized on the stack) or behind pointers. A record
cannot be passed, returned, bound with `=`, assigned as a whole or given an
initializer; procedures take `@R`. Fields of a record place are reached
directly (`gdtr.limit`, `rs[1].v[2]`), fields through a pointer with the
same dot (`d.bus` for `d: @PciDevice`).

## Unions

A union is a tagged union: a value that holds exactly one of several named
cases, each with an optional payload (ADR 0014).

```
union Shape
    Circle : u64          -- tag 0, payload u64
    Rect   : @Pair        -- tag 1, payload a pointer
    Empty                 -- tag 2, no payload
end
```

- Layout: the tag, a `u64` holding the case's index in declaration order,
  at offset 0, and the payload at offset 8. The size is 8 when no case has
  a payload and 16 otherwise; a payload always occupies a whole word.
- Payloads are value types: integers, `bool`, pointers, `str`, procedure
  types and `secret` values ("union payloads must be value types; use a
  pointer"). Larger data is reached through a pointer payload, so a union
  stays two words and cannot contain itself.
- Like a record, a union lives in memory only: in statics, in locals
  (zero-initialized, which is the first case with a zero payload), in
  record fields, array elements and pointer targets. It cannot be passed,
  returned, bound with `=`, compared, assigned as a whole or given an
  initializer; procedures take `@U`.
- A union place is written only with a union literal of its union,
  `shape <- Shape.Circle(5)`, which stores the payload and the tag; there
  is no partial write
  ([expressions.md](expressions.md#union-literals)).
- It is read only by `match`, which names the cases and binds the payload
  ([statements.md](statements.md#match)), by `s is Circle`, which tests
  the tag ([expressions.md](expressions.md#is)), and by
  `if s is Circle(r) then`, which tests the tag and binds the payload for
  the branch ([statements.md](statements.md#if)). `s.Circle` is "payloads
  are read with match".

`match` and `is` take a union place or a `@U`, `frame@U` or arena `A@U`
pointer, so a procedure that receives `p: @Shape` matches on `p`
directly.

## Arrays

`[T; N]` is `N` elements of type `T` stored back to back with a stride of
`sizeof(T)`. `N` is a compile-time constant (a literal, a constant or a
constant expression such as `TCP_RX_RING_SIZE`). Arrays live in memory
only: statics, locals (zero-initialized), record fields, pointer targets.

- `a[i]` indexes with any integer type. A constant index past the end is
  a compile error ("index N is out of range for [T; M]"); a computed index
  is not checked against the array, only against the run buffer in
  programs started with `run` (object bounds are deferred to slices).
- `&a[i]` is the address of an element; `&a[0]` is how an array is passed
  to a procedure that takes `@T`.
- Integer arrays in statics may have an initializer `[a, b, c]`; missing
  items are zero ([declarations.md](declarations.md#static)).
- Arrays cannot be assigned, compared or passed as values.

## Procedure types

`proc(T1, T2) -> R in ctx` is the type of a procedure address; `-> R` and
`in ctx` are optional, and the context defaults to `any`. Naming a procedure
without calling it gives its value, and a value of procedure type is called
like a procedure:

```
proc tcp_random_unset() -> u32 in any          -- tcp.tmxl
    return 0
end

static tcp_random : proc() -> u32 = tcp_random_unset

-- net.tmxl later points the hook elsewhere: tcp_random <- net_random_u32
-- and tcp.tmxl calls it: iss = tcp_iss_next + tcp_random()
```

A procedure value fits a procedure type when the parameter and result types
are equal and its context is `any` or equal to the context in the type. An
`in any` procedure therefore fits every procedure type with the right
signature, while an `in irq` procedure only fits `proc(...) in irq`. A call
through a value follows the context rule with the context written in the
type. Procedure values cannot be converted with `trust`; `run.tmxl` patches a
procedure-typed static through `trust @u64 &run_entry` instead.

Record fields of procedure type serve as per-object hooks:
`s.write(&s.line[s.cmd_start], s.cmd_len)` in `shell.tmxl` calls the `write`
field of a `Shell`.

## Contexts

Every procedure has a context that says when it runs:

| Context | Meaning | Set by |
| --- | --- | --- |
| `boot` | single-threaded start-up code | `in boot`; `kmain` must be `in boot` |
| `irq` | interrupt handlers | every `handler`; `in irq` |
| `thread` | code outside start-up and interrupts; since M14 the kernel's path to the shell commands | `in thread` |
| `any` | code that is safe in every context | default when `in` is omitted |
| `core` | code on the other cores of the machine (M37, [below](#the-context-core)) | `in core` |
| `worker` | a program's threads (M51, [below](#the-context-worker)) | `in worker` |
| a domain `d` | a part that one core runs at a time (M53, [below](#domains)) | `in d`, for a domain declared by `domain d` |
| a lifetime `L` | code that works on the arenas of `L` | `in L`, for a lifetime declared by an arena ([below](#arenas-and-lifetimes)) |

The rule: a procedure may call procedures of its own context and `in any`
procedures. In addition, `boot` procedures may call `thread` procedures,
and `boot` and `thread` procedures may call the procedures of every
lifetime.

| Caller \ callee | `boot` | `irq` | `thread` | `any` | `core` | `worker` | `L` | domain `d` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `boot` | yes | no | yes | yes | no | no | yes | inside `enter d` |
| `irq` | no | yes | no | yes | no | no | no | no |
| `thread` | no | no | yes | yes | no | no | yes | inside `enter d` |
| `any` | no | no | no | yes | no | no | no | inside `enter d` |
| `core` | no | no | no | core-safe only | yes | no | no | inside `enter d` |
| `worker` | no | no | no | worker-safe only | no | yes | no | inside `enter d` |
| `L` | no | no | no | yes | no | no | yes; another lifetime: no | inside `enter d` |
| domain `d` | no | no | no | safe in `d` only | no | no | no | yes |

So library code that handlers use must be `in any`, and an `in any`
procedure can only call other `in any` procedures. Nothing reaches a
lifetime from `irq` or `any` code. The `cpu`, `mem` and `sys` intrinsics
carry no context and can be called from everywhere; the `arena`
intrinsics follow the rules of their lifetime.

### The context `core`

Since M37 the kernel runs programs on the machine's other cores, while
everything else stays with the first core (ADR 0052). Code that runs on
the other cores is `in core`, and the checker makes sure it touches only
what the first core shares with it:

- A static declared `in core` – `static core_slots : [Core; 8] in core`
  – may be used by `core` code; every other static is the first core's
  ("static 'procs' is not in core and cannot be used in context core").
  Code in every other context may use the `in core` statics too: they
  are the mailboxes between the cores.
- `core` code calls `core` procedures and **core-safe** `any`
  procedures. An `any` procedure is core-safe when it uses no static
  outside `in core`, calls through no procedure value, uses no `sys`
  intrinsic, is no `asm proc` whose body names a static or a procedure
  of the program, and calls only core-safe procedures. An `asm proc`
  whose body names neither is safe like an intrinsic, for `worker` and
  the domains too (M89a, ADR 0135). The
  checker works this out over the whole program after every body is
  checked, and names the first reason: "cannot call 'lapic_write'
  (context any) from context core: it calls through a procedure value".
- A call through a procedure value in `core` code needs a type `in core`
  ("a call through a procedure value in context core needs a procedure
  type in core"); a static of such a type that `core` code may use is
  written `static hook : proc(u64) in core in core`, the first `in` for
  the type and the second for the static.
- Nothing but `core` code calls `core` procedures; the cores reach them
  through their own entries, which are `asm proc`s.
- `sys.write` and `sys.call` cannot be used in `core` code.
- The restricted mode of `run` and `start` accepts neither `in core`
  statics nor `core` procedures.

The `cpu` and `mem` intrinsics and `trust` stay allowed in `core` code;
the context limits which data it reaches, not what it may do.

### The context `worker`

Since M51 a program may have threads that run at the same time on the
machine's cores (ADR 0066). A thread starts in a procedure `in worker`,
and the checker makes a race on a named static a compile error:

- A static declared `shared` – `static total : u64 shared` – is used
  only through its address, in every context: `atomic.add(&total, 1)`,
  `atomic.load(&a[i])`. Reading or writing it directly is "shared static
  'total' is used only through its address, as in atomic.add(&total,
  1)". A shared static cannot be a pointer.
- A static declared `guarded by` a lock – `static count : u64 guarded by
  m`, where `m` is a shared `u64` – is used only inside `locked m do ...
  end`, in every context ("static 'count' is guarded by 'm' and can only
  be used inside locked m"). Its type is free.
- `worker` code uses only statics that are shared or guarded ("static
  'plain' is neither shared nor guarded and cannot be used in context
  worker"); every other context may use them too.
- `worker` code calls `worker` procedures and **worker-safe** `any`
  procedures: those that use no static other than shared and guarded
  ones, call through no procedure value except one `in worker`, are no
  `asm proc` that names a static or a procedure, and call only
  worker-safe procedures. As for `core`, the
  checker works it out after every body and names the first reason:
  "cannot call 'touch' (context any) from context worker: it calls
  'deeper', which is not worker-safe". `sys` intrinsics are allowed.
- A call through a procedure value in `worker` code needs a type `in
  worker` or `in any`. Nothing but `worker` code calls `worker`
  procedures; a thread's entry is handed to the kernel as a value of
  type `proc(u64) -> u64 in worker` ([lib/thread.tmxl](../../lib/thread.tmxl)).

The rules cover statics, not pointers: data reached through a pointer
that two threads hold is the program's own business, as is a lock
taken twice in different orders. Run programs may use all of it.

### Domains

Since M53 a program may split its statics into domains (ADR 0069): a
domain runs on one core at a time, so its code needs no lock inside,
and the checker makes every way into it explicit.

- **Its statics** – `static files : u64 in fs` – are used only by code of
  the domain ("static 'files' is in domain fs and can only be used
  there; enter fs first"), and the domain's code uses no other plain
  static ("static 'plain' is not in domain fs and cannot be used
  there"). Shared statics through their address and guarded ones inside
  `locked` stay usable everywhere, and so do frozen ones, which nothing
  changes (M53b, [declarations.md](declarations.md#static)).
- **Its procedures** – `proc add_file() in fs` – are called only from
  the domain: from its own procedures, or inside `enter fs do ... end`
  ([statements.md](statements.md#enter)). Elsewhere it is "cannot call
  'add_file' (context fs) from context thread".
- **`any` procedures** carry what they reach: the domains whose statics
  they use, and the first core's statics, that is every plain static,
  `asm` procedures that name a static or a procedure, and calls through
  values. As for `core`, the checker
  spreads it from callee to caller after every body, over the calls made
  outside `enter`, and checks every call from another context: from a
  domain an `any` procedure may reach only that domain ("cannot call
  'mid' (context any) from domain net: it calls 'peek', which is not
  safe in net"), from elsewhere no domain ("cannot call 'peek' (context
  any) outside domain fs: it uses the static 'files'").
- **The order.** `domain net after fs` lets code of `net` enter `fs`;
  an `any` procedure that enters a domain carries that too ("cannot call
  'opens' (context any) from domain fs: it enters net, which does not
  come before fs"). Two cores therefore never wait for each other.
- **Values.** A call through a procedure value in a domain needs a type
  of that domain ("a call through a procedure value in domain fs needs a
  procedure type in fs"); an `any` procedure does not fit such a type,
  only one of the domain does, or `trust`
  ([expressions.md](expressions.md#trust)).
- `sys` intrinsics stay allowed, since services are safe from every
  thread; a program's threads keep shared state in a domain instead of
  a lock of their own.

As with `worker`, the rules cover statics by name, not data reached
through a pointer handed into a domain. The kernel's compiler is the
domain `compile` (M53), its file system with the disks the domain `fs`
(M53b), its network with the cards and TLS the domain `net` (M53c); its
desktop follows.

## Arenas and lifetimes

An arena is static storage for the elements of one type plus a fill
counter, and it belongs to a **lifetime** (ADR 0020).
`arena nodes : [Node; 64] in compile`
([declarations.md](declarations.md#arena)) declares the arena `nodes`
and, as the first arena that names it, the lifetime `compile`. A
lifetime has no declaration of its own: it is the set of arenas that
name it, and it is a context next to `boot`, `irq`, `thread` and `any`.
The program ends a lifetime's contents with `arena.reset`, not with a
block of the source, and lifetimes do not nest.

```
record Node
    value : u64
    next  : nodes@Node
end

arena nodes : [Node; 64] in compile
arena bytes : [u8; 4096] in compile

static first : nodes@Node                    -- a root of compile

proc push(v: u64) -> bool in compile
    n = arena.new(nodes)                     -- a nodes@Node, zeroed, or 0 when the arena is full
    if n == 0 then return false end
    n.value <- v
    n.next <- first
    first <- n
    return true
end

proc total(p: nodes@Node) -> u64 in any      -- any may take the pointer, not allocate
    var s: u64 = 0
    var n = p
    while n != 0 do
        s <- s + n.value
        n <- n.next
    end
    return s
end

proc sum_all() -> u64 in compile
    return total(first)
end

proc command() -> u64 in thread
    arena.reset(compile)                     -- empties nodes and bytes and zeroes first
    push(1)
    push(2)
    return sum_all()
end
```

### Arena pointers

- `A@T` points to a `T` in the arena `A`: the arena's name takes the
  place of the space. `arena.new(A)` and `&A[i]` have the type `A@T`,
  and `&p.f` for `p: A@T` has the type `A@F` – the space follows the
  place, as for every pointer. `A[i]` is an element like that of a
  static array ([intrinsics.md](intrinsics.md#arena)).
- An arena pointer behaves like `@T` in every expression: `p^`, `p[i]`,
  `p.f`, `&`, `==` and `!=` between two pointers of the same type, the
  literal 0, the subject of `match` and the operand of `is`.
- `A@T`, `B@T`, `@T` and `frame@T` are four different types ("expected
  @Node, found nodes@Node"). The one crossing without `trust` is an
  argument: an `A@T` passed for a `@T` parameter is allowed and counted,
  like a `frame@T` ([checker.md](checker.md#arenas-and-lifetimes)).
- `trust` converts arena pointers to and from `u64` and the other
  pointer types of RAM, never to or from `phys@`, `mmio@` or `port@`:
  memory a device writes stays static.

### Holding a pointer into a lifetime

A type **holds a pointer into** the lifetime `L` when it is `A@T` for an
arena `A` of `L`, or a record, union or array whose fields, case
payloads or elements hold one by value. Pointer targets and procedure
types do not count: `@Node` and `proc(nodes@Node) in compile` hold
nothing, although `Node` does. A type may hold pointers into one
lifetime only, and the elements of an arena only into the arena's own
lifetime. A static whose type holds a pointer into `L` is a **root** of
`L`.

### The lifetime as a context

- Only procedures `in L` may take elements from the arenas of `L`
  (`arena.new`), count them (`arena.used`), reach them (`A[i]`) and name
  the roots of `L`.
- A parameter, result, local or expression whose type holds a pointer
  into `L` may appear only in procedures `in L` and `in any`; the type
  inside `sizeof` is exempt.
- `arena.reset(L)` zeroes the roots of `L` and empties its arenas; only
  `thread` and `boot` procedures may call it.
- A procedure `in L` is called from `L`, `boot` and `thread` (the table
  above).

Together the rules guarantee that no pointer into `L` survives
`arena.reset(L)` outside the memory the reset recycles
([checker.md](checker.md#why-the-rules-are-sound)). The generated code
carries no check at run time ([codegen.md](codegen.md#arenas)).

## Big-endian storage

`u16be` and `u32be` describe network byte order in memory. They may be the
type of record fields, array elements, statics and pointer targets. A load
yields a `u16` or `u32` in host order and a store takes one; the compiler
swaps the bytes.

```
record TcpHeader           -- tcp.tmxl
    src_port : u16be
    dst_port : u16be
    seq      : u32be
    ack      : u32be
    data_off : u8
    flags    : u8
    window   : u16be
    checksum : u16be
    urgent   : u16be
end
```

`h.dst_port` (for `h: @TcpHeader`) has type `u16`, `h.seq <- n` takes a
`u32`, and `&h.dst_port` has type `@u16be`. The big-endian types cannot be
parameters, results or constants, a local declared with one and an initial
value is the error "u16be and u32be are storage types; declare the local as
u16 or u32", and `port@` cannot point to them. (`var x: u16be` without a
value is accepted but the local cannot be read.)

## Secret values

`secret T` labels an integer or `bool` type: `secret u8`, `secret u64`,
`secret bool`. A secret value is held, passed, stored and computed with like
a value of its plain type, and the generated code is the same; the label
tells the checker that the time the code takes must not depend on the value,
which is what cryptographic code needs for keys and the values derived from
them (ADR 0013).

- `secret` applies to the integer types, named integer types included,
  and `bool` only; `secret str`,
  `secret` before a record, an array, a pointer or a procedure type, and
  `secret secret u8` are "secret applies to integer and bool types".
- `secret@T` is a pointer to secret elements in RAM: the `mem` space with
  the element type `secret T`. `secret@u8` and `@secret u8` are the same
  type, and messages print it as `secret@u8`. Other spaces carry the label
  in the element: `frame@secret u8`, `mmio@secret u32`. `secret@` cannot
  point to the big-endian types ("secret@ cannot hold big-endian types").
- Arrays and record fields may have secret elements: `[secret u8; 32]`,
  `k : secret u64`. Loading such an element gives a `secret T`; `&` of it
  gives `secret@T`, or `frame@secret T` for a local. `secret u16be` and
  `secret u32be` are storage types like their plain forms and load as
  `secret u16` and `secret u32`.
- `secret u64` and `u64` are different types. A plain value may go where a
  secret one is expected – a secret local, field, static, parameter or
  result – without a mark. The other direction is an error ("expected u64,
  found secret u64"), apart from the two counted hand-overs below.
- The label follows the value: an operator with a secret operand gives a
  secret result, a comparison gives a `secret bool`, `as` keeps the label,
  and `x = k + 1` infers `secret u64` for `k: secret u64`.
- Literals are never secret; they take the plain type of a secret expected
  type. Constants may be secret (`const K: secret u64 = 5`), and constant
  folding keeps the label.
- A `secret BlobIndex` follows the secret rules like a `secret u64` and
  the compatibility rules like a `BlobIndex`: it goes into a plain
  `BlobIndex` place as a counted secret store, never into a `u64` one.

A secret value cannot be the condition of `if`, `elif` or `while`, an
operand of `and` or `or`, a bound of `for`, an index, or an operand of `/`
or `%`; shifts by a secret amount are allowed (constant time on x86). The
rules and their messages are in [checker.md](checker.md#secret-values).
`trust T k` declassifies a secret value
([expressions.md](expressions.md#trust)).

Two hand-overs are allowed and counted: storing a secret value into a plain
place (`var x: u8 = k`, `buf[i] <- k`), and passing a `secret@T` where a
`@T` parameter is expected (`mem.copy(&out[0], &key[0], 32)`). Memory is
not where the time leaks, and crypto code writes its results into ordinary
buffers. The label is nominal: it works inside a procedure and across typed
parameters and results, and it is lost when a secret value is written to
unlabeled memory and read back.

```
static key : [secret u8; 32]

proc load32(p: secret@u8, i: u64) -> secret u32 in any
    return p[i] as u32 | (p[i + 1] as u32) << 8 | (p[i + 2] as u32) << 16 | (p[i + 3] as u32) << 24
end

proc ct_is_zero(d: secret u32) -> secret u32 in any     -- 1 when d is 0, without a branch
    return ((d | (0 - d)) >> 31) xor 1
end

proc tags_equal(a: @u8, b: secret@u8) -> bool in any
    var d: secret u32 = 0
    for i in 0 .. 16 do
        d <- d | (a[i] xor b[i]) as u32
    end
    return trust u32 ct_is_zero(d) == 1                 -- one declassification
end
```

## sizeof

`sizeof(T)` is a `u64` constant for every type:

| Type | `sizeof` |
| --- | --- |
| integers, `bool`, big-endian types | their width (1, 2, 4 or 8) |
| named integer types | the width of the base type |
| `secret T` | `sizeof(T)` |
| pointers, `str`, procedure types | 8 |
| record | end of the last field |
| union | 8 without payloads, else 16 |
| `[T; N]` | `N * sizeof(T)` |

## Deferred

Generics and slices as values are not part of the language yet. Arenas
(M14) have flat lifetimes: one lifetime cannot live inside another.

See also: [expressions.md](expressions.md) · [declarations.md](declarations.md) ·
[checker.md](checker.md) · [codegen.md](codegen.md)
