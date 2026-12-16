# M99 – Headphones (1.21.0)

Every output of the HD Audio codec plays, and headphones in a jack that
senses a plug mute the speaker (ADR 0149). The controller, the stream
and the ring stay as in [m70-design.md](m70-design.md).

## Files

| File | Holds |
| --- | --- |
| `kernel/snd/hda.tmxl` | `hda_codec_setup` over all outputs, `hda_output_setup`, `hda_jack_in`, `hda_jacks`, `hda_sense`, `hda_sense_every`, `hda_speaker_muted`, the jacks in `hda_poll` and `hda_start_stream`, `hda_msg_out` for the boot lines |
| `kernel/shellsnd.tmxl` | `snd` prints a line for each output and the speaker's mute |
| `kernel/tests/hda_test.tmxl` 12–14 | a second codec model with a speaker at pin 3 and headphones at pin 5 |

## The outputs

`HdaCtrl` gains, appended after `starts`: `outs_n`, and for each output
`out_pin`, `out_kind`, `out_dac` and `out_jack`, then `sense_next` and
`hp_in`, which M100 renamed `plugged` when line-out jacks joined
([m100-design.md](m100-design.md)).

```
hda_codec_setup
  every pin: hda_pin_rank > 0 ──► at most 32 pins with their rank
  candidates: rank 3, then 2, then 1, at most 4 (HDA_OUTS)
  from the last candidate to the best:
    hda_find_path(pin) ──► hda_output_setup(pin, k, done)
      path powered, out amps at 0 dB, pin 0x40 or 0xC0, EAPD
      converter: stream 1, format 0x0011, unless one set up before shares it
      jack: headphones, sense capable, at a jack, no override
  the outputs set up move together in rank order; hda.pin, hda.dac, hda.path = the best
  hda_sense()
```

A pin with more than one connection is pointed at the entry its path
took (`SET_SELECT`), as a selector on the way already was.

## The jack

| When | What |
| --- | --- |
| setup, `hda_start_stream` | `hda_sense()` |
| `hda_poll`, while the controller is present | `hda_sense()` once `arch_ticks()` reaches `sense_next`, then `sense_next` a quarter second on (`arch_tick_hz() / 4`, 25 ticks without a rate) |

`hda_sense` asks each jack (`SET_PIN_SENSE` `0x709` first when the pin
needs a trigger, then `GET_PIN_SENSE` `0xF09`); any with bit 31 set
counts as headphones in. On a change it sets every speaker pin's
control to `0x00` (in) or `0x40` (out) and logs
`hda: headphones in` or `hda: headphones out`. Line outs and the
headphones keep their control.

## The lines

Boot log, with the best output in the controller's line and one line
for each other output:

```
hda: 00:1f.3 8086:a2f0 codec 0 vendor 10ec0662, output pin 0x15 (speaker) through 0x03, stream 1 at 48 kHz stereo
hda: output pin 0x1b (headphones, unplugged) through 0x02
```

`snd` prints the same output lines with the stream, and while the
driver mutes a speaker the line `speaker muted for headphones`.

## Tests

- `hda_test` 12: speaker and headphones behind converters 2 and 4: both
  pins enabled, both converters on stream 1 at the format once each,
  the jack asked once at setup and found empty, the boot lines.
- `hda_test` 13: a plug mutes the speaker (`0x00`) at the next look; a
  poll one tick before the quarter second asks nothing; out enables it
  (`0x40`) again; the log lines.
- `hda_test` 14: headphones without sense behind the speaker's
  converter: the converter set once, the jack never asked, the speaker
  on with a plug in.
- `snd-test` on `tamxos-next`: QEMU's codec has one line out, so the
  boot line and `snd` stay as before.
- The Lenovo: `snd` names the speaker and the headphones; a plug moves
  the sound to the headphones and `snd` says `plugged in`, pulling it
  brings the speaker back.
