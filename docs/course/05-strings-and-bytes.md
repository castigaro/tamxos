# Lesson 5 – Strings and bytes

**Goal:** work with text the way TamXOs does: `str` literals for fixed text,
static byte buffers for text built at run time, and loops that count,
search and parse bytes.

Reminder: the result of `proc kmain(u: u64) -> u64 in boot` is the program's
output (lesson 1); loops and `if` are lesson 4. A program cannot print, so
the examples check text themselves and return a number.

## Characters are numbers

A character literal such as `'a'` is one byte, written as a character. It is
an integer literal with that byte's value (97) and takes its type from the
context like any literal: compared with a `u8` it is a `u8`. Escapes work in
character and string literals alike:

| Escape | Byte |
| --- | --- |
| `\n`, `\r`, `\t` | line feed, carriage return, tab |
| `\0` | zero |
| `\\`, `\'`, `\"` | backslash, single quote, double quote |
| `\xNN` | the byte with the hex value `NN`, as in `\x1b` |

A character that needs more than one byte in UTF-8, such as `'ä'`, is
`character literal must hold one byte`.

## str

A string literal `"text"` has the type `str`. A `str` is a pointer to a
length followed by the bytes, stored in read-only data:

- `s.len` is the length in bytes, a `u64`;
- `s.bytes[i]` is the byte at position `i`, a `u8` (`s[i]` is the error
  `index the bytes of a str with s.bytes[i]`);
- there is no terminating zero byte and there are no bounds checks: reading
  `s.bytes[s.len]` reads whatever follows.

`str` values can be bound, passed and returned like integers, and a
constant may hold one: `const TEXT: str = "..."`. Comparing two `str` with
`==` compares the pointers, not the text – two literals with the same text
are two different blocks. Comparing text means comparing bytes in a loop.

```
-- Lesson 5: str literals, their length and bytes, and counting characters (result: 11).
const TEXT: str = "the quick brown fox jumps over the lazy dog"

proc count_byte(s: str, c: u8) -> u64 in any
    var n: u64 = 0
    for i in 0 .. s.len do
        if s.bytes[i] == c then n <- n + 1 end
    end
    return n
end

proc is_vowel(c: u8) -> bool in any
    return c == 'a' or c == 'e' or c == 'i' or c == 'o' or c == 'u'
end

proc count_vowels(s: str) -> u64 in any
    var n: u64 = 0
    for i in 0 .. s.len do
        if is_vowel(s.bytes[i]) then n <- n + 1 end
    end
    return n
end

proc kmain(u: u64) -> u64 in boot
    if TEXT.len != 43 then return 1000 end
    if count_byte(TEXT, ' ') != 8 then return 1001 end
    if "tab\there".len != 8 then return 1002 end
    return count_vowels(TEXT)
end
```

## Static buffers and pointer plus length

Text built at run time cannot be a `str`; it lives in a byte buffer the
program owns. In TamXOs that is a static array with a length next to it,
such as `static buf : [u8; 64]` and `static buf_len : u64` in the example
below (arrays are lesson 7).

Procedures that work on such bytes take a pointer and a length,
`p: @u8, n: u64`. `@u8` is a pointer to bytes (lesson 6 covers pointers in
full); `p[i]` is the byte at position `i`. Two ways to get one:

- `&buf[0]` – the address of the first element of the buffer;
- `&s.bytes[0]` – the address of the first byte of a `str`, the usual way to
  hand `str` data to such a procedure together with `s.len`.

The built-in `mem.copy(dst, src, n)` copies `n` bytes and
`mem.set(dst, value, n)` fills them; both take `@u8` pointers.

```
-- Lesson 5: searching a str, building bytes in a static buffer and parsing decimal numbers (result: 9314).
const NOT_FOUND: u64 = 0xFFFFFFFFFFFFFFFF
const BUF_MAX: u64 = 64

static buf : [u8; 64]
static buf_len : u64

-- Position of the first occurrence of needle in hay, or NOT_FOUND.
proc find(hay: str, needle: str) -> u64 in any
    if needle.len > hay.len then return NOT_FOUND end
    for pos in 0 .. hay.len - needle.len + 1 do
        var same = true
        for i in 0 .. needle.len do
            if hay.bytes[pos + i] != needle.bytes[i] then
                same <- false
                break
            end
        end
        if same then return pos end
    end
    return NOT_FOUND
end

-- Appends the bytes of s to buf; false when they do not fit.
proc append(s: str) -> bool in any
    if buf_len + s.len > BUF_MAX then return false end
    if s.len != 0 then
        mem.copy(&buf[buf_len], &s.bytes[0], s.len)
    end
    buf_len <- buf_len + s.len
    return true
end

-- Value of the n decimal digits at p.
proc parse_dec(p: @u8, n: u64) -> u64 in any
    var v: u64 = 0
    for i in 0 .. n do
        v <- v * 10 + (p[i] - '0') as u64
    end
    return v
end

proc kmain(u: u64) -> u64 in boot
    line = "port=8080"
    at = find(line, "=")
    if at != 4 then return 1 end
    if find(line, "x") != NOT_FOUND then return 2 end
    port = parse_dec(&line.bytes[at + 1], line.len - at - 1)
    if not append("12") or not append("34") then return 3 end
    built = parse_dec(&buf[0], buf_len)
    return port + built
end
```

Things to notice:

- `append` refuses to write past the end of `buf` and says so with
  `false`. Running out of room is reported, never silently overwritten –
  there are no bounds checks to save you.
- `parse_dec(&line.bytes[at + 1], ...)` starts in the middle of a `str`.
  Pointer plus length can describe any part of any byte data.
- `(p[i] - '0') as u64` subtracts in `u8` (both operands are bytes), then
  widens. `'0'` is 48, so `'7' - '0'` is 7.
- `find` returns a named sentinel, `NOT_FOUND`, for "no position", as the
  kernel does with constants like `TCP_NONE`.

The result is 8080 + 1234 = 9314.

## What to try

- In `05-strings.tmxl`, count the letter `o` with `count_byte`.
- Call `append` with a 70-byte literal and check that it returns `false`.
- Make `parse_dec` stop at the first byte that is not a digit.

## Exercises

**5.1** Write `count_occurrences(hay: str, needle: str) -> u64` that counts
every position where `needle` starts in `hay`, overlapping ones included
(`"aba"` occurs 3 times in `"abababa"`). Return the count of `"the"` in
`"the theory of the thermos"`. Expected result: 4.

**5.2** Write `is_palindrome(s: str) -> bool` with two positions that walk
toward each other. Return how many of `"level"`, `"kayak"`, `"tamxos"`,
`"noon"` and `"abca"` are palindromes. Expected result: 3.

**5.3** Write `parse_hex(s: str) -> u64` for hexadecimal digits in upper and
lower case that returns a sentinel for any other byte. Return
`parse_hex("1F4") + parse_hex("ff")`. Expected result: 755.

Solutions: [appendix](appendix-solutions.md#lesson-5).

See also: [types.md](../language/types.md#str) ·
[lexical.md](../language/lexical.md#escape-sequences) ·
[intrinsics.md](../language/intrinsics.md#mem) ·
[style.md](../language/style.md#memory-static-buffers)
