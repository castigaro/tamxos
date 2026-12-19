# Statements

A procedure body is a block of statements, normally one per line. TamXL
has two ways to introduce a local (`=` and `var`), one way to change
something (`<-`, also as a compound assignment such as `+=`), calls, `if`,
`match`, three loops that may carry a label, `break`, `continue` and
`return`. This page describes each statement; the syntax is in
[grammar.md](grammar.md#statements).

## Blocks and scopes

The body of a procedure, of each `if` branch, of each `match` arm and of
each loop is a block.
Every block opens a scope: a local is visible from its declaration to the
end of the block that contains it. The binding of a `case Circle(r)` arm
and of an `if s is Circle(r) then` branch lives in a scope around that
arm's or branch's block.

- Declaring a name twice in the same block is "'x' is already defined in
  this block". An inner block may declare a name again; the inner one hides
  the outer one until the inner block ends.
- Locals hide parameters, constants, statics and procedures of the same
  name.
- Every local gets its own slot in the stack frame for the whole procedure;
  slots are not shared between blocks.

```
proc kmain(u: u64) -> u64 in boot
    x = 1
    if x == 1 then
        x = 2                 -- a new x, visible to the end of this branch
    end
    return x                  -- 1
end
```

## Binding with =

`name = expr` binds an immutable local. Its type is the type of the
expression; an integer literal without context makes it a `u64`.

```
nibble = (v >> (60 - i * 4)) & 0xF        -- serial.tmxl
d = &pci_devices[pci_device_count]        -- pci.tmxl: a @PciDevice
```

A binding cannot be the target of `<-` ("'nibble' was bound with '=' and
cannot change; declare it with var"). The binding form takes no type
annotation; write `x = 5 as u8` or use `var x: u8 = 5`. The value must be
a value type, so records and arrays cannot be bound.

## var

`var` declares a mutable local in one of three forms:

| Form | Type | Initial value |
| --- | --- | --- |
| `var name: T = expr` | `T` | `expr`, which must have type `T` |
| `var name = expr` | type of `expr` | `expr` |
| `var name: T` | `T` | zero |

```
var digits: [u8; 20]          -- serial.tmxl: 20 zero bytes on the stack
var n = v
var i: u64 = 20
```

- A local of record, union or array type is declared without a value and
  is zero-filled ("records and arrays cannot be initialized; declare them
  without a value"). A zeroed union holds its first case with a zero
  payload.
- The zeroing happens each time the statement runs, so a `var` inside a loop
  starts at zero on every iteration.
- `u16be` and `u32be` locals are not allowed with a value; declare them as
  `u16` or `u32`.
- `<-` to a local writes the whole 64-bit slot, and a read of a local
  extends from the local's type, so a narrow local reads back correctly
  also after a store through a `frame@` pointer
  ([codegen.md](codegen.md#stack-frames)).

## Mutation with <-

`target <- expr` and its compound forms ([below](#compound-assignment))
are the only statements that change memory. The target must be a place:

| Target | Example |
| --- | --- |
| a `var` local | `n <- n / 10` |
| a static | `pci_device_count <- pci_device_count + 1` |
| a dereference | `slot^ <- base` |
| an element through a pointer, of an array or of an arena | `digits[i] <- (n % 10) as u8 + '0'`, `nodes[i].value <- 0` |
| a field through a pointer or of a record place | `d.bus <- bus`, `gdtr.limit <- 23` |
| a union place, with a union literal | `shape <- Shape.Circle(5)`, `p^ <- Shape.Empty` |

```
proc serial_put_dec(v: u64) in any       -- serial.tmxl
    var digits: [u8; 20]
    var n = v
    var i: u64 = 20
    loop
        i <- i - 1
        digits[i] <- (n % 10) as u8 + '0'
        n <- n / 10
        if n == 0 then break end
    end
    while i < 20 do
        serial_putc(digits[i])
        i <- i + 1
    end
end
```

Rules:

- The value must have the target's type. For a big-endian field the value
  is a `u16` or `u32` and the store swaps the bytes.
- Parameters, `=` bindings, constants and procedures cannot be assigned, and
  records, arrays and unions cannot be assigned as a whole. A union place
  takes only a literal of its own union, which writes the payload and the
  tag ([expressions.md](expressions.md#union-literals)).
- A store through a `port@` pointer is an `out` instruction, one through
  `phys@` is rejected, one through `mmio@` is emitted exactly as written.
- A `frame@` pointer may only be assigned to a `var` local, never to a
  static, a field or through a pointer.
- A `guest@` pointer may only be assigned to a `var` local, which then
  starts fresh ([types.md](types.md#guest-pointers)); a store through a
  `guest@` pointer is rejected.
- The target's address is computed first, then the value, then the store
  happens.

## Compound assignment

`target op= expr` (M105, ADR 0155) works like `target <- target op expr`,
but the place is evaluated once: its index, a call in it and the
pointer it goes through are evaluated a single time.

| Operator | Meaning |
| --- | --- |
| `+=`, `-=`, `*=`, `/=`, `%=` | arithmetic |
| `&=`, `\|=`, `xor=` | bitwise |
| `<<=`, `>>=` | shifts |

```
x += 1
table[next_index()] *= 3       -- next_index runs once
p.len |= 0x100                 -- a big-endian field: swapped on load and store
```

- The order is: the target's address, the load of the target, the value,
  the operator, the narrowing to the target's width, the store.
- The target follows the rules of `<-`: a `var` local, a static or a
  place behind a pointer, of an array or of a record place; a `guarded`
  static only inside `locked`, a `shared` static never directly. The
  messages are those of `<-`.
- The operator follows the rules of `target op expr`: both sides of the
  same integer type (a shift takes any integer type on the right), `+ -
  * /` also on `f32` and `f64`, a `secret` side makes the result secret,
  and division by or of a secret value is refused. `bool`, pointer, `str`
  and aggregate targets get the operator's message ("+ needs two integers
  of the same type, found bool and bool"). A literal on the right takes
  the target's type.
- On a `mmio@` place it is one load and one store in this order, on a
  `port@` place one `in` and one `out`; a big-endian field swaps its bytes
  on both. In a run program the address is checked once.
- A narrow value wraps like the operator does: a `u8` at 100 after
  `+= 200` holds 44.
- `xor=` is one token: the word `xor` followed directly by `=` and no
  second `=` ([lexical.md](lexical.md#operators-and-punctuation)).

## Calls

A call may stand alone; a result it returns is discarded. No other
expression may be a statement ("only calls can stand alone as statements").

```
serial_line("kernel: entered kmain")
cpu.lgdt(trust u64 &gdtr)
s.write(&s.line[s.cmd_start], s.cmd_len)
arena.reset(compile)
```

`arena.reset(L)` has no value and is always a statement of this kind, in
a `thread` or `boot` procedure ([intrinsics.md](intrinsics.md#arena)).

## if

```
if vendor == PCI_VENDOR_NONE then
    return false
elif d.header == 0 then
    bars <- 6
else
    bars <- 0
end
```

Each condition must be a `bool`. Any number of `elif` branches and one
optional `else` branch may follow; the whole statement ends with one `end`.
`then` stands on the line of its condition. Short forms on one line are
common: `if n == 0 then break end`,
`if hi < 10 then serial_putc('0') else serial_putc('a') end`.

A condition `u is Case(x)` tests the tag of a union and binds the payload
for the branch (ADR 0015):

```
proc size(s: @Shape) -> u64 in any
    if s is Circle(r) then
        return r * r              -- r: the u64 payload of Circle
    elif s is Rect(p) then
        return p.a * p.b          -- p: the @Pair payload of Rect
    end
    return 0
end
```

- The binding form must be the whole condition of `if` or `elif`
  (parentheses around it are allowed). Anywhere else – the condition of
  `while`, an operand of `and`, `or` or `not`, a binding, an argument, a
  `return` value – it is "a binding on is is only allowed as the condition
  of if or elif", reported at the line of `is`.
- `u` is a union place or a `@U`, `frame@U` or arena `A@U` pointer as
  for `match` ([expressions.md](expressions.md#is)), and the case must
  exist.
- The case must have a payload ("case 'Empty' has no payload to bind");
  `x` is an immutable local of the payload type, visible in that branch
  only, not in the following `elif` conditions, their branches or
  `else`.

## match

```
proc area(s: @Shape) -> u64 in any
    match s
    case Circle(r) then
        return r * r
    case Rect(p) then
        return p.a * p.b
    case Empty then
        return 0
    end
    return 0
end
```

`match` reads a union, or an integer or a `bool`
([below](#match-on-integers-and-bools)). The subject of a union match is
a union place (`shape`, `holder.kind`, `shapes[i]`, `p^`) or a `@U`,
`frame@U` or arena `A@U` pointer; anything that is neither this nor an
integer or a `bool` is "match needs a union, an integer, a bool or a
pointer to a union, found f64". The subject is evaluated once. Then the
arms are tried in source order and the first whose case equals the tag
runs; there is no fall-through.

- Each `case` names one or more cases of the subject's union ("union
  'Shape' has no case 'Square'"), and every case appears at most once in
  the whole `match` ("case 'Circle' is matched twice"). An item that is
  not a case name, such as a number or a range, is "expected a case
  name".
- `case Neg, Nop then` runs one arm for several cases. Each listed case
  counts for the duplicate and coverage rules, and such an arm cannot
  bind ("a binding needs a single case", a parse error).
- `case Circle(r)` binds the payload to `r`, an immutable local of the
  payload type that is visible only in that arm. A case without a payload
  cannot bind ("case 'Empty' has no payload to bind"); a case with one may
  leave it unbound.
- Without `else`, every case must have an arm ("match does not cover case
  'Rect'", naming the first missing case in declaration order). With
  `else`, the `else` block runs for the cases without an arm, and it is an
  error when there are none ("else is unreachable: every case is
  covered").
- `then` stands on the line of its `case`. An arm may end directly before
  the next `case`, so one-line arms such as `case Empty then return 0` work
  as for `if`.

The checker cannot tell whether a procedure returns from every arm, so a
procedure with a result still ends with a `return`
([declarations.md](declarations.md#proc)).

## match on integers and bools

```
proc classify(c: u8) -> u64 in any
    match c
    case 'a' ..= 'z', 'A' ..= 'Z' then return 1
    case '0' ..= '9' then return 2
    case ' ', '\t' then return 3
    else return 0
    end
    return 0
end
```

`match` on a value of an integer type, a named integer type or `bool`
(M106, ADR 0156) runs the first arm one of whose items holds the value.
An item is a constant, `lo .. hi` (from `lo` up to `hi - 1`) or `lo ..=
hi` (from `lo` up to `hi`); `..=` is one token
([lexical.md](lexical.md#operators-and-punctuation)).

- The subject is evaluated once into a hidden slot of the frame; a
  big-endian field reads as its `u16` or `u32` value. A `secret` subject
  is "secret values cannot steer control flow".
- Every item and both ends of a range are compile-time constants
  ("expected a compile-time constant") of the subject's type; a literal
  takes that type, a constant of a named type must be of that named type
  ("expected Small, found i32").
- A range holds at least one value: `5 .. 5` and `6 ..= 5` are "empty
  range 5 .. 5" and "empty range 6 ..= 5". Signed types order their
  values signed: `-5 ..= -1` holds five values.
- No value may be matched twice, in one arm or in two ("value 5 is matched
  twice", naming the smallest such value at the arm of its second item).
- Without `else`, every value of the type must be held by an item
  ("match does not cover 7", naming the smallest missing value, signed for
  a signed type, `true` or `false` for a `bool`). With `else`, its block
  runs for the values no item holds, and it is "else is unreachable:
  every value is covered" when there are none. So `0 ..= 255` covers a
  `u8` and `true` and `false` cover a `bool`; a match on a wider type
  usually ends with `else`.
- An arm cannot bind: `case Some(v)` in such a match is "a binding needs a
  union case".
- The arms are tried in source order and none falls through; the items
  of an arm are compared in their order. M110 turns dense matches into
  jump tables.

```
match level
case LOW ..= -1 then n <- 1          -- LOW: a constant of the named type Level
case 0 then n <- 2
case 1 ..= HIGH then n <- 3
else n <- 4
end
```

## while

```
while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
```

The condition is a `bool`, evaluated before each iteration. Like `loop`
and `for`, a `while` may carry a label
([break and continue](#break-and-continue)).

## loop

`loop ... end` repeats its body until a `break` or a `return` leaves it.

```
loop cpu.hlt() end
```

## for

```
for i in 0 .. s.len do
    serial_putc(s.bytes[i])
end
```

`for i in a .. b do ... end` runs the body for `i = a, a + 1, ..., b - 1`
(a half-open range); it does not run at all when `a >= b`. Three
additions change the range and the order (M106, ADR 0156):

| Form | Values of `i` |
| --- | --- |
| `for i in a .. b` | `a, a + 1, …, b - 1` |
| `for i in a ..= b` | `a, a + 1, …, b` |
| `for i in a .. b by s` | `a, a + s, …` while below `b` |
| `for i in a ..= b by s` | `a, a + s, …` while not above `b` |
| `for i in a .. b reverse` | `b - 1, b - 2, …, a` |
| `for i in a ..= b reverse` | `b, b - 1, …, a` |
| `for i in a ..= b by s reverse` | `b, b - s, …` while not below `a` |

```
for c in 0 as u8 ..= 255 do          -- 256 times: the counter never wraps
    table[c] <- c
end
for i in 0 ..= n by 2 reverse do     -- n, n - 2, ..., down to 0 or 1
    s += i
end
```

- The counter's type is the type of `a`; `b` must have the same type. A
  literal `a` is a `u64`, so with a `u32` limit the range is written
  `for i in 0 as u32 .. n do` (otherwise "expected u64, found u32").
- `a` and `b` are evaluated once, before the first iteration; changing what
  `b` was computed from does not change the number of iterations.
- `i` is immutable inside the body and visible only there.
- `by s` takes a constant `s` above 0 of the counter's type ("for step
  must be a constant above 0"); without it the step is 1. `reverse` runs
  the same range from its top down.
- The range is empty when `a >= b` for `..` or `a > b` for `..=`, so
  `for i in 0 .. 0 reverse` and `for i in 1 ..= 0` do not run. For `i8`,
  `i16`, `i32` and `i64` counters the comparisons are signed.
- The counter never wraps: after the body the loop ends when fewer than
  `s` values are left to the end of the range, so `for c in 0 as u8 ..=
  255` runs 256 times and a `reverse` loop ends at `a`, also at 0 or at
  the smallest `i64`.
- `by` and `reverse` are words only after the end of the range; they stay
  free as names, also as the range's end (`for i in 0 .. by do`).

```
proc sum_below(n: u32) -> u64 in any
    var s: u64 = 0
    for i in 0 as u32 .. n do
        s <- s + i as u64
    end
    return s
end
```

## locked

```
static m : u64 shared
static count : u64 guarded by m

proc bump() in worker
    locked m do
        count <- count + 1
    end
end
```

`locked m do ... end` (M51) runs its body with the lock `m` taken: it
calls `lock_take(&m)` before the body and `lock_give(&m)` after it,
procedures that [lib/thread.tmxl](../../lib/thread.tmxl) provides
("locked needs the procedures lock_take and lock_give of
lib/thread.tmxl"). Inside, the statics guarded by `m` may be used.

- `m` is a shared static of type `u64` ("locked needs a shared static of
  type u64, found 'x'").
- A lock is not taken twice in one place ("lock 'm' is already held
  here"); two different locks nest.
- The body cannot leave early: `return` is "return cannot leave locked
  m; the lock would stay taken", and `break` or `continue` of a loop
  around the statement is "break and continue cannot leave locked m";
  loops inside the body are free.
- `locked` is a word only at the start of a statement followed by a
  name, so it stays free as a name elsewhere.

## enter

```
domain fs
static files : u64 in fs

proc add_file() in fs
    files <- files + 1
end

proc cmd_touch() in thread
    enter fs do
        add_file()
    end
end
```

`enter d do ... end` (M53) runs its body inside the domain `d`: it calls
`domain_enter(&domain d)` before the body and `domain_leave(&domain d)`
after it ("enter needs the procedures domain_enter and domain_leave"),
and the checker checks the body in the context `d`
([types.md](types.md#domains)). The locals of the code around it stay
usable; values come out through `var` locals declared before.

- `enter` stands in `boot`, `thread`, `core`, `worker` and `any` code,
  never in `irq` ("enter cannot be used in context irq"), and in a domain
  only for a domain that comes before it ("domain fs cannot enter net,
  which does not come before it (domain fs after net)").
- A domain is not entered twice ("domain fs is entered already here").
- The body cannot leave early: "return cannot leave enter fs; the domain
  would stay taken", the same for `break` and `continue`.
- `arena.reset` of a lifetime that is a domain stands right inside an
  `enter` of it from `thread`, `boot` or `core`.
- `enter` is a word only at the start of a statement followed by a name.

## break and continue

`break` leaves the innermost enclosing loop, `continue` starts its next
iteration (for `for`, the counter moves by its step first, and the loop
ends when the range is done). Outside a loop both
are "break and continue need an enclosing loop".

A label before `while`, `loop` or `for` names the loop (M105); `break
name` and `continue name` then leave or continue that enclosing loop
instead of the innermost one:

```
outer: for i in 0 .. rows do
    for j in 0 .. cols do
        if cell(i, j) == 0 then continue outer end
        if cell(i, j) == 9 then break outer end
    end
end
```

- A label is `name:` directly before `while`, `loop` or `for` on the same
  line; before anything else it is the parser's "a label stands before
  while, loop or for".
- Labels have a name space of their own per procedure: a local, a
  parameter or a procedure may carry the same name.
- `break name` and `continue name` refer to the enclosing loop of that
  name ("unknown loop label 'x'"); a loop cannot repeat the label of a
  loop around it ("loop label 'x' is already used by an enclosing loop"),
  but a loop after it may use the label again.
- Leaving `locked` or `enter` through a label is refused as without one
  ("break and continue cannot leave locked m; the lock would stay
  taken").

## return

`return expr` returns a value from a procedure with a result; `return`
alone leaves a procedure without one.

- The value must have the declared result type. Returning a value from a
  procedure without a result is "this procedure returns nothing"; a bare
  `return` in a procedure with a result is "return needs a value here".
- A `frame@` pointer cannot be returned.
- A bare `return` must be followed by a newline, `end` or the end of the
  file. `if c then return else ... end` on one line does not parse (the
  parser tries to read `else` as the value); put the `return` on its own
  line or swap the branches.
- The checker does not require a `return` at the end of a procedure with a
  result ([declarations.md](declarations.md#proc)).

## Not in the language

`goto`, `++` and `--` do not exist: labelled loops and, later, `defer`
cover what `goto` is used for, `--` starts a comment, and `x += 1` is the
same code as an increment (ADR 0155). `defer` comes with roadmap 9
([roadmap9.md](../roadmap9.md)).

See also: [grammar.md](grammar.md) · [expressions.md](expressions.md) ·
[checker.md](checker.md) · [codegen.md](codegen.md)
