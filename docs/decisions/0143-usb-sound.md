# ADR 0143 – USB sound

Status: accepted (1.17.0)

## Context

ADR 0119 kept sound on x86 for roadmap 8: TamXOs plays through the HD
Audio controller of a PC (`kernel/snd/hda.tmxl`), and the Pi's own
sound, HDMI audio, runs through the VideoCore firmware.

On the real Pi 400 the user plugged in a small USB sound card, Razer
1532:050f, at full speed behind the VL805's hub, and asked for it to
work. It speaks USB Audio Class 1, as QEMU's `usb-audio` (46f4:0002)
does: a control interface with a feature unit, a streaming interface
whose setting 1 carries 48 kHz stereo 16-bit PCM on an isochronous OUT
endpoint of 192 bytes a millisecond, and a HID interface for its
buttons.

## Decision

- Sound comes to the Pi through USB Audio Class as M95, after Ethernet
  (M94), since a Pi with SSH and SFTP is easier to test; the Pi's
  self-build moves to M96. This amends ADR 0119 for sound; the
  hypervisor and the guests stay x86.
- **Isochronous OUT** in the xHCI driver: Configure Endpoint of type 1
  with the interval of the endpoint, its TDs one interval each on one of
  the slot's rings, each TRB of type 5 with Start Isochronous ASAP and
  an interrupt on completion; the driver counts the TDs the controller
  holds and takes each transfer event as one done, a missed or unplayed
  one counted.
- **The audio class** (`kernel/usb/uac.tmxl`): the configuration read
  into the first streaming setting that offers PCM, two channels, two
  bytes at 48 kHz (a discrete list or a continuous range) on an
  isochronous OUT endpoint, with the endpoint's sampling-frequency
  control, the control interface's version and its feature unit.
- **The card** (`kernel/usb/usb.tmxl`): a device with such a setting and
  no keyboard or mouse is of the kind `audio`; its HID buttons stay
  unused. Its setup: SET_INTERFACE, the endpoint opened, SET_CUR of the
  rate where the endpoint takes it, the feature unit's mute off. The
  first card plays; a second is logged and left.
- **The sound's way:** the speakers are the HD Audio controller's or a
  USB card's (`kernel_audio_can`); `usb_audio_hook` puts the audio
  service's 48 kHz stereo into a ring of 256 KiB by position, and
  `usb_audio_pump` in `usb_poll` keeps 32 TDs queued from it, silence
  when it ran dry, while a stream plays or sound is left. TD buffers are
  whole pages readied for DMA (non-cacheable on the Pi).
- `snd` names the card with the bytes played and the TDs missed; `usb`
  shows the kind `audio`.
- `tamxlc sdcard --timezone <zone>` writes `/etc/timezone` into a card's
  setup block, so a new card brings its time zone.
- UAC2 (clock sources) stays out until a card needs it.

## Consequences

- The Pi plays sound through a USB card, and so does a PC beside or
  instead of HD Audio.
- Tests: `uac_test` (the descriptors), `snd-test` with QEMU's
  `usb-audio` from a one-shot file `usbaudio`, and the user's card on
  the Pi.
