# Lesson 16 – Arenas and lifetimes

**Goal:** take records from an arena as they are needed, empty the arena
as a whole when a job is done, and let the checker make sure that no
pointer into it outlives the emptying.

Reminder: a procedure's context says when it may run (lesson 3), the
space of a pointer where its bytes live (`@T`, `frame@T`, lesson 6), and
lesson 7 kept a stack in a static array with a counter. Arenas arrived
with milestone M14 (ADR 0020): the seed `tamxlc` accepts them, and on TamXOs
the programs need a kernel built from M14 sources.

## A table with a counter

TamXL never allocates on its own, and TamXOs has no heap. Code that
needs a changing number of records keeps them in a static array with a
fill counter – lesson 7's stack, or the 262144 syntax nodes of the
compiler on TamXOs – takes the next free element when it needs one and
sets the counter back to 0 when the whole job is done. The compiler does
that at the start of every shell command. This is bump allocation:
taking an element costs an addition, freeing a single one is impossible,
and freeing all of them costs one store.

The danger lies in the emptying. A static that still holds a pointer to
an element after the counter went back to 0 points into the next job's
data, and an interrupt handler that walks the table while it is emptied
sees half of the old job and half of the new one. With a plain array the
checker sees neither: the counter is a number like any other. An arena
is the same table, declared so that the checker knows what it is.

## A first arena

```
-- Lesson 16: a linked list taken from an arena and summed by a helper in any (result: 15005).
record Cell
    value : u64
    next  : cells@Cell
end

arena cells : [Cell; 8] in work         -- room for eight cells, emptied with the lifetime work

-- Puts v in front of the list at head and returns the new head, or 0 when the arena is full.
proc push(head: cells@Cell, v: u64) -> cells@Cell in work
    c = arena.new(cells)
    if c == 0 then return 0 end
    c.value <- v
    c.next <- head
    return c
end

-- The sum of the values in the list at p.
proc sum(p: cells@Cell) -> u64 in any
    var s: u64 = 0
    var c = p
    while c != 0 do
        s <- s + c.value
        c <- c.next
    end
    return s
end

-- Builds a list of up to five cells; the result is its sum times 100 plus the cells taken.
proc build() -> u64 in work
    var head: cells@Cell = 0
    for i in 1 .. 6 do
        c = push(head, i * 10)
        if c == 0 then break end
        head <- c
    end
    if cells[0].value != 10 or head != &cells[arena.used(cells) - 1] then return 1 end
    return sum(head) * 100 + arena.used(cells)
end

proc kmain(u: u64) -> u64 in boot
    return build()
end
```

The list holds 50, 40, 30, 20 and 10, and five cells are taken: 15000 +
5 = 15005.

- `arena cells : [Cell; 8] in work` declares an arena: static room for
  eight `Cell`s and a fill counter, both zero at the start. `work` is its
  **lifetime**. The first arena that names a lifetime declares it, and
  more arenas may belong to the same one. A lifetime is written where a
  context is written – `proc push(...) in work` – and it is one: a
  context next to `boot`, `irq`, `thread` and `any`. `arena` is a keyword
  since M14; do not use it as a name.
- `cells@Cell` is a pointer into the arena. The arena's name takes the
  place of the space, and the pointer behaves like a `@Cell` in every
  expression: `c.value`, `c^`, `c[i]`, `==`, `!=` and the null pointer
  0. It is a type of its own, though: a `cells@Cell` is neither a `@Cell`
  nor a pointer into another arena. A record field may hold one, as
  `next` does.
- `arena.new(cells)` takes the next element, zeroed, and returns its
  address. `arena.new(cells, n)` takes `n` consecutive elements and
  returns the first. When fewer are left, the result is 0 and nothing is
  taken. `arena.used(cells)` is the number of elements taken, a `u64`.
- `cells[i]` is an element, as in a static array, and `&cells[i]` is a
  `cells@Cell`. `cells` alone is not a value: `x = cells` is "arena cells
  cannot be used as a value".

Change the arena to `[Cell; 4]`: the fifth `push` finds it full and
returns 0, `build` keeps the four cells it has, and the result is 10004.

### Who may touch an arena

The arena belongs to its lifetime, and three rules follow from that.

- Allocation, `arena.used` and `cells[i]` are allowed only in procedures
  `in work`: "arena cells can only be used in context work".
- A type that holds a pointer into `work` – `cells@Cell`, and `Cell`
  itself, because its field `next` holds one – may be the type of a
  parameter, a result, a local or an expression only in procedures
  `in work` and `in any`. Put `var p: cells@Cell = 0` into `kmain`:
  "a pointer into lifetime work cannot be used in context boot". That is
  why `build` returns a number.
- A procedure `in work` may call procedures `in work` and `in any`, and
  procedures `in boot` and `in thread` may call it. `irq` and `any`
  procedures may not: declare `build` as `in any`, and the call of `push`
  is "cannot call 'push' (context work) from context any".

`sum` is `in any`. It takes a list and walks it, but it cannot allocate,
and it cannot reach a list unless a `work` procedure hands it one. A
pointer target does not count as holding: a `@Cell` holds no pointer
into `work`, even though the `Cell` it points to does.

## Emptying an arena

`arena.reset(work)` empties every arena of the lifetime `work` at once:
the counters go back to 0, and the next `arena.new` hands out the same
memory again, zeroed. It is a statement without a value and is allowed
only in `thread` and `boot` procedures ("arena.reset can only be used in
context thread or boot").

Neither kind of procedure can hold a pointer into a lifetime, and no
procedure `in work` can call them. So while a `thread`
procedure resets `work`, every procedure that could hold such a pointer
has returned. Since M14 a `boot` procedure may also call a `thread`
procedure, so `kmain` can start the job.

### Roots

A static whose type holds a pointer into a lifetime is a **root** of
that lifetime: `static first : words@Word`, a static record with such a
field, an array of such pointers. A root keeps results between the calls
of a job without passing them around, and three rules make it safe:

- it is named only in procedures of its lifetime ("static first holds
  pointers into lifetime command and can only be used in context
  command");
- it takes no initializer ("a root of lifetime command takes no
  initializer");
- `arena.reset` zeroes every root of the lifetime completely before it
  empties the arenas, so after a reset the root is 0 and never a pointer
  into recycled memory.

```
-- Lesson 16: three command lines split into words in two arenas that a thread procedure empties before each command (result: 104424226).
record Word
    bytes : text@u8                     -- the word's own copy of its bytes
    len   : u64
    next  : words@Word
end

arena words : [Word; 16] in command
arena text : [u8; 64] in command

static first : words@Word               -- a root: the words of the current command, the last one first

-- Puts a copy of the word s.bytes[from .. to] in front of the list; false when an arena is full.
proc add_word(s: str, from: u64, to: u64) -> bool in command
    n = to - from
    w = arena.new(words)
    b = arena.new(text, n)
    if w == 0 or b == 0 then return false end
    mem.copy(b, &s.bytes[from], n)
    w.bytes <- b
    w.len <- n
    w.next <- first
    first <- w
    return true
end

-- Splits s at spaces; false when an arena ran full.
proc split(s: str) -> bool in command
    var start: u64 = 0
    for i in 0 .. s.len + 1 do
        if i == s.len or s.bytes[i] == ' ' then
            if i > start then
                if not add_word(s, start, i) then return false end
            end
            start <- i + 1
        end
    end
    return true
end

-- The number of words in the list of the current command.
proc word_count() -> u64 in command
    var n: u64 = 0
    var w = first
    while w != 0 do
        n <- n + 1
        w <- w.next
    end
    return n
end

-- True when both arenas are empty and the root is cleared.
proc fresh() -> bool in command
    return first == 0 and arena.used(words) == 0 and arena.used(text) == 0
end

-- The bytes taken from the arena text.
proc text_used() -> u64 in command
    return arena.used(text)
end

-- Runs one command line: empties the lifetime, splits the line, returns words * 100 plus the bytes copied.
proc command_run(line: str) -> u64 in thread
    arena.reset(command)
    if not fresh() then return 999 end
    if not split(line) then return 0 end
    return word_count() * 100 + text_used()
end

proc kmain(u: u64) -> u64 in boot
    a = command_run("help")
    b = command_run("write notes.txt hello world")
    c = command_run("run   course/16-commands.tmxl")
    return a * 1000000 + b * 1000 + c
end
```

This is the shape of the compiler on TamXOs in small: a `thread`
procedure starts each command with a reset, and everything the command
builds lives in the arenas of one lifetime. `help` is one word of 4
bytes (104), the `write` line four words of 24 bytes (424), the `run`
line two words of 26 bytes (226) – the extra spaces are skipped.

- Both arenas belong to `command`, so one reset empties both, and `Word`
  may hold pointers into both: a type may hold pointers into one
  lifetime only, but into any number of its arenas.
- `command_run` cannot read the root or the counters itself, so it asks
  `fresh`, `word_count` and `text_used`, which run `in command`.
  Replace `text_used()` by `arena.used(text)` on line 67:

```
error: ../docs/course/examples/16-commands.tmxl:67: arena text can only be used in context command
```

Delete the line `arena.reset(command)`, and the second command finds the
word of the first: `fresh` fails, and the result is 104999999. Delete the
check of `fresh` as well, and the words pile up – five words and 28
bytes for the second command, seven and 54 for the third: 104528754.

### Handing a pointer to @T

`mem.copy(b, &s.bytes[from], n)` passes `b`, a `text@u8`, where
`mem.copy` expects a `@u8`. Handing an `A@T` to a parameter of type `@T`
is allowed – `mem.copy`, `sys.write` and helpers like those of lesson 15
take a `@u8` and serve every lifetime – but the callee sees a plain
pointer, which it could keep in a plain static past the reset. The
checker cannot follow it there, so it counts each such argument, as it
counts `frame@` pointers handed to `@T`. `tamxlc build` and the shell's
`check` and `build` print the count when it is not 0:

```
tamxos:/# check course/16-commands.tmxl
checked: 7 procedures, 11 statics, 0 trust casts
checker: 1 arena pointers handed to mem@ parameters
```

The eleven statics are the two of each arena (its counter and its
elements), the root and the six built-ins. Only arguments are counted
hand-overs: storing or returning an arena pointer as a `@T` is an error.

## What the checker refuses

Each line below is one change to `16-commands.tmxl`:

| Change | Message |
| --- | --- |
| `if first != 0 then return 999 end` in `command_run` instead of the call of `fresh` | `static first holds pointers into lifetime command and can only be used in context command` |
| `arena.reset(command)` moved into `split` | `arena.reset can only be used in context thread or boot` |
| `static keep : @Word` and `keep <- w` in `add_word` | `expected @Word, found words@Word` |
| `static first : words@Word = 0` | `a root of lifetime command takes no initializer` |
| `var w: words@Word = 0` in `kmain` | `a pointer into lifetime command cannot be used in context boot` |
| `word_count` declared `in any` | `static first holds pointers into lifetime command and can only be used in context command` |

A few more belong to the declarations. An arena needs at least one
element and cannot hold `secret` elements. A type holds pointers into
one lifetime at most: with `arena marks : [u64; 4] in session`, a record
`Pair` with the fields `w : words@Word` and `m : marks@u64` is "type
Pair holds pointers into two lifetimes", and `arena cache : [Word; 4] in
session` is "arena cache of lifetime session cannot hold pointers into
lifetime command". Lifetimes do not nest: a table emptied several times
within one command stays a plain array with a counter.

## Why irq and any code stay outside

An interrupt can arrive at any moment – while `arena.new` is between
reading and raising the counter, or while a `thread` procedure resets
the lifetime. If a handler could allocate, the counter would need a lock
and the reset would have to wait for the handler. The rules make both
unnecessary: an `irq` procedure can neither call into a lifetime nor
hold one of its pointers, and since `any` procedures may be called from
handlers, they cannot call into a lifetime either. The code generator
therefore emits `arena.new` and `arena.reset` as a few plain
instructions, without `cli` and without a check at run time.

Put together, a pointer into `work` can live in three places only: in
locals of `work` and `any` procedures, which have all returned when the
reset runs, in the memory of the arenas of `work`, which nobody can
reach after the reset until `arena.new` hands it out again zeroed, and
in the roots of `work`, which the reset zeroes.

Arenas need no `trust` and are allowed in the restricted mode of `run`
(lesson 15); every access through an arena pointer or to an element
gets the same bounds check as one through a `@T` or to an element of a
static array.

## What to try

- In `16-list.tmxl`, write `a = build()` before `return build()` in
  `kmain`. The first list keeps its five cells, the second gets the three
  that are left – 30, 20 and 10 – and the result is 6008. Put
  `arena.reset(work)` between the two calls, and the second list starts
  at `cells[0]` again: 15005.
- In `16-commands.tmxl`, add a helper `count_e(p: @u8, n: u64) -> u64 in
  any` that counts the `e` bytes at `p`, and call it on each word in
  `word_count` with `count_e(w.bytes, w.len)`. The shell's `check` now
  prints 2: the count is one per argument in the source, not one per
  call at run time.

## Exercises

**16.1** Declare `arena nums : [u64; 10] in job` and write
`take(n: u64) -> u64 in job`, which takes `n` numbers with one
`arena.new`, checks that each is 0, fills them with 1 to `n` and returns
`n` – or 0 when the arena is full or a number was not 0 – and
`total() -> u64 in job`, the sum of all numbers taken so far. In `kmain`,
take 3, 4, 5 and 3 numbers, reset the lifetime, and take 9. Return the
five results as five decimal digits, followed by `total()` as two more.
Expected result: 3403945.

**16.2** A binary search tree of letters: a record `Node` with a `key :
u8` and `left` and `right` pointers into the arena
`nodes : [Node; 32] in tree`, and its first node in a root
`static top : nodes@Node`. Write `insert(k: u8) -> bool in tree` (a key
already in the tree is not inserted again; false when the arena is
full), `depth(n: nodes@Node) -> u64 in any` (the number of levels, 0 for
0), and a `thread` procedure `load(w: str) -> u64` that empties the
lifetime, checks that `top` is 0 and no node is taken, inserts the bytes
of `w` in order and returns the depth times 100 plus the nodes taken.
Return the results for `"TamXL"`, `"tamxos"` and `"arena"` as three
groups of three digits. Expected result: 405506404.

**16.3** This program does not compile:

```
-- Exercise 16.3 as given: it does not compile.
record Entry
    name : names@u8
    len  : u64
    next : entries@Entry
end

arena entries : [Entry; 8] in table
arena names : [u8; 128] in table

static newest : entries@Entry = 0       -- the entry added last
static last_name : @u8                  -- the bytes of the name added last

-- Adds a copy of s to the table; false when it is full.
proc add(s: str) -> bool in table
    e = arena.new(entries)
    b = arena.new(names, s.len)
    if e == 0 or b == 0 then return false end
    mem.copy(b, &s.bytes[0], s.len)
    e.name <- b
    e.len <- s.len
    e.next <- newest
    newest <- e
    last_name <- b
    return true
end

-- The total length of all names in the table.
proc total() -> u64 in any
    var n: u64 = 0
    var e = newest
    while e != 0 do
        n <- n + e.len
        e <- e.next
    end
    return n
end

-- Empties the table.
proc clear() in table
    arena.reset(table)
end

proc kmain(u: u64) -> u64 in boot
    add("alpha")
    add("beta")
    a = total()
    clear()
    add("gamma")
    return a * 100 + total() + arena.used(entries)
end
```

The checker reports one error at a time. Note each message and the rule
behind it, and fix the program with the smallest changes until it runs;
keep `last_name` and give it the type it needs. Expected result: 906.

Solutions: [appendix](appendix-solutions.md#lesson-16).

See also: [declarations.md](../language/declarations.md#arena) ·
[types.md](../language/types.md#arenas-and-lifetimes) ·
[checker.md](../language/checker.md#arenas-and-lifetimes) ·
[intrinsics.md](../language/intrinsics.md#arena) ·
[codegen.md](../language/codegen.md#arenas) ·
`docs/decisions/0020-arenas.md` · `docs/kernel/m14-design.md`
