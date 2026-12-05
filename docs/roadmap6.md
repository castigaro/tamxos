# Roadmap 6 – sound, the screen and the connector

[roadmap5.md](roadmap5.md) ends with version 0.60.0. TamXOs has a
hypervisor of its own, a Debian guest with disk, network, vsock and
shared memory, the IOMMU that hands a real device to a guest, the GTX
1650 run there by NVIDIA's driver, a language model and videos with
sound through the connector, and its desktop on the phone. This
roadmap gathers what roadmap 5 left open and what the days after it
showed: the videos' sound that breaks up on the phone, the guest's
console on the monitor and TamXOs' desktop back on it, a sound driver
of TamXOs' own, video with seeking and more than one at a time, longer
requests to the guest, and the connector's types. The last is this
roadmap's research question, as the memory space `guest@` was roadmap
5's; the others are what daily use asks for.

The facts this starts from (2026-11-10): three rounds after 0.60.0
went back whole with PR #177, since on the user's phone they brought no
better sound and a worse picture. The diff then showed that only the
third of them touched the page and the tiles, so the first two came
back the same day (M68); what the third found stays here:

- 0.61.0 (PR #173) gave every guest minimal ACPI tables – RSDP, RSDT,
  FACS, FADT, an empty DSDT and a MADT at `0xE0000`, the PM1 blocks at
  the ports `0x600` and `0x604`, `acpi=noirq` appended to the command
  line (ADR 0098) – with which the linux
  guest booted on `tamxos-next` with `ACPI: Interpreter enabled` and
  no ACPI error, and the native viewer played the videos' sound through
  winmm's `waveOut`.
- PR #174 brought the gpu guest's console onto the Lenovo's monitor:
  busybox's `insmod` ignores `<module>.<parameter>` words on the
  kernel's command line, so the image's `/init` has to hand each module
  its words, and the guest reads both connectors of the card as
  disconnected, so `video=HDMI-A-1:1920x1080@60e` on the gpu set's line
  forces the HDMI port on; `nvidia-drmdrmfb` appeared in `/proc/fb` and
  the guest's log lines on the monitor.
- 0.61.1 (PR #175) tried to steady the phone's sound. A screen
  recording from the phone on WLAN showed about 80 ms of sound and
  100 ms of silence in turn; mono at half the rate, 600 ms ahead in
  pieces of at least 100 ms, tiles held back while sound waits
  unacknowledged on the socket, and a page that starts 0.6 s behind
  made it worse on the phone, while Edge's phone emulation with the
  CPU slowed twelve times played without a gap. The cause is not
  known, and the emulation is no test for it.

## M67 – Sound on the phone (dropped)

Dropped on 2026-11-28 by the user: the system serves as it is.

Since 0.60.0 a video's sound reaches the browser in pieces over the
WebSocket beside the tiles and breaks up on the phone, while the test
tone plays whole in the emulation. The round measures before it
changes anything.

- The measurement first: the page logs when each piece arrived, how
  far ahead it was scheduled and every gap the audio context ran into,
  and the kernel counts what waits on the viewer's socket; both read on
  the user's phone over WLAN, with the picture playing and with it
  paused, and beside them in the emulation.
- The fix from the cause: the WLAN's jitter asks for a buffer that
  starts late once and never tries to catch up; the tiles crowding the
  sound ask for sound before tiles, or for a connection of its own;
  the browser throttling the page or suspending the audio context asks
  for handling on the page. Whichever it is, 0.61.1 showed that
  guessing all three at once helps nothing.
- The picture stays as in 0.60.0; the tiles' timing changes only with a
  measurement that names the tiles as the cause.

Test: on the user's phone over WLAN before the merge; the emulation
and `desktop-test` check only that nothing else broke.

State of the round: the measurement is built (0.62.0, ADR 0099,
`docs/kernel/m67-design.md`). Reading the code gave the suspect: tiles
and sound share one output buffer of 16 KiB per viewer, which the tiles
refill every round, so a piece of sound enters only when 4 KiB are free
and the socket drains; on a slow link that is a burst now and then,
and the page restarts 120 ms ahead after every dry run, which fits
80 ms of sound and 100 ms of silence in turn. `viewers` in the shell
counts per viewer what was sent and what waited for room, and how many
bytes the phone has not acknowledged; the page's `stats` button shows
the sound's rate, lead, gaps and dry runs and the tiles' rate over the
picture. Nothing in the sound's timing changed. The user's measurement
on the phone decides the fix.

## M68 – The guest's console on the monitor, version 0.61.0 (reached)

Since M63 the monitor goes dark when the gpu guest takes the card,
since NVIDIA's `nvidia_modeset` needs `video`, which needs `wmi`, and
both need ACPI tables the guest has none of. 0.61.0 and PR #174 showed
the way; this round takes it again as a round of its own.

- The ACPI tables of 0.61.0 for every guest (RSDP, RSDT, FACS, FADT, an
  empty DSDT, a MADT naming the local APIC; `acpi=noirq` keeps Linux
  from asking them for interrupt routing, the MP table and the 8259s
  stay as they are). ADR 0098 returns.
- The gpu image's `/init` hands each module its words from the command
  line, and the gpu set's line forces the HDMI port on; why the guest
  reads both connectors as disconnected is looked at once the console
  shows.
- `vm start gpu` on the Lenovo ends with the guest's console on the
  monitor while the guest owns the card; the `linux` set boots as
  before.

Test: `vm-linux-test` and `guest-test` on `tamxos-next` with the tables
in the guest's `dmesg`; the console on the Lenovo's monitor, which the
user watches.

Reached on 2026-11-10 by restoring 0.61.2, the tree of PR #173 and PR
#174 (ADR 0098, `docs/kernel/m66-design.md`): the return to 0.60.0
had taken them back with the phone's sound change, though neither
touches the page or the tiles. The console on the Lenovo's monitor was
seen by the user with PR #174; the tests are the ones those rounds ran
on `tamxos-next`.

## M69 – The desktop back on the monitor, version 0.66.0 and 0.67.0 (reached)

The third way of M63's screen question: while the guest owns the card,
the monitor shows TamXOs' desktop again. Since 0.50.0 the desktop goes
on in memory for the viewers once the screen is released; this round
brings that picture to the card through the guest.

- TamXOs gives the gpu guest the released screen as a share: the pages
  `fb_release` draws into, mapped read-only, with a header like the
  video ring's (size, BGRA, a counter per change and the changed
  rectangle) in front of them.
- A viewer in the guest, beside `tamxd` on the DRM device of M68's
  console, puts the share onto the card's framebuffer at the monitor's
  rate; `tamxd` starts it when TamXOs asks (a word of `vm start` or in
  `/vm/<name>/start`).
- Keyboard and mouse stay TamXOs' own through PS/2 and USB; the guest
  only shows. The web desktop and the native viewer go on as before.
- `screen` names the state (`released to a guest`, `shown by guest
  <id>`); when the guest ends the monitor stays dark until a reboot, as
  today.

Test: on the Lenovo, since no emulator has the card: the user sees the
desktop on the monitor, moves a window and types into it; on
`tamxos-next` the share's side with QEMU's VGA handed over, in
`pass-test`.

Reached on 2026-11-10 (ADR 0103, `docs/kernel/m69-design.md`): when
the display goes to a guest, `kernel/virt/screenshare.tmxl` asks the
guest's daemon for a region of the shared memory with a `desktop`
request, copies the tiles of the released screen that changed into it
and counts a generation up, and the daemon's viewer puts the changed
rectangle onto the guest's framebuffer (`/dev/fb0`: NVIDIA's on the
Lenovo, QEMU's VGA through `bochs` on `tamxos-next`), centred, and
acknowledges it; `screen` says `shown by guest <id> (<n> frames)`. The
keyboard and the mouse stay TamXOs' own. `pass-test` 5b sees the
desktop arrive on `tamxos-next`; the monitor of the Lenovo is the
user's to watch.

0.67.0 (ADR 0104), after the user's first look at the monitor: the
desktop is at one place at a time. While a browser or viewer has it,
the monitor shows the login screen, drawn by the desktop's own painters
onto the device surface and published to the guest's viewer from there;
a login at the monitor logs the viewers out, a viewer's login locks the
console, and the last viewer's leave takes a phone's shape with it. A
phone's shape no longer lands in a region of the device's size: the
share job asks for a region of the new size. The HD audio driver asks
the codec's first command again when it got no answer (the Lenovo's
codec), and the player's end line names where the sound went.

## M70 – A sound driver of TamXOs' own, version 0.65.0 (reached)

The Lenovo's speakers hang on the PCH's HD Audio controller, which
0.60.0 hands to the gpu guest so that the guest's ALSA plays the
videos' sound. A driver of TamXOs' own keeps the controller at home,
plays what the audio service of 0.60.0 carries, and gives the guest its
two devices back.

- `kernel/snd/hda.tmxl`: the controller's CORB and RIRB, one output
  stream over a buffer descriptor list, the codec's widgets walked from
  the output converter to the pin of the speakers, 48 kHz stereo 16
  bit, the format of the video ring's sound; polled like the disk and
  network drivers, MSI where it has one.
- The service `audio` plays on the speakers beside the viewers;
  `sound=lenovo` in `programs/video/` goes to the driver instead of
  the guest's ALSA, and the HD Audio controller stays off the gpu set's
  `pci` words.
- `snd` in the shell: controller, codec, the stream's state and the
  volume; `/etc/volume` keeps the level.

Test: QEMU's `intel-hda` with `hda-output` on `tamxos-next` (a file
`/data/hda` for one start) for the driver's path and the service, in
`guest-test` with `test:<n>`'s tone; the speakers on the Lenovo.

Reached on 2026-11-10 (ADR 0102, `docs/kernel/m70-design.md`):
`kernel/snd/hda.tmxl` drives the HD Audio controller the boot finds,
polled from the main loop: the codec's output path from its function
group to a speaker, line out or headphone pin and the converter behind
it, stream 1 at 48 kHz stereo over a cyclic buffer of 128 KiB filled
about 300 ms ahead of the link position; the audio service answers
which destinations play (the viewers, the speakers or both, asked for
in the start), the player's `sound=lenovo` takes the speakers when
TamXOs has them and the guest's ALSA otherwise, and a guest may still
take the controller, which the driver releases and reclaims like the
NVMe. `snd` shows it; `scripts/snd-test.ps1` plays the test tone
through QEMU's controller on `tamxos-next`; the Lenovo's speakers,
with the HD Audio controller left out of the gpu set's `pci` words,
are the user's to try. Left out: a volume setting and rates other
than 48 kHz stereo.

## M71 – Video with seeking and more than one at a time, version 0.64.0 (reached)

- Seeking: a seek ends the stream and opens one at the new position
  (`video <w> <h> [sound …] [from <seconds>] <source>`, ffmpeg's `-ss`);
  the program knows its position from the frames it has shown and the
  rate, so the arrows jump 10 s and the status line shows the time.
- More than one at a time per guest: the daemon lays the rings out at
  offsets in the share and names the offset in the first text frame,
  so two players, or the video list beside a player, share the guest's
  share; the sound region goes with its ring.
- Larger than 1280x720: the program takes up to 1920x1080 (`shm 32`
  for four slots, `shm 64` for eight) and shows a picture that does not
  fit its window scaled, without floats.
- A keep-alive while ffmpeg starts: a text frame every 5 s before the
  first picture as during playback, so a slow start on a big file is
  told from a hung one and the first frame's 120 s can shrink.

Test: `guest-test` with `test:<n>` on `tamxos-next` for the rings'
layout, a seek and two streams at once; two course videos side by side
and a seek in one on the Lenovo.

Reached on 2026-11-10 (ADR 0101, `docs/kernel/m71-design.md`): the
daemon serves each connection in a child and hands every video a
region of the share from the parent's table, the player asks for four
pictures and names the region's offset from the first text frame,
Left, Right, PageUp and PageDown seek by opening the stream again at
the new position (`from <seconds>`, ffmpeg's `-ss`; `from=<seconds>`
as an argument), pictures go up to 1920x1080, and a `wait` frame
before ffprobe keeps a slow start alive. On `tamxos-next` two players
run at once on the linux guest, one from the second second; two
course videos and a seek on the Lenovo are the user's to try.

## M72 – Longer requests, version 0.63.0 (reached)

A request to the guest's daemon holds 4092 bytes, so the chat cuts its
conversation to fit 4000 and sends each prompt with a shortened
history.

- A request as frames: the first frame names the whole request's size,
  the daemon gathers the frames until it has it, and only then answers;
  `VM_ASK_MAX` stays the frame's size, the request grows to 64 KiB
  (`guest_open` sends the frames one after the other, yielding between
  them).
- The chat keeps its whole conversation (`CH_CAP` grows, `BODY_CAP`
  with it) and shows `ctx` in bytes and messages; a model's context
  window is the only limit left, named by the daemon's `error:` frame.
- Alternatively the history kept in the guest, as a conversation the
  daemon holds under an id: looked at only if the frames do not carry.

Test: host tests of the request path in `shell_test` and `proc_test`;
`guest-test` sends a request of 64 KiB that the daemon echoes back; the
chat on the Lenovo with a long conversation.

Reached on 2026-11-10 (ADR 0100, `docs/kernel/m72-design.md`): the
request goes out in pieces as the vsock connection's 4 KiB buffer
empties, so `VM_ASK_MAX`, the daemon and `lib/guest.tmxl` take 65532
bytes, and the chat keeps 32 KiB of conversation and sends bodies of
32000 bytes; the history stays on TamXOs' side. `shell_test` 264 and
`apps_test` 10 check it on the host, `guest-test` sends a request of
16009 bytes through the rebuilt daemon on `tamxos-next`; the chat with
a long conversation on the Lenovo is the user's to try. Building it
found and fixed an older fault of the vsock model: a packet above
about 3700 bytes never reached the guest, since Linux offers receive
buffers below 4 KiB; a packet is now cut to the buffer it goes into,
and `vm vsock <id>` shows a guest's connections.

## M73 – The connector's types (dropped)

Dropped on 2026-11-28 by the user: the system serves as it is.

The research question of this roadmap. Since M61 the checker knows the
guest's memory as a space of its own: what the host may do with a
guest address, read once, never dereferenced. What the protocol says
is not checked by anything: which messages cross the vsock and the
rings, who writes which field (the video ring's `head` is the guest's,
`tail` TamXOs'), what a frame of length 0 means. The design pages
hold it, and `tamxd.c` has to agree by hand.

- The question: how much of a guest's protocol can a nominal label
  check at compile time – a record whose fields name their writer, so
  a program cannot write a guest's field or read its own twice; a
  message type that names its direction, so a frame is only ever sent
  by the side it belongs to; the daemon's side checked against the
  same declaration.
- The rules go into the checker of both compilers, never into the code
  generator; the video ring, its sound region and the vsock's headers
  are the three call sites a feature needs.
- `programs/video/`, `lib/guest.tmxl` and the device models move onto
  the types with the same bytes and the same behaviour in `guest-test`;
  the design page records what the labels found and what they cost.

Test: host tests of accepted and refused programs in
`seed/src/lang/guest_tests.rs` and `check_test.tmxl`; `guest-test` on
`tamxos-next` and the video on the Lenovo unchanged.

## M74 – Ports into the guest, version 0.68.0 (reached)

A service in the guest reachable from the LAN under TamXOs' own
address: the Ollama server of the gpu set for the home server's Open
WebUI and its cluster gateway, which expect the Lenovo at
port 11434 of its address, as the native Linux node offered it. The guest
keeps no address of its own and stays closed; TamXOs forwards.

- `vm start <name> … forward <port>` (several, `forward none`; also in
  `/vm/<name>/start`, admins only) opens that TCP port on TamXOs; every
  connection becomes a vsock connection to the guest's daemon, which
  relays it to `127.0.0.1:<port>` in the guest (`tcp <port>` as the
  first request); bytes go both ways untouched, so HTTP with keep-alive
  and streamed answers pass.
- Not one port: any port of any guest, four per guest, refused while
  TamXOs or another guest listens on it; `vm` shows `fwd <port> conns
  N`.
- The guest gets more vsock connections (8), since the desktop's
  viewer, the chat and a video take theirs.

Test: `vmfwd_test` with fakes of both sides, `vmargs_test`,
`shell_test`; on `tamxos-next` `guest-test` forwards port 6000 to the
daemon's TCP test mode in the guest and asks it from inside the
container through a mapping QEMU gets over QMP for the test.

Reached on 2026-11-11 (ADR 0105, `docs/kernel/m74-design.md`):
`kernel/virt/vmfwd.tmxl` bridges every connection accepted on a forwarded
port to a vsock connection with the daemon's `tcp <port>` relay, reads
from the client only while the guest keeps up and closes each side
after the other's last bytes; `guest-test` 5c asks the daemon's TCP
test mode through the forward on two connections at once. 0.68.1: the
first core wakes a guest that made no exit for a second and logs its
core's timer state, after a stall of the gpu guest on the Lenovo whose
cause is still open. 0.68.2: the gpu disk's models carry `num_gpu 99`
themselves, since clients through the forward do not send it.

## M75 – The monitor's display through the guest off by default (dropped)

Dropped on 2026-11-28 by the user: the system serves as it is.

M69's display of the desktop through the guest stays, but off by
default: a guest with the card leaves the monitor to its own console,
and the browser, the native viewer and SSH serve the desktop. Only when
every remote way is off at a restart (`/etc/access` names neither
`ssh` nor `web` nor `viewer`) does the display go on by itself after
the restart, so a machine without remote access keeps a monitor. A
word in `/vm/<name>/start` (`monitor on`) asks for it anyway.

Test: `screenshare_test` for the switch, `pass-test` 5b with the word
on, and a start with `/etc/access` at `none` in the container.

## Open questions

- **Bluetooth and wireless cards**: the route of M62 would serve them
  as it serves the HD Audio controller; not needed for now.
- **The monitor after the guest**: nothing brings the card's own
  display back before a reboot once the screen was released; M69 shows
  TamXOs through the guest instead, and the card's return stays open.

## How the rounds run

As in roadmap 5: one milestone is one round and one pull request, with
the ADR and the design page first, the host tests and the scripts on
`tamxos-next`, the tests of the round's tier, the docs in both
languages, then the merge and the Lenovos. Rounds that need the card
end with a live test on the big Lenovo, which the user watches on its
screen. Two rules come from the rounds after 0.60.0: a round changes one
thing, so that a failure takes only that thing back, and a round that
touches what the phone shows or plays is tried on the user's phone
before the merge, since the emulation did not predict it. The tree is
at 0.61.2 again, so the next round that adds features is 0.62.0. The
order is the user's and changes whenever another item matters more.

[roadmap7.md](roadmap7.md) goes on from M76: installing and guests
from the stick.
