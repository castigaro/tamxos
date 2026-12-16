# M78 – A sound kit for programs (0.72.0)

`lib/audio`, a mixer and an FM synthesizer for programs: the decision
is ADR 0109; this page is how they are built.

## The mixer (`lib/audio/mix.tmxl`)

- **Records.** `AmVoice` holds a voice: `data`, `len` in samples, `pos`
  and `step` in 16.16, `format` (`AM_U8` with 128 as silence, `AM_S16`
  little-endian), `left` and `right` (`AM_UNITY` 256 plays a sample at
  its own level), `handle`, `looping` and `busy`. `AudioMix` holds
  `AM_VOICES` 16 of them, how many are used (`voices`), the next handle,
  the destinations that play (`dest`), the start of the clock
  (`start_ms`), the frames sent (`frames`), the sums `acc` (left and
  right of `AM_FRAMES` 4096 frames) and the bytes `out`.
- **Playing.** `am_init(m, voices)`; `am_start(m, dest)` opens
  `sys_audio_start_to(48000, 2, dest)`, `am_stop` closes it.
  `am_voice` gives a free voice or the busy one with the oldest handle;
  `am_play_on(m, i, data, len, format, step, left, right, looping)`
  plays on voice i and returns the new handle; `am_play(m, data, len,
  format, rate, vol, pan)` takes `am_voice`, `am_step(rate)` (`rate <<
  16 / 48000`) and `am_pan`, whose gains for a pan of 0 to 256 are
  `vol * min(256, (256 - pan) * 2) / 256` on the left and `vol * min(256,
  pan * 2) / 256` on the right, both full in the middle. `am_find`,
  `am_playing`, `am_set_gains`, `am_set_step`, `am_silence` and
  `am_silence_all` act on a handle, which a reused voice no longer
  matches.
- **Mixing.** `am_mix(m, n)` clears the sums of n frames and adds every
  busy voice's sample (`am_sample`: `(b - 128) << 8` or the signed
  16-bit value) times its gains `>> 8`; a voice past its end loops back
  by `pos % (len << 16)` or ends. `am_send(m, n)` clamps the sums into
  `out` and calls `sys_audio_put` with `n * 4` bytes; the frames count
  on even without a destination.
- **The clock.** `AM_LEAD_MS` is 60. `am_due_at(m, now_ms)` is
  `(now_ms + AM_LEAD_MS) * 48000 / 1000` less the frames sent, at most `AM_FRAMES`; more than
  twice the lead behind, it moves `frames` to `now_ms` and mixes one lead
  (M100, [m100-design.md](m100-design.md)).
  `am_due` takes `sys_uptime_ms` since `am_start`; `am_pump` is
  `am_due`, `am_mix`, `am_send`.

## The synthesizer (`lib/audio/opl.tmxl`)

It is written from the chip's documented behaviour, with no code of an
existing emulator, since the kit is MIT like all of `lib/`; its tables are
computed from their formulas. It has no rhythm mode: of register 0xBD
it takes only the two depths.

- **Records.** `OplOp` holds an operator: `phase` (the wave's 10-bit
  index above 22 bits of fraction, `OPL_PHASE_SHIFT`, kept to 32 bits),
  `inc`, `env` (the attenuation in 1/65536 steps of 0.1875 dB, 0 to
  `OPL_ENV_MAX` 511), `stage` (`OPL_OFF`, `ATTACK`, `DECAY`, `SUSTAIN`,
  `RELEASE`), the last two outputs for feedback, the register fields
  `am`, `vib`, `egt`, `ksr`, `mult`, `ksl`, `tl`, `ar`, `dr`, `sl`, `rr`,
  `ws`, and the derived `ksl_att` and `rof`. `OplChan` holds two
  operators, `fnum`, `block`, `key`, `fb` and `cnt`; `Opl` nine channels,
  `wse`, the tremolo and vibrato depths and the positions of both.
- **Registers.** `opl_write(p, reg, val)`: 0x01 bit 5 the wave select,
  0xBD bits 7 and 6 the depths, 0x20, 0x40, 0x60, 0x80 and 0xE0 plus an
  operator offset (0 to 5, 8 to 13, 16 to 21: channel `group * 3 +
  within % 3`, operator `within / 3`) its fields, 0xA0 to 0xA8 and 0xB0
  to 0xB8 the frequency number, block and key, 0xC0 to 0xC8 feedback and
  connection. A key going down sets both operators' phase to 0 and
  starts the attack from the current level; going up starts the release.
  `opl_reset` clears all.
- **Derived values.** `opl_update`: `inc = (fnum << block) * 2 * mult <<
  11 * 49716 / 48000`, the chip's frequency `fnum * 49716 / 2 ** (20 -
  block)` at the output rate; `ksl_att` from `opl_kslrom[fnum >> 6] << 2
  - (8 - block) << 5`, not below 0, shifted by 8, 1, 2 or 0 for 0, 3,
  1.5 and 6 dB per octave; `rof` the key scale number `block * 2 + fnum
  bit 9`, whole with KSR, a quarter without.
- **Envelope.** `opl_rate_inc(r)` is `(OPL_EG_BASE << (r >> 2)) * (4 +
  (r & 3)) >> 11` for the effective rate `r = 4 * rate + rof`:
  `OPL_EG_BASE` 4562 gives the data sheet's 39.3 s from 0 to 96 dB at
  rate 1 and 2.4 ms at rate 15, scaled from 49716 Hz to 48 kHz. The
  attack takes `(level + 1) * inc / 6` per sample, an exponential curve
  about 0.07 of the decay's time, and is instant from rate 60; the decay
  climbs to `16 * sl` steps (`sl` 15 is 496), where an `egt` operator
  holds and another goes on at the release rate; the release ends at 511
  in `OPL_OFF`.
- **Operators.** `opl_wave(o, wse, idx, att)` mirrors the index into the
  quarter wave, adds `att << 3` to `opl_logsin` (`-log2(sin)` in 1/256
  steps) and turns the sum back with `opl_exp` (`4096 * 2 ** (-i /
  256)`) shifted by its top bits, at most 4095; wave 1 silences the
  negative half, wave 2 folds it up, wave 3 keeps only the rising
  quarters. `opl_att` adds the envelope, `4 * tl`, `ksl_att` and the
  tremolo, at most 511.
- **Rendering.** `opl_render(p, acc, n, gain)` moves the tremolo
  (`OPL_AM_PERIOD` 12973 samples, a triangle of up to 26 or 5 steps) and
  the vibrato (`OPL_VIB_PERIOD` 7869, a triangle of -256 to 256 that bends
  the step by up to 1/128 or 1/256) by one sample, then for every channel
  with a sounding operator: the modulator at its phase plus its feedback
  `(out0 + out1) >> (9 - fb)`, the carrier at its phase plus the
  modulator's output for `cnt` 0 or alone and added to it for `cnt` 1.
  The channels' sum times `gain >> 8` goes to both sides of `acc`.

## The example and the kernel

`programs/fm.tmxl` opens a window, asks for raw keys, sets all nine
channels to one instrument and plays C4 to E5 on A to `;` with the
sharps on W, E, T, Y, U, O, P, a channel per held key; each loop runs
`am_due`, `am_mix`, `opl_render` with gain 512 and `am_send`, and logs
`fm: sound …`, `fm: note <n>` and `fm: release <n>`. `kernel/main.tmxl`
embeds both files (`kernel_audio_mix`, `kernel_audio_opl`) for
`kernel_embed_fallback`.

## Tests

- Host: `kernel/tests/audio_test.tmxl`: a voice at the output rate plays
  each sample once and ends, half the rate twice, pans, signed 16-bit
  samples and a loop, the oldest voice given away, clamping into bytes,
  the clock with its lead and stall; the synthesizer's rates, 440 Hz from
  frequency number 580 in block 4 at full level, an octave per block,
  the gain, a key off silencing within milliseconds, a decay to the
  lowest sustain level, a modulator changing the wave, the half sine,
  the additive connection and a reset.
- Live: `apps-test` section 8 starts `fm.tmxl`, holds A and J through
  QMP and finds notes 60 and 71 played and released in order.
