# Statements

A procedure body is a block of statements, normally one per line. TamXL
has two ways to introduce a local (`=` and `var`), exactly one way to change
something (`<-`), calls, `if`, `match`, three loops, `break`, `continue` and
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

`target <- expr` is the only statement that changes memory. The target must
be a place:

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

There are no compound assignments (`+=`) and no increment operators.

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

`match` reads a union. The subject is a union place (`shape`,
`holder.kind`, `shapes[i]`, `p^`) or a `@U`, `frame@U` or arena `A@U`
pointer; anything else is "match needs a union or a pointer to one,
found u64". The subject is evaluated once. Then the arms are tried in source order and the first
whose case equals the tag runs; there is no fall-through.

- Each `case` names one or more cases of the subject's union ("union
  'Shape' has no case 'Square'"), and every case appears at most once in
  the whole `match` ("case 'Circle' is matched twice").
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

## while

```
while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
```

The condition is a `bool`, evaluated before each iteration.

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
(a half-open range); it does not run at all when `a >= b`.

- The counter's type is the type of `a`; `b` must have the same type. A
  literal `a` is a `u64`, so with a `u32` limit the range is written
  `for i in 0 as u32 .. n do` (otherwise "expected u64, found u32").
- `a` and `b` are evaluated once, before the first iteration; changing what
  `b` was computed from does not change the number of iterations.
- `i` is immutable inside the body and visible only there.
- The step is always 1; there is no reverse or stepped form. For `i32` and
  `i64` counters the end test is signed.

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
iteration (for `for`, the counter is incremented first). Outside a loop both
are "break and continue need an enclosing loop". There are no labels.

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

`defer`, `goto`, labeled loops, compound assignment and `++` do not exist;
`defer` is planned for v1.

See also: [grammar.md](grammar.md) · [expressions.md](expressions.md) ·
[checker.md](checker.md) · [codegen.md](codegen.md)
