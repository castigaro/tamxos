# ADR 0099 – The viewers' sound is measured before it is changed

Status: accepted (0.62.0)

## Context

Since 0.60.0 a video's sound reaches the web desktop in pieces over the
WebSocket beside the tiles. On the user's phone over WLAN it breaks up,
about 80 ms of sound and 100 ms of silence in turn, while Edge's phone
emulation plays the test tone whole. 0.61.1 changed four things at once
by guesswork (mono at half the rate, a deeper buffer, tiles held back,
a later start) and made it worse, and the three rounds after 0.60.0
went back whole. Reading the code gives a suspect: tiles and sound
share one output buffer of 16 KiB per viewer, which the tiles refill
every round, so a piece of sound enters only when 4 KiB are free and
the socket drains; on a slow link that is a burst now and then, and the
page restarts 120 ms ahead after every dry run.

## Decision

- **Measure first, change nothing in the sound's way.** The kernel
  counts per viewer what it sent and what waited: tiles sent and the
  rounds the tiles stopped for room, sound pieces sent, the rounds a
  piece waited for room, the skips of a viewer far behind, the most
  bytes it was behind; the TCP layer answers how many bytes a
  connection has unacknowledged (`sock_queued`). The shell command
  `viewers` prints them per slot.
- **The page measures what arrives and what plays.** A `stats` button
  in the status bar lays three lines over the picture, refreshed every
  second: the sound's rate and pieces per second, the smallest lead the
  scheduled sound had when a piece arrived, the longest gap between
  pieces, the dry runs; the tiles' rate; the audio context's state and
  output latency. The same line goes to the console.
- **The timing stays that of 0.60.0.** Neither the kernel's order of
  sending nor the page's scheduling changes in this round; the fix
  follows in a round of its own from what the phone shows, and that
  round is tried on the phone before it is merged.

## Consequences

- The user reads both readouts on the phone over WLAN, once with the
  picture playing and once paused, and the next round decides between
  a deeper buffer that never catches up, sound before tiles or on a
  connection of its own, and the page's handling of the browser.
- `tcp_queued` is a new declaration of `tcp.tmxl`, so `front_test`
  counts 82 procedures.
- No test reaches the phone; `remote_test` 16 checks the counters,
  `tls-test` and `desktop-test` that the page and the protocol are as
  before.
