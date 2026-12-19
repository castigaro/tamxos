# The editor

`Edit` is a program of TamXOs (ADR 0051) for writing TamXL programs on
TamXOs itself: a directory as a tree, files in tabs with the colours of
the VS Code extension, and in the pane below the problems of a check,
the debug console of a run and a terminal. It starts from the
desktop's third icon, from F4 in the file manager on the entry under
the cursor, or with `start /programs/edit/main.tmxl [<file or
directory>]`, or shorter `edit [<file>]`, in a shell of a desktop
session; without a session it has no window and ends at once.

Started with a file, the editor opens that file's directory as the tree
and the file in a tab; with a directory, that directory; without an
argument, the working directory (the home from the icon).

## The window

At the top the toolbar: Save, Check, Run, Stop, Test, Find, Undo and
Redo, and the tree's directory at the right. At the left the tree, at
the right the tabs and the text with line numbers. Below them the pane
with three tabs: Problems, Debug console and Terminal. At the bottom
the status line: line and column, `changed` while the file has unsaved
changes, `running` with the id while a started program runs, and the
last message.

The part that takes the keys has the orange frame or name; F4 moves on
from the tree to the text to the pane, a click as well. The maximize
button lets the window fill the screen below the status bar, however
large the screen is (M46, M56b): the text gets the extra rows and columns, the pane
keeps its height.

## Keys

Anywhere:

| Key | Does |
| --- | --- |
| F4 | moves the keys between tree, text and pane |
| F5 | saves and runs the program |
| Shift+F5 | stops the running program |
| F6 | saves and checks the program |
| F7 | saves and runs the program as `test` does, without the restriction; for admins |
| F9 | shows the next tab of the pane: Problems, Debug console, Terminal |
| F3, Shift+F3 | finds the text searched for last, forwards or backwards |
| F10 | quits, asking first when files have changes |
| Ctrl+S | saves the file |
| Ctrl+W | closes the tab, asking first when it has changes |
| Ctrl+N | makes a new file in the tree's directory and opens it |
| Ctrl+F | finds a text; the selection is the suggestion |
| Ctrl+R | replaces: asks the text, then the replacement; Next replaces the found place and finds the next, All replaces every place as one change |
| Ctrl+G | goes to a line |
| Escape | clears the problems |

In the text:

| Key | Does |
| --- | --- |
| letters, digits, signs | type; a selection is replaced |
| Enter | a new line with the indentation of the line above |
| Tab, Shift+Tab | indent and take back by four spaces: the lines of a selection, or the cursor's place and line |
| Backspace, Delete | delete before and after the cursor, or the selection |
| arrows | move; with Shift they select, with Ctrl Left and Right go by words |
| Home | to the first non-blank of the line, then to its start |
| End | to the line's end |
| PageUp, PageDown | move by a page |
| Ctrl+Home, Ctrl+End | to the text's start and end |
| Ctrl+PageUp, Ctrl+PageDown | the tab before and after |
| Ctrl+Z, Ctrl+Y | undo and redo; a run of typing undoes as one step |
| Ctrl+A | selects all |
| Ctrl+C, Ctrl+X, Ctrl+V | copy, cut and paste through the clipboard |
| Ctrl+Insert, Shift+Delete, Shift+Insert | copy, cut and paste as well |

In the tree:

| Key | Does |
| --- | --- |
| Up, Down, PageUp, PageDown, Home, End | move |
| Enter | opens a file in a tab, opens or closes a directory |
| Right, Left | open and close a directory |
| Insert | a new file |
| F2 | renames the entry |
| Delete | deletes the entry after a question; a directory only when empty |
| Ctrl+R | reads the directory again |

In the pane: Enter on Problems opens the first problem; the arrows and
PageUp scroll the problems and the console. In the terminal every key
goes to its shell, Shift+PageUp and Shift+PageDown scroll its history,
Shift+Insert pastes, Escape gives the keys back to the text.

## The mouse

A click in the text puts the cursor there, a drag selects, a double
click selects the word. The wheel scrolls the text, the tree or the
pane under the pointer. The scroll bar at the text's right edge shows
where the view stands in the file (0.41.0): a click above or below its
thumb moves by a page, dragging the thumb moves through the file. A click on a tab shows it, on its `x` closes
it. A click in the tree selects, a double click opens; the right button
opens a menu: New file, New directory, Rename, Delete, Refresh and Open
a shell here. A click on a problem opens it; the toolbar's buttons do
what their keys do.

## Colours

The colours are those of the VS Code theme "TamXOs Dark", from a copy
of the compiler's lexer under `/lib/tamxl/lexer.tmxl`: keywords orange,
comments green, strings and characters yellow, numbers, `true` and
`false` blue, types light blue (`u8` to `u64`, `i8` to `i64`, `bool`,
`str` and names in capitals with small letters, such as records), a
name before `(` light orange, `sys`, `mem` and `cpu` grey, and what the
compiler would refuse to read red. The body of an `asm` procedure is
light blue. The current line has a dark band and an orange number, the
bracket at the cursor and its partner an orange frame.

## Check, run and test

Check, Run and Test save every changed tab first. They work on the
program the active file belongs to: the `main.tmxl` of its directory
when there is one, else the file itself.

- **Check** runs the compiler's checker as the restricted mode does and
  lists the first error under Problems, with the file and the line;
  the line gets a red mark and a red underline. A file without `kmain`
  passes when it is sound, so a library file can be checked alone.
- **Run** starts the program as a process of the editor's user and
  shows the debug console: `run <path>`, what the program writes, and
  how it ended, with its code, `stopped`, or `ended by a fault`. A
  fault puts a problem at its line and opens it: the line itself for
  an exception, the procedure's line for a range check of the sandbox.
  A program that does not compile shows its error under Problems.
- **Stop** ends the running program.
- **Test** runs the program without the restriction, as the shell's
  `test` does; only admins may.

`ps` and `log <id>` show the started program like any other; the
editor's own log names what it saved, checked and ran.

## The terminal

The Terminal tab holds a shell of its own, as the editor's user in the
editor's working directory, drawn by the same terminal the desktop's
shell windows use. `exit` starts a new one; it ends with the editor.
Two terminals exist at a time on the whole machine.

## Files

The editor keeps a file's line endings (0.41.1): a file with CR LF is
shown with LF, the status line says so, it counts as unchanged until it
is edited, and Ctrl+S writes CR LF again, for every line once any line
had it.
Files on `/boot` and the mounts are read and written with the rights
the volumes give, as in the file manager. On the TamXOs disk Ctrl+S
writes the file as `<name>.saving` first and puts it in place of the
old one in one step, keeping the old one's owner and mode, so a full
disk or a crash during the save leaves the old file whole.

## Limits

- Four tabs, each file below 4 GiB as far as the memory a program may
  take reaches (0.41.0; up to 256 KiB before); a file that does not fit
  is refused with `not enough memory for this file`. A line longer than
  1024 bytes shows its first 1024.
- The undo history keeps the last 1024 changes and 32 KiB of their
  bytes per tab; a single change larger than that cannot be undone, and
  the status line says so.
- The clipboard holds 1 MiB (4096 bytes before 0.41.0).
- Text is UTF-8 (M41): the cursor, Backspace and Delete take a whole
  character, columns count characters, and a character beyond Latin-1
  shows as `?`.
- A check reports one error, the first, as the compiler does.
- One started program at a time; its debug console keeps the last
  32 KiB.
- Tabs are shown as one space; the editor writes spaces.
