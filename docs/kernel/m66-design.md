# M66 – Phone mode (0.58.0)

A round after roadmap 5 from the user's wish to use the desktop on the
phone like its own apps. The decision is ADR 0096; this page is how it
is built.

## The screen

`kernel/fb.tmxl` gained a second home for the screen's pixels:

| Static | Meaning |
| --- | --- |
| `fb_phone` | the screen lies in frames of RAM in a phone's shape |
| `fb_phone_frames` | how many frames it took (0 for a lent buffer) |
| `fb_dev_base`, `fb_dev_pitch`, `fb_dev_width`, `fb_dev_height` | the device's own screen while the phone has it |
| `fb_geom_gen` | counts every change of the screen's size |
| `fb_phone_lent`, `fb_phone_lent_px` | a buffer host tests lend instead of frames, through `fb_phone_lend` |

`fb_phone_on(w, h)` cuts the size to 200 × 240 up to the dirty map's
2048 × 1536, takes contiguous frames of the kernel's owner (or the lent
buffer), zeroes them, gives the RAM copy back the first time, keeps the
device's state and calls `fb_init_raw` on the frames with a pitch of
`w × 4`; a second call with another size takes new frames first and
frees the old ones. `fb_shadow_take` refuses while `fb_phone`, since
`fb_read` reads RAM then. `fb_phone_off` frees the frames, calls
`fb_init_raw` with the device's state and takes the RAM copy again.
`fb_release` (M63) copies the device's picture from `fb_dev_base` and
moves that one while the phone has the screen, so a guest may take the
card in phone mode. `FbInfo` gained `phone` and `geom_gen`.

## The desktop

`desktop_view(w, h)` (in `desk`) switches: `w` 0 is the device,
anything else a phone of that size; when `fb_geom_gen` changed it
calls `desktop_screen_changed` and logs `desktop: screen <W>x<H>
[phone]`. `desktop_screen_changed` runs `desk_layout` (the screen's
rectangle, the bar's positions, `desk_phone`), clamps the pointer,
ends a drag, refits every window (`desk_refit`), moves the start
screen's login dialog (`desktop_login_again`) and repaints.

`desk_refit` per kind:

- a dialog goes to the middle (`desk_center`, the corner when larger);
- a shell window: on a phone it keeps its geometry in `norm_*`, sets
  `max` and the appended `Window.phone_max` and takes the full grid
  (`desk_full_cols`, `desk_full_rows`); back on the device a window
  with `phone_max` takes its `norm_*` again, a maximized one the new
  full grid; then the grid is cut to the screen and the corner moved
  onto it;
- a resizable program window: on a phone `desk_program_fill` (as for
  shells, then `EV_RESIZE` with `desk_program_target`, the room cut to
  the pixels' area); back on the device `EV_RESIZE` with the old size,
  or with the new room when it was maximized by hand; every program
  window moves onto the screen, on a phone to the top left.

Further phone rules (`desk_phone`): `desk_place_shell` opens shells
filled with the PC's default kept as `norm_*`; maximize does nothing
to a filled window; `desktop_program_open` places a program window at
the top left and `desktop_program_resizable` fills it at once; an icon
opens with one tap; `desktop_pointer_show` draws nothing; the bar
draws only the clock (`desk_clock_x` 8) and the two buttons, without
version, uptime, address, text field and minimized windows.

`desktop_program_resize` checks `pw × ph` against `max_pw × max_ph`
instead of each side, which the kernel's service already allows, since
`SYS_RESIZABLE` checks that `w × h × 4` bytes are the program's pixels.

## The task list

`DESKTOP_POWER_W` is 32: the button `desk_tasks_x` (three bars, 16
pixels left of power) and power. `desk_bar_press` opens
`DESK_DLG_TASKS`: one button per window that is not a dialog (up to
`DESK_TASKS_MAX` 6, with `desk_task_wins` and `desk_task_ids`, the
latter `1 << 62 | pid` for a program, `2 << 62 | gen` for a shell, so a
slot reused meanwhile is not taken for the old window), then `desktop`
and `cancel`. A window opens `DESK_DLG_TASK` with its title, `switch
to` (`desk_task_switch`: back from minimized or raised), `end`
(`desk_task_end`: `DESK_DO_KILL` for a program, `desk_close` for a
shell) and `cancel`; `desktop` minimizes every window
(`desk_show_desktop`).

## The icons

`desk_icon_x(k)` and `desk_icon_y(k)` put the icons in rows of
`desk_icons_per_row` (as many as fit the width), `DESK_ICON_ROW` 68
apart (60 until 1.0.0, before labels took two lines);
`desk_icon_count` caps at the rows that fit the height,
`desk_icons_rect` covers every row over the whole width. On a monitor the first row holds
the six icons and eight shortcuts as before.

## The viewers and the page

`kernel/net/remote.tmxl`: `REMOTE_MSG_VIEW` 0x18 with width and height
as big-endian u16 calls `desk_remote_view` (`kernel/deskcore.tmxl`,
which enters `desk` and polls), counted in `remote_views`;
`RemoteViewer.geom` (appended) holds the `fb_geom_gen` of the viewer's
last `INFO`, and `remote_serve` sends a new `INFO` and resets the
viewer's tiles when it differs. `clients/web/index.html`: after
`LOGIN_OK` `sendView` sends the viewport divided by the scale on a
coarse pointer (at least 200 wide, or a smaller scale), `0 0`
otherwise, and again 250 ms after a resize (`onResize`); an `INFO`
after the login only resizes the canvas; `zoom` cycles the scale 1.5,
2, 1 (`localStorage` `tamxos-scale`); the viewport meta becomes
`resizes-content` without user scaling on a phone; the canvas takes no
browser panning there, and a vertical swipe sends wheel notches, one
per 24 CSS pixels; Home, End, PageUp, PageDown, Delete and
Shift+Insert join the F keys behind `Fn`.

## The shell

`screen phone [<W>x<H>|off]` (admins) calls `desktop_view` inside
`enter desk`, 270 × 560 by default (`SHELL_PHONE_W`, `SHELL_PHONE_H`),
sizes parsed by `shell_phone_parse`; `screen` adds `, a phone's in
memory`.

## The programs

`lib/ui/ui.tmxl`: `union UiPixels` (granted `@u32` or refused),
`ui_win_fit(start_w, start_h, min_w, min_h)`, `ui_win_area(start_w,
start_h)`, `ui_take_pixels(g, w, h)`. Each program reserves the area,
opens at the fitted size, declares the area with `sys_resizable` and
lays out on `EV_RESIZE` when the size is at least its minimum and
within the area, logging `<program>: size <W>x<H>`:

| Program | Minimum | On a small window |
| --- | --- | --- |
| Chat | 200 × 150 | conversation kept unwrapped in `raw` and wrapped anew to `(w - 16) / 8` columns (at most 128), shorter hint or none |
| Video | 200 × 150 | without a size the frame is the largest 16:9 that fits the room (`vr_frame_for_room`), shown centred or scaled down nearest neighbour (`vr_fit`) |
| View | 200 × 150 | image area `h - 24`, fit again on resize (`vi_fit`), shorter hints |
| Calc | 160 × 200 | `calc_layout`: buttons as large as the room allows, labels scaled |
| Clock | 160 × 200 | `clock_layout`: smaller time, the laps fill the height |
| Files | 200 × 150 | one pane below 480 wide, a two-row key bar of touch cells below 536 |
| Edit | 200 × 150 | tree or text below 560 wide with a `Files` button, the panes hidden below 260 high |

## The models

The gpu disk image pulls `qwen2.5:0.5b`, `qwen2.5:3b`, `llama3.2:3b`,
`qwen3.5:4b` and `nemotron-3-nano:4b`; the chat's `/models` lists them.

## Tests

`kernel/tests/desktop_test.tmxl` 64 (a lent phone screen: shell and
program windows filled, a second shell, maximize refused, the icons'
rows, the task list switching and ending, the device's screen back
with the program's old size), section 14's background check over the
icons' rows; `kernel/tests/apps_test.tmxl` 11 (the layouts of Calc,
Clock, View and Video). Live: `desktop-test`, `console-test`,
`files-test`, `edit-test`, `apps-test`, `native-test` and
`guest-test` on `tamxos-next`, `screen phone` there through SSH, and
the page in Edge's phone emulation.

## 0.59.0: the video list and the guest's line ends

`programs/videos/` (`main.tmxl` and the pure `list.tmxl`: `VideoList`,
`vl_parse` keeps the video files of a listing by extension, `vl_name`,
`vl_label` without the extension and with spaces for `-` and `_`) asks
the guest `run ls /mnt/disk/videos` through `guest_ask_str`, draws rows
of 24 pixels for a finger, and starts `/programs/video/main.tmxl
/mnt/disk/videos/<file> <guest>` with `sys_spawn_with`; `EV_CHILD` and
`sys_info` tell it when the player ended. `apps_test.tmxl` 12 checks
the list. The shell printed a guest's answer to `vm ask` and `vm
stream` as it came, so the line feeds of `ls` left a staircase on the
terminal; `shell_vm_text` now prints a line feed without a carriage
return before it as the terminal's line end (`shell_test.tmxl` 257).

## 0.60.0: sound

ADR 0097. Two ways out of the guest, chosen per video by the request
`video <w> <h> [sound <ring|alsa|both|none>] <source>`:

- **The ring.** Version 2 of the video ring (M64b) adds, little endian:
  256 `audio_at` (the region's offset after the slots, 0 for none), 264
  `audio_size` (1 MiB, or 256 KiB when 1 MiB would leave fewer than two
  slots), 272 `audio_head` and 280 `audio_tail` in bytes, 288 the rate
  (48000) and 292 the channels (2), 296 the format (1, s16le) and 300
  the sound's state (0 none, 1 running, 2 ended). ffmpeg's second
  output goes to fd 3 of the child, and `tamxd` pumps both pipes with
  `poll`, since a blocking read of a frame while the sound pipe is full
  would stop ffmpeg. `programs/video/ring.tmxl` reads version 1 or 2
  (`VideoRing.a_at`, `a_size`, `a_rate`, `a_ch`, `VR_E_SOUND`,
  `vr_audio_head`, `vr_audio_set_tail`, `vr_audio_due`,
  `vr_audio_take`); `vid_audio_pump` sends what is due
  `VIDEO_AUDIO_LEAD_MS` 300 ahead of the picture's clock in pieces of
  16 KiB through the service 58 `audio` (`sys_audio_start(rate,
  channels)`, `sys_audio_put(p, n)`, `sys_audio_stop`), stops on a pause
  and starts again after it.
- **The kernel to the page.** `proc_sys_audio` keeps one owner
  (`proc_audio_owner`, ended with the program in `proc_end`) and calls
  `proc_audio_hook`, which `remote_init` points at `remote_audio_hook`:
  a ring of 256 KiB by position (`remote_audio_w`, the start's position
  `remote_audio_from`, the generation `remote_audio_gen` of starts and
  stops). `remote_send_audio` runs before the tiles for every viewer
  (the native viewer plays them through winmm's waveOut, `clients/native/src/audio.rs`): `AUDIO_START` 0x19
  (rate as a big-endian u32, channels), `AUDIO` 0x1B (pieces of up to
  4096 bytes), `AUDIO_STOP` 0x1A; a viewer far behind skips to half a
  ring before the end; `RemoteViewer.audio_gen`/`audio_pos` are
  appended. The page (`onAudio`) turns the samples into Web Audio
  buffers scheduled one after the other 0.12 s ahead, and resumes its
  `AudioContext` on every press, touch and key (`audioWake`), since
  browsers start sound only after a gesture.
- **ALSA.** With `alsa`, ffmpeg's sound output is `-f alsa
  plughw:<card>,<dev>`: `TAMXD_ALSA`, else the first card in
  `/proc/asound/cards` that is not NVIDIA's or HDMI (the PCH's Realtek
  codec), else an HDMI card's first playback device; `amixer` unmutes
  Master, PCM, Speaker, Headphone and Front at 90% and turns auto-mute
  off first. The gpu initramfs carries `amixer` and `/usr/share/alsa`.
  For the PCH's controller the guest needs a third handed-over device:
  `VM_PASS_MAX` is 3, `VM_PCI_DEVS` 9, `VM_PASS_VECTORS` 12 with the
  handlers `vmpass_irq8` to `11` at 61 to 64, the third legacy line
  `VM_PASS_LINE_THIRD` 3, `pass_host`, `pass_was_nvme` and
  `VmStartDevs.bdf` of three.
- **The choice.** `programs/video/main.tmxl` takes `sound=<browser|
  lenovo|both|off>` anywhere after the source (`ring`, `alsa`, `both`,
  `none`; browser by default); `programs/videos/` steps through them
  with a tap on its title or `s` (`vl_sound_name`).

Tests: `remote_test.tmxl` 15, `apps_test.tmxl` 13, `vmpass_test.tmxl`
27, `vmargs_test.tmxl` 3; the daemon's test mode with a tone for
`test:<n>`; live on `tamxos-next` and the Lenovo.

## 0.61.0: the native viewer's sound and the guest's ACPI tables

- **Sound in the native viewer.** `remote_send_audio` serves every
  logged-in viewer, the native one on 5900 too, with the same
  `AUDIO_START`, `AUDIO` and `AUDIO_STOP` in its length-framed
  protocol; older viewers ignore unknown kinds. `clients/native/src/audio.rs`
  plays them through winmm's `waveOut`: `Pacer` holds back 100 ms
  after a start or an underrun and drops pieces beyond 1 s held,
  `Player` keeps each `WAVEHDR` with its samples on the heap until the
  device marks it done. Without a sound device the viewer says `no
  sound` once and goes on.
- **ACPI tables for the guest** (ADR 0098). `vmboot_acpi` writes the
  page at `0xE0000` (RSDP revision 0, RSDT, FACS, FADT revision 1, an
  empty DSDT, a MADT with processor 0, the 8259s present and NMI on
  LINT1), the e820 entry of the BIOS area starts there, and the zero
  page's `acpi_rsdp_addr` (0x070) points at it. The MADT has no I/O
  APIC and must say what the MP table said, since Linux ignores the MP
  table once ACPI runs. `vmboot_acpi_cmdline`
  appends `acpi=noirq` unless the line names `acpi=`, so PCI is scanned
  and routed as before. PCI thus stays on configuration mechanism 1, and
  the DSDT needs no root bridge. The FADT's PM1 blocks are ports `0x600` and
  `0x604` (`VM_PORT_PM1_EVT`, `VM_PORT_PM1_CNT`): status reads 0, the
  enable register reads back (`Guest.pm1_en`, appended), the control
  block reads SCI_EN. ACPICA checks that the enable register reads back,
  and SCI_EN is always set. The FADT is never a hardware-reduced one,
  which would make Linux drop the 8259s that the serial port and the
  INTx lines need. With ACPI on, `wmi`, `video` and NVIDIA's DRM
  modules load in the gpu guest.
- **Module parameters.** busybox `insmod` takes no `<module>.<param>`
  words from the command line, so the image's `/init` hands them over
  itself (`params` in `docker/guest/make-guest.sh`, Debian's
  `nvidia_current_open` file names mapped to the modules `nvidia`,
  `nvidia_drm` and so on); without it `nvidia_drm.modeset` and `fbdev`
  stay N.

Tests: `remote_test.tmxl` 15 (the native viewer), `vmboot_test.tmxl`
10, 20 and 21, `vmdev_test.tmxl` 23, `cargo test` in `clients/native`
(`Pacer`, the messages).

## Known limits

- One session and one shape: a PC browser sees the phone's desktop
  while the phone has it; the last login's `VIEW` decides the shape.
- Right clicks (Edit's tree menu, Files' context menu) have no touch
  gesture.
- Dialogs of the toolkit wider than the window are clipped in View.
