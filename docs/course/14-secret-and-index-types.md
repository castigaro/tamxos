# Lesson 14 – Secret values and index types

**Goal:** label the keys of cryptographic code `secret`, so that the
checker rejects code whose running time depends on them, compare a secret
tag in constant time, and give each table an index type of its own.

Reminder: the space of a pointer (`frame@T`, lesson 6) says where its
bytes live, the context of a procedure (`in irq`, lesson 3) when it may
run; both exist for the checker only and leave the code as it is. This
lesson adds two labels of that kind, `secret` (M8, ADR 0013) and named
integer types (M10, ADR 0015; on TamXOs a kernel from M10 sources).

## Secret values

A tag check that stops at the first wrong byte answers sooner the earlier
the bytes differ; whoever measures that time learns the tag byte by byte.
Code that handles keys must take the same time for every key.

- `secret u8`, `secret u64` and `secret bool` label integers and `bool`;
  `secret@u8` (the same as `@secret u8`) points to secret bytes in RAM,
  and `[secret u8; 16]` or a field `k : secret u64` holds them.
- The label follows the value: an operator or `as` with a secret operand
  gives a secret result, a comparison a `secret bool`, a load from a
  secret element a secret value, `&` of one a `secret@u8`.
- Literals are never secret, and a plain value goes into a secret place
  without a mark. A secret argument for a plain parameter is "expected
  u8, found secret u8": helpers declare what they handle.

```
-- Lesson 14: a received tag compared with a secret one in constant time, declassified once (result: 100).
const TAG_LEN: u64 = 16

static expected : [secret u8; 16]       -- the tag only the receiver can compute

-- 1 when d is 0 and 0 otherwise, without a branch.
proc ct_is_zero(d: secret u64) -> secret u64 in any
    return ((d | (0 - d)) >> 63) xor 1
end

-- True when the n bytes at a and b are equal; the time depends on n alone.
proc tag_equal(a: secret@u8, b: @u8, n: u64) -> bool in any
    var d: secret u8 = 0
    for i in 0 .. n do
        d <- d | (a[i] xor b[i])
    end
    return trust u64 ct_is_zero(d as u64) == 1
end

-- Copies the bytes of s into the secret buffer at dst.
proc fill(dst: secret@u8, s: str) in any
    for i in 0 .. s.len do dst[i] <- s.bytes[i] end
end

-- 1 when the received tag t is the expected one, else 0.
proc check(t: str) -> u64 in any
    if t.len != TAG_LEN then return 0 end
    if tag_equal(&expected[0], &t.bytes[0], TAG_LEN) then return 1 end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    fill(&expected[0], "4a7f09c2e81d3b65")
    good = check("4a7f09c2e81d3b65")
    last = check("4a7f09c2e81d3b66")         -- differs in the last byte
    first = check("5a7f09c2e81d3b65")        -- differs in the first byte
    return good * 100 + last * 10 + first
end
```

`tag_equal` reads all `n` bytes: `a[i] xor b[i]` is 0 for equal bytes and
`|` keeps every bit once set, so `d` is 0 exactly for equal tags.
`ct_is_zero` makes 1 or 0 of it without a branch (for `d` other than 0,
`d` or `0 - d` has the top bit set), and the one `trust` declassifies only
that bit. The length is public, so `check` may branch on it: 100.

### What the checker rejects

Replace the body of `tag_equal` by the usual early exit:

```
    for i in 0 .. n do
        if a[i] != b[i] then return false end
    end
    return true
```

```
error: ../docs/course/examples/14-compare.tmxl:14: secret values cannot steer control flow
```

`a[i] != b[i]` is a `secret bool`. In four uses the time follows the value:

| Use of a secret value | Message |
| --- | --- |
| condition of `if`, `elif`, `while`; operand of `and`, `or` | `secret values cannot steer control flow` |
| start or end of a `for` range | `secret values cannot bound a loop` |
| index of `a[i]` or `p[i]` | `secret values cannot index memory` |
| operand of `/` or `%` | `division by or of a secret value is not constant-time` |

`and` and `or` branch too; the other operators, shifts included, stay allowed.

### trust declassifies, and the build counts it

`trust T k` with a secret `k` gives a plain `T`: the programmer states
that the value may be known now. A `secret bool` goes through an integer,
`trust u8 (ok as u8) == 1`. `tamxlc run` counts every `trust` (its `checked:` line
ends with "1 trust casts" for this program); `tamxlc build` and the TamXOs shell commands `check` and
`build` add a line for the label:

```
checker: 1 secret values declassified, 0 secret stores, 0 secret pointers handed to plain pointers
```

The checker cannot judge a `trust` (`t = trust u64 mac(k, msg)` lets an
early exit compile again), but the counter shows each one to a reviewer.

### What the label cannot see

The label lives in types, not in memory. A sender writes its tag into a
plain packet buffer, so two hand-overs are allowed and counted: a secret
value stored into a plain place (`copy[0] <- expected[0]`) and a
`secret@T` passed for a `@T` parameter
(`mem.copy(&copy[0], &expected[0], TAG_LEN)`). What is read back is plain,
and `if copy[0] == '4' then` compiles; only the counters point there.

## Index types

A session number passed where a connection number belongs compiles when
both are `u64`. `type Name = u64` declares a distinct integer type.

```
-- Lesson 14: two index types keep the session table and the connection table apart (result: 1700).
type SessionId = u64                    -- an SSH session slot
type ConnId = u64                       -- a TCP connection slot

const SESSIONS: SessionId = 4
const CONNS: ConnId = 8

static session_conn : [ConnId; SESSIONS]    -- the connection that carries each session
static conn_bytes : [u64; CONNS]            -- the bytes received on each connection

proc conn_of(s: SessionId) -> ConnId in any
    return session_conn[s]
end

proc conn_received(c: ConnId) -> u64 in any
    return conn_bytes[c]
end

proc session_open(s: SessionId, c: ConnId) in any
    session_conn[s] <- c
end

-- A session number from a packet: where a plain byte becomes a SessionId.
proc session_from_wire(b: u8) -> SessionId in any
    return b as SessionId
end

proc kmain(u: u64) -> u64 in boot
    for c in 0 as ConnId .. CONNS do conn_bytes[c] <- c as u64 * 100 end
    session_open(0, 3)                  -- the literals become a SessionId and a ConnId
    session_open(1, 7)
    session_open(2, 2)
    last = session_from_wire(3)
    session_open(last, conn_of(last - 2) - 2)
    var total: u64 = 0
    for s in 0 as SessionId .. SESSIONS do
        total <- total + conn_received(conn_of(s))
    end
    return total
end
```

Connection `c` has received `c * 100` bytes, and the sessions use the
connections 3, 7, 2 and 7 - 2 = 5: 1700. Now write `conn_received(s)` in
the last loop:

```
error: ../docs/course/examples/14-sessions.tmxl:37: expected ConnId, found SessionId
```

With `u64` everywhere this returns 600, the bytes of the connections 0 to
3. An array has no index type, though: `conn_bytes[s]` compiles. The check
works where typed values meet – parameters, results, fields, elements,
operands – so keep each table behind procedures that take its index type.

- Literals adapt: in `session_open(0, 3)` the 0 becomes a `SessionId`, the
  3 a `ConnId`. Operators keep the named type (`last - 2` is a
  `SessionId`) and do not mix it: `total + conn_of(s)` is "+ needs two
  integers of the same type, found u64 and ConnId".
- A literal `for` start is a `u64`: `for s in 0 .. SESSIONS` is "expected
  u64, found SessionId".
- `as` converts both ways and belongs at the boundaries: a byte from the
  wire becomes a session, a connection number a count.
- `SESSIONS` may be an array length, and the listing equals the one with
  `u64` everywhere.

The labels combine: with `type Limb = u64` for the digits of a big number
and `static scalar : [secret Limb; 4]`, `x = scalar[0] | scalar[1]` is a
`secret Limb`. It cannot index, a plain `Limb` place takes it as a counted
secret store, and a `u64` place does not ("expected u64, found secret
Limb").

## What to try

- In `14-compare.tmxl`, drop the parentheses: `d <- d | a[i] xor b[i]` is
  `(d | a[i]) xor b[i]`, the next byte erases the first one's difference,
  and the result is 101. The label checks timing, not logic.
- Add `static copy : [u8; 16]` and, after the `fill`, the lines
  `mem.copy(&copy[0], &expected[0], TAG_LEN)` and
  `if copy[0] == '4' then return 7 end`: result 7.

## Exercises

**14.1** Write `ct_equal(a: secret@u8, b: secret@u8, n: u64) -> u64`, a
plain 1 for equal bytes and 0 otherwise, without a branch on the bytes and
with one `trust`. Fill 8-byte secret keys from `"tamxos-1"`, `"tamxos-1"`
and `"tamxos-2"` and return the answers for `k1, k2`, `k1, k3` and
`k3, k3` as three digits. Expected result: 101.

**14.2** A file system has three tables: the first block of each of 4
files, the next block of each of 16 blocks, and the bytes used in each
block; block 0 is never used and ends a chain. With the index types
`FileId` and `BlockId`, write `first_block`, `next_block`, `block_bytes`,
`append(f, prev, b, n)` and `file_size(f)`. Store file 0 as blocks 1 (512
bytes) and 4 (88), file 1 as 2 (512), 6 (512) and 3 (266), file 2 as 5
(7), check the sizes 600, 7 and 0 (file 3) and return the size of file 1.
Then write `block_bytes(f)` in `file_size`: what does the checker say, and
what would `u64` indices give? Expected result: 1290.

**14.3** A toy MAC, `mac(k: secret@u8, msg: str) -> secret u64`, starts
at `0x6A09E667F3BCC908` and for each byte computes
`t <- (t << 5 | t >> 59) xor (msg.bytes[i] xor k[i % 8]) as u64`, then
`t <- t * 0x100000001B3`; `mac_write` stores the tag's bytes, lowest
first, into a plain buffer. Write
`mac_check(k, msg, tg: @u8, n: u64) -> bool` with an exit at the first
wrong byte, read the checker's answer, then in constant time with one
declassified `secret bool`. With the key `"k3y-0f-8"` and the message
`"transfer 100 to tam"`, return as four digits the answers for the
genuine tag, the tag for `"transfer 900 to tam"`, a tag length of 7 and
the tag with its last byte flipped. Expected result: 1000.

Solutions: [appendix](appendix-solutions.md#lesson-14).

See also: [types.md](../language/types.md#secret-values) ·
[types.md](../language/types.md#named-integer-types) ·
[checker.md](../language/checker.md#secret-values) ·
[expressions.md](../language/expressions.md#trust) ·
`docs/decisions/0013-secret-values.md` ·
`docs/decisions/0015-index-types-and-match-forms.md`
