# Learning TamXL – a course

This course teaches TamXL, the language TamXOs is written in (files
`.tmxl`), step by step: from a program that
returns one number to a command you add to the TamXOs kernel and type over
SSH. Each lesson explains a few ideas, shows complete programs that you run
yourself and ends with small exercises. Complete solutions are in an
appendix.

The course follows the reference manual under [`docs/language/`](../language/overview.md)
and links to it for details. Where the course simplifies, the manual is
right; where the manual and the compiler disagree, the compiler is right.

## What you need

One of the two, ideally both:

- **The repository and Rust** on your machine. The seed compiler `tamxlc` under
  `seed/` needs Rust (standard library only, no crates). It compiles a
  program and runs it inside its own process – no QEMU, no container.
- **A running TamXOs** that you can reach over SSH: port 2222, as `tam`
  with your Ed25519 public key in the `.env` of the installation (see
  `scripts/init-env.ps1` and [CONTRIBUTING.md](../../CONTRIBUTING.md#secrets)), or as a user an
  admin created for you ([the user guide](../guide/login.md)). The kernel
  has its own compiler, written in TamXL, and the shell command `run`,
  open to every user, uses it. Files reach the TamXOs disk with `scp` or
  `sftp`; the examples use `scp -O`, the classic scp protocol.

Lesson 12 changes the kernel itself and needs both, plus an admin login
such as `tam`: only admins may `install` a kernel and restart TamXOs with
`reboot`.

## Running the examples

Every example is a complete file under [`examples/`](examples/). Its first
line is a comment that ends with the expected result, for example
`(result: 42)`.

On the developer machine, from the repository root:

```
cd seed
cargo run -q --release -- run ../docs/course/examples/01-first-program.tmxl
```

```
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

The first line is the compiler's summary, the second the program's result.
The exit code of `tamxlc` is the result too, capped at 100, so a result of 0
gives exit code 0.

On TamXOs, copy the file to the disk and run it in the shell. Replace
`<homeserver>` with the name or address of the machine that runs the
container, and add `-i <key file>` when your key is not the default one:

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

A command given to `ssh` runs as one line in a fresh shell, which ends
after it; that is why the banner and the prompt appear. Paths on TamXOs
are relative to your home – `/` for `tam`, `/home/<name>` for every other
user – and `scp` creates the directory `course` when it is missing.
Examples that `use` another file (lessons 10 and 11) need that file
uploaded next to them under the same relative path.
Lesson 17's programs `use "/lib/sys.tmxl"`, which TamXOs serves itself;
on the developer machine run `tamxlc` from the repository's root, as that
lesson shows.

## Lessons

| Lesson | Topic |
| --- | --- |
| [1 – The first program](01-first-program.md) | `kmain`, the result value, running a program on both machines, error messages |
| [2 – Integers and bindings](02-integers-and-bindings.md) | integer types, `=`, `var` and `<-`, arithmetic, wrapping, `as`, precedence |
| [3 – Procedures](03-procedures.md) | parameters, results, `return`, statics, contexts |
| [4 – Control flow](04-control-flow.md) | `bool`, `if`, `while`, `loop`, `for`, `break`, `continue`, recursion |
| [5 – Strings and bytes](05-strings-and-bytes.md) | `str`, characters, static buffers, counting, searching and parsing |
| [6 – Records and pointers](06-records-and-pointers.md) | records, `&`, `@T`, `frame@`, out-parameters, the spaces `port@` and `mmio@`, `trust` |
| [7 – Arrays](07-arrays.md) | `[T; N]`, indexing, passing arrays, a stack and a ring buffer |
| [8 – Constants, sizes and byte order](08-constants-sizes-byte-order.md) | `const`, constant folding, `sizeof`, `align`, `u16be`/`u32be`, a packet header |
| [9 – Procedure values and hooks](09-procedure-values-and-hooks.md) | procedure types, tables of procedures, hooks that tests replace |
| [10 – Writing tests](10-writing-tests.md) | `use`, modules, the kernel's test style, reading a failing check |
| [11 – Project: a calculator](11-project-calculator.md) | a tokenizer and a recursive-descent evaluator for `"2 + 3 * (4 - 1)"` |
| [12 – Capstone: a shell command](12-capstone-shell-command.md) | `calc` in the kernel shell: test, build and install on TamXOs, use it over SSH |
| [13 – Tagged unions and match](13-tagged-unions.md) | `union`, union literals, `match` with bindings and `else`, `is`, unions in statics, locals, fields and arrays |
| [14 – Secret values and index types](14-secret-and-index-types.md) | `secret T` and `secret@T`, the uses the checker rejects, `trust` as declassification, a constant-time comparison, `type Name = u64` as distinct index types |
| [15 – Output and limits](15-output-and-limits.md) | `sys.write`, printing numbers and a table, what `run` reports on a fault and a timeout, the restricted mode of `run` and its limit, `test` for kernel tests |
| [16 – Arenas and lifetimes](16-arenas-and-lifetimes.md) | `arena` and lifetimes, `A@T`, `arena.new`, `arena.used` and `A[i]`, a full arena, `arena.reset` in `thread` and `boot`, procedures `in L`, roots, the hand-over to `@T`, what the checker refuses |
| [17 – Programs and windows](17-programs-and-windows.md) | `start`, `ps`, `log` and `kill`, `lib/sys.tmxl` and its request records, reading and writing files, a window with pixels and events, the toolkit `lib/ui/` |
| [18 – Bounds](18-bounds.md) | the index check and its line, what the compiler proves: a `for` counter, a narrow type, a mask or a remainder, the address of an array's end, what stays unchecked |

Each lesson stands on its own: it repeats what it needs from earlier ones
in a sentence and links back. Reading them in order is still the easiest
path.

After the course, [TamXL for the advanced](../advanced/README.md) goes on
with the larger subjects that are not for beginners, starting with
threads.

## Exercises and solutions

- Every lesson ends with two or three exercises, numbered by lesson
  (exercise 4.2 is the second exercise of lesson 4). Each one says which
  result your program should produce.
- [appendix-solutions.md](appendix-solutions.md) gives every solution in
  full with a short explanation.
- The same solutions are files under [`solutions/`](solutions/), named
  `NN-exercise-M.tmxl` (`04-exercise-2.tmxl`). Like the examples, each file's
  first line ends with its expected result. A module that a solution uses
  has a name of its own (`10-bits.tmxl`) and no expected result; check it
  with `tamxlc check`.
- The lesson 12 solutions use the real kernel shell
  (`use "../../../kernel/shell.tmxl"`) with the x86 procedures behind its
  `arch_*` names, with the switch and the cores that the shell reaches
  (`use "../../../kernel/arch/x86/kernel.tmxl"`), and therefore
  compile the whole shell with the compiler and the network stack behind it.

Try an exercise before you look; a wrong result or an error message is part
of the exercise.

## A note on what programs can do

The programs in lessons 1 to 11, 13, 14 and 16 do not print. TamXL has no
console library and never allocates on its own, and a program started by
`tamxlc run` or by the shell's `run` must not touch hardware. Their only
output is the number `kmain` returns. Text is handled as bytes – in `str`
literals and in static buffers – and checked by the program itself.
Lesson 12 shows how the kernel's output happens: the shell writes through
its output hook into the SSH connection. Since M11 a program prints with
`sys.write` on TamXOs (lesson 15); `tamxlc run` on the developer machine
discards that output, so a result never depends on it. Lesson 17 goes
further: since M34 a program started with `start` is a process with files
and a window, and every service answers 0 under `tamxlc run`, so the
first line of each of its examples names both results.

A program that crashes – a null pointer dereference, a division by zero –
ends `tamxlc` on the developer machine. On TamXOs, since M11, `run` catches
the fault and reports it, stops an endless loop after 10 seconds, and the
kernel goes on (lesson 15). An index past an array stops the program
with its place (lesson 18); a write through a pointer can still damage
the kernel under `test`, so try risky code on the developer machine
first.

The course describes TamXL version 0 as both compilers accept it during
milestone M14. M8 added the `secret` label for values in cryptographic
code and M10 named integer types (both in lesson 14); M9 added tagged
unions with `match` and `is` (lesson 13); M11 added `sys.write` and the
restricted mode of `run` (lesson 15); M14 added arenas with lifetimes
(lesson 16). M34 to M36 added processes, the program library and the
toolkit, but no language feature; lesson 17 uses them with the language of
the earlier lessons. `secret`, `union`, `match`, `case`, `is`, `type` and
`arena` are keywords; do not use them as names.
