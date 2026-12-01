# ADR 0032 – Intel and Realtek network cards

Status: accepted (M21)

## Context

TamXOs had one network driver, for virtio-net, which only exists in a
virtual machine. A current PC has an Intel chip on the board (I219,
I225, I226), an Intel add-in card (82574L, I210, I350) or a Realtek
chip (RTL8111/8168, RTL8125). QEMU emulates three of the Intel chips
(82540EM as `e1000`, 82574L as `e1000e`, 82576 as `igb`), none of the
newer onboard ones and no Realtek gigabit chip.

## Decision

- **Three drivers by register family.** `kernel/net/e1000.tmxl` drives
  the legacy-descriptor chips (8254x, 82574L/82583V, I217/I218/I219),
  `kernel/net/igb.tmxl` the advanced-descriptor chips (82575/82576,
  82580, I350, I354, I210/I211, I225/I226) and
  `kernel/net/rtl8169.tmxl` the Realtek chips (RTL8111/8168 and their
  relatives, RTL8125). Each knows its device IDs and keeps the variants
  apart with a family value.
- **One contract.** Every driver offers probe, send, receive, link,
  interrupt acknowledge, name, drops, device and selftest, and reaches
  its registers through procedure statics, so its host test runs it
  against a model of the chip.
- **A card table.** `kernel/net/nic.tmxl` tries virtio-net, the e1000
  family, the igb family and the Realtek chips in this order and keeps
  the first card that comes up; the stack does not change. One card
  carries the network; a second one is ignored.
- **Polling with MSI to wake.** The main loop still polls. The new
  cards signal on vector 49 through MSI (new in `kernel/pci.tmxl`),
  which only wakes the CPU from `hlt`; without MSI the timer tick does.
- **Plain path only.** Reset, rings, MAC, link and receive and transmit
  enable, the way the datasheets and Linux do it on a normal start.
  PHY tuning tables, power-saving features, flow control and offloads
  are left out.
- **Test.** The container can swap its card for one start
  (`/data/nic`), and `scripts/nic-test.ps1` runs SSH, the echo and an
  `scp` round trip over `e1000`, `e1000e` and `igb`.

## Consequences

- TamXOs can talk to the network on most current PCs with an Intel or
  Realtek chip, as far as the plain path carries those chips.
- The I219, I225/I226 and the Realtek chips are tested only against
  their models until the real PC (M23). What each driver leaves out
  for real hardware is listed in `docs/kernel/m21-design.md`.
- Only one card is used, with the fixed address in QEMU's user network;
  DHCP comes with the real PC.
