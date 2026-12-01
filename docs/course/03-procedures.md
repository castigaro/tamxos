# Lesson 3 – Procedures

**Goal:** split a program into procedures with parameters and results,
keep state in statics, and understand the one rule about contexts.

A program is a file whose entry is `proc kmain(u: u64) -> u64 in boot`; its
result is what `kmain` returns (lesson 1). Values are bound with `=`,
variables declared with `var` and changed with `<-` (lesson 2).

## Declaring and calling procedures

A procedure is written `proc name(a: T, b: U) -> R in ctx`, followed by its
statements on the next lines and `end`. A call is `name(x, y)`.

- Parameters are written `name: type`. Inside the body they behave like
  `=` bindings: they cannot be changed
  (`parameter 'x' cannot be assigned`). Copy one into a `var` when you
  need to.
- `-> T` declares the result type; `return expr` leaves the procedure with
  a value of that type.
- A procedure without `-> T` returns nothing. A call of it stands alone as
  a statement; using it as a value is `a value is needed here, found unit`.
  A bare `return` leaves such a procedure early.
- Procedures may be declared in any order and in any file of the program;
  `kmain` may call a procedure that comes later. They may call themselves
  (lesson 4). There is no overloading and there are no default arguments.

```
-- Lesson 3: procedures with parameters and results, declared in any order (result: 5224).
proc kmain(u: u64) -> u64 in boot
    return box_surface(2, 3, 4) * 100 + box_volume(2, 3, 4)
end

proc area(w: u64, h: u64) -> u64 in any
    return w * h
end

-- Surface of a box: two of each of its three different faces.
proc box_surface(w: u64, h: u64, d: u64) -> u64 in any
    return 2 * (area(w, h) + area(h, d) + area(w, d))
end

proc box_volume(w: u64, h: u64, d: u64) -> u64 in any
    return area(w, h) * d
end
```

The surface is 2 × (6 + 12 + 8) = 52 and the volume 24, so the result is
5224.

One trap: the compiler does not check that a procedure with a result
returns on every path. Falling off the end returns whatever happens to be
in the result register. End every such procedure with a `return`.

## Statics

A procedure without a result does its work by changing something that
outlives the call. The simplest such thing is a *static*, a global
variable, declared at the top level as `static calls : u64`. A static without an initializer starts at zero; `static limit : u64 = 10`
starts at 10. Every procedure can read and change it with `<-`. Statics are
how TamXOs modules keep their state – there is no heap allocation behind
the programmer's back.

```
-- Lesson 3: procedures without a result change a static; boot code may call boot and any code (result: 13).
static calls : u64
static weight : u64

proc count_call() in any
    calls <- calls + 1
end

proc add_weight(w: u64) in any
    count_call()
    weight <- weight + w
end

-- Start-up work: only boot code may call it.
proc setup() in boot
    add_weight(5)
end

proc kmain(u: u64) -> u64 in boot
    setup()
    add_weight(3)
    add_weight(2)
    return weight + calls
end
```

`setup` adds 5, `kmain` adds 3 and 2, and `count_call` runs three times:
10 + 3 = 13.

## Contexts

Every procedure has a context that says when it may run:

| Context | Meaning |
| --- | --- |
| `boot` | start-up code; `kmain` must be `in boot` |
| `irq` | interrupt handlers |
| `thread` | thread code; since M14 the kernel's path to the shell commands |
| `any` | code that is safe everywhere; the default when `in` is left out |

The rule: **a procedure may call procedures of its own context and `in any`
procedures.** `kmain` (boot) may call `setup` (boot) and
`add_weight` (any); `add_weight` may call `count_call` (any) but not
`setup`. The checker enforces this – a call from an `in any` procedure to
an `in boot` one is `cannot call 'setup' (context boot) from context any`.
In the kernel this keeps interrupt handlers (`in irq`) from reaching
start-up code. For your own programs it means: write helpers `in any`, as
the kernel does, and write it out even though it is the default.

Since M14 the rule has two additions, and nothing else is allowed: a
`boot` procedure may also call `thread` procedures, and an arena's
lifetime is a context of its own that `boot` and `thread` procedures may
call into (lesson 16). M37 added the context `core` for the kernel's code
on the machine's other cores; nothing in the course needs it, and
[types.md](../language/types.md#the-context-core) explains it.

## What to try

- In `03-statics.tmxl`, call `setup()` from `add_weight` and read the message.
- Give `area` a third parameter but leave the calls unchanged; the message
  is `call takes 3 arguments, 2 given`.
- Remove `return` from `box_volume`. The program still compiles – and its
  result becomes unpredictable.

## Exercises

**3.1** Write `cube(x: u64) -> u64` and `sum_of_cubes(a: u64, b: u64) -> u64`,
which calls `cube` twice, and return `sum_of_cubes(3, 4)`. Expected result:
91.

**3.2** This program does not compile. Read the message, fix the program
with the smallest change and run it. Expected result: 20.

```
-- Exercise 3.2 as given: it does not compile.
proc double(x: u64) -> u64 in boot
    return x * 2
end

proc quadruple(x: u64) -> u64
    return double(double(x))
end

proc kmain(u: u64) -> u64 in boot
    return quadruple(5)
end
```

**3.3** Keep an account balance in a static. Write `deposit(amount: u64)`
and `withdraw(amount: u64)`, both without a result, then deposit 100 and
50, withdraw 30, deposit 5 and return the balance. Expected result: 125.

Solutions: [appendix](appendix-solutions.md#lesson-3).

See also: [declarations.md](../language/declarations.md#proc) ·
[types.md](../language/types.md#contexts) ·
[statements.md](../language/statements.md#return)
