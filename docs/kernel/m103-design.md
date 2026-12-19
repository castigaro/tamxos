# M103 – Network services for programs (1.25.0)

Programs use TCP over IPv4 through nine services, with handles of their
own, and two processes on one machine talk over a loop to the own
address (ADR 0154).

## Files

| File | Holds |
| --- | --- |
| `kernel/netsys.tmxl` | the programs' sockets: `NetsysSock`, `netsys_socks`, the services `netsys_sys_*`, `netsys_end`, `netsys_text`, the hooks `netsys_listen` to `netsys_ip` |
| `kernel/proc.tmxl` | `PROC_SYS_NET_*` 64–72, `PROC_E_NO_NET`, `PROC_E_PORT`, `PROC_E_LIMIT`, `ProcNetInfo`, the branches in `proc_serve`, `netsys_end` in `proc_end` |
| `kernel/net/sock.tmxl` | `sock_reserved`, `sock_listen_prog`, `sock_unlisten_prog`, `sock_connect_prog`, `sock_abort`, `sock_info`, `sock_addr`, `sock_loop_wake` |
| `kernel/net/tcp.tmxl` | `TCP_MAX_LISTEN` 16, `tcp_listen_prog`, `TcpConn.prog`, `tcp_listen_new`, `tcp_listen_is_prog`, `tcp_unlisten_drop`, `tcp_prog_count`, `tcp_pending`, `tcp_connect_prog`, `TcpInfo`, `tcp_info` |
| `kernel/net/ip.tmxl` | the loop queue: `ip_build`, `ip_loop_put`, `ip_loop_poll`, `ip_stat_loop`, `ip_stat_loop_drop` |
| `kernel/net/link.tmxl` | `net_loop_wait` |
| `kernel/net/net.tmxl` | `ip_loop_poll` in `net_poll`, the line `loop` of `net` |
| `kernel/virt/vmfwd.tmxl` | `vmfwd_reserved` asks `sock_reserved` |
| `lib/sys.tmxl` | `SYS_NET_*`, `NET_*`, `SYS_E_NO_NET`, `SYS_E_PORT`, `SYS_E_LIMIT`, `NetInfo`, `sys_net_*`, `sys_ip_parse`, `sys_ip_text` |
| `programs/pingpong.tmxl` | the example and the test program |
| `docker/run-qemu.sh`, `docker/compose.yml`, `docker/instance-*.env` | TCP 7300 forwarded, published as 7300, 7301 and 7302 |

## The services

`sys.call(n, p, b, c)`; every one answers at once.

| n | Name | p | b | c | Answer | Errors |
| --- | --- | --- | --- | --- | --- | --- |
| 64 | `LISTEN` | – | port | – | the listener's handle | `PORT`, `LIMIT` |
| 65 | `ACCEPT` | – | listener | – | a connection's handle, 0 when none waits | `ARG`, `LIMIT` |
| 66 | `CONNECT` | – | address `a<<24 \| b<<16 \| c<<8 \| d` | port | the handle, `NET_CONNECTING` until the peer answers | `ARG`, `NO_NET`, `LIMIT` |
| 67 | `SEND` | data | length, at most 65536 | handle | the bytes taken, 0 while the ring is full | `ARG` |
| 68 | `RECV` | buffer | room, at most 65536 | handle | the bytes copied, 0 when none wait | `ARG` |
| 69 | `CLOSE` | – | handle | 0 in order, 1 at once | 0 | `ARG` |
| 70 | `STATE` | – | handle | – | `NET_CONNECTING` 1, `NET_OPEN` 2, `NET_PEER_CLOSED` 3, `NET_CLOSED` 4, `NET_LISTENING` 5 | `ARG` |
| 71 | `INFO` | `@NetInfo` | handle | – | 0, with state, ports, the peer's address, `readable`, `queued` | `ARG` |
| 72 | `ADDR` | – | – | – | the machine's address, 0 without a card or an address | – |

A failed call answers `SYS_FAIL` and `sys_errno` gives the code: 14
`NO_NET` (no card or no address), 15 `PORT` (below 1024, TamXOs' own,
or anyone listens there), 16 `LIMIT`, 100 `ARG` (a handle that is not
the program's, a listener where a connection is needed, an address 0,
255.255.255.255 or 224.0.0.0/4, port 0 or above 65535, a length above
65536, a buffer outside the program).

TCP states map as: `SYN_SENT`, `SYN_RECEIVED` → `NET_CONNECTING`;
`ESTABLISHED` → `NET_OPEN`; `CLOSE_WAIT` → `NET_PEER_CLOSED` (what the
peer sent can still be read); every other state and a connection that
is gone → `NET_CLOSED`.

`SEND` and `RECV` copy through `netsys_piece`, 4 KiB at a time outside
the domain `net`, and stop at the first piece that is not taken or
filled whole. `proc_serve` checks the program's range first
(`proc_range_read` for `SEND`, `proc_range_ok` for `RECV` and `INFO`).

## Handles, owners, limits, ports

- `netsys_socks` holds 16 entries: owner's process id, TCP handle, the
  peer's address and port (a listener's port), generation, `used`,
  `listener`. A program's handle is `(slot + 1) | gen << 8`, never 0;
  freeing an entry raises its generation. The owner is the program's
  main entry, so its threads share the sockets.
- Only the first core touches the table: `proc_serve`, `proc_end` and
  the shell's `net`.
- A program holds 4 connections and 2 listeners (`NETSYS_CONNS`,
  `NETSYS_LISTENS`), all programs 4 listeners (`NETSYS_LISTENS_ALL`).
  `ACCEPT` beyond a program's 4 connections answers `LIMIT` and leaves
  the waiting connection waiting.
- A program listens from 1024 to 65535, never on `sock_reserved`'s
  ports (22, 80, 443, 5900, 7) and never where TamXOs, a forward into a
  guest or another program listens (`tcp_listen_new` answers
  `TCP_LISTEN_TAKEN`). It connects to any port; 127.0.0.0/8 is the own
  address.
- `sock_addr` gives programs the address only while a card runs the
  stack, so a machine without a card answers `NO_NET` and `ADDR` 0.

## The changes to TCP

- `TCP_MAX_LISTEN` 8 → 16, with `tcp_listen_prog` beside
  `tcp_listen_ports`. `tcp_listen` stays idempotent for the system and
  marks its ports as not a program's; `tcp_listen_new` refuses a port
  that listens.
- `TcpConn.prog` marks a program's connection: set by
  `tcp_connect_prog` and by a SYN to a program's port. `tcp_prog_count`
  counts the used slots with it, waiting, closing and `TIME_WAIT` ones
  included.
- A SYN to a program's port gets RST|ACK (`tcp_drop_total` + 1) when
  the port already keeps `TCP_PROG_BACKLOG` = 1 connection waiting
  (`tcp_pending`: not accepted, `SYN_RECEIVED`, `ESTABLISHED` or
  `CLOSE_WAIT`) or the programs hold `TCP_PROG_MAX` = 6 slots.
  `tcp_connect_prog` answers `TCP_NONE` at that share.
- `tcp_unlisten_drop` ends a program's listening and resets the
  connections on its port that nobody accepted.
- `TcpInfo` and `tcp_info`: state, ports, the peer's address,
  `readable` (`rx_tail − rx_head`) and `queued` (`tx_tail − tx_head`);
  false with `TCP_CLOSED` for a stale handle.

## The loop

```
ip_send(dst = net_ip)            (net_ip != 0)
  ip_loop_put                    ip_build into ip_tx_buffer, copy into slot tail % 32
                                 net_loop_wait <- 1, net_kick <- 1; full: dropped + 1, false
net_pump -> net_poll
  the card's frames
  ip_loop_poll(64)               copy slot head into ip_loop_rx, head + 1, ip_input
                                 packets the delivery queues go in the same round
                                 empty: net_loop_wait <- 0, else net_kick stays 1
  tcp_echo_poll
sock_send, sock_recv, sock_close, sock_abort, sock_connect_prog, sock_unlisten_prog
  after leaving net: net_loop_wait set -> net_send_wake, an idle core pumps
```

- Delivering inside `ip_send` would run `tcp_input` → `tcp_emit` again
  and overwrite `tcp_out_buf` and `ip_tx_buffer` of the outer call;
  the queue keeps every delivery in the pump.
- 32 slots of 1500 bytes. A full queue drops the packet like a lost
  frame; TCP resends it.
- `net` shows `loop <delivered> dropped <dropped>`; an ICMP echo to
  the own address is answered over the loop too.

## The end of a program

`proc_end` calls `netsys_end(p.pid)` after `virt_streams_close`: every
listener of the program stops at once with the connections waiting on
it (`sock_unlisten_prog`), every connection closes in order
(`sock_close`: FIN once the send ring is empty). Their TCP slots count
to the programs' share until TCP frees them.

## The shell

`net` (help: "network stack counters and programs' sockets") ends with
a line per program socket:

```
loop 4761 dropped 0
...
program 30 pingpong listen 7300
program 39 pingpong 127.0.0.1:7300 open
program 30 pingpong 10.0.2.15:49160 open
```

A listener shows its port, a connection the peer's address and port
and `connecting`, `open`, `peer-closed` or `closed`.

## pingpong

`start /programs/pingpong.tmxl serve <port> [seconds]` echoes up to
four clients; `ask <ip> <port> <count>` sends records of 16 bytes
(number and time) one after the other and logs `pingpong: ok <count>
total <ms> median <ms> max <ms> mean <microseconds> us`; `hold <ip> <port>
<seconds>` keeps a connection open and logs `closed by peer` when the
other side ends; `bulk <ip> <port> <KiB>` sends a block through the
echo and checks it. It yields while something moved within the last 20
ms and sleeps a tick otherwise, since 50 empty rounds pass in well under
a millisecond and a tick's sleep held every round trip up by 10 ms.
Programs see the time in steps of 10 ms, so `median` and `max` are 0 or
10 below that; `mean` is the total divided by the count.

## Tests

- `ip_icmp_udp_test` 46–48: a datagram and a ping to the own address
  make no frame and wait in the queue; the poll delivers them and the
  ping's answer in one round; the 33rd packet without a poll is dropped
  and counted, the poll takes the 32 a burst at a time.
- `loop_test` (new): a connection to the own address over the real
  hooks (`net_tcp_output`, `net_tcp_input`), no frame on the card;
  100 KiB each way; the backlog of one; the share of six slots and a
  SYN to a program's port at the limit; `tcp_unlisten_drop`; 64 KiB
  each way with every tenth segment lost on each side; the close and
  `TIME_WAIT`.
- `tcp_test` 31–33: `tcp_listen_new` (`OK`, `TAKEN`, `FULL` at 16),
  `tcp_listen` idempotent, `tcp_info`, the RST at the share and the
  backlog, `tcp_unlisten_drop`.
- `netsys_test` (new): the services over a model of the sockets:
  ports, limits, handles of others and of an old generation, connect's
  checks, 100 KiB in pieces both ways, the states, close in order and
  at once, a program's end, the lines of `net`.
- `proc_test` 470: a program through the real services in a host test
  without a card: listener, refused ports, `NO_NET`, the address
  helpers, and its end closes the listener it left open.
- `shell_test` 16: the `loop` line of `net`; `front_test` counts the
  declarations of `tcp.tmxl`. With this round `shell_test` needed 16399
  symbols, more than the 16384 of the compiler in TamXL, and failed on
  TamXOs with `too many symbols`; it now types its most repeated lines
  through string constants and a helper and needs 16315.
- `scripts/sockets-test.ps1`: on one machine serve, the refused ports
  22, 80, 1023, 5900 and a second 7300, `ask` over 127.0.0.1 and the
  own address, `bulk` over the loop, a client from the developer
  machine on the program port, three `hold`s and a fourth refused, the
  end after `kill`; with `-Peer arm` `tamxos-next` ↔ `tamxos-arm` over
  the Docker host, with `-Peer <address>` two real machines.

## Measured

| | |
| --- | --- |
| `tamxos-next`, `ask` over 127.0.0.1, 200 round trips | 20 ms, about 0.1 ms each |
| `tamxos-next`, `bulk 1024` over the loop | 130 ms, 7.7 MiB/s |
| developer machine → `tamxos-next` on 7301, 100 records | median 1.17 ms |
| developer machine → `tamxos-next`, 1 MiB through the echo in pieces of 16 KiB | 609 ms |
| `tamxos-next` → `tamxos-arm` over the Docker host's address, `ask` 200 / `bulk 1024` | 110 ms (0.55 ms each) / 250 ms |
| `tamxos-arm` → `tamxos-next` over the Docker host's address, `ask` 200 / `bulk 1024` | 100 ms (0.5 ms each) / 460 ms |
| the Lenovo, `ask` over 127.0.0.1 / its own address, 200 round trips | 20 ms / 30 ms |
| the Lenovo, `bulk 1024` over the loop | 370 ms, 2.7 MiB/s |
| developer machine → the Lenovo on 7300, 100 records / 1 MiB through the echo | median 1.80 ms / 549 ms |
| `tamxos-next` → the Lenovo, `ask` 200 / `bulk 1024` | 50 ms (0.25 ms each) / 100 ms |
| the Lenovo → the Pi, `ask` 200 / `bulk 1024` | 20 ms (0.1 ms each) / 30 ms |
| the Pi → the Lenovo, `ask` 200 / `bulk 1024` | 30 ms (0.15 ms each) / 170 ms |

## Limits

- No UDP, no DNS, no IPv6, no TLS for programs, no waiting on several
  handles.
- At most 6 TCP slots for all programs; a connection to a vanished
  machine holds its slot until its resends give up (about 4 minutes),
  unless the program aborts it.
- The services run on the first core; a program that polls in a tight
  loop costs the first core a service call per round.
- A container's program port is reached from outside only as 7300,
  7301 and 7302 on the Docker host.
