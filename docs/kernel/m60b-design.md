# M60b – virtio-net for the guest

ADR 0087 decides the shape; this page holds the details. Version
0.47.0, the second half of M60 in roadmap 5: the Linux guest of M60a
(`docs/kernel/m60a-design.md`) gets a network card, virtio-net on the
same bus and transport, bridged onto TamXOs' network card under a MAC
address of the guest's own. The guest does its own DHCP, reaches the
internet, fetches a Debian package onto its disk, runs it, and finds it
again after a restart.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/guest.tmxl` | the record `VmNet` (`mac`, `tap`, `rx_frames`, `tx_frames`, `rx_dropped`, `tx_dropped`) as `Guest.net` |
| `kernel/virt/vmnet.tmxl` | virtio-net: the features and the configuration (`vmnet_config`), the transmit path (`vmnet_kick`, `vmnet_send`, `vmnet_gather`), the receive path (`vmnet_poll`, `vmnet_room`, `vmnet_scatter`), `vmnet_dev` |
| `kernel/net/vmtap.tmxl` | the taps: the shared rings (`VmTap`, `vmtap_slots`), `vmtap_open`, `vmtap_close`, `vmtap_input`, `vmtap_recv`, `vmtap_pending`, `vmtap_send`, `vmtap_stats`, `vmtap_open_count`, `vmtap_is_open`, `vmtap_test_push` |
| `kernel/net/nic.tmxl` | the ninth operation of `nic_use`, `promisc: proc(bool) in net`; `nic_promisc`, `nic_promisc_state` |
| `kernel/net/virtio_net.tmxl` | the control queue (`virtio_net_ctrl_setup`, `virtio_net_ctrl`), `virtio_net_promisc`; every port access through the hooks `virtio_io_read`, `virtio_io_write`, the log through `virtio_log` |
| `kernel/net/e1000.tmxl`, `igb.tmxl` | `e1000_promisc`, `igb_promisc`: RCTL's UPE and MPE |
| `kernel/net/rtl8169.tmxl` | `rtl_promisc`, `rtl_rx_accept`: RxConfig's AcceptAllPhys, kept through the second setup |
| `kernel/net/net.tmxl` | `vmtap_input` before `net_rx_hook` in `net_poll`; the line `taps N promisc on\|off` in `net_status_text` |
| `kernel/net/config.tmxl` | `net_mac_copy`: TamXOs' MAC for code outside `net` |
| `kernel/virt/vmpci.tmxl` | the net device after the console in `vmpci_setup`; `vmpci_features` |
| `kernel/virt/vmvirtio.tmxl` | the configuration and the notify of the net kind go to `vmnet_config` and `vmnet_kick` |
| `kernel/virt/vmint.tmxl` | `vmint_poll` calls `vmnet_poll` first |
| `kernel/virt/vm.tmxl` | `vm_net_mac`, the tap opened in `vm_start_linux` and closed in `vm_end`, `VM_START_NO_TAP` |
| `kernel/virt/shellvm.tmxl` | `net <MAC> rx N tx N` in the listing, `shell_vm_put_mac`, `vm: no free tap` |
| `docker/guest/make-guest.sh` | the modules of the card, the network applets, the udhcpc script, Debian's loader and C library |
| `kernel/virt/tests/vmnet_test.tmxl`, `kernel/net/tests/vmtap_test.tmxl`, `kernel/tests/virtio_net_test.tmxl` | host tests of the new parts |
| `kernel/virt/tests/vmpci_test.tmxl`, `vmvirtio_test.tmxl`, `vmint_test.tmxl`, `e1000_test.tmxl`, `igb_test.tmxl`, `rtl_test.tmxl`, `shell_test.tmxl` | the additions to the existing tests |
| `scripts/vm-linux-test.ps1` | the network section on `tamxos-next` |

## The device

The bus of M60a puts the net device after the console: with a disk the
bus holds the disk in slot 1, the console in 2 and the network card in
3; without a disk the console in 1 and the card in 2. Its header
carries the legacy device id `0x1000`, class `0x020000` and subsystem
id 1; it has two queues of 128 entries (`vmpci_queues`), 0 receive and
1 transmit, an MSI-X page and an INTx line like the other devices.

### Features and configuration

The device offers `VMNET_FEATURES` = `0x10020` (`vmpci_features` sets
it in `vmpci_add`): `VIRTIO_NET_F_MAC` (bit 5) and `VIRTIO_NET_F_STATUS`
(bit 16), nothing else – no checksum or segmentation offloads, no
mergeable receive buffers, no control queue. The configuration reads
the MAC in bytes 0 to 5 (`g.net.mac`) and the status in bytes 6 and 7:
1, link up; everything after reads 0. No configuration-change
interrupt is raised, since the link never goes down for the guest.

### The header

Without mergeable buffers every frame is preceded by the legacy header
of 10 bytes (`VMNET_HEADER`): flags, gso type, header length, gso size,
checksum start and checksum offset. The device writes it all zero
before every received frame and ignores it before every transmitted
one, since it takes no offloads.

### Transmit

A notify of queue 1 runs `vmnet_kick` on the guest's core inside the
exit, at most `size` chains. For each chain `vmnet_send` gathers the
device-readable bytes (`vmnet_gather`, header and frame, at most
`VMNET_BUF` 1546 bytes) into a buffer on the stack, skips the header
and hands the frame to `vmtap_send(g.net.tap - 1, ...)`, which enters
`net` and calls `link_send_frame`. The chain goes back with used length
0 and gets one `vmvirtio_interrupt`. `tx_frames` counts a frame the
tap took; `tx_dropped` counts one when the guest has no tap, the frame
is shorter than 14 bytes or longer than 1536, the chain is broken or
unreadable, or the tap refuses the frame (the link is down).

### Receive

`vmnet_poll(g)` moves frames from the guest's tap into its receive
queue. It does nothing while the guest has no tap, no net device, the
driver has not set DRIVER_OK (status bit 2, value 4) or the queue has no
ring. While `vmtap_pending` and a chain is available it takes the
chain, puts the zero header and the frame from `vmtap_recv` into a
buffer on the stack and writes both into the chain's device-writable
descriptors in order (`vmnet_scatter`); the chain goes back with used
length 10 plus the frame's length and counts `rx_frames`. A chain too
short for the frame (`vmnet_room`) or one in unmapped guest memory goes
back with length 0 and counts `rx_dropped`; the frame is lost. When
`vmtap_recv` returns nothing after all (another context took the
reader's try-lock), the chain is put back (`last_avail - 1`) for the
next poll. One interrupt per poll when anything moved.

`vmnet_poll` runs often and from every context: first in every
`vmint_poll`, so on the guest's core before each entry and on the
first core in `proc_halt_wakes` for a halted guest; and from
`vmnet_kick` when the guest notifies queue 0 because it added buffers.
The interrupt it raises is synced by the same `vmint_poll`, so a frame
for a halted guest makes `vmint_pending` true and the first core wakes
the guest, at most 1 ms late.

### The counts

| Field | Counts |
| --- | --- |
| `VmNet.rx_frames` | frames placed into the guest's receive queue |
| `VmNet.rx_dropped` | frames taken from the tap that no chain could hold |
| `VmNet.tx_frames` | frames the tap handed to the card |
| `VmNet.tx_dropped` | transmit chains not sent |
| `VmTapStats.received` | frames put into the tap's ring |
| `VmTapStats.dropped` | frames the ring refused (full, or longer than 1536) and frames longer than the reader's buffer |
| `VmTapStats.sent` | frames the tap sent |

`vm` shows `rx_frames` and `tx_frames`.

## The taps

`kernel/net/vmtap.tmxl` holds `VMTAP_SLOTS` (4) taps in the `shared`
static `vmtap_slots`. A `VmTap` has `used` (open while 1), `reading`
(the reader's try-lock), `head` and `tail` (frames counted since the
start, the slot is the count modulo `VMTAP_RING`), the three counts,
all reached through atomics, then the MAC, 64 lengths and 64 × 1536
bytes (`VMTAP_RING`, `VMTAP_FRAME`). New fields of `VmTap` and `VmNet`
are only appended, as with the other records of the guest.

| Procedure | Context | What |
| --- | --- | --- |
| `vmtap_open(mac)` | `thread` | refuses a group address; inside `enter net` (`vmtap_open_in`) takes the first closed tap, sets the MAC, empties the ring (`tail <- head`), zeroes the counts, opens it and calls `nic_promisc(true)` when it is the first; the index or `VMTAP_NONE` |
| `vmtap_close(t)` | `any` | inside `enter net` (`vmtap_close_in`) closes the tap, empties the ring and calls `nic_promisc(false)` when it was the last |
| `vmtap_input(frame, len)` | `net` | the producer, see below |
| `vmtap_recv(t, dst, max)` | `any` | the consumer: the next frame copied into `dst`, its length, or 0 |
| `vmtap_pending(t)` | `any` | a frame waits |
| `vmtap_send(t, frame, len)` | `any` | refuses a frame below 14 or above 1536 bytes and a closed tap; inside `enter net` (`vmtap_send_in`) `link_send_frame` while `nic_link_up`; counts `sent` |
| `vmtap_stats(t, out)` | `any` | the three counts |
| `vmtap_test_push(t, frame, len)` | `any` | puts a frame into the ring as the pump would, for host tests |

Open and close run inside `net`, so the pump never meets a tap half
made or half taken apart.

### The producer

`net_poll` hands every frame that `nic_recv` returns to `vmtap_input`
before `net_rx_hook`, and skips the hook when it returns true.
`vmtap_input` looks at the destination address: a group address (bit 0
of byte 0, so broadcasts and multicasts) is put into every open tap and
the stack gets it too; a unicast is put into the tap whose MAC it
names, and then the stack does not get it; any other unicast goes to
the stack alone, where the promiscuous card's frames for other machines
end as `drops not-us`. Putting a frame (`vmtap_put`) copies it into the
slot at `head`, stores its length and then moves `head` with an atomic
store, so the consumer sees a whole frame; a full ring (64 frames
between tail and head) or a frame longer than 1536 bytes is dropped
and counted. Only the pump puts frames, and only one pump runs at a
time (`net_pumping`), so every ring has one producer.

### The consumer

`vmtap_recv` takes the try-lock `reading` with an atomic compare and
swap and returns 0 when another context holds it: the guest's core and
the first core polling a halted guest may poll the same guest at once,
and the ring has room for one consumer only. With the lock it reads
the frame at `tail`, copies it when it fits into `max` bytes (else
counts it as dropped and goes on to the next), moves `tail` and gives
the lock back. Only `vmtap_recv` drains a ring.

## The card made promiscuous

`nic_use` takes `promisc: proc(bool) in net` as its ninth argument;
`nic_take` passes each driver's own, and a card without a driver keeps
`nic_promisc_none`, which does nothing. `nic_promisc(on)` keeps what was
asked in `nic_promisc_on` and calls the operation; `nic_promisc_state`
returns what was asked, not what the card did. `nic_use` sets it back
to false.

| Card | `promisc(true)` | `promisc(false)` |
| --- | --- | --- |
| virtio-net | `VIRTIO_NET_CTRL_RX_PROMISC` with data 1 on the control queue | the same with data 0 |
| e1000 (`e1000_promisc`) | RCTL read, UPE (0x8) and MPE (0x10) set, written back | UPE cleared; MPE stays, since the setup sets it at boot |
| igb (`igb_promisc`) | as the e1000 | as the e1000 |
| RTL8111/8168, RTL8125 (`rtl_promisc`) | AcceptAllPhys (0x01) set in RxConfig beside `RTL_RX_ACCEPT` | AcceptAllPhys cleared |

The receiver stays enabled throughout. `rtl_hw_start` writes
`rtl_rx_accept()`, so the RTL8168G's second setup once its link is up
keeps promiscuous mode (`rtl_promisc_on`).

### The virtio-net control queue

The driver takes `VIRTIO_NET_F_CTRL_VQ` (bit 17) and
`VIRTIO_NET_F_CTRL_RX` (bit 18) only when the device offers both, and
then `virtio_net_ctrl_setup` sets queue 2 up as the control queue on an
arena of its own (36 KiB); a size below 3 or above 1024 leaves the
queue off. `virtio_net_ctrl(class, cmd, data)` posts one chain of three
descriptors – the 2-byte header (class, command), the data byte, and a
device-writable ack byte preset to `0xFF` – notifies queue 2 and polls
the used ring up to `VIRTIO_CTRL_POLLS` (4096) times; QEMU answers
during the notify itself. The answer 0 (`VIRTIO_NET_OK`) is success.
`virtio_net_promisc` sends class 0 (`VIRTIO_NET_CTRL_RX`), command 0
(`VIRTIO_NET_CTRL_RX_PROMISC`) with 1 or 0.

Every port access of the driver goes through the hooks
`virtio_io_read(off, width)` and `virtio_io_write(off, width, v)`,
whose defaults are the old port accesses, and its log lines through
`virtio_log` (`net_klog`); host tests point them at a model device.

| Log line | When |
| --- | --- |
| `virtio-net: no control queue, the card cannot be made promiscuous` | once, at the first `promisc` call on a card without the control queue |
| `virtio-net: promiscuous mode refused` | the device answered something other than OK |
| `virtio-net: control command not answered, control queue off` | no answer within the polls; the queue is off from then on and later calls send nothing |

QEMU's virtio-net is promiscuous after its reset, and TamXOs sends no
command at boot, so the container's card takes every frame until the
first guest ends; TamXOs' stack drops what is not for it.

## The start

`vm_start_linux`, after the kernel and initrd are loaded and before
`vmpci_setup`, makes the guest's MAC with `vm_net_mac(k, mac)` and opens
its tap:

```
02:54:58:m3:m4:(m5 + 1 + slot)
```

`m0` to `m5` is TamXOs' MAC, read through `net_mac_copy` (`in any`,
enters `net`), and the last byte wraps modulo 256. The first byte sets
the locally administered bit and clears the group bit; `54:58` is "TX".
The last three bytes follow TamXOs' own, so two TamXOs machines on one
LAN give their guests different addresses, and the four slots of one
machine never meet. A guest started again in the same slot gets the
same MAC, and so the same lease. In the container TamXOs has
`52:54:00:12:34:56`, its first guest `02:54:58:12:34:57`.

`vmtap_open` returning `VMTAP_NONE` ends the start with `vm_end` and
`VM_START_NO_TAP` (9), which the shell names `vm: no free tap`;
otherwise `g.net.tap <- t + 1`. `vm_end` closes the tap when
`g.net.tap` is not 0 and sets it to 0, before it frees anything else,
so the device model finds no tap while the guest is taken apart.
`vm_start_hello` gets no card and no tap.

## The shell

`vm` lists a guest with a tap as `… disk 64M blk 310/42 net
02:54:58:12:34:57 rx 812 tx 455 262668K con 21345`: the MAC in capitals
with colons as `ifconfig` shows it (`shell_vm_put_mac`), then
`rx_frames` and `tx_frames`. `net` has a line after `tls sessions`:
`taps N promisc on|off`, the open taps and `nic_promisc_state`.

## The guest image

`docker/guest/make-guest.sh` unpacks `failover`, `net_failover` and
`virtio_net` after the disk's modules, in the order of `modules.dep`,
and `/init` loads them with `insmod`; `virtio_net` needs the other two.
`/init` also runs `ifconfig lo 127.0.0.1 up` and brings `eth0` up, so
udhcpc can send before its script ran. The applets gain
`udhcpc`, `wget`, `ar`, `tar`, `xz`, `unxz`, `ifconfig`, `route`, `ip`,
`ping`, `nslookup`, `hostname`, `rm`, `cp`, `mv`, `chmod`, `test` and
`[`. `/etc/udhcpc/default.script`, the path Debian's busybox looks in, sets
the address and netmask with `ifconfig` on `bound` and `renew`, the
default route with `route add default gw` (the old one removed first)
and writes `/etc/resolv.conf` from `$dns`; on `deconfig` it takes the
address away. `wget` in busybox speaks plain HTTP, which
`deb.debian.org` serves. Debian's `ld-linux-x86-64.so.2` and
`libc.so.6` are copied in, since `hello` and every other program of
Debian's packages is linked against glibc. The initrd grows to about
2.8 MB; the command line is unchanged.

## Tests

- `kernel/virt/tests/vmnet_test.tmxl`: the configuration and the features;
  transmit with the header in a descriptor of its own and with header
  and frame in one, the gathered bytes compared; dropped without a tap,
  used with length 0, INTx raised; a frame too long dropped; receive:
  nothing moves without a tap; with a tap from `vmtap_open` a frame from
  `vmtap_test_push` lands in the chain with a zero header and used
  length 74, and the interrupt is raised; a frame waits until the guest
  offers a buffer, then a notify of queue 0 delivers it into a single
  descriptor (used length 110); a short chain counts `rx_dropped` and
  is used with length 0; transmit through an open tap counts as sent or
  dropped.
- `kernel/net/tests/vmtap_test.tmxl`: a group MAC refused; open and
  close with the promiscuous calls seen through a fake `promisc` handed
  to `nic_use`; two taps; the ring filling to 64, refusing the 65th and
  wrapping over three rounds; a frame too long for the ring and one too
  long for the reader; through `net_poll`: a unicast for a tap stays
  away from the stack, a broadcast and a multicast reach both taps and
  the stack, any other unicast only the stack; sending with the link up
  and down, a runt, a closed tap; with every tap closed the old MAC
  reaches the stack again; a reopened tap has fresh counts; at most four
  taps.
- `kernel/tests/virtio_net_test.tmxl`: the model device reads the chain
  from the ring the driver placed, checks the lengths (2, 1, 1) and
  flags (NEXT, NEXT, WRITE), applies class 0 and command 0 and writes
  the ack and the used entry during the notify as QEMU does; on and off
  acknowledged with one notify each, 150 commands more wrap the
  64-entry rings; refused (logged, the queue stays on); unanswered (the
  driver gives up, turns the queue off, logs once, later calls send
  nothing); the features (no CTRL_VQ, CTRL_VQ without CTRL_RX, control
  queue size 0: neither feature taken or no queue, and one log line);
  the MAC, DRIVER_OK, the link status and one frame sent.
- `kernel/tests/e1000_test.tmxl`, `igb_test.tmxl`: RCTL from
  `0x04008012` to `0x0400801A` and back. `kernel/tests/rtl_test.tmxl`:
  RxConfig from `0xCF0E` to `0xCF0F` and back, and a whole setup while
  promiscuous keeping `0xCF0F`.
- `kernel/virt/tests/vmpci_test.tmxl`: the third device's header (ids,
  class `0x020000`, subsystem 1, BARs `0xC0C1` and `0xFEB03000`, line
  12), its queues, features and counts, and the layout without a disk
  (console in 1, net in 2). `kernel/virt/tests/vmvirtio_test.tmxl` (11): the
  net device's features and the guest's feature mask, the MAC and the
  status in the configuration at `0x14`, a transmit notify reaching
  `vmnet_kick`. `kernel/virt/tests/vmint_test.tmxl` (15): a guest with MSI-X
  on the card; a frame pushed through `vmtap_test_push` makes
  `vmint_pending` true and is taken as the queue's vector `0x47`.
  `kernel/tests/shell_test.tmxl` (16, 243, 244): `taps 0 promisc off`
  in `net`; the `net` part of the listing and none without a tap; `vm:
  no free tap`.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, nested), section 5c after
  the disk checks: `ifconfig eth0` shows `HWaddr 02:54:58:`; `udhcpc -i
  eth0 -n -q` reports `lease of … obtained` within 20 s and `ifconfig
  eth0` shows `inet addr:10.0.2.`; the guest mounts `/dev/vda` and
  makes `/mnt/pkg`; `wget -q -P /mnt $D/dists/trixie/Release` (with
  `D=http://deb.debian.org/debian`, so every line stays below 76
  columns) and `grep -m1 ^Codename:` shows `Codename: trixie` (the
  Release file says `Suite: stable`); the listing of
  `pool/main/h/hello/` into `/tmp/l`, the first `hello_*_amd64.deb`
  taken with `grep -o` and `head -1`, fetched into `/mnt`, `ar x` in
  `/mnt`, `tar xJf /mnt/data.tar.xz -C /mnt/pkg` (busybox's `tar xf`
  does not detect xz), `/mnt/pkg/usr/bin/hello` prints `Hello, world!`,
  `umount`; `vm` shows `net 02:54:58:… rx` and `tx` above 0; `net`
  shows `promisc on`. Section 8b runs `hello` again from the disk after
  the restart; section 9 checks `promisc off` after the last `vm stop`.
  `-NetSeconds` (60) bounds the fetches.

## Known limits of M60b

No local delivery: frames between two guests, or between a guest and
TamXOs' own address, go out through the card and are not looped back,
so they meet only when the network outside returns them. `promisc` in `net` is what was
asked: a virtio card without a control queue shows `promisc on`
although it did nothing, and its log line says so. A tap's ring holds
64 frames; while the guest is slow, or before its driver set
DRIVER_OK, further frames are dropped. The device offers only the MAC
and STATUS features: no checksum or segmentation offloads, no
mergeable buffers, no control queue (the guest cannot set its own
receive filter or change its MAC for the bridge), no link changes.
Linux's small receive buffers hold 10 + 1518 bytes, so a frame of 1519
to 1536 bytes (a VLAN-tagged full frame) counts as `rx_dropped`. Four
taps, one per guest slot. While a guest runs, the pump copies every
broadcast and multicast into each tap and looks at every frame the
promiscuous card takes. Frames move one copy at a time on both ways
(the card's buffer into the ring, the ring into guest memory), each on
the stack of the context that moves them.

## What comes next

M61, the connector: `virtio-vsock` for messages and shared memory for
bulk data between TamXOs and the guest, with the guest's memory a
space of its own in TamXL (`guest@T`), so that the checker allows
copying out of it and reading a value once, never a guest pointer used
or a place read twice; `lib/guest.tmxl` lets a program ask a service in
the guest.
