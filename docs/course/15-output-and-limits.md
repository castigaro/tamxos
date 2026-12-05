# Lesson 15 – Output and limits

**Goal:** print text and numbers from a program with `sys.write`, read
what the TamXOs shell reports when a program faults or never ends, and
write programs that the restricted checker of `run` accepts.

Reminder: until now a program's only output was the number `kmain`
returns (lesson 1). The kernel's channels – COM1, the shell's output hook
of lesson 12 – are hardware or kernel code, out of reach for a program
started by `run`, and a null pointer in such a program halted TamXOs.
Milestone M11 (ADR 0016) changes both; on TamXOs the programs need a
kernel built from M11 sources.

## sys.write

`sys.write(p, n)` is an intrinsic in a third namespace next to `cpu` and
`mem`, with the signature `(p: @u8, n: u64) -> u64`. It hands the `n`
bytes at `p` to whoever runs the program.

```
-- Lesson 15: one line of output through sys.write; TamXOs shows it, tamxlc run discards it (result: 7).
const HELLO: str = "hello from TamXOs\n"

proc kmain(u: u64) -> u64 in boot
    sys.write(&HELLO.bytes[0], HELLO.len)
    return 7
end
```

- On TamXOs, `run` appends the bytes to your session, and `sys.write`
  returns how many it took, at most 65536 per call. It takes bytes from
  the program's own memory only – string literals, statics and locals –
  and refuses any other range with 0. The shell shows at most 64 KiB of
  one run's output and then the line `[output truncated]`.
- `tamxlc run` on the developer machine discards them and returns 0: the
  call goes through a slot, the built-in static `sys_services`, which
  TamXOs fills with its output procedure and `tamxlc` with a stub.

On the developer machine you see only `result: 7`. Upload the file as in
the [README](README.md#running-the-examples) and run it on TamXOs:

```
tamxos:/# run course/15-hello.tmxl
checked: 1 procedures, 6 statics, text 145 bytes, 0 trust casts
hello from TamXOs
result: 7
```

The output comes before the result line. `sys.write` returns 18 here and
0 on the developer machine, so the next program counts its output itself.

## Printing a table

A number has to become digits first. Three helpers cover text, numbers
and line ends, and a fourth pads a number to a table cell:

```
-- Lesson 15: a multiplication table printed with three helpers; the result is the number of bytes printed (result: 363).
const N: u64 = 9

static printed : u64                    -- bytes handed to sys.write so far

-- Writes the bytes of s.
proc print(s: str) in any
    if s.len == 0 then return end
    sys.write(&s.bytes[0], s.len)
    printed <- printed + s.len
end

-- Writes v in decimal, built from the right in a local buffer.
proc print_dec(v: u64) in any
    var digits: [u8; 20]
    var n = v
    var i: u64 = 20
    loop
        i <- i - 1
        digits[i] <- (n % 10) as u8 + '0'
        n <- n / 10
        if n == 0 then break end
    end
    sys.write(&digits[i], 20 - i)
    printed <- printed + (20 - i)
end

-- Writes s and a line feed.
proc print_line(s: str) in any
    print(s)
    print("\n")
end

-- Writes v right-aligned in a cell of three characters.
proc print_cell(v: u64) in any
    if v < 10 then print("  ") else print(" ") end
    print_dec(v)
end

proc kmain(u: u64) -> u64 in boot
    print("    |")
    for c in 1 .. N + 1 do print_cell(c) end
    print_line("")
    print("----+")
    for c in 1 .. N + 1 do print("---") end
    print_line("")
    for r in 1 .. N + 1 do
        print_cell(r)
        print(" |")
        for c in 1 .. N + 1 do print_cell(r * c) end
        print_line("")
    end
    return printed
end
```

`print_dec` is the digit loop of lesson 9's `report_dec`: `n % 10` is the
last digit, `+ '0'` makes it a character, `n / 10` is the rest. The loop
runs at least once, so 0 prints as `0`, and 20 places hold the largest
`u64`. `digits` lives on the program's stack – its own memory, so
`sys.write` accepts it. On TamXOs:

```
    |  1  2  3  4  5  6  7  8  9
----+---------------------------
  1 |  1  2  3  4  5  6  7  8  9
  2 |  2  4  6  8 10 12 14 16 18
  ...
  9 |  9 18 27 36 45 54 63 72 81
```

Each of the 11 lines is 5 + 9 × 3 characters and a line feed: 11 × 33 =
363, on both machines. The count checks the layout, not the digits; for
those, see What to try.

## When a program goes wrong

In `15-hello.tmxl`, add `var p: @u64 = 0` after the `sys.write` line and
replace `return 7` by `return p^`. On the developer machine `tamxlc` prints
the `checked:` line and ends without a result: the fault ends the process.
On TamXOs, `run` checks every access against the run buffer, so the null
pointer is caught before it is used:

```
tamxos:/# run course/15-hello.tmxl
checked: 1 procedures, 6 statics, text 194 bytes, 0 trust casts
hello from TamXOs
fault: bounds at 0x0
```

`test`, which only admins such as `tam` may use, compiles the same file
without the checks, and then the processor raises the page fault:

```
tamxos:/# test course/15-hello.tmxl
checked: 1 procedures, 6 statics, text 107 bytes, 0 trust casts
hello from TamXOs
fault: #PF at 0x... (address 0x0)
```

A processor fault report names the exception – `#DE` division by zero (vector 0),
`#UD` invalid instruction (6), `#GP` general protection (13), `#PF` page
fault (14), others as `#` and the number – and the faulting instruction's
address, which depends on where the kernel put the program; a page fault
adds the address accessed. The output stays and the kernel goes on.

Put `loop end` in front of `return 7` instead, and the session shows
`hello from TamXOs` and, ten seconds later, `timeout after 10 s`. `tamxlc
run` has no time limit; on the developer machine end it with Ctrl+C.

`run` calls the program on its own stack, at the top of the run buffer
the program lives in, and saves where to come back to; a fault in the
program's code, or a timer tick that finds it there after the limit,
returns there. A fault in the kernel, also in a service the program
called, still halts TamXOs.

## The restricted mode

`run` executes the program in ring 0, in the kernel's address space;
TamXOs has no processes and, by design, no memory protection between a
program and the kernel. The only wall is the checker: `run` checks in a
restricted mode, and `tamxlc check --restricted` and `tamxlc run --restricted`
do the same on the developer machine. Seven constructs are errors there:

| Construct | Message | What it would allow |
| --- | --- | --- |
| `trust T e` | `trust is not allowed in a run program` | any number as a pointer, into the kernel or a device |
| a type `port@T`, `mmio@T` or `phys@T` | `port@, mmio@ and phys@ are not allowed in a run program` | I/O ports, device and physical memory |
| `asm proc` | `asm procedures are not allowed in a run program` | any instruction |
| `handler` | `handlers are not allowed in a run program` | an interrupt entry, which belongs to the kernel |
| a `cpu` intrinsic other than `cpu.pause` | `cpu intrinsics are not allowed in a run program` | `cli`, `hlt`, a new IDT, page table or MSR |
| the names `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap` | `the built-in statics are not available in a run program` | rewriting the slot `sys.write` calls through, to call any address, or the bounds and the trap of the checks below |
| an integer literal other than 0 as a pointer, also in initializers | `integer literals cannot become pointers in a run program` | `static p : @u8 = 0xB8000`, a pointer forged without `trust` |

Put `cpu.cli()` at the start of `kmain` in `15-table.tmxl` and run it with
`tamxlc run --restricted`:

```
error: ../docs/course/examples/15-table.tmxl:41: cpu intrinsics are not allowed in a run program
```

`cli` switches off interrupts and with them the timer tick that enforces
the time limit: `cpu.cli()` and an endless loop would stop TamXOs for
good. A violation is a compile error and nothing runs; the checker reports
the first one it meets, so fix it and check again. Allowed are `@T`,
`frame@T` and `secret@T` pointers, 0 as the null pointer, arenas with
their `A@T` pointers, `arena.new`, `arena.used`, `arena.reset` and `A[i]`
(M14, lesson 16), `mem.copy`, `mem.set`, `sys.write`, `cpu.pause` (a hint
for waiting loops), `embed` and `secret`.

The host tests of lesson 10 are kernel code and use `trust`, hardware
spaces and `cpu` intrinsics, so `run` rejects them. `test <file>` (as in
`test kernel/tests/pci_test.tmxl`) is the same command checked unrestricted,
with the same fault reports and time limit; `scripts/dev-test.ps1` uses
it, and `tamxlc run` without `--restricted` is its counterpart. Unrestricted
code can do anything the kernel can, so only admins may use `test`; other
users get `test: permission denied: for admins only`. `run`, though, is
open to every user since M16, and the next section shows that a program
written to break out of its checks can do it; logins therefore belong
only to people trusted with the whole system.

### What the checker cannot stop

Until M42 TamXL had no bounds checks in the language: `a[i]` on an array
of four with `i` a million compiled and ran. Since M42 such an index is
checked in every program and stops it with `fault: index` (lesson 18),
but `p[i]` on an honest pointer or `mem.copy` with a count too large
still compile. Since M11b (ADR 0017) `run` adds a second check to the
generated code for those: every memory access of the program – a
load or store through a field, an element or `^`, both ranges of
`mem.copy` and `mem.set` – must lie in the run buffer, which holds the
program's code, data and stack. An access outside it never happens; the
program ends with `fault: bounds at 0x...` and the address it tried, and
the kernel goes on. The null pointer in `15-hello.tmxl` above ends that
way too, as `fault: bounds at 0x0`; `test` compiles without the checks
and still shows the page fault, and `tamxlc run --restricted` ends the
process at the first violation, like a fault. What stays unchecked is an
index through a pointer that lands inside the run buffer, in another of
the program's own arrays: this check bounds memory, not objects. The same
gap means that a program written to break out – by overwriting the bound
slots or a return address through a pointer – can do it; the checks
catch mistakes, not attacks.

## What to try

- In `15-hello.tmxl`, replace the body of `kmain` by
  `return 7 + sys.write(&HELLO.bytes[0], HELLO.len)`: `result: 7` with
  `tamxlc run`, `result: 25` on TamXOs.
- A static `sys` of a record type with a field
  `write : proc(@u8, u64) -> u64` hides the namespace, as a local named
  `cpu` does, and `sys.write(p, n)` then calls that field. Point it at a
  capture buffer as in lesson 9, and the developer machine checks the
  digits too.

## Exercises

**15.1** Write `print_hex(v: u64, digits: u64)`, which writes the lowest
`digits` hex digits of `v` (1 to 16) with leading zeros and lowercase
letters, and with it `dump(p: @u8, n: u64)`, which prints `n` bytes in the
format of the shell's `hexdump` command: 16 bytes to a line, each line the
offset of its first byte as four hex digits and a colon, then every byte
as a space and two hex digits. Dump `"hello from TamXOs\n"` and return the
number of bytes printed. Expected result: 66.

**15.2** This program prints through COM1 as `kernel/arch/x86/uart.tmxl` does:

```
-- Exercise 15.2: prints a line through COM1 as the kernel does and sums its bytes; run rejects it.
static com1 : port@u8 = 0x3F8

proc kmain(u: u64) -> u64 in boot
    bda = trust @u16 0x400                  -- the BIOS data area: its first word is the COM1 port
    if bda^ != 0x3F8 then return 0 end
    t0 = cpu.rdtsc()
    s = "restricted\n"
    var sum: u64 = 0
    for i in 0 .. s.len do
        while com1[5] & 0x20 == 0 do cpu.pause() end
        com1[0] <- s.bytes[i]
        sum <- sum + s.bytes[i] as u64
    end
    if cpu.rdtsc() - t0 > 1000000000 then return 1 end    -- slower than about a second
    return sum
end
```

Check it with `--restricted` (never run it without: it touches hardware),
note each message and its rule, and rewrite it until the checker accepts
it, with the line going out through `sys.write`. Expected result: 1091.

**15.3** A Collatz sequence goes from `n` to `n / 2` for even `n` and to
`3 * n + 1` for odd `n`. It has reached 1 for every start value anyone has
tried, but nobody has proven that it always does, so `while n != 1` might
never end. Write `collatz_steps(n: u64, limit: u64) -> u64` with a `for`
loop over at most `limit` steps, returning `limit` when 1 was not reached.
For the start values 1 to 100000 and a limit of 1000, print a progress
line every 10000 start values with the start value of the most steps so
far, `10000: best 6171 with 261 steps`, and at the end `capped: K`, the
number of start values that hit the limit. Return the sum of all step
counts. Expected result: 10753840.

Solutions: [appendix](appendix-solutions.md#lesson-15).

See also: [intrinsics.md](../language/intrinsics.md#sys) ·
[tooling.md](../language/tooling.md#the-compiler-on-tamxos) ·
[checker.md](../language/checker.md#restricted-mode) ·
`docs/decisions/0016-safe-run.md` · `docs/kernel/m11-design.md`
