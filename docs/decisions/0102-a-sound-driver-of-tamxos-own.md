# ADR 0102 – A sound driver of TamXOs' own

Status: accepted (0.65.0)

## Context

Since 0.60.0 a video's sound reaches the Lenovo's speakers only through
a guest: the HD Audio controller is handed to the gpu guest and its
ALSA plays. That ties the speakers to a running guest with the
controller in its set, and roadmap 5 left a driver of TamXOs' own as an
open question. The controller (Intel HD Audio, class 4 subclass 3) is a
plain PCI device with a documented register file and a codec protocol,
and QEMU emulates one (`intel-hda` with the `hda-output` codec), so it
can be driven from scratch and tested in the container.

## Decision

- **A polled driver without a domain.** `kernel/snd/hda.tmxl` claims
  the first HD Audio controller the PCI scan found, resets it, finds
  the codec, runs CORB and RIRB over a DMA area of its own and polls
  from the main loop; no interrupt, since the main loop runs every
  millisecond and the buffer holds 680 ms.
- **One output path, found generically.** The codec's audio function
  group is walked for pin complexes; the best output pin (a speaker,
  else a line out, else headphones, with a connection) is followed
  through its connection lists to an audio output converter, selectors
  pointed and mixer inputs unmuted on the way. Power on, the output
  amplifiers at their 0 dB step, the pin enabled for output with EAPD,
  the converter on stream 1 at 48 kHz 16-bit stereo. That path serves
  QEMU's codec and the Lenovo's Realtek alike; a codec without such a
  pin leaves the driver without an output, named in the boot log.
- **A cyclic buffer filled ahead of the link position.** Eight BDL
  entries of 16 KiB form a buffer of 128 KiB; the poll reads LPIB,
  counts what the link played and fills up to 57344 bytes (about
  300 ms) ahead from the ring the audio service feeds, silence when the
  ring is empty. The video program sends its sound 300 ms ahead of its
  picture clock, so the picture and the sound meet.
- **The audio service names destinations.** A start carries, above the
  channels, the destinations asked for (`PROC_AUDIO_VIEWERS`,
  `PROC_AUDIO_SPEAKERS`; none means the viewers as before) and answers
  the destinations that play; the viewers' hook and the driver both
  hear every start, piece and stop. The player's `sound=lenovo` asks
  the kernel first and takes the speakers when TamXOs has them, the
  guest's ALSA otherwise, so the Lenovo works with the controller on
  either side.
- **A guest may still take the controller.** `vm start … pci 00:1f.3`
  releases the driver (stream stopped, controller in reset) as the NVMe
  is released, and the driver sets the controller up again when the
  guest ends.

## Consequences

- The Lenovo's speakers play without a guest once the HD Audio
  controller leaves the gpu set's `pci` words; with it in the set, the
  guest's ALSA plays as before.
- Left out: a volume setting (the amplifiers stay at 0 dB), rates other
  than 48 kHz stereo (the ring's format), input, and more than one
  controller; a graphics card's HDMI audio is an HD Audio controller
  too, which the driver takes only when the chipset has none.
- `hda_test` runs the driver against a controller model behind the
  register hooks; `scripts/snd-test.ps1` boots `tamxos-next` once with
  QEMU's controller (a file `/data/hda`) and plays the test tone.
