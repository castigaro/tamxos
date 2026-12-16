# ADR 0109 – A sound kit for programs

Status: accepted (0.72.0)

## Context

Since 0.60.0 a program can send 16-bit samples with `sys_audio_put`,
and since M70 they reach the PC's speakers. What it sends it has to
make itself: a game mixes its effects, a music player synthesizes its
notes, each with its own loop of clocks, sums and clamps. A program
that plays several sounds at once or music written for an FM chip
needed all of that again.

## Decision

- **`lib/audio/mix.tmxl`, a mixer the program owns.** An `AudioMix`
  record holds up to 16 voices of mono samples, unsigned 8-bit or signed
  16-bit, each with a left and a right gain and a step in 16.16 for its
  pitch, looping or not. `am_play` takes a free voice or the oldest,
  `am_play_on` a chosen one; handles tell a reused voice apart. The
  output is 48 kHz stereo, the rate the speakers take, kept 60 ms ahead
  of the clock (`am_due`); a stall skips what it missed instead of
  playing a backlog (since ADR 0151 once it is more than the lead late).
- **Sums before samples.** `am_mix` adds the voices into 32-bit sums,
  so a synthesizer can add its own before `am_send` clamps them into
  16-bit samples and hands them to the system; `am_pump` does all three
  for a program without one.
- **`lib/audio/opl.tmxl`, an FM synthesizer in the manner of the OPL2.**
  Nine channels of two operators, driven through the chip's registers
  (frequency number and block, multiplier, total level, key scale
  level, attack, decay, sustain and release, sustain or percussive
  envelopes, feedback, FM or additive connection, the four waves,
  tremolo and vibrato), so that instrument banks and music written for
  that chip play as written. It works in fixed point from a table of
  log-sines and one of exponents, rendered directly at 48 kHz.
- **Written from the chip's documented behaviour.** No code of an
  existing emulator went in: the kit is MIT like the rest, and its
  tables are computed from their formulas.
- **Embedded like the toolkit.** The kernel serves both files to `use
  "/lib/audio/..."` when the disk has no copy.

## Consequences

- `programs/fm.tmxl` plays the synthesizer from the keyboard with raw
  keys (M77); `apps-test` checks its notes live.
- The synthesizer is the chip's sound in spirit, not cycle for cycle:
  its envelope follows the data sheet's times, its rhythm mode and the
  OPL3's extra channels are left out.
- A program that wants other formats (stereo samples, interpolation)
  converts before it plays them.
