# The shell

Every SSH session and the terminal on the desktop run a shell. It reads
one line at a time, runs it with the rights of the logged-in user and
answers with plain text lines. This page lists every command. Counters,
sizes and block numbers in the examples differ from machine to machine.

## Lines and arguments

- The prompt names the machine ([hostname](#hostname-name--admins)) and
  the working directory and ends with `#` for an admin
  and `$` for anybody else: `tamxos:/# ` is an admin at the root,
  `tamxos:/mnt/linux# ` after `cd /mnt/linux`, `tamxos:~$ ` a user at
  home and `tamxos:~/src$ ` below it. The examples on this page show
  tam, whose home is the root. A line holds up to 256 bytes; further
  bytes are dropped.
- The arrow keys left and right move the cursor in the line, Home and End
  (or Ctrl-A and Ctrl-E) go to its start and end; typing inserts at the
  cursor, Backspace deletes before it and Delete under it. Ctrl-K cuts
  the line behind the cursor, Ctrl-U the whole line. Printable ASCII and
  UTF-8 characters reach the line (M41); the cursor, Backspace and
  Delete take a whole character, and a character the font lacks shows
  as `?`. Other keys are ignored.
- The arrow keys up and down step through the last 200 command lines;
  down past the newest brings back the line being typed. The history
  is yours and outlives the session (M65): every line goes into
  `.history` in your home as you type it, a new session loads the file,
  and `history` lists the lines ([history](#history-clear)). Blank
  lines, a line the same as the last and the commands of `ssh host
  "<command>"` are not kept.
- Tab completes the word being typed: the first word as a command, any
  later one as a path, on TamFS, under `/boot` and under `/mnt` (on FAT
  without case, written as the volume shows it). A directory gets a `/`,
  anything else a space. When several names fit, Tab adds what they
  share, and a second Tab lists them.
- Double quotes keep a path with spaces together:
  `cd "/mnt/win/Users/testuser/Eigene Bilder"`. The quotes themselves go;
  Tab puts a name with a space into quotes by itself.
- Double quotes keep a path with spaces together:
  `cd "/mnt/win/Users/testuser/Eigene Bilder"`. The quotes themselves go;
  Tab puts a name with a space into quotes by itself.
- The first word is the command, the rest of the line its argument with
  the outer spaces removed. Commands with two arguments (`chmod`, `chown`,
  `mv`, `write`, `useradd`) split at the first space.
- Paths are relative to the working directory, or absolute when they start
  with `/`. `~` and `~/…` start at your home, `.` and `..` work as usual
  ([files.md](files.md#paths)).
- Commands marked **admins** answer `<command>: permission denied: for
  admins only` to other users.

General answers:

| Answer | When |
| --- | --- |
| `unknown command: <word>` | the command does not exist |
| `usage: <command> …` | an argument is missing |
| `<command>: <path>: invalid path` | a component of the path is longer than 58 bytes, or the whole path longer than 254 |
| `<command>: <path>: <reason>` | the file system refused, with one of the reasons below |
| `no file system` | TamXOs found no usable disk |
| `not logged in` | the desktop terminal before a login |

The reasons of the file system:

| Reason | Meaning |
| --- | --- |
| `no such file or directory` | the path or a directory on it does not exist |
| `permission denied` | the permission bits do not allow it ([files.md](files.md#permissions)) |
| `already exists` | the new name is taken |
| `directory not empty` | `rmdir` of a directory that still holds entries |
| `no space left` | the disk is full, or a file has reached its size or piece limit |
| `not a directory` | a directory was expected, a file was found |
| `is a directory` | a file was expected, a directory was found |
| `invalid name` | the name is not allowed, or a directory would move into itself |
| `input/output error` | the disk failed |

The path in an error is printed as you typed it.

## General commands

### help [\<command\>]

Without an argument, lists the commands with one line each. With a
command, prints its section of this guide: what it does, its options,
an example and its errors. Every form that starts with the argument is
shown, so `help ls` gives `ls` and `ls -l`, and `help disk` gives `disk`
and `disk check`. A name without a section answers `no help for <name>`.

```
tamxos:/# help
  help [<command>]        list the commands, or show one with its options and examples
  version                 show the kernel version
  uptime                  time since boot
  mem                     memory, the kernel's share and the reserve
  net                     network stack counters and programs' sockets
  netloss [n]             show the TCP loss switch, or drop n per mille (0 = off); admins
  pci                     list the PCI devices
  virt                    what the processor and the IOMMUs offer guests
  iommu [on|off]          the IOMMU units, the devices' domains and the faults; switching translation: admins
  vm [hello | start | stop | output | send | console | disk | ask | stream] the guests of the hypervisor; start <name> [<MiB>] [pci <bdf>] [shm <MiB>] [forward <port>] boots /vm/<name>/kernel with the PCI devices named, a shared memory of that size and the ports forwarded into it, output <id> [<bytes>] shows its console, send <id> [<text>] types a line into it, console <id> follows it until Ctrl+], disk <name> <MiB> makes the image /vm/<name>/disk, ask <id> <text> asks the guest's daemon, stream <id> <request> prints the frames of a stream from it
  echo                    print the rest of the line
  ticks                   timer ticks since boot
  clear                   clear the screen
  whoami                  print the user of this session
  users                   list the users
  useradd <name> [<hash>] add a user with a PBKDF2 hash string or no password; admins
  userdel <name>          remove a user, the home stays; admins
  passwd [<name>]         set a password, read twice without echo; another user's: admins
  pwd                     print the working directory
  cd [<dir>]              change the working directory, the home without an argument
  ls                      list the files under the working directory
  ls <prefix>             list the files whose paths start with the prefix
  ls -l [<dir>]           list a directory: kind, bits, owner, size, name
  mkdir <dir>             create a directory
  rmdir <dir>             remove an empty directory
  chmod <bits> <path>     set the permission bits, two octal digits such as 64
  chown <user> <path>     give a file or directory to a user; admins
  cat                     print a file as text
  rm                      delete a file
  rm -r <dir>             delete every file under a directory
  mv <old> <new>          rename a file or a directory
  write                   replace a file's content with text
  df                      free and used blocks
  /boot                   the EFI system partition for ls, cat, hexdump, write, mkdir, rmdir, rm; changes: admins
  parse <file>            parse a program from the disk with the TamXL front end
  check [--target aarch64] <file> parse and type-check a program from the disk; for aarch64 also generate its code
  build <manifest>        build a disk image from the sources on the disk
  install <image>         copy an image into the boot area for the next boot; admins
  run <file>              run a program from the disk: restricted, faults caught, 10 s limit
  test <file>             run a kernel test from the disk: like run, unrestricted; admins
  hexdump                 first 256 bytes of a file
  reboot                  restart the machine half a second later; admins
  poweroff                turn the machine off half a second later; admins
  keymap [us|de]          show the layout of the local keyboard, or set it; admins
  disk                    volume, journal, free blocks and partitions of the disk; admins
  disk check              check the file system for lost, shared and broken entries; admins
  encrypt                 encrypt the disk in place with a new passphrase; admins
  diskpass                change the passphrase of the encrypted disk; admins
  disks                   list the block devices: name, kind, size, model and state
  usb                     list the USB controllers and devices
  install-disk <dev> [erase] copy TamXOs onto a blank disk, or with erase onto any but the root; admins
  exit                    leave the shell
  logout                  leave the shell and end the desktop session for every viewer
```

### version

```
tamxos:/# version
TamXOs 0.6.0
```

### uptime [-h]

The time since boot in seconds and in timer ticks (100 per second); `-h`
gives hours and minutes, the words the status bar shows.

```
tamxos:/# uptime
up 3605 s (360512 ticks)
tamxos:/# uptime -h
up 1 h 0 min
```

### date

Date and time from the machine's clock in the local time of `timezone`,
with the offset behind it and, for a named zone, its abbreviation. The clock is read as UTC; a PC whose clock
runs in local time shows that time as UTC. Without a usable clock the
answer is `date: the clock shows no date`.

```
tamxos:/# date
2026-10-25 08:12:50 +01:00 CET
```

### timezone [\<zone\>|\<offset\>|-l] – admins

Shows the offset of the local time from UTC and the zone, or sets them:
a zone by its name, such as `Europe/Berlin`, whose offset follows its
daylight saving rule on its own (M38), or a fixed offset `+HH:MM`,
`-HH:MM` or `utc`, from `-14:00` to `+14:00`. TamXOs keeps the name or
the offset in `/etc/timezone` for the next boot. `timezone -l` lists the
zones it knows with their standard offset and abbreviations: the
European ones switch on the last Sundays of March and October at 01:00
UTC, the American ones with daylight saving on the second Sunday of
March and the first of November at 02:00 local time; the others keep
one offset. Zones of the southern hemisphere with daylight saving are
not in the list; give their offset instead. Everybody may look at it;
setting it is for admins.

```
tamxos:/# timezone
timezone +00:00
tamxos:/# timezone Europe/Berlin
timezone +01:00 Europe/Berlin CET
tamxos:/# timezone -l
UTC                  +00:00 UTC
Europe/London        +00:00 GMT/BST
...
```

Errors: `usage: timezone [<zone>|+HH:MM|-HH:MM|utc|-l]` for an unknown
zone or a bad offset.

### screen [\<W\>x\<H\>|auto|phone [\<W\>x\<H\>|off]]

Names the screen's mode and lists the modes the firmware offered (M39),
the one in use marked with `*`, and the mode of the next boot. TamXOs
takes the largest mode with 32-bit pixels up to 4096×2400 (4K since
0.39.0). `screen
1280x720` (admins) chooses another one from the list for the next boot:
it is kept in `/etc/screen` and written into stage 2 in the boot area
and into the loader on the ESP, and every later `install` keeps it;
`screen auto` goes back to the largest. From a width of 1600 pixels
TamXOs draws every pixel as 2×2 (M41), so the desktop has half the size
and twice as large glyphs; the first line names that size and the scale.
After a guest took the display device (see `vm start … pci`), the first
line ends with `, released to a guest`: the desktop is drawn in memory
until the next boot.

`screen phone [<W>x<H>]` (admins, M66) gives the desktop a phone's shape
at once, in memory, 270×560 by default, 200×240 to 2048×1536, as a
phone's browser does when it logs in; the monitor shows the login
screen, every window fills the screen. `screen phone off` puts the
desktop back on the monitor ([desktop.md](desktop.md#on-a-phone)).
`screen` then says `, a phone's in memory`. While a browser or the
native viewer has the desktop (0.67.0,
[desktop.md](desktop.md#one-place-at-a-time)) the first line ends with
`, the login screen shows while 1 viewer has the desktop`.

```
tamxos:/# screen
screen 1920x1200, 32 bits, drawn at 960x600 scale 2
modes 640x480 800x600 1024x768 1280x720 1920x1080 1920x1200*
next boot the largest mode
tamxos:/# screen 1280x720
screen 1280x720 from the next boot: stage 2 loader
tamxos:/# screen phone
screen 270x560, a phone's in memory
tamxos:/# screen phone off
screen 960x600, the device's
```

Errors: `screen: no framebuffer` on a machine without one; `usage:
screen [<W>x<H>|auto], with a mode from the list of screen` for a mode
that was not offered; `usage: screen phone [<W>x<H>|off], 200x240 to
2048x1536` for another size.

### bootmenu [\<seconds\>]

Names the seconds the boot menu of the UEFI loader counts down (since
0.36.0, 5 by default), as the installed loader holds them, and those of
`/etc/bootmenu`. The menu shows only when other systems' loaders are on
the ESP ([dualboot](dualboot.md#the-boot-menu)). `bootmenu 10` (admins,
1 to 60) writes the seconds into the loader on the ESP at once, from the
next boot on, and keeps them in `/etc/bootmenu` for every later
`install`.

```
tamxos:/# bootmenu
bootmenu 5 s in the loader, 5 s at installs
tamxos:/# bootmenu 10
bootmenu 10 s from the next boot
```

Errors: `usage: bootmenu [<seconds>], 1 to 60` for anything else;
`bootmenu: cannot write /etc/bootmenu` without a file system; `bootmenu
10 s at the next install` when there is no loader on the ESP yet.

### swap [on [\<MiB\>]|off]

The swap (M55): whether it is on, its size in `/var/swap` and its
extents, what is in it now, the pages that went out and came back since
it started, pages whose seal failed, disk errors, and whether it stalls;
then the setting of `/etc/swap`. The file is half the RAM, 512 MiB to
8 GiB and never more than a quarter of the free space, set up at boot;
there is none on a removable root, on a live stick or on a volume below
16 GiB. Pages are sealed with a key drawn at each start, so after a
restart nothing in the file can be read. While programs wait more than a
tenth of their time for pages, swap stalls and charges that would need it
are refused.

`swap on 1024` (admins) keeps a size in MiB in `/etc/swap`, which also
works on a volume below 16 GiB, and switches swap on at once; `swap on`
alone goes back to the rule of half the RAM. `swap off` keeps `off` and
switches swap off at once when no page is in it, else from the next boot;
the next boot gives the file's blocks back.

```
tamxos:/# swap
swap: on, 4096 MiB in /var/swap (3 extents), 12 MiB in use
swap: 3104 pages out, 0 back, 0 bad seals, 0 disk errors, not stalled
swap: half the RAM, 512 MiB to 8 GiB, a quarter of the free space at most
```

Errors: `usage: swap [on [<MiB>]|off], 1 to 8192 MiB` for anything else;
`swap: cannot write /etc/swap` without a file system; `swap: none, <why>`
when it cannot start; `swap: off from the next boot, pages are still in
it`.

### ticks

The timer ticks since boot alone.

```
tamxos:/# ticks
360530
```

### mem

The memory (M47): the usable RAM, what is free and the pressure level;
what the kernel holds (its image, the frame table, page tables, other
memory and DMA buffers); the caches (M56a: the file cache beyond its
static megabyte and the screen's RAM copy, which go back at yellow and
return after 30 s of green); what programs hold and may still take, for
plain users and for admins; and the reserve the system keeps for itself
with its parts: a floor from the RAM and the cores, the kernel's peak
learned across boots (kept in `/etc/memhwm`) and the admins' share.

The level is `green` while more than twice the reserve is free, `yellow`
below that, `red` below the reserve (plain users get no more) and
`black` below the kernel's part of it (only the kernel gets memory).
A line `unused` names RAM beyond the frame table, if any.

```
tamxos:/# mem
memory: 2973 MiB usable, 2741 MiB free, level green
kernel: image 93 MiB, frame table 168 KiB, page tables 604 KiB, other 952 KiB, dma 0 KiB
caches: file 15 MiB, screen 2 MiB, given back at yellow
programs: 224 MiB, may take 2655 MiB, 2687 MiB for admins
reserve: 91 MiB (floor 59 MiB, kernel peak 7424 KiB, admins 32 MiB)
```

The caches' frames count as free in the level, since they go back at
once, but not in what programs may take. While programs share memory
(M56b), a line `shares` names how many shares live and the memory they
hold.

With swap on (M55), a last line names its size and what is in it, and
what programs may take counts the free swap too.

### net

The network card, its link and the address with its netmask, gateway and
origin (`dhcp` or `fixed`, the address of QEMU's user network that stays
when no DHCP server answers), then the counters of the network stack
in two lines: frames and packets received, ICMP echo replies, UDP echoes,
TCP segments in and out, retransmissions, dropped transmissions and the
interrupts of the network card; then TCP timeouts, fast retransmissions,
window probes and the largest retransmission timeout; then, since M53c,
the TLS sessions of the web desktop since the boot and the ones that
failed. The card is the
first one TamXOs found: `virtio-net` in the container, or one of the
Intel and Realtek chips of [the network cards](#network-cards). On the
q35 machine virtio-net interrupts through MSI-X and the other cards
through MSI; without either `irq` stays at 0 and the card is served on
every timer tick.

Two more lines help when the network does not come up. `drops` counts
received frames the stack threw away: unicast to another MAC (`not-us`),
multicast (`mcast`), an ethertype other than IPv4 and ARP, a bad length
(`short`), a bad IP header checksum, IP fragments, IP packets for another
host, a bad UDP checksum and UDP for a port nobody listens on. `dhcp`
shows the state of the DHCP client (`off`, `wait-link`, `selecting`,
`requesting`, `bound`, `renewing`, `rebinding`), the messages it sent,
the datagrams that reached port 68, and the offers, ACKs, NAKs and
ignored replies among them. `taps` (M60b) counts the network cards of
running guests that share TamXOs' card and says whether the card was
asked to be promiscuous (`taps 1 promisc on`), which it is while a guest
runs (see `vm`); a virtio card without a control queue cannot do it, and
a log line says so. `loop` (since 1.25.0) counts the packets to the
machine's own address or to 127.0.0.1 that went through the loop queue
and those it dropped when full ([m103-design.md](../kernel/m103-design.md)).
A Realtek card adds a `nic` line with its
good and errored received frames by error flag and the sent descriptors.
An Intel e1000 card adds one too (since 0.33.3): the frames handed to
the card and written back (`tx`, `done`), the card's own counters of
sent (`gptc`, `tpt`), received (`gprc`), broadcast (`bprc`), multicast
(`mprc`) and missed (`mpc`) frames, the transmit head `tdh`, and the
registers `status`, `tctl`, `txdctl`, `manc` and `fwsm`. `done 0` with
`tdh 0` means the card fetches nothing to send.
The boot log shows the same lines after the boot summary, and the first
three DHCP messages of each kind (`net: dhcp discover sent (link up)`,
`net: dhcp offer … from …`, `net: dhcp request sent for … to …`,
`net: dhcp reply ignored: <reason>`).
At the end comes a line for every socket of a program (since 1.25.0,
[programs.md](programs.md)): the process id and name, then `listen`
and the port of a listener, or the peer's address and port and the
state `connecting`, `open`, `peer-closed` or `closed` of a connection.

```
tamxos:/# net
nic virtio-net link up ip 10.0.2.15/24 gateway 10.0.2.2 dhcp
eth rx 51234 ip rx 51200 icmp replies 0 udp echoes 0 tcp rx 48710 tx 50122 retransmits 3 tx drops 0 irq 18342
tcp timeouts 1 fast retransmits 2 probes 0 largest rto 400 ms
tls sessions 14 failed 1
taps 0 promisc off
loop 0 dropped 0
drops not-us 0 mcast 12 other-type 3 short 0 ip-sum 0 frag 0 ip-not-us 0 udp-sum 0 udp-port 1
dhcp bound sent 2 rx 2 offers 1 acks 1 naks 0 ignored 0
program 5 pingpong listen 7300
program 5 pingpong 10.0.2.2:51234 open
```

### access [\<way\> on|off] – admins

Shows which ways in listen (M40): `ssh` (port 22, also `scp` and
`sftp`), `web` (the desktop over HTTP and HTTPS), `viewer` (the native
viewer on 5900) and `echo` (the TCP and UDP echo on 7, for tests).
`access web on` opens one at once and `access web off` closes it;
connections already open stay until they end. The choice is kept in
`/etc/access` and holds across reboots. A stick keeps all closed while
its admin has no password ([stick.md](stick.md)); a system installed
from a stick opens the ways its owner chose at the install
([install-user](#install-user-name-hash-encrypt-ssh-web-viewer-none--admins));
a container set up from a `.env` and a system installed before M40 open
SSH alone. An SSH
session that closes SSH must say `access ssh off force`, since no new
session could come in afterwards. Everybody may look; switching is for
admins. Programs listen on ports from 1024 on by themselves, without a
way here (since 1.25.0); `net` shows their sockets.

```
tamxos:/# access
access ssh on, web off, viewer off, echo off
tamxos:/# access web on
access ssh on, web on, viewer off, echo off
```

Errors: `usage: access [ssh|web|viewer|echo on|off]`; `access: this
session runs over ssh; access ssh off force closes the way in for new
sessions`; `access: cannot write /etc/access`.

### viewers

The connections of the web desktop and the native viewer (M67, ADR
0099), for measuring the sound's way to a phone: a first line with the
viewers logged in, the slots, the tiles and sound pieces sent since the
boot and whether sound plays now; then one line per taken slot with its
number, the transport (`ws`, `raw`, `http`, `page`, `closing`), `tls`
for a connection over HTTPS, the user or `(not logged in)`, and the
counters `tiles` (tiles sent) and `held` (rounds the tiles stopped
because the output buffer had no room), `sound` (pieces sent) and
`held` (rounds a piece waited for room), `skips` (how often a viewer
far behind jumped forward), `behind` (the sound bytes the viewer has
not been sent yet) and `max` (the most it was behind), `queued` (the
bytes on its socket the peer has not acknowledged) and `out` (the bytes
waiting in the output buffer). The page's `stats` button shows the
other end ([login.md](login.md)).

```
tamxos:/# viewers
viewers 1 logged in of 4 slots, tiles 48213 sound pieces 9120 sound on
1 ws tls testuser: tiles 48213 held 310 sound 9120 held 42 skips 0 behind 8192 max 65536 queued 14200 out 6210
```

### snd

TamXOs' own sound device (M70, ADR 0102): the HD Audio controller the
boot claimed with its PCI function and ids, the codec's address and
vendor, a line for each output pin it drives (a speaker, a line out or
headphones) with the converter behind it, the stream and its format,
a headphone or line-out jack that senses a plug with `plugged in` or
`unplugged` and, while a plug is in, `speaker muted for headphones` or
`speaker muted for line out` (M99, M100, ADR 0149, ADR 0151), then the
playback: `running` or `idle`, the bytes played by the controller, the
bytes of silence filled while a program's sound did not keep up, the
bytes a program sent that wait, and the starts (the player's probe of
the speakers counts as one), and once a stream ran its timing: the
lowest lead the sound had over the controller, 0 when it ran dry, and
the longest gap between two looks of the driver, the silence it keeps
ahead, which grows after each time it ran dry, and how often that was. `snd: none` without a controller, `snd: hd audio released to a guest` while a guest has it,
`snd: hd audio failed, see the boot log` when it did not come up.
A USB sound card of the audio class (M95, ADR 0143) comes first, with
its ids, the bytes it played, the isochronous transfers it missed, how
often its queue ran dry and the longest wait between two refills while
sound flowed: `snd: usb audio 1532:050f 48000 Hz stereo, played 1545600
bytes, missed 3, ran dry 0, longest wait 30 ms`.
The speakers are the HD Audio controller's or the USB card's; with both
the sound goes to both.

```
tamxos:/# snd
snd: hd audio 00:1f.3 8086:a2f0 codec 0 vendor 10ec0255
output pin 0x14 (speaker) through 0x02, stream 1 at 48 kHz stereo
output pin 0x21 (headphones, plugged in) through 0x03, stream 1 at 48 kHz stereo
speaker muted for headphones
playback idle, played 11520000 bytes, silence 4096 bytes, waiting 0 bytes, starts 2
timing: lowest lead 62 ms, longest poll gap 9 ms, silence ahead 21 ms, underruns 0
```

### volume [0-100|up|down|mute|unmute]

Shows the system volume of the machine's speakers, or sets it (1.20.0,
ADR 0148): a level from 0 to 100, `up` and `down` ten steps louder or
quieter (`up` also ends the mute), `mute` and `unmute`. The level holds
for everything the speakers play, through HD Audio or a USB sound card;
the web desktop and the native viewer keep the browser's or the
computer's own volume. `/etc/volume` keeps it across restarts, and the
boot log names it (`volume: 80 from /etc/volume`). Every user may set
it; the speaker in the desktop's status bar sets it too.

```
tamxos:/# volume
volume 100
tamxos:/# volume 40
volume 40
tamxos:/# volume mute
volume 40, muted
```

Errors: `usage: volume [0-100|up|down|mute|unmute]` for another word or
a level above 100; `volume: cannot write /etc/volume, the volume holds
until the next restart` without a disk.

### bt [on|off|scan|list|pair [\<address\>]|connect|disconnect|forget|hid \<address\>]

Shows the Bluetooth chip and its start (M125, ADR 0159): on, off or
failed with the step and the reason, the chip's name, maker, versions
and address, the patch of `/boot` it runs, whether the Pi is visible or
connectable, each connected device, the state of `/boot/config.txt`,
and the counts of what arrived. On the Raspberry Pi 400 the chip comes
up at every start unless `/etc/bt` says off; `bt on` starts it again
from its power, `bt off` switches its power off, both for admins, and
`/etc/bt` keeps the choice. A machine without the chip says `bt: no
Bluetooth chip`.

On a PC a USB Bluetooth adapter takes the chip's place (ADR 0163): one
plugged in at the start comes up with it, one plugged in later is taken
when it comes, and one unplugged makes `bt` say `bt: no Bluetooth chip,
the usb adapter was unplugged`. `bt` says `on, ready over USB` and
names the adapter's IDs and release, and for CSR's IDs 0a12:0001
whether it is a CSR chip or a clone under CSR's IDs, with the reason.
Its power stays on: `bt off` resets it, which ends its connections and
makes it invisible, and `bt on` starts it again from that reset. The
counts add `cut off` (packets a USB transfer ended early) and `usb
errors`.

The other words work on devices (ADR 0161); the desktop program
Bluetooth does the same with buttons ([pi.md](pi.md#bluetooth-devices)):

- `bt scan` searches for 10 s and prints each device found with its
  address, kind and name, then how many it found. q or Ctrl+C stops the
  waiting.
- `bt list` prints the paired devices with address, kind, link
  (`connected`, `connecting` or `disconnected`) and name.
- `bt pair` opens the pairing window for two minutes: the Pi is visible,
  and a device may pair from its side. `bt pair <address>` also pairs
  that device, which must be in its pairing mode: it connects, pairs by
  Secure Simple Pairing without a PIN or, for a device without it, with
  the PIN 0000, reads the device's services and opens a HID device's
  channels, and the shell waits until that is done or failed. A device
  paired before is paired anew.
- `bt connect <address>` connects a paired device that waits for
  connections; a game controller connects by itself when its PS button
  is pressed.
- `bt disconnect <address>` ends the connection and keeps the pairing;
  `bt forget <address>` forgets the pairing with its key.
- `bt hid <address>` prints a paired device's report descriptor and its
  last report as hex, 32 bytes to a line, never its key (ADR 0162).

A connected gamepad's line in `bt` names its number for programs, 0 to
3, how its reports are read (`by its report descriptor`, with the
DualShock 4's buttons for Sony's controllers and their clones, or `by
the DualShock 4's layout`) and how many reports were read and not;
programs take it with `sys_pad` ([programs.md](programs.md)).

Every change is for admins. Outside the pairing window the Pi is
connectable only for paired devices, and the chip refuses every other
connection and every pairing. The paired devices with their keys stay
in `/etc/bt-bonds`, which only the system and admins read. An address
is written as `bt scan` and `bt list` show it, six pairs of hex digits
with colons.

```
tamxos:/# bt
bt: on, ready at 3000000 baud
bt: chip BCM43456 37.4MHz Raspberry Pi BT, maker 15 (Broadcom), hci 9 revision 0x0454, lmp 9 subversion 0x6606
bt: address aa:bb:cc:dd:ee:ff
bt: patch /boot/BCM4345C5.hcd loaded, 235 records, revision 0x0000 before
bt: connectable for 1 paired device
bt: 11:22:33:44:55:66 connected, HID up, 1520 reports, gamepad 0 by its report descriptor with the DualShock 4's buttons, 1520 read, 0 not, report descriptor 442 bytes, device 054c:09cc
bt: /boot/config.txt as tamxlc sdcard writes it
bt: events 312, not waited for 0, broken 0, data 0, junk bytes 0, too long 0, lost 0, uart errors 0, not sent 0, flags 0x091
tamxos:/# bt scan
bt: searching for 10 s
11:22:33:44:55:66  gamepad   Wireless Controller
bt: 1 device found
tamxos:/# bt pair 11:22:33:44:55:66
bt: pairing 11:22:33:44:55:66, visible for pairing for 120 s
bt: connected, securing the link
bt: paired
bt: reading its services
bt: opening its HID channels
bt: 11:22:33:44:55:66 paired and connected: Wireless Controller
tamxos:/# bt list
bt: 1 paired device
11:22:33:44:55:66  gamepad   connected     Wireless Controller
tamxos:/# bt hid 11:22:33:44:55:66
bt: report descriptor 442 bytes
bt: 05 01 09 05 a1 01 85 01 09 30 09 31 09 32 09 35 15 00 26 ff 00 75 08 95 04 81 02 09 39 15 00 25
...
bt: last report 11 bytes
bt: a1 01 80 7f 81 80 08 00 00 00 00
```

On a PC with a CSR adapter:

```
tamxos:/# bt
bt: on, ready over USB
bt: chip CSR8510 A10, maker 10, hci 6 revision 0x22bb, lmp 6 subversion 0x22bb
bt: address aa:bb:cc:dd:ee:ff
bt: usb adapter 0a12:0001 release 8891, a CSR chip
bt: not connectable, no device is paired
```

After an update from before 1.30.0, the first start replaces a
`config.txt` that an earlier `tamxlc sdcard` wrote and keeps the old one
as `config.bak`; until the next restart `bt` says `bt: comes after the
next restart`. A `config.txt` changed by hand stays, and `bt` says to
remove `dtoverlay=disable-bt`. Without the patch file the chip runs its
ROM firmware: `bt: patch /boot/BCM4345C5.hcd is not on the card`.

Errors: the usage for another word; `bt: permission denied: for admins
only`; `bt: cannot write /etc/bt, the choice holds until the next
restart` without a disk; `bt: an address is written as
aa:bb:cc:dd:ee:ff, ...`; `bt: ... is not paired`, `is connected`, `is
not connected`; `bt: busy with another search, pairing or connection`;
`bt: 8 devices are paired; forget one first`; a pairing that fails says
why, such as `the device does not answer; is it in pairing mode and not
connected to another machine? (0x04)`.

### cores [fault \<n\>]

Lists the cores (M37): `cpu0`, the first one, which keeps the kernel,
with the share of the last second it gave to programs, and every other
core with its APIC id, whether it is idle, busy with a program, in a
job of the kernel such as a `build` (since M53) or off, its share of the
last second, and how often it was started again. Since
M52 each line ends with the number of entries waiting in that core's run
queue, since M53b followed by the number of file services that
processor ran, since M53c by the times it pumped the network and moved
something, since M53d by the program windows it drew and, on the cores
beside the first, the times it read the keyboard and the mouse, since
0.35.0 by the pages of programs it filled on their first use, and a
last line names the longest a device waited for the kernel
in the last second and the longest a key press waited since `cores` last
showed it. A core that faults in its own code is started again on the
first core's next round, up to twice; after the third fault it stays off
until the next boot, and the boot log names each fault. `cores fault
<n>` (admins) makes core n fault on purpose, for the tests.

```
tamxos:/# cores
cpu0 apic 0 kernel 0% queue 0 files 12 net 2030 desk 185 pages 96
cpu1 apic 1 busy 100% restarts 0 queue 2 files 3144 net 993 desk 77 pages 16384
cpu2 apic 2 idle 0% restarts 1 queue 0 files 2446 net 11 desk 3 pages 512
cpu3 apic 3 idle 0% restarts 0 queue 0 files 0 net 9 desk 0 pages 0
latency 1850 us, keys 120 us
```

Errors: `usage: cores [fault <n>]`; `cores: no such core` for a number
that names no running core.

### netloss [n] – admins

Without an argument, shows the loss switch and the TCP segments it
dropped in each direction. With a number from 0 to 1000, drops that many
segments per mille on purpose, to test transfers under loss; 0 switches it
off.

```
tamxos:/# netloss 50
netloss 50 per mille, dropped in 0 out 0
```

Errors: `usage: netloss <0..1000>` for anything but a number in range.

### bootlog

Prints the boot log that TamXOs keeps in memory: the first 32 KiB of
the boot and the newest 32 KiB after them, with a line `... N bytes
left out ...` where the middle fell out. It works without a disk, when
`/boot/BOOTLOG.TXT` cannot be written; in a desktop window
Shift+PageUp scrolls back through it. Any user may run it.

```
tamxos:/# bootlog
TamXOs 0.33.1 booted
…
usb: no xhci controller
kernel: no root disk
…
```

### pci

One line per PCI device: bus, device and function, vendor and device ID,
class and subclass, and the owner (M62): `tamxos` when one of TamXOs'
drivers holds the device (and for the display adapter whose memory
holds the screen the firmware set up; other display adapters are
`free`), `guest <n>` when the guest in slot n holds it (see
`vm start … pci`), `free` otherwise. `no pci devices` when there is
none. The example is QEMU's q35 machine.

The boot log lists the same devices and says first how the configuration
space is reached: `pci: ecam at 0xb0000000` (PCI Express through the
MCFG table) or `pci: port i/o`. There, devices with a PCI Express
capability end in ` pcie`, and devices with an owner other than `free`
end in ` owner <name>`.

```
tamxos:/# pci
00:00.0 8086:29c0 class 06/00 free
00:01.0 1234:1111 class 03/00 tamxos
00:02.0 1af4:1000 class 02/00 tamxos
00:03.0 1b36:0010 class 01/08 tamxos
00:05.0 8086:10d3 class 02/00 guest 0
…
00:1f.0 8086:2918 class 06/01 free
…
```

### virt

What the processor and the platform offer a hypervisor (M57): VT-x and
whether the firmware left it on, EPT with its page sizes, unrestricted
guests and VPID, the VMCS size; then the IOMMUs from ACPI's DMAR table
with their version and features (`ir` interrupt remapping, `qi` queued
invalidation, pass-through, 4-level tables), the regions the firmware
reserves for devices, and which unit translates each PCI device. Without
VT-x it says `vmx: no`, with VT-x locked off `vmx: off in the firmware`
(the firmware setup can switch it on), without a DMAR table
`iommu: none`. The boot log has the same as `virt:` lines. The example
is `tamxos-next`, nested in KVM and started once with QEMU's Intel
IOMMU.

```
tamxos:/# virt
vmx: yes, ept yes (4-level yes, write-back yes, 2 MiB yes, 1 GiB yes), unrestricted yes, vpid yes
vmcs: 4096 bytes, revision 0x11e57ed0
iommu: 1 units, width 48 bits, interrupt remapping yes
unit 0 at 0xfed90000, version 1.0, ir yes, qi yes, pass-through yes, 4-level yes, scopes 9
00:00.0 8086:29c0 unit 0
00:01.0 1234:1111 unit 0
…
00:1f.3 8086:2930 unit 0
```

### machine

The facts an installer needs, one per line (M76): how the PC started,
its cores and memory, whether VT-x is ready for guests, switched off in
the firmware (its setup can switch it on) or missing, and how many
IOMMU units can hand devices to guests. The stick's installer shows
them on its page about the PC. The firmware line is `uefi`, `bios`, or
on ARM `device tree` (M89a).

```
tamxos:/# machine
firmware: uefi
cores: 4
memory: 3072 MiB
vmx: ready
iommu: none
```

### firmware

The board firmware's view of the machine (1.18.0), on the Raspberry Pi
through its mailbox: the ARM clock as measured and as set of its most,
the temperature, and the throttle flags now and since the start –
under-voltage, the clock capped, throttled, the soft temperature limit.
At 600 MHz instead of 1800 a Pi does everything three times slower;
since 1.18.1 the kernel asks for the most at boot, so a lower clock
means the firmware capped it. On a PC and in QEMU it says
`firmware: no status from this machine's firmware`. Any user may run it.

```
tamxos:/# firmware
arm: 599 MHz measured, 600 of 1800 MHz set
temperature: 61.2 C
throttled now: under-voltage, throttled
since the start: under-voltage, throttled
```

### iommu [on | off]

The IOMMU's DMA remapping (M62): per unit its address, whether
translation is on, whether the unit is in caching mode (QEMU's is), and
its domains: `host` with the number of devices in pass-through, which
reach memory untranslated as before, and one `guest <k>` per guest with
the devices handed to it, whose DMA goes through the guest's own page
tables. Then the faults the units recorded, `faults: none` or one line
each with the reason, the device as `bus:dev.fn`, read or write and
the address. Any user may run it. TamXOs builds the tables at boot
(`iommu: <n> units ready`, or `iommu: none` without a unit that can
pass devices through with 4-level tables) and leaves translation off
until the first device goes to a guest; from then on it stays on. A
PCI function that TamXOs did not find at boot has no entry, so its DMA
is blocked while translation is on. `iommu on` and `iommu off`
(admins) switch translation for every unit, for tests.

```
tamxos:/# iommu
unit 0 at 0xfed90000 translation on, caching mode yes, domains: host pass-through 8 devices, guest 0 00:05.0
faults: none
```

### vm [hello | start \<name\> [\<MiB\>] [pci \<bdf\>|none]… [shm \<MiB\>] [forward \<port\>|none]… | default \<name\> [\<words\>|none] | stop \<id\> | output \<id\> [\<bytes\>] | send \<id\> [\<text\>] | console \<id\> | disk \<name\> \<MiB\> | ask \<id\> \<text\> | stream \<id\> \<request\> | vsock \<id\>]

The guests of the hypervisor (M58, M59a, M59b, M60a, M60b, M61). Without an argument it says
whether the processor can run guests (`vmx: ready`, or `vmx: not
available` without VT-x with EPT and unrestricted guests, which `virt`
shows) and lists every guest with its slot, the id of its process, its
state as `ps` shows it, its kind (`hello` or `linux`), its exits, the
interrupts injected into it, its disk with the requests read and
written when it has one, its network card with its MAC and the frames
received and sent when it has one, its vsock with the connections open
and the packets received and sent and its shared memory with its size
and the share's id when it has them, the PCI devices handed to it as
`pci <bdf>[,<bdf>]` after the shared memory, followed by `rom <KiB>K`
for a device whose expansion ROM the guest reads from a copy, its memory and the bytes
its console received, one line each like `guest 0 pid 7 running  linux
exits 4183 irq 912 disk 64M blk 310/42 net 02:54:58:12:34:57 rx 812 tx
455 vsock 0 rx 24 tx 18 shm 4M id 513 262668K con 21345`, or `no
guests`.

`vm hello` starts the first guest, a few hundred bytes of real-mode
code that print `hello from the guest` over an emulated serial port,
run `cpuid` once and halt: it answers `started <id> vm hello` like
`start`, and `log <id>` holds its line.

`vm start <name> [<MiB>]` starts a Linux kernel in a guest of that many
MiB (256 by default, 64 to 16384) from the directory `/vm/<name>/`:
`kernel` is a `bzImage`, `initrd` an initramfs and `cmdline` the
kernel's command line, the last two optional (without `cmdline` the
line is `console=ttyS0,115200 earlyprintk=serial,ttyS0,115200
noapic`). The files are read with the rights of the shell's user. It
answers `started <id> vm <name>`; the kernel's serial console goes into
a ring of 64 KiB that `vm output <id> [<bytes>]` shows, the last 4096
bytes by default, also after the guest ended until its slot is used
again. A guest's RAM up to 3 GiB lies from address 0; RAM beyond 3 GiB
continues at 4 GiB (M64a), so the window of handed-over devices, the
shared memory and the virtio pages between them stay where they are. `vm stop <id>` ends a guest like `kill` and answers `stopped
<id>`. The guest gets its timer and serial interrupts, so Linux boots
to the busybox prompt `~ # ` in about 10 s. A guest that waits in `hlt` with
interrupts enabled leaves its core: `ps` and `vm` show it as `halt`
with 0% CPU until its timer is due or input arrives. `log <id>` names the MSRs the guest touched that the hypervisor does not
know, as `vm: unknown msr 0x<msr> read` or `write`.

Every guest is a process of the shell's user that runs on a core beyond
the first, so `ps` shows it as `vm hello` or `vm <name>` with its
memory and the core, and `kill <id>` ends it too. Any user may start
one; a guest ends as `done 0` when it halts, as `fault` with the reason
in its log when it does what the hypervisor does not handle yet (a
string instruction, a triple fault, an access to CR3), or as `killed`.
It needs a second core and VT-x with EPT and unrestricted guests; in
the container `tamxos-next` has them nested in KVM.

`vm send <id> [<text>]` types the rest of the line after the id, inner
spaces kept, and a newline into the guest's serial port, as if typed
at its console; without text it sends the newline alone. It prints
nothing; the guest's answer shows in `vm output`. When the 256 bytes of
the port's receive buffer cannot take the line, it answers `vm: input
full` and sends nothing.

`vm console <id>` makes the shell the guest's console: it prints the
last 4096 bytes of the ring, then everything the guest writes, and
every key goes to the guest's serial port as typed, escape sequences
and Ctrl+C included. The shell shows no prompt and echoes nothing; the
guest echoes itself. Ctrl+] leaves with `vm: console closed` and the
prompt; when the guest ends, the console ends with `vm: guest ended`.
Over `ssh host "vm console <id>"` it runs the same way and the session
ends with the console, even after the client's input ended, so a
script can pipe keys and a Ctrl+]. `vm send` and `vm console` reach a
user's own guests, admins every guest.

`vm default <name> [<words>|none]` keeps the words a set is started
with (M65): `vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`
writes them to `/vm/gpu/start` and answers `/vm/gpu/start: 4096 pci
01:00.0 pci 01:00.1 shm 32`, the words in one form; from then on `vm
start gpu` starts the set that way. A word on the line replaces the
file's of its kind: `vm start gpu 2048` takes less memory and the
file's devices and share, `vm start gpu pci none` leaves the devices
out, `vm start gpu shm 8` changes the share alone. `vm default gpu`
shows the file, `vm default gpu none` removes it; a set without one
answers `vm: no defaults for gpu`. The words are checked like a
command line's and refused the same way; a file that does not parse,
written by hand, stops the start with `vm: /vm/gpu/start: unknown
word` or the like. The file is yours, read and written with your
rights.

`forward <port>` (M74, admins) opens that TCP port on TamXOs' own
address while the guest runs and hands every connection to the same
port at `127.0.0.1` in the guest: the guest's daemon relays it to the
service there, bytes both ways untouched, so any protocol passes. Up
to four ports per guest, in `vm start` or in the set's defaults (`vm
default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32 forward 11434` makes
the gpu guest's Ollama port 11434 of the Lenovo's address); `forward
none` on the line leaves a file's ports out. TamXOs' own ports (22,
80, 443, 5900 and 7, whatever `access` says) and a port another guest
forwards refuse the start with `vm: port <n> is taken`. `vm` shows `fwd <port>
conns <n>` per port; the forwards end with the guest
([guests.md](guests.md#a-port-into-the-guest)).

`vm disk <name> <MiB>` makes the disk image `/vm/<name>/disk` of that
many MiB (1 to 65536) with the rights of the shell's user and answers
`disk /vm/<name>/disk: <MiB> MiB`. The image is sparse: it takes blocks
on the disk only where the guest writes. It refuses an image that
exists with `vm: disk exists`; `rm` removes one. `vm start` attaches
`/vm/<name>/disk` by itself when it exists: the guest finds it as the
virtio disk `/dev/vda` on its PCI bus, formats and mounts it like any
disk (`mke2fs -q /dev/vda && mount /dev/vda /mnt`), and finds its files
again after `vm stop` and the next `vm start`. Every Linux guest also has a
virtio console, `/dev/hvc0`, whose output lands in the same ring as the
serial port's, so `echo hi > /dev/hvc0` shows in `vm output`. While
its guest runs, the image is the guest's: nothing on TamXOs should
write it then.

Every Linux guest has a network card too (M60b): a virtio-net card
`eth0` with a MAC of its own, `02:54:58` followed by the last three
bytes of TamXOs' MAC with the last one raised by one plus the guest's
slot. The guest's frames go out through TamXOs' card unchanged, and
what arrives for the guest's MAC, with every broadcast and multicast,
goes to the guest; the guest does its own DHCP (`udhcpc -i eth0`), so
it gets an address of its own from the network's DHCP server (`10.0.2.x`
from QEMU's user network in the container) and reaches the internet
like any machine on that network. While a guest runs, TamXOs' card is
promiscuous, which `net` shows as `promisc on`; it goes back off with
the last guest. TamXOs and its guests on one card reach each other
only through the network outside, if at all.

Every Linux guest has a vsock and shared memory too (M61). The vsock is
a virtio socket device: TamXOs is CID 2, the guest in slot k CID 3 + k.
The guest's initramfs starts the daemon `tamxd`, which listens on vsock
port 5000 and answers one request at a time: `uname` with the line
`uname -a` prints, `date` with the time as `date` prints it, `run
<command>` with the command's output (at most 60000 bytes), `sum
<offset> <len>` with the decimal sum of those bytes of the shared
memory, `fill <offset> <len> <byte>` with `ok` after writing the byte
there; `stream <n> <ms>` (M64a) with the frames `line 1` to `line <n>`,
ms milliseconds apart, the test of a stream; `http <METHOD> <port>
<path>` (M64a) with the status code of that HTTP request to the port in
the guest, then every line of the response's body as a frame, the body
of the request being what follows the request's first line end or, on a
shell line, the path; `video <w> <h> <source>` (M64b) with text frames
while it writes the source's pictures, scaled to w × h, into a ring in
the shared memory: `video <w>x<h> <fps> <total> <slots> <how>` first,
`at <frame>` every 5 s, `end <frames>` last (the program Video of the
repository `tamxos-apps` reads the ring); anything
else with `error: unknown command`. The last three answer with several
frames, so the shell asks them with `vm stream`. `vm ask <id>
<text>` sends the rest of the line as one request to the daemon of the
guest with that id and prints its answer; it waits at most 2 s for the
connection and as long again for the answer. Programs ask the same
through `guest_ask` of `lib/guest.tmxl` (`programs/ask.tmxl` shows
how). `vm stream <id> <request>` (M64a) sends the request the same way
but keeps the connection open and prints every frame the daemon sends
back as a line as it arrives, until a frame of length 0 or the daemon's
close ends it with `vm: stream ended, <n> frames`; it waits up to 120 s
for the first frame and 30 s for each later one (programs: `guest_open`,
`guest_read`, `guest_close`); the request keeps the double quotes the
shell takes out of every other line, so a JSON body reaches the daemon
as typed.

In a guest with the model server Ollama on port 11434, such as the set
GPU of the repository `tamxos-apps`, `vm stream` asks it by hand: `/api/tags` lists
the models, `/api/generate` streams an answer as one JSON line per
frame until `"done":true`.

```
tamxos:/# vm stream 9 http GET 11434 /api/tags
200
{"models":[{"name":"qwen2.5:0.5b","model":"qwen2.5:0.5b",…}]}
vm: stream ended, 2 frames
tamxos:/# vm stream 9 http POST 11434 /api/generate {"model":"qwen2.5:0.5b","prompt":"Say hello to TamXOs.","stream":true}
200
{"model":"qwen2.5:0.5b","created_at":"…","response":"Hello","done":false}
{"model":"qwen2.5:0.5b","created_at":"…","response":",","done":false}
…
{"model":"qwen2.5:0.5b","created_at":"…","response":"","done":true,…}
vm: stream ended, <n> frames
```

The shared memory is a share of 4 MiB by default (see the shares of
`mem`) that the guest sees as BAR2 of a PCI device `1af4:1110`, the ids
of QEMU's ivshmem: the daemon maps it through `resource2` in sysfs, a
program of the guest's user maps it with `sys_share_map` and the id
that `vm` shows or `guest_shm` gives. It goes away with the guest once
no program maps it any more. `vm start <name> … shm <MiB>` (M64b) gives
the guest a share of 1, 2, 4, 8, 16, 32 or 64 MiB instead; the word may
stand anywhere among the `pci` words. Only powers of two, since the BAR
is a power of two and the share then fills it exactly. A video of
1280x720 needs `shm 8` or more. Any other size, a missing one or a second `shm` answers `vm: shm 1, 2,
4, 8, 16, 32 or 64 MiB` and starts nothing.

`vm start <name> [<MiB>] pci <bdf> [pci <bdf>]...` hands up to three PCI
devices to the guest (M62), named as `pci` lists them (`00:1f.3`): the
guest finds each on its own PCI bus and drives it with its own driver,
its registers mapped straight into the guest, its DMA translated by the
IOMMU with the guest's page tables, its interrupts as MSI to the guest.
The device must be `free`; the one exception is an NVMe controller of
TamXOs whose disks hold neither the root nor a mount: its driver lets
go of it, so `disks` lists its namespaces no more while the guest runs,
and takes it back when the guest ends. `pci` names the guest as the
owner meanwhile; when the guest ends, by `vm stop`, `kill` or on its
own, the device is reset where it can be and comes back. It needs a
unit of the IOMMU for the device (`iommu`; in the container a start
with `/data/iommu`), and the device needs an MSI or MSI-X capability,
or no interrupt pin at all (a display adapter, handed over without
interrupts). A device's expansion ROM is copied when the guest gets
it, so the guest's driver reads the video BIOS of a graphics card. A start
that cannot hand a device over starts no guest and says why: `vm: no
such device`, `vm: device <bdf> in use by tamxos` (or `by guest N`),
`vm: no iommu for the device`, `vm: device <bdf> has no msi`, `vm:
device <bdf> cannot be handed over` or `vm: iommu refused the
device`. In the container a start with `/data/passnic` adds an `e1000e`
on a network of its own for this (`scripts/pass-test.ps1` shows how).

`vm start` may also name the display adapter TamXOs draws on (0.50.0),
as on a PC whose only graphics card goes to the guest. TamXOs then
releases its screen: the desktop goes on in memory, the web desktop and
the native viewer keep showing it, the log says `desk: screen released
to a guest, the desktop continues in memory`, and the monitor belongs
to the guest. After the guest the card is `free`, and later guests may
take it without another release; the monitor stays dark until the next
boot, since TamXOs cannot set a mode on the card again. A set for a
graphics card, such as GPU of the repository `tamxos-apps` with
NVIDIA's open driver, puts the guest's text console on the monitor with
words on its `cmdline` such as `console=tty0` and
`video=HDMI-A-1:1920x1080@60e` (since 0.61.0, when every guest gets
ACPI tables and `acpi=noirq` on its line; the guest sees no monitor on
its own, so the port is forced on). On the big Lenovo the card goes
with its audio function, and a share of 32 MiB holds nine pictures of
1280x720: `vm start gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`, or `vm
start gpu` once `vm default gpu 4096 pci 01:00.0 pci 01:00.1 shm 32`
kept the words.

```
tamxos:/# vm
vmx: ready
no guests
tamxos:/# vm hello
started 5 vm hello
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   5 tam      done 0     0%     0K vm hello  cpu2
tamxos:/# log 5
hello from the guest
```

The files of a Linux guest come from the helper in `docker/guest/`,
which builds Debian's kernel and a busybox initramfs
(`scripts/vm-linux-test.ps1` shows how); copied with `scp -O` into
`/vm/linux/`, they start like this:

```
tamxos:/# ls /vm/linux
/vm/linux/cmdline  90
/vm/linux/initrd  2838834
/vm/linux/kernel  12154816
3 files, 6957/15120 blocks
tamxos:/# vm start linux
started 8 vm linux
tamxos:/# vm output 8 142
TamXOs guest ready


BusyBox v1.37.0 (Debian 1:1.37.0-6+b9) built-in shell (ash)
Enter 'help' for a list of built-in commands.

~ #
tamxos:/# vm send 8 uname -a
tamxos:/# vm send 8 date
tamxos:/# vm output 8 176
~ # uname -a
Linux (none) 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC Debian 6.12.113-1 (2026-10-15) x86_64 GNU/Linux
~ # date
Thu Oct 29 20:10:47 UTC 2026
~ #
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   8 tam      halt       0%   256M vm linux  cpu1
tamxos:/# vm
vmx: ready
guest 0 pid 8 halt     linux exits 41885 irq 1620 262668K con 16876
```

`vm output 8 65536` shows the whole boot from `Linux version
6.12.113+deb13-amd64` on.

Errors: `vm: no vt-x with ept and unrestricted guests`; `vm: no core
for guests` on a machine with one core; `vm: too many guests` beyond
four; `vm: too many processes`; `vm: not enough memory`; `vm: no kernel
at /vm/<name>/kernel`; `vm: not a linux kernel`; `vm: kernel too big
for <MiB> MiB`; `vm: no free tap` when the guests' network cards are
all taken; `vm: shm 1, 2, 4, 8, 16, 32 or 64 MiB` for a `shm` word
without one of those sizes; `vm: no such guest` for an id that is no guest or one
that ended, for `vm stop`, `vm send` and `vm console`; `vm: input
full`; `vm: permission denied` for another user's guest; for `vm ask`
`vm: no guest` (no such guest of the user), `vm: no daemon` (the
guest refused or closed the connection), `vm: timeout`, `vm: answer
too big` (a request beyond 65532 bytes or an answer beyond 65536) and
`vm: busy` (every connection of the guest taken), for `vm stream` the
same and `vm: no free stream` (eight streams are open); `usage: vm
[hello | start <name> [<MiB>] [pci <bdf>] [shm <MiB>] [forward <port>] | stop <id> |
output <id> [<bytes>] | send <id> [<text>] | console <id> | disk <name>
<MiB> | ask <id> <text> | stream <id> <request>]` for anything else.

`vm vsock <id>` (0.63.0) lists the guest's four vsock connections for
the connector's diagnosis: the state (`free`, `connecting`, `open`,
`closed`, `refused`), the host's and the guest's port, the bytes
waiting to go out, the packets owed, the bytes sent and acknowledged,
the guest's buffer and its count, and the bytes waiting to be read;
then the packets both ways and the ones dropped.

### echo

Prints the rest of the line.

```
tamxos:/# echo hello   world
hello   world
```

### clear

Clears the screen of the terminal.

### history [clear]

Lists the command lines the shell keeps, oldest first and numbered,
up to 200; `history clear` forgets them. The lines live in `.history`
in your home (mode `60`, yours alone): the shell appends every line it
keeps as you type it, and a new session of yours, over SSH, in a
desktop window or in the editor's pane, loads the file first, so the
arrow keys reach the lines of the last session too. Sessions that run
at the same time each see the lines of the others only at their next
start. Blank lines, a line the same as the last and the one command of
`ssh host "<command>"` are not kept. `history clear` empties the file
too; `rm .history` does the same for the file alone.

```
tamxos:/# history
  1  ls
  2  cat hello.txt
  3  history
```

### shortcut [add \<name\> \<command\> | icon \<name\> [\<file\>] | rm \<name\>]

Your shortcuts on the desktop (M65b,
[desktop.md](desktop.md#windows)): each is an icon after the six fixed
ones (seven on a stick, with the installer), and a double click on it starts the program
when the command is `start <path> [<args>]`, or opens a new shell window that runs the
command otherwise, also when the start fails. `shortcut add <name> <command>` adds one or replaces the one
of that name, `shortcut rm <name>` removes it, `shortcut` alone lists
them as `<name>: <command>`. A name is up to 32 characters, printable
ASCII or Latin-1 such as `ü` and `ß`; with spaces it goes in double
quotes. The command is the rest of the line, double quotes kept, so a
path with a space works; up to 32 shortcuts. They live in
`.shortcuts` in your home, one line each with the name, a tab and the
command (an older line `<name> <command>` without a tab still counts),
and the desktop shows a change at once when you are logged in there;
the icon's label takes two lines of eight characters.

A shortcut can show a picture instead of its first letter (1.1.0):
`shortcut icon <name> <file>` gives it one, `shortcut icon <name>`
takes it away. The picture is a PPM file, `P6` with binary or `P3`
with decimal samples up to 255, of at most 30 × 30 pixels and 16 KiB;
the desktop draws it in the middle of the icon's box. The picture's path is the line's third part, after another
tab; a picture that cannot be read leaves the letter. The desktop's
right button makes, changes and deletes shortcuts in the same file
([desktop.md](desktop.md#windows)).

```
tamxos:/# shortcut add GPU vm start gpu
added GPU: vm start gpu
tamxos:/# shortcut add "Hello world" start /programs/hello.tmxl
added Hello world: start /programs/hello.tmxl
tamxos:/# shortcut
GPU: vm start gpu
Hello world: start /programs/hello.tmxl
tamxos:/# shortcut rm "Hello world"
removed Hello world
tamxos:/# shortcut icon GPU /home/tam/gpu.ppm
GPU: icon /home/tam/gpu.ppm
```

Errors: `shortcut: <name>: a name is up to 32 printable characters`,
`shortcut: <name>: no such shortcut`, `shortcut: at most 32 shortcuts`,
`shortcut: the command is longer than a line`, `shortcut: <file>: no such
file`, `shortcut: <file>: not a PPM picture of up to 30 x 30 pixels`.

### exit

Ends the shell and the SSH session. On the desktop it closes the
shell's window; the session goes on, and Enter or the icon opens a new
one ([desktop.md](desktop.md#windows)).

```
tamxos:/# exit
bye
```

### logout

Over SSH the same as `exit`. On the desktop it ends the session for
everybody: every window closes, every browser and native viewer is
sent back to its login, and the local screen is locked
([desktop.md](desktop.md#the-session)). The power button's menu does
the same.

```
tamxos:/# logout
bye
```

### reboot – admins

Restarts the machine half a second later, so the answer still reaches
your session. TamXOs writes its file system to the disk first. In the
container the restart takes about ten seconds; SSH sessions and desktop
viewers lose their connection and log in again afterwards.

```
tamxos:/# reboot
rebooting
```

Others get `reboot: permission denied: for admins only`.

### poweroff – admins

Turns the machine off half a second later, through ACPI. Like `reboot`,
it writes the file system to the disk first. In the container QEMU ends
and Docker starts it again, so the machine comes back like after a
`reboot`.

```
tamxos:/# poweroff
powering off
```

Others get `poweroff: permission denied: for admins only`.

### keymap [us|de]

Shows or sets the layout of a keyboard attached to the machine itself
([desktop.md](desktop.md#the-local-screen)). SSH, the browser and the
native viewer send characters, so the layout does not matter for them.
Everybody may look at the layout; setting it is for admins. TamXOs keeps
it in `/etc/keymap`; without that file the layout is `de` (since 0.29.1,
`us` before), and the boot log says `keymap: de`.

```
tamxos:/# keymap
keymap de
tamxos:/# keymap us
keymap us
```

| Answer | Reason |
| --- | --- |
| `keymap: permission denied: for admins only` | a user who is not an admin gave an argument |
| `usage: keymap [us\|de]` | the layout is neither `us` nor `de` |
| `keymap: cannot write /etc/keymap` | the disk refused the write |

## Network cards

TamXOs uses the first network card it finds, in this order, and logs it
at boot as `net: nic <name> mac <address> msi` (or `polled` when the
card has no MSI):

| Driver | Chips |
|---|---|
| virtio-net | the container's card |
| e1000 | Intel 8254x (QEMU's `e1000`), 82574L and 82583V (QEMU's `e1000e`), the onboard 82579 (since 0.33.2), I217, I218 and I219 |
| igb | Intel 82575, 82576 (QEMU's `igb`), 82580, I350, I354, I210, I211, and the 2.5 GbE I225 and I226 |
| rtl | Realtek RTL8111/8168 and the 2.5 GbE RTL8125 |

The container tests the three chips QEMU emulates, and a real PC
the Realtek RTL8168G. The other chips are tested against models of
their registers so far; on a real PC they need the board's firmware to
have left the chip's PHY on. A second card is ignored. `net` names the card
and its link in its first line.

## USB devices

TamXOs takes USB keyboards, mice and tablets through every xHCI
controller it finds, up to four, also behind hubs, and notices devices
that are plugged in or pulled while it runs. They work the local
console like the PS/2 keyboard and mouse ([desktop.md](desktop.md)).
The boot log names each controller and device:

```
usb: xhci 1b36:000d ports 8 slots 16 msi
usb: keyboard 0627:0001 on xhci0 port 5
usb: hub 0409:55aa on xhci0 port 7 ports 8
usb: mouse 0627:0001 on xhci0 port 7.1
```

Intel's 7 to 9 series chipsets (Panther, Lynx and Wildcat Point) start
with their ports on the older EHCI controller, which TamXOs does not
drive; the kernel hands them to xHCI first and logs `usb: xhci
8086:8c31 takes the ports from ehci, usb 3 mask 003f, usb 2 mask 3fff`
(since 0.33.1). A USB controller of an older kind (UHCI, OHCI, EHCI)
is named with `without a driver, its devices stay unseen`, and a PC
without any xHCI controller logs `usb: no xhci controller`.

### hostname [\<name\>] – admins

Shows the machine's name or sets it. The name is 1 to 63 letters,
digits and hyphens, not starting or ending with a hyphen; without one
set it is `tamxos`. It stands at the start of the prompt, in the status
bar and on the start screen beside the address, and DHCP hands it to
the router with its next request, so that the router's list of devices
shows it. TamXOs keeps it in `/etc/hostname`. Everybody may look at it;
setting it is for admins.

```
tamxos:/# hostname
tamxos
tamxos:/# hostname lenovo
hostname lenovo
lenovo:/#
```

| Answer | Reason |
| --- | --- |
| `hostname: a name is 1 to 63 letters, digits and hyphens, not starting or ending with a hyphen` | the name has other characters, is too long or starts or ends with `-` |
| `hostname: cannot write /etc/hostname` | the file system is read-only or full |

### usb

Lists the controllers, then the devices with their port (a hub's ports
follow after a dot), kind, vendor and product ID and speed. Any user
may run it.

```
tamxos:/# usb
xhci0 1b36:000d ports 8
xhci0 port 5 keyboard 0627:0001 high
xhci0 port 6 tablet 0627:0001 high
xhci0 port 7 hub 0409:55aa full ports 8
xhci0 port 7.1 mouse 0627:0001 full
```

- The kinds are `keyboard`, `mouse`, `tablet`, `hub`, `audio` (a sound
  card the speakers play through, M95), `bluetooth` (a Bluetooth
  adapter, which `bt` uses, M125) and `device`;
  a `device` (a USB stick, for example) is listed with its class but
  not used.
- The speeds are `low`, `full`, `high`, `super` and `super+`.
- A USB 3 controller numbers its USB 2 ports after its USB 3 ports, so
  a keyboard may sit on port 5 of a controller with four of each.
- Without a controller the answer is `usb: no controller`.
- A keyboard, mouse, tablet, hub or Bluetooth adapter that fails
  several transfers in a row, as some do after a long idle time, rests and is tried again,
  every few seconds at most, until it answers (M46); the line then adds
  `mouse rested 2` and, while it rests, `resting`. Other devices that
  fail show `stopped` until they are plugged in again.

## Users

[users.md](users.md) explains users, roles and passwords.

### whoami

```
tamxos:/# whoami
bob
```

### users

One line per user: name, number, role and home.

```
tamxos:/# users
tam                       1  admin  /
bob                    1000  user   /home/bob
```

### useradd \<name\> [\<hash\>] – admins

Adds a user with the role `user`, the number one above the highest in the
table (at least 1000) and the home `/home/<name>`, which it creates for
the new user with the bits `75`. The optional second argument is a PBKDF2
hash string (`pbkdf2-sha256$<iterations>$<salt>$<hash>`,
[users.md](users.md#passwords)); without it the user has no password and
logs in with a key only until someone runs `passwd`.

```
tamxos:/# useradd bob
added user bob (uid 1000, home /home/bob)
```

Errors:

| Answer | Reason |
| --- | --- |
| `useradd: invalid user name` | not 1 to 16 bytes of `a`–`z`, `0`–`9`, `_` and `-` starting with a letter |
| `useradd: invalid hash` | the second argument is neither `*` nor a valid hash string |
| `useradd: user exists` | the name is taken |
| `useradd: user table full` | `/etc/users` would exceed 16 KiB, or no number is left |
| `useradd: cannot write /etc/users` | the disk refused the write |
| `useradd: /home/bob: <reason>` | the user was added, but its home could not be prepared |

### userdel \<name\> – admins

Removes a user from `/etc/users`. The home and the user's files stay and
keep the user's number as their owner.

```
tamxos:/# userdel bob
removed user bob
```

Errors: `userdel: no such user`, `userdel: tam cannot be deleted`,
`userdel: cannot write /etc/users`.

`useradd` gives the next user one more than the highest number in the
table, so after removing the user with the highest number the next new
user gets the same number – and with it the old files. Remove the old home
or give it to someone else with `chown` first.

### passwd [\<name\>]

Sets a password: your own without an argument, another user's (admins
only) with one. The shell asks twice and shows nothing of what you type.

```
tamxos:/# passwd
new password for bob:
retype new password:
password changed for bob
```

- A password has at least 8 bytes and at most what fits in a line, 256.
  Only printable ASCII characters reach the shell.
- Ctrl-C during the entry cancels it.
- TamXOs stores the hash with a fresh salt and 40000 iterations; computing
  it takes about 0.2 s.

Errors: `passwd: too short, at least 8 bytes`, `passwd: the passwords do
not match`, `passwd: cancelled`, `passwd: no such user`, `passwd:
permission denied: for admins only`, `passwd: cannot write /etc/users`.

## Directories

### pwd

Prints the working directory. A session starts in its home.

```
tamxos:/# pwd
/home/bob
```

### cd [\<dir\>]

Changes the working directory; without an argument back to the home. The
directory must allow you to search it.
Admins can also change into `/boot` and the mounts under `/mnt`; there
relative paths and `ls` without an argument work, while the commands
that need TamFS answer `/boot is not supported here` or `/mnt is not
supported here`.

```
tamxos:/# cd /etc
tamxos:/# pwd
/etc
tamxos:/# cd
tamxos:/# pwd
/home/bob
```

Errors: `cd: <dir>: no such file or directory`, `cd: <dir>: not a
directory`, `cd: <dir>: permission denied`.

### ls [\<prefix\>]

Lists every file below the working directory with its size in bytes, as a
path relative to the working directory, then the number of files and the
free and total blocks of the disk. With a prefix, only the paths that
start with it; a prefix starting with `/` matches full paths. Directories
appear only through the files in them. Files you may not read and
directories you may not list are left out.

```
tamxos:/# ls course/
course/01-first-program.tmxl  109
course/15-hello.tmxl  237
2 files, 14873/15358 blocks
```

### ls -l [\<path\>]

Lists one directory, the working directory without an argument, one entry
per line in the order of the directory: kind (`d` for a directory, `-` for
a file), the permission bits, the owner, the size in bytes and the name;
then the number of entries. For a file it prints its one line.

```
tamxos:/# ls -l
drwxr-x tam                     64 .ssh
-rw-r-- bob                      5 note.txt
2 entries
```

The size of a directory is 64 bytes per slot. The owner of `/etc` and
`/home` is shown as `system`.

Errors: `ls: <path>: no such file or directory`, `ls: <path>: permission
denied` (the directory does not allow reading).

### mkdir \<dir\>

Creates one directory; its parent must exist. The new directory belongs to
you with the bits `75`.

```
tamxos:/# mkdir notes
created directory notes
```

Errors: `mkdir: <dir>: already exists`, `mkdir: <dir>: no such file or
directory` (the parent is missing), `mkdir: <dir>: permission denied` (no
write permission on the parent), `mkdir: <dir>: no space left`.

### rmdir \<dir\>

Removes an empty directory.

```
tamxos:/# rmdir notes
removed directory notes
```

Errors: `rmdir: <dir>: directory not empty`, `rmdir: <dir>: not a
directory`, `rmdir: <dir>: permission denied`, `rmdir: <dir>: no such file
or directory`. The root `/` cannot be removed.

## Files

### cat \<name\>

Prints a file as text. UTF-8 characters stay (M41), other bytes outside
printable ASCII appear as `.`, tabs stay, carriage returns are skipped.
After 64 KiB the output stops with `[truncated]`.

```
tamxos:/# cat note.txt
hello
```

Errors: `cat: <name>: no such file or directory`, `cat: <name>: permission
denied`, `cat: <name>: is a directory`.

### write \<name\> \<text\>

Replaces the content of a file with the rest of the line, without a line
end. A missing file is created, together with missing directories on its
path; without text the file becomes empty.

```
tamxos:/# write note.txt hello
wrote 5 bytes to note.txt
```

Errors: `write: <name>: permission denied`, `write: <name>: is a
directory`, `write: <name>: no space left`.

### append \<name\> \<text\>

Adds the rest of the line and a line end to a file (M89b). A missing
file is created, together with missing directories on its path. Double
quotes stay as typed and leading spaces fall away, so a program can be
written line by line over a terminal without an editor, as on the
serial console of ARM.

```
tamxos:/# append hello.tmxl sys_print("hello\n")
appended 21 bytes to hello.tmxl
```

Errors: those of `write`.

### hexdump \<name\>

The first 256 bytes of a file in hex, 16 per row, each row after its
offset.

```
tamxos:/# hexdump note.txt
0000: 68 65 6c 6c 6f
```

Errors as for `cat`.

### rm \<name\>

Deletes a file. You need write permission on its directory, not on the
file.

```
tamxos:/# rm note.txt
removed note.txt
```

Errors: `rm: <name>: no such file or directory`, `rm: <name>: is a
directory` (use `rmdir` or `rm -r`), `rm: <name>: permission denied`.

### rm -r \<dir\>

Deletes every file and directory below a directory and then the directory
itself, as far as the permissions allow; what it may not delete stays
without a message. It reports the files it deleted.

```
tamxos:/# rm -r course
removed 14 files
```

Errors: `no such directory: <dir>` when the path is not a directory.
`rm -r /` removes nothing.

### mv \<old\> \<new\>

Renames or moves a file or a directory. On TamFS `<new>` is the full new
path and must not exist; missing directories on it are created. `mv a.txt
docs` fails when `docs` exists – write `mv a.txt docs/a.txt`.

Under `/boot` and on a FAT32 or ext4 mount (admins), `mv` works within
the one volume: a directory as `<new>` takes the old name, and on ext4 a
file of the new name is replaced. Between volumes it answers `cannot move
across file systems; use cp and rm`.

```
tamxos:/# mv note.txt notes/first.txt
moved note.txt to notes/first.txt
```

Errors, always with the old name: `mv: <old>: no such file or directory`,
`mv: <old>: already exists` (the new name is taken), `mv: <old>: permission
denied` (no write permission on one of the two directories), `mv: <old>:
invalid name` (a directory into itself), `mv: invalid path`.

### cp [-r] \<src\> \<target\>

Copies a file, or with `-r` a directory with everything below it. Source and target can lie on TamFS, under `/boot` and
under `/mnt`, so `cp` brings files from Debian's partition or a USB
stick onto TamFS and back. When the target is a directory, the file
keeps its name there; an existing target file is replaced.

```
tamxos:/# cp /mnt/debian/home/user/notes.txt ~
copied 16 bytes to /home/tam/notes.txt
tamxos:/# cp /mnt/debian/home/user/data/big.iso /mnt/stick/BIG.ISO
cp: copying 512 MiB
cp: 10 %
…
copied 536870912 bytes to /mnt/stick/BIG.ISO
```

With `-r`, a directory as target gets the source's name inside it, any
other target becomes the copy. Symbolic links and devices are skipped and
counted; a target below the source is refused.

```
tamxos:/# cp -r /mnt/win/Users/testuser/Documents ~
copied 214 files in 9 directories, 48212011 bytes, to /home/tam/Documents
```

- On TamFS the rights of the session's user apply; a target under
  `/boot` or `/mnt` needs an admin.
- The copy runs in steps of 64 KiB, so the network and other sessions
  stay responsive; from 4 MiB on it prints each tenth.
- A copy onto FAT32 or ext4 writes the new file before its directory
  entry: if it fails, the old file stays as it was. A copy onto TamFS
  empties the target first.
- One copy runs at a time.

| Answer | Reason |
| --- | --- |
| `cp: <file>: is a directory; cp copies files` | the source is a directory; use `cp -r` |
| `cp: the target lies inside the source` | `cp -r` into its own tree |
| `cp: <target>: read-only, …` | the target lies on an ext mount that TamXOs does not write; the reason follows |
| `cp: source and target are the same file` | both paths are the same |
| `cp: another copy is running` | another session copies |
| `usage: cp <file> <target>, or cp -r <directory> <target>` | not exactly two arguments |

### chmod \<bits\> \<path\>

Sets the permission bits of a file or directory: two octal digits, the
first for the owner, the second for everybody else; 4 read, 2 write, 1
search ([files.md](files.md#permissions)). Only the owner and admins may.

```
tamxos:/# chmod 60 note.txt
note.txt: rw----
```

Errors: `chmod: <bits>: invalid bits, use two octal digits such as 64`,
`chmod: <path>: permission denied` (not yours), `chmod: <path>: no such
file or directory`.

### chown \<user\> \<path\> – admins

Gives a file or directory to another user.

```
tamxos:/# chown bob /home/bob/report.txt
/home/bob/report.txt: owner bob
```

Errors: `chown: <user>: no such user`, `chown: <path>: no such file or
directory`.

### df

The free and used blocks of 4 KiB in the data area of the disk, the
blocks kept for admins ([disk.md](disk.md#the-admins-share), M56c), and the
size of the block cache with its hits and misses. The cache grows from
1 MiB to a hundredth of the RAM, in powers of two, once the memory has
been green for 30 s, and falls back to 1 MiB at yellow (M56a).

```
tamxos:/# df
14873 of 15358 blocks free, 485 used, 767 kept for admins
cache: 16 MiB, 20311 hits, 912 misses
```

## The EFI system partition /boot

Since M19 the EFI system partition (ESP, FAT32) appears at `/boot`, when
the disk has one ([disk.md](disk.md#partitions-and-the-efi-system-partition)).
It holds the UEFI loader `EFI/BOOT/BOOTX64.EFI`, which `install` puts
there. `ls /` shows `boot/`, and from `/` the relative path `boot/...`
reaches it too.

- `ls`, `ls -l`, `cat`, `hexdump`, `write`, `mkdir`, `rmdir` and `rm`
  work under `/boot`. Everybody may read; `write`, `mkdir`, `rmdir` and
  `rm` there are for admins (`<command>: permission denied: for admins
  only`). FAT has no owners or permission bits.
- A listing of `/boot` shows `name size` or `name/` per entry and ends
  with the entries and the free space of the ESP:

  ```
  tamxos:/# ls /boot/EFI/BOOT
  BOOTX64.EFI 949760
  1 entries, 35347 KiB free
  ```
- Names are long names as Windows keeps them, up to 255 characters,
  with umlauts; a file is found by its long name or its 8.3 alias, both
  without case. A name that fits 8.3 in one case per part, such as
  `hello.txt`, stays one entry and shows as written; any other gets long
  entries and an alias like `LONGNA~1.TXT`. Names with `/ \ : * ? " < >
  |` or ending in a dot or a space fail with `write: <path>: invalid name
  for FAT`.
- Other errors: `no such file or directory`, `is a directory`, `not a
  directory`, `directory not empty`, `no space left`, and `no EFI system
  partition mounted` on a disk without one.
- On a disk that TamXOs shares with another system
  ([dualboot.md](dualboot.md)), the ESP is the other system's: TamXOs
  never formats it, and `write`, `mkdir`, `rmdir` and `rm` work only
  below `/boot/EFI/TamXOs`; elsewhere they answer `permission denied`,
  also for admins. The boot log is `/boot/EFI/TamXOs/BOOTLOG.TXT`.
- `mv`, `chmod`, `chown`, `rm -r`, `parse`, `check`, `build`, `run`
  and `test` work on TamFS only and answer a path under `/boot`
  with `<command>: /boot is not supported here`. `cp` copies files to
  and from `/boot`.
- **Limit:** `scp` and `sftp` do not know `/boot`. An upload to
  `/boot/...` lands in a TamFS directory `boot`, which the ESP hides in
  the shell while it is mounted. Upload to TamFS and use `install` or
  `write` instead.

## The disk

[disk.md](disk.md) explains encryption, the boot prompt, the journal and
the disk devices. `disks` is for every user; the other commands are for
admins, and others get `<command>: permission denied: for admins only`.

### disk – admins

Shows the root disk, the volume, the file system, the journal and the
partitions. An encrypted disk on a GPT:

```
tamxos:/# disk
disk: root vd0 (virtio, 204833 sectors)
volume: encrypted, ChaCha20-Poly1305, PBKDF2-HMAC-SHA256 with 160000 iterations
volume: 15122 blocks, tag table 237 blocks
file system: TamFS 3, 14512 of 15120 blocks free, 756 kept for admins
journal: 256 blocks, 0 transactions replayed at mount
partitions: gpt, disk 204833 sectors
  1 BIOS boot  34-8191
  2 TamFS      8192-131071
  3 EFI system 131072-204799
```

A plain disk without a partition table:

```
tamxos:/# disk
disk: root vd0 (virtio, 131072 sectors)
volume: plain
file system: TamFS 3, 14750 of 15358 blocks free, 767 kept for admins
journal: 256 blocks, 0 transactions replayed at mount
partitions: none (legacy layout)
```

Other lines that can appear:

| Line | Meaning |
| --- | --- |
| `disk: root sd0 (ahci, N sectors)` | the root disk is a SATA disk; `nvme` for an NVMe one. Without a root disk the line is left out |
| `volume: encrypted, locked` | the disk was not unlocked at boot |
| `volume: converting, N % encrypted; encrypt resumes it` | an `encrypt` stopped before the end |
| `file system: none` | no file system is mounted; only the partitions follow |
| `file system: TamFS 2, …` and `journal: none, no space for one` | a TamFS 2 disk that found no room for a journal |
| `partitions: pending, the disk must grow to N sectors for the ESP` | a migrated disk whose ESP lies behind its end ([disk.md](disk.md#partitions-and-the-efi-system-partition)) |

The blocks of `file system` are those of the data area, as in `df`. The
replays count the journal records the last boot wrote again.

Errors: `usage: disk [check]` for any other argument.

### disk check – admins

Compares the bitmap of used blocks with the blocks the files, the
directories and the journal use, and walks every directory. It reports
and repairs nothing.

```
tamxos:/# disk check
disk check: 132 files, 11 directories, 846 of 15120 blocks used
disk check: 0 blocks used but unreferenced, 0 referenced but free, 0 referenced twice, 0 broken directory entries, 0 broken inodes
disk check: clean
```

With faults the last line is `disk check: N faults`, the sum of the five
counts of the second line:

| Count | Meaning |
| --- | --- |
| blocks used but unreferenced | marked used, but nothing uses them: lost space |
| referenced but free | used by a file but marked free: the next write could hand them out twice |
| referenced twice | used by two files, or twice by one |
| broken directory entries | an entry with a bad name or inode, or a file named twice |
| broken inodes | bad fields or extents, or a file no directory names |

Errors: `disk check: cannot read the file system` (a device error, such
as a block that failed authentication), `no file system`.

### encrypt – admins

Encrypts a plain disk in place with a new passphrase, read twice without
echo, and prints a line at every tenth of the conversion.

```
tamxos:/# encrypt
new disk passphrase:
retype new disk passphrase:
encrypt: converting 15122 blocks in place
encrypt: 10 %
encrypt: 20 %
…
encrypt: 90 %
encrypt: 100 %
encrypt: done; the next boot needs the passphrase, typed at the boot prompt or TAMXOS_DISK_PASSPHRASE in the .env
```

- A passphrase has 8 to 128 bytes of printable ASCII. Ctrl-C during the
  entry cancels it.
- Over SSH the command returns to the machine's main loop between steps,
  so other sessions keep working; its own session drops what you type
  until the end. In the desktop terminal the machine does nothing else
  until the conversion ends.
- On a disk whose conversion stopped, `encrypt` asks for nothing and
  answers `encrypt: resuming the conversion` before the progress lines.

| Answer | Reason |
| --- | --- |
| `encrypt: too short, at least 8 bytes` | the passphrase is shorter |
| `encrypt: too long, at most 128 bytes` | the passphrase is longer |
| `encrypt: the passphrases do not match` | the second entry differs |
| `encrypt: cancelled` | Ctrl-C during the entry |
| `encrypt: the disk is already encrypted` | there is nothing to do |
| `encrypt: file system uses the blocks the tag table needs` | a file lies in the last blocks of the disk, which the tag table and the header need |
| `encrypt: area too small` | the disk has room for fewer than 64 blocks |
| `encrypt: device error` | the disk refused a write before the conversion began |
| `encrypt: device error, stopped; encrypt resumes the conversion` | the disk refused a write during the conversion |
| `no file system` | there is nothing mounted to encrypt |

### diskpass – admins

Changes the passphrase of the encrypted disk. It asks for the old one and
for the new one twice, all without echo; the data stays as it is.

```
tamxos:/# diskpass
old disk passphrase:
new disk passphrase:
retype new disk passphrase:
diskpass: passphrase changed; a TAMXOS_DISK_PASSPHRASE in the .env needs the new one too
```

| Answer | Reason |
| --- | --- |
| `diskpass: the disk is not encrypted` | the disk is plain or still locked |
| `diskpass: wrong passphrase, nothing changed` | the old passphrase is wrong |
| `diskpass: volume header was changed, nothing changed` | the header on the disk does not match the key in use |
| `diskpass: no valid volume header, nothing changed` | the header on the disk is damaged |
| `diskpass: device error, nothing changed` | the disk refused the header |
| `diskpass: too short, at least 8 bytes`, `diskpass: too long, at most 128 bytes`, `diskpass: the passphrases do not match`, `diskpass: cancelled` | as for `encrypt` |

### unlock – admins

Unlocks the disk that the boot left locked (M43): it asks for the
passphrase without echo, and the boot goes on, mounting the file system
and reading the users, the keys and `/etc/access`. While the disk is
locked a shell knows only `unlock`, `poweroff`, `help` and `version`
([disk.md](disk.md#unlocking-over-ssh)).

```
tamxos:/# unlock
disk passphrase:
unlocking the disk ...
unlock: the disk is unlocked; the boot goes on
```

| Answer | Reason |
| --- | --- |
| `unlock: wrong passphrase` | the disk stays locked |
| `unlock: the disk is not locked` | the disk is plain or already open |
| `the disk is locked: only unlock and poweroff work until it is unlocked` | any other command before the unlock |

### disks

Lists the block devices, one line each: name, kind, size in sectors and
MiB, model and state. Any user may run it.

```
tamxos:/# disks
vd0 virtio 204833 sectors 100 MiB - root
nvme0 nvme 524288 sectors 256 MiB QEMU NVMe Ctrl blank
sd0 ahci 524288 sectors 256 MiB QEMU HARDDISK tamxos
```

- The names are `vd0` for the virtio disk, `nvme0` … for NVMe
  namespaces and `sd0` … for SATA disks; the kinds are `virtio`, `nvme`
  and `ahci`.
- The model is `-` when the device has none, as the virtio disk.
- The state is `root`, `tamxos`, `gpt`, `mbr`, `blank` or `unknown`
  ([disk.md](disk.md#disks)).
- Without any device the answer is `disks: none`.
- A disk whose controller is handed to a guest (`vm start … pci`, M62)
  is missing while the guest runs and listed again under its old name
  when the guest ended.

### install-disk \<dev\> [erase] – admins

Copies the running TamXOs – boot area, TamFS partition and ESP – onto
another disk and gives it a partition table of its own, so that the
machine boots from it through the BIOS and through UEFI. The target must
be blank; `erase` allows any disk but the root and overwrites it.
[disk.md](disk.md#install-disk-dev-erase) has the safety rules.

From a stick (M52b) it copies everything but the stick's TamFS
partition: the target gets a blank TamFS of that partition's size with
the setup block of its owner, and no stick mode. Without an owner from
[`install-user`](#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)
it first asks for one, as `install-part` does. From an installed system
it still clones the root with its files and users.

```
tamxos:/# install-disk sd0
install-disk: copying 100 MiB to sd0
install-disk: 10 %
install-disk: 20 %
…
install-disk: 100 %
install-disk: sd0 holds TamXOs; it boots from the BIOS and from UEFI
```

- The copy runs in steps; other sessions keep working but answer `busy`
  to every command until it ends, and writes to the root disk fail with
  an input/output error meanwhile.
- When its session closes, the machine finishes the copy and logs the
  outcome on the console.

| Answer | Reason |
| --- | --- |
| `usage: install-disk <dev> [erase]` | no device, or a second word other than `erase` |
| `install-disk: <dev>: no such device` | `disks` does not list it |
| `install-disk: <dev> is the root disk` | the root cannot be the target |
| `install-disk: <dev> is not blank; add erase to overwrite it` | the target holds something |
| `install-disk: <dev> is too small; it needs N sectors` | the target cannot hold the root's partitions and the backup table |
| `install-disk: name the owner first: install-user <name> <hash> [encrypt] [ssh] [web] [viewer]` | from a stick in a one-shot `ssh`, without an owner |
| `cancelled, nothing written` | Enter at the owner's name |
| `install-disk: the root disk has no complete GPT with an ESP` | the root has no partitions, or they are pending |
| `install-disk: a copy is running` | another `install-disk` has not ended |
| `install-disk: cannot sync the file systems` | TamFS or the ESP could not be written out first |
| `install-disk: device error, stopped; the target is not usable until install-disk runs again` | a device refused a read or a write during the copy |

### parts

Lists every disk with its partition table and, per partition, its name,
sectors, size, type and what it holds, then the free gaps of 1 MiB and
more, and on an MBR disk the free primary slots. It only reads.
[dualboot.md](dualboot.md) uses it to plan an install next to another
system.

```
tamxos:/# parts
sd0 ahci 228936 MiB mbr signature 1a2b3c4d
  sd0p1 2048-466862079 227959 MiB linux active ext4 label "" uuid 0f1e…
  sd0p2 466864126-468860927 975 MiB extended
  sd0p5 466864128-468860927 975 MiB swap swap
  free primary slots: 3 4
ub0 usb 1024 MiB root gpt disk 5c0a…
  ub0p1 34-8191 3 MiB bios-boot unknown
  ub0p2 8192-2021375 983 MiB tamfs unknown
  ub0p3 2021376-2095103 36 MiB esp vfat serial 4a3b-2c1d
```

- Partitions are named after their disk with `p` and their number;
  logical partitions start at 5, as Linux counts them.
- The file system is read from the partition's first sectors: `ext4`
  (or `ext3`, `ext2`) with label and UUID, `vfat` with its serial,
  `swap`, `swap hibernated` for a swap that holds a hibernation image,
  `luks`, `lvm`, `xfs`, `btrfs`, `ntfs`, `bitlocker` for a volume
  BitLocker encrypts, `tamxos` for a TamXOs boot area, `empty` or
  `unknown`.
- `root` marks the disk or partition TamXOs runs from.
- A disk whose table does not make sense is shown as `mbr damaged, left
  alone` or `gpt unreadable, left alone` and is never written.

### install-part \<disk\> \<size\>|rest [\<part\>] – admins

Puts TamXOs into a free gap of an MBR or a GPT disk, next to the system
already on it, while TamXOs runs from the live stick. The size is `512M`,
`20G` or `rest` for the whole gap; the partition needs at least 64 MiB.
Without the last word the command only prints its plan; repeated with
the new partition's name as the last word, it writes. Before it
writes, it asks for the owner of the installed system unless
[`install-user`](#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)
named one: the user name, the password twice, whether to encrypt and
which ways of remote access to open. Then it runs.

```
tamxos:/# install-part sd0 rest
install-part: new partition sd0p3 (slot 3, type 0x7f) at sectors 788480-1835007, 511 MiB: the boot area from this stick, then TamFS, formatted at its first boot
install-part: nothing written; to go ahead, repeat the command with sd0p3 as its last word
tamxos:/# install-part sd0 rest sd0p3
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]:
install-user: bob owns the next install, plain, access ssh
…
install-part: sd0p3 holds TamXOs; add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
```

It writes the stick's boot area into the partition's first 4 MiB,
zeroes the ends of the TamFS part behind it, writes the owner's setup
block into it and adds the entry to the free slot in sector 0; nothing
else on the disk changes. The installed system's first start creates
`/etc/users` with the owner as the admin and asks nothing but, when
encryption was chosen, the new disk passphrase.
[dualboot.md](dualboot.md) is the whole walk-through.

On a GPT disk, the disk of a PC that boots through UEFI, the partition
holds only TamFS, and the loader with the kernel goes onto the disk's
EFI system partition:

```
tamxos:/# install-part sd0 rest sd0p4
install-part: new partition sd0p4 (GPT entry 4, TamFS) at sectors 4720640-7864319, 1535 MiB: TamFS, formatted at its first boot; the loader goes to \EFI\TamXOs\TAMXOS.EFI on sd0p1
install-part: sd0p4 holds TamXOs and sd0p1 its loader \EFI\TamXOs\TAMXOS.EFI
install-part: firmware boot entry Boot0004 "TamXOs" is in BootOrder; bootnext 0004 starts it once
install-part: for a UEFI GRUB, add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root 1A2B-3C4D
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
```

It needs both copies of the GPT sound and alike, exactly one EFI system
partition with FAT32, and no TamFS partition yet. It copies the stick's
`/boot/EFI/BOOT/BOOTX64.EFI` to `\EFI\TamXOs\TAMXOS.EFI` on that ESP
and reads it back, zeroes the ends of the new partition, writes its
entry into the backup GPT and then into the primary one, and, when
TamXOs started through UEFI, adds the firmware boot entry
`Boot####` "TamXOs" at the end of `BootOrder`, so the system that
started first so far still does. The GRUB entry finds the ESP by its
volume serial.

| Answer | Reason |
| --- | --- |
| `install-part: no such disk` | `disks` does not list it |
| `install-part: that is the root disk` | TamXOs cannot install onto the disk it runs from |
| `install-part: runs only while TamXOs booted from a USB stick` | the root is not the live stick |
| `install-part: the disk needs a sound MBR partition table` | the MBR does not make sense |
| `install-part: the GPT needs a sound primary and backup copy that match` | a GPT copy is damaged, or the two differ |
| `install-part: the disk needs exactly one EFI system partition` | a GPT disk without an ESP, or with several |
| `install-part: the EFI system partition is not FAT32; nothing written` | the ESP is FAT16 or does not mount |
| `install-part: the disk already holds a TamFS partition` | TamXOs is on that GPT disk already |
| `install-part: the stick has no loader in /boot/EFI/BOOT/BOOTX64.EFI; write a newer stick` | the stick's ESP lacks the loader |
| `install-part: the EFI system partition has too little free space for the loader; nothing written` | the ESP is full |
| `install-part: cannot write the loader to the EFI system partition; check it in the other system` | the loader's write or its read-back failed |
| `install-part: no free entry in the GPT` | all GPT entries are taken |
| `install-part: no free primary slot in the MBR` | all four primary entries are taken |
| `install-part: no free gap of that size; parts lists the gaps` | no gap holds the size |
| `install-part: the partition needs at least 64 MiB` | the size is too small |
| `install-part: the stick's boot area cannot boot from a partition; write a newer stick` | the stick was written before M24 |
| `install-part: nothing written; the last word must be <part>` | the confirmation names another partition |
| `install-part: name the owner first: install-user <name> <hash> [encrypt] [ssh] [web] [viewer]` | a one-shot `ssh` without an owner; a password cannot be asked there |
| `cancelled, nothing written` | Enter at the owner's name |
| `install-part: device error; the disk was changed, check it with parts` | a write or its read-back failed |

### install-user [\<name\> [\<hash\>] [encrypt] [ssh] [web] [viewer] [none]] – admins

Names the owner of the next install from a stick (M52b): the admin of
the installed system, with the user name, the password, the choice of
encryption and the ways of remote access that `install-part` and
`install-disk` would otherwise ask for. Without arguments it shows the
owner. With a name and a PBKDF2 hash string
(`pbkdf2-sha256$<iterations>$<salt>$<hash>`,
[users.md](users.md#passwords)) it sets it at once, for scripts and a
one-shot `ssh`; with only a name it asks for the password twice, then
for encryption and the remote access. The name has 1 to 16 bytes of
`a`–`z`, `0`–`9`, `_` and `-` and starts with a letter. `encrypt` makes
the installed system ask for a new disk passphrase at its first start;
`ssh`, `web` and `viewer` name the ways that listen there, `none`
closes all, and without any of them SSH alone opens.

```
tamxos:/# install-user
install-user: no owner yet; an install from a stick asks for one
tamxos:/# install-user bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: y
remote access of the installed system, s w v or none [s]: s w
install-user: bob owns the next install, encrypted, access ssh web
tamxos:/# install-user bob pbkdf2-sha256$40000$<salt>$<hash> ssh
install-user: bob owns the next install, plain, access ssh
```

The install writes the name, the hash (never the password), the choices
and the session's `/etc/keymap`, `/etc/timezone`, `/etc/hostname` and
`/etc/screen` as a setup block into the new TamFS area; the installed
system's first start reads and wipes it. The stick's own users do not
change.

| Answer | Reason |
| --- | --- |
| `install-user: invalid user name` | not 1 to 16 bytes of `a`–`z`, `0`–`9`, `_` and `-` starting with a letter |
| `install-user: invalid hash` | the hash string is malformed |
| `install-user: a password needs an interactive session; give a hash string instead` | a name without a hash in a one-shot `ssh` |
| `install-user: <word>: not a hash string, encrypt, ssh, web, viewer or none` | an unknown word |

### stick [persist|user|live erase] – admins

Shows the kind of stick TamXOs runs from (M52b): a live stick, whose
session lives in RAM, or a persistent one, whose session lives on the
stick's TamFS partition ([stick.md](stick.md)). Everybody may look;
the changes are for admins.

```
tamxos:/# stick
stick: live, the session lives in RAM: 12 MiB of up to 983 MiB
```

While a stick turned live wipes its partition, the line ends with `,
wiping the stick's partition, <p>%`. On a persistent stick the answer is
`stick: persistent, the session lives on the stick`.

- `stick persist` (live stick only) asks for a user name and the
  password twice, gives them to the stick's admin, copies the session
  from RAM onto the stick, and the session goes on there. From then on
  the console wants that login. For scripts, `stick persist <name>
  <hash>` takes a hash string instead.
- `stick user [<name> <hash>]` (persistent stick only) gives the admin
  the name and password the same way, without copying.
- `stick live erase` (persistent stick only) makes the next start live;
  it wipes the stick's TamFS partition in the background (`kernel:
  wiping the stick's TamFS partition`, at the end `kernel: the stick's
  TamFS partition is wiped, the stick is live`). Every file and user on
  the stick is lost. `stick live` alone only explains this.

```
tamxos:/# stick persist
user name of the stick's admin (Enter to stop): bob
password for bob:
retype new password:
stick: persistent; the session goes on on the stick, and bob logs in with the password from now on
tamxos:/# stick user bob pbkdf2-sha256$40000$<salt>$<hash>
stick: bob is the stick's admin and logs in with the password
tamxos:/# stick live erase
stick: live from the next start, which wipes the TamFS partition
```

| Answer | Reason |
| --- | --- |
| `stick: not running from a stick of M52b or later` | an installed system, a container, or an older stick |
| `stick: the stick is persistent already` | `stick persist` on a persistent stick |
| `stick: the stick is live already` | `stick live` on a live stick |
| `stick: only a persistent stick keeps a user; use stick persist` | `stick user` on a live stick |
| `stick: busy: the stick's partition is being wiped or holds an unfinished shrink` | `stick persist` while the wipe runs or a shrink's undo log waits there |
| `stick: give a user name and a hash string, or neither to be asked` | a name without a valid hash, or an invalid name |
| `stick: a password needs an interactive session; give a user name and a hash string` | `stick persist` or `stick user` without arguments in a one-shot `ssh` |
| `stick: cannot write the session onto the stick, it stays live` | the copy failed |
| `stick: cannot write the stick's mode` | the stick refused the write of its tag |
| `usage: stick [persist\|user [<name> <hash>]\|live erase]` | another word |

### ext4 info \<part\>

Reads a whole ext4 file system and writes nothing: the superblock,
every group descriptor and bitmap, every inode in use with its blocks,
every directory block, the journal and the orphan file. It checks every
checksum and that every block belongs to exactly one owner, and tells
how small `shrink` can make the partition. On a large disk this takes a
while; the phases are printed as they start.

```
tamxos:/# ext4 info sd0p1
ext4: reading every inode, directory and bitmap; nothing is written
ext4: checking inodes and their blocks
…
ext4 sd0p1: label "debian" uuid 0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0
  features: has_journal ext_attr resize_inode dir_index orphan_file filetype extent 64bit flex_bg metadata_csum_seed sparse_super large_file huge_file dir_nlink extra_isize metadata_csum
  4096-byte blocks, 1780 groups of 32768 blocks, flex groups of 16, 256-byte inodes
  state clean, last mounted at "/" on 2026-10-20 18:02 UTC, written 2026-10-20 18:40 UTC
  size 222464 MiB, used 17204 MiB (3601 MiB of it group metadata), 312345 of 14581760 inodes in use
  journal: inode 8, empty
  orphan file: inode 12, empty
  check: every checksum matches and every block has one owner
  smallest size: 22528 MiB, in steps of 2048 MiB
  shrink: possible
```

The smallest size leaves a tenth of the used blocks and inodes free.

| Answer | Reason |
| --- | --- |
| `ext4: no such partition; parts lists them` | the disk has no partition with that number |
| `ext4 <part>: no ext2, ext3 or ext4 file system` | the partition holds something else |
| `  check: feature <name> is not supported` | the file system uses a feature the checker cannot read: `meta_bg`, `bigalloc`, `inline_data`, `encrypt`, `casefold`, `quota`, `project`, `verity`, `sparse_super2`, `mmp`, `fast_commit`, or a block size other than 4096 |
| `  check: the journal needs recovery: …` | Linux did not shut down cleanly or has it mounted; start it once and shut it down |
| `  check: <block, inode or group>: …` | a checksum or an owner does not match; run `e2fsck` in Linux |
| `  shrink: refused, the journal is not empty; …` | the journal still holds records |

### ntfs info \<part\>

Reads a whole NTFS volume and writes nothing: every record of the MFT
with the runs of its attributes, and `$Bitmap`. It checks that every
cluster belongs to exactly one file and that `$Bitmap` says the same,
and tells how small `shrink` can make the partition. On a large disk
this takes a while; every tenth of the records is reported.

```
tamxos:/# ntfs info nvme0p1
ntfs: reading every record and the bitmap; nothing is written
ntfs: checking the records, 10 %
…
ntfs nvme0p1: label "WINDOWS", 4096-byte clusters, 1024-byte records
  size 254 MiB, used 103 MiB, 60 of 128 records in use
  state: clean
  check: every cluster has one owner and $Bitmap agrees
  smallest size: 109 MiB, in whole MiB
  shrink: possible
```

The smallest size leaves a twentieth of the used clusters free; a
fragmented volume may need a little more.

| Answer | Reason |
| --- | --- |
| `ntfs: no such partition; parts lists them` | the disk has no partition with that number |
| `ntfs <part>: no NTFS file system` | the partition holds something else; a BitLocker volume shows as `bitlocker` in `parts` |
| `  state: hibernated or fast startup; shut Windows down fully` | `hiberfil.sys` holds a memory image; turn fast startup off or shut down with Shift held, then try again |
| `  state: dirty; let Windows check the volume` | Windows did not shut the volume down cleanly |
| `  check: cluster <n>: $Bitmap and the files disagree; …` | the volume is inconsistent; run `chkdsk /f` in Windows |
| `  check: cluster <n> has two owners; …` | the same |
| `  shrink: refused, <reason>` | the state above forbids a shrink |

### shrink \<part\> \<size\> [\<part\>] – admins

Shrinks an ext4 or an NTFS partition of an MBR or a GPT disk, so that
a free gap follows it for `install-part`. It runs only while TamXOs
booted from the live stick, only on a primary MBR partition or a GPT
partition and never on the root disk. The size is the partition's new
size, `512M` or `20G`; an ext4 partition is rounded down to whole flex
groups, an NTFS partition to whole MiB. Without the last word the
command only prints its plan; repeated with the partition's name as the
last word, it works. For ext4:

1. It checks the whole file system as `ext4 info` does and plans where
   every inode and block behind the new end goes. Nothing is written yet.
2. It copies those blocks into free places below the new end and reads
   them back. The file system is still unchanged.
3. It rewrites the metadata: inodes at their new numbers, extent trees,
   directory entries, attribute blocks, the journal, the resize inode,
   bitmaps, group descriptors and superblocks. Before a block is
   overwritten its old contents go into the undo log
   `/var/shrink/<part>.log` on the stick.
4. It checks the new file system from scratch, then shortens the
   partition's entry in sector 0, or on a GPT disk in the backup and
   then the primary table, logged like the rest.

```
tamxos:/# shrink sd0p1 60G
shrink: sd0p1 from 222464 MiB to 61440 MiB, in whole steps of 2048 MiB; a free gap follows it
shrink: nothing written; to check and shrink, repeat the command with sd0p1 as its last word
tamxos:/# shrink sd0p1 60G sd0p1
…
shrink: copying 100 % of 4012 MiB into free places below the new end
shrink: rewriting the metadata, every old block into the undo log first
…
shrink: sd0p1 is now 61440 MiB and checks out; the free gap behind it takes TamXOs with install-part
```

If the new file system does not check out, the undo log puts the old
one back at once. If the machine stops during step 3, the next boot
prints `shrink: unfinished on <part>, run shrink undo <part>`, and the
disk takes no `shrink` or `install-part` until then.
[dualboot.md](dualboot.md) is the whole walk-through.

For NTFS the steps are the same with the volume's own parts: the check
is that of `ntfs info`; the clusters past the new end are copied into
free clusters below it, in one piece where there is one, else in
pieces; the rewrite changes the run lists of the moved files, `$Bitmap`,
`$BadClus`, the boot sector and its backup at the new end, with the
volume marked dirty meanwhile and clean afterwards, so Windows does not
have to check it; then the volume is checked again at its new size.

```
tamxos:/# shrink nvme0p1 120M
shrink: nvme0p1 (ntfs) from 254 MiB to 120 MiB, in whole MiB; a free gap follows it
shrink: nothing written; to check and shrink, repeat the command with nvme0p1 as its last word
tamxos:/# shrink nvme0p1 120M nvme0p1
…
shrink: copying 100 % of 38 MiB into free clusters below the new end
shrink: rewriting the run lists, the bitmap and the boot sectors, every old sector into the undo log first
…
shrink: nvme0p1 is now 120 MiB and checks out; the free gap behind it takes TamXOs with install-part
```

| Answer | Reason |
| --- | --- |
| `shrink: runs only while TamXOs booted from a USB stick` | the root is not the live stick |
| `shrink: a logical partition cannot be shrunk; only a primary MBR partition or a GPT partition` | a logical partition |
| `shrink: a swap on this disk holds a hibernation image; …` | Linux hibernated; start it and shut it down |
| `shrink: unfinished on <part>, run shrink undo <part>` | an earlier shrink stopped in the middle |
| `shrink: the new size is not smaller than the file system` | rounded to flex groups or whole MiB, nothing would be gained |
| `shrink: the smallest size is <n> MiB` | the data does not fit into the new size (ext4) |
| `shrink: the data does not fit below the new end; the smallest size is about <n> MiB` | the same for NTFS |
| `shrink: Windows is hibernated or has fast startup on; shut it down fully` | `hiberfil.sys` holds a memory image |
| `shrink: Windows did not shut the volume down cleanly; …` | the dirty flag is set; let Windows check the volume |
| `shrink: record <n>: no room for the run list of a moved file; defragment it in Windows first` | a file lies in so many pieces that its record cannot take one more |
| `shrink: the MFT or its mirror cannot be moved in one piece; …` | no free run below the new end is long enough for them |
| `shrink: <reason>` and `shrink: nothing on <part> was changed` | the check or the plan refused; `ext4 info` or `ntfs info` tells more |
| `shrink: the result did not check out (…); the old file system is back` | the undo log put everything back |
| `shrink: cannot write the undo log to /var/shrink on the stick` | the stick's file system is full or not mounted |

### shrink undo \<part\> – admins

Puts back the old contents of every block an interrupted shrink
rewrote, the newest first, from `/var/shrink/<part>.log`. The file
system is then exactly as before the shrink; blocks it copied into free
places stay free.

```
tamxos:/# shrink undo sd0p1
shrink: sd0p1 is back as it was before the shrink
```

| Answer | Reason |
| --- | --- |
| `shrink: no undo log for that partition` | no shrink of it ran from this stick |
| `shrink: nothing to undo; that shrink stopped before it changed the disk` | it stopped during the check or the copy |
| `shrink: that shrink finished; there is nothing to undo` | the shrink ended well |
| `shrink: already undone` | `shrink undo` ran before |
| `shrink: the undo log belongs to another disk or partition` | the disk's signature or the partition's start differ |

### bootnext [\<entry\>] – admins

Lists the firmware's boot entries, or sets `BootNext` so that the next
start boots the entry once; the firmware then deletes `BootNext` again.
It needs a start through UEFI. The list shows `BootOrder`, `BootNext`
when it is set, and every `Boot####` with `*` when it is active.
Listing needs no admin rights.

```
tamxos:/# bootnext
BootOrder: 0001 0000 0002 0004
Boot0000 * UiApp
Boot0001 * UEFI QEMU HARDDISK QM00005
Boot0002 * EFI Internal Shell
Boot0004 * TamXOs
tamxos:/# bootnext 0004
bootnext: the next start boots Boot0004 once
```

`install-part` adds the entry "TamXOs" on a GPT disk. To go back to the
other system once, give its number.

| Answer | Reason |
| --- | --- |
| `bootnext: needs a start through UEFI with its runtime services` | TamXOs started through the BIOS |
| `bootnext: no entry Boot<n>, or the firmware refused BootNext` | no such entry, or the variable could not be set |
| `usage: bootnext [<entry>], the entry as four hex digits like 0003` | the entry is not four hex digits |

### mount [\<part\> [\<name\>] [keep]]

Shows partitions of other systems under `/mnt/<name>`: ext4 read and
write, for example Debian's root next to TamXOs, ext2 and ext3
read-only, FAT32 and exFAT read and write, for example a USB stick, and
NTFS read and write, for example the Windows partition of a PC. Up to
four at a time.

Without an argument `mount` lists the mounts; anybody may ask that. For
an admin it then lists every partition that holds ext2, ext3, ext4,
FAT32, exFAT or NTFS and, in an interactive session, asks which one to mount, under
which name and whether to mount it again at every boot. Enter at the
first question stops, Ctrl-C at any of them.

```
tamxos:/# mount
mount: nothing mounted under /mnt
partitions:
   1  nvme0p1 fat32  255 MiB  "STICK"
   2  sd0p1   ext4  2048 MiB  "debian"
number to mount (Enter to stop): 2
name under /mnt [debian]:
mount it again at every boot? [y/N]: y
mount: sd0p1 at /mnt/debian, read-write
mount: kept in /etc/mounts, mounted again at every boot
tamxos:/# ls /mnt/debian/home/user
notes.txt 16
data/
…
4 entries
```

`mount <part> [<name>] [keep]` does the same in one line, for scripts
and for `ssh host "mount sd0p1 debian keep"`. Without a name the mount
takes the file system's label in lower case, else the partition's name.

```
tamxos:/# mount nvme0p1 stick
mount: nvme0p1 at /mnt/stick, read-write
tamxos:/# mount
  /mnt/debian  sd0p1  ext4, read-write, at every boot
  /mnt/stick  nvme0p1  fat32, read-write
…
```

- `ls`, `ls -l`, `cat`, `hexdump` and `cp` work under `/mnt`; on an ext4
  mount that TamXOs writes and on a FAT32 mount `write`, `mkdir`,
  `rmdir` and `rm` too, on FAT32 with long names as on
  [`/boot`](#the-efi-system-partition-boot). `ls /mnt` lists the mounts.
  A listing of an ext mount shows `name size` for a file, `name/` for a
  directory, `name -> target` for a symbolic link and `name ?` for a
  device, a pipe or a socket.
- Only admins read or write under `/mnt`, since the files keep the
  other system's owners and permissions, which TamXOs does not apply.
- On ext4 every change is one transaction through the file system's
  own journal: after a power loss Linux, `e2fsck` or the next `mount`
  in TamXOs puts it into place whole or drops it. New files get the
  bits 644 and directories 755, with the owner and group of the
  directory they are made in, so a file copied into `/home/<user>`
  belongs to that user.
- TamXOs writes only ext4 with 4096-byte blocks, extents,
  `metadata_csum` and a journal, when Linux shut it down cleanly. A
  mount it does not write says why, for example `read-only, Linux has
  it mounted or hibernated, or did not shut down cleanly`, and `write`,
  `mkdir`, `rmdir`, `rm` and a `cp` onto it answer the same. ext2 and
  ext3 stay read-only. Files with inline data, encryption, block maps
  or the immutable flag are not changed. Commands that work on TamFS
  only, such as `mv` or `chmod`, answer `/mnt is not supported here`;
  `cd` changes into a mount. Symbolic links are shown, not followed.
- `keep` writes the mount into `/etc/mounts`, one line per mount with
  its name, `ext` or `fat` and the file system's UUID or serial, so the
  boot finds the partition again even when the disks are numbered
  differently. The boot log names each one (`mounts: /mnt/debian from
  sd0p1`). A USB stick plugged in later is mounted when it is named
  there, and a stick that is pulled takes its mount with it.
- While nothing is mounted, `/mnt` is an ordinary TamFS path.
- `shrink` refuses a mounted partition, and `install-part` an EFI
  system partition mounted under `/mnt`. `/boot` is not offered: it is
  mounted already.
- The ext reader checks each inode's checksum when the file system has
  `metadata_csum` and answers `the file system is damaged here` when one
  does not match. Files with inline data or encryption answer `not
  supported on this file system`.
- When Linux was not shut down cleanly, its journal may still hold
  changes; `mount` says so, and the files show the state before them.
- On NTFS, names match without case, as in Windows, and show with their
  umlauts; the system files such as `$MFT` are left out, and a symbolic
  link or junction shows as `name -> target`. Files that NTFS
  compresses and files that CompactOS packed read like any other; files
  that NTFS encrypts, and files that OneDrive keeps behind a reparse
  point, answer `not supported on this file system`.
- When Windows is hibernated or was stopped with fast startup (the
  default of Windows 10 and 11), or did not shut down cleanly, `mount`
  says so, files may show an older state, and the partition stays
  read-only: `read-only, Windows is hibernated or uses fast startup;
  shut it down fully first` or `read-only, Windows did not shut down
  cleanly; run chkdsk in Windows first`. Start Windows and shut it down
  fully (Shift and Shut down, or `shutdown /s /t 0`), or run `chkdsk`
  there, and mount it again.
- On an NTFS partition that Windows left clean, `cp`, `cp -r`, `write`,
  `mkdir`, `rmdir`, `rm` and `mv` work as on the other volumes. Names
  that Windows refuses answer `invalid name for Windows`: `\ / : * ? "
  < > |`, a trailing dot or space, and device names such as `CON` or
  `COM1`. New files get no short 8.3 name. Files with several hard links are
  not replaced, moved or removed. While a change runs, the volume is
  marked dirty, so that Windows checks it if TamXOs stops in between.
- On exFAT, names match without case through the volume's own up-case
  table, umlauts included, and every change keeps the checksums of its
  entries; while a change runs, the volume is marked dirty, as Windows
  does it.
- **Limits:** FAT16 and FAT12 are not read yet.

| Answer | Reason |
| --- | --- |
| `mount: nothing mounted under /mnt` | asked without an argument, and nothing is mounted |
| `mount: no partition holds ext2, ext3, ext4, FAT32, exFAT or NTFS` | no disk has a partition a mount can show |
| `mount: <part> holds no ext2, ext3, ext4, FAT32, exFAT or NTFS file system; mount lists the partitions that do` | another file system, none, or no such partition |
| `mount: <part> is mounted already at /mnt/<name>` | each partition is mounted once |
| `mount: /mnt/<name> is taken` | another mount has that name |
| `mount: a name has 1 to 24 letters, digits, - _ or .` | the name has other characters |
| `mount: four mounts already; umount one first` | the table is full |
| `mount: the file system uses compression, an external journal, meta_bg or dirdata, which the reader cannot follow` | a feature the ext reader does not know |
| `mount: the superblock does not fit this partition` | sizes that do not make sense |
| `mount: the root directory cannot be read` | the first inode read failed |
| `mount: the FAT32 volume does not mount; check it in the other system` | the FAT32 boot sector does not make sense |
| `mount: its journal holds changes that are not in place yet; files may show an older state` | Linux did not shut down cleanly |
| `mount: /etc/mounts could not be written; mounted until the next boot only` | no TamFS, or it is full |
| `mount: a check or shrink is running` | `ext4 info` or `shrink` runs in a shell |
| `permission denied` | a path under `/mnt` for a user who is no admin |

### umount \<name\> – admins

Takes a mount away from `/mnt`, given by its name, its path or its
partition, and drops it from `/etc/mounts`. A FAT32 volume is written
back first. Without an argument it takes the only mount there is.

```
tamxos:/# umount debian
umount: /mnt/debian taken away, no longer mounted at boot
```

`umount: a copy to it is running` answers while `cp` writes to the
mount.

## The compiler

The kernel contains the TamXL compiler, and these commands run it on
files of the disk. They read the sources with your rights, so a file you
may not read is reported as `cannot read <file>`. A compile error is
printed as `<file>:<line>: <message>`. In the examples, `N` stands for
numbers that depend on the program and on the kernel version.
[tooling.md](../language/tooling.md#the-compiler-on-tamxos) describes the
commands in full, the [course](../course/README.md) teaches the language.

### parse \<file\>

Lexes and parses a program and everything it uses.

```
tamxos:/# parse course/01-first-program.tmxl
parsed 1 files: N tokens, N nodes, 0 records, 0 consts, 0 statics, 1 procs
```

### check [--target aarch64] \<file\>

Parses and type-checks a program; it needs a `kmain`. With `--target
aarch64` it checks the program for aarch64, generates its AArch64 code
as `tamxlc check --target aarch64` does and prints the code's size and a
hash of the image, which `scripts/cross-selfhost-test.ps1` compares with
the seed's.

```
tamxos:/# check course/01-first-program.tmxl
checked: 1 procedures, 6 statics, 0 trust casts
tamxos:/# check --target aarch64 course/01-first-program.tmxl
checked for aarch64: 1 procedures, 6 statics, text N bytes, 0 trust casts, image N
```

### build \<manifest\>

Builds a whole disk image from a manifest such as `tamxos.toml`: boot
code and kernel. The sources are found relative to the manifest; the image
is written under the name in the manifest's `image.out`, relative to the
working directory; `tam`, whose home is `/`, gets `/tamxos.img`.

```
tamxos:/# build tamxos.toml
kernel: N procedures, N statics, text N bytes, blob N bytes, bss N bytes, N trust casts
checker: N frame@ pointers handed to mem@ parameters
wrote tamxos.img (686592 bytes: stage1 512, stage2 8 sectors, kernel 1299 sectors) and tamxos.efi (669696 bytes)
```

A user without write permission on `/` gets `cannot write tamxos.img`.

A manifest with `[kernel] target = "aarch64"`, such as
`tamxos-arm.toml`, builds the image for ARM: the loader and the kernel,
which QEMU's `virt` machine starts with `-kernel` (M88a). Its line
reads `wrote tamxos-arm.img (N bytes: loader 12288 bytes, kernel N
bytes)`; `install` refuses such an image, since it has no boot
signature. In QEMU the ARM kernel boots to this shell on the serial
port (M89a): without a disk the files go to a RAM disk, the session
opens as tam without a password, or with a login while tam has one, and
`machine` answers `firmware: device tree`. Programs written with
`append` start and run as on x86 (M89b), on every core PSCI starts
(M89c). QEMU's PCIe devices work as on x86 (M90a): a virtio disk, which
TamXOs formats when it is blank, virtio-net or e1000 with SSH and the
keys of fw_cfg, the desktop on `-device ramfb` and a USB keyboard and
tablet on `-device qemu-xhci`. `tamxos-pi.toml` builds the same kernel
for the Raspberry Pi 400, which starts from the SD card of `tamxlc
sdcard` and keeps its files there ([pi.md](pi.md), M91a, M92).

Since M53 a build runs on a core of its own when the machine has one
free (`cores` shows it as `job`), so the network, the desktop and the
other sessions go on meanwhile; the command answers when the build
ends. Meanwhile every other compile – `parse`, `check`, `run`, `test`,
`start`, a program started from the desktop – answers `the compiler is
busy with a build on another core`; try again when the build is done.

### install \<image\> – admins

Copies a disk image into the boot area at the start of the disk. The
running kernel goes on; the next boot starts the installed one.

```
tamxos:/# install tamxos.img
installed tamxos.img: 1308 sectors; the next boot runs it
installed tamxos.efi to /boot/EFI/BOOT/BOOTX64.EFI
```

On a disk with a partition table the image's sector 0 goes in without
its partition area, and the table in sectors 1–33 stays. When a file
with the image's stem and `.efi` lies next to it (`build` writes
`tamxos.efi` next to `tamxos.img`), `install` copies it to the ESP as
the UEFI loader and reports the second line; without such a file the
line is left out. When the copy fails, for example without a mounted
ESP, the second line is `install: could not copy tamxos.efi to
/boot/EFI/BOOT/BOOTX64.EFI`, and the boot area is installed all the
same.

On a disk that TamXOs shares with another system through its ESP (a
GPT disk set up by `install-part`), the boot sectors belong to the
other system: `install` then only copies the `.efi` next to the image
to `/boot/EFI/TamXOs/TAMXOS.EFI` and answers `install: the disk is
shared, so only the loader changed; the next boot runs it`. Without
that file it answers `install failed: the disk is shared, so install
only copies the loader; it needs the .efi next to the image`.

Errors: `install: <image>: <reason>` when the file cannot be read, `install
failed: the image must be 512 bytes to 4 MiB`, `install failed: no 55 AA
boot signature`, `install failed: cannot read the image`, `install failed:
cannot write the boot area`, `install failed: the image has the old
layout and the disk a GPT` (an image from before M19).

Never install an image of a kernel from before M19 on a disk that a
newer kernel has upgraded: one from before M17 does not know TamFS 3 or
the encrypted volume and formats the disk at its boot, one from before
M19 does not know the partition table
([disk.md](disk.md#only-blank-disks-are-formatted)).

### run \<file\>

Compiles a program in the restricted mode and runs it inside the kernel on
its own stack, with faults caught and a limit of 10 seconds. Any user may
run programs; `sys.write` output goes to the session.

```
tamxos:/# run course/01-first-program.tmxl
checked: 1 procedures, 6 statics, text 58 bytes, 0 trust casts
result: 42
```

Instead of `result: N` the last line may be `fault: #PF at 0x… (address
0x…)`, `fault: bounds at 0x…`, `fault: index 7 out of range 4 at
prog.tmxl:12` (an index past an array, M42) or `timeout after 10 s`.

### test \<file\> – admins

Like `run`, but checked without the restrictions: for the kernel's own
tests, which use `trust` and hardware access. Such code can do anything
the kernel can, so only admins may run it.

## Programs

Programs on the disk run as processes (ADR 0049): compiled in the
restricted mode like `run`, but in a region of their own, in time slices,
so the shell, SSH and the desktop go on while they run. A
program reaches the kernel through `sys.call` and the library
`lib/sys.tmxl` (`use "/lib/sys.tmxl"`); `sys.write` goes to its log. A
process may open one window on the desktop; the session's user sees it.
Two sample programs live under `programs/`.

On a machine with several cores (M37, ADR 0052) the other cores run the
programs, and the first core keeps the kernel: the drivers, the shell,
SSH and the desktop. Since M52 (ADR 0067) every core takes its next
program from its own run queue, and from another core's when its own is
empty; each service a program calls runs on the first core, where the
program then goes on for a slice of 1 ms, except the file services since
M53b. On fewer than eight cores the
first core runs programs too, in slices of 1 ms between the kernel's
rounds; from eight on it keeps to the kernel. The share of the processor
is fair per program, not per thread: a program of one thread beside one
of sixteen gets half of a single core, and a whole core of several; the
program whose window has the focus counts twice. The boot log says how
many cores came up (`smp: 4 cpus`) and how many run queues there are
(`sched: 4 run queues`). Since M53 (ADR 0069) the kernel moves onto the
cores part by part; the compiler is the first part, so a `build` runs on
a core of its own. Since M53b (ADR 0070) the file system with the disks
is the second: a service that works on files runs on the core of the
program that calls it, and the first core leaves such services of its
own programs to the other cores.

### start [-t] \<path\> [\<args\>]

Compiles a `.tmxl` file, or the `main.tmxl` of a directory, and starts it
as a process of the shell's user with the shell's working directory; a
`main.tmxl` names its process after its directory. With `-t` (admins
only) the program is compiled without the restriction, as `test`
compiles it, so a kernel test runs as a process, on another core when
the machine has one; `scripts/dev-test.ps1` starts the fuzz tests that
way. Every process lives in a window of its own as large as the RAM
(M49): its code read-only, its statics, and its stack of 1 MiB at the
top, with nothing mapped in between, so a program takes the memory it
needs and a stack that overflows ends only its program. `ps` shows that
memory, in MiB beyond 99999 KiB; a program that does not fit into the
free memory is refused with `not enough memory for the program's ...`.
The rest of the line
reaches the program as its arguments. Any user may start programs; a
process ends when its program returns or calls `sys_exit`, when it
faults, or when `kill` ends it. The file manager is such a program:
`start /programs/files/main.tmxl` from a shell of a desktop session
([filemanager.md](filemanager.md)); the kernel carries its sources and
the toolkit under `/lib/ui/`. So is the editor, `start
/programs/edit/main.tmxl [<file>]` ([editor.md](editor.md)), with the
copy of the compiler's lexer under `/lib/tamxl/`, and the viewer, the
calculator and the clock: `start /programs/view/main.tmxl [<file>]`,
`start /programs/calc/main.tmxl` and `start /programs/clock/main.tmxl`
([programs.md](programs.md)).

```
tamxos:~$ start programs/hello.tmxl one two
checked: 24 procedures, 25 statics, text 1834 bytes, 0 trust casts
started 3 hello
```

Errors: `start: too many processes` when eight are alive; a compile
error names the file and line as `run` does; `start: <path>: invalid
path`; `start: permission denied: for admins only` for `-t` without
admin rights.

### edit [\<file\>]

Opens the editor ([editor.md](editor.md)) on a file, or on the working
directory without one, as `start /programs/edit/main.tmxl` would. Its
window opens in the desktop session; started over SSH while nobody is
logged in at the desktop, the editor ends at once with `no window` in
its log.

```
tamxos:~$ edit notes.txt
started 4 edit
```

### view [\<file\>]

Opens the viewer ([programs.md](programs.md)) on a text or a BMP, PPM or
PGM picture, or with a path field without one, as `start
/programs/view/main.tmxl` would; like `edit` it needs a desktop session.

```
tamxos:~$ view photo.bmp
started 5 view
```

### ps

Lists every process the kernel still knows: the id, the user, the state
(`running`, `ready`, `sleep`, `wait` for an event, `page` waiting for a
page while the kernel frees memory (M55), `done <code>`,
`fault`, `bounds` after a failed range check, `index` after a failed
index check, `killed`), the CPU share
of the last second, the memory of code, data and stack in KiB, and the
name; after the name, `cpu1` and up name the core the process runs on,
or the one it last ran on beyond the first. A program with threads
(M51) shows once: its threads' CPU shares are added up, the memory
counts their stacks, and `+4` after the name counts its live threads;
`wait` also stands for a program waiting on a thread or a lock. Ended
processes stay until a new start needs their place.

```
tamxos:~$ ps
  ID USER     STATE    CPU    MEM  NAME
   3 tam      done 7     0%  1026K hello
   4 tam      running   98%  1025K spin  cpu2
```

### kill \<id\>

Ends the process; the window it had closes, and its threads end with
it. Any user may end their own processes, admins any. `killed 4`; `kill: no such process` for an unknown
or ended id, `kill: permission denied` for another user's process.

### log \<id\>

Prints what the process wrote with `sys.write` (the last 4 KiB) and, when
it ended badly, the last line as `run` prints it: `fault: #PF at 0x…
(address 0x…)`, `fault: bounds at 0x…` or `fault: index … out of range …
at <file>:<line>`.

```
tamxos:~$ log 3
hello from a process
args: one two
uptime 42 s
```

### top

Clears the screen and shows the load (the CPU shares of the live
processes added up), their number, the free and usable memory with the
level of `mem`, on a
machine with several cores every core's share of the last second spent
in programs (`cpu0` is the first core), and the table of `ps`, again
every second until `q` or Ctrl+C. Over `ssh host top` one picture is
printed.

```
load 392 %, 4 processes, memory 2741/2966 MiB free, green
cpu0 98%, cpu1 100%, cpu2 100%, cpu3 99%
  ID USER     STATE    CPU    MEM  NAME
   4 tam      running   99%  1025K spin  cpu1
   5 tam      running  100%  1025K spin  cpu2
   6 tam      running   99%  1025K spin  cpu3
   7 tam      ready     98%  1025K spin  cpu1
q ends top
```
