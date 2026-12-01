# M81 – Shortcuts like on other desktops (1.1.0)

The desktop's shortcuts become what other desktops have: a picture
instead of the first letter, made, changed and deleted with the right
button, every icon dragged to a cell of a grid and kept there, up to 32
shortcuts. The decision is ADR 0113; the user guide is
[desktop.md](../guide/desktop.md#windows) and
[shell.md](../guide/shell.md) for `shortcut`. The shortcuts of M65b
([m65b-design.md](m65b-design.md)) stay the base.

## Files

| File | Holds |
| --- | --- |
| `kernel/ppm.tmxl` | `ppm_parse`: a PPM, `P6` or `P3`, samples up to 255, comments in the header, of at most a given size into `0xRRGGBB` pixels |
| `kernel/shortcuts.tmxl` | the shortcuts file for the shell and the desktop alike: `sc_split`, `sc_rewrite`, `sc_icon_check`, `sc_store`, `sc_delete`, the layout file `sc_layout_edit`; `SC_MAX` 32, `SC_FILE` 32 KiB |
| `kernel/deskshort.tmxl` | the grid (`desk_layout_ensure`, pins), the drag of an icon, the menu of the right button, the form, the question before a delete, the desktop's keyboard focus |
| `kernel/desktop.tmxl` | the hooks: `desk_icon_x`/`y` from the grid, `desk_draw_icon_at`, the right button in `desk_buttons_update`, the form's keys, clicks and drawing, Delete in `desk_key_desktop`; the shortcuts' statics for 32 |
| `kernel/deskcore.tmxl` | the jobs on the first core: `desk_shortcuts_load` reads `~/.shortcuts`, `~/.desktop` and the pictures, `desk_sc_save`, `desk_sc_delete`, `desk_layout_save` |
| `kernel/shell.tmxl` | `shortcut icon <name> [<file>]` |

## Pictures

- A line of `~/.shortcuts` takes a third part after another tab, the
  picture's path from the root (`sc_split`). `shortcut icon` writes it
  into the line in its place (`sc_rewrite` with `keep`) after
  `sc_icon_check` read the file as a picture of up to 30 × 30 pixels
  and 16 KiB; without a file the part goes.
- `desk_shortcuts_set` keeps each shortcut's path
  (`desk_shortcut_pic_path`). `desk_shortcuts_load` then reads each
  picture with the user's rights (`desk_icon_buf` in `fs`), decodes it
  and hands the pixels to `desk_shortcut_icon_set`, which keeps them
  (`desk_shortcut_pic`, 30 × 30 each) and repaints the icon;
  `desk_draw_shortcut` draws them in the middle of the box, else the
  letter. A picture that cannot be read leaves the letter.
- The upload scripts copy a program's `*.ppm` with its `*.tmxl`;
  `.gitattributes` keeps them binary.

## The grid

- Every icon sits in a cell of the grid, `row << 16 | column`, the cells
  `DESK_ICON_STEP` apart across and `DESK_ICON_ROW` down from
  `DESK_ICON_X`, `DESK_ICON_Y`. A pin is the cell the user put an icon
  in, plus one, so that 0 is none: `desk_fixed_pin` for the fixed icons
  (the shell to the clock and the installer's or guests' place),
  `desk_short_pin` for the shortcuts.
- `desk_layout_ensure` places the icons when the screen, the set of
  icons or a pin changed: first every pinned icon whose cell fits the
  screen and is free, then the rest in the free cells row by row, as the
  icons stood before they could move. `desk_icon_x` and `desk_icon_y`
  read the cell, so hits, drawing, Tab and the arrows follow it.
- `~/.desktop` keeps the places, a line per icon: its column, its row,
  `f` and the fixed icon's word (`shell`, `files`, `edit`, `view`,
  `calc`, `clock`, `extra`) or `s` and the shortcut's name
  (`desk_layout_text`, `desk_layout_set`). A line that names nothing
  shown is skipped; a screen too small for a cell lays the icon out
  anew without changing the file.

## Dragging

- A press on an icon arms a drag (`desk_icon_drag_arm`,
  `DESKTOP_DRAG_ICON`); past five pixels of travel the icon follows the
  pointer as a ghost, kept on the screen (`desk_icon_drag_update`), and
  a double click no longer counts.
- The release drops it into the ghost's nearest cell
  (`desk_icon_drop`): every icon is pinned where it is, one already in
  that cell takes the dragged icon's old one, and `DESK_DO_LAYOUT`
  has the first core write `~/.desktop` (`desk_layout_save`).

## The menu, the form and the question

- The right button (`DESKTOP_BUTTON_RIGHT`) on the desktop, not on a
  window, the bar or a dialog, opens `DESK_DLG_MENU` at the pointer
  (`desk_place`): `new shortcut...` on free space, `open` on an icon and
  `edit...` and `delete` on a shortcut. A click beside the menu closes
  it.
- The form, `DESK_DLG_FORM`, is a dialog window that the desktop draws
  itself (`desk_form_draw`), since the dialog's fields hold 16 bytes and
  `Window`'s layout may only grow at its end: three fields of 36 cells
  showing the end of their text, a note, `OK` and `cancel`. Tab, Shift+
  Tab and the arrows move the focus, Enter goes on and saves on the
  picture or `OK`, Backspace takes the last character, Esc closes.
- `desk_form_save` checks the name (`sc_name_ok`, no space at either
  end) and the command, then queues `DESK_DO_SC_SAVE`; the form waits
  (`desk_form_busy`). The first core takes the fields
  (`desk_form_field`) and stores them with the user's rights through
  `sc_store`: a new name must be free, the picture is resolved from the
  home and checked, a new shortcut comes last and its cell goes into
  `~/.desktop`, a changed one keeps its line under the old name and
  takes its place along. `desk_form_done` closes the form, or shows why
  not: name taken, no such picture, no PPM of up to 30 × 30, 32
  already, not written.
- The question, `DESK_DLG_DELETE`, names the shortcut and has `cancel`
  chosen; `delete` queues `DESK_DO_SC_DELETE`, and the first core removes
  the line and the place (`sc_delete`).

## The keyboard

- A click on an icon gives the keyboard to the desktop
  (`desk_kbd_desktop`) while a window is open, and the window on top
  shows a dim title bar; a click on a window, a new window or a lone Esc
  gives it back. Enter opens the chosen icon.
- `desk_key_desktop` keeps the number of an escape sequence
  (`desk_kparam`), so `ESC [ 3 ~`, Delete, asks before the chosen
  shortcut goes (`desk_delete_key`).

## Tests

- `kernel/tests/shell_test.tmxl` 263: `shortcut icon` gives and takes a
  picture in the line's place and refuses a missing file, one too big
  and a missing shortcut; 32 shortcuts and no more; `sc_store` makes a
  shortcut with a picture and a cell, refuses a taken name and a missing
  or bad picture, renames one in its line and its place, and `sc_delete`
  takes both.
- `kernel/tests/desktop_test.tmxl` 63e: the path from the third part,
  the pixels instead of the letter, `ppm_parse` on good and bad files;
  67: the menu at the pointer on free space and on icons and its
  closing, the form's typing, notes, saving and the first core's answer,
  editing, Delete with its question, two drags with a swap and the
  places as text and back, and the keyboard's focus with a window open.
- `scripts/desktop-test.ps1`: through a viewer the right button, the
  form, a drag and Delete, checked in the owner's `~/.shortcuts` and
  `~/.desktop`.
