# M95 – USB sound (1.17.0)

The twelfth round of [roadmap 8](../roadmap8.md) plays TamXOs' sound
through a USB sound card of the audio class: the user's Razer card on
the Raspberry Pi 400 and QEMU's `usb-audio` on `tamxos-next`
(ADR 0143).

## Files

| File | Holds |
| --- | --- |
| `kernel/usb/uac.tmxl` | the audio class's descriptors read into `UacChoice` |
| `kernel/usb/xhci.tmxl` | `xhci_open_isoch`, `xhci_iso_put`, `xhci_iso_queued`, `xhci_iso_misses`, the isochronous rings in `xhci_transfer_event` |
| `kernel/usb/usb.tmxl` | the kind `audio`, `usb_setup_audio`, `usb_audio_pump`, `usb_audio_hook`, `usb_audio_line` |
| `kernel/main.tmxl` | `kernel_audio_hook` and `kernel_audio_can` with the card |
| `kernel/shellsnd.tmxl` | the card's line in `snd` |
| `seed/src/sdcard.rs` | `--timezone` |
| `docker/run-qemu.sh`, `scripts/snd-test.ps1` | QEMU's `usb-audio` for one start |

## The descriptors

`uac_parse` walks the configuration:

| Descriptor | Taken |
| --- | --- |
| interface, class 1, subclass 1 | the control interface |
| class-specific 0x24, subtype 1 | its version: 0x100 for UAC1 |
| class-specific 0x24, subtype 6 | the first feature unit |
| interface, class 1, subclass 2, setting not 0 | a streaming setting |
| class-specific 0x24, subtype 2 | the format: PCM, 2 channels, 2 bytes, 16 bits, 48000 Hz in its list or range |
| endpoint, isochronous, OUT | the endpoint, its packet size and interval |
| class-specific 0x25 | bit 0: the endpoint takes the sampling frequency |

The first setting with the format and the endpoint wins.

## The endpoint

`xhci_open_isoch` takes a free ring of the slot (rings 1 and 2, as
interrupt endpoints), which since 1.17.2 points at the controller's one
isochronous ring of 256 TRBs in a page of its own (a second slot gets
none while the first holds it, and the ring returns with its slot),
and configures the endpoint: type 1 (isochronous
OUT), error count 0, the interval of `xhci_interval` (3 for a
millisecond at full speed), the packet size, an average TRB length and
a payload per interval of the packet size.

`xhci_iso_put` queues one TD: a TRB of type 5 with the buffer, its
length, ISP and SIA (bit 31: start as soon as possible after the TD
before), IOC on every 8th position of the ring (since 1.17.3), then the
doorbell. `iso_q` counts the TDs the controller holds;
`xhci_transfer_event` takes an event on an isochronous ring as the end
of every TD up to the TRB it names (`iso_done` keeps the next
position), a ring underrun as an empty ring, and counts the codes that
are neither success, short nor underrun in `iso_misses`. With an
interrupt on every TD, 160 queued TDs gave 1000 events a second; when
the Pi's main loop waited 170 ms the event ring of 64 entries
overflowed, the controller dropped events, and the keyboard and mouse,
whose completions were among them, stopped (1.17.2). Since 1.17.3 the
event ring has 256 entries and a card gives 125 events a second, and a
device whose setup fails gets a second line with the step it stopped
at (the address, a descriptor, the packet size, the configuration or
SET_CONFIGURATION), since the card later failed its setup on the Pi
again and again. The ring of 256 TRBs takes at most 248.

## The card

`usb_parse_config` calls `uac_parse`; a device with a choice and
without a keyboard or a boot mouse becomes `audio`, class 1, its HID
interfaces left. `usb_setup_audio` after SET_CONFIGURATION:

1. SET_INTERFACE to the setting;
2. `xhci_open_isoch`;
3. SET_CUR of the sampling frequency (request type 0x22, request 1,
   value 0x0100, index the endpoint, three bytes of 48000) when the
   endpoint takes it;
4. SET_CUR of the feature unit's mute (request type 0x21, value 0x0100,
   index the unit and the control interface, one byte 0);
5. a TD of 192 bytes at full speed, at high speed for the interval's
   period, at most the packet size;
6. the TD buffers readied once through `xhci_dma_prep`.

## The sound's way

The audio service's hook gives a start (1) with the rate and the
destinations, samples (2) and a stop (3). `usb_audio_hook` plays a
start of the speakers at 48 kHz stereo and puts the samples into
`usb_audio_ring` (256 KiB) by position; a ring run over skips to half a
ring behind. `usb_audio_pump`, from `usb_poll`, keeps 160 TDs queued
(160 ms at full speed) while a stream plays or sound is left, each from
the ring or silence, in 256 buffers so that no buffer is refilled while
the controller still reads it. Until 1.17.2 it kept 32: `usb_poll` runs
in the first core's main loop, which waits for the domain `desk` while
another core draws a program's frame, and on the Pi the queue ran dry
during TamX Invaders, so the sound came unclear (clear with F12, when
nothing drew). The pump counts how often it found the queue empty and
the longest wait between two pumps while sound flows; `snd` names both. `kernel_audio_can` names the speakers when HD Audio or a card
is present; with both the sound goes to both.

## Tests

- `uac_test`: QEMU's descriptors read into the choice; 44.1 kHz alone
  and mono do not count, a continuous range and a list of two rates do.
- `snd-test`: a start with `usb-audio` (run-qemu.sh's one-shot file
  `usbaudio` adds it on an xHCI controller of its own), the boot line
  and `snd`, and the tone played through it.
- The seed's setup block with `TAMXOS_TIMEZONE`.
- `xhci_test` (1.17.2): the isochronous ring of 256 TRBs with its Link
  TRB, at most 248 TDs, a second slot kept out, the ring back with its
  slot; since 1.17.3 IOC on every 8th TD, an event that completes the
  TDs up to its TRB, a missed one counted, an underrun that empties the
  count, and the event ring of 256; `snd-test` reads the queue's runs
  dry and longest wait.

## On the real Pi 400

```
usb: audio 1532:050f on xhci0 port 1.2, 48000 Hz stereo
snd: usb audio 1532:050f 48000 Hz stereo, played 1545600 bytes, missed 3
```

With 1.17.1 and 32 TDs queued, `snd` after a game of TamX Invaders on
the Pi said `missed 654` of about 41000 TDs.

`programs/tone.tmxl` sent 1545600 bytes in 8 s, 3 TDs missed at the
start.
