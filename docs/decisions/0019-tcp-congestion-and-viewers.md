# ADR 0019 – TCP timers, congestion control, loss injection and several viewers

Status: accepted (M13)

## Context

TCP in TamXOs retransmits after a fixed 500 ms, sends at most eight
segments regardless of loss, never probes a closed window, and serves
one desktop viewer. The plan for M13 named packet loss "injected by
QEMU's netdev options", but QEMU's user-mode network (slirp) terminates
the guest's TCP connections itself and offers no drop option; loss
between the developer machine and the container never reaches the
guest's TCP. SSH channel packets of 1 KiB and 4 KiB receive rings keep
transfers below 1.5 MB/s.

## Decision

- Retransmission timer per RFC 6298 in PIT ticks of 10 ms: one segment
  timed at a time, Karn's rule, SRTT and RTTVAR, the timeout clamped to
  200 ms … 60 s and doubled on each retransmission.
- Congestion control per RFC 5681 (Reno): an initial window of ten
  segments, slow start, congestion avoidance, fast retransmit and fast
  recovery on three duplicate ACKs, and a collapse to one segment on a
  timeout. The send window is the smallest of the congestion window, the
  peer's window and the send ring.
- A persist timer sends one-byte probes while the peer's window is zero
  and data waits, with the same backoff.
- Loss is injected inside the kernel: the shell command `netloss <n>`
  drops each TCP segment in either direction with probability n per
  mille, from a pseudo-random generator; `netloss 0` turns it off. The
  counters show what was dropped.
- Larger buffers where they limit throughput: TCP receive rings of
  16 KiB and send rings of 64 KiB, sixteen connections, SSH channel data
  of up to 16 KiB per packet and client packets of up to 32 KiB.
- Up to four desktop viewers at once, WebSocket and raw TCP mixed. The
  framebuffer counts a generation per tile; each viewer sends the tiles
  whose generation it has not sent yet. Input from any viewer reaches the
  desktop.

## Consequences

- Transfers survive loss with throughput that degrades instead of
  collapsing, which `scripts/net-load-test.ps1` measures with and
  without injected loss.
- The loss switch is a debugging tool on a running system; it is off at
  boot.
- Several people can watch the desktop; they share one keyboard focus.
