# M33 – Start screen, logo and login

Design of the start screen of roadmap 2 (ADR 0048): the logo, the
screen that stands while nobody is logged in, and the login and
first-start dialogs on it.

## The logo

`DESK_LOGO` is the string `TamXOs`; `desk_draw_big_glyph` draws each
glyph of the kernel's 8×8 font at `DESK_LOGO_SCALE` = 4, every font
pixel a 4×4 block, through the clipped `draw_fill`. The glyph at
`DESK_LOGO_ACCENT_AT` = 3, the X, takes the accent colour, the others
the terminal's white. The logo is 192×32 pixels, centred horizontally at
`desk_logo_x()`, its top at `desk_logo_y()` a third of the way down the
area below the bar.

`docs/assets/logo.svg` holds the same pixels as SVG paths (white and
orange), made from the font's glyph bytes; the README shows it, and
`clients/web/index.html` carries it inline above the login form.

## The start screen

`desk_draw_start(clip)` draws, into a clip, the logo, the version text
(the part of `DESKTOP_VERSION` after the name) centred 12 pixels below
it, the address centred 24 pixels above the bottom, and the login
dialog when `desk_login_step` is not `DESK_LOGIN_OFF`. `desk_paint_rect`
calls it after the background while `desktop_user` is `USERS_NONE`, so
the start screen takes part in every repaint like the icon does with a
session; `desktop_init` paints the whole area once, and
`desk_session_start` and `desk_session_stop` repaint it when the start
screen gives way to the desktop or comes back.

## The login dialog

The console keeps its state machine (`console_line`: idle, name,
password, message, new, retype, layout) and its buffers. `console_show`
composes the status bar line as before and hands it to `console_field`,
then calls `console_login_show(console_line, name, name_len,
password_len, layout, message)`, with the hint or the two-second message
as `message`; when the console is not locked it calls
`console_login_off` instead.

`desktop_login` fills `desk_login`, a `Dialog`, from the step:

- idle, name, password and message: the fields `user` and `password`
  (the secret shown as asterisks, at most 16), the active one by the
  step, the row `keyboard us  (Tab switches)`, and the hint or message
  as a text row.
- layout (the first start): the title `first start`, a text, the field
  `keyboard` with what was typed, and a text that Enter keeps the
  current layout.
- new and retype: the title `first start`, the field `password` and,
  for the retype, a second field `retype`, with asterisks.

The dialog sits centred below the logo; `desktop_login` repaints the
union of its old and new rectangle, and only while no session runs.
`desktop_status_field` draws an empty field while no session runs, so
the bar does not repeat the dialog; with a session, the field works as
before and `desktop_login` draws nothing, since a dialog over the
running desktop would be painted over by the windows and would block
the viewers' clicks.

`dialog.tmxl` gained the row kind `DLG_ROW_FIELD` (`dialog_add_field`
with the label, the value, whether it is hidden and whether it is the
active one): drawn as the label, a box with the value and an orange
cursor block after it in the active field; `dialog_hit` skips field
rows.

## The keyboard layout

The `keyboard` row names `keymap_current()`. Tab in the name or the
password field calls `console_toggle_layout`, which switches
`keymap_layout` between `us` and `de` without storing it and shows the
dialog again; a click on the row reaches the same procedure through the
desktop's hook `desktop_layout_toggle`, which `console_init` sets. The
stored default of `keymap` is untouched; the first start's layout field
stores its choice as before.

## Tests

- `kernel/tests/desktop_test.tmxl`: the logo's pixels after init, the
  dialog for every step with its fields, cursor and asterisks, the
  layout hook from a click, the start screen going with a join and
  coming back with the leave, and nothing drawn by `desktop_login`
  while a session runs.
- `kernel/tests/console_test.tmxl`: the login hook sees every step with
  the name, the secret's length and the hint, and Tab switches the
  layout without storing it.
- `scripts/console-test.ps1` and `scripts/stick-test.ps1` log in and
  set the first password through the dialog with the keys they typed
  before.

## Open points

- The browser and the native viewer log in through their own forms; a
  local login dialog over a running remote session is not shown.
- The start screen is 1024×768 like the desktop; a larger screen keeps
  the logo at 192×32.

## Notes from later rounds

- A new name changes the string `DESK_LOGO` and the pixels of
  `docs/assets/logo.svg` (and the inline copy in `clients/web/index.html`)
  together.
- Since M46 Tab moves between the name and the password and no longer
  switches the layout; a click on the keyboard row still calls
  `console_toggle_layout`.
