# M69 – The desktop back on the monitor (0.66.0, 0.67.0)

While a guest owns the card, the monitor showed the guest's console and
nothing of TamXOs. The decision is ADR 0103; this page is how it is
built.

## The job

`kernel/virt/screenshare.tmxl` has no domain: the first core steps it from
the main loop (`screenshare_poll`), and it reaches the screen's state
through `enter desk`. `vm_pass_give` calls `screenshare_start(k)` once
the display went to the guest in slot k, `vm_end`
`screenshare_stop(k)`. The states: `SS_WANT` (the first try 2 s after
the hand-over, when the guest's process id is known, then every 3 s,
at most 60 times, since the guest is still booting), `SS_OPENING` (the stream's request on its way),
`SS_FIRST` (the viewer's first frame awaited), `SS_SHOWING`,
`SS_FAILED` (the viewer refused, `screen` says why), `SS_OFF`.

`ss_try_open` reads `FbInfo` and opens a stream of owner `SS_OWNER` to
the daemon of the guest with `desktop <w> <h> region <bytes>`: the
drawn picture's size (`fb_width × fb_height`, the cells TamXOs draws;
960×540 on the Lenovo's 1920×1080 screen at scale 2, 1280×800 on
`tamxos-next`'s 2560×1600) and a header page plus `width × height ×
4`, rounded to pages. A refusal or no daemon yet retries. The viewer's
first frame, `desktop <w>x<h> fb <xres>x<yres> <bpp> scale <s> region
<offset> <size>`, gives the region; `ss_begin_show` looks its pages up
in the guest's share (`share_find(vmshm_id(g))`, `share_frame`) into
`ss_pages`, checks that the region lies in the share and holds the
picture, writes the header and marks every tile unpublished. Later
frames from the viewer (`at <frames>`) are read and dropped; `error:`
ends the job with its text, an end frame makes it try again.

## The region

The header, little endian: magic `TXDS` (0x53445854) at 0, version 1
at 4, width 8, height 12, stride 16 (`width × 4`), format 20 (1,
BGRA), the pixels' offset 24 (4096), the generation TamXOs counts up
after each change at 32 (u64), the generation the viewer has shown at
40 (u64, the viewer's only word), the rectangle of the last change at
48 (x, y, w, h as u32, in cells), the state at 64. The cells follow
from 4096, one row per `stride` bytes. Every write goes through
`ss_region_write`, page by page through the pages' host addresses, so
the region may lie anywhere in the share.

## Publishing

`ss_publish` enters `desk` once and runs `ss_publish_in` over pointers
to the plain statics (the tile generations last published, the pages):
for every tile of the drawn picture whose `fb_tile_gen` differs from
the one published, the tile's cells (`FB_TILE` a side) are read through
`fb_read`, so the rule that only `fb_pixel` and `fb_read` touch
`fb_base` stands, and written into the region row by row
(`ss_copy_tile`, clipped to the picture), and the rectangle grows round
the tile; outside `desk` the rectangle and then the generation are
written, in that order, so the viewer sees a complete change. The poll
publishes at most every 2 ticks (20 ms), and only when the viewer has
shown the last generation unless 50 ticks passed; the first publish
after the viewer's start takes the whole picture.

## The viewer

`tamxd`'s parent handles a `desktop` request like a `video`: it parses
`desktop <w> <h> [region <bytes>]` (`desktop_parse`), takes a region
of at least the header and `w × h × 4` bytes from its table
(`video_region_find`) and forks; the child (`desktop_run`) opens
`/dev/fb0` (made with `mknod` when devtmpfs has no node), reads its
mode (`FBIOGET_VSCREENINFO`, `FBIOGET_FSCREENINFO`; 32 bits deep or
refused), maps it, puts `/dev/tty0` into `KD_GRAPHICS`, clears the
screen, works out the scale (the largest whole factor by which the
picture fits the framebuffer, at least 1; 2 on the Lenovo) and sends
the first text frame. Then it loops: the generation read with acquire;
when it changed, each row of the rectangle is copied out of the region
and drawn `scale` times with every cell `scale` pixels wide, centred
when the framebuffer has room and clipped when it is smaller, and the
generation is stored as seen with release; otherwise it sleeps 2 ms.
`at <frames>` goes out every 5 s. When TamXOs closes the stream
(`peer_gone`), the console goes back to text mode and the viewer ends
with `end <frames>`. The linux image gains `bochs`, so QEMU's VGA has
a framebuffer; NVIDIA's comes from `nvidia_drm.fbdev=1` on the Lenovo.

## The shell

`screen` adds, after `released to a guest`, `shown by guest <id> (<n>
frames)`, `waiting for guest <id>'s daemon` or `not shown by guest
<id>: <why>`.

## One place at a time (0.67.0)

ADR 0104: the place that logged in last has the desktop. `desk_viewers`
(`desktop.tmxl`) counts the viewers in; `desk_remote_join` calls
`desktop_viewer_in` after a viewer's join and `desk_remote_leave`
`desktop_viewer_out` after its leave. `desktop_viewer_in` locks a
console that was in through the hook `desktop_console_takeover`
(`console_taken_over`: `console_lock`, `desktop_leave`, the log line
`console: local logout, a viewer took the desktop`) and calls
`desk_local_update`, which gives the device to the login screen:
`fb_local_on` moves the desktop into RAM of its logical size with its
picture (`fb_ram_take`, `fb_detach_dev`, `fb_set_raw` without counting
the size change, so the viewers keep their picture), and
`desk_local_paint` draws the bar, the start screen and the login dialog
onto the device between `fb_dev_begin` and `fb_dev_end`, which point
the screen's fields at the device meanwhile (`fb_fields`), so every
painter works there at the device's scale and the rule that only
`fb_pixel` and `fb_read` touch `fb_base` stands. `desktop_login` and
`desktop_login_off` draw the dialog there while `fb_local_now`, laid
out by `desk_login_place` for the device, and `desk_local_tick` redraws
the bar once a second (`desk_bar_forget` makes the desktop's own bar
draw afresh). `fb_pixel` on the device surface grows `fb_dev_dirty` for
the share job and leaves the desktop's tiles alone. The console's login
(`console_submit`) calls `desktop_take_local` after its join: the
viewers' joins go, `DESK_DO_TAKEN` has the first core log them out
(`remote_viewers_taken`, `REMOTE_LOGIN_TAKEN` 4; the page and the
native viewer say `the local screen took the desktop`), `fb_local_off`
puts the desktop back onto the device (`fb_attach_dev`, the repaint by
`desk_local_update`) and `desktop_view(0, 0)` ends a phone's shape. The
last viewer leaving and `desktop_end_session` do the same. `fb_phone_on`
and `fb_phone_off` keep the device surface while the login screen
shows (`fb_phone_off` then takes RAM of the device's logical size).
`FbInfo` gains `local`, `dev_width` and `dev_height`. The hooks:
`console.tmxl` sets `desktop_console_in` (`console_logged_in`, whether
the console is in) and `desktop_console_takeover`; `remote.tmxl` sets
`desk_taken_remote` (`kernel/deskcore.tmxl`), through which
`DESK_DO_TAKEN` reaches `remote_viewers_taken`. Host tests that join
through `desk_remote_join` lend the screen a RAM picture first
(`desk_test_lend` in `kernel/tests/desk_outside.tmxl`, inside `desk`
`fb_phone_lend`), since a join moves the desktop into RAM.

## The size follows (0.67.0)

The region is sized by `ss_wanted`: the drawn picture, or the device's
logical size while the login screen shows there, since that is what is
drawn. `screenshare_poll` compares it with the region's size before
each publish and, when it differs, closes the stream and asks for a new
region after `SS_RESIZE_TICKS` (`desk: the desktop changed its size,
the guest is asked for a new region`), so a phone's shape no longer
lands in a region of the device's size. While the login screen shows,
`ss_publish` copies the device surface's rectangle (`fb_dev_dirty_take`,
`ss_copy_dev` through `fb_read` between `fb_dev_begin` and
`fb_dev_end`), all of it at first (`ss_from_dev`), and every tile of
the desktop again afterwards. A viewer's `error:` frame now retries like
a refusal (`ss_fail` keeps the text for `screen` after the last try),
since a region may be free later.

## Tests

- `kernel/virt/tests/screenshare_test.tmxl`: a released screen of 320x200
  publishes into a region of static pages: the header, every tile at
  first with the whole picture as the rectangle and the cells as the
  screen holds them, nothing when nothing changed, one pixel's tile
  with its rectangle, two far tiles spanning the clipped picture; the
  region word of the viewer's first frame; the request text; the job's
  states round a start and a stop.
- `kernel/tests/desktop_test.tmxl` 65 and 66 (0.67.0): a viewer's join
  locks the console, moves the desktop into memory unchanged and puts
  the bar, the logo and the login dialog onto the device, also while
  the desktop is a phone's; the local login takes the desktop back and
  logs the viewers out; the last viewer's leave and a logout give the
  device back with the phone's shape gone. `screenshare_test` 9 and 10:
  the device surface in the region, all of it and then its rectangle,
  every tile again afterwards; the size the region should have.
  `deskcore_test` lends the desktop a RAM picture.
- `scripts/pass-test.ps1` 5b: after QEMU's VGA went to a guest,
  `screen` says `shown by guest <id> (<n> frames)` within a minute.
- The Lenovo's monitor is the user's to watch.
