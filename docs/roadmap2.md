# Roadmap 2 – the desktop, programs and the cores

[roadmap.md](roadmap.md) ends with version 0.7.0: TamXOs boots on a PC
next to Debian or Windows, has its own compiler, file systems, SSH, a
desktop with one terminal window and a login in the status bar, and a
single core that polls every driver from one loop. `run` executes a
program for at most ten seconds while everything else waits.

This roadmap turns that into a desktop system: a start screen with a
logo and a login dialog, windows with the usual controls, programs that
run as processes in windows of their own, a file manager, an editor
for TamXL programs, and all cores of the machine. The rules of the
first roadmap stay: every milestone ends with a state that boots on
`tamxos-next`, passes its tests, is described in the docs in both
languages, and reaches `tamxos` and the Lenovo after the merge.

## The ideas, sorted

The list below is the user's list of wishes, grouped and put in the
order in which one thing can build on the other, with additions marked
*added*.

1. **Shell and status bar** – the prompt shows the directory; the
   terminal scrolls back; the clock is in the status bar; the uptime
   shows hours and minutes, `uptime -h` too.
2. **Windows** – minimize, maximize, close; several windows; the shell
   as a desktop icon, started when needed; an emergency shell on
   Ctrl+Alt+F9; a power button next to the IP address with log out,
   restart and shut down.
3. **Start screen and login** – a logo, a start screen in the colours
   of the videos, the login and the first setup (keyboard layout, first
   password) in a dialog over it instead of the narrow bar.
4. **Programs as processes** – a program has its own window; `ps`
   lists the processes with an id, `kill` ends one, `top` shows the
   load of the processors, the memory and the programs.
5. **The file manager** – two panes, mouse and keyboard, drives and
   directories left and right, open, move, rename and more.
6. **The editor** – a directory opened in a tree, one tab per `.tmxl`
   file, save, syntax highlighting as in the VS Code extension, copy
   and paste, indent, run and test a program, a shell inside the
   editor, a debug console with the program's messages.
7. **Several cores** – TamXOs uses all processor cores; `top` shows
   each.

Multi-core comes last on purpose: processes first run time-sliced on
one core, the two programs take shape on that, and the cores then take
over work that already exists. The two programs are TamXL programs on
the disk, compiled by TamXOs itself when they start, so that they are
processes like the user's own programs and the editor runs a program
the same way the desktop starts the file manager.

## M31 – Shell and status bar, version 0.8.0 (reached in the container)

The small things that make the shell pleasant, before the desktop
changes shape.

- **The prompt shows where you are**: `tamxos:~$ ` at home,
  `tamxos:/mnt/linux$ ` after `cd`, and `#` instead of `$` for an
  admin, as on Linux. The same prompt over SSH. Every test that waits
  for `tamxos:/# ` learns the new prompt.
- **Scrolling**: the terminal keeps 1000 lines; Shift+PageUp and
  Shift+PageDown, the mouse wheel over the window and Ctrl+Home and
  Ctrl+End move through them; new output jumps to the end; a thin
  marker in the window's right edge shows where you are. The browser
  client and the native viewer pass the wheel on (*added*: their
  protocol has no wheel event yet).
- **The clock**: the status bar shows the time next to the uptime,
  from the CMOS clock of M25c; `date` prints date and time;
  `timezone +02:00` (admins) sets the offset in `/etc/timezone`,
  default UTC; no daylight-saving rules, the user sets the offset
  (*added*).
- **The uptime in hours and minutes**: the status bar shows `up 3 h
  12 min` (`up 2 d 3 h` after a day); `uptime` keeps its seconds and
  `uptime -h` prints the same words as the bar.

Version 0.8.0. Test: `kernel/tests/shell_test.tmxl` for the prompt and
`uptime -h`, `scripts/console-test.ps1` for the scrolling and the bar.

Reached in the container (ADR 0046, `docs/kernel/m31-design.md`): the
prompt names the directory with `~` and `#`; `kernel/clock.tmxl` gives
the uptime in words, `date` and `timezone` with `/etc/timezone`, and
the status bar shows `up 3 h 12 min` next to `HH:MM`; the terminal
keeps 1000 lines and scrolls them with Shift+PageUp, Shift+PageDown,
Ctrl+Home, Ctrl+End and the wheel from the local keyboard and mouse
(the PS/2 mouse in IntelliMouse mode, the HID wheel usage), the browser
and the native viewer (a `WHEEL` message in the desktop protocol), with
a marker in the window's edge. The scrolling is checked on a RAM
framebuffer in `kernel/tests/desktop_test.tmxl`.

## M32 – Windows, version 0.9.0 (reached in the container)

The desktop learns to hold more than one window, so that programs get
one each later.

- **Window frame**: a title bar with the name and three buttons:
  minimize, maximize (the whole screen below the status bar, once more
  restores) and close; move by the title bar, resize at the edges and
  corners (the orange handle stays); Alt+F4 closes, Alt+Tab switches
  the focus; the window with the focus has the brighter title bar.
- **Several windows**: up to eight, with an order in depth; a click
  brings a window to the front and gives it the keyboard. Minimized
  windows appear as buttons in the status bar; a click brings them
  back. The terminal becomes a component with its own state, so that
  four shell windows can be open at once, each with its own shell.
- **The desktop surface**: the dark blue of the videos with icons at
  the left edge – `Shell` now, `Files` and `Edit` with M35 and M36 –
  opened by a double click or Enter after arrow keys. The shell no
  longer starts by itself: a session begins with the empty desktop,
  and closing the last window keeps the session.
- **Emergency shell**: Ctrl+Alt+F9 opens a shell window on top of
  everything at any time while someone is logged in, even when a
  program holds the keyboard or every window is closed; F12 keeps
  showing the boot log.
- **Power button**: at the right end of the status bar, next to the
  IP address; its menu offers log out, restart and shut down; the last
  two for admins only, both after a confirmation dialog.
- **Dialogs** (*added*): a modal dialog with title, text, text fields
  and buttons, drawn by the kernel, used by the power menu now and by
  the login in M33.

Version 0.9.0. Test: `kernel/tests/desktop_test.tmxl` for the window
order, hits and buttons on a RAM framebuffer; `scripts/console-test.ps1`
and `scripts/desktop-test.ps1` for the windows driven through QMP and
the browser.

Reached in the container (ADR 0047, `docs/kernel/m32-design.md`): the
terminal is a component (`kernel/term.tmxl`) and the desktop keeps up
to eight windows in depth order, repainted through damage rectangles
(`kernel/draw.tmxl`); shell windows have a shell each, open with Enter
or the icon and cascade, carry minimize, maximize and close, and
minimized ones sit as buttons in the bar; Alt+Tab, Alt+F4 and
Ctrl+Alt+F9 come from the console's scan codes (the emergency shell
also from the browser and the native viewer as `ESC[20;7~`); dialogs
(`kernel/dialog.tmxl`) are modal windows, and the power button's menu
logs out, restarts or shuts down after a confirmation, the last two for
admins. `exit` closes a window, the session goes on without one.

## M33 – Start screen, logo and login, version 0.10.0 (reached in the container)

- **The logo**: the name `TamXOs` in the kernel's own 8×8 font with
  only the X in orange, as the status bar draws it today – chosen from
  six concepts drawn with the roadmap. It is a string and a colour, so
  the kernel needs no bitmap; an SVG made from the font's glyph bytes
  is the master for the README, the docs and the videos, and a change
  of the name later changes the string.
- **The start screen**: background `#1B2A41`, the logo in the middle,
  the version below it, the machine's address at the bottom, as in the
  videos; it stands while nobody is logged in and comes back after
  `logout` or when the session ends.
- **The login dialog** over the start screen: user and password
  fields, a layout picker `us`/`de` (the choice applies to this
  keyboard; `keymap` keeps the default), Enter logs in, Esc clears, a
  wrong password is told in the dialog, `desktop in use` as well.
- **The first setup**: on a stick or a fresh install the dialog asks
  for the keyboard layout and then for tam's password twice, instead of
  the text in the bar; it goes on to the desktop.
- **The browser login** and the native viewer take the logo and the
  colours (*added*).

Version 0.10.0. Test: `scripts/console-test.ps1` logs in through the
dialog, `scripts/stick-test.ps1` sets the first password through it,
`scripts/desktop-test.ps1` sees the page with the logo.

Reached in the container (ADR 0048, `docs/kernel/m33-design.md`): the
logo is the name in the kernel's font at four times its size with the
X in orange, also as `docs/assets/logo.svg` in the README and on the
browser's login page; the start screen with logo, version and address
stands while nobody is logged in, and the console's login and first
start show as a dialog with fields on it (`DLG_ROW_FIELD`), the
keyboard row switching `us`/`de` with Tab or a click for this login;
with a remote session running the local login stays in the status bar
field.

## M34 – Programs as processes, version 0.11.0 (reached in the container)

The biggest kernel change of this roadmap: programs stop blocking the
kernel and become processes.

- **A program on the disk**: a directory with `main.tmxl` and the files
  it `use`s, or a single file. `start <path>` compiles it with TamXOs's
  compiler in the restricted check mode of `run` and runs it as a
  process; `run` stays for the ten-second case.
- **Time slices**: the APIC timer interrupts a running program, saves
  its registers and returns to the kernel's loop, which serves the
  drivers and resumes the next program; a program never holds the
  machine. The run area of 192 MiB becomes a pool of regions, one per
  process, with its own stack and guard pages; the hardening of M29
  makes a program's code executable and its data not.
- **Services**: a program reaches the kernel only through `sys.*`:
  `sys.write` to its log, `sys.window` for a window of a given size and
  title with a pixel buffer in the program's region that the desktop
  blits, `sys.event` for keys, mouse, resize and close, `sys.open`,
  `sys.read`, `sys.write_file`, `sys.list` and the like on the file
  systems with the user's rights, `sys.time`, `sys.sleep`, `sys.exit`,
  and `sys.spawn` and `sys.kill` for the editor. Which code may call
  what is the type checker's business: the program context reaches
  `sys.*` and nothing else, and the kernel's memory never crosses into
  a program's region except through the buffers it hands out.
- **The shell**: `ps` (id, user, state, CPU share, memory, name),
  `kill <id>`, `top` (refreshing until `q`: load, RAM used and free,
  the processes), `log <id>` (the program's `sys.write` output and
  faults). Closing a program's window sends it the close event and
  kills it after a second if it does not end. A fault ends only the
  program and lands in its log with the address.
- **Clipboard** (*added*): `sys.clip_put`/`sys.clip_get`, one
  clipboard for the terminal windows and the programs.

Version 0.11.0. Test: `kernel/tests/proc_test.tmxl` (two programs
time-sliced, a kill, a fault in one leaves the other running);
`scripts/proc-test.ps1` starts programs over SSH, checks `ps`, `top`
and `kill`, and an endless loop that does not stop the shell.

Reached in the container (ADR 0049, `docs/kernel/m34-design.md`): the
run area's upper 48 MiB are eight regions of 6 MiB, `start` compiles a
file or a directory's `main.tmxl` into one and the main loop runs the
processes in slices of 20 ms, the timer saving a preempted process's
frame and `iretq` resuming it; one intrinsic `sys.call(n, p, b, c)`
through the slot `sys_call` carries every service (exit, yield, sleep,
time, window, flush, event, the file calls with the user's rights,
clipboard, spawn, kill, args), wrapped by `lib/sys.tmxl`, which the
kernel embeds; a process may open one window the desktop blits, with
keys, mouse, wheel, focus and close as events and a kill a second after
an ignored close; `ps`, `kill`, `log`, `top` (refreshing until `q`) and
Shift+Insert for the clipboard in a shell window; the stack overflow of
a program is not caught yet, `/boot` and `/mnt` wait for the file
manager.

## M35 – The toolkit and the file manager, version 0.12.0 (reached in the container)

- **The toolkit**: a library of TamXL sources on the disk under
  `/lib/ui/` (installed with the kernel): window, panel, list, tree,
  text field, button, menu, dialog, tabs, text view, terminal view,
  with keyboard and mouse handling and focus, drawing into the
  program's buffer with the font of the kernel.
- **Files**: two panes with a drive and directory each (`/`, `/boot`,
  `/mnt/<name>`, home), a path line and the free space of the volume
  above each; Tab switches panes, arrows move, Enter opens, Backspace
  goes up, Insert or Space marks, F3 views (text and hex), F4 edits
  (opens the editor of M36), F5 copies, F6 moves or renames, F7 makes
  a directory, F8 deletes after a question, F10 quits, Ctrl+R refreshes;
  the mouse clicks, double-clicks, drags between the panes and opens a
  menu with the right button; copies of many files show their progress
  and can be stopped.
- *Added*: typing filters the list, sorting by name, size or date, a
  filter mask such as `*.tmxl`, properties with size, owner, rights and
  dates and `chmod`/`chown` for admins, a directory comparison that
  marks what differs, bookmarks for the mounts, "open a shell here",
  and the mounts of `mount` reachable without the shell.

Version 0.12.0. Test: `kernel/tests/ui_test.tmxl` for the toolkit on a
RAM buffer, `scripts/files-test.ps1` drives the program through QMP:
copy, move, rename and delete with checksums before and after.

Reached in the container (ADR 0050, `docs/kernel/m35-design.md`): the
toolkit lives in the kernel as `lib/ui/` (`ui.tmxl`, `keys.tmxl`,
`widgets.tmxl`: a kit of records the program owns, drawn with the
kernel's font through `font`), the file manager as `programs/files/`,
started from the desktop's second icon or `start
/programs/files/main.tmxl`; the services `dir`, `stream_begin/put/end`,
`space`, `chmod`, `chown`, `open_shell` and `cwd` came, and `read`,
`stat`, `mkdir`, `remove` and `rename` reach `/boot` and `/mnt`; the
console and both viewers send F1 to F11. Of the additions: the filter,
the sort orders, the mask, the properties with `chmod` and `chown`, the
comparison, the bookmarks and the shell at the pane's directory are
there; a terminal view and dates for other volumes are not.

## M36 – The editor, version 0.13.0 (reached in the container)

- **Edit**: opens a directory as a tree at the left and a file per tab;
  editing with undo and redo, copy, cut and paste through the
  clipboard, Tab and Shift+Tab indent a selection, Enter keeps the
  indentation, find and replace, go to line, line numbers, bracket
  matching; Ctrl+S saves with LF line endings; new file, rename and
  delete in the tree.
- **Colours** as in the VS Code extension: keywords orange, comments
  green, strings, numbers, types; the lexer is the compiler's own, as
  a copy under `/lib/tamxl/` that the editor `use`s.
- **Check, run and test**: Check runs the compiler's checker through
  `sys.check` and shows the messages in a problems pane with the line
  underlined; F5 starts the program through `sys.spawn` with its log in
  the debug console pane (output, faults with the line from the map);
  Stop kills it; Test runs it with the rights of `test` for admins.
- **A shell inside the editor**: a terminal pane that talks to a shell
  of its own through `sys.shell`, the same component the desktop uses.
- *Added*: a lesson for the course only if the program API turns out
  to be a thing worth learning; the user decides.

Version 0.13.0. Test: `scripts/edit-test.ps1` opens a program, changes
it, saves, checks with an error and without, runs it and reads the
debug console.

Reached in the container (ADR 0051, `docs/kernel/m36-design.md`): the
editor lives in the kernel as `programs/edit/`, started from the
desktop's third icon, F4 in the file manager or `start
/programs/edit/main.tmxl [<file>]`; four tabs of up to 256 KiB with an
undo history per tab, the colours from `lib/tamxl/lexer.tmxl`, checked
against the compiler's lexer by a test. The services are `spawn_with`
(with `SPAWN_DEBUG` and `SPAWN_TEST`), `check`, `info`, `log`, `shell`
and `stay`; the generator keeps a line table, so a fault names its
line, and a range check its procedure. The terminal pane is the
desktop's `Term` drawn into the program's pixels, with a shell fed
from the main loop. Shift and Ctrl with the arrows and Shift+Tab came
to the keymap and both viewers. The check reports the first error
only. The course got lesson 17, programs and windows (`start`, the
library's requests, a file, a window with the toolkit), with episode
18 of the videos.

## M37 – Several cores, version 0.14.0 (reached in the container)

- **Starting the cores**: the MADT names them (four on the Lenovo);
  INIT and SIPI start each with a trampoline in the project's own
  assembler, a stack, GDT, IDT and APIC timer of its own; the boot log
  says `smp: 4 cpus`; the container gets `TAMXOS_SMP` (`-smp`), the
  Lenovo its four cores; one core or a core that does not come stays
  the single-core scheduler of M34.
- **The kernel on the first core, the programs on the others**: every
  driver and the desktop stay with the first core's loop, so nothing in
  the kernel needs a lock; the other cores take processes from one
  ready queue; a service call becomes a message in a ring the first
  core answers, an interprocessor interrupt wakes the waiting side.
  Which data a core may touch is again the type checker's business: a
  context for code on the other cores that reaches only the rings.
- **`top`** shows every core's load; `selftest: smp` runs a program on
  every core; the fuzz tests of M29 run on a core beside the kernel.

Version 0.14.0. Test: `scripts/smp-test.ps1` on `tamxos-next` with
`-smp 4`: four programs with a tight loop each show four busy cores in
`top` while the shell and the desktop answer; `kill` of each.

Reached in the container (ADR 0052, `docs/kernel/m37-design.md`): the
trampoline is one `asm proc` with 16-, 32- and 64-bit parts copied to
`0x8000`, and the boot log says `smp: 4 cpus` under UEFI and SeaBIOS.
Instead of rings each core has a one-entry mailbox (`Core`), and a
process moves rather than its service calls: the first core hands a
ready process to an idle core when its next instruction is its own
code, and a service call from a core brings the process back through a
gate, so every service still runs on the first core. The context
`core` and statics `in core` are in both compilers, with core-safety
for the `any` procedures that core code calls. `top` shows every
core's load, `ps` the core; `start -t` starts a kernel test as a
process, and `dev-test` runs the fuzz test of the network that way on
a core; those of the web server and SSH are larger than a process
region and stay with `test` on the first core.

## Options after that

[roadmap3.md](roadmap3.md) takes these up, with the loose ends of M36
and M37 first.

- The screen's resolution from the firmware (GOP and VBE modes) instead
  of 1024×768 on every PC.
- A font with the Latin-1 glyphs, so that umlauts show in the shell and
  the editor.
- More programs: a viewer for images and text, a calculator, a clock.
- The options of the first roadmap: bounds checks in the language,
  unlocking the disk over SSH, FUSE on the host tool.

## How the rounds run

One milestone is one round and one pull request; M34 and M36 may take
two. A round:

1. ADR under `docs/decisions/`, design page `docs/kernel/mNN-design.md`
   with its German counterpart, the plan in it before the code.
2. Kernel and programs, the host test, the script on `tamxos-next`;
   the whole suite on `tamxos-next` before the PR.
3. The user guide (`docs/guide/`), the introduction where the desktop
   changes, this roadmap's milestone marked reached, both languages.
4. Merge, `scripts/deploy.ps1` to `tamxos`, the self-built kernel on
   the Lenovo, a look at its real screen, keyboard and mouse.

The user's part: try each round on the Lenovo's own screen. Versions
follow the rule in `CONTRIBUTING.md`: the middle number rises with every
round here.
