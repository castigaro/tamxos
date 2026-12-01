# ADR 0009 – TCP send window instead of stop-and-wait

Status: accepted (M5)

## Context

M2 shipped TCP with one segment in flight. Windows delays the ACK of a
lone segment by 200 ms, so bulk transfers to the developer machine (the
remote desktop tiles) crawled at about 6 KB/s.

## Decision

The sender keeps a Go-Back-N window of up to 8 segments (11680 bytes)
within the peer's window, the per-connection send ring grows to 16 KiB,
`snd_max` tracks the highest sequence number sent so that ACKs beyond a
reduced `snd_nxt` stay acceptable after a timeout, and three duplicate ACKs
trigger one fast retransmit. Timeouts still resend from `snd_una` with the
same six attempts before the connection is reset. The virtio transmit queue
grows to 32 slots so a burst never drops frames silently.

## Consequences

- Throughput is now bounded by the window per round trip rather than by the
  peer's delayed ACK; a full desktop screen reaches a client in well under a
  second.
- No congestion control, no silly-window avoidance and no zero-window probe
  yet; the receive side keeps its 4 KiB ring.
