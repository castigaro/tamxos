# Lesson 17 – Programs and windows

**Goal:** start a program as a process that runs beside the shell, give
it arguments, let it read and write files through the library
`lib/sys.tmxl`, and open a window on the desktop with the toolkit
`lib/ui/` – the way the file manager and the editor are written.

Reminder: `run` (lesson 15) compiles a program in the restricted mode and
waits until it ends; its output goes to your session, and its only way
out to the kernel is `sys.write`. Milestone M34 (ADR 0049) added
processes, M35 (ADR 0050) the toolkit; on TamXOs the programs need a
kernel built from M36 sources or later.

## From run to start

`start <file> [<arguments>]` compiles a file in the same restricted mode,
but does not wait: the program gets a region of memory of its own and
runs in short time slices while the shell, SSH and the desktop go on.
The rest of the line reaches the program as its arguments.

```
-- Lesson 17: a process that prints its arguments one to a line and ends with their number (start course/17-args.tmxl red green blue: 3; tamxlc run: 0).
use "/lib/sys.tmxl"

static args : [u8; 256]

proc kmain(u: u64) -> u64 in boot
    n = sys_args(&args[0], 256)
    var words: u64 = 0
    var i: u64 = 0
    loop
        while i < n and args[i] == ' ' do i <- i + 1 end
        if i == n then break end
        first = i
        while i < n and args[i] != ' ' do i <- i + 1 end
        words <- words + 1
        sys_print_dec(words)
        sys_print(": ")
        sys.write(&args[first], i - first)
        sys_print("\n")
    end
    return words
end
```

`use "/lib/sys.tmxl"` takes the program library: a path with a leading
slash starts at the disk's root on TamXOs, and the kernel serves its own
copy of `/lib/` when the disk has none. `sys_args` copies the arguments
into the buffer and returns their length; `sys_print` and `sys_print_dec`
are the `print` and `print_dec` of lesson 15, ready-made. Upload the file
as in the [README](README.md#running-the-examples) and start it:

```
tamxos:/# start course/17-args.tmxl red green blue
checked: 42 procedures, 8 statics, text 4173 bytes, 0 trust casts
started 9 17-args
```

The shell answers at once with the process's id, here 9. Three commands
look at processes:

```
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   9 tam      done 3     0%  1030K 17-args
tamxos:/# log 9
1: red
2: green
3: blue
```

- `ps` lists every process with its state: `running`, `ready`, `sleep`,
  `wait` for an event, `done` with the number `kmain` returned, `fault`,
  `bounds` or `killed`. The name is the file's without `.tmxl`.
- `log <id>` prints what the process wrote with `sys.write` – it has no
  session to write into – and, when it ended badly, the fault line of
  lesson 15.
- `kill <id>` ends a process. Put `loop end` in front of `return words`,
  start it again, and `ps` shows it `ready` with almost all of the CPU,
  while the shell still answers; `kill` ends it.

On the developer machine the library's path starts at the working
directory, so run `tamxlc` from the repository's root:

```
cargo run -q --release --manifest-path seed/Cargo.toml -- run --restricted docs/course/examples/17-args.tmxl
```

```
checked: 42 procedures, 8 statics, text 4173 bytes, 0 trust casts
result: 0
```

`tamxlc` knows no arguments, files or windows: every service answers 0
there, as `sys.write` does (lesson 15). That is why the first line of
each example in this lesson names both results.

## The library and its requests

Every service is one intrinsic, `sys.call(n, p, b, c)`: the service's
number, a pointer into the program's own memory and two words. The
kernel checks the pointer against the program's region before it uses
it, as `sys.write` does. `lib/sys.tmxl` gives each service a name:

```
-- Starts the program at path as a process of the same user; its id, or 0.
proc sys_spawn(path: @u8, len: u64) -> u64 in any
    return sys.call(SYS_SPAWN, path, len, 0)
end
```

A service that needs more than two words takes a request record, such as
`FileReq` for reading and writing:

```
record FileReq
    path     : @u8
    path_len : u64
    offset   : u64
    buf      : @u8
    len      : u64
end
```

The next program appends a line to `notes.txt` in your working directory
and prints the whole file:

```
-- Lesson 17: appends a line to notes.txt and prints the file; the result is its number of lines (1 at the first start, 2 at the second; tamxlc run: 1).
use "/lib/sys.tmxl"

const NAME: str = "notes.txt"
const ROOM: u64 = 64                     -- room for the new line

static file : FileReq
static text : [u8; 4096]

-- Prints why the last file call failed; 0 for kmain.
proc failed(what: str) -> u64 in any
    sys_print(what)
    sys_print(": ")
    sys_print(sys_error_text(sys_errno()))
    sys_print("\n")
    return 0
end

proc kmain(u: u64) -> u64 in boot
    file.path <- &NAME.bytes[0]
    file.path_len <- NAME.len
    file.offset <- 0
    file.buf <- &text[0]
    file.len <- 4096 - ROOM
    var n = sys_read(&file)
    if n == SYS_FAIL then
        if sys_errno() != SYS_E_NOT_FOUND then
            return failed("read")
        end
        n <- 0                           -- no file yet: the first start
    end
    var lines: u64 = 0
    for i in 0 .. n do
        if text[i] == '\n' then lines <- lines + 1 end
    end
    note = "note "
    mem.copy(&text[n], &note.bytes[0], note.len)
    var total = n + note.len
    total <- put_dec(&text[0], total, lines + 1)
    text[total] <- '\n'
    total <- total + 1
    file.offset <- n
    file.buf <- &text[n]
    file.len <- total - n
    if not sys_write_file(&file, false) then
        return failed("write")
    end
    sys.write(&text[0], total)
    return lines + 1
end

-- Writes v in decimal into buf at pos and returns the position after it.
proc put_dec(buf: @u8, pos: u64, v: u64) -> u64 in any
    var digits: u64 = 1
    var rest = v / 10
    while rest != 0 do
        digits <- digits + 1
        rest <- rest / 10
    end
    var x = v
    var i = digits
    while i > 0 do
        i <- i - 1
        buf[pos + i] <- (x % 10) as u8 + '0'
        x <- x / 10
    end
    return pos + digits
end
```

`put_dec` counts the digits first and then writes them from the right,
straight into the text behind the file's bytes.

- `sys_read` returns the number of bytes read, or `SYS_FAIL` on an error;
  `sys_errno` then says which, as a `SYS_E_…` constant, and
  `sys_error_text` turns it into the words the shell uses, such as `not
  found` or `permission denied`. A missing file is no error here: the
  first start begins an empty one.
- `sys_write_file` writes `len` bytes at `offset` and creates the file
  when it is missing; with `true` as its second argument the file ends
  after them, with `false` the rest stays. A program has the rights of
  the user who started it, as the shell has.
- The request and the buffer are statics. A request lives on after the
  call that fills it, and the checker refuses `&` of a local in a
  record's field – `a frame@ pointer to a local cannot be stored outside
  the frame` (lesson 6) – even in a local record. Locals may still be
  passed as arguments, as `sys_print_dec` does with its digits.

Start it twice and read the second log:

```
tamxos:/# log 11
note 1
note 2
```

`ps` shows the first start `done 1` and the second `done 2`. Paths are
relative to the working directory, which a process takes from the shell
that started it; `rm notes.txt` starts over.

## A window

A process of a desktop session may open one window. The window shows the
program's own pixels – an array of `u32`, one `0xRRGGBB` colour each, row
after row – and the kernel copies them to the screen when the program
calls `sys_flush`. Input comes back as events: `sys_event(&ev, true)`
puts the program to sleep until a key, a mouse move, a click, a wheel
notch or the close button arrives.

The toolkit under `/lib/ui/` draws into such an array: `ui.tmxl` holds
the record `Ui` with the pixels, the kernel's font and the rectangle
changed since the last flush, and the drawing of rectangles and text;
`widgets.tmxl` adds buttons, lists, fields, menus, dialogs and tabs, and
`keys.tmxl` turns the bytes of arrow and function keys into key codes.
Each widget is a record the program owns – no tree of widgets, no
allocation:

```
-- Lesson 17: a window with a number and two buttons; a click or the keys + and - change it, q or the close button end the program with it (tamxlc run: 0, it has no desktop).
use "/lib/ui/widgets.tmxl"

const W: u64 = 200
const H: u64 = 80

static pixels : [u32; 16000]             -- W * H pixels
static req : WinReq
static ev : Event
static ui : Ui
static minus : UiButton
static plus : UiButton
static count : u64
static hot : u64                         -- 1: mouse over minus, 2: over plus

proc draw() in any
    ui_fill(&ui, 0, 0, W, H, UI_BG)
    ui_str(&ui, 16, 16, "count", UI_TEXT_DIM, UI_BG)
    ui_dec_right(&ui, 120, 16, count, 8, UI_ACCENT, UI_BG)
    ui_button_draw(&ui, &minus, hot == 1)
    ui_button_draw(&ui, &plus, hot == 2)
    ui_flush(&ui)
end

-- True when the mouse event in ev lies on the button.
proc over(b: @UiButton) -> bool in any
    return ui_button_hit(b, ev.a, ev.b)
end

-- Counts up, or down but never below 0.
proc change(up: bool) in any
    if up then
        count <- count + 1
    elif count > 0 then
        count <- count - 1
    end
end

proc kmain(u: u64) -> u64 in boot
    title = "counter"
    req.pixels <- &pixels[0]
    req.width <- W
    req.height <- H
    req.title <- &title.bytes[0]
    req.title_len <- title.len
    ok = ui_init(&ui, &pixels[0], W, H) and sys_window(&req)
    if not ok then
        sys_print("counter: no desktop session\n")
        return 0
    end
    ui_button_init(&minus, 16, 40, 72, 20, "-")
    ui_button_init(&plus, 112, 40, 72, 20, "+")
    draw()
    loop
        sys_event(&ev, true)                 -- sleeps until something happens
        if ev.kind == EV_CLOSE then return count end
        if ev.kind == EV_KEY then
            if ev.a == 'q' as u64 then return count end
            if ev.a == '+' as u64 then change(true) end
            if ev.a == '-' as u64 then change(false) end
        elif ev.kind == EV_MOVE then
            hot <- 0
            if over(&minus) then hot <- 1 end
            if over(&plus) then hot <- 2 end
        elif ev.kind == EV_DOWN then
            if over(&minus) then change(false) end
            if over(&plus) then change(true) end
        end
        draw()
    end
    return count
end
```

- `widgets.tmxl` uses `ui.tmxl` and `keys.tmxl`, and `ui.tmxl` uses
  `sys.tmxl`, so one `use` brings the whole kit. `ui_init` fetches the
  font; it fails on the developer machine, where the service answers 0.
- `WinReq` names the pixels, their width and height, and the title. Its
  answer is false without a desktop session – over SSH the program says
  so in its log and ends with 0.
- An `Event` has a `kind` and three words. `EV_KEY` carries the byte in
  `a`; `EV_MOVE`, `EV_DOWN` and `EV_UP` the position in the window's body
  in `a` and `b`, so `ui_button_hit` can compare it with the button's
  rectangle; `EV_WHEEL` the notches, positive towards you; `EV_CLOSE`
  comes from the close button.
- `over` asks `ui_button_hit` whether the position of the mouse event
  lies on a button, and `change` counts up or down, never below 0, for
  the keys and the clicks alike.
- Every `ui_*` drawing call marks the rectangle it changed, and
  `ui_flush` hands the union of them to `sys_flush`, so the kernel copies
  only what changed.
- A program that answers `EV_CLOSE` within a second ends as it likes;
  one that does not is killed. `return count` is the answer here.

Log in at the desktop, press Enter for a shell window and type `start
course/17-counter.tmxl`. The window opens on top; `+` three times and
`-` once show 2, and `q` closes it. `ps` then shows `done 2`.

`programs/pixels.tmxl` does without the toolkit: `sys_event(&ev, false)`
returns false when no event is waiting, so the program can animate
between events, with `sys_sleep(20)` as its frame rate. The file manager
(`programs/files/`) and the editor (`programs/edit/`) are the large
examples: the same records, one window, one event loop.

## What to try

- Start `17-counter.tmxl` from a shell window, then `kill` its id from
  another shell window: the window closes, and `ps` shows `killed`.
- In `17-counter.tmxl`, replace `sys_event(&ev, true)` by
  `sys_event(&ev, false)` without a sleep, and `top` in a second shell
  window shows the program taking the CPU – while the desktop still
  answers, because every process gets its slice and no more.
- `start /programs/edit/main.tmxl course/17-counter.tmxl` opens the file
  in the editor; F6 checks it, F5 runs it with its log in the debug
  console.

## Exercises

**17.1** Write a program that prints its arguments on one line in reverse
order, separated by single spaces, and returns the number of their
letters. `start course/17-exercise-1.tmxl one two three` logs `three two
one`. Expected result: 11 (`tamxlc run`: 0).

**17.2** Make a directory `box` with `sys_mkdir`, write three files
`a.txt`, `b.txt` and `c.txt` of 10, 20 and 30 bytes into it, list the
directory with `sys_list` (its `ListReq` takes an index from 0 and
answers 1 with the entry filled, 0 past the last), print each name and
size, remove the files and the directory with `sys_remove`, and return
the sum of the sizes listed. Expected result: 60 (`tamxlc run`: 0).

**17.3** Give the counter a third button below the others that sets it to
0, and let the mouse wheel change it: a notch away from you counts up,
one towards you down, never below 0. `EV_WHEEL` carries the notches as
an `i64` in `a`. Expected result: the number shown when the window
closes (`tamxlc run`: 0).

Solutions: [appendix](appendix-solutions.md#lesson-17).

See also: [shell.md](../guide/shell.md#programs) ·
[desktop.md](../guide/desktop.md) · `lib/sys.tmxl` · `lib/ui/` ·
`docs/decisions/0049-programs-as-processes.md` · `docs/decisions/0050-toolkit-and-file-manager.md` ·
`docs/kernel/m34-design.md` · `docs/kernel/m35-design.md`
