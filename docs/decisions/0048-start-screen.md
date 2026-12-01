# ADR 0048 – The start screen and the login dialog

Status: accepted (M33)

## Context

Until now the local login lived in a 40-character field of the status
bar: `press Enter to log in`, `login: `, `password: `, and at the first
start the keyboard layout and tam's new password, all in one line. The
desktop of M32 has windows and dialogs, the roadmap asks for a start
screen with a logo, and the logo was chosen in roadmap 2: the name in
the kernel's own font with the X in orange.

The console's login is a state machine (`console_line`) with the name
and password buffers, the first-start steps and the two-second
messages; it already drives the bar through a hook, and its host test
checks the line it composes. Remote viewers log in through their own
form and never see the console's line, yet they see the local screen's
picture, since all three places show the same framebuffer.

## Decision

- The logo is a string: `DESK_LOGO` = `TamXOs` drawn with the kernel's
  font at four times its size, the fourth glyph in orange. No bitmap;
  a new name changes the string. `docs/assets/logo.svg` is the same
  pixels for the README and the browser's login page.
- The start screen shows while no session exists (`desktop_user` is
  `USERS_NONE`): the background, the logo a third of the way down, the
  version below it, the machine's address at the bottom. It is drawn
  by `desk_paint_rect` like the icon, so every repaint knows it.
- The console keeps its state machine and gains a second display hook:
  `console_login_show(step, name, name_len, secret_len, layout,
  message)` beside the old `console_field`. `desktop_login` turns the
  step into a dialog with fields (`DLG_ROW_FIELD`: a label, a value, a
  cursor in the active one, asterisks for a secret) and draws it in the
  middle of the start screen. The status bar field draws nothing while
  the start screen shows, so the dialog says it alone.
- While a session runs (a remote viewer owns the desktop), the local
  login stays in the status bar field as before: a dialog over the
  running desktop would be drawn over by the windows and would block
  the viewers' clicks.
- The dialog's keyboard row names this keyboard's layout; Tab in the
  name or password field, or a click on the row, switches between `us`
  and `de` for this login without storing it; `keymap` keeps the
  stored default. The desktop reaches the console for that through the
  hook `desktop_layout_toggle`.
- The first start uses the same dialog with the title `first start`:
  the layout field, then the password typed twice.
- The browser's login form shows the logo above its fields in the
  desktop's colours; the native viewer has no form and stays as it is.

## Consequences

- `console_show` is called for every password byte now, so the dialog
  can show the asterisks; the bar redraws nothing for that, since its
  text does not change.
- The dialog must fit the smallest screen the tests use (320 pixels):
  fields show 16 characters, the texts are short.
- `scripts/console-test.ps1` and `scripts/stick-test.ps1` type the
  same keys as before; the state machine did not change.
