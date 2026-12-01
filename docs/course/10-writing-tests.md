# Lesson 10 – Writing tests

**Goal:** split a program into a module and a test, write the test in the
kernel's style, read a failing result, and run the kernel's own tests on
the developer machine and on TamXOs.

Reminder: a program's result is what `proc kmain(u: u64) -> u64 in boot`
returns (lesson 1). Strings are passed as a pointer and a length
(lesson 5); hooks let a test replace dependencies (lesson 9).

## Modules and use

A module is a file without `kmain` that other files use with a line such
as `use "10-wordcount.tmxl"` at the top:

- The path is relative to the directory of the file that contains the
  `use`; `..` climbs one level. On TamXOs the same paths work on the TamFS
  disk.
- A file is read once, however often it is used, and declarations may
  refer to each other across files in any order.
- All global names – constants, statics, procedures – share one namespace
  across all files of a program. A second declaration of a name is
  `'X' is already defined at file:line`. That is why every kernel module
  prefixes its names: `wc_words`, `pci_scan`, `tcp_output`.

Here is a module with three procedures:

```
-- Word statistics over bytes: separators, the number of words and the length of the longest word.

-- Space, tab, carriage return and line feed separate words.
proc wc_is_space(c: u8) -> bool in any
    return c == ' ' or c == '\t' or c == '\r' or c == '\n'
end

-- Number of words in the n bytes at p.
proc wc_words(p: @u8, n: u64) -> u64 in any
    var words: u64 = 0
    var inside = false
    for i in 0 .. n do
        if wc_is_space(p[i]) then
            inside <- false
        elif not inside then
            inside <- true
            words <- words + 1
        end
    end
    return words
end

-- Length of the longest word in the n bytes at p, 0 when there is none.
proc wc_longest(p: @u8, n: u64) -> u64 in any
    var best: u64 = 0
    var run: u64 = 0
    for i in 0 .. n do
        if wc_is_space(p[i]) then
            run <- 0
        else
            run <- run + 1
            if run > best then best <- run end
        end
    end
    return best
end
```

`tamxlc check` compiles a file without running it, and `kmain` is optional
there:

```
cd seed
cargo run -q --release -- check ../docs/course/examples/10-wordcount.tmxl
```

```
checked: 3 procedures, 6 statics, text 614 bytes, 0 trust casts
```

## A test in the kernel's style

A host test is a program that exercises a module without hardware and
reports through its result:

- It `use`s the module under test and declares
  `proc kmain(u: u64) -> u64 in boot`.
- It returns 0 when every check passes, and a distinct non-zero number for
  the first check that fails. The number tells you which check to look at.
- Checks are grouped into numbered steps, each introduced by a one-line
  comment that says what is being checked.
- Small helpers adapt the module to convenient test input, such as `words`
  below, which turns a `str` into a pointer and a length.
- It never touches hardware. It uses static arenas, stand-in modules and
  hooks instead.

```
-- Lesson 10: host test of 10-wordcount.tmxl in the kernel's style (result: 0).
use "10-wordcount.tmxl"

proc words(s: str) -> u64 in any
    return wc_words(&s.bytes[0], s.len)
end

proc kmain(u: u64) -> u64 in boot
    -- 1: the empty text and a text of separators have no words.
    if words("") != 0 then return 1 end
    if words(" \t\r\n ") != 0 then return 1 end

    -- 2: one word, with and without separators around it.
    if words("tamxos") != 1 or words("  tamxos  ") != 1 then return 2 end

    -- 3: several separators between words count once.
    if words("a  b\t\tc\r\nd") != 4 then return 3 end

    -- 4: the counter works on part of a buffer, given as a pointer and a length.
    t = "one two three"
    if wc_words(&t.bytes[0], 7) != 2 then return 4 end
    if wc_words(&t.bytes[4], 9) != 2 then return 4 end

    -- 5: the longest word, including one at the very end.
    if wc_longest(&t.bytes[0], t.len) != 5 then return 5 end
    return 0
end
```

```
cargo run -q --release -- run ../docs/course/examples/10-wordcount_test.tmxl
```

```
checked: 5 procedures, 6 statics, text 1224 bytes, 0 trust casts
result: 0
```

In the kernel, tests live in a `tests/` directory next to the module and
are named after it: `kernel/net/checksum.tmxl` is tested by
`kernel/net/tests/checksum_test.tmxl`, which starts with
`use "../checksum.tmxl"`.

## Reading a failure

This file contains a procedure with a bug and its test:

```
-- Lesson 10: a module procedure with a bug and its test, which reports the failing check (result: 3).

-- Limits v to the range lo to hi.
proc clamp(v: u64, lo: u64, hi: u64) -> u64 in any
    if v < lo then return lo end
    if v > hi then return lo end
    return v
end

proc kmain(u: u64) -> u64 in boot
    -- 1: a value inside the range stays.
    if clamp(5, 1, 10) != 5 then return 1 end
    -- 2: a value below the range becomes lo.
    if clamp(0, 1, 10) != 1 then return 2 end
    -- 3: a value above the range becomes hi.
    if clamp(99, 1, 10) != 10 then return 3 end
    -- 4: the bounds themselves stay.
    if clamp(1, 1, 10) != 1 or clamp(10, 1, 10) != 10 then return 4 end
    return 0
end
```

```
checked: 2 procedures, 6 statics, text 554 bytes, 0 trust casts
result: 3
```

Result 3 points at check 3: a value above the range should become `hi`.
The exit code of `tamxlc` is 3 as well, so a script can tell success from
failure without reading the output. Exercise 10.2 asks you to fix the bug.

When a step holds several checks with the same number, as step 4 above, a
failure tells you the step; split the step if you need to know more.

## Running the kernel's tests

On the developer machine, one test at a time:

```
cd seed
cargo run -q --release -- run ../kernel/net/tests/checksum_test.tmxl
```

```
checked: 5 procedures, 8 statics, text 1231 bytes, 0 trust casts
result: 0
```

On TamXOs the shell runs the same file with its own compiler:
`test kernel/net/tests/checksum_test.tmxl` (`test` runs the kernel's own tests
without the restrictions that `run` puts on programs, see lesson 15, and is
therefore for admins such as `tam` only). The script `scripts/dev-test.ps1`
uploads `tamxos.toml`, the boot files, the web client page and every
`.tmxl` under `kernel/` with `scp`, then runs every `*_test.tmxl` under a
`tests/` directory over SSH and prints one line per test:

```
OK: sources uploaded
OK: kernel/crypto/tests/chacha_test.tmxl (N s)
...
OK: N tests passed on TamXOs in N s
```

`-Only <pattern>` selects tests (`-Only checksum_test.tmxl`) and `-SkipUpload`
reuses the files already on the disk. At milestone M7 all 34 tests took
about 40 seconds, upload and logins included; a failing test prints
`FAIL:` with the last line of its output, usually `result: N`.

How the kernel's tests avoid hardware, for reference:

- `kernel/tests/desktop_test.tmxl` draws into a static array that it views
  as device memory with `trust mmio@u32 &pixels[0]`;
- `kernel/tests/pmm_stub.tmxl` stands in for the physical frame allocator;
- `kernel/tests/shell_test.tmxl` points the shell's output and the block
  device at RAM (lesson 9).

## What to try

- Make check 5 of `10-wordcount_test.tmxl` expect 6 and see the result 5.
- Add a step 6 that checks `wc_words` on a text with a tab at the very end.
- Rename `wc_words` in the module to `words`. The test already has a
  procedure of that name, and the error names both places:
  `'words' is already defined at 10-wordcount_test.tmxl:4`.

## Exercises

**10.1** Write a test for `wc_longest` from `examples/10-wordcount.tmxl`, in
your own file in another directory (use `"../examples/10-wordcount.tmxl"`
from `solutions/`). Check at least: no words, one word, the longest word
first, in the middle and last, and every separator. Expected result: 0.

**10.2** Fix the bug in `10-buggy_test.tmxl` with the smallest change. The
test must then pass. Expected result: 0.

**10.3** Write a module `10-bits.tmxl` with `bits_count(v: u64) -> u64` (the
number of bits set) and `bits_reverse8(b: u8) -> u8` (the bits of a byte in
reverse order), and a test that uses it with four numbered steps. Expected
result: 0.

Solutions: [appendix](appendix-solutions.md#lesson-10).

See also: [tooling.md](../language/tooling.md#host-tests) ·
[style.md](../language/style.md#host-tests) ·
[declarations.md](../language/declarations.md#program-structure)
