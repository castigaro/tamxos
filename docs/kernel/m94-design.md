# M94 – Ethernet and time on the Pi (1.16.0)

The eleventh round of [roadmap 8](../roadmap8.md) brings the Raspberry
Pi 400's Ethernet controller GENET v5 up, so SSH, SFTP and the web
desktop reach the Pi, and gives the Pi, which has no clock of its own,
the time over the network (ADR 0144).

The registers and steps were learned from Linux's
`drivers/net/ethernet/broadcom/genet`, not copied (ADR 0119).

## Files

| File | Holds |
| --- | --- |
| `kernel/net/genet.tmxl` | the driver: start, rings, send and receive, MDIO, the link |
| `kernel/net/nic.tmxl` | `NIC_GENET`, probed after the PCI cards |
| `kernel/arch/a64/boot.tmxl` | the offer from the device tree, `a64_mbox_mac` |
| `kernel/pci.tmxl` | `pci_dma_uncache`, the non-cacheable memory for a controller beside PCI |
| `kernel/net/sntp.tmxl` | the SNTP client |
| `kernel/net/dhcp.tmxl` | option 42 asked for and kept in `dhcp_ntp` |
| `kernel/net/udp.tmxl`, `kernel/net/net.tmxl` | the client's port 1230, its poll in the pump |
| `kernel/clock.tmxl` | `clock_set_net`, the network's time run on by `arch_us` |
| `kernel/setupblock.tmxl`, `seed/src/sdcard.rs` | `access 1` and the `key` lines of a card |
| `kernel/main.tmxl` | `nic` tests the card that came up |
| `programs/clock/main.tmxl` | `--:--` without a date |
| `scripts/pi-net-test.ps1` | the Pi's checks over its Ethernet |

## The controller

The node `/scb/ethernet@7d580000` (`brcm,bcm2711-genet-v5`) gives the
base 0xFD580000 through the `scb` bus's ranges, 64 KiB of registers, the
PHY through `phy-handle` and the MAC address in `local-mac-address`,
which the firmware writes; without it the mailbox's tag 0x00010003
gives the board's.

| Offset | Block |
| --- | --- |
| 0x0000 | SYS: revision (bits 24 to 27: 6 or 7 for v5), port (3: external PHY), RBUF flush (bit 0 the buffer, bit 1 the MAC's reset) |
| 0x008C | RGMII: bit 4 link, bit 5 out of band off, bit 6 RGMII, bit 16 no internal delay |
| 0x0200, 0x0240 | the two interrupt blocks, all masked |
| 0x0300 | RBUF: 64-byte status block and 2-byte alignment |
| 0x0600 | TBUF: 64-byte status block |
| 0x0808 | the MAC's command: transmit, receive, speed, promiscuous, the pause bits, half duplex, reset |
| 0x080C, 0x0810 | the MAC address |
| 0x0E14, 0x0E18 | MDIO command and clock |
| 0x0E50, 0x0E54 | the exact-match filter: broadcast and the own address |
| 0x2000, 0x3000, 0x3040 | receive: descriptors, ring 16, DMA control |
| 0x4000, 0x5000, 0x5040 | transmit: descriptors, ring 16, DMA control |
| 0xFC00 | the filter blocks, off, so every frame lands on ring 16 |

`genet_start`, in this order:

1. stop what the bootloader left running: the filters, receive, the
   transmit DMA, 10 ms, the receive DMA, the transmitter; receive and
   the transmitter only when bit 1 of the RBUF flush is clear, since
   after a start from the card the MAC is still held in reset and its
   registers answer with a bus error (1.25.1);
2. the MAC's reset pulse, the MAC held in reset, the counters, frames up
   to 1536 bytes, the status blocks, the interrupts masked, the filter
   blocks off;
3. the MAC address and the filter;
4. the transmit and receive flushes, the receive descriptors pointed at
   their buffers, ring 16 of receive and transmit (64 descriptors,
   buffers of 2048 bytes, end at word 191, bursts of 8), then DMA on;
5. the external PHY's port, RGMII with its internal delay, EEE off, the
   MDIO clock at the slowest divider.

The waits count reads of the revision register, each at least a tenth
of a microsecond on the bus, since the domain `net` may not read the
clock.

## Rings

A descriptor is three words in the register space: length and status,
the buffer's address low and high. The rings' indices are 16-bit
counters that run on; a slot is the index modulo 64.

| | Receive | Transmit |
| --- | --- | --- |
| the hardware's index | 0x3008, frames filled | 0x5008, frames sent |
| the driver's index | 0x300C, frames taken | 0x500C, frames queued |
| the buffer | status block, 2 bytes, the frame; the length counts the 66 | 64 zero bytes, the frame padded to 60; the length counts the 64 |
| flags | errors in bits 0 to 4, start 0x2000 and end 0x4000 | 0x7FC0: the queue tag, the CRC appended, start, end |

The 256 KiB of buffers lie in `genet_dma` at a page boundary and are
non-cacheable, since GENET's DMA misses the caches; no buffer needs a
clean or a drop then.

## The PHY and the link

MDIO commands go to 0xE14: the start bit 29, read 0x08000000 or write
0x04000000, the PHY's address in bits 21 to 25, the register in 16 to
20; the driver polls the start bit, and bit 28 says the PHY did not
answer. The PHY is not reset: the bootloader's start over the network
set its RGMII receive delay, which a reset would undo.

`genet_link_up` reads the status register twice, since its link bit
holds a loss until read. When the link comes, `genet_mac_up` takes the
speed from the 1000BASE-T registers (9 and 10) or else from the common
abilities of registers 4 and 5, sets RGMII's link bit, the MAC's speed
and duplex with pause ignored, takes the MAC out of reset and turns
transmit and receive on.

## The time

`sntp_poll` runs in the pump once per tick: when the hardware clock
shows no date and the lease is bound, it sends a request (48 bytes, the
first 0x23: version 4, client) from port 1230 to the lease's NTP server,
else the gateway, every 4 seconds for five tries, then every minute.
`sntp_input` takes an answer from that server whose mode is 4, whose
stratum is not 0 and whose transmit time lies after 2020, and hands the
seconds since 1970 to `clock_set_net`. `clock_unix` gives the hardware
clock's time, else that time run on by `arch_us`, else 0.

DHCP asks for option 42 beside the others and keeps its first address.
The domain `net` reaches the clock through two hooks that `net_start`
points at `clock_lacks_hardware` and `clock_set_net`.

## A card's setup block

`tamxlc sdcard --keys <.env>` writes `access 1`, which opens SSH as a
container set up from a `.env` does, and for every key of
`TAMXOS_AUTHORIZED_KEY` (raw Ed25519 keys in hex) a line
`key ssh-ed25519 <base64>` with the key in SSH's wire format. The first
boot writes the key lines as the first admin's
`<home>/.ssh/authorized_keys` (tam's home is `/`), owned by the system,
which logins trust.

## Kernel updates

scp and sftp write TamFS only; a file sent to `/boot` lands below the
mount, hidden. A kernel goes over scp into TamFS, and the shell's `cp`,
which reaches the mounted `/boot`, puts it onto the card:

```
scp -O build\tamxos-pi.img tam@<pi>:/tamxos-pi.img
ssh tam@<pi> cp /tamxos-pi.img /boot/tamxos-pi.img
```

## Tests

- `sntp_test`: an answer's time and the answers that do not count, the
  time handed on once.
- `dhcp_test`: option 42 asked for and kept.
- `clock_test` 19: the network's time without a hardware clock, which
  wins.
- `live_test` 8: a card's block with `access 1` and two keys; the seed's
  setup block with a key line.
- `scripts/pi-net-test.ps1` against the real Pi: SSH with the key,
  GENET's link and lease, the date, 1 MiB through scp and sftp, the web
  desktop in Edge, and with `-Kernel` the kernel onto `/boot`.

## On the real Pi 400

```
genet: v5 revision 0x0 at 0xfd580000, phy 0 id 0x0022:0x1642, polled
net: nic genet v5 mac <mac> polled
genet: link up at 1000 Mbit/s full duplex
net: dhcp <address>/24 gateway <gateway> …
SELFTEST OK (20 checks)
```

The firmware's tree named PHY address 0 at runtime, where the PHY
answers with its ID; the file's tree says 1. SSH logs in in about half a
second, scp moves 1 MiB up in about 5 s and down in about 1.5 s, and the
web desktop comes over HTTPS in Edge; Windows' own TLS (curl, .NET)
offers no ChaCha20, which TamXOs' TLS 1.3 takes alone. The user played
TamX Invaders on a phone through the Pi's web desktop over HTTPS, with
fingers and the sound in the browser.
