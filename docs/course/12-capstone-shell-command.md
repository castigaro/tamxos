# Lesson 12 – Capstone: a shell command

**Goal:** add the command `calc` to the TamXOs kernel shell, test it on the
developer machine, build and install the new kernel on TamXOs itself,
restart it with `reboot` and type `calc 2 + 3 * (4 - 1)` over SSH.

This lesson uses the calculator module of lesson 11 unchanged, the hook
pattern of lesson 9 and the test style of lesson 10.

## Why a shell command

The programs of lessons 1 to 11 return a number and cannot print. The shell
can, because it is part of the kernel: every `Shell` record has an output
hook, `write : proc(@u8, u64)`, and for an SSH session that hook hands the
bytes to the SSH connection, which encrypts them and sends them to your
terminal. A shell command is a procedure that reads its argument from the
shell's line buffer and prints into the shell's output buffer `obuf`;
`shell_flush` hands that buffer to the hook once the command is done.

The parts of `kernel/shell.tmxl` a command needs:

| Name | Purpose |
| --- | --- |
| `record Shell` | `line` holds the typed line; `shell_parse` sets `cmd_start`/`cmd_len` to the command word and `arg_start`/`arg_end` to the rest with outer spaces trimmed |
| `shell_puts(s, text)`, `shell_putc(s, c)` | append a `str` or one byte to `obuf` |
| `shell_emit(s, p, n)` | append `n` bytes from the address `p` to `obuf` |
| `shell_put_dec(s, v)`, `shell_newline(s)` | append a `u64` in decimal, append `\r\n` |
| `shell_flush(s)` | write `obuf` through `s.write` and empty it |
| `shell_need_name(s, usage)` | prints `usage: ...` and returns `true` when the argument is empty |
| `shell_execute` | the chain of `elif shell_word_is(s, "...") then` that picks the command |
| `shell_cmd_help` | one `shell_help_line` per command |

## What you need

- A clone of the repository on a branch of your own – you change kernel
  files.
- Rust for the seed, to run the shell's test before you upload anything.
- A TamXOs you can reach over SSH as an admin (port 2222, user `tam`);
  admins may install a kernel and restart TamXOs with `reboot`.
- The kernel sources on the TamXOs disk. `scripts/dev-test.ps1` puts them
  there; it takes the server and the key from `scripts/site.env` (the
  template is `scripts/site.env.example`; `-ServerHost` names another
  host).

The code blocks in steps 2 and 3 are excerpts of kernel files, not
complete programs. The scripts under `scripts/` need PowerShell (`pwsh`
outside Windows).

## Step 1 – Put the module into the kernel

Copy the module from lesson 11 next to the shell:

```
cp docs/course/examples/11-calc.tmxl kernel/calc.tmxl
```

Nothing in it needs to change. Its first line already says what the module
is, every procedure is `in any` – the shell's commands run `in any` or
`in thread`, both may call `in any` procedures, and `shell_cmd_calc` below
is `in any` itself, so it may call nothing else – and all names start with
`calc_`, `CALC_` or `Calc`, so they cannot collide with the more than 1800
procedures of the kernel.

## Step 2 – Add the command to kernel/shell.tmxl

Four edits. First, below the last `use` line at the top of the file:

```
use "keymap.tmxl"
use "calc.tmxl"
```

Second, the command itself, directly above `proc shell_execute`:

```
-- Evaluates the argument with the calculator and prints the value or the reason it failed.
proc shell_cmd_calc(s: @Shell) in any
    if shell_need_name(s, "calc <expression>") then return end
    var c: Calc
    if calc_eval(&c, &s.line[s.arg_start], s.arg_end - s.arg_start) then
        if c.value < 0 then
            shell_putc(s, '-')
            shell_put_dec(s, (-c.value) as u64)
        else
            shell_put_dec(s, c.value as u64)
        end
    else
        shell_puts(s, "calc: ")
        shell_puts(s, c.error)
    end
    shell_newline(s)
end
```

- `var c: Calc` lives on the kernel stack for the duration of the command
  and starts zeroed. `&c` is a `frame@Calc` handed to a `@Calc` parameter;
  the build's `frame@` count grows by one.
- `&s.line[s.arg_start]` and `s.arg_end - s.arg_start` are the argument as
  a pointer and a length – exactly the interface lesson 11 chose.
- `shell_put_dec` writes a `u64`, so a negative value gets its sign from
  `shell_putc` and its digits from `(-c.value) as u64`. This also works for
  the smallest `i64`, whose negation wraps to itself and reads as 2^63.

Third, in `shell_execute`, a new branch before the one for `hexdump`:

```
    elif shell_word_is(s, "calc") then
        shell_cmd_calc(s)
    elif shell_word_is(s, "hexdump") then
```

Fourth, in `shell_cmd_help`, a line after the one for `run <file>`:

```
    shell_help_line(s, "run <file>", "run a program from the disk: restricted, faults caught, 10 s limit")
    shell_help_line(s, "calc", "evaluate an integer expression such as 2 + 3 * (4 - 1)")
```

`shell_help_line` pads names to 24 characters, so the texts form one
column.

## Step 3 – Extend the shell's test

`kernel/tests/shell_test.tmxl` checks the exact output of every command. Two
changes. Step 6 counts the lines of `help`; there is one more now:

```
    if not cap_has("  exit ") or cap_count("\r\n") != 52 or not cap_ends("\r\ntamxos:/# ") then return 6 end
```

And a new step 213, directly before the comment `-- 75-77: a logged-out
shell answers only exit, and an unknown user logs out.`:

```
    -- 213: calc prints the value, a negative value with its sign, the reason of an error and the usage.
    run_line("calc 2 + 3 * (4 - 1)\r")
    if not cap_is("calc 2 + 3 * (4 - 1)\r\n11\r\ntamxos:/# ") then return 213 end
    run_line("calc 1 - 5\r")
    if not cap_is("calc 1 - 5\r\n-4\r\ntamxos:/# ") then return 213 end
    run_line("calc 1 / 0\r")
    if not cap_is("calc 1 / 0\r\ncalc: division by zero\r\ntamxos:/# ") then return 213 end
    run_line("calc\r")
    if not cap_is("calc\r\nusage: calc <expression>\r\ntamxos:/# ") then return 213 end
```

`run_line` feeds the bytes to the shell one at a time, as the SSH server
does. The captured output starts with the echo of the typed line, then the
command's answer, then the next prompt. The step goes there because the
shell is still logged in as `tam` at that point; the steps after it log
the shell out and let it exit, and an exited shell ignores its input. The
number 213 follows the test's last step, 212, so a failure names this step
alone.

## Step 4 – Test on the developer machine

```
cd seed
cargo run -q --release -- run ../kernel/tests/shell_test.tmxl
```

```
checked: N procedures, N statics, text N bytes, N trust casts
result: 0
```

The test compiles the shell and everything it uses – the network stack,
the file system, the compiler – so the numbers are large. A result of 6
means the help count is still 51; 213 means `calc` answered differently
than step 213 expects. Fix it here: a mistake found on the developer machine
costs seconds, one found after the restart costs a boot.

## Step 5 – Upload the sources

```
./scripts/dev-test.ps1 -Only shell_test.tmxl
```

```
OK: sources uploaded
OK: kernel/tests/shell_test.tmxl (N s)
OK: 1 tests passed on TamXOs in N s
```

The script copies `tamxos.toml`, `boot/stage1.asm`, `boot/stage2.asm` and
every `.tmxl` under `kernel/` to the TamXOs disk, then runs the shell's test
there with the kernel's own compiler. If the tree is already on the disk
from an earlier upload, copying the three changed files by hand does the
same:

```
scp -O -P 2222 kernel/calc.tmxl tam@<homeserver>:kernel/calc.tmxl
scp -O -P 2222 kernel/shell.tmxl tam@<homeserver>:kernel/shell.tmxl
scp -O -P 2222 kernel/tests/shell_test.tmxl tam@<homeserver>:kernel/tests/shell_test.tmxl
```

## Step 6 – Build the kernel on TamXOs

Log in and build. The compiler that runs here is the one in
`kernel/tamxl/`, part of the kernel you are replacing:

```
ssh -p 2222 tam@<homeserver>
```

```
TamXOs shell. Type help.
tamxos:/# build tamxos.toml
kernel: 1809 procedures, 708 statics, text 629514 bytes, blob 695040 bytes, bss 58532032 bytes, 80 trust casts
checker: 810 frame@ pointers handed to mem@ parameters
checker: 30 arena pointers handed to mem@ parameters
checker: 3 secret values declassified, 2 secret stores, 49 secret pointers handed to plain pointers
wrote tamxos.img (699904 bytes: stage1 512, stage2 8 sectors, kernel 1358 sectors)
```

The numbers come from one build of the tree with `calc` added; yours will
differ as the kernel changes, and further `checker:` lines may appear.
The build takes a few seconds. It writes only `/tamxos.img` to the TamFS
disk, and that image is byte for byte what `tamxlc build` would write from
the same sources. Stage 2 loads kernels of up to 8182 sectors.

## Step 7 – Install the image

```
tamxos:/# install tamxos.img
installed tamxos.img: 1367 sectors; the next boot runs it
```

`install` copies the image into the boot area at the start of the disk
(699904 bytes are 1367 sectors) and marks it as written by TamXOs. The
running kernel is not affected; the next boot starts the new one. Only
admins such as `tam` may install; other users get `install: permission
denied: for admins only`.

## Step 8 – Restart TamXOs

```
tamxos:/# reboot
rebooting
```

`reboot` writes the file system to the disk and resets the machine half a
second later. In the container QEMU then ends and Docker starts it again,
which takes about ten seconds. Your SSH session ends with the restart, so
wait a moment before you log in again. Only admins may restart; others get
`reboot: permission denied: for admins only`.

To watch the boot, look at the container's log on the machine that runs
it (in the project's setup, from the developer machine with
`ssh <server> "docker logs tamxos 2>&1 | tail -40"`):

```
run-qemu: boot area kept, installed by TamXOs
kernel: boot area installed by TamXOs
TamXOs 0.0.4 booted
```

The first line comes from the container's start script, which keeps a boot
area that TamXOs installed; the second from the new kernel, which found its
own marker. `docker logs` keeps the lines of earlier boots, so look at the
last ones.

## Step 9 – Use the command

```
ssh -p 2222 tam@<homeserver>
```

```
TamXOs shell. Type help.
tamxos:/# calc 2 + 3 * (4 - 1)
11
tamxos:/# calc 7 - 10
-3
tamxos:/# calc (1 + 2
calc: missing )
tamxos:/# calc 1 / 0
calc: division by zero
tamxos:/# calc
usage: calc <expression>
tamxos:/# exit
bye
```

A single command works without an interactive session:

```
ssh -p 2222 tam@<homeserver> "calc 6 * 7"
```

```
TamXOs shell. Type help.
tamxos:/# calc 6 * 7
42
```

The shell runs the one line and ends; `bye` appears only after `exit`.

`help` lists `calc` too. You have changed the operating system with its
own tools: the kernel compiled its successor from sources on its own disk,
installed it and booted it. The Rust seed was only needed for the quick
test in step 4.

## Step 10 – Back to the original kernel

1. Restore the files on the developer machine: switch back to your main
   branch, or `git checkout kernel/shell.tmxl kernel/tests/shell_test.tmxl` and
   delete `kernel/calc.tmxl`.
2. Upload again (`./scripts/dev-test.ps1 -Only shell_test.tmxl`) and remove the
   module from the disk with `rm kernel/calc.tmxl` in the shell.
3. `build tamxos.toml`, `install tamxos.img`, `reboot`.

If an installed kernel does not boot at all, there is no shell to install
another one from. Then let the start script put the seed's image back:
from the developer machine, `scripts/deploy.ps1 -Reinstall` recreates the
container with the bootstrap image in the boot area. By hand on the
server, recreate the container with
`TAMXOS_REINSTALL=1 docker compose -f docker/compose.yml up -d --force-recreate`
(`docker/compose.yml` hands the variable to the container, `0` without
it), and once TamXOs has booted, run the same command without
`TAMXOS_REINSTALL=1`; otherwise every later start of the container
replaces the kernel that TamXOs installs with the seed's image again.
A deploy whose image differs from the previous one (`scripts/deploy.ps1`)
puts the seed's image back as well.

## Where to go from here

**asm proc.** For the few things TamXL cannot express, a procedure body
may be written in the project's assembler dialect. It follows the compiler's
calling convention: arguments are pushed left to right, so on entry `[rsp]`
holds the return address, the last argument is at `[rsp + 8]`, and the
result goes in `rax`. The checker does not look inside; it only checks
calls against the header. The kernel uses this for segment reloads and
other privileged sequences; see [asm.md](../language/asm.md).

```
-- Lesson 12: an asm proc that follows the compiler's calling convention (result: 42).

-- Returns x + 1; the only argument sits above the return address.
asm proc add_one(x: u64) -> u64 in any
    mov rax, [rsp + 8]
    add rax, 1
    ret
end

proc kmain(u: u64) -> u64 in boot
    return add_one(41)
end
```

**Handlers.** `handler name at 32 (f: @IrqFrame)` declares an interrupt
handler for one vector; it runs `in irq` and may call only `in irq` and
`in any` procedures ([declarations.md](../language/declarations.md#handler)).

**trust.** Every `trust` is counted by the build. Use it where an address
enters or leaves the typed world – a device address, a packet buffer – and
nowhere else.

**secret.** Milestone M8 adds the `secret` label for values in
cryptographic code, whose timing must not depend on them; see
[types.md](../language/types.md#secret-values).

**Reading the kernel.** Good modules to read next: `kernel/arch/x86/uart.tmxl`
(ports), `kernel/pci.tmxl` (a table with a count), `kernel/net/checksum.tmxl`
(bytes and big-endian words), and `kernel/shell.tmxl` itself.

## Exercises

**12.1** Add a command `hello`: without an argument it prints
`hello, world`, with one it greets the argument (`hello Ada` prints
`hello, Ada`). Write `shell_cmd_hello(s: @Shell)` first in a host test of
your own: a file under `docs/course/solutions/` that uses
`"../../../kernel/shell.tmxl"` and the x86 provider
`"../../../kernel/arch/x86/kernel.tmxl"`, creates a `Shell` with a capturing
hook (as `shell_test.tmxl` does), puts a line into `line`, calls
`shell_parse`, your procedure and `shell_flush`, and compares the captured
bytes. Then move the procedure
into `kernel/shell.tmxl`, wire it up as in step 2 and try it on TamXOs.
Expected result of the host test: 0.

**12.2** Add a command `hex` that prints a decimal argument in hexadecimal
without leading zeros: `hex 255` prints `0xff`, `hex 0` prints `0x0`, a
byte that is not a digit prints `hex: not a decimal number`, and a missing
argument prints `usage: hex <number>`. Test it on the host the same way.
Expected result of the host test: 0.

Solutions: [appendix](appendix-solutions.md#lesson-12).

See also: [tooling.md](../language/tooling.md#the-compiler-on-tamxos) ·
[style.md](../language/style.md) · `docs/kernel/m7-design.md` ·
`docs/decisions/0012-boot-disk-and-install.md`
