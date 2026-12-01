# ADR 0006 – Network stack: all in TamXL over a polled virtio-net driver

Status: accepted (M2)

## Context

M2 needs a reachable TCP and UDP echo service inside QEMU's user network so
that M3 (SSH) and M4 (browser desktop) can build on it. A full, general stack
is not needed yet; a correct, small one that can be tested in pieces is.

## Decision

- The whole stack is written in TamXL, with no imported code.
- The driver is a polled virtio-net legacy device; there is no interrupt path
  for the network in M2.
- The stack runs inside QEMU's user network with the static address
  `10.0.2.15`.
- Layers are separate modules: `eth`, `arp`, `ip`, `icmp`, `udp`, `tcp`.
  Between the TCP module and the IP module sit hook statics (procedure
  pointers), so both compile and are tested separately.
- TCP is stop-and-wait: one segment in flight and a fixed 500 ms
  retransmission timer. This is the M2 simplification.
- Header fields are big-endian and are accessed through the `u16be`/`u32be`
  storage types, so no manual byte swapping appears in protocol code.
- All buffers are static; there is no allocation on the packet path.

## Consequences

- Throughput is limited to one segment per round trip, which is enough for SSH
  and the browser desktop on a LAN.
- No fragmentation, no IP options and no congestion control yet.
- The checker's space rules keep DMA buffers (`mem`) and port registers
  (`port`) apart, so a buffer address cannot be confused with a register.
- Replacing stop-and-wait by a window later changes only the TCP module.
