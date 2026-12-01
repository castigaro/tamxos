# ADR 0087 – virtio-net for the guest

Status: accepted (0.47.0)

## Context

ADR 0086 gave the Linux guest a PCI bus with a disk and a console; M60
of roadmap 5 asks for more: the guest installs a package over the
network, writes its disk and finds the files after a restart. M60b, the
second half of M60, gives the guest a network card. The bus, the legacy
transport and the interrupt paths of M60a carry it unchanged; the
questions were where the guest's frames go, how TamXOs' card takes
frames that are not for TamXOs, how a frame that the pump receives on
the first core or on any other core reaches a device model that runs on
the guest's core, how a halted guest learns of it, where the guest's
address comes from, and what the guest needs to run a program from one
of Debian's packages.

## Decision

- **A bridge with a MAC of the guest's own, not NAT and not a shared
  MAC.** Each guest's card has the address `02:54:58:m3:m4:(m5 + 1 +
  slot)` (locally administered, made from TamXOs' MAC `m0` to `m5`, so
  two machines on one LAN give their guests different addresses), and
  its frames leave through TamXOs' card unchanged. The guest is a
  machine of its own on the LAN: it gets its address from the LAN's DHCP
  server, answers ARP for it, and its TCP connections never touch
  TamXOs' stack. NAT in TamXOs' stack would have needed a translation
  table, port mapping, checksum rewriting for TCP and UDP and a second
  copy of the stack's state for every connection, all inside `net` on
  the hot path, and the guest could not be reached from the LAN. A
  shared MAC (the guest behind TamXOs' own address, split by IP) would
  have needed the same split by address and port, broken ARP and DHCP
  (one MAC, two clients) and left the guest's address in TamXOs' hands.
  The bridge costs one comparison of six bytes per received frame.
- **The card becomes promiscuous through the driver contract and the
  frames are filtered in software.** `nic_use` takes a ninth operation,
  `promisc(on)`, and `nic_promisc` calls it with the first tap opened
  and the last one closed. virtio-net has no receive filter registers:
  the driver negotiates `VIRTIO_NET_F_CTRL_VQ` and `VIRTIO_NET_F_CTRL_RX`
  when both are offered, sets queue 2 up as the control queue and posts
  the command `VIRTIO_NET_CTRL_RX` / `VIRTIO_NET_CTRL_RX_PROMISC` with
  one data byte and polls for its ack. The e1000 and the igb set the
  unicast and multicast promiscuous bits of RCTL (UPE 0x8, MPE 0x10)
  with a read-modify-write that keeps the receiver running; the Realtek
  sets AcceptAllPhys (0x01) in RxConfig beside its other accept bits
  and keeps it through its second setup. A unicast filter with the
  guests' addresses (the Intel cards' receive address registers) would
  have been gentler on a busy LAN, but every card has it differently
  and virtio-net has none; promiscuous mode is one bit everywhere, and
  `vmtap_input` filters by the destination address anyway. The card is
  promiscuous only while a tap is open.
- **The taps are shared rings with atomic indexes, filled inside `net`
  and drained from any context.** `kernel/net/vmtap.tmxl` holds four
  taps in one `shared` static: per tap the MAC, an open flag, a reader's
  try-lock, a head and a tail counting frames, three counts, and a ring
  of 64 frames of up to 1536 bytes. The pump is the only producer:
  `net_poll` hands every received frame to `vmtap_input` before
  `net_rx_hook`; it copies a unicast into the tap of its destination and
  a broadcast or multicast into every open tap, and a unicast for a tap
  does not reach the stack. The device model is the consumer: it runs on
  whichever core runs the guest, outside `net`, and takes frames with
  `vmtap_recv`, whose try-lock keeps two contexts from draining one ring.
  The pump may run on any core and the guest's core is not known when a
  frame arrives, so a queue owned by either side, or a lock that the
  pump would wait for, would not do; a ring with one producer and one
  consumer needs neither. A halted guest is woken the way every other
  device wakes it: `vmint_poll` calls `vmnet_poll` first, which moves
  waiting frames into the receive queue and raises the device's
  interrupt, and the first core's `proc_halt_wakes` sees it pending.
  The guest's frames go the other way synchronously: the transmit
  notify enters `net` for `link_send_frame`, as M60a's disk enters `fs`.
- **The guest does its own DHCP.** TamXOs gives the guest no address;
  busybox's `udhcpc` asks the LAN's DHCP server (QEMU's user network in
  the container, which serves several MACs, the router on the Lenovo),
  and a script in the guest image sets the address, the default route
  and the name servers. TamXOs' DHCP client and the guest's stay apart,
  since they speak for different MACs.
- **The guest image carries Debian's glibc.** The test runs a program
  from one of Debian's packages, and Debian builds `hello` against
  glibc; the helper copies `ld-linux-x86-64.so.2` and `libc.so.6` from
  its Debian image into the initramfs beside busybox, which stays
  static. A guest with a package manager would need a root file system;
  the loader and the C library are enough for the test and cost about
  2 MB of initrd.

## Consequences

- A Linux guest has `eth0` with its own MAC; `udhcpc -i eth0` gets a
  lease, `wget` fetches the Release file of trixie and Debian's `hello`
  package from `deb.debian.org` onto the guest's disk, `ar` and `tar`
  unpack it there, `/mnt/pkg/usr/bin/hello` prints `Hello, world!`, and
  after `vm stop` and a new `vm start` it prints it again from the disk.
  `vm` lists `net <MAC> rx N tx N`, the shell's `net` a line `taps N
  promisc on|off`; `ping` and SSH to TamXOs keep working while the card
  is promiscuous. `scripts/vm-linux-test.ps1` checks it on `tamxos-next`.
- Every driver of the contract has a `promisc` operation; a new driver
  must bring one. The virtio-net driver reaches its registers through
  the hooks `virtio_io_read` and `virtio_io_write`, so it has a host
  test on a model device like the other drivers.
- While a guest runs, the pump copies every broadcast and multicast
  into each tap and looks at every frame the promiscuous card takes,
  frames for other machines on the LAN included; on a busy LAN that is
  work for the pump that ends with the last guest.
- Known limits of M60b: no local delivery – frames between two guests,
  or from a guest to TamXOs' own address, go to the card and are not
  looped back, so they meet only if the network outside returns them;
  the state that `net` shows is what was asked of the card, so a virtio
  card without a control queue shows `promisc on` although it did
  nothing (its log line says so); a ring holds 64 frames and drops the
  rest while the guest is slow or before its driver is ready; the
  device offers only the MAC and STATUS features (no checksum or
  segmentation offloads, no mergeable buffers, no control queue), so
  Linux's small receive buffers hold 1518 bytes and a frame of 1519 to
  1536 bytes is dropped as `rx_dropped`; four taps, one per guest slot.
- M61 adds the connector between TamXOs and the guest.
