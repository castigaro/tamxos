# Lesson 1 – The first program

**Goal:** write a complete TamXL program, run it on the developer machine
and on TamXOs, and understand why its output is one number.

## A program is a procedure called kmain

Here is the smallest complete program:

```
-- Lesson 1: the smallest complete program (result: 42).
proc kmain(u: u64) -> u64 in boot
    return 42
end
```

Line by line:

- `-- ...` is a comment; it runs to the end of the line. The first line of
  every file in this course says what the file does and which result it
  produces.
- `proc` declares a procedure. `kmain` is the name the compiler looks for:
  the program starts there.
- `(u: u64)` is the one parameter `kmain` must have. `u64` is an unsigned
  64-bit integer. The runner always passes 0; the programs in this course
  ignore it.
- `-> u64` says that `kmain` returns a `u64`.
- `in boot` names the procedure's *context*. `kmain` must run in the
  context `boot`; lesson 3 explains contexts.
- `return 42` ends the procedure with the value 42, and `end` closes it.

The value `kmain` returns is the program's output. The runner prints it as
`result: 42`. There is no printing from inside such a program: TamXL has
no console library, the language never allocates memory on its own, and a
program run this way must not touch hardware. So every program in lessons
1 to 11 computes a number. That is less limiting than it sounds – lesson 10
uses the same mechanism for the kernel's tests, where 0 means "every check
passed".

## Running it on the developer machine

From the repository root:

```
cd seed
cargo run -q --release -- run ../docs/course/examples/01-first-program.tmxl
```

```
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

`tamxlc run` parses the file, checks it, generates x86-64 machine code into the
memory of its own process and calls `kmain(0)`. No assembler, linker or C
library is involved. The `checked:` line counts what was compiled: one
procedure (`kmain`), six statics (the compiler adds `handler_stubs`,
`kernel_end`, `sys_services`, `sys_low`, `sys_high` and `sys_trap` to every
program), 58 bytes of machine code and no `trust` casts (lesson 6). The exit code of `tamxlc` is the result as well, capped at
100.

## Running it on TamXOs

The kernel contains a compiler of its own, written in TamXL, that produces
the same machine code. Copy the file to the TamXOs disk and run it:

```
scp -O -P 2222 docs/course/examples/01-first-program.tmxl tam@<homeserver>:course/01-first-program.tmxl
ssh -p 2222 tam@<homeserver> "run course/01-first-program.tmxl"
```

```
TamXOs shell. Type help.
tamxos:/# run course/01-first-program.tmxl
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

You can also log in with `ssh -p 2222 tam@<homeserver>` and type
`run course/01-first-program.tmxl` at the `tamxos:/#` prompt. With a login of
your own, replace `tam` by your user name; the paths are then relative to
your home.

A short program does not even need `scp`. A block may end directly before
`end`, so a whole program fits on one line, and the shell command `write`
stores the rest of its line in a file:

```
tamxos:/# write one.tmxl proc kmain(u: u64) -> u64 in boot return 6 * 7 end
wrote 50 bytes to one.tmxl
tamxos:/# run one.tmxl
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

A shell line holds at most 256 bytes.

## Comments, literals and lines

```
-- Lesson 1: comments, number literals and an expression over two lines (result: 1018).

-- The program starts in kmain; its result is the program's output.
proc kmain(u: u64) -> u64 in boot
    -- Decimal, hexadecimal and binary literals; _ separates digit groups.
    return (1_000 + 0x10
            + 0b10)
end
```

- Integer literals are decimal (`1000`), hexadecimal (`0x10`) or binary
  (`0b10`); `_` may separate digit groups. `0x` and `0b` must be lowercase.
- A newline ends a statement. Inside parentheses or brackets newlines are
  ignored, which is the only way to continue an expression on the next
  line. Without the parentheses, `return 1_000 + 0x10` followed by
  `+ 0b10` on the next line is an error.
- Blank lines and comment lines may stand anywhere.

The result is 1000 + 16 + 2 = 1018.

## When something is wrong

The compiler stops at the first error and prints it as
`error: file:N: message`, with the line number `N`. Three errors you will
meet early:

| Mistake | Message |
| --- | --- |
| `in boot` left out after `-> u64` | `kmain must take one parameter and run in boot` |
| `return answer` with no `answer` declared | `unknown name 'answer'` |
| a line ending in `+`, the rest on the next line | `expected an expression, found end of line` |

On TamXOs the shell prints the same `file:N: message`, without `error: `.
All messages are listed in [checker.md](../language/checker.md),
[grammar.md](../language/grammar.md#parser-errors) and
[lexical.md](../language/lexical.md#lexer-errors).

## What to try

- Change 42 to 300. The result line shows 300, the exit code of `tamxlc` is
  100.
- Delete `in boot` and read the message.
- Replace `return 42` by `return 6 *` with `7` on the next line and read
  the message; then put parentheses around `6 * 7`, across both lines, and
  see that it works.

## Exercises

**1.1** Write a program whose result is the number of seconds in a day.
Expected result: 86400.

**1.2** Write a one-line program (it must work with the shell's `write`
command) whose result is the number of minutes in a week. Run it on TamXOs
if you can, otherwise with `tamxlc run`. Expected result: 10080.

**1.3** Return the sum of the hexadecimal literal `0xFF` and the binary
literal `0b1010_1010`. Expected result: 425.

Solutions: [appendix](appendix-solutions.md#lesson-1).

See also: [overview.md](../language/overview.md) ·
[tooling.md](../language/tooling.md) · [lexical.md](../language/lexical.md) ·
[declarations.md](../language/declarations.md#kmain)
