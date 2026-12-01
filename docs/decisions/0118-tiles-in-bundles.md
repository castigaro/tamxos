# ADR 0118 – Tiles in bundles for the web desktop

Status: accepted (1.4.1)

## Context

On the user's phone TamX Invaders reacted late to the fingers, by
what felt like up to a second. Edge's phone emulation with the CPU
six times slower showed the cause. The server sent every changed
32 × 32 tile as a WebSocket message of its own, about 2000 a second
while the game plays, and a browser handles each message as a task of
its own. The page's main thread was busy about 90 % of the time, two
thirds of that on handling the messages rather than in the page's
code, and fell behind by up to 0.8 s. The Lenovo counted 68
zero-window probes, so the phone had stopped reading. The bandwidth
was not the limit: 0.5 to 0.8 MB/s. The page also drew every tile on
its own with `putImageData`.

## Decision

- **`TILES` 0x21** goes to WebSocket viewers. It holds TILE messages
  (kind 0x02, x, y, w, h, the runs), each behind its length as a
  big-endian u16, and is at most `REMOTE_BATCH_CAP` (8188) bytes long,
  so its frame fits `remote_frame`. `remote_send_tiles` gathers a
  round's tiles in `remote_batch` and queues the bundle at the end of
  the round, or earlier when the next tile would overflow it. The room
  it checks in the output buffer counts the bundle gathered so far.
- **The native viewer keeps TILE**, since a message costs it nothing.
- **The page** decodes a TILES message tile by tile and draws once per
  animation frame, only the box around the tiles that changed since
  the last frame.

## Consequences

- A round sends one or two messages instead of up to 48. In the same
  emulation the page's delay fell from 404 ms on average and 819 ms at
  most to 19 to 23 ms on average and 70 ms at most, while the page
  took about 13 000 tiles a second instead of 2000 (4.3 MB/s for the
  game at 610 × 240).
- The sound of a video on a phone broke up with the same main thread
  (ADR 0099). On the user's phone the game follows the fingers and a
  video's sound plays whole since (tried on 2026-12-01).
- `desktop-test` and `tls-test` count the tiles inside TILES messages.
- A page from before 1.4.1 ignores TILES and shows no picture. The
  page comes from the kernel it talks to, so only a page left open
  across an update meets this, and reloading fixes it.
