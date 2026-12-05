# M21 design – network cards

M21 gives TamXOs the Ethernet chips of current PCs:
- Intel's classic gigabit family: the 8254x (`e1000`), the 82574L
  (`e1000e`), and the I217, I218 and I219 that sit on the board of most
  Intel desktops;
- Intel's newer family: the 82575/82576, I350, I210 and I211 (`igb`), and
  the 2.5 GbE I225 and I226 (`igc`);
- Realtek's RTL8111/8168 (gigabit) and RTL8125 (2.5 GbE).

QEMU emulates `e1000` (82540EM), `e1000e` (82574L) and `igb` (82576), so
those three are tested end to end in the container. The I219, the I225
and I226 and the Realtek chips run on their host tests here and meet the
real hardware in M23. virtio-net stays the container's normal card. The
decisions are in ADR 0032.

Three agents worked in parallel:
- A: `kernel/net/e1000.tmxl` – 8254x, 82574L and the I217/I218/I219;
- B: `kernel/net/igb.tmxl` – 82575/82576, I350, I210/I211, I225/I226;
- C: `kernel/net/rtl8169.tmxl` – RTL8111/8168 and RTL8125.

The lead did the card table `kernel/net/nic.tmxl`, MSI in
`kernel/pci.tmxl`, the wiring in `net.tmxl`, `main.tmxl` and the shell,
the container (a one-shot card swap), `scripts/nic-test.ps1`, the docs
and the deploy. This page is the contract, updated to what was built.

Common rules:
- No new language feature, and the seed stays as it is.
- Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also
  run inside the live kernel, so they never touch a port, MMIO or a real
  device. Each driver is tested against a model of its chip in memory,
  behind procedure statics for the register accesses, the way
  `kernel/ahci.tmxl` and `kernel/tests/ahci_test.tmxl` do it.
- Code comments: one factual sentence.
- `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl` stay unchanged.
- `cd seed && cargo test`, every kernel host test (`tamxlc run` on each
  `kernel/**/tests/*_test.tmxl`) and `cargo run --release -- build
  ../tamxos.toml` pass.

## Driver contract (A, B, C)

Each driver, `<p>` being `e1000`, `igb` or `rtl`, offers:

```
proc <p>_probe() -> bool in boot          -- the first supported card is set up; false when there is none or it fails
proc <p>_send(frame: @u8, len: u64) in any -- one Ethernet frame without FCS, len <= ETH_FRAME_MAX; a full ring drops it
proc <p>_recv(buf: @u8, max: u64) -> u64 in any  -- the next received frame without FCS, 0 when none is pending
proc <p>_link_up() -> bool in any
proc <p>_ack() in any                     -- reads and clears the card's interrupt cause; called from the MSI handler
proc <p>_name() -> str in any             -- the chip, for example "e1000e 82574L" or "rtl8125"
proc <p>_tx_dropped() -> u64 in any
proc <p>_device() -> @PciDevice in any   -- the card probe set up, for MSI
proc <p>_selftest() -> bool in any        -- the card is set up and its MAC is not zero
```

- **Probe.** Walk `pci_count()`/`pci_device(i)` for the first device
  whose vendor and device ID the driver knows (a table of IDs; the
  family decides the quirks). Enable memory space and bus mastering in
  the command register, map the register BAR with `pci_map_mmio`
  (uncached), reset the chip, wait for the reset with a timeout,
  program the rings, read the MAC address into `net_mac`
  (`kernel/net/config.tmxl`), enable receive and transmit and set the
  link up where the chip needs that. Log one line through a log hook:
  `<p>: <name> <vendor>:<device> mac 52:54:00:12:34:56` (hex in
  lowercase), or `<p>: <reason>` on a failure.
- **Rings.** Static, 16-byte aligned (the chips need 128 or 256 bytes
  for the ring base: align the statics to 256), 32 receive and 32
  transmit descriptors (the Intel chips want the ring length in
  multiples of 128 bytes), 2048-byte buffers. Bus addresses are the
  identity-mapped addresses of the statics (`trust u64 &buf[0]`).
  Receive copies out of the ring buffer and gives the descriptor back;
  transmit copies into the ring buffer. No offloads, no checksum
  offload, no VLAN, no jumbo frames, CRC stripped by the chip,
  broadcast accepted, no multicast filter (accept multicast too).
- **Waits.** Every wait polls with a timeout measured with `arch_ticks()`
  and also ends after 200 million `cpu.pause()` without a tick, as in
  M20.
- **Interrupts.** The driver enables the receive and link causes in the
  chip's mask register only. After a successful probe the card table
  calls `pci_msi_enable(<p>_device(), 49)`; until then and without MSI
  the INTx line stays unrouted in APIC mode. The main loop keeps
  polling; the interrupt only wakes it from `hlt`, else the timer tick
  does. `<p>_ack` reads the cause register, which clears it on the
  Intel chips; the Realtek status is write-one-to-clear, so `rtl_ack`
  writes the bits it read back.
- **Hooks for the tests.** Register access through
  `static <p>_read32 : proc(u64) -> u32` and `<p>_write32 : proc(u64,
  u32)` (and the 8- and 16-bit ones the Realtek chip needs), mapping
  through `static <p>_map : proc(u64, u64) -> bool = pci_map_uncached`,
  the log through `static <p>_log : proc(@u8, u64) = serial_line_bytes`,
  the clock for the timeouts through `static <p>_clock : proc() -> u64
  = arch_ticks`.
  The test's model watches the tail register writes, consumes transmit
  descriptors, fills receive descriptors with frames it wants to
  deliver, and sets the done bits.
- **Host test** `kernel/tests/<p>_test.tmxl` checks at least: the probe
  on each family (one known ID per family, an unknown ID refused), the
  reset and its timeout, the MAC from the registers (and the fallback
  each chip has), the ring registers (base, length, head, tail), a sent
  frame with its length and bytes, a full ring dropping a frame, a
  received frame and a frame longer than `max`, ring wrap-around over
  more than 32 frames each way, link up and down, and `<p>_ack`.

### A – e1000.tmxl

- 8254x (QEMU `e1000` is 82540EM, 8086:100E) and its relatives, 82574L
  (`e1000e`, 8086:10D3), and the PCH parts I217-LM/V, I218-LM/V and
  I219-LM/V (the long list of 8086:15xx, 0Dxx, 1Axx and 55xx IDs Linux's
  `e1000e` knows; take them all).
- Legacy descriptors: `RDBAL/RDBAH/RDLEN/RDH/RDT` at 0x2800,
  `TDBAL/…/TDT` at 0x3800, `RCTL`, `TCTL`, `TIPG`, `IMS`/`IMC`, `ICR`.
- MAC from `RAL0/RAH0` when `RAH0.AV` is set (QEMU and the PCH firmware
  fill them), else from the EEPROM through `EERD` on the 8254x/82574.
- The PCH parts need: the PHY powered (`CTRL_EXT`/`FEXTNVM` bits
  Linux's `e1000e` sets for a cold start, ULP off), `CTRL.SLU`, and no
  hardware semaphore beyond what the reset needs. Keep it to what the
  datasheet and Linux do on the plain path and document what is left
  for M23.

### B – igb.tmxl

- 82575/82576 (QEMU `igb` is 82576, 8086:10C9), I350, I210/I211, and the
  I225/I226 (`igc`, 8086:15F2, 15F3, 125B, 125C, 125D and friends).
- Advanced descriptors, queue 0 registers at 0xC000 (receive) and
  0xE000 (transmit): `RDBAL0`, `RDLEN0`, `RDH0`, `RDT0`, `RXDCTL0`
  (enable, wait for it), `SRRCTL0` (one buffer, advanced one-buffer
  descriptor type), and the transmit counterparts with `TXDCTL0`.
- MAC from `RAL0/RAH0`, else from the NVM through `EERD` where the
  family has it.
- `CTRL.SLU`, link from `STATUS.LU`.

### C – rtl8169.tmxl

- RTL8111/8168 (10EC:8168, 8161, 8169, 8136 is out of scope) and
  RTL8125 (10EC:8125, 3000).
- MMIO BAR (the first memory BAR, often BAR 2), `IDR0–5` for the MAC
  (unlock with `Cfg9346` to write it back, not needed here), the
  descriptor rings at `TNPDS` and `RDSAR`, `ChipCmd` reset and enable,
  `RxConfig`, `TxConfig`, `TxPoll` (0x38 on the 8168, 0x90 on the 8125),
  `IntrMask`/`IntrStatus` (16-bit at 0x3C/0x3E on the 8168, 32-bit at
  0x38/0x3C on the 8125), `RxMaxSize`, `CPlusCmd`.
- The descriptor: own bit 31, end-of-ring bit 30, first and last
  segment bits 29 and 28, length in the low bits; 16 bytes with the
  buffer address in the second half.
- The chip version from `TxConfig` bits names the variant; take the
  common path and log the version.

## Lead: the card table and the wiring

- `kernel/net/nic.tmxl` tries `virtio_net_init`, `e1000_probe`,
  `igb_probe`, `rtl_probe` in this order and takes the first that comes
  up; it sets `link_send` and its own hooks for receive, link, name,
  drops and the selftest. It logs `net: nic <name>` and the MAC.
- `pci_msi_enable(d, vector)` in `kernel/pci.tmxl` (capability 0x05,
  32- and 64-bit address, INTx off); the card's MSI goes to vector 49,
  whose handler counts, calls the driver's `ack` and sends the EOI.
  virtio-net keeps MSI-X on vector 48.
- `net` in the shell names the card on its first line; the counters
  read `tx drops` and `irq` of whichever card runs. The selftest
  `virtio-net` becomes `nic`.
- `docker/run-qemu.sh`: `TAMXOS_NIC` chooses the card model
  (`virtio-net-pci` by default, `e1000`, `e1000e`, `igb`); a file
  `/data/nic` with one of those names swaps the card for one start and
  is removed at that start.
- `scripts/nic-test.ps1` boots `tamxos-next` once with each emulated
  Intel card and checks the boot line, the selftest, SSH, the `net`
  line, a UDP and TCP echo and an `scp` round trip of 1 MiB, then boots
  with virtio-net again.

## What was built

- **e1000.tmxl:** 99 device IDs: the 8254x (82540, 82541, 82544,
  82545, 82546, 82547), the 82574L and 82583V, the I217, I218 and I219
  (up to the 57xx IDs). Names such as `e1000 82540EM`, `e1000e 82574L`,
  `e1000e I219-LM/-V`. MAC from `RAL0/RAH0`, else `EERD` in the old or
  new format with the address written back; the second port of an
  82546 flips the last bit. On the PCH parts: leaving ULP through the
  ME (`H2ME`, `FWSM.ULP_CFG_DONE`), else a PHY power cycle through
  `LANPHYPC` and the SMBus bits cleared.
- **igb.tmxl:** 54 device IDs: 82575, 82576, 82580 and DH89xx, I350,
  I354, I210, I211, I225 (with I220-V), I226 (with I221-V). Names
  `igb 82576`, `igc I225` and so on. igc resets with `CTRL.DEV_RST` and
  has `ICR`/`IMS` at 0x1500/0x1508 and `EERD` at 0x12014. MAC from
  `RAL0/RAH0`, else the NVM, the iNVM records of an I211 or a
  flashless I210, or the port's own NVM section on the 82580 and I350.
- **rtl8169.tmxl:** 10EC:8168, 8161, 8162, 8167, 8169, 8129, 2502,
  2600 and the vendor variants of the 8168 family, and 10EC:8125 and
  3000. The chip version from `TxConfig` names the variant
  (`rtl8168h`, `rtl8125b`, …) and is logged with its XID. The chip
  keeps the FCS, so the driver removes it; short frames are padded to
  60 bytes. MAC from `IDR0–5`, else from the backup the 8168H and 8125
  keep. The RTL8168G of the first real PC stopped receiving after the
  first lap of the ring without flagging an overrun, so when an overrun
  (`RxDescUnavail` or `RxFIFOOver`) or a full lap since the last start
  is followed by two seconds without a frame, the driver resets the
  chip and sets it up again (`rtl: receive stalled after …, chip
  restarted`). That was the symptom: set up before its link came up,
  this RTL8168G lost the data of the first frames and stopped receiving
  after a few dozen; set up again once the link is there, it receives
  without a fault. So the probe of an RTL8168G or later waits up to five
  seconds for the link and sets the chip up once more (`rtl: link up, set
  up again`, or `rtl: no link yet, set up once`); the restart stays as a
  safety net. As in r8169, the init goes on when the link list FIFO is
  slow to report ready, which this chip never did in time (`rtl: init
  went on although …`), and a frame whose descriptor says it came while
  its buffer stayed zero is logged (`rtl: empty frame in descriptor …`).
  Like r8169 it turns ASPM and the clock request off. The waits of the
  drivers cover their full time: one timer tick more than the rounded-up
  count, since the first tick may come at once.
- **nic.tmxl:** the order virtio-net, e1000, igb, Realtek; the line
  `net: nic <name> mac <mac> msi|polled`; vector 49 for MSI.
- **pci.tmxl:** `pci_msi_enable` with one message, 32- or 64-bit
  address, the per-vector mask cleared, INTx off.

## Left for real hardware (M23)

- **I217/I218/I219:** no MDIC accesses and no PHY reset, so neither
  the PHY-side ULP exit nor the post-reset workarounds (OEM bits, K1,
  LCD configuration from the NVM); no `SWFLAG`; no descriptor-ring
  flush before the reset in case the firmware's PXE left the rings
  running; none of the SPT transmit and FEXTNVM workarounds; the MAC
  only from `RAL0/RAH0`. No flow control on any e1000 chip, and the
  82574L's errata bits are not set.
- **82576 to I226:** no PHY handling beyond the autonegotiation
  restart (no power-up, no igc PHY reset and `SW_FW_SYNC`), no NVM semaphores, no
  IVAR or GPIE, no PCIe master disable before the reset, no EEE or LTR
  settings on the I225.
- **Realtek:** none of the per-version PHY, ephy and MAC-OCP tables
  and no PHY firmware for the 8125; ASPM and CLKREQ stay as they are;
  no FIFO and pause settings on the 8168G and later; no DASH stop on
  the 8168EP; old PCI 8169 chips need `Config2.MSIEnable`, which is
  not set. The link is what the firmware left.
- The address is still the fixed one of QEMU's user network.

## Results

On `tamxos-next` (q35, OVMF) `nic-test` booted TamXOs once with each of
QEMU's `e1000`, `e1000e` and `igb`. Every boot passed the selftest; SSH,
the TCP and UDP echo and a 1 MiB `scp` round trip worked; the 82574L and
the 82576 interrupted through MSI, the 82540EM ran polled. The first igb
boot had the link down: QEMU's 82576, like the real chip, waits for the
driver to restart autonegotiation through MDIC after a reset, which
`igb_link_setup` now does.

## Notes from later rounds

- Since M53c the handler of vector 49 only counts, sets `net_kick` and
  calls `net_irq`, which wakes the pump; the pump reads the card's
  causes through `nic_ack` (see the M53c design).
- 0.33.2 and 0.33.3 added the 82579LM and 82579V to the e1000 table.
  The driver changes TCTL only in its own fields (`E1000_TCTL_FIELDS`,
  the collision threshold and distance) and keeps the bits the reset
  leaves there, as Linux does: without them a PCH part fetches nothing
  to send. `net` shows the card's own counters through `e1000_diag`;
  `done 0` with `tdh 0` means the card fetches nothing to send.
- Tested live: QEMU's three Intel models, the RTL8168G of the first
  Lenovo, the mini PC's 82579LM (since 0.33.3) and a third Lenovo's
  I217-LM; the other chips wait for other PCs.
