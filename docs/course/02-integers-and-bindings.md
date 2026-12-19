# Lesson 2 – Integers and bindings

**Goal:** name values, change variables, compute with the integer types,
and know where TamXL differs from C: types never mix, every operation
wraps, and conversions are written out.

As in lesson 1, a program is a file with a procedure
`proc kmain(u: u64) -> u64 in boot`; its result is the value `kmain`
returns. Run the examples with
`cargo run -q --release -- run <file>` from `seed/`, or with `run <file>` in
the TamXOs shell.

## Integer types

| Type | Size | Range |
| --- | --- | --- |
| `u8` | 1 byte | 0 to 255 |
| `u16` | 2 bytes | 0 to 65535 |
| `u32` | 4 bytes | 0 to 4294967295 |
| `u64` | 8 bytes | 0 to 18446744073709551615 |
| `i32` | 4 bytes | -2147483648 to 2147483647 |
| `i64` | 8 bytes | -9223372036854775808 to 9223372036854775807 |

The signed `i8` and `i16` and numbers with a fraction, `f64` and `f32`,
came after the course; the language manual describes them
([types.md](../language/types.md#integers),
[types.md](../language/types.md#floating-point)). `u64` is the everyday type
for counts, sizes and indices; the narrow types describe storage such as
bytes in a buffer or fields of a hardware register.

## Bindings and variables

TamXL has two ways to introduce a local name and one way to change
something:

- `name = expr` **binds** a name to a value. The binding never changes, and
  its type is the type of the expression.
- `var name: T = expr` declares a **variable**. `var name = expr` takes the
  type from the value, `var name: T` starts at zero.
- `target <- expr` **changes** a variable (or a static, a field, an array
  element – later lessons). It is the only statement that changes anything,
  also as `x += 1` and its siblings
  ([statements.md](../language/statements.md#compound-assignment)); there is
  no `++`.

```
-- Lesson 2: bindings with =, variables with var and the mutation <- (result: 55).
proc kmain(u: u64) -> u64 in boot
    n = 10                        -- an immutable binding; the literal makes it a u64
    triangle = n * (n + 1) / 2    -- 55: * and / bind tighter than +
    var check: u64 = 0            -- a variable with a type and a start value
    check <- check + n            -- <- is the only way to change it: 10
    check <- check * 11           -- 110
    check <- check / 2            -- 55
    var rest: u64                 -- without a value a variable starts at 0
    rest <- triangle % 7          -- 55 = 7 * 7 + 6, so rest is 6
    var steps = 3                 -- the type comes from the value: u64
    steps <- steps - 1
    return check + rest - steps * 3
end
```

A binding has no type annotation. To get a `u8` binding write
`x = 5 as u8`, or use `var x: u8 = 5`. Trying to change a binding is an
error that tells you what to do:
`'x' was bound with '=' and cannot change; declare it with var`.

## Literals take the type they are given

A literal such as `200` has no type of its own. It takes the type the
context expects – the declared type of a `var`, the type of the other
operand, the parameter type in a call – and must fit it: `var b: u8 = 300`
is `literal 300 does not fit u8`. Where nothing is expected, as in `n = 10`,
a literal is a `u64`. A character literal like `'0'` is just another way to
write a number (48).

## Types never mix

Both operands of `+`, `-`, `*`, `/`, `%`, of the bitwise operators and of
comparisons must have the same type. Adding a `u8` and a `u16` is the error
`+ needs two integers of the same type, found u8 and u16`. Convert with
`as`:

| Expression | Value |
| --- | --- |
| `small as u64` with `small: u8 = 44` | 44 |
| `300 as u8` | 44 (the word is cut to 8 bits) |
| `t as u64` with `t: i64 = -1` | 0xFFFFFFFFFFFFFFFF |
| `true as u8` | 1 |

`as` converts between integer types (and from `bool`), never between
pointers; lesson 6 has `trust` for those.

## Every operation wraps

Arithmetic is done in 64 bits and the result is cut back to the operand
type, so `u8` arithmetic wraps at 256: 200 + 100 is 44. Unary minus on an
unsigned type wraps too, which is how `var b: u8 = -1` gives 255. Signed
types follow two's complement; `/` truncates toward zero and `%` takes the
sign of the dividend, so -7 / 2 is -3 and -7 % 2 is -1. Shifts work on the
64-bit word and are cut to the type as well.

```
-- Lesson 2: integer types, wrapping, conversions with as and signed division (result: 44255).
proc kmain(u: u64) -> u64 in boot
    var small: u8 = 200
    small <- small + 100          -- 300 does not fit in 8 bits and wraps to 44
    var all_ones: u8 = -1         -- unary minus wraps for unsigned types: 255
    wide = small as u64 * 1000    -- as widens before the u64 multiplication: 44000
    var t: i64 = -7
    q = t / 2                     -- signed division truncates toward zero: -3
    r = t % 2                     -- the remainder takes the dividend's sign: -1
    mask = 0xABCD & 0xFF          -- bitwise and keeps the low byte: 0xCD
    bits = 1 << 4 | 1             -- << binds tighter than |: 17
    sane = q + 3 + r + 1          -- 0 when q and r are what the comments say
    return wide + all_ones as u64 + sane as u64 + (mask - 0xCD) + (bits - 17)
end
```

The `sane` line is a habit worth copying: a program checks its own
intermediate values and folds the outcome into the result, so a wrong
comment would show as a wrong result.

## Operators and precedence

| Level (low to high) | Operators |
| --- | --- |
| 1 | `or` |
| 2 | `and` |
| 3 | `==` `!=` `<` `<=` `>` `>=` |
| 4 | `+` `-` `\|` `xor` |
| 5 | `*` `/` `%` `<<` `>>` `&` |
| 6 | `as T` |
| 7 | prefix `-` `~` `not` `&` `trust T` |

Three places where this differs from C and matters in practice:

- `a & m == 0` means `(a & m) == 0`, because `&` binds tighter than
  comparisons.
- `x + y << 2` means `x + (y << 2)`; shifts are multiplicative.
- `(n % 10) as u8 + '0'` converts first and adds afterwards, because `as`
  binds tighter than `+`.

Exclusive or is the keyword `xor`; `^` is the dereference operator of
lesson 6. `~` is the bitwise complement.

## Two cautions

- **Division by zero.** In a constant expression the compiler reports
  `division by zero in constant`. At run time the processor raises a divide
  error: `tamxlc` crashes, and on TamXOs `run` reports `fault: #DE at 0x...`
  and returns to the shell (lesson 15). Check divisors that come from
  data.
- **Signed variables.** `i32` locals work as expected since M9 (reads
  extend to 64 bits); `i64` is still the natural choice for arithmetic,
  narrow types describe storage. See [codegen.md](../language/codegen.md#stack-frames).

## What to try

- Change `small` in `02-wrapping.tmxl` to `var small: u8 = 300` and read the
  error.
- Write `wide = small * 1000` without `as u64`. The literal takes the type
  of `small`, and the compiler says `literal 1000 does not fit u8`.
- Replace `1 << 4 | 1` by `1 << (4 | 1)` and predict the new value of
  `bits`.

## Exercises

**2.1** Compute the digit sum of 4096 using only `/` and `%` (no loops yet).
Expected result: 19.

**2.2** Start with `var a: u64 = 3` and `var b: u64 = 8`, swap their values
without a third variable (use `xor` three times) and return `a * 10 + b`.
Expected result: 83.

**2.3** Predict, then check: a `u8` variable starts at 250 and gets 10
added; a `u16` variable starts at 0 and gets 1 subtracted. Return the sum of
both as a `u64`. Expected result: 65539.

Solutions: [appendix](appendix-solutions.md#lesson-2).

See also: [types.md](../language/types.md#integers) ·
[statements.md](../language/statements.md) ·
[expressions.md](../language/expressions.md) ·
[grammar.md](../language/grammar.md#precedence-and-associativity)
