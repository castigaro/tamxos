# M70 – A sound driver of TamXOs' own (0.65.0)

The speakers of the Lenovo played only through a guest's ALSA. The
decision is ADR 0102; this page is how the driver is built.

## The controller

`kernel/snd/hda.tmxl` has no domain: the audio service feeds it on the
first core and the main loop polls it there. `hda_init` (after the
disks in `kmain`) takes the first PCI function of class 4, subclass 3,
sets its command register, claims it and calls `hda_setup`; a failure
leaves the function free for a guest, no controller logs `hda: none`.

Register access, the map and the log sit behind hooks (`hda_rd32`,
`hda_wr32`, `hda_rd16`, `hda_wr16`, `hda_rd8`, `hda_wr8`, `hda_map`,
`hda_log`), which `kernel/tests/hda_test.tmxl` points at its controller
model.

`hda_setup` maps BAR0 (16 KiB through the hook `hda_map`), reads GCAP
for the input and output stream counts (the output stream descriptor
is the first after the input ones, at `0x80 + 0x20 × ISS`), resets
the controller through GCTL.CRST, waits for a codec in STATESTS and
takes the lowest, and sets up CORB and RIRB in the first page of
`hda_dma` (a static of 140 KiB, page-aligned at `hda_dma_base`): the
largest size each supports (256, 16 or 2 entries), the read pointers
reset, RINTCNT 1, both running, the RIRB with its response interrupt
control set while the global interrupt enable stays off, since the
controller counts responses up to RINTCNT and goes on only once the
flag in RIRBSTS is cleared (QEMU's model sets the flag only with the
control on). `hda_cmd` puts a command word behind CORBWP, spins until
RIRBWP moves past the driver's read pointer and clears the flag;
`hda_verb` encodes a 12-bit verb with an 8-bit payload, `hda_verb4` a
4-bit verb with a 16-bit payload. Every wait is bounded by `HDA_SPINS`.
A codec fresh from the link reset may let the first command pass (the
Lenovo's does, 0.67.0): `hda_codec_setup` then starts the RIRB afresh
(`hda_rirb_resync`: the DMA engine stopped, RIRBWP reset, the flag
cleared, the engine on, the read pointer at 0, so a late response
cannot shift those after it) and asks for the vendor once more.

## The codec

`hda_codec_setup` reads the root node's vendor and subordinate nodes,
takes the first function group of type 1 (audio) and powers it on,
then ranks every pin complex below it (`hda_pin_rank`: a speaker 3, a
line out 2, headphones 1, nothing for a pin without output or
connection) and follows the best one through `hda_find_path`: the
connection list entries (short or long form), at most four widgets
deep, until an audio output converter; a selector on the way is pointed
at the entry taken, a mixer's input amplifier for it unmuted. Then the
path's widgets are powered, their output amplifiers set to the 0 dB
step of their capabilities, the pin enabled (`0x40`, `0xC0` for
headphones) with EAPD when it has it, and the converter put on stream
1 at the format `0x0011` (48 kHz, 16 bits, two channels). The boot line
names the function, the codec, the pin with its kind and the converter.
Since M99 every output pin is set up this way, not only the best, and a
headphone jack mutes the speaker ([m99-design.md](m99-design.md)).

## The stream

`hda_stream_setup` resets the output stream descriptor, writes a BDL
of eight entries of 16 KiB over the cyclic buffer of 128 KiB behind
the BDL page, CBL, LVI 7, the format, the buffer's address and the
stream number 1 in the control register, not running. `hda_start_stream`
zeroes the buffer and sets RUN; `hda_stop_stream` clears it.

## The sound's way

The audio service (`proc_sys_audio`) takes, above the channels of a
start, the destinations asked for: `PROC_AUDIO_VIEWERS` 0x100 and
`PROC_AUDIO_SPEAKERS` 0x200, neither meaning the viewers; it asks the
hook `proc_audio_can` (kmain: `kernel_audio_can`, the viewers and the
speakers when `hda_present`) which of them play, passes them in the
start to `proc_audio_hook` (kmain: `kernel_audio_hook`, which chains
`remote_audio_hook` and `hda_audio_hook`, since 1.20.0 with the speakers'
samples scaled to the system volume, [m98-design.md](m98-design.md)) and
answers them. The
viewers play unless the start asked for the speakers alone.
`hda_audio_hook` starts the stream for a start that asks for the
speakers at 48 kHz stereo, puts the pieces into a ring of 256 KiB by
position (a ring run over skips to half a ring behind) and stops the
stream for a stop. `hda_poll` reads LPIB, counts what the link played
since the last poll, lets a fill that fell behind catch up, and fills
up to `HDA_AHEAD` (57344 bytes, about 300 ms) ahead in chunks of
4 KiB: from the ring while it has sound, silence otherwise, counted in
`silence` while a program's sound is on. Since M100 silence fills only
up to `HDA_FLOOR` (about 21 ms) and the played bytes are cleared
([m100-design.md](m100-design.md)).

`lib/sys.tmxl` gains `SYS_AUDIO_VIEWERS`, `SYS_AUDIO_SPEAKERS` and
`sys_audio_start_to(rate, channels, dest)`, which answers the
destinations that play; `sys_audio_start` stays the viewers. The
player's `vid_pick_dest` maps its sound word: `browser` to the viewers;
`lenovo` asks for the speakers once, takes them when the kernel has
them (the request then asks the daemon for `ring` sound) and the
guest's ALSA otherwise; `both` the same with the viewers added. It logs
`video: sound to …`.

## A guest's turn

`vm_pass_give` treats the function `hda_owns` as it treats the NVMe:
`hda_release` stops the stream, puts the controller into reset and
marks the driver released; `vm_pass_reclaim` tries `hda_reclaim`
(BARs and command register back, `hda_setup` again) before
`nvme_reclaim`. `snd` says `released to a guest` meanwhile.

## The shell and the container

`snd` (`kernel/shellsnd.tmxl`) prints the controller, the codec and its
path, and the playback with the bytes played, the silence filled, the
bytes waiting and the starts. A file `/data/hda` makes `run-qemu.sh`
add `-device intel-hda` with an `hda-output` codec on a `none`
audiodev for one start (`run-qemu: one-shot hd audio controller`);
QEMU still runs the stream and consumes the buffer.

## Tests

- `kernel/tests/hda_test.tmxl` 11 (0.67.0): the model lets the first
  command after the reset pass (`m_sleepy`), and the setup goes through
  with the vendor and the path after the RIRB started afresh.

- `kernel/tests/hda_test.tmxl`: a controller model behind the hooks
  (registers by offset, the CORB answered into the RIRB by a codec of
  three nodes like QEMU's, LPIB set by the test): the reset, the codec,
  the rings, the verbs seen, the stream descriptor and BDL, silence
  filled ahead at the start, a piece behind the link position, the
  wrap, the stop, refused starts, the release, a codec without an
  output pin.
- `kernel/tests/shell_test.tmxl` 6: 87 help lines with `snd`.
- `scripts/snd-test.ps1` (`tamxos-next`): a start with `/data/hda`,
  the boot line and `snd`, a video of 150 test pictures with
  `sound=lenovo` whose tone the controller plays (played bytes above
  800000, silence below 300000), the plain start without a controller.
- The Lenovo's speakers are the user's to try, with `00:1f.3` left out
  of the gpu set's `pci` words.
