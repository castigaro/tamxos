# M100 – Sound on time (1.22.0)

Sound plays soon after a program sends it, on the speakers and in the
viewers, and a plug in a line-out jack mutes the speaker as headphones
do (ADR 0151). The outputs and jacks stay as in
[m99-design.md](m99-design.md), the mixer as in
[m78-design.md](m78-design.md).

## Files

| File | Holds |
| --- | --- |
| `kernel/snd/hda.tmxl` | `HDA_FLOOR`, `hda_clear`, the fill in `hda_poll`, `lead_low`, `gap_max` and `poll_us` in `HdaCtrl`, line-out jacks in `hda_output_setup`, `HDA_JACK_IN` and the log in `hda_sense`, `hda_mute_reason`, `plugged` |
| `kernel/shellsnd.tmxl` | the `timing` line, each jack's state, the reason of the speaker's mute |
| `lib/audio/mix.tmxl` | `am_due_at` skips a late part |
| `clients/web/index.html` | a piece is dropped while the lead is above 0.3 s, `late` in `stats` |
| `clients/native/src/audio.rs` | `CAP_MS` 300 |
| `kernel/tests/hda_test.tmxl` 4–6, 15, 16, `kernel/tests/audio_test.tmxl` 6, `drops_pieces_beyond_300_ms` | the tests |

## The fill

```
hda_poll, while the stream runs
  gap since the last poll (arch_us) ──► gap_max
  LPIB ──► moved = the bytes the link passed; hda_clear(lpib_last, moved)
  played += moved; an underrun moves fill to played
  a program's sound went into the buffer: lead_low = min(lead_low, fill - played)
  fill in chunks of 4096 bytes:
    the ring has sound ──► copy it while fill - played < HDA_AHEAD (57344)
    the ring is empty  ──► silence while fill - played < HDA_FLOOR (4096)
```

| | Before | Now |
| --- | --- | --- |
| silence at a start | 300 ms | 21 ms |
| a mixer program's delay | about 360 ms | about 80 ms |
| an underrun plays | sound of the round before | silence |

`lead_low` starts at `HDA_AHEAD` and `gap_max` at 0 with each stream.
`snd` prints `timing: lowest lead <ms> ms, longest poll gap <ms> ms`
once a stream has started, since M101 with the silence ahead and the
underruns ([m101-design.md](m101-design.md)); a lowest lead of 0 means the link caught up
with the fill.

## The mixer

`am_due_at(m, now_ms)` asks for the frames up to `now_ms + AM_LEAD_MS`
less the frames sent. When that is more than twice the lead (5760
frames), the sound for now has not been sent and would play late. The
mixer then sets `frames` to `now_ms` and returns one lead (2880 frames).
Before, it caught up on everything below a second and the delay grew by
the stall.

## The viewers

| Viewer | Lead at a start or after running dry | At most |
| --- | --- | --- |
| web desktop | 0.12 s | 0.3 s; a piece beyond it is dropped and counted as `late` |
| `tamxos-view` | 100 ms gathered before the first write | 300 ms held, a piece beyond it is dropped |

## The jacks

A line-out pin joins the jacks under the same rule as headphones: it
senses a plug (pin capability bit 2) at a jack (configuration bits
31:30 zero, no override in bit 8). `out_jack` gains `HDA_JACK_IN` for a
jack with a plug. `hda_sense` logs each jack's change as
`hda: <kind> in` or `hda: <kind> out` and mutes the speaker pins while
any jack has a plug (`plugged`). `snd` prints `speaker muted for
headphones` when headphones are in, otherwise `speaker muted for line
out`.

## Tests

- `hda_test` 4: the first poll fills `HDA_FLOOR` of silence.
- `hda_test` 5: a piece goes in right behind it; once the link passed
  it, its bytes are cleared, the lowest lead is 0 and the floor fills
  again.
- `hda_test` 6: the wrap of the buffer.
- `hda_test` 15: 64 KiB sent at once: 56 KiB go into the buffer, the
  rest waits, the lowest lead once sound went into the buffer.
- `hda_test` 16: a line-out jack: the pin at `0x40`, a plug mutes the
  speaker for the line out, pulling it enables it again.
- `audio_test` 6: 120 ms behind the mixer still catches up, 130 ms
  behind it skips to now, a stall of 5 s the same.
- `drops_pieces_beyond_300_ms` in `clients/native`.
- `snd-test` on `tamxos-next`; on the Lenovo, TamX Puck's hits right
  with the picture and `snd`'s timing while it plays.
