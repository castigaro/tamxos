# Guests and the graphics card

TamXOs has a hypervisor of its own since roadmap 5
([roadmap5.md](../roadmap5.md)). It runs a small Linux as a guest, hands
the guest a real device such as the big Lenovo's GeForce GTX 1650, and
lets TamXOs programs use what the vendor's driver in the guest can do:
answer a prompt with a language model, decode a video. The foreign
driver never enters TamXOs; it stays in the guest behind the hypervisor
and the IOMMU. TamXOs brings the small Linux guest `linux`; the set for
the graphics card, GPU, and the programs that use it, Chat and Video,
are packages of the repository `tamxos-apps`, each with a page that
says what it needs and how to install it. This page is the walk
through the system's part, from the guest's files to a device handed
over. The commands themselves are in [shell.md](shell.md) (`vm`, `pci`,
`virt`, `iommu`, `screen`); the design pages
`docs/kernel/m57-design.md` to `m64b-design.md` and the ADRs 0081 to
0092 hold the why.

## What the machine needs

A guest needs VT-x with EPT and unrestricted guests and a second
processor core, since the first core never runs guest code. `virt`
shows what the processor offers (`vmx: yes, ept yes …`), and `vm`
answers `vmx: ready` when guests can run. Handing a device over needs
VT-d as well: `virt` lists the IOMMU units and `iommu` shows them with
their domains. Both Lenovos have it; in the container `tamxos-next`
guests run nested in KVM, and a start with `/data/iommu` gives it an
IOMMU for the tests.

## The guest's files

A guest is started from `/vm/<name>/`: `kernel` (Debian's kernel as a
`bzImage`), `initrd` (a busybox initramfs with the daemon `tamxd` that
answers TamXOs) and `cmdline`, and the optional `disk`. The helper in
`docker/guest/` builds the set `linux` on a machine with Docker:

```
docker build -t tamxos-guest docker/guest
docker run --rm -v /tmp/tamxos-guest:/out tamxos-guest /make-guest.sh
```

The run writes the set into `/tmp/tamxos-guest/`: a kernel with the
drivers for the guest's disk, network card and vsock, the e1000e, NVMe
and HD Audio drivers for devices handed over, the daemon and the
`about` file. Other sets are built the same way from their own folder:
the set GPU of the repository `tamxos-apps` adds NVIDIA's driver,
Ollama and ffmpeg and a disk image. Copy a set with `scp -O` into its
directory on TamXOs:

```
ssh tam@<host> "mkdir vm"
ssh tam@<host> "mkdir vm/linux"
scp -O kernel initrd cmdline tam@<host>:vm/linux/
```

The disk image takes a while over scp (the 2.6 GB took about 17
minutes on the Lenovo). A guest of your own gets a blank disk with `vm
disk <name> <MiB>` (up to 64 GiB); the guest formats it itself, as
`mke2fs /dev/vda` in the busybox shell.

### Guest sets on the stick

Since 0.70.0 a set can travel on the TamXOs stick (M76b). Put the sets
into a folder as `vm\<name>\` with their files, the `about` file that
`make-guest.sh` writes beside them, and anything else you want along,
such as `videos\`, then write the stick with them:

```
pwsh -File scripts\write-stick.ps1 -GuestsFrom D:\tamxos-guests
```

After the image the script makes an exFAT partition `TAMXGUEST` in the
stick's free room and copies the folder onto it. An install from the
stick leaves that partition alone. A system installed from the stick
shows the icon Guests on its desktop: with the stick plugged in, it
lists the sets with their descriptions, checks the graphics card a set
names against this PC's, copies the chosen sets into `/vm/` and writes
their start words with this PC's card (`vm default`), so `vm start
<name>` is all that is left. When it is done or closed, Guests unmounts
the stick, which may then be pulled; a stick mounted by hand is let go
with `umount <name>`. With virtualization off in the BIOS it
says which setting to turn on; the copy works anyway.

The `about` file is plain text, one fact per line:

```
title de Sprachmodelle und Videos auf der Grafikkarte
title en Language models and videos on the graphics card
text de Ollama mit fünf Modellen …
text en Ollama with five models …
ram 4096
needs vtd
gpu 10de:1e00-1fff 10de:2180-21ff
start 4096 pci @gpu pci @gpu-audio shm 32 forward 11434
```

`gpu` names the cards the set fits as vendor and device ids or ranges
of them; `@gpu` and `@gpu-audio` in `start` stand for this PC's card
and its sound function. A set without `gpu` runs on any PC with VT-x.

### A set for a graphics card

A set that drives a graphics card in the guest carries the vendor's
driver and firmware and names the cards it fits in its `about` file.
The set GPU of the repository `tamxos-apps` fits NVIDIA's cards of the
Turing generation (GTX 16xx, RTX 20xx); its page says what to change
for another card. AMD and Intel cards need their own drivers in the
guest; nobody has built such a set yet.

## Starting a guest

```
tamxos:/# vm start linux
started 8 vm linux
tamxos:/# vm output 8
…
TamXOs guest ready
~ #
tamxos:/# vm send 8 uname -a
tamxos:/# vm output 8 200
~ # uname -a
Linux (none) 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC … x86_64 GNU/Linux
~ #
tamxos:/# vm stop 8
stopped 8
```

`vm start <name> [<MiB>]` starts the kernel of `/vm/<name>/` with that
much memory (256 MiB by default, 64 to 16384; beyond 3 GiB the guest's
RAM continues at 4 GiB). The guest is a process of your user: `ps` shows
it as `vm <name>` on a core beyond the first, `kill <id>` ends it like
`vm stop <id>`. Its serial console goes into a ring that `vm output
<id> [<bytes>]` shows; `vm send <id> <text>` types a line into it, and
`vm console <id>` follows it live until Ctrl+]. Linux boots to the
busybox prompt in about ten seconds and idles in `hlt`, so an idle
guest costs no processor time (`ps` shows `halt`).

Every Linux guest has a disk (`/vm/<name>/disk` when it exists, as
`/dev/vda`), a network card with a MAC of `02:54:58:…` that reaches the
network TamXOs is on (the guest does its own DHCP: `udhcpc -i eth0 -n
-q`), a vsock for the connector, and a shared memory of 4 MiB by
default. `vm` lists each guest with all of it:

```
tamxos:/# vm
vmx: ready
guest 0 pid 8 running  linux exits 4183 irq 912 disk 64M blk 310/42 net 02:54:58:12:34:57 rx 812 tx 455 vsock 0 rx 24 tx 18 shm 4M id 513 262668K con 21345
```

`vm start … shm <MiB>` sets the shared memory to 1, 2, 4, 8, 16, 32 or
64 MiB; a video of 1280x720 needs `shm 8` or more (see below). Up to
four guests run at a time.

A set that always starts the same way keeps its words (M65): `vm
default <name> <words>` writes everything that would follow the name,
the memory, the devices and the share, into `/vm/<name>/start`, and
`vm start <name>` takes them from there. A word named on the line wins
over the file's: `vm start gpu 2048` changes the memory alone, `vm
start gpu pci none` starts the set without its devices. `vm default
<name>` shows the words, `vm default <name> none` forgets them.

```
tamxos:/# vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32
/vm/gpu/start: 4096 pci 01:00.0 pci 01:00.1 shm 32
tamxos:/# vm start gpu
started 1 vm gpu
```

## A port into the guest

A service in the guest can answer under TamXOs' own address (M74,
[shell.md](shell.md#vm-hello--start-name-mib-pci-bdfnone-shm-mib-forward-portnone-default-name-wordsnone--stop-id--output-id-bytes--send-id-text--console-id--disk-name-mib--ask-id-text--stream-id-request--vsock-id)):
`forward <port>` among the start words opens that TCP port on TamXOs
while the guest runs, and every connection goes through the guest's
daemon to the same port at the guest's `127.0.0.1`, bytes both ways
untouched. The guest keeps no address of its own and stays closed to
the LAN; TamXOs listens, so a port TamXOs uses itself refuses the
start (`vm: port <n> is taken`). The gpu set's Ollama, which listens
at the guest's localhost on 11434, becomes port 11434 of the
Lenovo's own address for the home server's Open WebUI and its
cluster gateway, as the native Linux node offered it:

```
tamxos:/# vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32 forward 11434
/vm/gpu/start: 4096 pci 01:00.0 pci 01:00.1 shm 32 forward 11434
tamxos:/# vm start gpu
started 1 vm gpu
tamxos:/# vm
guest 0 pid 1 halt     linux … shm 32M id 256 fwd 11434 conns 2 pci 01:00.0,01:00.1 …
```

Up to four ports per guest, admins only; the forwards end with the
guest, and a client connecting before the daemon is up is closed
again. The daemon's answer stays whatever the service sends, so HTTP
with keep-alive and streamed answers pass.

## Talking to the guest: the connector

The daemon `tamxd` in the guest listens on the vsock. `vm ask <id>
<text>` sends one request and prints the answer; programs do the same
through `lib/guest.tmxl` (`programs/ask.tmxl` shows how):

```
tamxos:/# vm ask 7 uname
Linux (none) 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC … x86_64 GNU/Linux
tamxos:/# vm ask 7 run free -m
              total        used        free      shared  buff/cache   available
Mem:            231          30         188           0          12         195
```

The daemon knows `uname`, `date`, `run <command>` (the command's output,
up to 60000 bytes, within 2 s), `sum` and `fill` on the shared memory,
and the stream requests `stream <n> <ms>`, `http <METHOD> <port>
<path>`, `video <w> <h> [sound <s>] [from <seconds>] [region
<bytes>] <source>` and, for the kernel, `desktop <w> <h> [region
<bytes>]` (M69). A stream keeps the connection
open and sends frames as it has them, which `vm stream <id> <request>`
prints line by line until the end; the first frame may take up to two
minutes (a model loading), later ones 30 s. Since 0.64.0 the daemon
serves every connection in a child of its own, so a `vm ask` answers
while a stream runs; before that it served one connection at a time
and the second asker got `vm: timeout`. Requests hold up to 65532 bytes
(since 0.63.0; 4092 before), frames up to 64 KiB.

## Handing a device over

`pci` lists every PCI device with its owner: `tamxos` for one of
TamXOs' drivers, `free`, or `guest <n>`. `vm start <name> [<MiB>] pci
<bdf>` hands a free device to the guest, up to three per guest (two
before 0.60.0): the guest
finds it on its own PCI bus and drives it with its own driver, its DMA
goes through the IOMMU with the guest's page tables, its interrupts
reach the guest as MSI. When the guest ends the device is reset and
free again. The device must be `free`, with one exception: an NVMe
controller of TamXOs whose disks hold neither the root nor a mount lets
go while the guest runs and comes back afterwards (`disks` leaves its
namespace out meanwhile).

```
tamxos:/# pci
00:1f.3 8086:a2f0 class 04/03 free
01:00.0 10de:1f82 class 03/00 tamxos
01:00.1 10de:10fa class 04/03 free
tamxos:/# vm start gpu 4096 pci 01:00.0 pci 01:00.1
started 1 vm gpu
tamxos:/# iommu
unit 0 at 0xfed90000 translation on, caching mode no, domains: host pass-through 23 devices, guest 0 01:00.0 01:00.1
faults: none
```

The display adapter TamXOs draws on may go too (0.50.0): TamXOs then
releases its screen, the desktop goes on in memory, the web desktop and
the native viewer keep showing it (`screen` ends with `released to a
guest`). Since 0.61.0 the guest has ACPI tables, so NVIDIA's DRM modules
load and the gpu set's guest has the monitor; since M69 its daemon
shows TamXOs' desktop on it again (`screen` adds `shown by guest
<id>`), or the login screen while a browser has the desktop (0.67.0,
[desktop.md](desktop.md#one-place-at-a-time)); after the guest a reboot
of TamXOs brings TamXOs' own picture back.

## The graphics card: a model and a video

On the big Lenovo the set GPU of the repository `tamxos-apps` starts
with the card, its audio function and the model server Ollama on its
disk; its daemon relays the `http` request to Ollama on port 11434, and
`vm stream` prints the answer as it streams:

```
tamxos:/# vm start gpu 4096 pci 01:00.0 pci 01:00.1 shm 32
started 1 vm gpu
tamxos:/# vm stream 1 http GET 11434 /api/tags
200
{"models":[{"name":"qwen2.5:0.5b", …}]}
vm: stream ended, 2 frames
```

The programs Chat and Video of that repository use a guest the same
way: Chat streams a model's answers into a window, and Video asks the
daemon's `video` request for the pictures of a source, which the guest
decodes on the card and writes into a ring in the shared memory, and
takes them out at the video's frame rate. One picture of 1280x720
takes 3.5 MiB, so the guest needs `shm 8` for two of them and `shm 32`
for nine. Their pages say how to install them.

## When something does not work

- `vm: no vt-x with ept and unrestricted guests` or `vm: no core for
  guests`: see "What the machine needs"; `virt` tells what is missing.
- `vm: no kernel at /vm/<name>/kernel`: the set is not uploaded, or
  under another name; `ls /vm`.
- `vm: no such device`, `vm: device <bdf> in use by tamxos`, `vm: no
  iommu for the device`, `vm: device <bdf> has no msi`: see `pci` and
  `iommu`; only a free device with MSI (or without an interrupt pin)
  and under an IOMMU unit goes over.
- `vm: timeout` on `vm ask`: the daemon is busy with a stream (a video,
  a chat answer), or the command took more than 2 s; use `vm send` and
  `vm output` for long commands.
- The monitor is dark after a guest took the graphics card: the
  guest's daemon is not up yet, or the set's image is from before
  0.66.0 (`screen` says `waiting for guest <id>'s daemon` or `not shown
  by guest`); after the guest a reboot brings the picture back.
- A guest that stops answering while `vm` shows it `running`: since
  0.68.1 TamXOs wakes a guest that made no exit for a second, `vm`
  then shows ` woken <n>` and the boot log (`bootlog`) a line `vm:
  guest <id> made no exit for 1 s on cpu<n>, woken` with the core's
  timer state after it; please keep those lines. `vm stop <id>` and a
  new `vm start` end such a guest by hand.
- `log <id>` of a guest names what the hypervisor does not know yet
  (`vm: unknown msr …`), `vm output` the guest's own messages; a guest
  that ends as `fault` says why in its log.
