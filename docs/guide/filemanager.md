# The file manager

`Files` is a program of TamXOs (ADR 0050): two panes over the file
systems the kernel reaches, driven by the keys of the classic two-pane
managers or by the mouse. It starts from the desktop's second icon, or
with `start /programs/files/main.tmxl` in a shell of a desktop session;
without a session it has no window and ends at once.

## The window

Each pane shows one directory: its path, the number of entries, the
free space of its volume, and the entries, directories first. The pane
with the keyboard has the orange frame. The key bar at the bottom names
the main keys, the status line shows the filter and the last message.

The left pane starts in the home, the right one at the root. The root
shows `boot` while the EFI system partition is mounted and `mnt` while
something is mounted there; `/mnt` lists the mounts. Entries carry
their size, `/` for a directory, `->` for a link and `?` for anything
else; sizes, owners and dates are TamFS's, other volumes report 0 for
the owner and the date.

## Keys

| Key | Does |
| --- | --- |
| Tab | switches the pane |
| Up, Down, PageUp, PageDown, Home, End | move the cursor |
| Enter | enters a directory, starts the viewer on a file |
| Backspace | goes to the directory above |
| Insert, Space | marks the entry and moves down |
| F3 | starts the viewer on the file under the cursor: text or a BMP, PPM or PGM picture ([programs.md](programs.md)) |
| F4 | starts the editor on the entry under the cursor ([editor.md](editor.md)) |
| F5 | copies the marked entries, or the one under the cursor, into the other pane after a question |
| F6 | moves them there; with both panes in the same directory it renames the entry under the cursor |
| F7 | makes a directory after asking its name |
| F8 | deletes the marked entries, or the one under the cursor, after a question |
| F10 | quits |
| Ctrl+R | reads both panes again |
| Ctrl+S | cycles the sort: name, size, date (directories always first) |
| Ctrl+M | asks a mask: `*.tmxl`, `a*` or a text the name holds; empty shows all |
| Ctrl+P | the properties: kind, size, owner, mode and stamp; `chmod` and `chown` for the owner and admins |
| Ctrl+D | compares the panes and marks what the other pane lacks or has in another size |
| Ctrl+B | the bookmarks: `/`, `/boot`, the home and every mount |
| Ctrl+O | opens a shell window in the pane's directory |
| letters | filter: the list keeps the names that start with what was typed; Backspace takes a letter back, Escape clears |
| Escape | stops a running copy, move or deletion |

## The mouse

A click focuses the pane and selects the entry, a second click on the
same entry within half a second opens it. The `..` button at the right
of a pane's path row goes to the directory above, as Backspace does
(0.41.2). The wheel scrolls the pane
under the pointer. A press on an entry followed by a release in the
other pane copies that entry there, after the question. The right
button opens a menu with the same commands as the keys. The key bar's
labels are buttons too.

## Copies and moves

A copy or move walks directories and copies files in pieces of 32 KiB;
the status line shows the file and the KiB done, Escape stops between
two pieces and drops the file half written; a file of that name that
was there before stays as it was. A move on the same volume
is a rename; across volumes it is a copy and a deletion. Copies go to
`/boot` and the mounts as well as from them, with the rights the
volumes give: `/mnt` is for admins, and a read-only mount refuses. A
copy is stopped by its first error, named in the status line.

## Limits

- One window per program. The maximize button lets it fill the screen
  below the status bar, however large the screen is (M46, M56b); the panes share the
  width.
- A listing holds up to 1024 entries.
- Names are UTF-8; the font shows ASCII and Latin-1 (M41), any other
  character as `?`.
