# M65b – The phone's keyboard and the user's shortcuts

ADR 0095 decides the shape; this page holds the details of the second
half of M65, version 0.55.0. The first half, 0.54.0, is on
`docs/kernel/m65-design.md`.

## The pieces

| File | What |
| --- | --- |
| `clients/web/index.html` | the hidden field `#keys`, `focusKeys`, `beforeinput`, `compositionend` and `input` on it, `sendText`, `sendChar`, `sendNamed`, the key bar `#keybar` with `KEYBAR` and the sticky Ctrl, the `keys` button, the touch handlers, `fit` with the bar's height |
| `kernel/desktop.tmxl` | `DESK_SHORTCUTS_MAX` 32, `desk_shortcut_*` statics, `desk_shortcuts_set`, `desk_shortcut_cmd_at`, `desk_icon_count`, `desk_icons_rect`, `desk_draw_shortcut`, `desk_draw_label`, `DESK_DO_SHORTCUTS`, `DESK_DO_SHORTCUT`; `desk_session_start` asks for the file |
| `kernel/deskcore.tmxl` | `desk_shortcuts_load`, `desk_shortcut_run`, `desk_shortcuts_changed`, `desk_shell_cmd` typed after `shell_start` |
| `kernel/shell.tmxl` | `shortcut [add <name> <command> \| rm <name>]` (`shell_cmd_shortcut`, `shell_quoted_text`; the file's code `sc_*` in `kernel/shortcuts.tmxl` since 1.1.0), the hook `shell_shortcuts_changed` |
| `kernel/main.tmxl`, `kernel/shell.tmxl`, `kernel/desktop.tmxl` | version 0.55.0 |

## The phone

A phone opens its keyboard only for an element that takes text, so the
page keeps a `textarea` in the picture's top left corner, one pixel
large, invisible and one sentinel space long. `focusKeys` resets it and
gives it the focus without scrolling (`preventScroll`): on a mouse
press on the picture, after the login and after the `copy` and `keys`
buttons where the pointer is fine, and through the `⌨` button of the
key bar where it is coarse (0.56.1), since a phone's keyboard should
come only when wanted. The viewport asks for
`interactive-widget=resizes-visual`, so the keyboard shrinks only the
visual viewport and the page keeps its layout; the first version
re-fitted the picture on every resize and put the field off the left
edge, which scrolled the page away when the keyboard came. The key
listener moved from the canvas to the document and acts for the canvas
and the field alike (`event.target`), so a desktop browser works as it
did; a key the phone reports as `Unidentified` or with key code 229 is
left alone, since the field reports it afterwards.

The field's `beforeinput` events carry what the phone's keyboard did:
`insertText` with the text, `insertLineBreak` or `insertParagraph` for
Enter, `deleteContentBackward` for Backspace, `deleteContentForward`
for Delete; each is stopped (`preventDefault`) and sent as the key
bytes the key events give, and the field goes back to its sentinel, so
the next Backspace has a character to delete and is reported. Text
composed with a swipe keyboard comes as `insertCompositionText`, which
is left to the field, and arrives whole at `compositionend`. Browsers
without `beforeinput` are served by `input`: the field's content beyond
the sentinel is sent, an empty field means Backspace. `sendText` sends
each character as the key handler would (`sendChar`: ASCII as one byte,
Latin-1 as two UTF-8 bytes, anything else as its UTF-8), a line end as
Enter; `insertFromPaste` is not sent here, since the `paste` event of
M65 carries it as one message.

The key bar `#keybar` holds Esc, Tab, Ctrl, the arrows, Home, End,
PgUp, PgDn, Del, S-Ins (Shift+Insert, the kernel's clipboard) and F1 to
F10, each sending through `sendNamed`, the same table the key handler
uses; Ctrl is sticky: the next letter typed goes as its control code
(`stickyCtrl`, `takeSticky`, the button shown orange meanwhile). The
buttons act on `pointerdown` with the default prevented, so the focus
stays in the field and the phone's keyboard stays open. The bar shows
by itself when `(pointer: coarse)` matches and toggles with the `keys`
button in the status bar; `fit` leaves room for it.

Where the pointer is coarse the picture starts as the whole desktop at
the screen's width, small, so nothing has to be panned and the user
zooms in by pinching; the bar's `zoom` (`zoomFill`) switches to a
readable size instead: `fit` then takes the larger of the width's and
the height's scale and at least 1, so a glyph is 8 CSS pixels or more
and the page pans. The viewport's `minimum-scale=1` keeps the browser
from shrinking the whole page to the picture's width in that mode,
which would have made the bars unreadable (the user's phone showed
it). The page scrolls (`overflow: auto`),
nothing is centred, the picture starts at the left (`align-items:
flex-start`, since a centred overflow runs off the left edge where
nothing scrolls), and the key bar sits above the picture with smaller
buttons (`order: -1`), so it stays in reach while the keyboard shows
the top of the page. Touches are the browser's by default (`touch-action: pan-x
pan-y pinch-zoom`): a finger pans the zoomed page, two fingers zoom,
and a tap reaches the desktop through the mouse events the browser
synthesises for it (a touch sets `lastTouch`, so that press does not
open the keyboard); a double tap opens an icon. The `drag` button of
the key bar (`setDragMode`, the canvas class `drag` with `touch-action:
none`) makes touches the left button instead: `touchstart` sends the
position with the button down, `touchmove` follows, `touchend` and
`touchcancel` release, for moving a window or selecting text. The
first version took every touch as the button and let nothing through
to the browser, so the picture could be neither panned nor zoomed.

## The shortcuts

`~/.shortcuts` holds one shortcut per line, `<name>`, a tab and
`<command>`, for one with a picture another tab and its path (M81,
[m81-design.md](m81-design.md)); a line without a tab, as 1.0.0 and older wrote them, has
the first word as its name and the rest as its command. Up to
`DESK_SHORTCUTS_MAX` 32 of them, a name of up to 32 characters (64 bytes
of UTF-8 in `DESK_SHORTCUT_NAME`), a command of up to 256 bytes.

The file's code is `kernel/shortcuts.tmxl` since 1.1.0, shared by the
shell and the desktop's first core (M81). The shell's `shortcut`
(`shell_cmd_shortcut`, `in thread`) reads the
file with the user's rights into `sc_buf` and either prints its
lines as `<name>: <command>` (or `no shortcuts`), or rewrites it:
`sc_rewrite` copies every line but the one of the name
into `sc_out`, appends `<name>`, a tab and `<command>` for
`add`, and refuses the 33rd (`shortcut: at most 32 shortcuts`) or an
`rm` of a name that is not there (`shortcut: <name>: no such
shortcut`); `sc_sep` finds a line's name, the tab or else
the first space. A name with spaces comes in double quotes, which keep
it one word (`shell_unquote`); the spaces at its ends are dropped, and
`sc_name_ok` takes 1 to 32 characters, each printable ASCII
or a Latin-1 character the font draws (`utf8_cell`). The command keeps the double quotes the line had (`shell_quoted_text`, the
same as `vm stream` does). After a change the hook
`shell_shortcuts_changed(uid)` runs, which `desktop_init` points at
`desk_shortcuts_changed`.

The desktop keeps the session user's shortcuts in `in desk` statics
(`desk_shortcut_n`, the names and command lines). `desk_session_start`
sets the count to 0 and queues `DESK_DO_SHORTCUTS` with the user; the
first core (`desk_shortcuts_load`) finds the home with `users_info`,
reads `~/.shortcuts` with the user's rights (up to 32 KiB) and hands the
text to `desk_shortcuts_set` inside the domain, which parses the lines
(blank lines and lines without a command are skipped), drops a
selection or focus beyond the icons that remain, and repaints the icon
strip (`desk_icons_rect`). `desk_shortcuts_changed` does the same when
the file's user is the session's. Text for another user is ignored, so
a late load after a logout changes nothing.

`desk_icon_count` is the six fixed icons plus the shortcuts, as many as
fit the screen's width (never fewer than six); `desk_draw_icons`,
`desk_icon_press`, Tab and the arrows use it, so the shortcuts are
chosen, opened and keyboard-reached like the others. A shortcut's icon
(`desk_draw_shortcut`) is the box with the first letter of its name in
orange and the name below as Latin-1 cells. `desk_draw_label` centres
it in up to two lines of `DESK_LABEL_CHARS` 8: a longer name breaks at
its last space within the first nine cells, or after eight when it has
none, and a second line that is still too long shows six characters
and `..`. The icon's area (`desk_icon_rect_at`) is as wide as a label
line, `DESK_ICON_W` 64, and `DESK_ICON_H` 54 high for both lines.
`desk_icon_open` queues `DESK_DO_SHORTCUT` with the index and the user
for icons from the sixth on; the first core (`desk_shortcut_run`) takes
the command line (`desk_shortcut_cmd_at`), opens a shell window for the
user through `desktop_open_shell_for`, which queues the shell's open,
and leaves the command in `desk_shell_cmd[i]`; `desk_shell_open` types
it after `shell_start` through `shell_feed`, byte by byte and Enter,
so the window shows the command and its output and stays for `exit`.

## Tests

- `kernel/tests/shell_test.tmxl` 263: `shortcut` list, add, replace,
  rm, the quotes kept, names with spaces and Latin-1 up to 32
  characters, a line of the old form, the refusals, the 33rd, the
  hook.
- `kernel/tests/desktop_test.tmxl` 63: the session start asks for the
  file, `desk_shortcuts_set` for the wrong user is ignored, two
  shortcuts drawn after the six icons on a 1024 px screen with the
  letter in orange, Tab and the arrows reach them, a double click
  queues the run, the session's end forgets them; 63d draws labels in
  two lines, broken at a space or after eight characters, with `..`
  and with UTF-8 as Latin-1.
- `kernel/tests/deskcore_test.tmxl` 10: `desk_shortcut_run` opens a
  shell window whose shell typed and ran the command.
- `scripts/desktop-test.ps1`: `shortcut add Hi echo hi`, a double
  click on the seventh icon changes tiles, `exit`, `shortcut rm Hi`.
- The phone itself is tried by the user; the page's script still
  parses, and `tls-test` fetches it over HTTPS as before.

## Notes from later rounds

- 0.56.1, idle viewers: a viewer slot not logged in within
  `REMOTE_LOGIN_TICKS` (60 s) is closed in `remote_serve`
  (`RemoteViewer.deadline`, counted in `remote_refused`), since a
  browser killed before its login held its slot for ever (`tls-test`'s
  headless Edge left two, and `desktop-test`'s four viewers then failed
  to connect). A logged-in WebSocket viewer gets a PING every
  `REMOTE_PING_TICKS` (30 s, `RemoteViewer.ping_at`), so TCP's retries
  abort a dead one. `remote_test.tmxl` 14 checks both.
- 0.56.1, the page: at the login form it no longer reconnects by itself
  after a close; only a page that was logged in retries every 2 s, and
  the next `log in` connects. A browser window left at the login form of
  `tamxos-next` while `desktop-test` runs still takes a slot until its
  deadline and fails the test's step with four viewers.
