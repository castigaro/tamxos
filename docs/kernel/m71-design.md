# M71 – Video with seeking and more than one at a time (0.64.0)

The player of M64b plays one video per guest from its start. The
decision is ADR 0101; this page is how it is built. The kernel is
unchanged apart from the version: the round lives in the daemon
(`docker/guest/tamxd.c`) and the player (`programs/video/`).

## The daemon's children

`main` accepts a connection, sets its timeouts, reaps the children that
ended (`video_reap_children`, `waitpid` with `WNOHANG`, which frees
their regions), reads the first request (`read_request`: the 4-byte
length, the bytes, a request above `TAMXD_REQ_MAX` drained and refused
as before) and forks. The child closes the listening socket, answers
the first request (`handle_request`: `stream`, `http` and the
one-frame commands as before; a `video` here is refused, since the
parent sets videos up) and serves the connection's later requests
(`serve`), then exits. The parent closes its copy of the connection and
accepts the next, so streams run side by side and `vm ask` answers
while a stream runs; `sum` and `fill` work on the share a child
inherits mapped.

## Regions of the share

For a `video` request the parent cuts the first line, parses it
(`video_parse`: `w h`, then `sound <s>`, `from <seconds>` and `region
<bytes>` in any order, then the source) and takes a region
(`video_region`): the share mapped once in the parent (children inherit
it), the least a ring needs (`RING_SLOT0` plus two slots plus the small
sound region when ring sound is asked for), the wish (`region <bytes>`
rounded up to a page, the whole share without the word, at least the
least and at most the share), then `video_region_find`: first fit for
the wish between the regions in use, sorted by walking the gaps, else
the largest gap of at least the least, or `no room in the share`
(`share too small, <n> MiB needed` when the share itself is smaller
than the least). The parent notes the region in `regions[]`
(`VIDEO_REGIONS` 8 entries) with pid
-1 until the fork gave the pid, so a region is never handed out twice.

The child runs `video_run`: `ring_base` is the region's offset, and
every ring helper (`ring_put32`, `ring_state`, `video_slot`,
`video_publish`, the sound's, the pump's loads of `tail`) addresses
the share through it; `video_layout` works out the slots from the
region's size, and slot 0 and the sound region are written as absolute
offsets from the share's start, so the player's checks against the
share's size hold as before. The first text frame ends with `region
<offset> <size>`.

## Seeking and the start

`from <seconds>` sets `from_ms`. The test source starts at frame
`from_ms × fps / 1000` (its pictures keep their numbers, so the moving
bar and the counter show the position) and announces the frames left;
ffmpeg gets `-ss <seconds>.<ms>` before `-i`, and the probe's frame
count is reduced by the frames skipped. Before ffprobe the child sends
the text frame `wait`, which keeps the stream alive while a slow
source is probed; the player's reader skips frames it does not know.

## The player

`programs/video/main.tmxl` takes `from=<seconds>` among its arguments
(`vid_from_word`), builds the request in `vid_request` (`video <w> <h>
[sound <s>] [from <seconds>] region <bytes> <source>`, the region from
`vr_region_wish`: the header, four slots and 1 MiB when sound goes
into the ring, at most the share) and reads the region's offset from
the first text frame (`vr_text_region`); `vid_hdr` points at the
header's words, and every read of head, tail and the sound's words
goes through it. Left and Right ask for a seek of `VIDEO_SEEK_MS`
(10 s), PageUp and PageDown of `VIDEO_SEEK_PAGE_MS` (a minute) from
`vid_position_ms` (the stream's start plus the frames shown at their
rate); `vid_play` then closes the stream as for a quit and returns
`EXIT_SEEK`, and `kmain`'s loop joins the reader thread, sets
`vid_from_ms` and opens the next stream, resetting the reader's state,
the text, the note, the pause and the sound. The status line shows the
position from the stream's start and, when the total is known, the
whole video's time after it. `VIDEO_W_MAX` and `VIDEO_H_MAX` are
1920x1080, `vr_frame_for_room` goes up to k 120.

## Tests

- `kernel/tests/apps_test.tmxl` 14: `vr_region_wish` for 320x180 with
  and without sound and cut to a 1 MiB share, `vr_text_region` with and
  without the word, `vr_frame_for_room` for a 4K room and a room just
  above 1280x720; 11 follows the larger cap.
- `scripts/guest-test.ps1` 6e: two players at once on the linux guest
  with `test:120` and `test:60 from=1`, the first at region 0, the
  second after it with 30 frames, both `done 0`; 6d as before with the
  region word in the first frame.
- Two course videos side by side and a seek with the arrows are the
  user's to try on the Lenovo with a rebuilt gpu image.
