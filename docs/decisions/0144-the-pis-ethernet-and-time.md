# ADR 0144 – The Pi's Ethernet and time

Status: accepted (1.16.0)

## Context

After M93 the Raspberry Pi 400 has its keyboard, mouse and USB sticks,
but no network: its Ethernet is the GENET v5 controller of the BCM2711
with a Broadcom BCM54213PE PHY behind RGMII, not a PCI card. The Pi
also has no clock that keeps the time while it is off, so TamXOs on the
Pi showed no date.

What the hardware and the firmware give:

- The device tree's node `brcm,bcm2711-genet-v5` at 0xFD580000 (behind
  the `scb` bus), `phy-mode` `rgmii-rxid`, a `phy-handle`, no PHY
  interrupt and no `dma-coherent`. The firmware writes the MAC address
  into `local-mac-address`.
- The bootloader drives the controller for the start over the network
  (ADR 0141): it resets the PHY, sets it up for RGMII and leaves it
  running at 1000 Mbit/s.
- GENET's descriptors lie in its register space; the buffers lie in
  RAM, which its DMA reaches at CPU addresses past the caches.
- The Fritz!Box answers NTP on its address and names it in DHCP's
  option 42 when asked.

The registers and steps were learned from Linux's
`drivers/net/ethernet/broadcom/genet`, not copied (ADR 0119).

## Decision

- **The driver** (`kernel/net/genet.tmxl`, portable, in the domain
  `net`, polled):
  - the architecture offers it from the device tree with the PHY's
    address and the MAC address, else the board's from the mailbox;
  - after stopping what the bootloader left running: the MAC reset, the
    status blocks of 64 bytes, the interrupts masked, the frame filter
    on broadcast and the own address, rings 16 of receive and transmit
    with 64 descriptors of 2048 bytes, RGMII;
  - its buffers, 256 KiB, are non-cacheable (`pci_dma_uncache`);
  - the PHY over MDIO without a reset, which would undo the
    bootloader's RGMII delay; the link read from its status register,
    and on a change the MAC set to the negotiated speed and duplex and
    taken out of reset;
  - `nic.tmxl` probes it after the PCI cards.
- **The time** (`kernel/net/sntp.tmxl`): when the hardware clock shows
  no date, an SNTP request after the lease to the lease's NTP server
  (option 42, now asked for) or else the gateway, again every four
  seconds and later every minute; the answer's transmit time runs on
  by `arch_us` in `clock.tmxl` (`clock_set_net`). A hardware clock keeps
  priority.
- **The card opens SSH:** `tamxlc sdcard --keys` writes `access 1` and
  a line `key ssh-ed25519 …` for every key of `TAMXOS_AUTHORIZED_KEY`;
  the first boot writes them as the first admin's
  `<home>/.ssh/authorized_keys`, owned by the system.
- **Kernel updates:** the image goes over scp into TamFS and the shell's
  `cp` puts it onto `/boot` for the start from the card; scp and sftp
  write TamFS only.
- The selftest `nic` tests the card that came up, also beside PCI.
- The clock program shows `--:--` without a date.
- **Tests:** `genet` and `sntp` behind host tests where they can be
  (`sntp_test`, `dhcp_test`, `clock_test`, `live_test`, the seed's
  setup block), and the real Pi with `scripts/pi-net-test.ps1`.

## Consequences

- The Pi takes part in the network: SSH, SFTP, the web desktop and the
  time; its tests run from the developer machine against
  `TAMXOS_PI_HOST`.
- scp and sftp into `/boot` land in TamFS below the mount, hidden; they
  should reach the mounts, which comes later.
- A Pi started from its card without the bootloader's network start
  depends on the PHY's strapping for the RGMII delay.
- Uploads are slow (about 200 KiB/s) while the card is written through
  its data port and SSH's cipher runs in the AArch64 generator's code;
  M96 measures it.
