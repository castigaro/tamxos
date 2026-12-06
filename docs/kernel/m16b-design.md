# M16b design – local screen and input

M16b comes before M17. It adds a `reboot` command, a terminal window that
can be moved and resized, and the PS/2 keyboard and mouse with a local
login, so the desktop can be used on the machine's own screen (ADR 0025).
QEMU shows that screen over its VNC display. Three agents work in
parallel: A (PS/2, key maps, local console), B (window and desktop
session) and C (reboot, shell commands, container, scripts). The lead
wires `kernel/main.tmxl`, deploys to `tamxos-next`, runs the suite and
writes the documentation. This page is their contract.

Common rules: the language gets no new feature, and the seed and the port
stay as they are. Tests are host tests (`proc kmain(u: u64) -> u64 in
boot`, 0 means passed, `cd seed && cargo run --release -- run
../kernel/tests/<name>_test.tmxl`). Every test under a `tests/` directory
also runs on TamXOs itself through `test`, and there it runs inside the
live kernel. **A test therefore never touches a port or the PS/2
controller**; it calls the decoders and state machines directly.

## PS/2, key maps and the local console (agent A)

### `kernel/arch/x86/ps2.tmxl` – the i8042 controller

- `ps2_init() -> bool in boot` (since M85c `arch_input_init`) sets up the controller with bounded waits
  (no loop may hang the boot when the controller or a device is missing):
  1. Disable both ports.
  2. Flush the output buffer.
  3. Set the configuration byte (keep the scan code translation, so the
     keyboard delivers set 1), run the controller self-test and enable
     the second port.
  4. Reset the keyboard and the mouse; the mouse gets its defaults and
     streaming, and is tried without the wheel.
  5. Enable the interrupts of both ports.
  - The serial console reports `ps2: keyboard ok, mouse ok`, `ps2:
    keyboard ok, no mouse` or `ps2: no controller`.
- Handlers at vector 33 (IRQ 1) and 44 (IRQ 12) read port 0x60 into one
  ring of 256 bytes per device and send the end of interrupt. IRQ 12
  needs the cascade line (`pic_enable` takes care of it). Remove
  `irq_default_33` and `irq_default_44` from `kernel/arch/x86/irq_defaults.tmxl`.
- `ps2_key_byte(out: @u8) -> bool` (since M85c `arch_kbd_byte`) and `ps2_mouse_byte(out: @u8) -> bool` (since M85c `arch_mouse_byte`)
  take bytes from the rings in thread context. Counters for dropped bytes
  are fine.

### `kernel/keymap.tmxl` – scan codes to bytes

- A decoder for scan code set 1 that is fed byte by byte: `E0`
  prefixes, make and break codes, and the state of Shift, Ctrl, Alt,
  AltGr (right Alt, `E0 38`) and Caps Lock (no LEDs). It yields terminal
  bytes:
  - printable ASCII;
  - Enter 13, Backspace 127, Tab 9, Esc 27;
  - Ctrl+letter 1 to 26;
  - the arrows as `ESC [ A/B/C/D`, Home and End as `ESC [ H/F`, Delete
    as `ESC [ 3 ~`.
  - Keys without an ASCII result yield nothing: function keys, umlauts,
    `ß`, `§`, `°`, `€`, `µ` and the like (the font has ASCII 32 to 126
    only). Dead keys do not exist: `^` and the accent key give their
    character at once.
- Two layouts: `us` and `de` (German QWERTZ, including AltGr for `@ { [
  ] } \ ~ |`). `de` may differ from `us` only in the table.
- `keymap_load() in boot` reads `/etc/keymap` (one line, `us` or `de`).
  Without the file the layout is `us`.
- `keymap_current() -> str` returns `us` or `de`.
- `keymap_set(name: @u8, len: u64) -> bool` switches the layout and
  writes `/etc/keymap` (owner 0, bits `64`). It returns false for an
  unknown name or a failed write. The caller checks the admin right.
- `keymap_feed(code: u8, out: @u8, cap: u64) -> u64` feeds one byte and
  writes the resulting bytes (at most 4).
- A mouse packet decoder: `mouse_feed(b: u8, out: @MouseEvent) -> bool`,
  three-byte packets. It synchronises on bit 3 of the first byte and
  drops packets with overflow bits. It gives `dx` and `dy` as `i64` in
  screen direction (down is positive) and the buttons (bit 0 left, bit 1
  right, bit 2 middle, as the desktop protocol uses them).
- Test `kernel/tests/keymap_test.tmxl`: both layouts, Shift, Caps Lock,
  AltGr, Ctrl, the `E0` keys and break codes, plus the mouse decoder
  (signs, sync recovery, overflow).

### `kernel/console.tmxl` – the local console

- States: `off` (no controller), `locked`, `in` (logged in as a user).
- `console_init() in boot` after `ps2_init` and `desktop_init`.
- `console_poll() in thread` takes the rings, decodes them and acts:
  - **locked**: the keys drive a login line in the status bar field of
    the desktop (`desktop_status_field`, agent B). `login: ` with echo
    for the name, `password: ` without echo, Enter confirms, Backspace
    edits, Esc cancels. The password is checked with
    `users_check_password`. An unknown name costs the same PBKDF2 time
    as a wrong password and fails with the same message, `login
    incorrect`, which stays two seconds before the line resets; the
    loop does not block meanwhile. On success the console joins the
    desktop session with `desktop_join(uid)` (agent B). `BUSY` answers
    `desktop in use`, `OK` puts the console into `in` and clears the
    field. Mouse packets are decoded but ignored while locked: the
    pointer does not move.
  - **in**: keys go to `desktop_key`, mouse packets to
    `desktop_mouse_move` (agent B).
  - The serial console reports `console: local login <name>`,
    `console: local login failed` and `console: local logout`.
- `console_session_ended() in thread`: the desktop calls it through a
  hook when the session ends. The console goes back to `locked` without
  calling `desktop_leave`.
- While locked with an idle field, the field shows `press Enter to log
  in`.
- Test `kernel/tests/console_test.tmxl`: the login line state machine
  with a stubbed password check and stubbed join, fed through the
  procedure that `console_poll` uses for each decoded byte.

## Window and desktop session (agent B: `kernel/desktop.tmxl`, `kernel/net/remote.tmxl`, `clients/`)

### Moving and resizing

- Window geometry:
  - Outer rectangle `x`, `y`, `w = cols * 8 + 4`, `h = rows * 10 +
    22`. Inside it, from the top: a 1 px border, the title bar (12 px),
    a 1 px pad, the grid, a 1 px pad, a bottom bar (6 px, title colour,
    with a visible handle in the accent colour at its right end) and a
    1 px border.
  - Grid origin `x + 2`, `y + 14`.
  - The default stays 80×24 at `16,32`.
- Pressing the left button:
  - on the title bar (`y + 1 .. y + 12`, `x + 1 .. x + w - 2`) starts a
    move;
  - on the bottom bar (`y + h - 7 .. y + h - 2`, same x range) starts a
    resize.
  - Releasing the button ends either.
- Move: the new corner is the start corner plus the pointer travel,
  clamped so that the window stays fully on the screen and below the
  status bar.
- Resize: the top-left corner stays, `cols` changes by the horizontal
  travel divided by 8 and `rows` by the vertical travel divided by 10,
  both truncated toward zero. The size stays between 20×5 and what fits
  the screen.
- Grid buffers sized for 256×128 cells. When the grid changes, the text
  stays anchored at the top left and lines are cut, not reflowed. If
  rows shrink, the top rows are dropped so the cursor row stays the
  last visible row at most. The cursor is clamped.
- Redraw: the area the window leaves becomes the background, then the
  window is drawn. A drag redraws at most 25 times per second, and the
  final geometry is always drawn.
- At the end of a move or resize the serial console reports `desktop:
  window at X,Y size CxR`.
- The geometry stays until the next boot, across logins.
- Pointer:
  - `desktop_mouse(x, y, buttons)` stays the absolute entry (browser,
    native viewer).
  - New `desktop_mouse_move(dx: i64, dy: i64, buttons: u8) in thread`
    adds the travel without acceleration, clamped to the screen.
  - Both feed the same press and release logic.
- Test: extend `kernel/tests/desktop_test.tmxl` for moving, the clamps,
  resizing with text kept, the restored background and both entries.

### Session, shared by remote viewers and the local console

- The desktop owns the session instead of `remote.tmxl`:
  - `desktop_join(uid: u32) -> u64` returns `DESKTOP_JOIN_OK` or
    `DESKTOP_JOIN_BUSY`. The first join owns the session and starts it
    (today's `desktop_login`); later ones must be the owner or an
    admin.
  - `desktop_leave() in thread` is called once per successful join. The
    last leave ends the session (today's `desktop_logout`).
  - `desktop_session_user() -> u32`.
  - `desktop_end_session() in thread` ends it at once for everybody: it
    resets the count, logs the shell out, clears the terminal and calls
    the hooks `desktop_ended_remote` and `desktop_ended_console`
    (static procedure pointers set by `remote_init` and `console_init`).
- The hooks:
  - `remote_session_ended() in thread` closes every logged-in viewer
    without calling `desktop_leave`.
  - `console_session_ended` is agent A's.
- `remote.tmxl` uses `desktop_join` and `desktop_leave` instead of
  `remote_owner`. The LOGIN_FAIL reasons stay.
- `logout` (agent C sets a flag on the shell): when the desktop shell
  exits and `shell_logout_requested(&desktop_shell)` is true, the
  desktop calls `desktop_end_session()`. A plain `exit` still restarts
  the shell as today.
- Status bar field: `desktop_status_field(text: @u8, len: u64) in any`
  draws up to 40 characters starting at the column after the version
  text and clears the rest of the field. `desktop_status_field_cols()`
  returns its width. The uptime and the IP stay where they are; at
  smaller widths the field shrinks.
- When the server closes a viewer after `logout`, the browser client
  shows its login form again, and so does the native viewer. Check what
  they do today and change only what is needed.
  - Outcome: before it closes them, the server sends every logged-in
    viewer LOGIN_FAIL with the new reason 3 (`REMOTE_LOGIN_ENDED`).
  - The browser then forgets the hash and shows its form with `logout
    ended the session`.
  - The native viewer shows `(logged out)` and stops.
- Test: the join and leave rules, `desktop_end_session` calling both
  hooks, and `logout` against `exit`, in `desktop_test.tmxl` with the
  hooks stubbed.

## Reboot, shell commands, container and scripts (agent C)

- `kernel/power.tmxl` (the reset since M85c in `kernel/arch/x86/reset.tmxl`):
  - `power_request_reboot(ticks: u64) in any` arms a reboot that many
    timer ticks later.
  - `power_poll() in thread` (main loop) does nothing until then, then
    runs `fs_sync()`, reports `kernel: rebooting` and calls
    `power_reset()`.
  - `power_reset() in any` (since M85c `arch_reset`) disables interrupts and tries, in this
    order:
    1. the reset control register (port 0xCF9: 0x02, then 0x06);
    2. the 8042 pulse (wait for an empty input buffer, write 0xFE to
       port 0x64);
    3. a triple fault (an empty IDT and `int3`).
  - The test stubs the reset through a hook, so it checks the timing
    without a reset.
  - QEMU runs with `-no-reboot`: a reset ends QEMU, the container exits,
    and Docker starts it again (`restart: unless-stopped`).
- Shell (`kernel/shell.tmxl`):
  - `reboot` (admins): prints `rebooting`, reports `kernel: reboot
    requested by <name>` and calls `power_request_reboot(50)`. The half
    second lets the answer reach SSH and the desktop.
  - `keymap` prints the layout; `keymap <us|de>` (admins) calls
    `keymap_set`.
  - `logout`: like `exit`, plus `Shell.logout : bool`, which
    `shell_logout_requested(s) -> bool` reads and `shell_reset` clears.
    Over SSH it ends the session just like `exit`.
  - Help lines for all three.
  - Extend `kernel/tests/shell_test.tmxl`: the admin checks, the
    `logout` flag, `keymap` output and refusal.
- Container:
  - `docker/run-qemu.sh` always starts QEMU's VNC display at `:10`
    (port 5910 in the container), replacing the unused
    `TAMXOS_DEBUG_VNC` switch, and a QMP socket on
    `tcp:127.0.0.1:4444,server=on,wait=off` inside the container for
    the tests.
  - `docker/compose.yml` publishes the display only on the server's
    loopback: `127.0.0.1:${TAMXOS_SCREEN_PORT:-5910}:5910`;
    `docker/instance-next.env` sets `TAMXOS_SCREEN_PORT=5911`.
  - Remove `TAMXOS_DEBUG_VNC` from the compose file.
  - Viewing the screen: `ssh -L 5911:127.0.0.1:5911 <server>`, then a
    VNC viewer on `localhost:5911`.
- Scripts (every one takes `-Instance next`, like the others; run
  nothing against the server, the lead does that):
  - `scripts/reboot-test.ps1`:
    1. As `tam`, `ssh … reboot` answers `rebooting`.
    2. The container's restart count rises, and `docker logs --since`
       shows `booted` again within 90 s.
    3. SSH answers again, with an uptime under 60 s.
  - `scripts/console-test.ps1` drives the PS/2 devices through QMP
    (`docker exec -i <container> bash -s`, bash's `/dev/tcp` to
    127.0.0.1:4444, `qmp_capabilities`, `send-key` with qcodes,
    `input-send-event` with `rel` and `btn` events):
    1. Check `ps2: keyboard ok, mouse ok` in the boot log.
    2. Remember the layout and set `us` as `tam`.
    3. Create a throwaway user with a locally computed PBKDF2 hash and a
       password from `a-z0-9`, as `scripts/users-test.ps1` does.
    4. A wrong password gives `console: local login failed`.
    5. The right one gives `console: local login <name>`.
    6. Type `mkdir consoletest` and check it over SSH in the user's
       home.
    7. Move the pointer to 0,0 with large negative moves, then onto the
       title bar, drag by +40,+30 and expect `desktop: window at
       56,62 size 80x24`.
    8. Drag the bottom bar by -80,-50 and expect `size 70x19`.
    9. Restore 16,32 and 80×24.
    10. Type `logout` and expect `console: local logout`.
    11. Remove the user and restore the layout.
  - `scripts/desktop-test.ps1` gets the same move and resize through
    the browser protocol's MOUSE messages after the login, with the log
    line as proof and the geometry restored at the end.

## Lead

- Wires `kernel/main.tmxl`:
  - `keymap_load()` after `users_init()`;
  - `ps2_init()` and `console_init()` after `desktop_init()`;
  - `console_poll()` and `power_poll()` in the loop.
- Deploys to `tamxos-next` and runs the whole suite there. Then writes
  ADR 0025, the roadmap entry (PS/2 leaves M18), the guide pages (the
  window, the local login, `reboot`, `keymap`, `logout`, the screen over
  an SSH tunnel), `CONTRIBUTING.md` and the German pages. Updates `tamxos`
  only after the merge.
