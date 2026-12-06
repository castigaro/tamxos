# ADR 0148 – The system volume

Status: accepted (1.20.0)

## Context

TamXOs plays sound through HD Audio (M70) and USB sound cards of the
audio class (M95). `hda.tmxl` sets the output amplifiers of the codec's
path to their 0 dB step once at setup, and `usb.tmxl` only unmutes the
card's feature unit. Programs mix their own voices with gains
(`lib/audio/mix.tmxl`), but nothing set how loud the machine plays as
a whole, and nothing could mute it. The issue castigaro/tamxos#3 asks
for a system volume with mute, set from the desktop and the shell, for
both kinds of device, kept across restarts.

The web desktop and the native viewer play the same sound in the
browser, which has its own volume.

## Decision

- **One gain in software** (`kernel/volume.tmxl`): a level from 0 to
  100 and a mute.
  - `kernel_audio_hook` scales the samples of every piece the speakers
    take (16-bit, little-endian) in pieces of 2 KiB through a buffer
    on the stack.
  - It hands them to the HD Audio hook and to the USB card's hook alike.
  - The viewers get the samples as sent, so the browser's volume stays
    theirs.
  - At full volume without mute the samples pass unscaled, as before.
- **The curve:** the gain is the square of the level's share (100 is
  1, 50 a quarter, 10 a hundredth), so the steps sound about even.
  It is integer arithmetic in 1/65536, since the kernel uses no floating
  point.
- **Kept in `/etc/volume`:** `80` or `80 muted` with a line end, written
  through `etc.tmxl` with the bits 64 on every change and read at boot
  after the disk (`volume_load`, also after an unlock). A missing or
  damaged file leaves 100 without mute.
- **The shell:** `volume [0-100|up|down|mute|unmute]` shows and sets it
  for every user. `up` and `down` move by 10, and `up` also ends the
  mute.
- **The desktop:** a speaker button left of the task list's in the
  status bar, crossed out while muted. It opens the dialog "volume" with
  the level and louder, quieter, mute or unmute, and close; each choice
  brings the dialog back with the new level. The bar's right end grows
  by 16 pixels for it. A minimized window's button whose title no longer
  fits is cut to the room left.
- The hardware amplifiers stay at 0 dB and the card's feature unit stays
  unmuted. One gain in one place reaches every device the same way and
  is tested on the host.

## Consequences

- A quiet level costs resolution: at 10 the samples keep about 9 of
  their 16 bits.
- The tone of `snd-test` plays at volume 30 through both devices, and
  the volume comes back from `/etc/volume` after the restart between
  them.
- `volume_test`, `shell_test` 267 and `desktop_test` 84 cover the gain,
  the samples, the file, the command and the dialog.
