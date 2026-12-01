# Lesson 9 – Procedure values and hooks

**Goal:** pass procedures around as values, keep them in variables, statics
and tables, and use the kernel's *hook* pattern, which lets a test swap
hardware for RAM without changing the code under test.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1). Contexts are lesson 3, pointers lesson 6.

## Procedure types

`proc(T1, T2) -> R in ctx` is the type of a procedure's address. `-> R` and
`in ctx` are optional; the context defaults to `any`. Naming a procedure
without calling it gives its value, and a value of procedure type is called
like a procedure:

```
-- Lesson 9: procedures as values in parameters, locals and statics (result: 30).
static values : [u64; 4] = [1, 2, 3, 4]
static step : proc(u64) -> u64 = double

proc double(x: u64) -> u64 in any
    return x * 2
end

proc square(x: u64) -> u64 in any
    return x * x
end

proc apply_twice(f: proc(u64) -> u64, x: u64) -> u64 in any
    return f(f(x))
end

-- Replaces each of the n values at a by f of the value.
proc map(a: @u64, n: u64, f: proc(u64) -> u64) in any
    for i in 0 .. n do
        a[i] <- f(a[i])
    end
end

proc kmain(u: u64) -> u64 in boot
    if apply_twice(double, 5) != 20 then return 100 end
    if apply_twice(square, 3) != 81 then return 101 end
    if step(7) != 14 then return 102 end
    step <- square
    if step(7) != 49 then return 103 end
    var f = double                -- a local of type proc(u64) -> u64
    f <- square
    map(&values[0], 4, f)
    return values[0] + values[1] + values[2] + values[3]
end
```

- Parameters (`f` in `apply_twice`), locals (`var f = double`), statics
  (`step`), record fields and array elements can hold procedure values.
- A static of procedure type may be initialized with a procedure name;
  everything else is set at run time with `<-`.
- A procedure fits a procedure type when the parameter and result types are
  equal and its context is `any` or the type's context. An `in any`
  procedure therefore fits every type with the right signature.
- A procedure value is only an address. It captures nothing – there are no
  closures – so whatever state it needs lives in statics or comes in
  through its parameters.

## Hooks

Code that a test must be able to replace is reached through a static of
procedure type, a *hook*, with a harmless default named `<name>_unset`.
From the kernel's TCP module:

```
proc tcp_random_unset() -> u32 in any
    return 0
end

-- Source of initial sequence numbers; net_init points it at the random pool.
static tcp_random : proc() -> u32 = tcp_random_unset
```

At start-up the kernel points the hook at the real implementation
(`tcp_random <- net_random_u32`). A test points it at a stand-in instead.
This is how the kernel's host tests run code that normally needs hardware:

- `kernel/tests/shell_test.tmxl` gives a shell instance a capturing output
  procedure, `cap_write`, and checks every byte the shell writes;
- the same test sets `blk_read <- ram_read` and `blk_write <- ram_write`,
  so the file system runs on a 2 MiB static array instead of a virtio disk.

Objects with several instances carry their hooks as record fields: every
`Shell` has a `write : proc(@u8, u64)` field, and `s.write(p, n)` calls it.
Over SSH that field points at the code that sends bytes to your terminal.

The example below has both sides in one file: a small module that reports
a temperature through an output hook, and a test that installs a capture
buffer and checks the text.

```
-- Lesson 9: an output hook with a harmless default, pointed at a capturing stand-in as the kernel tests do (result: 0).

-- Module side: all output goes through this hook; the default throws it away.
static report_write : proc(@u8, u64) = report_write_unset

proc report_write_unset(p: @u8, n: u64) in any
end

proc report_str(s: str) in any
    if s.len != 0 then report_write(&s.bytes[0], s.len) end
end

proc report_dec(v: u64) in any
    var digits: [u8; 20]
    var n = v
    var i: u64 = 20
    loop
        i <- i - 1
        digits[i] <- (n % 10) as u8 + '0'
        n <- n / 10
        if n == 0 then break end
    end
    report_write(&digits[i], 20 - i)
end

-- The code under test writes one line such as "temp 21 C".
proc report_temp(t: u64) in any
    report_str("temp ")
    report_dec(t)
    report_str(" C\n")
end

-- Test side: a capture buffer that the hook fills.
const CAP_MAX: u64 = 64

static cap : [u8; 64]
static cap_len : u64

proc cap_write(p: @u8, n: u64) in any
    for i in 0 .. n do
        if cap_len < CAP_MAX then
            cap[cap_len] <- p[i]
            cap_len <- cap_len + 1
        end
    end
end

-- True when the capture holds exactly the bytes of s.
proc cap_is(s: str) -> bool in any
    if cap_len != s.len then return false end
    for i in 0 .. s.len do
        if cap[i] != s.bytes[i] then return false end
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    report_temp(5)
    if cap_len != 0 then return 1 end
    report_write <- cap_write
    report_temp(21)
    if not cap_is("temp 21 C\n") then return 2 end
    cap_len <- 0
    report_temp(0)
    if not cap_is("temp 0 C\n") then return 3 end
    cap_len <- 0
    report_dec(18446744073709551615)
    if not cap_is("18446744073709551615") then return 4 end
    return 0
end
```

The first `report_temp(5)` goes to the default hook and disappears; after
`report_write <- cap_write` every byte lands in `cap`. `report_dec` builds
the digits backwards in a local array and hands the filled part to the hook
– `&digits[i]` is a `frame@u8` passed to a `@u8` parameter, which is
allowed because the hook uses the bytes before `report_dec` returns.

The result is 0 because the program is written as a test: each check
returns its own number when it fails. Lesson 10 makes that style explicit.

## What to try

- Assign `report_write <- report_str` in `09-hooks.tmxl`. The message is
  `expected proc(@u8, u64), found proc(str)`.
- In `09-procvalues.tmxl`, declare `proc triple(x: u64) -> u64 in boot` and
  write `step <- triple`. The message is
  `expected proc(u64) -> u64, found proc(u64) -> u64 in boot`: the type of
  `step` means `in any`.
- Add a check that `report_temp(100)` produces `"temp 100 C\n"`.

## Exercises

**9.1** Write `count_if(a: @u64, n: u64, pred: proc(u64) -> bool) -> u64`
and two predicates, `is_even` and `is_big` (greater than 10). For the static
array `[3, 12, 7, 20, 8, 15]` return
`count_if(..., is_even) * 10 + count_if(..., is_big)`. Expected result: 33.

**9.2** Fill a static table `[proc(u64, u64) -> u64; 4]` at run time with
procedures for addition, subtraction, multiplication and division. Then run
a small program: start with 7 and apply, in this order, add 5, multiply by
3, subtract 4 and divide by 2, each step taken from the table by an opcode
stored in a static array. Expected result: 16.

**9.3** Write a module side with a hook `clock_now : proc() -> u64` whose
default returns 0, and `timeout_expired(start: u64, limit: u64) -> bool`.
Then write a test side with a fake clock that returns a static the test
sets, and check four situations with distinct failure numbers. Expected
result: 0.

Solutions: [appendix](appendix-solutions.md#lesson-9).

See also: [types.md](../language/types.md#procedure-types) ·
[style.md](../language/style.md#hooks-for-tests) ·
[tooling.md](../language/tooling.md#host-tests)
