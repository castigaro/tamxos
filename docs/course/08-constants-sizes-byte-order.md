# Lesson 8 – Constants, sizes and byte order

**Goal:** name fixed values with `const`, compute sizes with `sizeof`,
control record layout with `align`, and read and write network byte order
with the big-endian storage types – the tools behind every packet header
in the TamXOs network stack.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1). Records and pointers are lesson 6, arrays lesson 7.

## Constants

`const NAME: T = expr` names a value the compiler computes:

- The type is a value type: an integer, `bool`, a pointer or `str`.
- The value is a *constant expression*: literals, other constants,
  `sizeof`, operators and `as` over those. Constants may refer to constants
  declared later; a cycle is `constant 'A' depends on itself`. Statics and
  calls are not constant.
- A constant takes no storage; its value is inserted where it is used. The
  checker folds every expression whose operands are constant into a single
  number, so `PAGE - 1` costs nothing at run time.
- Array lengths, `align` amounts and static initializers must be constant
  expressions, which is why `[u8; POOL_SIZE]` works.

Names of constants are `UPPER_SNAKE_CASE` with a module prefix in the
kernel (`TCP_MSS`, `PCI_MAX_DEVICES`). Magic numbers become constants.

## sizeof and align

`sizeof(T)` is the size of any type in bytes, as a `u64` constant: 1, 2, 4
or 8 for integers and `bool`, 8 for pointers, `str` and procedure types,
`N * sizeof(T)` for `[T; N]`, and the end of the last field for a record.
Records have no implicit padding and no tail padding. `align N` on a line
of its own moves the next field to a multiple of `N`:

```
-- Lesson 8: constants, constant expressions, sizeof and align (result: 1118).
const KIB: u64 = 1024
const PAGE: u64 = 4 * KIB
const PAGE_MASK: u64 = PAGE - 1
const POOL_PAGES: u64 = 4
const POOL_SIZE: u64 = POOL_PAGES * PAGE

record Packed
    tag   : u8           -- offset 0
    len   : u64          -- offset 1
    flags : u16          -- offset 9; size 11
end

record Aligned
    tag   : u8           -- offset 0
    align 8
    len   : u64          -- offset 8
    flags : u16          -- offset 16; size 18
end

static pool : [u8; POOL_SIZE]

-- Rounds x up to the next multiple of PAGE.
proc page_up(x: u64) -> u64 in any
    return (x + PAGE_MASK) & ~PAGE_MASK
end

proc kmain(u: u64) -> u64 in boot
    if sizeof([u8; POOL_SIZE]) != 16384 then return 1 end
    if page_up(1) != PAGE or page_up(PAGE) != PAGE or page_up(5000) != 8192 then return 2 end
    if sizeof([Aligned; 3]) != 54 then return 3 end
    pool[POOL_SIZE - 1] <- 1
    return sizeof(Packed) * 100 + sizeof(Aligned)
end
```

`Packed` is 1 + 8 + 2 = 11 bytes. In `Aligned`, `align 8` moves `len` from
offset 1 to 8, so the record is 18 bytes. `page_up` uses the classic mask
trick: adding `PAGE - 1` and clearing the low bits rounds up to a multiple
of a power of two.

## Network byte order

Network protocols store multi-byte numbers big-endian: the most significant
byte first. x86 stores them little-endian. TamXL has two storage types for
this, `u16be` and `u32be`:

- They may be the type of record fields, array elements, statics and
  pointer targets – storage, never values.
- Reading one gives a `u16` or `u32` in the processor's order; storing
  takes a `u16` or `u32`. The compiler swaps the bytes on the way.
- They cannot be parameters, results or constants, and a local declared
  with one and a value is the error
  `u16be and u32be are storage types; declare the local as u16 or u32`.

A packet arrives as bytes in a buffer. To read it as a header, the kernel
views the buffer through a pointer of the header's type. That is a change
of type that no ordinary conversion allows, so it takes `trust`
(lesson 6) – one counted cast at the edge, after which every field access
is typed:

```
-- Lesson 8: a packet header with big-endian fields, written field by field and read back as bytes (result: 53).
record UdpHeader
    src_port : u16be
    dst_port : u16be
    length   : u16be
    checksum : u16be
end

const UDP_HEADER_SIZE: u64 = sizeof(UdpHeader)

static packet : [u8; 64]
static reply : [u8; 8] = [0x00, 0x35, 0xC0, 0x01, 0x00, 0x0C, 0x00, 0x00]

-- Reads a 16-bit big-endian number from two bytes by hand.
proc read_be16(p: @u8) -> u16 in any
    return p[0] as u16 << 8 | p[1] as u16
end

proc kmain(u: u64) -> u64 in boot
    h = trust @UdpHeader &packet[0]      -- the one trust: view raw bytes as a header
    h.src_port <- 0xC001
    h.dst_port <- 53
    h.length <- (UDP_HEADER_SIZE + 4) as u16
    if packet[0] != 0xC0 or packet[1] != 0x01 then return 1 end     -- high byte first
    if packet[2] != 0 or packet[3] != 53 then return 2 end
    if read_be16(&packet[4]) != 12 then return 3 end
    r = trust @UdpHeader &reply[0]
    if r.dst_port != 0xC001 or r.length != 12 then return 4 end
    return r.src_port as u64
end
```

The `checked:` line of this program reports `2 trust casts`. After the
writes, `packet` starts with `C0 01 00 35 00 0C`: port 0xC001, port 53 and
length 12, high byte first. `read_be16` shows what the compiler does for a
`u16be` field, written by hand: `p[0] as u16 << 8 | p[1] as u16` (`as`
binds tighter than `<<`, which binds tighter than `|`). The `reply` bytes
are read through the same record type; their source port is 0x0035 = 53.

## What to try

- Add `kind : u8` before `len` in `Packed` and predict `sizeof(Packed)`.
- Change `dst_port : u16be` to `dst_port : u16` and see which check fails
  first (it is check 2: the bytes are now low byte first).
- Write `const BAD: u64 = 1 / 0` and read the message.

## Exercises

**8.1** Compute by hand, then check with `sizeof`: a record `Entry` with
`kind : u8`, `id : u32`, `align 4`, `size : u16`, `name : [u8; 3]`,
`align 8` and `next : u64`. Return `sizeof(Entry) + sizeof([Entry; 4])`.
Expected result: 120.

**8.2** Store the IPv4 address 192.168.0.199 (0xC0A800C7) in a record field
of type `u32be`, look at the record's bytes through a `@u8` (one `trust`)
and return the first byte plus the last byte. Expected result: 391.

**8.3** Write `read_be32(p: @u8) -> u32` and `write_be32(p: @u8, v: u32)` by
hand with shifts, check both against a record with a `u32be` field, and
return `read_be32` of the bytes `00 01 00 02`. Expected result: 65538.

Solutions: [appendix](appendix-solutions.md#lesson-8).

See also: [declarations.md](../language/declarations.md#const) ·
[expressions.md](../language/expressions.md#constant-folding) ·
[types.md](../language/types.md#big-endian-storage) ·
[types.md](../language/types.md#sizeof)
