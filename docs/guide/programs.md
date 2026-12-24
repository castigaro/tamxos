# The viewer, the calculator and the clock

Three small programs of the desktop (M44). Each one starts with a double
click on its icon (`View`, `Calc`, `Clock`), or from a shell with
`start`, and runs as the session's user in a window of its own. Like
every program it needs a desktop session: started over SSH it ends with
`no window`.

```
view photo.bmp
start /programs/calc/main.tmxl
start /programs/clock/main.tmxl
```

`view <file>` is short for `start /programs/view/main.tmxl <file>`.

## The viewer

`View` shows a text file or a picture. The file manager starts it with
F3, Enter or a double click on a file ([filemanager.md](filemanager.md));
from a shell, `view <file>` with a path from
the working directory or from the root. Without a file it asks for a
path; Enter opens it, Esc quits.

The viewer asks for as much memory as the file is long before it reads
it, reads the whole file and decides by its first bytes; when the
memory is not free, see [Too little memory](#too-little-memory):

- **Pictures**: BMP with 1, 4, 8, 24 or 32 bits per pixel without
  compression, and PPM and PGM (`P3`, `P6`, `P2`, `P5`) with samples up
  to 255. A picture opens fitted to the window, never larger than its own
  size. The status line shows the name, the size in pixels, the kind and
  the zoom.
- **Text**: everything else, as UTF-8; `h` switches to hex and back. A
  picture the viewer cannot read (a compressed BMP, 16-bit samples, a
  broken header) is shown as hex with the reason in the status line.

| Key | Picture | Text |
| --- | --- | --- |
| `+`, `-` | zoom in and out, from 1/16 to 8 times | |
| `f` | fit to the window | |
| `1` | actual size | |
| arrows, PageUp, PageDown | move the picture | scroll |
| Home | to the top left | to the start |
| `h` | | text or hex |
| `o` | open another file | open another file |
| F10, Esc, `q` | quit | quit |

With the mouse: drag the picture with the left button; the wheel moves
it up and down, or scrolls the text.

## The calculator

`Calc` works with the keys and the mouse. It counts in decimals with up
to twelve digits before the point and six after, and works left to right
like a pocket calculator: `2 + 3 × 4 =` gives 20, not 14.

| Key | Button | Does |
| --- | --- | --- |
| `0`–`9`, `.` or `,` | the digits, `.` | type a number |
| `+`, `-`, `*` or `x`, `/` | `+ - × ÷` | an operation |
| `=`, Enter | `=` | the result |
| `%` | `%` | percent: `200 + 10 % =` gives 220 |
| F9, `n` | `±` | change the sign |
| Backspace | | remove the last digit |
| Delete | `CE` | clear the number being typed |
| Esc | `C` | clear everything |
| Ctrl+C, Ctrl+V | | copy the display, paste a number |
| F10, `q` | | quit |

A division by zero shows `Cannot divide by 0`, a result beyond twelve
digits `Overflow`; the next key starts afresh.

## The clock

`Clock` shows the local time large, the date below it, and the time zone
of `/etc/timezone` with its offset, such as `Europe/Berlin, UTC+01:00`.
It follows a change of the zone with `timezone`
([shell.md](shell.md)) within ten seconds. Without a zone it shows the
offset alone.

Below is a stopwatch with tenths of a second:

| Key | Button | Does |
| --- | --- | --- |
| Space, Enter | `Start/Stop` | starts and stops |
| `l` | `Lap` | takes a lap while it runs; the last six laps are shown with the time since the lap before |
| `r` | `Reset` | stops and clears it |
| F10, Esc, `q` | | quit |

## Chat and video

The chat with a language model, the video player and the video list
need a Linux guest with the graphics card, so they are not part of
TamXOs: they are the packages Chat, Video and Videos of the repository
`tamxos-apps`, beside the guest set GPU they use. Each has a page that
says what it needs and how to install it; installing means copying its
folder to `/programs/` ([guests.md](guests.md) for the guest's part).

## Too little memory

Since 0.26.0 a program asks the kernel for memory before it starts a
task, and the kernel either gives it at once or says no; it never takes
memory back later. When the answer is no, the program says so in a
dialog **Too little memory**: what needed how much, how much is free,
and the three programs that hold the most memory, with their ids, so
that one of them can be ended with `kill` or its window closed. Enter
or `OK` closes the dialog; the program goes on with what it had.

Since 0.35.0 the memory a program is given counts as taken at once, but
a page of it is filled with zeros only when the program first uses it:
a large area is given without waiting, and a part never used costs no
real memory, though nobody else can take it meanwhile.

Since 0.37.0 a machine with swap ([disk.md](disk.md#swap)) gives
programs more than its RAM: pages of programs that wait go out to the
swap file and come back when they are touched, which costs a disk read.
When programs wait more than a tenth of their time for pages, new
requests that would need the swap are refused instead of everything
slowing down; no program is ended for memory.

Since 0.39.0 programs can share memory (ADR 0078): `sys_share_make`
gives a program a zeroed area and an id, which other programs of the
same user map with `sys_share_map`, read-only or, when the maker allows
it, writable; `sys_share_drop` unmaps it, and the memory goes when no
program maps it any more. A write to a read-only share ends the
program with a page fault. `sys_win_room` names the largest pixels a
window can show, so a program can reserve enough for a maximized window
on any screen, as Files and Edit do.

Since 0.48.0 programs can ask a Linux guest of the hypervisor (ADR
0088): `guest_ask` of `lib/guest.tmxl` sends a request of up to 65532
bytes (since 0.63.0; 4092 before) to the daemon in the guest with that process id and puts its
answer into the program's buffer, or answers with a code that says
why not (no such guest of the user, no daemon, no answer within 2 s,
too big, every connection taken); `guest_shm` names the id of the
guest's shared memory, which `sys_share_map` maps like any share and
the daemon sees through its PCI device. `programs/ask.tmxl` shows
both; the shell's `vm ask` does the same by hand
([shell.md](shell.md)).

Since 0.71.0 a program can ask for raw keys (ADR 0108):
`sys_keys_raw(true)` after `sys_window` makes its window get every key
as `EV_KEYCODE`, the scan code of set 1 (0x100 for the keys with an E0
prefix, such as the arrows) in `a` and 1 for a press or 0 for a release
in `b`, Ctrl, Shift and Alt alone included, instead of the key bytes.
That is what a game needs, where a key is held. The codes are places on
the keyboard, not characters; Alt+Tab, Alt+F4 and F12 stay the
desktop's. They come from the local keyboard, the web desktop and the
native viewer alike; a native viewer from before 0.71.0 sends no codes.
Since 1.4.2 the keys of the web desktop's bar send codes too.
`programs/keys.tmxl` logs every code it gets as `keys: <code> down|up`.

Since 0.73.0 a program can take the mouse (ADR 0110):
`sys_mouse_raw(true)` makes its window get the mouse's travel and
buttons as `EV_MOUSERAW` (`a` and `b` the travel, right and down
positive, `c` the buttons) while it is on top, and the desktop's pointer
hides. Alt+Tab or any other window on top gives the pointer back. In the
web desktop the page locks the browser's pointer at the next click, and
Esc frees it; the native viewer keeps its cursor in its window while it
has the focus. `programs/mouse.tmxl` moves a cross by the travel.

Since 0.72.0 programs have a sound kit (ADR 0109): `use
"/lib/audio/mix.tmxl"` gives a mixer of up to 16 voices of 8-bit or
16-bit samples, each with its volume, pan and pitch, which plays at
48 kHz stereo on the speakers and the web desktop (`am_start`, `am_play`,
`am_pump` once a frame), and `use "/lib/audio/opl.tmxl"` an FM
synthesizer in the manner of the OPL2 chip, written to through the chip's
registers and added to the mixer before it sends. `programs/fm.tmxl`
plays it from the keyboard: A to `;` are C4 to E5, W, E, T, Y, U, O, P
the sharps, as long as a key is held; releasing Esc ends it.

Since 0.74.0 programs compute with floating point (ADR 0111): `f64` and
`f32` as in C and Rust, literals such as `1.5`, `2.5e-3` or `0x1.8p3`,
and `as` between them and the integers
([docs/language/types.md](../language/types.md#floating-point)). Every
program and every thread keeps its own registers and rounding mode, on
every core and beside guests. `use "/lib/math.tmxl"` brings the
functions of C's `math.h` for both formats, within 1 ULP: `math_sqrt`,
`math_sin`, `math_cos`, `math_atan2`, `math_exp`, `math_log`,
`math_pow`, `math_floor`, `math_fmod`, `math_fma` and the others, the
`f32` forms ending in `_f` (`math_sin_f`); `math_fmt` writes a value as
the shortest text that reads back the same, `math_fmt_fixed` and
`math_fmt_exp` with a number of decimals, `math_parse` reads one, and
`math_print` prints one into the program's log. `start
/programs/floats.tmxl` lets sixteen threads add series under the four
rounding modes and logs whether every sum came out right.

Since 1.3.0 a resizable window can go full screen (ADR 0116):
`sys_fullscreen(true)`, or `sys_fullscreen_toggle()` as TamX Invaders
does on F11, puts it on the whole screen without frame and status bar.
The desktop sends `EV_RESIZE` with the size to take, as for maximize;
`sys_screen_size` names it, so a program can reserve its pixels, and a
smaller picture sits in the middle on black. Full screen ends with
`sys_fullscreen(false)`, and by itself when another window comes on
top (Alt+Tab, a dialog), the window is minimized or the screen
changes; the desktop's keys stay. `sys_place` says where the session
is shown: `SYS_PLACE_LOCAL` for the machine's own screen,
`SYS_PLACE_VIEWERS` for the web desktop or the native viewer, with
`SYS_PLACE_PHONE` in phone mode, so a program can send its sound
there. Since 1.3.0 the desktop also copies a window's pixels to the
screen a row at a time, which makes a big window's flush faster.

Since 1.4.0 a program can take the web desktop's fingers (ADR 0117):
`sys_touch_raw(true)` after `sys_window` makes every finger's press,
moves and release come as `EV_TOUCH` while the window is on top: the
finger's number 0 to 9 in the low byte of `a` and the phase above it
(`TOUCH_DOWN`, `TOUCH_MOVE`, `TOUCH_UP`), the place relative to the
window's pixels in `b` and `c`. Two thumbs at once work, as a game's
stick and buttons need. Meanwhile the page makes neither clicks nor
the wheel of the fingers; the keybar stays. Another window on top
gives the fingers back to the desktop. `programs/fingers.tmxl` draws a
square under each finger and logs `fingers: <n> down|up <x> <y>`.

Since 1.30.0 a program can take the gamepads (ADR 0162), on the Pi 400
a Bluetooth controller such as a DualShock 4 or a clone of it
([pi.md](pi.md#bluetooth-devices)): `sys_pad(true)` after `sys_window`
makes every change of a pad come as `EV_PAD` while the window is on
top, and at once, and whenever the window comes on top again, the
state of each pad that is there. `a` holds the buttons as `PAD_*` bits
in the order of the browser's standard gamepad (`PAD_SOUTH` cross or A,
`PAD_EAST`, `PAD_WEST`, `PAD_NORTH`, `PAD_L1`, `PAD_R1`, `PAD_L2`,
`PAD_R2`, `PAD_SELECT` Share, `PAD_START` Options, `PAD_L3`, `PAD_R3`,
the d-pad `PAD_UP`, `PAD_DOWN`, `PAD_LEFT`, `PAD_RIGHT`, `PAD_HOME` PS,
`PAD_TOUCH`), the hat in bits 32 to 35 (`PAD_HAT_NONE`, `PAD_HAT_N` to
`PAD_HAT_NW` clockwise), the pad's number 0 to 3 in bits 40 to 47 and
`PAD_STATE` or, once when it goes, `PAD_GONE` in bits 48 to 55;
`pad_axis(ev.b, PAD_LX)`, `PAD_LY`, `PAD_RX` and `PAD_RY` give the
sticks from -32767 to 32767, right and down positive, `pad_axis(ev.c,
PAD_L2_AXIS)` and `PAD_R2_AXIS` the triggers from 0 to 32767. A
program that never calls `sys_pad` gets nothing. `programs/pad.tmxl`
shows a pad's sticks, triggers and buttons and logs `pad: <n> buttons
<hex> hat <h> left <x> <y> right <x> <y> triggers <l2> <r2>`. In the
portal's WebAssembly runtime the browser's gamepads give the same event
([wasm-design.md](../kernel/wasm-design.md#the-gamepad)).

Since 1.25.0 programs can use TCP (ADR 0154): `sys_net_listen` on a
port from 1024 on, `sys_net_accept`, `sys_net_connect` to an IPv4
address that `sys_ip_parse` reads from its dotted text, `sys_net_send`
and `sys_net_recv` of up to 64 KiB, `sys_net_close` (the peer gets all
that was sent, then the end) and `sys_net_abort` (a reset at once),
`sys_net_state` (`NET_CONNECTING`, `NET_OPEN`, `NET_PEER_CLOSED`,
`NET_CLOSED`, `NET_LISTENING`), `sys_net_info` and `sys_net_addr`.
Nothing waits: a call takes or gives what it can and answers 0
otherwise, so a game asks once a frame and a tool sleeps between its
rounds. The sockets belong to the program and close at its end. A
program holds four connections and two listeners, all programs together
six connections and four listeners; TamXOs' own ports (22, 80, 443,
5900, 7) and a port anyone listens on are refused with `SYS_E_PORT`,
the limits with `SYS_E_LIMIT`, a machine without a network with
`SYS_E_NO_NET`. 127.0.0.1 and the machine's own address reach a
program on the same machine. `net` in the shell shows every program's
socket. `programs/pingpong.tmxl` shows them all: `start
/programs/pingpong.tmxl serve 7300` echoes, `ask <ip> 7300 200` times
round trips, `bulk <ip> 7300 1024` sends a MiB through the echo. In
the container only port 7300 is reached from outside, as 7300, 7301
for `tamxos-next` and 7302 for `tamxos-arm` on the Docker host.

The kernel always keeps a reserve for itself and a share for admins
(`mem` in the shell shows both): when plain users' programs have taken
what is left, an admin's shell, `kill` and a login still work. A program
started by an admin may go on into the admins' share.

## Limits

- One window per program, of a fixed size.
- The viewer reads a file only whole, so a file larger than the free
  memory is not shown. PNG and JPEG are not read.
- The calculator has no precedence and no memory.
- The font shows ASCII and Latin-1; other characters of a text show as
  `?`.
