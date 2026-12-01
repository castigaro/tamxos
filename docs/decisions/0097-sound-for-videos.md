# ADR 0097 – Sound for videos

Status: accepted (0.60.0)

## Context

Videos played without sound since M64b: the guest decoded only the
picture. The user watches them mostly on the phone through the web
desktop, and sometimes at the Lenovo, and asked for sound both ways.
TamXOs has no sound driver of its own and gets none: foreign drivers run
only in a guest (ADR 0081), and the HD Audio controller is such a
device. The browser, on the other hand, is an allowed runtime piece and
plays sound through Web Audio.

## Decision

- **One ffmpeg, several outputs.** The daemon's request names where
  the sound goes (`sound ring`, `alsa`, `both`, `none`); ffmpeg writes
  the picture to one pipe, the sound as 48 kHz stereo s16le to a second
  pipe for the ring and/or to ALSA, and `tamxd` pumps both pipes with
  `poll`, since ffmpeg interleaves its outputs and a blocked one stops
  the others.
- **The sound beside the pictures.** Version 2 of the video ring adds a
  sound region after the frame slots, with its own head and tail in
  bytes, as the frames have, so the kernel still never reads the ring.
  The video program sends the sound that is due 300 ms ahead of its
  picture clock through a new service, `audio` (58): start with rate
  and channels, pieces of up to 64 KiB, stop; one program owns the sound
  at a time, and its end stops it.
- **The kernel forwards, the page plays.** The service hands the bytes
  to the viewers' side, which keeps the last 256 KiB by position and
  sends WebSocket viewers `AUDIO_START`, pieces of 4 KiB as `AUDIO` and
  `AUDIO_STOP`, before their tiles. The page schedules each piece right
  after the last in Web Audio and wakes its audio context on every
  gesture, since browsers start sound only after one. The native viewer
  gets no sound.
- **The Lenovo's speakers through the guest.** The guest gets the PCH's
  HD Audio controller as a third handed-over device (the limit rises
  from two to three, with four more host vectors and a third legacy
  line) and plays through ALSA with its own Realtek driver; the daemon
  picks the analog card before an HDMI one and unmutes it with `amixer`.

## Consequences

- Sound costs about 1.5 Mbit/s per viewer, uncompressed; fine on a LAN.
- Picture and sound share the program's clock; the page plays the sound
  about 0.1 s after it arrives, so the two stay within a few tenths of a
  second. A pause loses the 0.3 s sent ahead.
- The gpu set's start words name `pci 00:1f.3` for the speakers; a guest
  without it plays `sound=lenovo` silently and says `sound ring` or
  `none` in its first line.
- Programs other than the video may use the service too, one at a time.
