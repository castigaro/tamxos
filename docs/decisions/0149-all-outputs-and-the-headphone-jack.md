# ADR 0149 – All outputs and the headphone jack

Status: accepted (1.21.0); line-out jacks mute the speaker too since ADR 0151

## Context

The HD Audio driver of M70 (ADR 0102) ranks every pin of the codec
(speaker 3, line out 2, headphones 1) but sets up only the best one
with its path. On the Lenovo (Realtek ALC662) that is the speaker at
pin 0x15. Headphones in the jack stay silent, and nothing notices a
plug.

## Decision

- **Every output plays.** `hda_codec_setup` takes up to four output
  pins in rank order and sets up each one's path, as M70 did for the
  best: path powered, output amplifiers at 0 dB, pin enabled (`0xC0`
  for headphones) with EAPD. Each converter goes on stream 1 at the
  format once; HD Audio gives one stream's data to every converter on
  its number, so one DMA stream feeds them all.
- **The best path wins.** The paths are found from the weakest output
  to the best, so a selector that two paths share ends up pointing
  along the better one. `hda.pin`, `hda.pin_kind`, `hda.dac` and
  `hda.path` keep the best output, as before.
- **The headphone jack mutes the speaker.** A headphone pin that can
  sense a plug (pin capability bit 2) at a jack (configuration bits
  31:30 zero, the override in bit 8 clear) is looked at with
  `GET_PIN_SENSE` (`0xF09`, bit 31), after a trigger when the pin needs
  one. That happens at setup, at each stream start and in `hda_poll`
  every quarter second. While a plug is in, the speaker pins get pin
  control `0x00`; when it comes out they get `0x40` again. Each change
  logs `hda: headphones in` or `hda: headphones out`.
- **Line outs stay on.** A line out plays whatever else is plugged in.
  Headphones without sense, or a codec without headphones, play
  alongside the speaker.
- **The shell shows it.** `snd` prints a line for each output, a jack's
  state after its kind, and `speaker muted for headphones` while the
  driver mutes a speaker. The boot log gives the best output in the
  controller's line and one line for each other.

## Consequences

- A codec with one output, as QEMU's, behaves as before: the same verbs
  apart from the jack, and the same boot line.
- The jack costs a command through CORB and RIRB every quarter second
  on the first core, but only on a codec with a headphone jack that
  senses a plug.
- The rear line out of a desktop plays along with the speaker. Muting
  the speaker for a plug there too is left for later.
- `hda_test` 12 to 14 cover two outputs on one stream, the mute and its
  timing, and a jack without sense behind a shared converter.
