# M36 – The editor

Design of the third program round of roadmap 2 (ADR 0051): the editor
under `programs/edit/`, the lexer copy under `lib/tamxl/`, the services
that let a program check, run and watch another one and talk to a
shell, the line table of the generator, the shell panes, and the
modifier keys the editor needs.

## The pieces

| File | Holds |
| --- | --- |
| `kernel/proc.tmxl` | the services `spawn_with`, `check`, `info`, `log`, `shell` and `stay`; the parent of a child and `EV_CHILD`; the line table of a debug start and the fault's line in the log |
| `kernel/pterm.tmxl` | the shell panes: a `Term` and a `Shell` each, the queue of typed bytes, `pterm_poll` from the main loop |
| `kernel/draw.tmxl` | `draw_to` and `draw_to_screen`: drawing into a program's pixels instead of the screen |
| `kernel/tamxl/gen.tmxl` | the line table: `gen_line_note`, `gen_line_count`, `gen_line_pos`, `gen_line_no`, `gen_line_file` |
| `kernel/keymap.tmxl` | arrows with Shift and Ctrl, Shift+Tab |
| `kernel/desktop.tmxl` | the icon `Edit`, `desktop_program_stay` |
| `kernel/main.tmxl` | embeds the editor and the lexer copy, sets the pane hooks, calls `pterm_poll` |
| `lib/sys.tmxl` | the records and wrappers of the new services |
| `lib/ui/keys.tmxl` | `ESC [ Z` as Shift+Tab |
| `lib/tamxl/lexer.tmxl` | the copy of the compiler's lexer: `JlTok`, `tl_next`, the keyword and punctuation tables, `tl_is_type_name` |
| `programs/edit/main.tmxl` | the window, the layout, the tabs, opening and saving, the dialogs, the tree's menu, the keys, the mouse, the event loop |
| `programs/edit/text.tmxl` | `EdText`: the gap buffer, lines and asm marks, cursor and selection, undo and redo, indentation, find and replace, brackets |
| `programs/edit/tree.tmxl` | the tree: rows with depth, directories opened in place, read through `dir` |
| `programs/edit/view.tmxl` | the colours, the text with line numbers, selection, bracket match and the problem's underline, the tabs, the toolbar, the status line |
| `programs/edit/panes.tmxl` | the problems, the debug console and the terminal; check, run, test and stop |
| `programs/files/main.tmxl` | F4 starts the editor on the entry under the cursor |

## Services

| n | Call | Arguments | Result |
| --- | --- | --- | --- |
| 31 | `spawn_with` | `p` `@SpawnReq` (path, arguments, flags, `@Diag`) | the child's id; `SYS_FAIL` with `SYS_E_COMPILE` and the error in the `Diag`, `SYS_E_DENIED` for `SPAWN_TEST` without admin rights, `SYS_E_BUSY` without a free slot |
| 32 | `check` | `p` `@CheckReq` (path, flags, `@Diag`) | 0 when it passes, 1 with the error in the `Diag` |
| 33 | `info` | `p` `@InfoReq` (id, `@ProcInfo`) | 0; state, outcome, code, vector, address, the fault's line and file, the log's total |
| 34 | `log` | `p` `@LogReq` (id, from, buffer, cap, next) | the bytes copied from the log's running count `from`; `next` the count after them |
| 35 | `shell` | `p` `@ShellReq` (op, id, size, data, pixels, place, changed rectangle) | open: the pane's id; input: the bytes taken; draw and scroll: 1 when pixels changed; close: 0 |
| 36 | `stay` | – | 0; the window stays after a close event |

`SPAWN_TEST` (1) compiles without the restriction, as `test` does, for
admins only; `SPAWN_DEBUG` (2) keeps the line table. A child started by
`spawn_with` has the caller as its parent: its `sys.write` and its end
send the parent `EV_CHILD` with the child's id once, and the parent's
`info` or `log` of it arms the next. `info` and `log` answer for
processes of the caller's user, and for any process to an admin. The
log's running count goes on when the ring of 4 KiB drops old bytes;
`log` then starts at the oldest byte still there.

`check` loads and checks the program like `start` does, as the
caller's user, with `check_program(false)`, so a file without `kmain`
passes when it is sound; `CheckReq.flags` with `SPAWN_TEST` checks
without the restriction. `Diag` holds the file as the compiler names it
(from the root, without the slash), the line and the message, each cut
to 256 bytes.

## The line table

`gen_stmt` calls `gen_line_note(line, false)` before it generates a
statement and `gen_proc` calls `gen_line_note(proc_line, true)` at a
procedure's start; an entry holds the code offset, the line (with bit
31 on a procedure's first entry) and the file index, and a new entry at
the same offset replaces the last one. The table resets with
`gen_program` and stops at 32768 entries, which the kernel's own build
passes without harm. `proc_start_as` with `SPAWN_DEBUG` copies it and
the names of the compile's files (128 at most, 16 KiB) into the process
layer, tagged with the child's id.

`proc_dbg_entry` finds the last entry at or before an address in the
region by binary search; with `whole` it walks back to the procedure's
first entry. An exception names the entry of its `rip`. A range check
of the sandbox jumps to its procedure's trap block, whose `call [sys_trap]`
leaves the return address after the block; `proc_trap` keeps it in
`proc_trap_rip`, and the lookup takes the byte before it with `whole`,
so the fault names the procedure's line. The fault's log line gains
`, at <file>:<line>` or `, in the procedure at <file>:<line>`.

## Shell panes

`kernel/pterm.tmxl` holds `PTERM_MAX` (2) panes. `pterm_open` checks
the size (2 to 256 columns, 2 to 128 rows, at most `TERM_CELLS`), sets
up the `Term` and a `Shell` with `pterm_write_0` or `_1` as its output,
the process's user and working directory, `shell_set_pumped`, and
starts it with its banner. Input goes into a queue of 1 KiB;
`pterm_poll`, called after `proc_poll` in the main loop, feeds it to
`shell_feed` and pumps a running job, so a command runs on the kernel's
stack as in a shell window, and a shell that exits is started again.
Output goes into the `Term` and tells the process once through
`EV_SHELL`.

A draw places the terminal at `x`, `y` of the program's pixels:
`draw_to` points `draw_fill`, `draw_glyph` and `draw_pixel` at them
(clipped to their width and height), `term_flush` draws the changed
cells, or every cell when the pane is new or moved or the request's
`cols` is 1, and `draw_to_screen` turns back. The answer carries the
changed rectangle, which the program flushes with its own. A scroll
first moves the view into the history by `rows` lines (up with `cols`
1); a typed key brings it back to the end. A pane closes with its
process.

## Keys

`keymap_translate` sends the arrows with Shift (2), Ctrl (5) or both
(6) as `ESC [ 1 ; m A` to `D`, and Tab with Shift as `ESC [ Z`; the
browser page (`modifierCode`) and the native viewer (`arrow_bytes`,
`back_tab_bytes`, a `WM_CHAR` 9 with Shift dropped) send the same.
`lib/ui/keys.tmxl` decodes `ESC [ Z` as `UI_KEY_TAB` with Shift; the
modifier form of the arrows it knew. The desktop's shell windows hold
these sequences until their final byte, as before, and the shell
ignores sequences with parameters.

## The editor

The window is 864 × 504 pixels (584 before M41, which did not fit a desktop drawn at half size): a toolbar (Save, Check F6, Run F5,
Stop, Test F7, Find, Undo, Redo, and the tree's root at the right), the
tree at the left (176 pixels), the tabs and the text at the right, the
pane below with the tabs Problems, Debug console and Terminal, and the
status line with line, column, changes, a running program and the last
message. F4 moves the keys between tree, text and pane, a click as
well.

`EdText` is a gap buffer of `ED_TEXT_CAP` (262144) bytes; `ed_lines`
rebuilds the line starts (16384 at most) and marks the lines of `asm`
bodies after every change. Since 0.41.0 (ADR 0080) the buffer, the line
starts and the marks are blocks of an `Alloc` over an area reserved
after the pixels, which grows through `sys_grow`; a text stays below
4 GiB, and the index follows each change (`ed_lines_inserted`,
`ed_lines_deleted`, `ed_marks_from`) instead of a rebuild. An action begins with `ed_begin`; inserts
and deletions are recorded with their bytes (`ED_UNDO_RECS` 1024,
`ED_UNDO_BYTES` 32768), the oldest action going when either fills, and
a change too large for the history clears it and sets `lost`, which
the status line reports. Typing merges into the last insert of the
same action; a space begins a new action. Enter copies the
indentation of its line up to the cursor; Tab inserts spaces to the
next stop of four or, with a selection over lines, indents each line
that is not empty, Shift+Tab takes up to four spaces back.

Drawing copies each visible line (up to 1024 bytes) and colours it
with `tl_next`: keywords orange, `true` and `false` like numbers,
comments green, strings and characters yellow, numbers blue, the
checker's type names and capitalised names with small letters light
blue, a name before `(` light orange, `sys`, `mem` and `cpu` before `.`
grey, a bad token red, an `asm` body light blue with its comments
green. The current line has a dark band and an orange number, the
selection the theme's selection colour, the bracket at or before the
cursor and its partner an orange frame, and the line of a problem a
red mark in the gutter and a red underline. Only the parts that
changed are drawn again (`edit_need`).

Run and Test save the changed tabs and start the `main.tmxl` of the
active file's directory when there is one, else the file, with
`SPAWN_DEBUG` (and `SPAWN_TEST`); the console shows `run <path>`, the
child's log as it comes and how it ended; a fault adds a problem at its
line and opens it. Check saves and checks the same target. The
editor's own log records `saved <path>`, `check: ok` or `check:
<file>:<line>: <message>`, `run: process <id>` and `run: ended with
code <n>`, which `log <id>` shows and the test reads.

## Tests

`kernel/tests/edit_test.tmxl` compares the lexer copy with the
compiler's lexer on the editor's sources and `kernel/shell.tmxl`, and
covers `EdText`: CR LF, typing with undo and redo, a new change after
an undo, Backspace and Delete, a selection replaced, Enter's
indentation, Tab and Shift+Tab with and without a selection, find both
ways, replace all as one action, brackets, `asm` marks, word and line
moves, Home, a full history and one cleared by a large change, a full
text. `kernel/tests/proc_test.tmxl` gains a parent that checks with and
without the restriction, sees `spawn_with` refuse a compile error and
hears a debug child to its end with the fault's procedure; the line
table's lookups; and a shell pane opened by a program, fed by
`pterm_poll` and drawn into its pixels, fresh and forced.
`kernel/tests/keymap_test.tmxl` and `kernel/tests/ui_test.tmxl` cover
the new sequences. `scripts/edit-test.ps1` (`tamxos-next`, QMP): a
throwaway user starts the editor on a program in its home, types a
broken line, saves, checks (line 7 in the editor's log), takes it back,
checks again, replaces through find, runs (the child's output, `done
3`, the end in the editor's log), writes a file from the terminal pane,
and quits.

## Open points

- The check stops at the first error, as the compiler does.
- A bounds fault names its procedure, not its line.
- One window per program; the editor's window is not resized.
- Several debug processes at a time would need a line table each.

## Notes from later rounds

- The parent link lives in `Process.parent`, `told` and `log_total`;
  a debug start copies the line table to `proc_dbg_*`, one debug
  process at a time. The line table leaves the generated bytes
  unchanged.
- Rule: `lib/tamxl/lexer.tmxl` is the compiler's lexer with `tl_`
  names, and `edit_test` keeps it in step with
  `kernel/tamxl/lexer.tmxl`; a change to the compiler's keywords,
  punctuation or literals changes both.
- A shell takes Esc as the start of a sequence, so QMP tests press
  Enter between Esc and a command.
- Since 0.41.0 (ADR 0080) the text's blocks come from `edit_heap`
  (`lib/alloc.tmxl`), the index keeps marks 0 to 3, a closed tab calls
  `ed_free`, the text has a scroll bar (`EDIT_BAR_W`), and the
  clipboard holds 1 MiB (`PROC_CLIP_CAP` in the kernel, `EDIT_CLIP_CAP`
  in the editor).
