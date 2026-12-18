# ADR 0151 – Sound on time

Status: accepted (1.22.0); the floor grows after an underrun since ADR 0152

## Context

A game's sound came about 360 ms after the hit on the Lenovo. Three
places added to it:

- **The HD Audio driver** (M70) filled the cyclic buffer up to
  `HDA_AHEAD` (57344 bytes, about 300 ms) ahead of the link position,
  with silence while the ring was empty. At a stream's start that put
  300 ms of silence before the first sound, and every piece after it
  queued behind that silence.
- **The mixer** of `lib/audio/mix.tmxl` keeps `AM_LEAD_MS` (60 ms)
  ahead of the clock. After a stall of less than a second it mixed what
  it missed and sent it at once, which lengthened the delay by the
  stall for good.
- **The viewers** let their lead grow: the web desktop scheduled each
  piece after the last and never caught up, and the native viewer held
  up to a second.

The rear jack of a desktop is a line out. M99 (ADR 0149) left its
speaker playing beside a plug there.

## Decision

- **Silence only a little ahead.** `hda_poll` fills a program's sound
  up to `HDA_AHEAD` ahead of the link as before, but silence only up to
  `HDA_FLOOR` (4096 bytes, about 21 ms). A start waits about 21 ms for
  its first sound instead of 300 ms, and the delay is the floor plus
  the program's lead.
- **Played bytes are cleared.** The poll zeroes the bytes the link
  passed since the last poll, so a poll too late lets the link play
  silence, not sound from a round of the buffer before.
- **The timing in `snd`.** The driver keeps the lowest lead of the fill
  over the link at a poll once a program's sound went into the buffer,
  and the longest gap between two polls (`arch_us`). `snd` prints both
  after the playback: `timing: lowest lead 54 ms, longest poll gap
  9 ms`. They start afresh with each stream.
- **The mixer skips a late part.** When the clock passed the frames sent
  by more than the lead (`am_due_at`: more than twice the lead to mix),
  the sound would play late. The mixer moves its frames to the clock
  and mixes one lead from there; what it missed is gone.
- **The viewers cap their lead.** The web desktop drops a piece while
  its scheduled sound is more than 0.3 s ahead and counts it as `late`
  in `stats`. The native viewer holds at most 300 ms instead of a
  second.
- **Line outs mute the speaker too.** A line-out pin that senses a plug
  at a jack is looked at like a headphone jack. A plug in either mutes
  the speaker pins. `snd` names the jack's state and why the speaker is
  muted (`speaker muted for line out`), and each change logs
  `hda: line out in` or `hda: line out out`.

## Consequences

- A mixer program plays its sound about 80 ms after the event: 21 ms of
  silence floor and 60 ms of lead.
- The margin against an underrun is the program's lead plus the floor,
  less the gap between two polls of the main loop. `snd` shows how close
  it came. A program that sends far ahead, such as the video player,
  keeps its margin up to `HDA_AHEAD`.
- A speaker on a desktop whose line out always has a plug stays silent.
- `hda_test` 4 to 6, 15 and 16, `audio_test` 6 and the native viewer's
  `drops_pieces_beyond_300_ms` cover it.
