# ADR 0072 – The desktop as a domain

Status: accepted (M53d)

## Context

After M53c the first core still owned the screen and everything on it:
the framebuffer, the windows and their terminals, the pointer, the
status bar, the start screen with the console's login, the keymap, the
boot log on the screen and the program windows' pixels. Every program
on a core that drew its window asked the first core to copy its pixels,
and every key and mouse packet waited in the PS/2 rings for the first
core's next round. Under builds and scp transfers that round took up
to 0.94 s; the rings overflowed, and a window dragged through QMP lost
its pointer motion in two of four runs of `console-test`. The roadmap
asks for the desktop, the console and the input as a domain, with the
first core keeping only what has no domain yet.

## Decision

- **The domain `desk after mem, usb, fs`** holds the framebuffer
  (`fb`), the drawing target (`draw`), the desktop with its windows,
  terminals and dialogs, the pointer and the bar, the console's login,
  the keymap and the mouse decoder, and the boot log's text on the
  screen. It enters `fs` for the user database and `/etc`, and `usb`
  for the USB keyboards and pointers.
- **What only the first core may do is queued.** Shells, process
  events and kills, starting a program, the power menu's restart or
  power off, the remote access the first start chose, the boot log
  overlay and the end of the viewers' session are `DeskDo` requests in
  a queue of the domain. `kernel/deskcore.tmxl` carries them out in
  their order after each round and after each viewer message.
- **Shells leave the window record.** A shell window keeps its terminal
  and a generation; its shell lives on the first core and runs for that
  generation only, so a key queued for a window that closed meanwhile
  finds no shell. The shell's output enters the domain for each piece.
- **The first core hands in what it knows.** The address, the host
  name's changes and the local time go into the domain once a second;
  the domain does not read the RTC or the network itself.
- **Program windows are drawn on the program's core.** `sys_flush` of a
  program on a core enters `desk` there and copies the changed pixels;
  only the window's opening, resizing and closing go to the first core.
- **The input is read by any core.** The PS/2 handlers mark that bytes
  wait and wake an idle core; the core runs the console inside `desk`,
  which decodes the keys and the mouse, draws the pointer and a drag,
  and queues what the first core must do, waking it only then. The
  first core reads the input in its main loop as before. The rings
  became shared, with atomic heads and tails.
- **Outside code reaches the screen through copies and entries.**
  `fb_info` copies the size and the modes for `screen`, the viewers,
  `input_init` and the boot lines; the viewers encode tiles inside the
  domain; `desk_remote_*` take a viewer's keys, pointer, wheel, join
  and leave; proc's window hooks enter the domain for each call.
- **The font is read byte by byte** by the service `font`, so it stays
  a frozen static that every domain reads. No language feature was
  added.

## Consequences

- With 20 builds and 17 scp round trips of 4 MiB running meanwhile,
  `desktop-test` and `console-test` pass, and `apps-test` passes while
  the transfers go on; the cores drew windows or read the input 907
  times during it.
- A program's frame no longer waits for the first core's round; the
  first core draws only the windows of programs on itself.
- A shell window's echo still needs the first core: the key reaches
  the domain at once, its shell answers on the first core's next round.
- A build still refuses every other compile of the first core (M53),
  so programs start only between builds.
- The password check of the console's login runs inside `desk` and
  `fs`, wherever the input is read; the desktop waits for it.
- Host tests of the domain run inside `enter desk` and play the first
  core's part through the queue (`desktop_test`); `deskcore_test`
  drives real shells and a program window through the entries, and
  `kernel/tests/desk_outside.tmxl` lets tests outside the domain reach
  the screen.
