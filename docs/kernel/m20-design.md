# M20 design – storage

M20 gives TamXOs the disks of a real PC: SATA through AHCI, and NVMe. The
command `install-disk` puts a complete TamXOs onto such a disk:
- the BIOS boot area;
- the ESP with the loader;
- the TamFS partition.

The machine then boots from that disk. virtio-blk stays for the
container. The decisions are in ADR 0030; the user's view is in
[disk.md](../guide/disk.md#disk-devices-and-install-disk).

Four agents worked in parallel:
- A: the AHCI driver, in `kernel/ahci.tmxl`;
- B: the NVMe driver, in `kernel/nvme.tmxl`;
- C: the device table, in `kernel/blkdev.tmxl`: the choice of the root
  disk, the shell command `disks`, and the driver hooks;
- D: `install-disk`, in `kernel/setup.tmxl`, and its shell command.

The lead did the container (extra disks on `tamxos-next`, a one-shot
boot from them), `scripts/disk-test.ps1`, the wiring in
`kernel/main.tmxl`, the docs and the deploy. This page is the contract,
updated to what was built; the names below are the ones in the code.

Common rules:
- No new language feature, and the seed stays as it is.
- Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also
  run inside the live kernel, so they never touch a port, MMIO or a real
  disk. The drivers are tested against a device model in memory, behind
  procedure statics for the register accesses, as `lapic.tmxl` and
  `pci.tmxl` do it.
- **Never write to a disk that is not blank or not TamXOs's own.** The
  only exception is an explicit `erase` from an admin. No driver
  formats, partitions or writes anything on its own; only
  `install-disk` writes to a disk that is not the root disk.
- Code comments: one factual sentence.
- `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl` stay unchanged.
- `cd seed && cargo test`, every kernel host test (`tamxlc run` on each
  `kernel/**/tests/*_test.tmxl`) and `cargo run --release -- build
  ../tamxos.toml` pass.

## Driver interface (A and B)

Both drivers offer the same procedures, `<p>` being `ahci` or `nvme`:

```
proc <p>_init() -> u64 in boot          -- disks found; logs one line per disk
proc <p>_count() -> u64 in any
proc <p>_sectors(i: u64) -> u64 in any  -- in 512-byte sectors
proc <p>_read(i: u64, sector: u64, count: u64, buf: @u8) -> bool in any
proc <p>_write(i: u64, sector: u64, count: u64, buf: @u8) -> bool in any
proc <p>_flush(i: u64) -> bool in any
proc <p>_model(i: u64, out: @u8, cap: u64) -> u64 in any   -- model text, trimmed
```

- **Polling.** Each call waits for completion by polling, with a timeout
  of 5 s measured with `arch_ticks()`, spinning with `cpu.pause()`. A
  wait also ends after 200 million pauses without a tick, so a stopped
  timer cannot hang it. A timeout returns false and logs once. There
  are no interrupts in this round.
- **Buffers.** Any length and alignment, through a static, page-aligned
  bounce buffer of 128 KiB per driver. Requests are split into pieces of
  at most 256 sectors (NVMe: also at most what `MDTS` allows). `count`
  may be up to 65535.
- **Disks.** At most 4 per driver. Disks must have 512-byte sectors; any
  other sector size is logged and not offered.
- **Mappings.** BARs are mapped uncached with `paging_map_range` and
  `PAGE_NO_CACHE`. Bus mastering and memory space are enabled in the PCI
  command register.
- **Hooks.** The register accesses, the mapping, the clock and the log
  are procedure statics (`ahci_rd`, `ahci_wr`, `ahci_map`, `ahci_clock`,
  `ahci_log`; `nvme_read32`, `nvme_write32`, `nvme_map`, `nvme_clock`,
  `nvme_log`), which the tests point at their models.

## AHCI (agent A: `kernel/ahci.tmxl`, `kernel/tests/ahci_test.tmxl`)

- **Controller.** Find class 01/06 prog-if 01 in the PCI table (q35's
  ICH9 is 8086:2922). ABAR is BAR5. Set `GHC.AE`. Handle BIOS/OS
  handoff when `CAP2.BOH` is set.
- **Ports.** For each port in `PI` whose `SSTS.DET` is 3:
  - the signature is checked before the start and again after it: an
    untouched port may still read 0xFFFFFFFF before the start, after it
    only ATA (0x00000101) is taken;
  - stop it (clear ST and FRE, wait for CR and FR);
  - give it a command list (1 KiB), a received-FIS area (256 B) and one
    command table with up to 8 PRDT entries of 16 KiB, all static;
  - clear `SERR` and `IS`, set `SUD` and `POD`, then start it;
  - IDENTIFY DEVICE (0xEC) gives the model (words 27–46, byte-swapped)
    and the 48-bit sector count (words 100–103); a disk without 48-bit
    addressing is not offered;
  - logical sector size from words 106 and 117–118: only 512 accepted.
  - ATAPI (0xEB140101) and port multipliers are skipped.
- **I/O.** READ DMA EXT (0x25), WRITE DMA EXT (0x35) and FLUSH CACHE EXT
  (0xEA) through command slot 0, in requests of at most 256 sectors (the
  8 PRDT entries of 16 KiB). Poll `CI` and check `IS.TFES`, `TFD`
  ERR/DRQ/BSY. On an error or a timeout, do a port reset (COMRESET
  through `SCTL`) and fail the request.
- **Log:**
  - `ahci: port 0 disk QEMU HARDDISK, 524288 sectors`, or `ahci: none`;
  - `ahci: port N sector size 4096, not offered`;
  - `ahci: port N no 48-bit addressing, not offered`;
  - `ahci: port N does not start`;
  - `ahci: port N timeout`;
  - `ahci: port N error, status 0x.., error 0x..`.
- **Tests.** A model of the HBA and one port in memory. The test answers
  a command by looking at the command list and the table it points to,
  then copying data and setting the bits. It checks:
  - IDENTIFY parsing (model, size, a 4 KiB disk refused);
  - read and write round trips through the bounce buffer with odd
    alignments and requests larger than 128 KiB;
  - a task-file error;
  - a timeout with a model that never completes.

## NVMe (agent B: `kernel/nvme.tmxl`, `kernel/tests/nvme_test.tmxl`)

- **Controller.** Class 01/08 prog-if 02. BAR0 is 64-bit. The doorbell
  stride comes from `CAP.DSTRD`, the timeout from `CAP.TO`.
- **Setup:**
  - disable (`CC.EN` 0, wait for `CSTS.RDY` 0);
  - admin queues of 16 entries (static, page aligned) in `AQA`/`ASQ`/
    `ACQ`;
  - `CC` with I/O SQ entry size 6, CQ entry size 4, MPS 0 (4 KiB);
    enable, wait for `RDY`; check `CSTS.CFS`.
- **Identify.** Identify controller (CNS 1) gives the model, bytes
  24–63, and `MDTS`, which limits a transfer to 2^MDTS pages. Identify
  namespace (CNS 0) for each active namespace ID from the CNS 2 list, or,
  when the controller does not give that list, for the IDs 1 to `NN`;
  up to 4. `NSZE` is the size, and the format from `FLBAS`/`LBAF`; only
  LBADS 9 (512 bytes) without metadata is accepted.
- **I/O queue pair** of 64 entries: Create I/O CQ (opcode 5, no
  interrupts), then Create I/O SQ (opcode 1).
  - Read (0x02), Write (0x01) and Flush (0x00) on queue 1, split at the
    smaller of 256 sectors and `MDTS`.
  - The PRPs point into the bounce buffer: PRP1 for the first page, PRP2
    for the second page or a PRP list when more pages are used (a
    static, page-aligned list).
  - Completion by the phase bit; status field not 0 is an error.
  - Doorbells: SQ tail and CQ head.
- **Timeout.** A command that times out takes the whole controller
  offline, logged once; its namespaces fail every later request.
- **Log:**
  - `nvme: nvme0 namespace 1 QEMU NVMe Ctrl, 524288 sectors`, or `nvme:
    none`;
  - `nvme: namespace N has 4096-byte sectors, not offered`;
  - `nvme: controller bb:dd.f <reason>`, for example `timed out; its
    disks are offline`.
- **Tests.** A controller model in memory that consumes submission
  entries on a doorbell write and posts completions with the phase. It
  checks:
  - the admin setup sequence (register values);
  - identify parsing, including a 4 KiB format refused;
  - PRP1, PRP2 and the PRP list for 1, 2 and 32 pages;
  - read and write round trips;
  - an error status;
  - a phase wrap after 64 commands;
  - a timeout.

## Device table and the root disk (agent C: `kernel/blkdev.tmxl`, `kernel/virtio_blk.tmxl` hooks, `kernel/shell.tmxl` for `disks` and the `disk` header line, `kernel/tests/blkdev_test.tmxl`)

- **Table.** `blkdev_scan() in boot` fills a table of up to 12 devices
  from the virtio disk and both drivers, in this order: virtio, NVMe,
  AHCI. Each entry holds `name`, kind, driver index and sectors. Names
  are `vd0`, `nvme0` … and `sd0` …, numbered per kind.
- **Access.**
  - `blkdev_count()`, `blkdev_name(i, out, cap)`, `blkdev_find(name,
    len) -> u64` (`BLKDEV_NONE` when absent), `blkdev_sectors(i)`,
    `blkdev_kind(i)`, `blkdev_kind_name(i)` (`virtio`, `nvme`, `ahci`)
    and `blkdev_model(i, out, cap)` (empty for the virtio disk);
  - `blkdev_read`/`blkdev_write`/`blkdev_flush(i, …)`, which dispatch on
    the kind. They work on the raw device, below the encryption of M17;
  - `blkdev_tamxos(i)`, `blkdev_blank(i)`, `blkdev_state(i)` and
    `blkdev_describe(i, out, cap)` for what a disk holds.
- **virtio.** `virtio_blk_read` and `virtio_blk_write` split requests
  into pieces of at most 1024 sectors, and `virtio_blk_flush` exists for
  the dispatch; the legacy device writes through, so it only checks that
  the device is present.
- **Root disk.** `blkdev_choose_root() in boot` takes the first device
  in table order that holds a TamXOs disk:
  - a GPT (the primary, else the backup in the last sector) whose
    entries contain the TamFS type, or
  - sector 0 with TamXOs's stage 1 bytes.
  When none holds one, it takes `vd0` if present, because only the
  container's virtio disk may be set up from blank (the rule of M17
  and M19). Otherwise there is no root, and the kernel runs without a
  file system.
  - `blkdev_use_root(i)` points `blk_read`/`blk_write` at
    `blkdev_root_read`/`blkdev_root_write` and sets `blk_sectors` and
    `blk_device_sectors`, so GPT, the window, the encryption, TamFS and
    the ESP work unchanged on it.
  - It logs `kernel: root disk sd0 (ahci, 524288 sectors)`, or `kernel:
    no root disk`.
  - `blkdev_root() -> u64` gives its index.
- **`virtio_blk_init`** no longer sets the hooks itself;
  `blkdev_choose_root` does. `kmain` calls `ahci_init`, `nvme_init`,
  `blkdev_scan` and `blkdev_choose_root` after the virtio disk.
- **Selftest.** `blkdev_selftest` passes when there is a root disk and
  its sector 0 reads; the selftest line `virtio-blk` became `disk`.
- **`disks`** (any user) prints one line per device: `<name> <kind>
  <sectors> sectors <MiB> MiB <model> <state>`, such as `sd0 ahci 8192
  sectors 4 MiB QEMU HARDDISK root`. The model is `-` when there is
  none, and without devices the answer is `disks: none`. The state is,
  in this order of precedence:
  - `root`, the root disk;
  - `tamxos`, a GPT with the TamFS type or TamXOs's stage 1;
  - `gpt`, another GPT or a protective MBR;
  - `mbr`, the 55 AA signature in sector 0;
  - `blank`, the first and last MiB read as zeros (a read error counts
    as not blank);
  - `unknown`, anything else.
- **`disk`** begins with a line for the root, `disk: root vd0 (virtio,
  N sectors)`, and leaves it out without a root.
- **Help.** `disks` and `install-disk` get one help line each;
  `shell_test` counts 50 lines and lesson 12 of the course 51.
- **Tests:** RAM-backed fake devices of each kind behind the dispatch,
  the naming, the root choice (a TamXOs disk on `sd0` wins over a blank
  `vd0`; a blank `sd0` is never chosen), and the `disks` states.

## install-disk (agent D: `kernel/setup.tmxl`, `kernel/shell.tmxl` for the command, `kernel/tests/setup_test.tmxl`)

- **`install-disk <dev> [erase]`** (admins) clones the running system
  onto another disk. Its help line is `copy TamXOs onto a blank disk, or
  with erase onto any but the root; admins`.
  - the root disk must have a complete GPT with an ESP (not pending),
    and the target must not be the root;
  - the target must be blank (as `disks` defines it), or the second word
    must be `erase`;
  - the target must hold at least the root's last used sector (the ESP's
    end) plus 34 sectors.
- **What it writes,** all through `blkdev_read`/`blkdev_write` on the
  raw devices, so an encrypted TamFS is copied as ciphertext, with its
  header:
  1. Write zeros over the target's first and last MiB (the old tables).
  2. Copy LBA 0 and LBA 34 up to the ESP's end from the root, after
     `fs_sync()` and `fat_sync()`. Sector 0 goes over without its MBR
     disk signature, so the table step draws a new one.
  3. Write a new primary and backup GPT for the target's size:
     - the same three partitions at the same LBAs;
     - a new disk GUID and new partition GUIDs from the random pool;
     - LastUsableLBA = size − 34; the protective MBR sized for the
       target.
     `gpt.tmxl`'s builders became device-neutral for this:
     `gpt_protect_on(rd, wr, sectors)`, `gpt_write_backup_on(hdr,
     entries, alt, wr)` and `gpt_build_header(hdr, entries, alt)`;
     `gpt_protect`, `gpt_write_backup` and `gpt_setup` call them for the
     root and behave as before.
  4. Flush the target.
  The space after the ESP stays unused in this round.
- **Stepped.** The copy runs in steps of 1 MiB from the shell's poll, as
  `encrypt` does (`shell_busy`), so the network stays alive. The shell
  prints:
  - `install-disk: copying N MiB to sd0`;
  - `install-disk: 10 %` … `install-disk: 100 %`;
  - `install-disk: sd0 holds TamXOs; it boots from the BIOS and from
    UEFI`.
  A device error ends it with `install-disk: device error, stopped; the
  target is not usable until install-disk runs again`.
- **Without its shell.** When no shell has stepped the copy for 3 s,
  for example because its SSH session closed, `setup_poll` in the main
  loop finishes it and logs `install-disk: finished without its shell;
  the disk holds TamXOs` or `install-disk: device error without its
  shell, stopped`.
- **Refusals,** each with one line and nothing written; all but the
  usage line begin with `install-disk: `:
  - `permission denied: for admins only` for a user who is not an
    admin;
  - `usage: install-disk <dev> [erase]`;
  - `<dev>: no such device`;
  - `<dev> is the root disk`;
  - `<dev> is not blank; add erase to overwrite it`;
  - `<dev> is too small; it needs N sectors`;
  - `the root disk has no complete GPT with an ESP`;
  - `a copy is running`;
  - `cannot sync the file systems`.
- **During the copy.** File-system writes must not change the source
  while the copy runs. `setup_wrap_root()` puts `setup_root_write` in
  front of the root's write hook, right on the device and below the
  encryption. While `setup_copying` is set every write to the root fails
  with an I/O error, which TamFS rolls back. The shell answers other
  commands with `busy`, as during `encrypt`. A running `encrypt`
  conversion stops on that error and resumes with the next `encrypt`.
- **Tests:**
  - a RAM root with a GPT, a TamFS and an ESP;
  - a blank RAM target, larger;
  - after `install-disk` the target's TamFS mounts through a second
    window and lists the same files, its ESP mounts and has the loader,
    and both GPT copies are valid with new GUIDs;
  - every refusal;
  - writes to the root refused during the copy;
  - an encrypted root copied as ciphertext that unlocks with the same
    passphrase.

## Container and test (lead)

- **`run-qemu.sh`.** With `TAMXOS_TEST_DISKS=1` on q35 it adds a SATA
  disk `/data/sata.img` on q35's AHCI (`ide.2`) and an NVMe disk
  `/data/nvme.img` (serial `tamxos-nvme`), both created sparse with
  256M when missing. It logs `run-qemu: test disks sata and nvme
  attached`. Compose passes `TAMXOS_TEST_DISKS` through, with 0 as the
  default.
- **One-shot boot.** A file `/data/boot-from` with `sata` or `nvme`
  makes the next start boot from that disk alone: only that test disk
  is attached, without the virtio disk, so the kernel cannot pick
  another TamXOs disk, and the bootstrap logic is skipped. The file is
  removed at that start, and the log says `run-qemu: one-shot boot from
  the sata disk, the virtio disk stays out`.
- **`instance-next.env`** sets `TAMXOS_TEST_DISKS=1`.
- **`scripts/disk-test.ps1`:**
  1. `disks` lists `vd0 … root`, `sd0` and `nvme0`.
  2. A marker file on the root.
  3. `install-disk sd0 erase`, then `install-disk nvme0 erase`.
  4. `disks` shows both as `tamxos`.
  5. A one-shot boot from each: the log shows `root disk sd0` or `root
     disk nvme0`, the file system and the ESP mount, the selftest
     passes, and the marker file is there over SSH.
  6. The normal boot afterwards shows `root disk vd0` again.

## Results

On `tamxos-next` (q35, OVMF) both test disks were installed with
`install-disk`. OVMF booted the loader from the SATA disk
(`Sata(0x2,…)`) and from the NVMe disk; the kernel took `sd0` and
`nvme0` as its root disk, the encrypted volume unlocked, the 201 files
and the ESP mounted, and SSH answered with the marker file.

## Later: the boot disk as root (ADR 0031)

Stage 2 passes the GPT disk GUID of the BIOS boot drive, the UEFI
loader the partition GUID from its device path, in the BootInfo's new
fields `boot_match` and `boot_guid`. `blkdev_choose_root` prefers the
TamXOs disk that carries that GUID and logs `, boot disk`; without a
hint the table order of this round still decides. The one-shot boot now
keeps every disk attached, so `disk-test` checks that the kernel takes
`sd0` or `nvme0` although `vd0` comes first.
