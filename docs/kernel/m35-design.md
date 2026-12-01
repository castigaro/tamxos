# M35 – The toolkit and the file manager

Design of the second program round of roadmap 2 (ADR 0050): the
services every volume needs, the toolkit under `lib/ui/`, the file
manager under `programs/files/`, the function keys and the desktop's
second icon.

## The pieces

| File | Holds |
| --- | --- |
| `kernel/proc.tmxl` | the services `font`, `dir`, `stream_begin/put/end`, `space`, `chmod`, `chown`, `open_shell`; `read`, `stat`, `mkdir`, `remove` and `rename` on `/boot` and `/mnt` |
| `kernel/keymap.tmxl` | F1 to F11 as xterm sequences |
| `kernel/desktop.tmxl` | the icon `Files`, `desktop_start_program`, `desktop_open_shell_at` |
| `kernel/main.tmxl` | embeds the toolkit and the file manager |
| `lib/sys.tmxl` | the wrappers and records of the new services |
| `lib/ui/ui.tmxl` | the `Ui` record, the theme, the clipped drawing of rectangles, glyphs and text |
| `lib/ui/keys.tmxl` | the key decoder: bytes of key events to `UI_KEY_*` codes with Shift and Ctrl |
| `lib/ui/widgets.tmxl` | `UiPanel`, `UiList`, `UiField`, `UiButton`, `UiMenu`, `UiDialog`, `UiTabs`, `UiText` |
| `programs/files/main.tmxl` | the window, the two panes, the keys, the mouse, the dialogs and the menu |
| `programs/files/pane.tmxl` | one pane: its path, the entries read through `dir`, the sort, the filter, the marks, the view |
| `programs/files/ops.tmxl` | copy, move, delete and compare as stepped jobs with progress |

## Services

The numbers continue `lib/sys.tmxl` (`SYS_*`) and `PROC_SYS_*`:

| n | Call | Arguments | Result |
| --- | --- | --- | --- |
| 21 | `font` | `p` buffer of 1792 bytes since M41 (a buffer of 768 gets the ASCII part), `b` its size | the bytes copied |
| 22 | `dir` | `p` `@DirReq` (path, buffer, cap) | the bytes of the listing, `SYS_FAIL` with errno |
| 23 | `stream_begin` | `p` path, `b` length, `c` the size to come | 0 or `SYS_FAIL` |
| 24 | `stream_put` | `p` bytes, `b` length | 0 or `SYS_FAIL` |
| 25 | `stream_end` | `b` 1 to keep the file, 0 to drop it | 0 or `SYS_FAIL` |
| 26 | `space` | `p` `@SpaceReq` (path, `@SysSpace`) | 0 or `SYS_FAIL`; total and free KiB, 0 where the volume does not say |
| 27 | `chmod` | `p` path, `b` length, `c` mode | 0 or `SYS_FAIL` |
| 28 | `chown` | `p` path, `b` length, `c` uid | 0 or `SYS_FAIL` |
| 29 | `open_shell` | `p` path, `b` length | 1 when a shell window opened |

A listing is one line per entry, `<kind> <size> <stamp> <name>` with
the kind `f`, `d`, `l` (a link) or `?`, the size in bytes, the stamp of
TamFS (0 elsewhere) and the name to the end of the line; the root lists
`boot` and `mnt` as directories when they exist, `/mnt` lists the
mounts. The kernel reads a directory under `/boot` or `/mnt` with
`boot_list` into its own buffer of 16 KiB and turns the lister's lines
(`name size`, `name/`, `name -> target`, `name ?`) into this form. A
listing cut by the program's buffer sets errno `SYS_E_NO_SPACE`.

Paths resolve against the process's working directory as before;
`vfs_boot` says whether one lies under `/boot` or `/mnt`, and
`mnt_allowed` takes the process's admin flag for every such call, as
the shell sets it per command. The FAT errors map to the `SYS_E_*`
codes, with `SYS_E_READ_ONLY`, `SYS_E_BUSY` and `SYS_E_CROSS` new.

A stream belongs to the process: `stream_begin` on TamFS creates or
truncates the file and the puts write at growing offsets; elsewhere it
is `boot_stream_begin`, `boot_stream_put` and `boot_stream_end`, which
allow one stream in the kernel at a time. `proc_end` ends an open
stream without keeping the file.

## Keys

`keymap_translate` sends F1 to F11 as `ESC [ n ~`, n = 11, 12, 13, 14,
15, 17, 18, 19, 20, 21, 23, with `; m` before the `~` for Shift (2),
Ctrl (5) or both (6); F12 stays the console's. The browser page and the
native viewer send the same bytes for `F1` to `F11` (`F9` with Ctrl+Alt
stays the emergency chord). `lib/ui/keys.tmxl` decodes `ESC [ n ~`,
`ESC [ n ; m ~`, `ESC [ A` to `D`, `ESC [ H`/`F`, `ESC O P` to `S`,
Enter, Tab, Backspace, Escape (alone, after `UI_KEY_HOLD` events
without a follow-up) and plain bytes into `UiKey` (code, modifiers,
the byte).

## The toolkit

`Ui`: the pixels and their size, the font (768 bytes from `font`, 1792 since M41),
the colours (the desktop's palette: background `0x1B2A41`, panel
`0x2A3A55`, border `0x4A5F80`, text `0xE0E0E0`, dim text `0x9AA8BC`,
accent `0xFF8800`, selection `0x3A5A8A`, black for text views) and a
dirty rectangle that `ui_flush` hands to `sys_flush`. Drawing:
`ui_fill`, `ui_frame`, `ui_glyph`, `ui_text` (bytes, clipped to a
width), `ui_text_right`, `ui_dec`.

Widgets, each a record the program owns with `x`, `y`, `w`, `h`:

- `UiPanel`: a frame with a title.
- `UiList`: `count`, `top`, `cursor`, `rows`, the text of item i
  through `items: proc(u64, u64, @u8, u64) -> u64` (list id, index,
  buffer, cap) and a mark flag through `marked: proc(u64, u64) -> bool`;
  `ui_list_draw`, `ui_list_key` (Up, Down, PageUp, PageDown, Home, End
  move; Enter answers `UI_ACT_OPEN`), `ui_list_click` (a click selects,
  a second within 40 ticks on the same row answers `UI_ACT_OPEN`),
  `ui_list_wheel`.
- `UiField`: a text of up to 255 bytes with a cursor; `ui_field_key`
  edits (Left, Right, Home, End, Backspace, Delete, bytes), Enter
  answers `UI_ACT_OK`, Escape `UI_ACT_CANCEL`.
- `UiButton`: a label, `ui_button_click`.
- `UiMenu`: up to 16 items with a key hint each, `open`, `selected`;
  `ui_menu_key` and `ui_menu_click` answer the item.
- `UiDialog`: a title, up to 4 lines of text, an optional `UiField`,
  up to 3 buttons, `selected`; drawn centred; keys Tab, Left, Right,
  Enter and Escape; `ui_dialog_click`.
- `UiTabs`: names and the current one.
- `UiText`: a text buffer of the program shown line by line from
  `top` with `ui_text_key` scrolling, in text or hex form.

## The file manager

`FmPane` (two statics): the path (`/`, `boot/…`, `mnt/<name>/…`, the
home), the raw listing from `dir` (a buffer of 64 KiB), a table of up
to 1024 entries (offset, name length, kind, size, stamp, marked), the
sort order (name, size, date; directories first), the filter typed so
far, the mask, the list widget, the free and total KiB from `space`.
`fm_pane_read` fills the table and sorts it with an insertion sort by
the chosen key.

The window is 760×500 pixels: a title line with the version, the two
panes side by side with their path line and `free / total` above each,
a key bar at the bottom (`F3 View  F4 Edit  F5 Copy  F6 Move  F7 Mkdir
F8 Delete  F10 Quit`), and a status line for the filter and messages.
Keys: Tab switches the pane, Up/Down/PageUp/PageDown/Home/End move,
Enter opens a directory or views a file, Backspace goes up, Insert and
Space toggle the mark and move down, F3 views (text, `h` switches to
hex, Escape returns), F4 answers `no editor yet` (M36), F5 copies the
marked entries or the one under the cursor into the other pane after
a question, F6 moves them (a rename when the other pane is the same
directory, through a field with the new name), F7 asks a name and
makes a directory, F8 asks and deletes, F10 quits, Ctrl+R rereads
both panes, Ctrl+S cycles the sort, Ctrl+M asks a mask, Ctrl+P shows
the properties (size, owner, mode and date on TamFS; `chmod` and
`chown` fields for admins), Ctrl+D compares the panes and marks the
entries that differ in name or size, Ctrl+B opens the bookmarks (`/`,
`/boot`, the home, every mount), Ctrl+O opens a shell in the pane's
directory. Typing a letter filters the list to the names that start
with the letters typed; Escape clears the filter. The mouse: a click
focuses the pane and selects, a double click opens, a drag from one
pane into the other copies the dragged entry, the right button opens
the menu with the same commands.

Copy, move and delete are stepped jobs in `ops.tmxl`: a job walks the
marked entries, directories recursively through `dir` into its own
stack of paths, and copies a file in pieces of 32 KiB through `read`
and `stream_put`, drawing the progress (file name and bytes) and
checking for Escape between the pieces; a move is a copy followed by a
delete, except a rename on the same volume; a delete removes files
and empty directories from the leaves up. Errors stop the job with the
message in the status line.

## The desktop

The icon `Files` sits right of `Shell`; a double click, or Enter on
it, starts `/programs/files/main.tmxl` through `desktop_start_program`
as the session's user with the home as the working directory. The
process layer's hook `proc_shell_open` points at
`desktop_open_shell_at`, which opens a shell window and sets its
working directory to the path when the process's user is the
session's user or an admin.

## Tests

`kernel/tests/ui_test.tmxl` draws every widget into a RAM buffer of
320×200 and checks pixels and the answers of keys and clicks, and the
key decoder with every sequence. `kernel/tests/proc_test.tmxl` gains
the new services on TamFS and on an ESP in RAM: `dir` at the root and
below `/boot`, a stream onto both, `space`, `chmod` and `chown`, the
`font`. `scripts/files-test.ps1` (`tamxos-next`, QMP): a throwaway user
logs in at the console, opens the file manager from the icon, and the
script types F7, F5, F6, F8 with names and reads the results and the
checksums over SSH.

## Open points

- The editor (M36) takes F4 through `spawn`.
- Dates and owners for the entries of other volumes.
- A terminal view widget for the editor's shell pane (M36).

## Notes from later rounds

- Service 30 is `cwd` (`sys_cwd`): the working directory the program
  was started in, without a leading slash and empty for the root.
- Names: `proc_on_boot` routes `read`, `stat`, `mkdir`, `remove` and
  `rename` under `/boot` and `/mnt` through `boot_*` with
  `mnt_allowed` set from the process; `proc_dir_convert` turns the FAT
  and mount listers' lines into `dir`'s form; a stream lives in
  `Process.stream_*`. The keymap's F keys come from `keymap_fn_number`
  and `keymap_csi_fn`; the desktop's icons are `DESK_ICONS` placed by
  `desk_icon_rect_at`.
- Pieces of a FAT stream are whole clusters except the last, so
  programs write pieces of 32 KiB; a dropped stream on the ESP leaves
  the old file.
- `lib/ui/` is a kit of records the program owns, without a widget tree
  and without allocation. A request record may not hold a pointer to a
  local, so programs keep request buffers in statics.
- The VS Code extension runs `tamxlc` from the workspace root
  (`rootFor`), so `use "/lib/..."` resolves.
