# M67 – Sound on the phone (0.62.0): the measurement

A video's sound breaks up on the user's phone and plays whole in the
emulation; the rounds that guessed went back. The decision is ADR
0099; this page is how the measurement is built. The sound's way is
unchanged from 0.60.0.

## The suspect

`remote_serve` runs once per main-loop round for each viewer:
`remote_send_audio`, then `remote_send_tiles`, then `remote_flush`,
which hands the output buffer `RemoteViewer.out` (16 KiB,
`REMOTE_OUT_CAP`) to the socket. A piece of sound (4 KiB,
`REMOTE_AUDIO_PIECE`) enters only while `out_len + 4160` fits; tiles
enter while `out_len + 6200` fits and up to 48 per round. The tiles
of a playing video change every frame, so they fill whatever room the
socket leaves, and on a link slower than the tiles the output buffer
is full most rounds: sound enters in bursts of three or four pieces
(60 to 85 ms) when the socket drained, then waits. The page schedules
every piece at `audioNext` and, when that lies in the past, restarts
120 ms ahead (`audioNext = now + 0.12`), so each burst plays and the
wait after it is silence. 0.61.1's deeper buffer was meant for this
and made it worse; what the phone really sees is not known, so this
round measures.

## The kernel's counters

Appended to `RemoteViewer` (zeroed in `remote_attach`):

| Field | Counts |
| --- | --- |
| `tiles_n` | tiles sent to this viewer |
| `tiles_held` | rounds `remote_send_tiles` stopped because the output buffer had no room |
| `audio_n` | sound pieces sent |
| `audio_held` | rounds a piece waited for room |
| `audio_skips` | jumps of a viewer more than `REMOTE_AUDIO_CAP - REMOTE_AUDIO_PIECE` behind to half a ring before the end |
| `audio_behind_max` | the most bytes the viewer was behind `remote_audio_w`, measured before a skip |

`sock_queued(h)` (`kernel/net/sock.tmxl`, entering `net`) answers the
bytes a connection took and its peer has not acknowledged:
`tcp_queued` is `tx_tail - tx_head` of the connection, `tlssock_queued`
adds the plaintext a TLS socket still holds unsealed. It is read-only,
and `front_test` counts the new declaration of `tcp.tmxl`.

## The shell command

`viewers` (`kernel/shellviewers.tmxl`, any user) prints a first line
with `remote_logged_in()`, the slots, `remote_tiles_sent`,
`remote_audio_pieces` and whether `remote_audio_on`, then one line per
slot that is not idle: number, transport, `tls`, the user or `(not
logged in)`, the six counters as `tiles`, `held`, `sound`, `held`,
`skips`, `max`, with `behind` (what the viewer lacks now, 0 while the
sound is off or the viewer has not been told of this start), `queued`
from `sock_queued` and `out` from `out_len`. The shell runs on the
first core, where the remote server's statics live.

## The page

`clients/web/index.html` gains a `stats` button in the status bar and
a `#stats` overlay at the bottom of the picture (`position: absolute`
in `#stage`, `pointer-events: none`, so the layout and the phone's
view are unchanged). While it is on, `statsCount` counts every
message by kind and keeps the longest gap between AUDIO messages,
`onAudio` keeps the smallest lead (`audioNext - currentTime` as a
piece arrives) and counts the dry runs (a piece that finds `audioNext`
in the past), and `statsShow` writes three lines every second and the
same to the console: `sound <kB/s> <pieces/s>, lead <s>, gap <ms>,
dry <n> (<n> in all)`, `tiles <kB/s> <n>/s in <n> messages/s, other
<kB/s>` (the messages since 1.4.1), `ctx <state> <rate> Hz, out <ms>,
scheduled <sources>`. Counters restart
every second except `dry … in all`.

## Reading it

On the phone over WLAN with a video playing: `stats` on the page and
`viewers` over SSH at the same time, once with the picture playing and
once paused with Space. The fix follows from what they show:

- `held` of the sound and `queued` high, `gap` long, `lead` small: the
  tiles crowd the sound on the link, so the sound goes before the
  tiles, or on a connection of its own;
- `gap` long but `queued` small: the link itself pauses (WLAN power
  saving), so the page needs a buffer that starts late once and never
  catches up;
- `ctx` not `running`, or gaps only while the picture is paused: the
  browser throttles the page, so the page has to handle it.

Until that measurement decides the fix, the sound's timing stays that
of 0.60.0, and a round that touches the phone is tried on the phone
before its merge.

## Tests

- `kernel/net/tests/remote_test.tmxl` 16: the counters after test 15
  (tiles and pieces sent, one skip, the most behind), a piece held
  while the output buffer is full, a fresh attach at 0.
- `kernel/tamxl/tests/front_test.tmxl`: 82 procedures in `tcp.tmxl`.
- `scripts/tls-test.ps1` fetches the page over HTTPS,
  `scripts/desktop-test.ps1` runs the protocol as before; the phone
  itself is read by the user.

## Later: tiles in bundles (1.4.1)

On the user's phone the fingers of TamX Invaders arrived late. In
Edge's phone emulation with the CPU six times slower, the page's main
thread was busy about 90 % of the time, two thirds of it on handling
one WebSocket message per tile, about 2000 a second. ADR 0118 bundles
them:

- `remote_send_tiles` gathers a WebSocket viewer's tiles in
  `remote_batch` as a `TILES` message (0x21): TILE messages, each
  behind its length as a big-endian u16, at most `REMOTE_BATCH_CAP`
  (8188) bytes. A tile enters while `out_len` plus the bundle so far
  plus 6200 fits. The bundle is queued at the end of the round, or
  before a tile that would overflow it. `remote_send_batch` queues it;
  should it not fit after all, `remote_reset_sent` has every tile sent
  again rather than losing these. The raw transport keeps one TILE per
  message.
- The page's `decodeTiles` hands each TILE to `decodeTile`, which
  writes the pixels into the `ImageData` and widens a dirty box.
  `paint` draws that box once per animation frame.
- `stats` shows `tiles <kB/s> <n>/s in <n> messages/s`.

Measured in the same emulation with the game, the page's delay fell
from 404 ms on average and 819 ms at most to 19 to 23 ms on average
and 70 ms at most, while the page took about 13 000 tiles a second
instead of 2000. On the user's phone the game follows the fingers since,
and a video's sound plays whole: the main thread was the cause of both.

Test: `remote_test` 17. The whole 64 × 64 screen comes in one TILES
message. A screen of noise splits at `REMOTE_BATCH_CAP`; one tile is
held and goes in the next round.
