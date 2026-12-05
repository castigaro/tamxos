# M65 – Comfort: guest defaults, a lasting history, the clipboard

ADR 0094 decides the shape; this page holds the details of the first
half of M65, version 0.54.0: the words of `vm start` as a set's
defaults, a command history that outlives the session, and copy and
paste between the browser and the desktop. The second half, 0.55.0,
brings the phone's keyboard and the user's own shortcuts.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/vmargs.tmxl` | `VmStartArgs`, `vmargs_parse`, `vmargs_merge`, `vmargs_format`, `vmargs_text`, the codes `VMARGS_*` |
| `kernel/virt/shellvm.tmxl` | `shell_vm_defaults` reads `/vm/<name>/start`; `shell_vm_start` merges the line over it; `shell_vm_default`; the usage line |
| `kernel/shell.tmxl` | `SHELL_HIST_MAX` 200, `shell_hist_load`, `shell_hist_save`, `shell_hist_push`, `shell_hist_path`, `shell_cmd_history`, `shell_hist_persist`, `shell_hist_buf` |
| `kernel/term.tmxl` | the selection: `sel_a`, `sel_b`, `sel_drawn_a`, `sel_drawn_b`; `term_select`, `term_select_none`, `term_cell_at`, `term_sel_text`; `term_flush` draws selected cells inverted |
| `kernel/desktop.tmxl` | `DESKTOP_DRAG_SELECT`, `desk_select_begin`/`update`/`end`, `desk_sel_take`, `DESK_DO_COPY`, `desktop_paste` |
| `kernel/deskcore.tmxl` | `desk_copy`, `desk_remote_paste` |
| `kernel/proc.tmxl` | `proc_clip_hook`, `proc_clip_set`; `proc_clip_put` tells the hook |
| `kernel/net/remote.tmxl` | `REMOTE_MSG_PASTE` 0x16, `REMOTE_MSG_CLIP` 0x17, `remote_clip_set`, `remote_send_clip`, `RemoteViewer.clip_sent` |
| `clients/web/index.html` | the `paste` listener, `MSG_PASTE`, `MSG_CLIP`, `navigator.clipboard`, the `copy` button and the note in the bar |
| `kernel/main.tmxl`, `kernel/shell.tmxl`, `kernel/desktop.tmxl` | version 0.54.0 |

## Guest defaults

`/vm/<name>/start` holds one line of the words that may follow the
name in `vm start`: `[<MiB>] [pci <bdf>|none]... [shm <MiB>]`, at most
256 bytes. `vmargs_parse(p, n, a)` reads such words from any buffer
into a `VmStartArgs`: `mib` (0 for none named), `devs` (a
`VmStartDevs` with the functions and the share's size, 0 for none
named) and `pci_set`, true once a `pci` word came. `pci none` empties
the list and counts as named. The size may only come first; a second
`shm`, a size the share cannot take, a bad or missing function, a third
function or any other word are the faults `VMARGS_MIB`, `VMARGS_SHM`,
`VMARGS_PCI` and `VMARGS_WORD`, named by `vmargs_text`.

`shell_vm_start` reads the file with the shell's rights
(`shell_vm_defaults`, `enter fs` with `users_enter`), parses it, then
parses the rest of the line into a second record and lays that over
the first (`vmargs_merge`: the size, the device list and the share
each replace the file's only when named). A file that does not parse
or is longer than 256 bytes stops the start: `vm: /vm/<name>/start:
<fault>`. A fault on the line gives the usage or the `shm` sizes as
before. The name is checked with `vmboot_name_ok` first, since it
becomes part of the path.

`vm default <name>` shows the file (`/vm/<name>/start: <words>`, or
`vm: no defaults for <name>`), `vm default <name> <words>` parses them
like a command line and writes them back in one form
(`vmargs_format`: the size, then `pci bb:dd.f` in lower-case hex, then
`shm`), `vm default <name> none` removes the file. The file is the
user's, written with the user's rights; TamFS makes the set's directory
on the way when it is missing, so `vm default` works before the set's
files are uploaded.

## The history

The `Shell` record keeps a ring of `SHELL_HIST_MAX` 200 lines of
`SHELL_LINE_MAX` bytes (`hist`, `hist_len`, `hist_n`, `hist_head`),
51 KiB instead of the 4 KiB of 16 lines, and two fields appended at
the end: `hist_file`, whether this shell keeps a file, and
`hist_lines`, the lines the file holds as far as the shell knows.

`shell_set_user` ends with `shell_hist_load`: with `shell_hist_persist`
set, a user and a mounted file system, the shell reads the last
`SHELL_HIST_FILE_CAP` (64 KiB) bytes of `~/.history` (`shell_hist_path`:
the home, a slash unless the home is the root, `.history`) into the
`in fs` static `shell_hist_buf`, skips a line cut at the front, and
pushes every line (`shell_hist_push`: not empty, not over 256 bytes,
not the same as the newest) into the ring, oldest first. Everything
happens inside one `enter fs` with `users_enter(s.uid, s.admin)`, since
the file is the user's and plain users may not read other homes.

`shell_hist_add` pushes the finished line and, when it was new, calls
`shell_hist_save`: a one-shot shell (`s.once`, the exec request of SSH)
writes nothing; otherwise the line and a line feed are appended at the
file's size (`fs_write` at the end creates the file; a new file gets
mode `SHELL_HIST_MODE` 0o60), and once `hist_lines` reached twice
`SHELL_HIST_MAX` the file is written anew from the ring, so it holds at
least the last 200 lines without a rewrite per command. Sessions of one
user share the file, not the ring; another session's lines show up at
the next login.

`history` lists the ring numbered from 1, oldest first, right-aligned
to three digits; `history clear` empties the ring and truncates the
file; anything else is `usage: history [clear]`. `shell_logout` clears
the ring and both fields, as it cleared the ring before.

## The clipboard

### Selecting in a shell window

A press in the body of a shell window (`desk_hit` gives
`DESK_HIT_BODY`, the kind `DESK_KIND_SHELL`) raises the window as
before and now begins `DESKTOP_DRAG_SELECT` (`desk_select_begin`): an
old selection ends and is redrawn, the anchor cell comes from
`term_cell_at(t, ptr_x, ptr_y)`, the pointer clamped to the grid.
While the button is down, `desk_buttons_update` calls
`desk_select_update`: the cell under the pointer and the anchor become
the selection (`term_select`, either order) and the window is flushed
when it changed. The release (`desk_select_end`) ends the drag and, with
a selection, queues `DESK_DO_COPY` with the window and its generation.
A press and release on one cell selects nothing and copies nothing.

The terminal keeps the selection as two cell indexes of the view,
`sel_a <= sel_b`, `TERM_NO_CELL` for none, and what the screen shows of
it in `sel_drawn_a`/`sel_drawn_b`. `term_flush` and `term_changed_rect`
treat a cell as inverted when it is the cursor or selected and as
previously inverted when it was the cursor or in the drawn selection,
so only the cells whose state changed are drawn; a flush without
`force`, or a forced one whose clip covers the whole grid, records the
selection as drawn. Selected cells are drawn like the cursor, the
background in the text's colour and the glyph in the background's.
New output (`term_write` with bytes), a change of the view
(`term_scroll_view`), a resize and `term_invalidate` end or forget the
selection; a key for the shell (`desk_key_shell`) ends it and brings
the view back, as it did for the view alone.

`term_sel_text` writes the selection as UTF-8 into a buffer: the rows
from the first cell's row to the last cell's, the first from its
column and the last to its column, the others whole, each without its
trailing spaces and with a line feed between the rows; a cell's
Latin-1 byte becomes one or two UTF-8 bytes (`utf8_put`), and the text
stops where the buffer would overflow.

### The first core

`desk_act` carries `DESK_DO_COPY` out with `desk_copy(i, gen)`: inside
the domain `desk_sel_take` checks the window, its generation and its
kind and writes the text into `desk_clip` (4 KiB), outside it
`proc_clip_put` makes it the kernel's clipboard. `proc_clip_put` now
calls `proc_clip_hook` after every change, a hook `in any` that
`remote_init` points at `remote_clip_set`; `proc_clip_set` is the
same without the hook, for a paste that came from a viewer and should
not be sent back. Programs' `sys_clip_put` goes through `proc_clip_put`
too, so what the editor copies reaches the browser.

`desk_remote_paste(p, n)` is the viewer's paste: `proc_clip_set`, then
inside the domain `desktop_paste`: a shell window on top gets
`desk_paste`, which types the clipboard through `DESK_DO_PASTE` as
Shift+Insert did; a program window on top gets the six bytes of
Shift+Insert, `ESC [ 2 ; 2 ~`, as key events and reads the clipboard
itself, as the editor, Files and the calculator do; a dialog gets
nothing.

### The viewer protocol

`REMOTE_MSG_PASTE` 0x16 carries UTF-8 text from the client, up to
`REMOTE_CLIP_CAP` 4096 bytes (a longer one is cut), handled only after
the login like keys. `REMOTE_MSG_CLIP` 0x17 carries the clipboard to
the client: `remote_clip_set` keeps the text behind the message byte
in `remote_clip_msg` and counts the change in `remote_clip_gen`; every
viewer carries `clip_sent`, the change it has, set to the current one
when it attaches, so a login does not overwrite the browser's clipboard
with what was copied before; `remote_serve` sends the message after the
tiles whenever the viewer is behind and the message fits. The native
viewer parses the message as `Message::Other` and ignores it.

### The page

The page listens for the document's `paste` event while logged in,
takes the text, turns `\r\n` and `\r` into `\n`, encodes it as UTF-8,
cuts it at 4096 bytes on a character's boundary and sends one `PASTE`
message; Ctrl+V no longer reaches the kernel as a key, so the browser
fires that event. A `CLIP` message decodes to `clipText`;
`navigator.clipboard.writeText` writes it where the page is a secure
context (HTTPS) and the browser allows it, and the bar notes `copied`
for a moment; otherwise the bar shows a `copy` button, which copies on
the click (a gesture the browser accepts) through `execCommand("copy")`
or the clipboard API and then hides.

## Tests

- `kernel/virt/tests/vmargs_test.tmxl`: the parser, its faults, the merge
  and the words written back.
- `kernel/tests/shell_test.tmxl`: 260 and 261 (the defaults from the
  file, `vm default`), 262 (the history file: load, append, blanks and
  repeats, the mode, `history`, `history clear`, the rewrite at 400
  lines, the one-shot shell); the test turns `shell_hist_persist` off
  elsewhere, since its listings count files.
- `kernel/tests/desktop_test.tmxl` 62: the selection, its pixels, the
  copy request, keys and output ending it, `desktop_paste` for a shell
  and a program window.
- `kernel/tests/deskcore_test.tmxl` 9: a drag through the viewer's
  entries copies into the clipboard and the hook, a paste types into
  the shell window without the hook.
- `kernel/net/tests/remote_test.tmxl` 3 and 4b: `PASTE` before and
  after the login, `CLIP` once per change, a change through
  `proc_clip_put`.
- `scripts/desktop-test.ps1`: a drag over the prompt comes back as the
  `CLIP` message `tamxos`, a `PASTE` message types a command.
- `scripts/guest-test.ps1`: `vm default linux 512` before the start,
  the guest's memory from the file, `vm default linux none` at the end.
