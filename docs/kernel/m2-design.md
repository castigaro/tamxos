# M2 design – network

The contract between the M2 network modules. Everything lives under
`kernel/net/`, written in TamXL v0 (see `docs/language/overview.md`,
including the `u16be`/`u32be` storage types). The ground rules of
`docs/kernel/m1-design.md` apply: no serial output outside `_print`
procedures, host tests under `kernel/net/tests/`, selftests without
printing.

## Environment

QEMU's user network: the kernel has the static address `10.0.2.15/24`,
gateway `10.0.2.2` (which also answers ICMP echo), DNS `10.0.2.3`. Port
forwards: host 22 → guest 22, 80 → 80, 7 → 7 (TCP echo). The container
publishes them as 2222, 8080 and 7007. Outside tests reach the echo server
with `scripts/echo-test.ps1`.

## Shared base (already in the tree)

- `config.tmxl`: `NET_IP`, `NET_GATEWAY`, `NET_NETMASK` (host-order `u32`),
  `ETH_MTU`, `ETH_HEADER_LEN`, `ETH_FRAME_MAX`, `static net_mac: [u8; 6]`
  (filled by the driver), `ip_in_subnet(ip) -> bool`.
- `link.tmxl`: `link_send_frame(frame: @u8, len: u64)` sends a complete
  Ethernet frame through the hook `static link_send: proc(@u8, u64)`. Tests
  point the hook at a capture procedure; `net_init` points it at the driver.
- `checksum.tmxl`: `checksum_sum(start, data, len) -> u64`,
  `checksum_pseudo(start, src, dst, proto, len) -> u64`,
  `checksum_finish(sum) -> u16`, `checksum(data, len) -> u16`.

## Conventions

- IP addresses are host-order `u32` in procedure signatures and statics;
  headers store them in `u32be` fields. Ports are `u16`, in headers `u16be`.
- Headers are records with big-endian fields reached through pointers into
  the packet buffer: `h = trust @IpHeader pkt`, then `h.total_len <- 40`.
- Layers call downwards directly (`ip_send` calls `eth_send`, `eth_send`
  calls `link_send_frame`). Calls that cross between the two agents go
  through hook statics so each part compiles and tests alone; `net_init`
  (lead) connects them:
  - `tcp.tmxl` sends with `static tcp_output: proc(u32, @u8, u64) -> bool`
    (dst ip, segment, len), initialized to a local dummy that returns
    false; `net_init` sets it to `ip_send_tcp`.
  - `ip.tmxl` hands TCP segments to `static ip_tcp_input: proc(u32, u32, @u8,
    u64)` (src ip, dst ip, segment, len), initialized to a local dummy;
    `net_init` sets it to `tcp_input`.
- Time is passed in: `tcp_tick(now: u64)` receives `arch_ticks()` (100 Hz)
  from the lead's `net_tick`; the modules never call `pit_*` themselves.
- Every module keeps counters (`*_rx_count`, `*_tx_count`, `*_dropped`)
  with query procedures, so the lead's `net_selftest` and `net_print` can
  report without the modules printing.
- Sequence arithmetic for TCP uses `u32` with wrapping and the comparison
  `(a - b) as i32 < 0`.
- All buffers are statics; no heap use in the stack.

## Modules

### eth.tmxl (agent B)

- `record EthHeader dst: [u8; 6] src: [u8; 6] ethertype: u16be end`
- `const ETHERTYPE_IPV4: u16 = 0x0800`, `const ETHERTYPE_ARP: u16 = 0x0806`
- `static mac_broadcast: [u8; 6]` (all 0xFF), `mac_equal(a: @u8, b: @u8) ->
  bool`, `mac_copy(dst: @u8, src: @u8)`
- `proc eth_input(frame: @u8, len: u64) in any` – parses the header and
  calls `arp_input` or `ip_input` with the payload; counts unknown types.
- `proc eth_send(dst: @u8, ethertype: u16, payload: @u8, len: u64) -> bool
  in any` – builds the frame in a static buffer with `net_mac` as source and
  calls `link_send_frame`.

### arp.tmxl (agent B)

- `record ArpPacket` (28 bytes: htype, ptype, hlen, plen, oper, sha, spa,
  tha, tpa with be fields where wider than a byte).
- A table of 8 entries; `arp_lookup(ip: u32, mac_out: @u8) -> bool`,
  `arp_request(ip: u32) -> bool` (sends a broadcast request),
  `arp_resolve(ip: u32, mac_out: @u8) -> bool` (lookup, else request and
  return false), `arp_input(pkt: @u8, len: u64)` (answers requests for
  `NET_IP`, learns replies and requests), `arp_learn(ip, mac)`.

### ip.tmxl (agent B)

- `record IpHeader ver_ihl: u8 tos: u8 total_len: u16be id: u16be
  flags_frag: u16be ttl: u8 proto: u8 checksum: u16be src: u32be dst: u32be
  end` (20 bytes). `IP_PROTO_ICMP = 1`, `IP_PROTO_TCP = 6`, `IP_PROTO_UDP =
  17`.
- `proc ip_input(pkt: @u8, len: u64) in any` – validates version, header
  length, checksum, destination (`NET_IP` or broadcast) and dispatches to
  `icmp_input(src, dst, payload, len)`, `udp_input(...)` or the TCP hook.
- `proc ip_send(dst: u32, proto: u8, payload: @u8, len: u64) -> bool in
  any` – fills the header in a static buffer, picks the next hop (`dst`
  inside the subnet, else `NET_GATEWAY`), resolves it with `arp_resolve`
  (returns false when unresolved; the caller retries later) and calls
  `eth_send`.
- `proc ip_send_tcp(dst: u32, seg: @u8, len: u64) -> bool in any` – the
  TCP hook target.

### icmp.tmxl (agent B)

- Echo requests to `NET_IP` get a reply. `icmp_ping(dst: u32, seq: u16) ->
  bool` sends an echo request with a 32-byte payload; `icmp_reply_count()
  -> u64` and `icmp_last_reply_seq() -> u16` let the lead's selftest verify
  a reply from the gateway.

### udp.tmxl (agent B)

- `record UdpHeader src_port: u16be dst_port: u16be len: u16be checksum:
  u16be end`
- `proc udp_send(dst: u32, src_port: u16, dst_port: u16, payload: @u8, len:
  u64) -> bool` with a pseudo-header checksum; `proc udp_input(src: u32,
  dst: u32, pkt: @u8, len: u64)` – datagrams to port 7 are echoed back,
  everything else is counted and dropped.

### tcp.tmxl (agent A)

- `record TcpHeader src_port: u16be dst_port: u16be seq: u32be ack: u32be
  data_off: u8 flags: u8 window: u16be checksum: u16be urgent: u16be end`
  (20 bytes), flags `TCP_FIN 1`, `TCP_SYN 2`, `TCP_RST 4`, `TCP_PSH 8`,
  `TCP_ACK 16`.
- States as constants (`TCP_CLOSED`, `TCP_LISTEN`, `TCP_SYN_SENT`,
  `TCP_SYN_RECEIVED`, `TCP_ESTABLISHED`, `TCP_FIN_WAIT_1`, `TCP_FIN_WAIT_2`,
  `TCP_CLOSE_WAIT`, `TCP_CLOSING`, `TCP_LAST_ACK`, `TCP_TIME_WAIT`).
- A table of 8 connections (`TcpConn` records) with local/remote ports and
  ip, send and receive sequence state, a 4 KiB receive ring, a 16 KiB send
  ring, a Go-Back-N send window of up to 8 segments (since M5; stop-and-wait
  before), retransmission timer (RTO 50 ticks, 6 attempts, then abort with
  RST), fast retransmit on three duplicate ACKs, and a TIME_WAIT of 200
  ticks.
- API: `tcp_listen(port: u16) -> bool`, `tcp_connect(ip: u32, port: u16) ->
  u64` (connection id or `TCP_NONE`), `tcp_send(conn: u64, data: @u8, len:
  u64) -> u64` (bytes accepted into the send ring), `tcp_recv(conn: u64,
  buf: @u8, max: u64) -> u64`, `tcp_close(conn: u64)`, `tcp_state(conn: u64)
  -> u64`, `tcp_input(src: u32, dst: u32, seg: @u8, len: u64) in any`,
  `tcp_tick(now: u64) in any`, `tcp_accept(port: u16) -> u64` (an
  established connection for the port not yet handed to the application,
  or `TCP_NONE`).
- The echo application: `tcp_echo_poll()` moves received bytes of every
  accepted connection on port 7 back into its send ring and closes when
  the peer closed. The lead calls it from `net_poll`.
- Segments received out of order are dropped (the peer retransmits);
  the receive window is the free space of the receive ring; the checksum
  of every received segment is verified.

### virtio_net.tmxl and net.tmxl (lead)

- `virtio_net_init() -> bool in boot`, `virtio_send(frame: @u8, len: u64)`,
  `virtio_recv(buf: @u8, max: u64) -> u64`, the IRQ handler at vector 43.
- `net_init() in boot` connects the hooks and the driver, `net_poll() in
  any` drains received frames into `eth_input` and runs `tcp_echo_poll`,
  `net_tick() in any` runs `tcp_tick(arch_ticks())`, `net_selftest()` and
  `net_print()`.

## Host tests

- `tests/eth_arp_test.tmxl`, `tests/ip_icmp_udp_test.tmxl` (agent B): capture
  frames through `link_send`, feed crafted frames into `eth_input`, check
  ARP replies and learning, ICMP echo replies, UDP echo, IP checksums,
  routing to the gateway MAC.
- `tests/tcp_test.tmxl` (agent A): a scripted peer: SYN → SYN-ACK fields,
  ACK → ESTABLISHED, data → ACK and echoed data, retransmission after
  `tcp_tick` advances, FIN handshake, RST on a closed port, active open
  through `tcp_connect`.
