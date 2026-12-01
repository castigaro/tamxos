# ADR 0071 – The network as a domain

Status: accepted (M53c)

## Context

After M53b the first core still ran the whole network in its main loop:
the card's ring, IP, TCP, the TCP and UDP echo, the timers, DHCP, the
TLS sessions of the web desktop and the SSH sessions. While every core
ran programs, the first core also ran programs of its own queue between
two rounds, so frames waited for its next round. On `tamxos-next` a
transfer through the TCP echo fell from 8.3 MiB/s idle to 3.0 MiB/s with
`par spin 16` on four cores. The roadmap asks for the network stack, its
cards and TLS as a domain driven from any core, with SSH sessions and
the web desktop following it.

## Decision

- **The domain `net after mem, rand`** holds the card drivers
  (virtio-net, e1000, igb, rtl8169 and `nic`), the link layer, Ethernet,
  ARP, IPv4, ICMP, UDP, TCP, DHCP, the loss switch and TLS. Its hooks
  are typed `in net`, its log goes through `klog`, its clock is
  `pit_ticks`.
- **The PCI part of the drivers stays on the first core.** A probe finds
  the card, turns on memory and bus mastering (and ASPM off on a
  Realtek), then enters `net` for the rest; MSI and MSI-X are enabled by
  the first core afterwards. The interrupt handlers no longer touch the
  card: they count, set `net_kick` and wake; the pump reads the card's
  causes (`nic_ack`) before it drains the ring.
- **The pump.** `net_pump` is what any holder of the domain does: the
  causes, every frame in the ring, the timers once per tick, the echo,
  and the TLS sessions. The first core pumps once per round of its main
  loop; a core pumps between slices and when it wakes, when a card
  interrupted or a tick passed since the last pump. Only one pump runs
  at a time (`net_pumping`); a second one would only wait for it.
- **A card's interrupt finds a core.** While the first core runs a
  program, the handler wakes a sleeping core, or else asks a core that
  runs a program to end its slice for a pump (`net_wake_core`); with the
  main loop running the first core pumps itself, and before each of its
  program slices it wakes a core if a card interrupted since its pump.
  A core that moved something wakes the first core, whose SSH and web
  sessions read the sockets.
- **Timers once per tick.** The pump runs TCP's and DHCP's timers only
  when the tick changed. The old main loop ran them every round, and
  DHCP's link check read a virtio register each time, which paced the
  guest against QEMU's transmit work; virtio-net therefore sends from
  256 buffers now instead of 32.
- **TLS sockets.** A connection on port 443 is a TLS socket of the
  domain (`kernel/net/tlssock.tmxl`): the handshake, decryption and
  sealing run in the pump on whichever core holds it; the web desktop
  reads and writes plaintext through the same calls as on port 80. The
  first core hands the certificate and its key over once it has them.
- **The socket calls.** Code outside the domain reaches it only through
  `kernel/net/sock.tmxl`: accept, receive, send, close, state, the
  listeners, the UDP echo, the address, and the text of `net` and
  `netloss`; each enters `net` for one call. SSH's packet layer, the web
  desktop, the access switches, the shell and the desktop use them.
- **SSH stays on the first core.** Its sessions own shells, scp and
  SFTP, which reach the file system and the desktop; they follow the
  domain by using its sockets only, so their transport, retransmits and
  acknowledgements run wherever the domain is pumped.
- **Constant tables that are passed by address** are declared `shared`
  when code of several domains uses them (the X25519 and P-256
  constants, the X.509 object identifiers), since a frozen static may
  not have its address taken; tables used only in the domain are `in
  net`. No language feature was added.

## Consequences

- With every core running programs the echo answers as fast as idle and
  a transfer through it keeps four fifths of its idle pace (17 against
  21 MiB/s, where M53b kept 3.0 of 8.3); the cores count their pumps in
  `cores` (`net N`).
- The first core no longer waits for frames or TLS; a TLS handshake
  holds the domain, not the main loop, for its signature.
- SSH's encryption still runs on the first core; moving the sessions
  themselves needs the shell and the transfers split from the first
  core first.
- A pump holds `net` while it works; the first core's socket calls wait
  for it, and a core's pump waits for a socket call in progress.
- Host tests of the stack run inside `enter net`; the drivers' tests
  check the PCI part on the first core once and the rest in the
  domain; the TLS sockets have hooks for the TCP calls, behind which a
  test puts a client in memory. The fuzzing of TLS records moved from
  `fuzz_web_test` to its own `fuzz_tls_test`.
