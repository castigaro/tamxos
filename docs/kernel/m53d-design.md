# M53d – The desktop and its input

ADR 0072 decides the shape; this page holds the details. Version 0.33.0.
M53d is the last of four rounds of "the kernel on all cores": after the
compiler (M53), the file system (M53b) and the network (M53c) the
screen, the desktop, the console and the input become the domain
`desk`. The first core keeps the shells, the processes, the power and
the parts that have no domain yet.

## The domain

```
domain desk after mem, usb, fs      the screen, the windows, the console, the input
```

| File | In `desk` |
| --- | --- |
| `kernel/fb.tmxl` | every static; `fb_init`, `fb_info_in` |
| `kernel/draw.tmxl` | the drawing target of `draw_to` |
| `kernel/desktop.tmxl` | the windows, the pointer, the bar, the start screen, the login dialog, the queue of `DeskDo` requests |
| `kernel/console.tmxl` | the login state machine, the chords, the mice |
| `kernel/keymap.tmxl` | the layout, the modifiers, the mouse decoder |
| `kernel/bootlog.tmxl` | the text on the screen; the log itself stays the first core's |
| `kernel/deskpump.tmxl` | `desk_core_poll`, the hook a core runs |

Outside the domain: `kernel/deskcore.tmxl` (the first core's side),
`kernel/pterm.tmxl` (shell panes of programs, which draw inside `desk`),
`kernel/net/remote.tmxl` (the viewers), `kernel/unlock.tmxl` (the
passphrase prompt, which draws inside `desk`), `kernel/arch/x86/ps2.tmxl` (the
rings, now shared). `kernel/term.tmxl` and `kernel/dialog.tmxl` keep no
statics: what they draw reaches `desk`, so they are called inside it.

## Requests to the first core

```
record DeskDo: kind, win, gen, a, b, c
```

| Kind | Asked by | The first core |
| --- | --- | --- |
| `DESK_DO_SHELL_OPEN` (win, gen, uid) | a new shell window | `shell_new`, the user, the directory a program asked for, `shell_start` |
| `DESK_DO_SHELL_KEY` (win, gen, byte) | a key for a shell window | `shell_feed`; on exit `desk_close_if(win, gen)`, on logout `desktop_end_session` |
| `DESK_DO_SHELL_CLOSE` (win, gen) | a closed window, the end of the session | `shell_reset`, `shell_logout` |
| `DESK_DO_PASTE` (win, gen) | Shift+Insert | the clipboard as typed bytes |
| `DESK_DO_EVENT` (pid, kind, a, b, c) | focus, keys, pointer, wheel, resize, close | `proc_event` |
| `DESK_DO_KILL` (pid) | the close grace, the end of the session | `proc_kill` |
| `DESK_DO_START` (icon, uid) | an icon | `proc_start` in the user's home |
| `DESK_DO_POWER` (what, uid) | the power menu | the log line, `power_request_reboot`/`off` |
| `DESK_DO_ENDED` | the end of the session | the viewers' `remote_session_ended` |
| `DESK_DO_ACCESS` (mask) | the first start | `access_set` |
| `DESK_DO_OVERLAY` (on) | F12 | `desktop_hide`, `bootlog_screen`, or back; `console_overlay_failed` without a screen |

- The queue holds 256 requests; a full one drops the newest and counts
  it (`desk_do_lost`).
- `desktop_poll` takes them one at a time, each in its own `enter
  desk`, since carrying one out may enter the domain again (a shell's
  output, a closed window).
- A window's `gen` counts its openings; the first core keeps the
  generation its shell runs for (`desk_shell_gens`), and a request for
  another generation is dropped.

## Who works inside the domain

```
first core, main loop: desktop_pump
  once a second: sock_ip, host_name_changes, clock_local
  enter desk: console_poll, desktop_tick(now, ip, host, local)
  desktop_poll: the requests, shells showing top
a viewer's message: desk_remote_key/mouse/wheel/join/leave, then desktop_poll
a program's sys_flush
  on the first core: proc_win_flush -> desk_prog_flush (enter desk)
  on a core: proc_core_flush_service: core_flush (cr3), enter desk, proc_core_flush
a key or the mouse (handlers on the first core): ps2_kick <- 1, desk_wake_idle wakes a sleeping core
a core, in core_loop and after each slice: core_desk_pump
  ps2_kick set and nobody else reading (desk_pumping): enter desk, desk_core_poll
  requests waiting: IPI 51 to the first core
```

- `cores` counts on `cpu0` the flushes the first core drew (`desk N`),
  on every other core the flushes and the reads of the input it did.
- USB keyboards and pointers are still polled on the first core
  (`input_poll`); their events wait in the domain `usb` until the
  console reads them.

## Outside the domain

- `fb_info(out)` copies the size, the scale and the modes into an
  `FbInfo` for `screen`, the boot lines, `input_init` and the viewers.
- The viewers read a tile's generation and encode it inside the domain
  (`remote_encode_tile` is a `desk` procedure writing into the
  viewer's buffer).
- `bootlog_put` mirrors a byte onto the screen through `enter desk`
  while `bootlog_mirroring` is set; `bootlog_screen(true)` hands the
  log over in pieces of 1 KiB.
- `keymap_load`, the shell's `keymap` and the passphrase prompt enter
  the domain for the layout.

## Measured on tamxos-next

| | |
| --- | --- |
| builds meanwhile, each writing its image | 20 |
| 4 MiB scp round trips meanwhile, all unchanged | 17 |
| `desktop-test`, `console-test` during builds and transfers | pass |
| `apps-test` during the transfers | pass |
| windows drawn and input read by the cores during the run | 907 |

Before the cores read the input, the main loop waited up to 0.94 s for a
key under this load, and `console-test` lost the pointer motion of a
window drag in two of four runs.

## Limits

- A shell window's echo comes from its shell on the first core.
- A build refuses every other compile of the first core, so programs
  start only between builds; `desk-load-test` runs `apps-test` after
  the builds.
- USB input is polled on the first core.
- The console's password check holds `desk` and `fs` for its 290 ms.

## Tests

- `desktop_test` runs inside `enter desk` and plays the first core
  through the queue (`t_fake`: a shell with echo, exit and logout,
  events, kills, the power).
- `deskcore_test` drives real shells and a program window through the
  entries: Enter, typing, exit, logout, Shift+Insert, a shell window in
  a program's directory, focus and key events, a flush, the kill at the
  session's end.
- `console_test`, `keymap_test` and `fb_gen_test` run inside `enter
  desk`; `bootlog_test`, `hid_test`, `unlock_test`, `shell_test` and the
  viewers' tests reach the domain through small helpers or
  `kernel/tests/desk_outside.tmxl`.
- `scripts/desk-load-test.ps1` on `tamxos-next`: builds and 4 MiB scp
  round trips run while `desktop-test` and `console-test` run, the
  transfers alone while `apps-test` runs, and `cores` shows work of the
  domain on the cores.

## Notes from later rounds

- The shells of shell windows live on the first core in `desk_shells`
  beside `desk_shell_gens`; a `Window` keeps its terminal and its
  `gen`.
- Hooks: proc's window hooks point at `desk_prog_*`, `proc_shell_open`
  at `desk_open_shell_at`, whose directory waits in `desk_shell_cwd`
  for the shell; the PS/2 handlers set `ps2_kick` (since M85c read through `arch_input_kicked`) and call
  `ps2_irq_wake` (since M85c set through `arch_input_wake`) (→ `desk_wake_idle`); `desk_core_poll` calls
  `desk_input_poll`.
- `desktop_pump` asks `sock_ip`, the host name and `clock_local` only
  once a second, since `clock_local` reads the RTC.
- The PS/2 rings are `shared` with atomic heads and tails; `ps2_state`
  publishes what `ps2_init` found.
- Rule: the service `font` copies byte by byte, so `font8x8` stays a
  frozen static; code outside the domain reads the screen only through
  `fb_info` (`FbInfo`).
- `desktop_test` plays the first core through the queue with `t_fake`;
  `kernel/tests/desk_outside.tmxl` serves tests outside the domain.
