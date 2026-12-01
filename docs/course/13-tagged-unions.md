# Lesson 13 – Tagged unions and match

**Goal:** replace a kind number plus fields that only sometimes mean
something by a `union`, write it with a literal, read it with `match` and
`is`, and let the compiler find every `match` that forgets a case.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1); records and pointers are in lesson 6, arrays in lesson
7. Unions arrived with milestone M9 (ADR 0014): the seed `tamxlc` accepts
them, and on TamXOs the programs need a kernel built from M9 sources.

## A kind and its fields

Lesson 11 keeps a token in two fields of `Calc`: `tok : u64` holds one of
the kinds `CALC_END` ... `CALC_BAD`, and `num : i64` means something only
when `tok` is `CALC_NUM`. The kernel does the same in many places – static
initializers, the scp session, TCP connections – and the compiler sees
only integers. Nothing stops `tok <- 42` or a read of `num` after a
`CALC_PLUS` token, and an `if` chain that forgets a kind falls through
without a word; when exercise 11.1 added `CALC_PERCENT`, finding every
chain was your job. A tagged union keeps the kind and its payload in one
place, and the checker knows which payload belongs to which kind.

## A first union

```
-- Lesson 13: input events as a union in a static array, applied to a cursor with match (result: 3722).
union Event
    Key  : u8                     -- tag 0: a key was pressed
    Move : i64                    -- tag 1: the cursor moved by dx
    Tick                          -- tag 2: a timer tick
    Quit                          -- tag 3: stop reading events
end

record Cursor
    x     : i64
    keys  : u64
    ticks : u64
    last  : u8
end

static events : [Event; 8]
static cur : Cursor

-- Applies one event to the cursor; false for Quit, which ends the loop.
proc cursor_apply(c: @Cursor, e: @Event) -> bool in any
    match e
    case Key(k) then
        c.keys <- c.keys + 1
        c.last <- k
    case Move(dx) then c.x <- c.x + dx
    case Tick then c.ticks <- c.ticks + 1
    case Quit then return false
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    events[0] <- Event.Move(40)
    events[1] <- Event.Key('j')
    events[2] <- Event.Tick
    events[3] <- Event.Move(-3)
    events[4] <- Event.Key('k')
    events[5] <- Event.Tick
    events[6] <- Event.Quit
    events[7] <- Event.Key('x')       -- never applied: Quit comes first
    var n: u64 = 0
    while n < 8 and cursor_apply(&cur, &events[n]) do n <- n + 1 end
    if n != 6 or cur.last != 'k' then return 1 end
    return cur.x as u64 * 100 + cur.keys * 10 + cur.ticks
end
```

The cursor moves by 40 and -3 to 37, sees two keys and two ticks, and stops
at `Quit` in element 6: 3700 + 20 + 2 = 3722.

### Declaring

- A case is a name with an optional `: type` for its payload. Case names
  are unique per union, so they need no module prefix.
- The tag, the case's index in declaration order, is a `u64` at offset 0,
  the payload one word at offset 8 (even for a `u8`): `sizeof(Event)` is
  16. A union without payloads is the tag alone, 8 bytes.
- A payload is a value type (integer, `bool`, pointer, `str`, procedure);
  a record is "union payloads must be value types; use a pointer".
- Like a record, a union lives in memory only and cannot be passed,
  returned, bound with `=`, compared or assigned as a whole; procedures
  take `@Event`. A static or a `var e: Event` starts zeroed, which is the
  first case with a zero payload, here `Key(0)`.

### Writing

`events[0] <- Event.Move(40)` is a union literal: the union, the case and
the payload; `Event.Tick` has none. A literal is the only way to give a
union a value, and it stores payload and tag together. Below, `ev` is any
place of type `Event`.

- A literal may only stand on the right of `<-` to a place of the same
  union. `e = Event.Tick`, or a literal as an argument or after `return`,
  is "a union value can only be assigned to a place of its type";
  `ev <- other` is "records and arrays cannot be assigned as a whole".
- `Event.Key` is "case 'Key' takes a payload", `Event.Tick(1)` "case 'Tick'
  takes no payload", `Event.Jump` "union 'Event' has no case 'Jump'", and
  `Event.Key(300)` "literal 300 does not fit u8".

### Reading with match and is

- `match e` takes a union place (`ev`, `events[i]`, `c.tok`, `p^`) or a
  pointer to one, such as `e: @Event`. The first arm whose case equals the
  tag runs; there is no fall-through.
- `case Key(k)` binds the payload to `k`, an immutable local of the payload
  type (`u8` here, `i64` for `dx`) that exists only in its arm. It is a
  copy, so the arm may overwrite the union it matches.
- A case without a payload cannot bind (`case Tick(t)` is "case 'Tick' has
  no payload to bind"); a case with one may leave it unbound. A second arm
  for a case is "case 'Key' is matched twice". A procedure with a result
  still ends with a `return`: the checker cannot tell if every arm returns.
- `ev is Quit` is a `bool` that tests the tag, on the same operands as
  `match`. It binds like `as`, tighter than `not`: `not ev is Quit` is
  `(not ev) is Quit`, "a value is needed here, found Event"; write
  `not (ev is Quit)`. There is no such test for a payload: `ev.Key` is
  "payloads are read with match".

### Every case, or else

Without `else`, a `match` must name every case. Delete the line of the
`Tick` arm and run the file again:

```
error: ../docs/course/examples/13-events.tmxl:21: match does not cover case 'Tick'
```

Line 21 is the `match`, and the first missing case is named. This is the
check the `if` chains lacked: a new case such as `Resize : u64` stops the
build at every `match` without `else` until it is handled.

`else` takes the cases without an arm (`limit_allows` below); with none
left it is "else is unreachable: every case is covered". A case added
later lands in `else` silently, so keep `else` for "all the rest".

## Where unions live

```
-- Lesson 13: a union with a pointer payload in record fields of an array, a local union passed with &, is and else (result: 224).
record Range
    lo : u64
    hi : u64
end

union Limit
    Free                          -- tag 0: any value; a zeroed Limit holds this case
    Max    : u64                  -- tag 1: at most this value
    Within : @Range               -- tag 2: a range is two words, so the payload points to one
end

record Setting
    name  : str
    limit : Limit                 -- tag at offset 8, payload at offset 16
end

static settings : [Setting; 3]
static ports : Range

-- True when the limit allows the value.
proc limit_allows(l: @Limit, v: u64) -> bool in any
    match l
    case Max(m) then return v <= m
    case Within(r) then return v >= r.lo and v <= r.hi
    else return true
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    ports.lo <- 1024
    ports.hi <- 65535
    settings[0].name <- "volume"
    settings[0].limit <- Limit.Max(11)
    settings[1].name <- "port"
    settings[1].limit <- Limit.Within(&ports)
    settings[2].name <- "title"               -- its limit stays zeroed: Free
    if not (settings[2].limit is Free) then return 1 end
    var allowed: u64 = 0
    for i in 0 .. 3 do
        if limit_allows(&settings[i].limit, 2222) then allowed <- allowed + 1 end
    end
    var probe: Limit                          -- a local union starts zeroed too
    probe <- Limit.Max(2000)
    if limit_allows(&probe, 2222) then return 2 end
    return allowed * 100 + sizeof(Setting)
end
```

The port and the title allow 2222, the volume does not; a `Setting` is a
`str` and a `Limit`, 24 bytes: 200 + 24 = 224.

- **Fields and arrays.** `settings[i].limit` is a place like any other, and
  `&settings[i].limit` is the `@Limit` that `limit_allows` takes.
- **Locals.** `match probe` and `probe is Max` work on the local itself; a
  procedure gets `&probe`, a `frame@Limit` for a `@Limit` parameter.
- **Out-parameters.** A union cannot be returned, so a procedure that fills
  one takes `out: @Limit` and writes `out^ <- Limit.Max(5)` (lesson 6).
- **Payloads larger than a word.** A range needs two words, a payload has
  one, so `Within : @Range` stores a pointer and `case Within(r)` binds it.
  The range must live as long as the union – `ports` is a static. For a
  local `var mine: Range`, `&mine` is a `frame@Range`, and
  `Limit.Within(&mine)` is "expected @Range, found frame@Range". Behind a
  pointer a union may refer to itself: `Neg : @Expr` in exercise 13.1.

## Two shorter forms

Since M10 cases that share a body go into one arm, `case Tick, Quit then`;
such an arm cannot bind a payload, because the payloads could differ. And
where straight-line code needs one payload, `if log[1] is Click(pos) then
... end` binds it for the branch (also in `elif`); the binding form is only
allowed as the whole condition of `if` or `elif`. `examples/13-forms.tmxl`
uses both:

```ml
-- Lesson 13: several cases in one arm and the is-binding (result: 337).
union Event
    Key   : u64
    Click : u64
    Tick
    Quit
end

static log : [Event; 4]

-- Tick and Quit share a body; a multi-case arm cannot bind a payload.
proc weight(e: @Event) -> u64 in any
    match e
    case Key(code) then
        return code
    case Click(pos) then
        return pos * 10
    case Tick, Quit then
        return 1
    end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    log[0] <- Event.Key(5)
    log[1] <- Event.Click(30)
    log[2] <- Event.Tick
    log[3] <- Event.Quit
    var sum: u64 = 0
    for i in 0 .. 4 do
        sum <- sum + weight(&log[i])
    end
    -- The binding form takes one payload out without a match.
    if log[1] is Click(pos) then
        sum <- sum + pos
    end
    return sum
end
```

The weights are 5, 300, 1 and 1, plus the 30 taken out with the binding:
337.

## What to try

- In `13-events.tmxl`, delete the line `events[6] <- Event.Quit`. The result
  is 1: the element stays zeroed, which is `Key(0)`, not `Quit`.
- In `13-limits.tmxl`, add `case Free then return true` above the `else`,
  then delete the `else` line.
- Swap `Free` and `Max` in `Limit`. The literals name their cases and keep
  working, but the title's zeroed limit now means `Max(0)`: result 1.

## Exercises

**13.1** Declare `union Expr` with `Num : i64`, `Add`, `Sub` and `Mul`
with the payload `@Bin`, and `Neg : @Expr`, where `record Bin` holds the
operands `l` and `r` of type `Expr`. Write `eval(e: @Expr) -> i64` with one
`match` that calls itself, build `(7 + 3) * -(4 - 10) - 18` in statics and
return its value. Expected result: 42.

**13.2** A door lock with the code 4-7-2: `union Lock` with `Locked : u64`
(correct digits so far), `Open : u64` (ticks until it locks again) and
`Alarm`, in `record Door` with counters for openings and mistakes.
`door_step(d: @Door, c: u8)` takes a digit as a key and `.` as a tick. A
locked door opens for 3 ticks after the third correct digit; a wrong digit
is a mistake and starts over, the third mistake raises the alarm. An open
door ignores keys, the alarm everything. Feed `"472...13472.9"` to a fresh
door and return `openings * 100 + mistakes * 10 + ticks left` (0 when not
open); check that `"123472"` ends in `Alarm`. Expected result: 222.

**13.3** Give the calculator of lesson 11 union tokens: `union CalcTok`
and one field `tok : CalcTok` replace the constants `CALC_END` ...
`CALC_BAD` and the fields `tok` and `num`, `calc_factor` becomes a `match`,
and the operator tests use `is`. The complete program returns the value of
`"(1 + 2) * -(3 - 17)"` and still rejects `"(1 + 2"`, `"1 / 0"` and
`"2 $ 3"`. Expected result: 42.

Solutions: [appendix](appendix-solutions.md#lesson-13).

See also: [types.md](../language/types.md#unions) ·
[statements.md](../language/statements.md#match) ·
[expressions.md](../language/expressions.md#union-literals) ·
[checker.md](../language/checker.md#unions-and-match) ·
`docs/decisions/0014-tagged-unions.md`
