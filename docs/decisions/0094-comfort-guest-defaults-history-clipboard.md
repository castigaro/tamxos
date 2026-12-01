# ADR 0094 – Guest defaults, a lasting history and the browser's clipboard

Status: accepted (0.54.0)

## Context

Roadmap 5 ended with the gpu set on the big Lenovo, started every time
with the same line, `vm start gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`.
The user asked for three things that make daily use easier: the words
of that line as defaults, a command history that outlives the session
like bash's, and copy and paste between the browser and the desktop,
which worked only within TamXOs (Shift+Insert typed the kernel's
clipboard, and nothing could be copied out of a shell window). These
are the first half of the comfort round M65; the phone's keyboard and
the user's own shortcuts are the second half (0.55.0).

## Decision

- **A set's defaults live in `/vm/<name>/start`**, beside its kernel,
  initrd, command line and disk, as the words that would follow the
  name: `[<MiB>] [pci <bdf>|none]... [shm <MiB>]`. `vm start <name>`
  takes them; a word on the command line replaces the file's of its
  kind (the size, the whole list of devices, the share), so `vm start
  gpu 2048` starts the Lenovo's set with less memory and the same
  devices, and `pci none` starts it without them. A file with a word
  the parser does not take stops the start with the file's name and
  the fault, since a guest started with the wrong devices is worse
  than none. `vm default <name> [<words>|none]` shows, writes or
  removes the file with the user's rights, the words checked like a
  command line's and written in one form. The parser is one module,
  `kernel/vmargs.tmxl`, read from the file and from the line alike.
- **The history is the user's file `~/.history`**, mode `60`, 200
  lines in memory and on the disk: a shell loads it when it takes its
  user and appends every line it keeps (not blank, not the same as
  the newest); the file is written anew from the ring once it grew to
  400 lines, so it keeps at least the last 200. Sessions of one user
  share the file but not the ring: a new session sees what the others
  wrote before it started, as bash does. One-shot shells (`ssh host
  "<command>"`) load but never write, so scripts leave no trace.
  `history` lists the ring, `history clear` empties ring and file.
- **The browser's clipboard goes through the kernel's.** A paste in
  the page (Ctrl+V or the browser's menu) sends the text as one
  message, `PASTE` 0x16; the kernel puts it into its clipboard and
  presses Shift+Insert for the window on top, so a shell window types
  it and a program such as the editor pastes it through its own
  Shift+Insert. The other way, every change of the kernel's clipboard
  reaches the viewers once as `CLIP` 0x17: the text a shell window's
  selection copied, or what a program put there with `sys_clip_put`.
  The page writes it to the browser's clipboard, or shows a `copy`
  button when the page may not (plain HTTP, or no gesture of the user
  recent enough). Selecting is the terminal's business: a drag with
  the left button in a shell window's body inverts the cells from
  the press to the pointer, the release copies the rows with their
  trailing spaces removed and a line feed between them, and the next
  key, output or click ends the selection.

## Consequences

- The Lenovo's guest starts with `vm start gpu` once `vm default gpu
  4096 pci 01:00.0 pci 01:00.1 shm 32` was given; the guide shows both.
- The `Shell` record grows by about 50 KiB for the 200 lines; every
  user's home holds `.history`, which `ls` lists like any file, and
  tam's at the root. Host tests that count files turn the file off
  through `shell_hist_persist`.
- The desktop gained one request kind, `DESK_DO_COPY`, one drag kind,
  `DESKTOP_DRAG_SELECT`, and the terminal four fields for the
  selection; the viewer protocol two messages, which the native viewer
  ignores, since it has no clipboard of its own yet.
- A program that reads the clipboard on Shift+Insert gets the browser's
  text the same way; one that binds Ctrl+V itself (the editor) is still
  served, since the browser turns Ctrl+V into a paste before the key
  would reach it.
