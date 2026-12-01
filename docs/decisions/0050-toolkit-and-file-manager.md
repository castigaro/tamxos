# ADR 0050 – The toolkit and the file manager

Status: accepted (M35)

## Context

M34 gave programs a window with their own pixels and events, the file
services on TamFS and the library `lib/sys.tmxl`. Roadmap 2 asks next
for a toolkit, a library of TamXL sources that programs `use` to draw
windows, lists, fields, buttons, menus and dialogs with the kernel's
font and to handle keys, the mouse and the focus, and for a file
manager built with it: two panes over `/`, `/boot`, `/mnt/<name>` and
the home, with the keys of the classic two-pane managers, the mouse,
copies with progress, a viewer, and the admin's `chmod` and `chown`.

A program allocates nothing and runs in the restricted mode, so the
toolkit cannot build a widget tree on a heap; the program owns every
widget as a record in its own statics. The file services of M34 reach
TamFS only, through `fs_*`; `/boot` and the mounts have their own
readers and writers behind `boot_*` in `kernel/vfs.tmxl`, with whole
files and streams instead of writes at an offset, and directory
listings as text lines. The console's keymap sends no function keys,
and neither viewer does.

## Decision

- **The toolkit is a kit, not a tree.** `lib/ui/ui.tmxl` holds the
  `Ui` record (the pixels, their size, the kernel's font fetched
  through `sys_font`, the theme colours of the desktop) and the clipped
  drawing of rectangles, text and glyphs; `lib/ui/keys.tmxl` turns the
  bytes of key events into key codes (`UI_KEY_*`, with Shift and Ctrl)
  through a small state machine that knows the xterm sequences;
  `lib/ui/widgets.tmxl` holds one record and three procedures per
  widget: `UiList`, `UiField`, `UiButton`, `UiMenu`, `UiDialog`,
  `UiTabs`, `UiText` and `UiPanel`, each with a `draw`, a `key` and a
  `click` entry that returns what happened. The program keeps the
  records, decides the focus and routes the events; a dialog is a
  state of the program, not a nested loop. The list's items come from
  the program through a procedure value, so the widget holds no text.
- **Function keys.** The console's keymap sends F1 to F11 as
  `ESC [ n ~` with n from 11 to 23 as xterm does, with the modifier
  code after a semicolon; the browser page and the native viewer send
  the same. F12 stays the console's overlay key, Ctrl+Alt+F9 the
  emergency shell.
- **Services for every volume.** `read`, `stat`, `mkdir`, `remove` and
  `rename` take paths under `/boot` and `/mnt` too and go through the
  `boot_*` procedures with the process's admin right in `mnt_allowed`;
  the new `dir` service lists any directory as one text with a line
  `<kind> <size> <stamp> <name>` per entry, the kernel turning the
  text of the FAT, ext, NTFS and exFAT listers into it, with the
  pseudo entries `boot` and `mnt` at the root; `space` answers the
  volume's total and free KiB; `stream_begin`, `stream_put` and
  `stream_end` write a file in pieces on any volume (TamFS through
  writes at growing offsets), one stream per process, closed when the
  process ends; `chmod` and `chown` change a TamFS entry; `font` copies
  the kernel's 8×8 font; `open_shell` opens a shell window of the
  session with a working directory. A copy is the program's loop of
  `read` and `stream_put` with its own progress and stop.
- **The file manager is a program.** `programs/files/` (`main.tmxl`,
  `pane.tmxl`, `ops.tmxl`) is compiled and started like any program;
  the kernel embeds it and the toolkit, as it embeds `lib/sys.tmxl`,
  so `start /programs/files/main.tmxl` and the desktop's second icon
  `Files` work without an upload, and a copy on the disk takes
  precedence. It keeps two panes, a path line and the free space over
  each, the keys Tab, arrows, Enter, Backspace, Insert, Space, F3 to
  F8, F10, Ctrl+R, typing as a filter, the sort orders, a mask, the
  properties with `chmod` and `chown` for admins, the comparison of
  the panes, bookmarks for the mounts, "open a shell here", and the
  mouse: click, double click, a drag from one pane into the other, the
  menu on the right button.
- **Dates and owners** exist on TamFS only; the listing of another
  volume carries 0 for them, and the sort by date falls back to the
  name there.

## Consequences

- Programs of M36 build on the same kit: the editor's tree, tabs, text
  view and dialogs are its widgets.
- The kernel grows by the embedded sources of the toolkit and the file
  manager, about 100 KiB; the compile of the file manager at `start`
  takes about a second on the Lenovo.
- A stream held by a process blocks the shell's `cp` onto the same
  kind of volume meanwhile (`FAT_E_BUSY`), as the shell's own streams
  block each other.
- `kernel/tests/ui_test.tmxl` draws the widgets into a RAM buffer and
  drives them with keys and clicks; `kernel/tests/proc_test.tmxl`
  covers the new services on TamFS and an ESP in RAM;
  `scripts/files-test.ps1` drives the program on `tamxos-next` through
  QMP and checks every copy, move, rename and delete over SSH.
