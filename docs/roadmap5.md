# Roadmap 5 – foreign drivers in a guest

[roadmap4.md](roadmap4.md) ends with version 0.40.0, the editor rounds
after it with 0.41.2. TamXOs drives its disks, network cards, USB and
the screen the firmware set up with its own drivers. Everything beyond
that – the GPU's computing and video units, sound chips of every kind,
wireless cards – needs drivers that vendors write for Linux or Windows,
often with signed firmware that only those drivers may load. Writing
them again for TamXOs is out of reach, and loading them into TamXOs
would end "everything from scratch".

This roadmap takes a third way, known in research as a driver domain:
TamXOs gets its own hypervisor and runs a minimal Linux as a guest, to
which it hands a real device, first the big Lenovo's GeForce GTX 1650.
Inside the guest the vendor's driver runs unchanged; TamXOs programs
reach it through a connector, a typed channel between TamXOs and the
guest. The foreign code stays inside the guest, behind the hypervisor
and the IOMMU, and TamXOs itself stays its own (ADR 0081).

What makes this more than a copy of Qubes or Xen is the language: the
boundary between TamXOs and a guest is where hypervisors break, since a
guest can change shared memory while the host reads it. TamXL already
names where a pointer points (`mem@`, `mmio@`, `phys@`); the guest's
memory becomes a space of its own, and the checker decides what the
host may do with it. The research question of roadmap 1 – how much
correctness nominal labels buy for nearly nothing – gets a new field.

The facts this starts from (2026-10-29): the home server's i5-4570 has
VT-x with EPT and allows nested virtualization (`kvm_intel nested=Y`),
so the hypervisor can be built and tested inside `tamxos-next`. The big
Lenovo (M710t) has the GTX 1650 (`10de:1f82`) as its only display
device and an Intel HD Audio controller (`8086:a2f0`); whether it has
VT-d and can switch its Intel graphics on is not known yet. The notes of
2026-10-25 on the GPU (outside the repository) hold what the card needs:
its computing and video units start only with NVIDIA's signed GSP
firmware, which the Linux driver loads.

## M57 – What the machines can, version 0.42.0 (reached)

- `kernel/virt/virt.tmxl`: VT-x, EPT, unrestricted guest and the VMX
  capability MSRs read and logged at boot (`virt: vmx … ept …`).
- ACPI's DMAR table parsed: the IOMMU units, their registers, the
  devices each covers, reserved memory regions (`virt: iommu …`).
- `virt` in the shell lists both; the PCI list names which devices
  could be handed to a guest (their IOMMU group).
- The Lenovo's firmware setup checked for VT-d and the Intel graphics;
  the result goes into this roadmap.

Test: the boot lines on `tamxos-next` (QEMU with `-cpu host` and an
emulated `intel-iommu`) and on both Lenovos.

Reached (ADR 0082, `docs/kernel/m57-design.md`): `virt` and the boot
log name both. `tamxos-next` has VT-x with EPT, VPID and unrestricted
guests, and with `/data/iommu` one unit covering all its devices. The
big Lenovo has the same VT-x features (VMCS of 1024 bytes); once VT-d
was switched on in its firmware it showed one unit for all devices with
interrupt remapping, queued invalidation and pass-through, a reserved
region for the USB controller, and the GTX 1650 with its HDMI audio
behind the root port `00:01.0`. Its firmware also offers the Intel
graphics (IGD) as the display, the first way to try in M63. The mini PC
was switched off and kept out of this round.

## M58 – A hypervisor core, version 0.43.0 (reached)

- VMX on every core that runs a guest (`VMXON` region, a VMCS per
  virtual CPU), both assemblers learn `vmxon`, `vmxoff`, `vmlaunch`,
  `vmresume`, `vmread`, `vmwrite`, `vmptrld`, `vmclear`, `invept`.
- EPT: the guest's physical memory from frames of a new owner `guest`,
  charged like a program's, never swapped.
- VM exits: `CPUID`, `HLT`, port I/O, EPT violations for emulated
  devices, external interrupts; a guest is a schedulable entry like a
  thread, so the scheduler of M52 runs it on a core.
- A first guest: a few hundred bytes that print over an emulated serial
  port and halt.

Test: host tests of the VMCS layout and the EPT tables; a script on
`tamxos-next` (nested) starts the small guest and reads its output.

Reached (ADR 0083, `docs/kernel/m58-design.md`): `vm hello` starts the
first guest on `tamxos-next`, a scheduled entry that a core beyond the
first runs in slices under VMX, with EPT tables over frames of the owner
`guest`; it prints `hello from the guest` over the emulated serial port
into its log, runs `cpuid` and halts as `done 0`, its memory comes
back, and `ps`, `log` and `kill` treat it as a program. The first core
never enters VMX operation, and every slice ends with `vmclear`, so a
guest may move between cores. Left out: an MSR bitmap (every `rdmsr` and
`wrmsr` ends the guest), emulated devices beyond the serial output (an
EPT violation ends the guest), `vm kill` or `vm stop` (`kill <id>`
works), EPT pages beyond 4 KiB, more than one virtual CPU, interrupts
into the guest.

## M59 – A Linux guest boots, versions 0.44.0 and 0.45.0 (reached)

- Direct boot by the Linux boot protocol: `bzImage` and an initramfs
  from TamFS, `boot_params` with the memory map, no firmware in the
  guest.
- The devices a kernel needs to boot: a 16550 serial port, an APIC per
  virtual CPU and an I/O APIC, a timer, minimal ACPI tables (MADT,
  FADT) made by TamXOs.
- `vm start <name>` and `vm stop`, a guest's serial console in a shell
  window.
- The guest image (a small Arch or Debian with the kernel and an
  initramfs) is built in a helper container from `docker/guest/`.

Test: the guest boots to a shell prompt on `tamxos-next`; TamXOs keeps
answering SSH and the desktop while it runs.

M59a reached (0.44.0, ADR 0084, `docs/kernel/m59a-design.md`): `vm
start linux` loads Debian's kernel 6.12 and a busybox initramfs from
`/vm/linux/` by the Linux 32-bit boot protocol, with an MP table and no
firmware; the kernel decompresses, enters long mode, switches to the
x2APIC, which the hypervisor serves through MSR exits, reads its TSC
rate from CPUID, enables its console on the emulated 16550 and reaches
`Run /init as init process` after less than 1.5 s of guest time, with SSH
answering throughout. `vm output` shows the guest's console, `vm stop`
ends a guest, the helper in `docker/guest/` builds the image, and
`scripts/vm-linux-test.ps1` checks it on `tamxos-next`. M59b still
owes interrupts into the guest (a `hlt` still ends it, so it ends as
`done 0` there, and user space stalls after the FIFO), the timer, the
serial input and `vm console` in a shell window, ACPI tables (MADT,
FADT) instead of `noapic`, and the guest up to a shell prompt.

M59b reached (0.45.0, ADR 0085, `docs/kernel/m59b-design.md`): the
guest boots to the busybox prompt `~ # ` in about 10 s. Interrupts reach it through the
entry interruption field and interrupt-window exiting, from a model of
the local APIC (its timer in one-shot, periodic and TSC-deadline mode
on the TSC, self-IPIs) and of the pair of 8259s in virtual-wire mode
through LINT0; the 16550 raises its receive and transmitter interrupts,
so user space's output flows; a `hlt` with interrupts on is a wait
(`halt` in `ps`, 0% CPU), which the first core ends when the guest's
timer is due or input arrived; the CMOS clock tells the wall clock.
`vm send <id> <text>` types a line into the guest, `vm console <id>`
shows its console in the shell until Ctrl+], and the guest answers
`uname -a`, `date` and `cat /proc/interrupts`; `scripts/vm-linux-test.ps1`
checks it on `tamxos-next`. The ACPI tables (MADT, FADT) stay
deferred: the MP table and `noapic` carry the guest without an I/O
APIC, and M60's virtio devices come over PCI with MSI-X, which needs
neither; they come when a guest needs them.

## M60 – virtio for the guest, versions 0.46.0 and 0.47.0 (reached)

- A PCI host bridge for the guest and the device side of virtio:
  `virtio-blk` (a disk image on TamFS), `virtio-net` (through TamXOs'
  network stack), `virtio-console`.
- The guest's disk persists; its network reaches the LAN through
  TamXOs.

Test: the guest installs a package over the network, writes its disk
and finds the files after a restart.

M60 runs in two rounds like M59: M60a (0.46.0) brings the PCI bus,
`virtio-blk` and `virtio-console`, M60b (0.47.0) `virtio-net`.

M60a reached (0.46.0, ADR 0086, `docs/kernel/m60a-design.md`): the
guest finds a host bridge and its virtio devices through PCI
configuration mechanism 1 without ACPI tables. The devices speak the
legacy virtio-pci interface over port I/O, so no instruction needs
decoding; each one's MSI-X table is a page of guest memory that the
hypervisor reads when the device fires, with INTx on the 8259s as the
fallback. `vm disk <name> <MiB>` makes a sparse image
`/vm/<name>/disk` on TamFS, which `vm start` attaches as `/dev/vda`;
its requests run inside the notify exit on the guest's core with the
rights of the guest's owner. The guest formats the disk, mounts it,
writes a file and finds it again after `vm stop` and a new `vm start`;
`/dev/hvc0` writes into the guest's console ring beside the serial
port, `/proc/interrupts` names the virtio devices, and
`scripts/vm-linux-test.ps1` checks it on `tamxos-next`.

M60b reached (0.47.0, ADR 0087, `docs/kernel/m60b-design.md`): the
guest has a virtio-net card `eth0` with a MAC address of its own,
bridged onto TamXOs' network card: its frames leave unchanged, and the
frames for its MAC, with every broadcast and multicast, reach it
through a ring per guest that the network pump fills and the device
model drains, waking a halted guest. The card is promiscuous while a
guest runs, through a new operation of the driver contract (the
control queue of virtio-net, RCTL of the e1000 and the igb,
AcceptAllPhys of the Realtek), and `net` shows it. The guest does its
own DHCP with busybox's `udhcpc`, fetches the Release file of trixie
and Debian's `hello` package from `deb.debian.org` onto its disk,
unpacks it there and runs it, and finds it again after `vm stop` and
a new `vm start`; `scripts/vm-linux-test.ps1` checks it on
`tamxos-next`. M63 is next.

## M61 – The connector, version 0.48.0 (reached)

- `virtio-vsock` for messages and shared memory for bulk data between
  TamXOs and the guest.
- The guest's memory is a space of its own in TamXL (`guest@T`): the
  checker allows copying out of it and reading a value once, never
  using a guest pointer or reading the same place twice, so the classic
  double-fetch bug is a compile error. The design is the round's first
  question; its rules go into the checker, not the code generator.
- `lib/guest.tmxl`: a program asks a service in the guest and gets an
  answer or a precise refusal; a small daemon in the guest image answers.

Test: host tests of the new checks (accepted and refused programs); a
program on `tamxos-next` asks the guest and gets answers under load.

## M62 – Handing devices over, version 0.49.0 (reached)

- The IOMMU of M57 set up: page tables per guest, the guest's frames
  mapped for the device's DMA, interrupt remapping so that the device's
  MSIs reach the guest's virtual CPU.
- A device leaves TamXOs (its driver stops, `pci` names the guest) and
  comes back when the guest ends.
- First with a network card inside QEMU's emulated IOMMU on
  `tamxos-next`, then on the Lenovo.

Test: a script hands an `e1000e` to the guest, whose own Linux driver
then carries traffic; after the guest ends TamXOs' driver takes it
back.

## M63 – The GTX 1650 in the guest, version 0.50.0 (reached)

- The card handed to the guest on the big Lenovo; NVIDIA's Linux driver
  and its GSP firmware load inside the guest, `nvidia-smi` answers
  through the connector.
- The screen: the card is TamXOs' only display. The round tries, in
  this order, the Lenovo's Intel graphics, TamXOs without a screen of
  its own (SSH and the viewers), and the guest showing TamXOs' frames
  that TamXOs draws into shared memory. Which one stays is decided by
  what works, and a better idea is welcome.

Test: live on the Lenovo, since no emulator has this card.

State of the round: the screen took the second way. The Lenovo's
firmware runs one video device; with the Intel graphics selected it
switches the card's slot off, so the first way is closed on this
firmware and the setting stays on Auto with the card as the boot
display. `kmain` now claims only the display function whose BAR holds
the firmware's framebuffer, and `vm start` may name it: TamXOs then
copies its picture into RAM and releases the card, the desktop goes on
there for the web desktop and the native viewer, the monitor is meant
to show the guest's console through NVIDIA's DRM driver (its modules
still need ACPI tables in the guest, so it stays dark for now), and the
local screen stays dark until a reboot. The hand-over learned what the card needs: a
window from `0xC0000000` to `0xE0000000` with BARs placed largest first
for its 256 MiB BAR, a shadow of its expansion ROM taken at attach for
the video BIOS, and a host vector per device beside its audio function.
A second guest image `gpu` carries NVIDIA's open kernel module 550 with
the Turing GSP firmware and `nvidia-smi`. Reached on 2026-11-07:
`nvidia-smi` through the connector names the GTX 1650 with 4096 MiB in
two starts in a row, once the hypervisor honored the guest's PAT (the
GSP's DMA self-check had read a page the guest mapped uncached).
`scripts/pass-test.ps1`
checks the release with QEMU's VGA and the ROM under SeaBIOS on
`tamxos-next`; design page `docs/kernel/m63-design.md`, ADR 0090.

Reached for M64a on 2026-11-07: on the Lenovo `llm.tmxl` and `vm stream`
get `qwen2.5:0.5b`'s answers from the card through the connector,
token by token; design page `docs/kernel/m64a-design.md`, ADR 0091.

## M64 – First uses, versions 0.51.0 and 0.52.0 (reached)

- Language models: a TamXOs program sends a prompt through the
  connector to a model server in the guest and shows the answer as it
  comes.
- Video: the guest decodes with the card's video unit, frames come
  back through shared memory into a TamXOs window; with that the course
  videos play inside TamXOs.

Test: both on the Lenovo; the parts without the card on `tamxos-next`.

M64 runs in two rounds like M59: M64a (0.51.0) brings the language
models, M64b (0.52.0) the video.

State of the round: M64a is built (ADR 0091,
`docs/kernel/m64a-design.md`). The connector learned streams: one vsock
connection to the guest's daemon stays open, the request goes out as
one frame, the daemon answers with frames as it has them and ends with
a frame of length 0; the first frame may take 120 s, while a model
loads, later ones 30 s each. Programs reach streams through the
services 54 to 57 (`guest_open`, `guest_read`, `guest_close`, and
`guest_find`, a guest by its name) and `lib/guest.tmxl` with
`guest_http`; the shell prints one with `vm stream <id> <request>`. The
daemon's `http` command relays a request to a port in the guest and
sends the status and each line of the response's body as frames, so
the kernel knows nothing of HTTP or JSON. The gpu image gained `libcuda`
and the PTX compiler of the driver 550, and a disk image `/vm/gpu/disk`
with Ollama v0.40.15 and the model `qwen2.5:0.5b`, which the guest's
`/init` mounts and starts. Guests grow to 16 GiB, their RAM beyond
3 GiB continuing at 4 GiB, and disks to 64 GiB. `programs/llm.tmxl`
writes a streamed answer into its log, `programs/chat/` shows it in a
window. On `tamxos-next` `guest-test` checks the stream path with the
daemon's test command `stream <n> <ms>`, a program reading a stream,
and `llm.tmxl` finding the guest by its name; the model itself and a
guest above 3 GiB run only on the Lenovo, whose result the session
adds.

State of the round: M64b is built (ADR 0092,
`docs/kernel/m64b-design.md`). The pictures do not fit a stream's
frames, so they go through a ring in the guest's shared memory: a
header in the first page (size, BGRA format, frame rate, slots, `head`
written by the guest, `tail` written by TamXOs) and up to 64 slots of
one picture each. `vm start` takes the share's size as the word `shm
<MiB>`, a power of two from 1 to 64 so that BAR2 fits it exactly. The
daemon's request `video <w> <h> <source>` runs ffmpeg with `-hwaccel
cuda` when the card is there, else in software, scales to the size
asked for and fills the ring, while the stream carries only short text
frames: the first with size, rate and slots, `at <frame>` every 5 s
against the stream's idle limit, `end <frames>` or the error last;
`test:<n>` makes test pictures without ffmpeg. The gpu disk image
gained ffmpeg and ffprobe from Debian, the initramfs the driver's
`libnvcuvid`. `programs/video/` checks the ring's header once against
the share's real size, takes each due picture out with one copy at the
video's frame rate, drops the late ones, and shows them in a window
with a status line, or plays blind over SSH. On `tamxos-next`
`guest-test` plays 60 test pictures in about two seconds; the card's
decoding and a course video run only on the Lenovo, whose result the
session adds.

Reached for M64b on 2026-11-08: on the Lenovo the first course video
plays through the card into `programs/video/` (`video 1280x720 30/1
17797 9 cuda`, a 60 s clip with 1801 shown and 0 dropped); design page
`docs/kernel/m64b-design.md`, ADR 0092. Roadmap 5 is complete.

With M64b roadmap 5 is complete; the user guide's
[guests.md](guide/guests.md) walks through all of it. TamXOs got a
hypervisor of its own, from the first guest's few bytes to a Debian kernel with a shell,
virtio disk, network, vsock and shared memory, the IOMMU that hands a
real device to a guest, the GTX 1650 run there by NVIDIA's driver, and
two uses of it through the connector: a language model and video.
What the open questions below leave is for roadmap 6
([roadmap6.md](roadmap6.md)): sound, the guest's console on the
monitor and the ACPI tables it needs, the connector's types, longer
requests, and video with seeking and more than one at a time.

## M65 – Comfort, versions 0.54.0 and 0.55.0

A round after the roadmap, from the user's wishes once the guests ran
on the Lenovo: what makes daily use easier, no new feature of the
guests.

- Guest defaults: `vm start gpu` starts the Lenovo's set as the long
  line did, since `/vm/<name>/start` holds the words and `vm default`
  writes them (0.54.0).
- A history that outlives the session: `~/.history` with the last 200
  lines, `history` and `history clear` (0.54.0).
- The clipboard with the browser: text selected with the mouse in a
  shell window and what programs copy reach the browser's clipboard,
  a paste in the browser reaches the window on top (0.54.0).
- The phone: the page opens the phone's keyboard and offers the keys
  it lacks (0.55.0).
- The user's own shortcuts on the desktop, each a command in a new
  shell window (0.55.0).

Reached for 0.54.0 on 2026-11-08: ADR 0094, design page
`docs/kernel/m65-design.md`; the tests of the desktop, the console,
the viewers, the guests and the shell on `tamxos-next`. Reached for
0.55.0 on 2026-11-08: ADR 0095, design page
`docs/kernel/m65b-design.md`; the phone tried by the user.

## M66 – Phone mode, version 0.58.0

A round after the roadmap from the user's wish to use the desktop on
the phone like the phone's own apps. Of two ways, a second desktop of
its own for the phone and a phone mode of the one desktop, the user
chose the phone mode.

- The page on a phone sends its size after the login, and the desktop
  takes the phone's shape in memory; a browser with a mouse or `screen
  phone off` gives it back to the monitor.
- On a phone every window fills the screen; the programs lay
  themselves out for small and turning windows.
- A task list in the bar switches between the windows and ends them,
  on the monitor too.
- The gpu guest's disk carries `qwen2.5:3b` and `llama3.2:3b` beside
  the three models before.

Reached for 0.58.0 on 2026-11-09: ADR 0096, design page
`docs/kernel/m66-design.md`; the desktop's tests on `tamxos-next` and
the page in a phone's emulation. 0.59.0 on 2026-11-09 added the video
list `programs/videos/`, which plays a guest's videos with a tap, and
fixed the staircase of a guest's answer in the shell. 0.60.0 gave the
videos sound in the browser and out of the Lenovo's speakers (ADR
0097), with a third device handed to a guest. 0.61.0 brought the sound
to the native viewer and gave every guest minimal ACPI tables (ADR
0098), so the gpu guest's console reaches the monitor.

## Open questions

- **The screen** (M63): since 0.50.0 TamXOs gives its screen to the
  guest that takes the card and goes on in memory for the viewers, until
  a reboot. What remains is the third way: the guest showing TamXOs'
  frames that TamXOs draws into shared memory, so the monitor shows
  TamXOs' desktop again while the guest owns the card; it builds on the
  guest's console on the card and is left to a later round.
- **Sound**: the HD Audio controller goes to a guest since M62 (0.49.1
  on the Lenovo, the Realtek codec as the guest's sound card); the same
  route would serve Bluetooth and wireless cards. A driver of TamXOs'
  own stays open, and so does the sound of a video (M64b): the course
  videos play without their AAC track. The guest could play it on the
  handed-over controller beside the pictures, or send it back through
  a second ring for a TamXOs driver.
- **Video** (M64b): one video at a time per guest, no seeking, at most
  1280x720 in the program, and no keep-alive while ffmpeg starts.
- **The connector's types**: whether more of a guest's protocol than the
  memory space – message layouts, who may send what – can be checked at
  compile time.
- **Longer requests** (M64a): a request to the guest's daemon holds
  4092 bytes, enough for a prompt but not for a long conversation
  history, so the chat sends each prompt alone. A request as a stream
  of frames, or the history kept in the guest, would lift it.

## How the rounds run

As in roadmap 4: one milestone is one round and one pull request, with
the ADR and the design page first, the host tests and the scripts on
`tamxos-next`, the tests of the round's tier, the docs in both
languages, then the merge and the Lenovos. Rounds that need the card
end with a live test on the big Lenovo, which the user watches on its
screen. The order changes whenever another item matters more.

[roadmap6.md](roadmap6.md) continues with sound, the screen and the
connector.
