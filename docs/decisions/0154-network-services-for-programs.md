# ADR 0154 – Network services for programs

Status: accepted (1.25.0)

## Context

Programs reached the network only through a Linux guest. The kernel's
TCP served SSH, the web desktop, the forwarded ports and the echo, all
through `kernel/net/sock.tmxl`, which had no `connect`. A duel of two
games on two machines, a chat without a guest and small tools need TCP
of their own. TCP to the machine's own address did not work either:
`ip_send` sent such a packet to the card, and nobody answered.

## Decision

- **TCP only, no UDP.** TCP is whole (connections, resends, windows)
  and sends at once, without Nagle and without delayed ACKs. UDP has no
  table of bound ports and no receive queue; it comes when a program
  needs a broadcast or a lossy real-time stream.
- **No DNS.** A program connects to an IPv4 address in dotted form;
  `lib/sys.tmxl` brings `sys_ip_parse` and `sys_ip_text`.
- **Nothing waits.** Every service answers at once; a game asks once a
  frame, a tool sleeps between its rounds.
- **Handles of the program.** `kernel/netsys.tmxl` keeps a table of 16
  sockets with the owner's process id, the TCP handle, the port and a
  generation; the program sees `(slot + 1) | gen << 8`, never a TCP
  handle. The threads of a program share its sockets, and they close at
  its end: listeners at once with the connections waiting on them,
  connections in order.
- **Nine services, 64 to 72:** `LISTEN`, `ACCEPT`, `CONNECT`, `SEND`,
  `RECV`, `CLOSE` (in order with `c` 0, a reset with `c` 1), `STATE`,
  `INFO` and `ADDR`. They run on the first core in `proc_serve`, like
  the guest services, and copy in pieces of 4 KiB through a buffer of
  the kernel, so `net` never touches a program's memory.
- **Ports.** A program listens from port 1024 on, never on TamXOs' own
  ports (22, 80, 443, 5900, 7: `sock_reserved`, which the forwards into
  guests use too) and never where anyone listens. It connects to any
  port. `/etc/access` stays the switch of the system's services; `net`
  shows every socket of a program with its id and name.
- **Limits.** A program holds 4 connections and 2 listeners, all
  programs 4 listeners. All programs together hold at most
  `TCP_PROG_MAX` = 6 of the 16 TCP slots, waiting and closing ones
  included, and a program's port keeps one connection waiting
  (`TCP_PROG_BACKLOG`); further SYNs get RST. `TCP_MAX_CONNS` stays 16,
  `TCP_MAX_LISTEN` grows to 16.
- **The loop to the own address.** A packet to `net_ip` goes into a
  queue of 32 packets in `kernel/net/ip.tmxl`, which the pump delivers
  in `net_poll`, never from inside `ip_send`, since a delivery runs TCP
  again and would overwrite the buffers of the send that queued it.
  `127.0.0.0/8` means `net_ip`; without a card or an address there is
  no loop.
- **Errors:** 14 `NO_NET` (no card or no address), 15 `PORT` (below
  1024, TamXOs' own or taken), 16 `LIMIT` (a program's or all
  programs' limit), and 100 `ARG` as before.
- **Port 7300 in the containers.** `docker/run-qemu.sh` forwards TCP
  7300; the instances publish it as 7300, 7301 (`tamxos-next`) and 7302
  (`tamxos-arm`).

## Consequences

- Programs hold at most 6 TCP slots, so 10 stay for SSH, the web
  desktop and the forwards. A connection to a machine that vanished
  holds its slot until its resends give up; `sys_net_abort` frees it at
  once, and `TIME_WAIT` (2 s) counts to the programs' share.
- Two processes on one machine talk over the loop, and an ICMP echo to
  the own address is answered through it too. `net` shows the line
  `loop <delivered> dropped <dropped>`.
- No new way in `/etc/access`: whoever starts a program that listens
  decides.
- `programs/pingpong.tmxl` shows the services and serves the test
  `scripts/sockets-test.ps1`.
- No new language feature and no bootstrap: the services change
  `kernel/proc.tmxl` and `lib/sys.tmxl` only.
