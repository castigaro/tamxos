# Lesson 11 – Project: a calculator

**Goal:** combine the previous lessons into one module of about 150 lines:
a tokenizer and a recursive-descent evaluator that computes
`"2 + 3 * (4 - 1)"` and reports errors such as a missing parenthesis.
Lesson 12 puts this module into the kernel.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1). The module uses records and pointers (lesson 6),
constants (lesson 8) and the test style of lesson 10.

## The task

The input is text: digits, the operators `+ - * /`, parentheses and
spaces. The output is the value as an `i64`, or the reason why there is
none. `*` and `/` bind tighter than `+` and `-`, operators of one level
group from the left (`10 - 4 - 3` is 3), and a minus sign may stand in
front of a number or a parenthesis (`-(2 - 7)` is 5).

Two layers do the work:

- The **tokenizer** cuts the bytes into tokens: a number with its value,
  an operator, a parenthesis, the end of the input, or a bad byte. Spaces
  between tokens are skipped.
- The **evaluator** follows a grammar with one procedure per rule. Each
  procedure reads the tokens of its rule and returns their value:

| Rule | Meaning |
| --- | --- |
| `expr = term { ("+" \| "-") term }` | a sum of terms |
| `term = factor { ("*" \| "/") factor }` | a product of factors |
| `factor = number \| "-" factor \| "(" expr ")"` | a number, a negated factor or a parenthesized expression |

Because `term` sits below `expr`, a product is finished before the sum
continues – that is all precedence is. `factor` calls `expr` for the inside
of a parenthesis, so the procedures are recursive.

## Design decisions

- **Input as pointer and length.** `calc_eval(c, src, n)` takes `@u8` and a
  length, not a `str`. A test can pass `&e.bytes[0], e.len` for a literal,
  and the shell in lesson 12 can pass the part of its line buffer that
  holds the argument.
- **All state in one record.** `Calc` holds the input, the cursor, the
  current token and the result. Nothing is global, so two evaluations never
  disturb each other, and a caller can keep the record in a static or a
  local.
- **The first error wins.** `calc_fail` records only the first message.
  After an error the loops stop, and `calc_eval` returns false and leaves
  the value at 0, whatever the evaluator computed on the way out, so a
  later, misleading message cannot overwrite the cause.
- **Division is guarded.** A zero divisor is an error instead of a divide
  error in the processor (which would end the run with a fault report). The
  smallest `i64` divided by -1 also traps on x86, so that case negates
  instead of dividing.
- **Names carry the module prefix** `calc_`, `CALC_` and `Calc`, because the
  module will live in the kernel's single global namespace.

## The module

```
-- Integer calculator: a tokenizer and a recursive-descent evaluator for + - * / and parentheses over i64.

-- Token kinds.
const CALC_END: u64 = 0
const CALC_NUM: u64 = 1
const CALC_PLUS: u64 = 2
const CALC_MINUS: u64 = 3
const CALC_STAR: u64 = 4
const CALC_SLASH: u64 = 5
const CALC_OPEN: u64 = 6
const CALC_CLOSE: u64 = 7
const CALC_BAD: u64 = 8

-- One evaluation: the input, the cursor, the current token, the result and the first error.
record Calc
    src    : @u8
    len    : u64
    pos    : u64
    tok    : u64
    num    : i64
    start  : u64
    value  : i64
    failed : bool
    error  : str
end

proc calc_is_digit(c: u8) -> bool in any
    return c >= '0' and c <= '9'
end

-- Records the first error only, so the message names the cause and not a consequence.
proc calc_fail(c: @Calc, msg: str) in any
    if not c.failed then
        c.failed <- true
        c.error <- msg
    end
end

-- Reads the next token into c.tok; a number also sets c.num, and c.start is where the token begins.
proc calc_next(c: @Calc) in any
    while c.pos < c.len and c.src[c.pos] == ' ' do c.pos <- c.pos + 1 end
    c.start <- c.pos
    if c.pos == c.len then
        c.tok <- CALC_END
        return
    end
    ch = c.src[c.pos]
    c.pos <- c.pos + 1
    if calc_is_digit(ch) then
        var n = (ch - '0') as i64
        while c.pos < c.len and calc_is_digit(c.src[c.pos]) do
            n <- n * 10 + (c.src[c.pos] - '0') as i64
            c.pos <- c.pos + 1
        end
        c.num <- n
        c.tok <- CALC_NUM
    elif ch == '+' then
        c.tok <- CALC_PLUS
    elif ch == '-' then
        c.tok <- CALC_MINUS
    elif ch == '*' then
        c.tok <- CALC_STAR
    elif ch == '/' then
        c.tok <- CALC_SLASH
    elif ch == '(' then
        c.tok <- CALC_OPEN
    elif ch == ')' then
        c.tok <- CALC_CLOSE
    else
        c.tok <- CALC_BAD
    end
end

-- factor = number | "-" factor | "(" expr ")"
proc calc_factor(c: @Calc) -> i64 in any
    if c.tok == CALC_NUM then
        v = c.num
        calc_next(c)
        return v
    elif c.tok == CALC_MINUS then
        calc_next(c)
        return -calc_factor(c)
    elif c.tok == CALC_OPEN then
        calc_next(c)
        v = calc_expr(c)
        if c.tok != CALC_CLOSE then
            calc_fail(c, "missing )")
            return 0
        end
        calc_next(c)
        return v
    elif c.tok == CALC_BAD then
        calc_fail(c, "unexpected character")
        return 0
    end
    calc_fail(c, "expected a number")
    return 0
end

-- term = factor { ("*" | "/") factor }
proc calc_term(c: @Calc) -> i64 in any
    var v = calc_factor(c)
    while not c.failed and (c.tok == CALC_STAR or c.tok == CALC_SLASH) do
        op = c.tok
        calc_next(c)
        r = calc_factor(c)
        if op == CALC_STAR then
            v <- v * r
        elif r == 0 then
            calc_fail(c, "division by zero")
        elif r == -1 then
            v <- -v                    -- the smallest i64 divided by -1 would trap
        else
            v <- v / r
        end
    end
    return v
end

-- expr = term { ("+" | "-") term }
proc calc_expr(c: @Calc) -> i64 in any
    var v = calc_term(c)
    while not c.failed and (c.tok == CALC_PLUS or c.tok == CALC_MINUS) do
        op = c.tok
        calc_next(c)
        r = calc_term(c)
        if op == CALC_PLUS then
            v <- v + r
        else
            v <- v - r
        end
    end
    return v
end

-- Evaluates the n bytes at src; true with the result in c.value, false with the reason in c.error.
proc calc_eval(c: @Calc, src: @u8, n: u64) -> bool in any
    c.src <- src
    c.len <- n
    c.pos <- 0
    c.value <- 0
    c.failed <- false
    c.error <- "no error"
    calc_next(c)
    v = calc_expr(c)
    if c.tok != CALC_END then calc_fail(c, "unexpected input") end
    if c.failed then return false end
    c.value <- v
    return true
end
```

Points worth reading slowly:

- `calc_next` keeps the cursor in `c.pos` and the start of the current
  token in `c.start`. A number is read digit by digit:
  `n <- n * 10 + (c.src[c.pos] - '0') as i64`.
- `calc_factor` decides by the current token and consumes it with
  `calc_next` before it recurses. `return -calc_factor(c)` is unary minus
  applied to a call.
- The loops in `calc_term` and `calc_expr` remember the operator in `op`
  before reading the right operand, because `calc_next` overwrites `c.tok`.
- `calc_eval` resets the record, reads the first token, evaluates one
  `expr` and demands that the input is used up; `"1 2"` stops after `1`
  and becomes `unexpected input`.
- `c.error` is a `str` field. A `str` value is just a pointer to a literal
  in read-only data, so storing one in a record is cheap and safe.

## Running the tokenizer alone

A program that uses the module only to count tokens:

```
-- Lesson 11: runs only the tokenizer of the calculator module and counts the tokens (result: 9).
use "11-calc.tmxl"

proc kmain(u: u64) -> u64 in boot
    e = "2 + 3 * (4 - 1)"
    var c: Calc
    c.src <- &e.bytes[0]
    c.len <- e.len
    var count: u64 = 0
    calc_next(&c)
    while c.tok != CALC_END do
        if c.tok == CALC_BAD then return 1000 end
        count <- count + 1
        calc_next(&c)
    end
    if c.start != e.len then return 1001 end
    return count
end
```

The tokens are `2 + 3 * ( 4 - 1 )`, nine in all; at the end `c.start` is
the length of the input.

## Evaluating the expression

```
-- Lesson 11: evaluates "2 + 3 * (4 - 1)" with the calculator module (result: 11).
use "11-calc.tmxl"

proc kmain(u: u64) -> u64 in boot
    e = "2 + 3 * (4 - 1)"
    var c: Calc
    if not calc_eval(&c, &e.bytes[0], e.len) then return 1000 end
    return c.value as u64
end
```

The calls for `"2 + 3 * (4 - 1)"`, indented by depth:

```
calc_expr
  calc_term
    calc_factor          number 2
  calc_term              after "+"
    calc_factor          number 3
    calc_factor          after "*": "(" starts a nested expr
      calc_expr
        calc_term
          calc_factor    number 4
        calc_term        after "-"
          calc_factor    number 1
      ->  4 - 1 = 3, then ")" is consumed
  ->  3 * 3 = 9
->  2 + 9 = 11
```

`c.value` is an `i64`; `kmain` returns it as a `u64`, which is fine for
non-negative results. A negative value would show as a large number, so
lesson 12 prints the sign itself.

## What to try

- Evaluate `"(1 + 2"`, `"1 / 0"` and `"2 $ 3"` in `11-calc-main.tmxl` and
  return a different number for each error message (compare the bytes of
  `c.error`, not the pointer: `==` on `str` compares addresses).
- Remove the parentheses rule from `calc_factor` and see which expressions
  still work.
- In `calc_expr`, call `calc_factor` instead of `calc_term` for both
  operands. `"2 + 3"` still works, but `"2 + 3 * 4"` now fails with
  `unexpected input`: nothing reads the `*` any more.

## Exercises

**11.1** Add the remainder operator `%` on the level of `*` and `/`, with
the same guards: a zero divisor is an error, and a divisor of -1 gives 0.
Write a complete program (the module plus a `kmain`) that returns the value
of `"17 % 5 + 1"`. Expected result: 3.

**11.2** Write a test for the calculator module in the kernel's style, in a
file that uses `"../examples/11-calc.tmxl"`. Cover precedence, grouping from
the left, unary minus, spaces, division toward zero, the largest `i64` and
every error message. Expected result: 0.

**11.3** Teach the tokenizer hexadecimal numbers: `0x` followed by at least
one hex digit in upper or lower case. `0x` without a digit is a bad token.
Write a complete program that returns the value of `"0x10 * 2 + 0xf"`.
Expected result: 47.

Solutions: [appendix](appendix-solutions.md#lesson-11).

See also: [statements.md](../language/statements.md) ·
[types.md](../language/types.md#records) ·
[style.md](../language/style.md)
