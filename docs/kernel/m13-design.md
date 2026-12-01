# M13 design – network robustness

M13 gives TCP measured timeouts, congestion control and window probes,
adds a loss switch, enlarges the buffers that limit throughput, and lets
four desktop viewers watch at once (ADR 0019). Starting point, measured
with 2 MiB on the home server: SFTP up 832 KB/s, down 1317 KB/s; `scp -O`
up 589 KB/s, down 1428 KB/s.

## TCP (agent A, `kernel/net/tcp.tmxl`, `kernel/net/net.tmxl`, shell)

- Connections and rings: `TCP_MAX_CONNS` 16, receive ring 16384 bytes,
  send ring 65536 bytes; the fixed `TCP_SEND_WINDOW` cap goes away.
- New `TcpConn` fields: `srtt`, `rttvar`, `rto` (ticks), `rtt_seq`,
  `rtt_start`, `rtt_on` (one timed segment), `cwnd`, `ssthresh` (bytes),
  `recovering` (fast recovery), `recover` (the `snd_max` at entry),
  `persist_on`, `persist_deadline`, `backoff`.
- Timer (RFC 6298, ticks of 10 ms): initial RTO 100; first sample R:
  SRTT = R, RTTVAR = R/2; later RTTVAR = 3/4 RTTVAR + 1/4 |SRTT − R|,
  SRTT = 7/8 SRTT + 1/8 R (keep both scaled by 8 to stay in integers);
  RTO = SRTT + max(1, 4·RTTVAR), clamped to 20 … 6000. A segment is timed
  when it is sent new and nothing is timed; the sample is taken when an
  ACK covers `rtt_seq`; a retransmission cancels the timing (Karn). Each
  retransmission timeout doubles the RTO (up to 6000) and counts toward
  `TCP_MAX_RETRIES`, now 8; a new ACK restores the computed RTO.
- Congestion (RFC 5681): `cwnd` starts at 10·MSS, `ssthresh` at 65535.
  On an ACK of new data: in slow start (`cwnd < ssthresh`) `cwnd +=
  min(acked, MSS)`, otherwise `cwnd += max(1, MSS·MSS / cwnd)`. Three
  duplicate ACKs: `ssthresh = max(flight / 2, 2·MSS)`, retransmit the
  head segment, `cwnd = ssthresh + 3·MSS`, enter recovery; each further
  duplicate ACK adds MSS; an ACK beyond `recover` leaves recovery with
  `cwnd = ssthresh` (a partial ACK retransmits the next head segment and
  stays). A timeout: `ssthresh = max(flight / 2, 2·MSS)`, `cwnd = MSS`,
  leave recovery, Go-Back-N from `snd_una` as today. The send window is
  `min(cwnd, snd_wnd, ring)`.
- Persist: when data waits, nothing is in flight and the peer's window is
  zero, start the persist timer at the current RTO; on expiry send one
  byte at `snd_una` beyond the window (a probe), double the interval up
  to 6000, and keep probing until the window opens; a window update stops
  it and sending resumes.
- Loss switch in `net.tmxl`: `net_loss_set(per_mille: u64)`,
  `net_loss_get()`, drop decision by a xorshift64 generator seeded from
  the time-stamp counter, applied to TCP segments on receive (before
  `tcp_input`) and on send (in `tcp_output`'s path), counters
  `net_loss_in`, `net_loss_out`. Shell: `netloss` prints the setting and
  the counters, `netloss <n>` sets it (0..1000). The `net` command adds
  TCP counters: timeouts, fast retransmits, probes, the largest RTO seen.
- Tests (`kernel/net/tests/tcp_test.tmxl`, new steps): the RTO from samples
  and its clamping, Karn's rule, backoff, slow-start and avoidance
  growth, fast retransmit and recovery including a partial ACK, the
  timeout collapse, a zero window with probes until it opens, and a
  simulated transfer of 200 KB over a lossy link (every 10th segment
  dropped in both directions) that completes with the right bytes.

## SSH throughput (agent C, `kernel/ssh/packet.tmxl`, `kernel/ssh/ssh.tmxl`)

- `packet.tmxl`: receive buffer 36864 bytes, payload 34816 bytes, send
  buffer 65536 bytes.
- `ssh.tmxl`: channel data in chunks of up to 16384 bytes (and never more
  than the peer's maximum packet), the message buffer sized for that
  (`SshSession.msg` grows to the payload capacity; every
  `wire_writer_init(&w, &s.msg[0], 4096)` uses the new size), local
  maximum packet 32768, local window and input queue 65536.
- `scripts/net-load-test.ps1`: 2 MiB up and down with `scp` (SFTP) and
  `scp -O`, printing KB/s and checking hashes; then `netloss 20` (2 %),
  the same transfers again with hash checks and the dropped and
  retransmitted counts from `netloss` and `net`; then `netloss 0` and
  `version` to show the system is healthy. Each check prints `OK:` or
  `FAIL:` like the other scripts.

## Several desktop viewers (agent B, `kernel/fb.tmxl`, `kernel/net/remote.tmxl`)

- `fb.tmxl`: a generation counter per tile (`u32`), incremented whenever a
  pixel of the tile is written; `fb_tile_gen(tx, ty) -> u32`. The dirty
  bitmap and its procedures may stay for other users or go.
- `remote.tmxl`: `record RemoteViewer` with the connection, the state
  (idle, HTTP, WebSocket, raw, closing), input and output buffers, the
  next tile position, and the generation sent per tile; four viewers in
  a static array; `remote_poll` accepts on both ports while a slot is
  free (a fifth connection is closed at once), steps every viewer, sends
  each viewer the tiles whose generation differs from what it sent, and
  broadcasts the cursor; REFRESH clears that viewer's table; KEY and MOUSE
  from any viewer go to the desktop. HTTP page requests use a slot until
  the response is sent.
- Tests: `kernel/tests/desktop_test.tmxl` keeps passing; a host test for
  the tile generations; `scripts/desktop-test.ps1` opens two WebSockets
  at once, sees INFO and tiles on both, types a key on one and sees the
  terminal change on the other, and checks that a fifth viewer is
  refused while four are open; `scripts/native-test.ps1` keeps working.

## Lead

Deploys, runs the suite plus `net-load-test.ps1`, compares the
throughput with the starting point, writes the roadmap entry and the
German pages.
