# M53c – The network

ADR 0071 decides the shape; this page holds the details. Version 0.32.0.
M53c is the third of four rounds of "the kernel on all cores": after the
compiler (M53) and the file system (M53b) the network stack, its cards
and TLS become the domain `net`, which any core pumps. The desktop and
its input (M53d) follow.

## The domain

```
domain net after mem, rand          the cards, the stack, TLS
```

| File | In `net` |
| --- | --- |
| `kernel/net/virtio_net.tmxl`, `e1000.tmxl`, `igb.tmxl`, `rtl8169.tmxl`, `nic.tmxl` | the drivers after their PCI part; `nic_take`, `nic_announce`, `nic_ack` |
| `kernel/net/link.tmxl`, `eth.tmxl`, `arp.tmxl`, `ip.tmxl`, `icmp.tmxl`, `udp.tmxl`, `tcp.tmxl`, `dhcp.tmxl`, `config.tmxl` | the stack; `net_klog`, `net_ticks`, `net_map_none` |
| `kernel/net/tls.tmxl`, `tlssock.tmxl` | TLS 1.3 and the TLS sockets |
| `kernel/net/net.tmxl` | `net_start`, `net_pump`, the selftests, `NetText` and the text of `net`, `netloss` and the boot lines |

Outside the domain: `kernel/net/sock.tmxl` (the socket calls),
`kernel/netcore.tmxl` (who pumps), `kernel/net/remote.tmxl` (the web
desktop), `kernel/ssh/` (SSH), `kernel/access.tmxl`. The host name in
`config.tmxl` stays under its own lock.

## The boot

```
kmain (boot)                         in net
  probes: PCI command (and ASPM)      e1000_start, igb_start, rtl_start, virtio_net_start
  e1000_map, igb_map, rtl_map <- pci_map_uncached (trust)
  nic_init                            nic_take(kind) -> device
  nic_msi(device) on the first core   nic_announce(kind, msi)
  net_init                            net_start: hooks, port 7, DHCP at boot
  tls_keys_init, kernel_tls_to_net    tlssock_keys(cert, key)
  smp_init: net_irq_wake, net_send_wake
  selftests                           nic_selftest, net_link_test, net_icmp_test, tcp_selftest, net_print
```

## Who pumps

```
first core, main loop               a core
  net_pump_first: every round         core_loop: before it takes an entry, and
    (skipped while a pump runs)         instead of sleeping while net_kick is set
                                      core_run: after every slice
                                      core_trap: a wake while net_kick is set
                                        ends the slice
card interrupt (vector 48/49/43, first core): net_irq
  net_kick <- 1, irq_wake
  net_wake_core: only while the first core runs a program:
    a sleeping core  -> IPI 52, it pumps
    else a busy core -> IPI 52, its slice ends, it pumps, the slice goes on
  (the search starts one core further each time)
proc_poll, before a slice of the first core: net_kick set -> net_wake_core
a core's pump that moved something  -> IPI 51 to the first core
```

- `net_due()`: `net_kick` is set, or `arch_ticks` differs from
  `net_pump_tick`, the tick at which the timers last ran.
- `net_pumping` lets one pump run; the others return at once.
- `cores` counts the pumps that moved frames or records: `net N` on
  every processor.
- `sock_send` of TLS data wakes a sleeping core (`net_wake_idle`) to seal
  it.

## The pump

```
net_pump (in net):
  net_kick <- 0
  nic_ack()                  the card's causes, so its next frame interrupts again
  net_poll()                 every frame in the ring through eth_input; tcp_echo_poll
  once per tick              tcp_tick, dhcp_poll
  tlssock_pump()             every TLS session: TCP in, records to plaintext,
                             plaintext to records, TCP out, the close
```

## The sockets

A handle is a TCP connection's (`slot | gen << 8`) or, with
`TLSSOCK_FLAG`, a TLS socket's. `sock_accept`, `sock_accept_tls`,
`sock_recv`, `sock_send`, `sock_close`, `sock_state`, `sock_peer_closed`,
`sock_listen`, `sock_unlisten`, `sock_listening`, `sock_udp_echo`,
`sock_udp_echo_on`, `sock_tls_keys`, `sock_ip`, `sock_nic_name`,
`sock_status_text` and `sock_loss_text` each enter `net` once.

## TLS sockets

| Field | What |
| --- | --- |
| `tin`, `tin_len` | ciphertext from TCP, one record of the largest size and the next one's start |
| `plain`, `plain_pos`, `plain_len` | decrypted bytes the owner has not read |
| `send`, `send_len` | plaintext the owner sent, sealed by the pump |
| `tout`, `tout_len` | records for TCP |
| `closing`, `failed`, `done` | the owner closed it; the handshake or a record failed; close_notify or the alert is queued |

- `tlssock_close`: the rest of `send` is sealed, close_notify follows,
  then TCP closes; a session that never finished its handshake closes at
  once.
- `tlssock_state` is `TCP_CLOSED` once the session failed, so the web
  desktop lets its viewer go while the alert still goes out.
- A connection that is gone frees its slot; the owner's handle is stale
  from then on (`gen`).
- Six slots for four viewers, since a closing session waits for its
  last records.
- `tlssock_tcp_*` are the TCP calls of the sessions, which host tests
  replace.

## Measured on tamxos-next

| | idle | every core running `par spin 16` |
| --- | --- | --- |
| TCP echo, median of 40 | 2.21 ms | 1.88 ms |
| 2 MiB through the TCP echo | 21.1 MiB/s | 17.0 MiB/s |
| the viewer page over HTTPS from the server's curl, mean of 10 | 21.8 ms | 31.0 ms |
| 4 MiB scp round trip | 18.4 s | 17.8 s |
| pumps on the cores that moved something | – | 1499, on all three |

Before M53c, under the same load: the echo answered in 3.1 ms against
2.6 ms idle, 1 MiB through it came at 3.0 MiB/s against 8.3 MiB/s idle.

## Two findings

- The old main loop called the timers every round, and DHCP's poll read
  the virtio link register each time. That read exits to QEMU and paced
  the guest against QEMU's transmit work; with the timers once per tick
  the echo's bursts overflowed the 32 transmit buffers, and each drop
  cost a retransmit timeout (1 MiB/s). virtio-net now sends from 256
  buffers, as many as it receives into.
- A card that interrupted after the first core's pump and before its
  next program slice found `proc_current` still unset, woke no core and
  waited the whole slice; `proc_poll` now wakes a core before a slice
  while `net_kick` is set.

## Limits

- SSH's encryption runs on the first core, inside its sessions; only
  their TCP is the domain's.
- A pump holds `net` while it works: a TLS handshake for its signature,
  a full ring for its frames; the first core's socket calls wait for
  it.
- The cards interrupt the first core; a core pumps when it is woken or
  between slices.

## Tests

- Host tests of the stack (`tcp_test`, `ip_icmp_udp_test`,
  `eth_arp_test`, `dhcp_test`, `tls_test`, `fuzz_net_test`) run inside
  `enter net`; `fuzz_tls_test` holds the TLS part of the old
  `fuzz_web_test`.
- `e1000_test`, `igb_test` and `rtl_test` check the PCI part of the
  probe once on the first core and the rest on a model device in the
  domain.
- `remote_tls_test` drives a TLS socket over a connection in memory
  (`tlssock_tcp_*`) with the web desktop on top.
- `scripts/net-cores-test.ps1` on `tamxos-next`: `par spin 16` keeps
  every core busy while the TCP echo, a transfer through it, HTTPS
  pages and a 4 MiB scp round trip are measured against idle, and
  `cores` shows the pumps on at least two cores.

## Notes from later rounds

- Rule: code outside `net` uses only `kernel/net/sock.tmxl` (`sock_*`);
  the domain's hooks are typed `in net`, it logs through `net_klog` and
  reads the clock through `net_ticks`.
- SSH and the web desktop stay on the first core and use the sockets;
  `kernel/net/remote.tmxl` keeps no TLS state.
- Constant tables that several domains pass by address are `shared`
  (the X25519 and P-256 constants, the X.509 OIDs); tables only `net`
  uses are `in net`.
- Names: `virtio_net_start` and `virtio_net_finish` are the virtio-net
  probe's parts in the domain; `core_net_pump` in `kernel/netcore.tmxl`
  is a core's pump. `net` shows a `tls sessions` line.
- Host tests: the stack's tests run their body inside `enter net`
  (`t_main`); the drivers' tests probe the PCI part once from `kmain`
  and the rest on a model device `dev0` in the domain (`t_probe`,
  `e1000_start`, `igb_forget`, `rtl_forget`).
- M103 (ADR 0154, [m103-design.md](m103-design.md)): `sock_listen_prog`,
  `sock_unlisten_prog`, `sock_connect_prog`, `sock_abort`, `sock_info`
  and `sock_addr` serve the programs' sockets of `kernel/netsys.tmxl`;
  `sock_reserved` names TamXOs' own ports. `net_poll` delivers the
  packets to the own address from IP's loop queue after the card's
  frames (`ip_loop_poll`), and the socket calls wake an idle core while
  some wait (`net_loop_wait`, `sock_loop_wake`).
