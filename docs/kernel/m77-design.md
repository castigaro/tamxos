# M77 – Raw keys (0.71.0)

Every key with its press and release for a program window that asks:
the decision is ADR 0108; this page is how it is built.

## The kernel

- **The code of a key.** `keymap_feed` (`kernel/keymap.tmxl`) keeps the
  byte it was fed in `keymap_raw` (`in desk`), with 0x100 when an E0
  prefix came before it and the break bit 0x80 as the keyboard sent it;
  prefixes and the bytes after E1 leave it 0. `keymap_last_raw` reads
  it. USB keyboards reach the same place, since `kernel/usb/hid.tmxl`
  turns their reports into scan codes of set 1.
- **The hand-off.** `console_scan` (`kernel/console.tmxl`) checks F12,
  Ctrl+Alt+Delete, the chords Alt+Tab, Alt+F4 and Ctrl+Alt+F9 and the
  overlay first, so those stay the kernel's; then, while the console is
  in (`CONSOLE_IN`), it calls `desktop_key_raw(raw & 0x17F, raw & 0x80
  == 0)` before it feeds the bytes on as before.
- **The window that asked.** `Window.raw_keys` (appended, cleared in
  `desktop_program_open`) is set by `desktop_program_keys_raw(i, on)`.
  `desktop_key_raw` (`kernel/desktop.tmxl`) sends `PROC_EV_KEYCODE` 12
  with the code in `a` and 1 for a press or 0 for a release in `b` to
  the window on top, only when it is a program window with `raw_keys`.
  `desk_program_byte` gives such a window no `PROC_EV_KEY` bytes, from
  a single byte or a held escape sequence alike, so its 32 events hold
  16 presses with their releases.
- **The service.** `PROC_SYS_KEYS_RAW` 59 (`SYS_KEYS_RAW` and
  `sys_keys_raw(on) -> bool` in `lib/sys.tmxl`, `EV_KEYCODE` 12) needs
  a window (`PROC_E_STATE` without) and calls the hook
  `proc_win_keys_raw`, which `desktop_init` points at
  `desk_prog_keys_raw` (`kernel/deskcore.tmxl`, inside `enter desk`).
  When the window loses the focus the program gets `EV_FOCUS` 0 as
  before and lets its held keys go itself.
- **The viewers.** `REMOTE_MSG_KEYCODE` 0x1C (`kernel/net/remote.tmxl`)
  carries the code as a big-endian u16 and a byte 1 or 0; a logged-in
  viewer's message of at least 4 bytes goes to `desk_remote_keycode`
  (`in thread`) and counts in `remote_keycodes`.

## The viewers

- **The page.** `clients/web/index.html` maps `event.code` to set 1
  (`SCANCODES`, E0 keys with 0x100) and sends `MSG_KEYCODE` from its
  `keydown` and `keyup` listeners besides the key bytes.
- **The native viewer.** `clients/native` sends
  `protocol::keycode(scan_code(lparam), down)` for `WM_KEYDOWN`,
  `WM_KEYUP`, `WM_SYSKEYDOWN` and `WM_SYSKEYUP`, the scan code from
  bits 16 to 23 of `lParam` and 0x100 from its extended bit 24. A
  native viewer from before 0.71.0 sends no codes.

## Using it

A program calls `sys_keys_raw(true)` after `sys_window` and reads
`EV_KEYCODE`; `programs/keys.tmxl` logs each code as `keys: <code>
down|up` and ends when Esc is released. The codes are positions on a
keyboard, not characters.

## Tests

- Host: `keymap_test` 21 (the code with and without E0 and released, prefixes give
  none), `desktop_test` 67 (codes only after the window asked, then no
  bytes, an escape sequence included), `remote_test` 3 and 4c (no codes
  before the login, a short message is none), the native viewer's
  `scan_codes_carry_the_extended_bit`.
- Live: `apps-test` section 7 starts `keys.tmxl` as a throwaway user,
  holds A, Ctrl and the up arrow through QMP's `input-send-event`,
  presses Esc and finds 30, 29, 328 and 1 with press and release in
  order and no key byte.
- A PowerShell pitfall met there: a function that returns a one-element
  array has it unrolled, so a QMP step list that starts with a one-step
  helper becomes a single string and bash sends nothing. `apps-test`'s
  `Pause` returns `,@(…)` for that; `files-test` and `edit-test` still
  have the old helper and never start a list with it.
