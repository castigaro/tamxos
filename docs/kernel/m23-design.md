# M23 design – the live stick

M23 brings TamXOs onto a real PC without touching its disks: the whole
system boots from a USB stick and keeps its files and its boot log
there. Installing next to Linux or Windows follows in M24. The
decisions are in ADR 0034.

Three agents work in parallel:
- A: USB mass storage – bulk endpoints in `kernel/usb/xhci.tmxl`, the
  Bulk-Only Transport and SCSI in `kernel/usb/msc.tmxl`, storage
  devices in `kernel/usb/usb.tmxl`, the disk kind `usb` in
  `kernel/blkdev.tmxl`;
- B: the boot log and the first start – `kernel/bootlog.tmxl`, the tap
  in `kernel/serial.tmxl`, the boot log on the screen and in
  `BOOTLOG.TXT` on the ESP, and setting tam's password at the local
  console when tam has none;
- C: the stick image – `tamxlc stick` in the seed writes
  `build/tamxos-stick.img`.

The lead does the wiring in `main.tmxl`, raises fixed limits real
hardware reaches (the PCI table), the container (a one-shot boot from
an emulated stick), `scripts/stick-test.ps1`, `scripts/write-stick.ps1`,
the docs and the deploy. This page is the contract.

Common rules:
- No new language feature, and the seed's compiler stays as it is (C
  adds a command beside it, Rust with the standard library only).
- Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also
  run inside the live kernel, so they never touch a port, MMIO or a real
  device. Each part is tested against a model or stand-ins in memory,
  behind procedure statics.
- Code comments: one factual sentence.
- `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl` stay unchanged.
- `cd seed && cargo test`, every kernel host test and `cargo run
  --release -- build ../tamxos.toml` pass.
- TamXOs never writes to a disk that does not hold TamXOs, and never
  sets up a blank disk on its own; the stick holds TamXOs from the
  start, so it is set up by its image, not by the kernel.

## A – USB mass storage

```
-- xhci.tmxl, beside the interrupt endpoints:
proc xhci_open_bulk(c: u64, slot: u64, address: u8, mps: u64, speed: u64) -> u64 in any   -- Configure Endpoint for a bulk IN or OUT endpoint; the DCI, 0 on failure
proc xhci_bulk(c: u64, slot: u64, dci: u64, buf: @u8, len: u64) -> i64 in any             -- one synchronous bulk transfer up to 64 KiB straight from buf; bytes moved, -1 on error, stall or timeout
proc xhci_clear_halt(c: u64, slot: u64, dci: u64) -> bool in any                          -- Reset Endpoint and Set TR Dequeue after a stall

-- msc.tmxl:
proc msc_attach(dev: u64, c: u64, slot: u64, iface: u8, bulk_in: u64, bulk_out: u64) -> u64 in any   -- INQUIRY, TEST UNIT READY with retries, READ CAPACITY; the msc index, MSC_NONE on failure
proc msc_detach(m: u64) in any
proc msc_count() -> u64 in any
proc msc_sectors(m: u64) -> u64 in any            -- in 512-byte sectors
proc msc_read(m: u64, lba: u64, count: u64, buf: @u8) -> bool in any
proc msc_write(m: u64, lba: u64, count: u64, buf: @u8) -> bool in any
proc msc_flush(m: u64) -> bool in any             -- SYNCHRONIZE CACHE(10); a device that rejects it counts as flushed
proc msc_model(m: u64, out: @u8, cap: u64) -> u64 in any   -- vendor and product from INQUIRY, trimmed
proc msc_present(m: u64) -> bool in any           -- false after the device was pulled
```

- **xHCI.** A slot gets up to two bulk endpoints next to its interrupt
  endpoints. Bulk transfers run synchronously like control transfers,
  chained Normal TRBs that never cross a 64 KiB boundary, the buffer
  used directly (callers pass identity-mapped statics). Max burst from
  the SuperSpeed companion descriptor is passed in when known, else 0.
- **Bulk-Only Transport** (USB MSC BOT 1.0): CBW of 31 bytes, data,
  CSW of 13 bytes with tag and residue checked; a stall on a data stage
  clears the halt and still reads the CSW; a phase error or a bad CSW
  runs the reset recovery (Bulk-Only Mass Storage Reset, then clear
  halt on both endpoints). GET MAX LUN is asked; only LUN 0 is used.
- **SCSI:** INQUIRY, TEST UNIT READY (up to 5 s for a stick that is
  still spinning up its controller, with REQUEST SENSE after a check
  condition), READ CAPACITY(10) and (16) when the first says
  0xFFFFFFFF, READ(10)/WRITE(10) (READ(16)/WRITE(16) beyond 2^32
  blocks), SYNCHRONIZE CACHE(10). Block sizes other than 512 are
  refused (logged), since TamFS and the GPT code assume 512.
- **usb.tmxl:** an interface of class 8, subclass 6 (SCSI) and protocol
  0x50 (BOT) makes the kind `USB_KIND_STORAGE` ("storage" in `usb` and
  its log line); a UAS-only device (protocol 0x62) stays `device`.
  The device is configured, both bulk endpoints opened and
  `msc_attach` called. Removal calls `msc_detach`; the disk then
  answers every read and write with false.
- **blkdev.tmxl:** kind `BLKDEV_USB` (name `ub0`, `ub1` …, kind word
  `usb`), its sectors, read, write, flush and model through procedure
  statics like AHCI and NVMe. USB disks join the scan after NVMe; the
  boot disk rule of ADR 0031 picks the stick as root when the firmware
  booted from it.
- Log lines: `usb: storage 0781:5581 on xhci0 port 6`, `msc: ub0
  SanDisk Ultra 30031872 sectors`, `msc: ub0 block size 4096 refused`.
- **Tests:** `kernel/tests/msc_test.tmxl` (BOT and SCSI against a model
  of a stick behind fake bulk endpoints: capacity, read, write, a
  stall in the data stage, a bad CSW with reset recovery, a check
  condition with REQUEST SENSE, 4096-byte blocks refused, a pulled
  device); `xhci_test` extended by bulk endpoints (chained TRBs at a
  64 KiB boundary, a short transfer, a stall); `usb_test` by a storage
  device; `blkdev_test` by a USB disk chosen as root through its GPT
  GUID.

## B – boot log and first start

```
-- bootlog.tmxl:
proc bootlog_put(c: u8) in any                 -- every byte of the serial console, through the tap
proc bootlog_size() -> u64 in any
proc bootlog_copy(out: @u8, cap: u64) -> u64 in any   -- the kept log, oldest byte first
proc bootlog_screen(on: bool) in any           -- mirrors new lines onto the framebuffer while on
proc bootlog_save() -> bool in any             -- writes the log to /boot/BOOTLOG.TXT on the root disk's ESP
proc bootlog_poll(now: u64) in any             -- saves again 10 s after the last change, at most once a minute
```

- **The tap.** `serial_putc` also hands each byte to a procedure static
  `serial_tap` (a no-op by default), so everything the kernel logs
  reaches the boot log, whether a serial port exists or not.
- **The log** keeps the first 32 KiB of a boot and then the newest
  32 KiB in a ring, so both the start and the latest lines survive.
- **The screen.** From `fb_init` until `desktop_init` the log lines
  appear as text on the framebuffer (white on black, the 8x8 font,
  scrolling), so a PC without a serial port shows how far the boot
  came. If the boot stops (the halt after a bad boot magic, a fatal
  exception), the lines stay on the screen.
- **The file.** `bootlog_save` writes `BOOTLOG.TXT` in the root of the
  ESP (the `/boot` of the root disk) with the FAT code of M19, CR LF
  line ends, readable on any PC that the stick is plugged into. The
  kernel saves after `TamXOs … booted` and through `bootlog_poll`.
- **First start.** On a machine without the `.env` (no fw_cfg keys),
  `/etc/users` gives tam the hash `*`, so nobody can log in. The local
  console then shows `set a password for tam` in place of `press Enter
  to log in`: Enter first asks `keyboard us or de [us]:` (once per
  boot; `us`/`de` type the same on both layouts, Enter keeps the
  current one, the choice goes to `/etc/keymap` and is logged as
  `console: keyboard …`), so the password is typed on the right
  layout; then the password is typed twice without echo (8 to 128
  bytes), stored as a PBKDF2 hash through `users_set_password`, logged
  as `console: password set for tam`, and the normal login follows. The
  offer only appears while tam has no password; a key in
  `TAMXOS_AUTHORIZED_KEY` does not stop it.
- **Tests:** `kernel/tests/bootlog_test.tmxl` (head and ring, the copy
  order, the screen mirror against a fake framebuffer, the save against
  a fake ESP writer); `console_test` extended by the first start.

## C – the stick image

`tamxlc stick ../tamxos.toml [--size <MiB>]` (default 1024) writes
`build/tamxos-stick.img`, the disk layout `kernel/gpt.tmxl` sets up,
byte for byte where it decides:

- sector 0: stage 1 with the protective MBR partition entry; sectors
  1–33 the primary GPT; the BIOS boot partition 34–8191 with stage 2
  and the kernel as the image writer places them, and the install
  marker in 8191 as `kernel/install.tmxl` writes it;
- the TamFS partition from 8192 up to the ESP, all zero, so TamXOs
  formats it at the first boot;
- the ESP of 73728 sectors (36 MiB) aligned to 2048 before the backup
  GPT, FAT32 as `kernel/fat.tmxl` formats it, holding
  `EFI/BOOT/BOOTX64.EFI` (the loader of the manifest's `[efi]`
  section);
- the backup GPT in the last 33 sectors; partition names, type GUIDs
  and fresh random disk and partition GUIDs as `gpt.tmxl` writes them.
- **Tests** in the seed: the GPT headers and CRCs, the partition
  entries, the FAT32 boot sector, FSInfo, both FATs, the directory
  chain down to `BOOTX64.EFI` with its size and content, and the
  zeroed TamFS area. The kernel's `gpt_test` and `fat_test` style is
  the reference for what TamXOs accepts.

## Lead

- `main.tmxl`: the tap from the start, the screen log from `fb_init`
  on, `bootlog_save` after the banner, `bootlog_poll` in the loop.
- Limits: the PCI table grows from 32 to 128 functions.
- Container: `TAMXOS_STICK=1` or a file `/data/stick` (one start)
  attaches `/data/stick.img` as `usb-storage` on `qemu-xhci` with boot
  index 0, a USB keyboard and no i8042, and hands QEMU a keys file with
  only `TAMXOS_HOST_SEED` and `TAMXOS_AUTHORIZED_KEY` from the `.env`, so
  tam starts without a password like on the PC while the test can still
  log in over SSH with its key.
  `scripts/stick-test.ps1` builds the image with the seed, uploads it,
  boots from it under OVMF and checks `root disk ub0 (usb …, boot
  disk)`, `file system formatted`, `BOOTLOG.TXT` on `/boot`, sets tam's
  password with the USB keyboard through QMP and logs in.
- `scripts/write-stick.ps1 -Image build/tamxos-stick.img`: lists the
  removable USB disks, writes only to one of them after the disk number
  is typed again, never to a disk with a Windows or boot partition.

## What was built

- **A** (`msc.tmxl`, bulk endpoints in `xhci.tmxl`, `usb.tmxl`,
  `blkdev.tmxl`): `xhci_open_bulk` takes a sixth parameter, the burst
  from the SuperSpeed companion descriptor. Bulk transfers use at most
  two chained TRBs with a 5 s timeout; a second event for the same
  transfer after a short packet is ignored, and a Link TRB inside a
  chain carries the chain bit. Each controller has a pool of four bulk
  endpoint pairs. msc indices are not reused within a boot, so `ub`
  names follow the `msc:` lines and a pulled stick leaves a gap. USB
  disks are scanned after AHCI. About 108 KiB of statics.
- **B** (`bootlog.tmxl`, `serial.tmxl`, `console.tmxl`, `users.tmxl`):
  the tap runs before the port is touched; the screen mirror skips a
  byte logged from an interrupt while it draws (the byte stays in the
  log). `bootlog_save` writes through `boot_write_file` and logs only
  its first success and first failure, so saving does not keep
  changing the log. `bootlog_poll` saves after 10 s of quiet and at
  most once a minute. The console's first start uses
  `users_make_hash`/`users_set_hash`, the pair `passwd` uses, and
  `users_has_password`. About 246 KiB of statics.
- **C** (`seed/src/stick.rs`, `build.rs` split into `produce` and the
  writing): the stick's ESP holds `EFI` in cluster 3, `BOOT` in 4 and
  the loader from cluster 5, as the kernel's format followed by
  `install` leaves it; sector 8191 carries the install marker. Fresh
  GUIDs from std's randomly keyed hasher, the time and the process.
- **Lead:** the PCI table holds 128 functions; `run-qemu.sh` boots from
  `/data/stick.img` as `usb-storage` (bootindex 0) with a USB keyboard,
  no i8042 and a keys file without the password; `write-stick.ps1`
  clears the stick, takes it offline, writes the first 4 MiB with the
  partition tables last, and then moves the backup GPT to the stick's
  last sectors and sets the primary header and the protective MBR to
  the stick's size; `stick-test.ps1` runs the same script into a
  3800 MiB file (`-TargetFile`), like a 4 GB stick.
- **The first real PC** (a Lenovo ThinkCentre M710t, UEFI from 2018)
  offered the first stick only as a legacy device: its firmware most
  likely does not accept a GPT whose backup lies inside the disk
  instead of at its end, which OVMF accepts. That is why
  `write-stick.ps1` moves it.
- **USB on that PC.** Its xHCI showed no device at boot: after the
  controller reset the ports need time to connect, and in QEMU they
  never do. `xhci_setup` now switches on unpowered root ports when the
  controller has port power control (HCCPARAMS1.PPC) and waits until
  the ports have settled: 100 ms after a power-on, then until the set
  of connected ports has held for 100 ms and no connected USB 3 port
  is still training (not yet enabled, or its link in Polling); an
  empty set waits 500 ms, everything at most 1.5 s. The connect changes
  of that wait are cleared, so `usb_init` enumerates each device once.
  Log line: `usb: xhci0 ports settled, 3 connected after 340 ms` (with
  `, 22 powered on` after a power-on). QEMU pays 100 ms per controller.
- **Several interfaces per device.** A plain mouse did not move,
  because it also offers a boot keyboard interface and `usb.tmxl`
  drove only the best interface. Now a device drives its first boot
  keyboard and its first boot mouse interface, or instead of the
  mouse its first other HID interface as a tablet (a touchpad without
  boot protocol); a hub stays alone. Each driven interface has its own
  endpoint, report buffer, retries and stop (`UsbFunc`, at most two
  per device, which fits the two interrupt rings per slot);
  `usb_report` carries the interface's kind
  (`proc(dev, kind, report, bytes)`), so `input.tmxl` routes by it;
  `usb_has_kind(i, kind)` answers for any interface. The kind word
  joins the interfaces: `usb: keyboard+mouse 046d:c077 on xhci0 port
  3`, the same in `usb` and in `usb: removed …`; an interface that
  stops alone logs `usb: mouse 046d:c077 on xhci0 port 3 interface 1
  stopped` and `usb` appends ` mouse stopped`. A stalled SET_PROTOCOL
  never stops an interface.
- **Mice in report protocol.** A Razer Basilisk (1532:00cb) ignored
  SET_PROTOCOL(boot) and kept sending its own 8-byte reports
  (`00 00 00 00 00 00 ff ff`), so the boot decoding read zeros and the
  pointer stood still. `usb.tmxl` now reads the report descriptor of
  every mouse interface too (GET_DESCRIPTOR 0x22, the length from the
  HID descriptor, at most 512 bytes) and parses it with
  `hid_parse_pointer`, which accepts relative X and Y beside absolute
  ones (`HidLayout.relative`, signed when the logical minimum is
  negative), takes the report ID whose collection has X and Y, the
  buttons of that report, and records the longest input report
  (`report_bytes`). A mouse with a relative layout gets SET_PROTOCOL 1
  (report) and is read with `hid_pointer_report`, which yields dx and
  dy; a mouse without a HID descriptor length or with a descriptor that
  does not parse stays on boot protocol and `hid_mouse_report`. A HID
  interface without boot protocol whose descriptor has relative axes
  is driven as a mouse instead of a tablet. The device keeps the
  descriptor and the layout of its mouse or tablet interface
  (`usb_report_descriptor`, `usb_pointer_layout(i)`); `input.tmxl`
  routes by them and no longer parses on its own. A report longer than
  the endpoint's packet size gets a transfer of the report's length.
  Log line: `usb: mouse 1532:00cb interface 0 report protocol, id 0, 8
  bytes, buttons 5 at 0, x 16 at 32, y 16 at 48` (bit offsets after the
  ID byte), or `… boot protocol, descriptor 52 bytes`.

## Left for the real PC

- A stick plugged in after the boot reaches msc but not blkdev.
- Bulk transfers time out after 5 s (Linux allows 30 s); write protect
  is not detected; card readers without a medium are not attached.
- Only LUN 0; no UAS; at most four sticks per controller.
- `write-stick.ps1` has run only up to its checks; the first real
  write is the user's.
- The real PC itself: its firmware's USB boot, its xHCI and network
  card, its ACPI tables and its screen mode.

## Results

- Host tests: `msc_test`, `bootlog_test` and the extended `xhci_test`,
  `usb_test`, `blkdev_test`, `console_test` and `users_test` pass with
  every other kernel test; `cargo test` passes with 17 new tests for
  `tamxlc stick`.
- `tamxos-next`: `stick-test.ps1` passes under OVMF – the stick as
  `ub0`, root as the boot disk, the formatted TamFS, `BOOTLOG.TXT` on
  `/boot`, tam's password set with the USB keyboard and a login with
  it, then the normal boot from `vd0`.

## The first real PC

A Lenovo ThinkCentre M710t (2018 firmware, RTL8168G, Debian on its own
disk, left untouched) booted the stick through UEFI. What it needed:

- Its firmware in "Legacy only" mode showed a blinking cursor; with
  Boot Mode "Auto" the UEFI entry of the stick boots. For the BIOS
  path the stick's protective MBR entry was marked active, which some
  BIOSes require of a USB disk; the Lenovo's UEFI then no longer listed
  the stick, since UEFI expects an inactive protective entry, so the
  flag is off again and `tamxlc stick --active` sets it. Without it the
  Lenovo lists both entries and boots either. Stage 1 prints a `J` in the
  top left corner, which shows whether the BIOS ran it. The Lenovo
  showed the `J` and stopped, so stage 1 now jumps over the 87 bytes in
  which some BIOSes patch a FAT parameter block into a USB boot
  sector, and stage 2 writes its messages to the screen as well; it
  sets the video mode last, after the kernel is loaded, so that every
  step before it can be seen. It then stopped at `stage2: video mode`:
  the mode numbers `0x142`–`0x144` exist only in QEMU's video BIOS, so
  stage 2 now picks the mode from the BIOS's own list.
- `write-stick.ps1` moves the backup GPT to the end of the real stick.
- xHCI ports powered and given up to 1.5 s to settle; devices with
  several HID interfaces; the boot disk awaited for up to 10 s; F12
  shows the boot log over the desktop.
- A Razer Basilisk ignores the boot protocol: mice are decoded by their
  report descriptor, which is requested up to three times.
- DHCP instead of the fixed QEMU address, which stays as the fallback.
- RTL8168G: r8169's 8168G start sequence; a restart when the receive
  ring overran or did a full lap and then two seconds passed without a
  frame (the chip went silent after its first lap); ASPM and clock
  request off; the overrun interrupt masked, since it fired about 550
  times a second after the restart; interrupts counted by cause.
- The first start asks for the keyboard layout before tam's password.
- Without an address from DHCP the `link` and `icmp` selftests are
  skipped (`SELFTEST OK (21 checks, 2 skipped)`), since they need a
  gateway that answers.
