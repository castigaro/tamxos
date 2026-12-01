# ADR 0101 – Video with seeking and several at once

Status: accepted (0.64.0)

## Context

M64b's player plays one video per guest, from its start to its end, at
most 1280x720: the daemon served one connection at a time, laid the
ring out from the share's first byte, and knew no position to start
at. The user's wish for a video player includes seeking, a second
video beside the first (the video list beside a player, or two
players), and pictures for a 4K screen.

## Decision

- **A child per connection.** `tamxd`'s parent accepts, reads the
  connection's first request and forks; the child serves that request
  and the rest of the connection. Streams of several connections run
  side by side, and `vm ask` answers while a stream runs.
- **The parent hands out regions of the share.** For a `video` request
  the parent parses it, takes a region (first fit for the bytes the
  request wishes with `region <bytes>`, else the largest free stretch
  that holds the header, two pictures and the small sound region) from
  its table of running children's regions, and the child builds the
  ring there: the header at the region's offset, slot 0 and the sound
  region as absolute offsets after it. The first text frame names it
  (`region <offset> <size>`), so a player maps the share once and reads
  the header where the daemon says. An ended child frees its region at
  the next accept.
- **Seeking is a new stream.** `from <seconds>` in the request starts
  the test source at that frame and ffmpeg with `-ss`; the player's
  Left, Right, PageUp and PageDown close the stream and open one at the
  new position, so the daemon stays without state between requests and
  the ring's protocol is unchanged.
- **1920x1080.** The player takes pictures up to 1920x1080 and asks
  for the largest 16:9 size that fits its room up to that; the window
  still scales a picture down when the room shrinks.
- **A `wait` frame before ffprobe** keeps a slow start alive against
  the stream's first-frame limit; the player skips frames it does not
  know.

## Consequences

- A player asks for four pictures and the sound's megabyte; two
  players of 1280x720 need `shm 16` (two pictures each), the list
  beside a player of 320x180 fits the 4 MiB without `shm`.
- The parent blocks while a client sends its first request (at most
  the connection's 10 s idle limit), which the kernel's pieces make
  short.
- A daemon in a guest image from before 0.64.0 answers `region` and
  `from` with its usage text, so the player works only with a rebuilt
  image; the kernel is unchanged apart from the version.
- `apps_test` 14 checks the player's region and seek helpers,
  `guest-test` 6e two players at once on the linux guest.
