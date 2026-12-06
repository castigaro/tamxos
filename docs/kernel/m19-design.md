# M19 design – UEFI boot

M19 boots TamXOs through UEFI, with OVMF in QEMU as the firmware
(ADR 0022). The decisions are in ADR 0029:
- an own loader `BOOTX64.EFI` in the PE32+ format, which carries the
  kernel inside it;
- a GPT disk with a BIOS boot partition, the TamFS partition and an EFI
  system partition (ESP) in FAT32;
- the framebuffer from GOP, the memory map and the RSDP from UEFI;
- a path layer that puts the ESP at `/boot`, so `install` can write the
  loader.

The BIOS path stays: the same disk boots through SeaBIOS and through
OVMF. `tamxos-next` switches to OVMF; `tamxos` keeps SeaBIOS for now.

Four agents work in parallel:
- A: the build, in the seed and the port: the new boot-area layout, the
  PE32+ writer and the second output `tamxos.efi`;
- B: the loader `boot/uefi.asm`, the assembler features it needs in
  the seed and the port, and the kernel's side of the handover;
- C: GPT, the partition window, the migration of existing disks,
  `install` and `disk`;
- D: FAT32, the ESP, the path layer `/boot` and the file commands.

The lead does the container (`docker/`, `scripts/deploy.ps1`,
`scripts/bootstrap.ps1`, a new `scripts/uefi-test.ps1`), wires
`kernel/main.tmxl`, writes the docs and deploys. This page is the
contract; where a name below is given, use it exactly. It describes
what was built, including the points where the round deviated from the
first plan.

Common rules:
- No new language feature. The seed may grow assembler syntax and an
  output format, each with tests, and the port must follow it so that
  the self-build stays byte-identical.
- Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also
  run inside the live kernel, so they never touch a port, MMIO or the
  real disk. They use RAM disks through the `blk_read`/`blk_write` hooks,
  as the file-system tests do.
- Never format or overwrite an area that is not blank or not TamXOs's
  own (the rule of M17 in `CONTRIBUTING.md`).
- Code comments: one factual sentence.
- Do not change `kernel/ssh/ssh.tmxl` or `kernel/net/tcp.tmxl` (the
  port's `front_test` counts their declarations).
- Run `cd seed && cargo test`, every kernel host test (`tamxlc run
  <file>` on each `kernel/**/tests/*_test.tmxl`) and `cargo run
  --release -- build ../tamxos.toml` before you report.

## Disk layout (A for the image, C for the disk)

| LBA | Content |
|---|---|
| 0 | MBR: stage 1, the protective partition entry, `55 AA` |
| 1–33 | primary GPT: header at 1, 128 entries of 128 bytes at 2–33 |
| 34–8190 | BIOS boot partition: stage 2 at 34, the kernel after it |
| 8191 | the install marker `TAMXOS-SELF` (inside the BIOS boot partition) |
| 8192 – … | TamFS partition (the volume of M17, plain or encrypted) |
| aligned to 2048 | ESP, FAT32, 73728 sectors (36 MiB) |
| last 33 | backup GPT: entries, then the header in the last sector |

- **Partition types:**
  - BIOS boot `21686148-6449-6E6F-744E-656564454649`;
  - TamFS `54616D58-4F53-5446-5333-000000000001` (`TAMXOS_GUID_TAMFS`);
  - ESP `C12A7328-F81F-11D2-BA4B-00A0C93EC93B`.
  - The disk GUID and the partition GUIDs come from the random pool.
  - Names (UTF-16LE): `BIOS boot`, `TamFS`, `EFI system`.
- **Stage 1 moves its patch fields** out of the partition table:
  - `kernel_sectors` (dd) and `stage2_sectors` (dw) sit at 0x1B0 and
    0x1B4;
  - 0x1B8–0x1BD stay zero for the disk signature;
  - 0x1BE–0x1FD stay zero in the image.
  - Stage 1 loads stage 2 from LBA 34, and stage 2 loads the kernel from
    LBA 34 + `stage2_sectors`.
- **The image `tamxos.img`** keeps sector 0 and puts zeros at 1–33, so
  it still starts at LBA 0. Whoever writes it to a disk (`install`,
  `run-qemu.sh`) writes sector 0 except bytes 0x1B8–0x1FD, skips 1–33,
  and writes from LBA 34 on. An image whose sectors 1–33 are not all
  zero is of the old layout. `install` refuses it on a GPT disk, and so
  does `run-qemu.sh`; on a disk without GPT `run-qemu.sh` writes any
  image whole, as before.
- **BootInfo** grows by `rsdp: u64` and `firmware: u32` (0 BIOS,
  1 UEFI) plus `reserved2: u32`, after `e820`. Stage 2's
  `BOOT_INFO_SIZE` becomes `40 + 32 * 24 + 16`, and it leaves the new
  fields zero.

## Build: the seed and the port (agent A: `seed/src/image/`, `seed/src/build.rs`, `seed/src/manifest.rs`, `boot/stage1.asm`, `boot/stage2.asm`, the port's build, manifest and image code under `kernel/tamxl/`, its tests, `scripts/selfhost-test.ps1`)

- **Layout.** The layout above, in `image::build_image` and in the
  port.
  - Regenerate the stage 2 bytes and symbols in
    `kernel/tamxl/tests/asm_test.tmxl` (from `build/tamxos.img`, now at
    offset 34 × 512).
  - Stage 2 no longer has a fixed `MAX_SECTORS`: it computes its limit
    at run time as `8191 − (34 + stage2_sectors)`, the sectors between
    the kernel's first LBA and the install marker.
- **Manifest.** A new section:
  ```
  [efi]
  out = "tamxos.efi"
  loader = "boot/uefi.asm"
  ```
  Without it there is no second output, as before.
- **PE32+.** `image::build_efi(loader: &[u8], symbols, kernel: &[u8],
  kernel_memory: u64)` writes the loader with the kernel inside it:
  - DOS header `MZ` with `e_lfanew` 0x40, then `PE\0\0`.
  - COFF header:
    - Machine 0x8664, one section, TimeDateStamp 0;
    - Characteristics 0x0022 (executable, large address aware; *not*
      relocations stripped, so the firmware may load it anywhere, and
      the code is position-independent).
  - Optional header:
    - PE32+ (0x20B), Subsystem 10 (EFI application);
    - ImageBase 0x10000000, SectionAlignment 0x1000, FileAlignment
      0x200, SizeOfHeaders 0x200;
    - 16 data directories, all zero; checksum 0;
    - AddressOfEntryPoint = RVA of the loader's symbol `efi_main`.
  - One section `.text` at RVA 0x1000:
    - characteristics 0xE0000060 (code, initialised data, execute,
      read, write);
    - it holds the loader assembled with `org 0x1000`, padded to a
      4 KiB boundary, then the kernel blob.
  - Patch the loader's symbols before writing:
    - `kernel_offset` (dq): the blob's offset from the section start;
    - `kernel_size` (dq): its length;
    - `kernel_memory` (dq): the bytes from the load address to the
      kernel's end of bss and stack, i.e. `kernel_end - load_address`.
  - Deterministic bytes, no timestamps.
  - Tests check every header field, the patching and the alignment.
- **Outputs.**
  - `build` writes `tamxos.efi` next to `tamxos.img`, `.map` and `.lst`.
    The summary line names both, in the seed and in the shell:
    `wrote tamxos.img (<n> bytes: stage1 512, stage2 <s> sectors, kernel
    <k> sectors) and tamxos.efi (<m> bytes)`.
  - TamXOs's own `build` (the port) does the same, so it writes
    `tamxos.efi` into the session's directory too.
  - `scripts/selfhost-test.ps1` also compares `tamxos.efi` byte for byte
    with the seed's.

## The loader and the handover (agent B: `boot/uefi.asm`, the assembler and encoder in the seed and the port, `kernel/boot_info.tmxl`, `kernel/arch/x86/acpi.tmxl` for the RSDP, `kernel/fb.tmxl` and the desktop where sizes matter, tests)

- **`boot/uefi.asm`** in the project's dialect, `bits 64`, `org
  0x1000`, position-independent through RIP-relative addressing.
- **Entry.** `efi_main` takes the image handle in rcx and the system
  table in rdx (Microsoft x64 convention: shadow space of 32 bytes, rsp
  aligned to 16 before each call, rax/rcx/rdx/r8–r11 clobbered).
- **Steps:**
  1. Print `TamXOs loader` on ConOut, and turn the watchdog off.
     Refuse 5-level paging (LA57 in cr4) and an image whose
     `kernel_size` is 0 or larger than `kernel_memory`, i.e. one the PE
     writer did not patch.
  2. **Memory for the loader.** One block of 11 pages as LoaderData
     below 4 GiB (`AllocateMaxAddress`): the BootInfo at its start, the
     PML4, the PDPT, four page directories and a 16 KiB stack for the
     time after `ExitBootServices`. `AllocatePages(AllocateAddress)` at
     0x100000 for `kernel_memory` bytes is tried as a reservation only;
     its result is not checked.
  3. **Framebuffer.** Locate GOP and keep its current mode when that
     mode is 32-bit BGRX (`PixelBlueGreenRedReserved8BitPerColor`)
     within 640×480 to 1920×1200. Else set the first mode of 1024×768
     BGRX, else the first BGRX mode within the same bounds.
     - The BootInfo fields are `fb_addr`, `fb_pitch` (=
       PixelsPerScanLine × 4), `fb_width`, `fb_height` and `fb_bpp` 32.
     - Without GOP or a fitting mode they stay zero.
  4. **RSDP.** Search the configuration table for the ACPI 2.0 GUID
     `8868E871-E4F1-11D3-BC22-0080C73C8881`, else the 1.0 GUID
     `EB9D2D30-2D88-11D3-9A16-0090273FC14D`, and store it in
     `BootInfo.rsdp`.
  5. **Page tables.** Identity map of the first 4 GiB with 2 MiB pages
     in the block, as stage 2 builds it.
  6. **Memory map.** `GetMemoryMap` into a buffer allocated beforehand
     below 4 GiB. The block, the map buffer and the loader image must
     lie outside the kernel's range `[1 MiB, 1 MiB + kernel_memory)`,
     and the image below 4 GiB. The final map must show that range as
     usable or ACPI NVS (`efimap_covers`), else the loader fails with
     `the memory from 1 MiB for the kernel is not free`. Then
     `ExitBootServices`; on `EFI_INVALID_PARAMETER` get the map again
     and retry once more.
     - OVMF keeps ACPI NVS for S3 resume at 0x800000 and boot-services
       data above it, inside the kernel's range of about 66 MiB with
       bss. So the kernel cannot be placed before `ExitBootServices`.
       Its copy overwrites OVMF's S3 NVS, which is harmless because
       TamXOs never resumes from S3.
  7. **After `ExitBootServices`**, with no more output: `cli`, the
     block's stack, check the coverage once more (halt if it fails),
     load cr3 with the block's tables, copy the blob to 0x100000 and
     zero the rest of `kernel_memory` (bss and stack). Then convert the
     map into the E820 entries of the BootInfo:
     - usable (1): conventional, boot services code and data, loader
       code and data;
     - ACPI (3): ACPI reclaim;
     - NVS (4): ACPI NVS;
     - reserved (2): everything else.
     - The loader's block and the kernel's range are clipped out and
       become entries of their own (reserved), so the kernel's own
       allocator treats them as before.
     - Sort by base and merge neighbours of the same type. Keep at most
       32 entries: when there are more, drop the smallest non-usable
       ones first.
     - Set the magic and `firmware` to 1.
  8. **Jump.** rdi = BootInfo, and jump to the kernel entry at 0x100000,
     as stage 2 does. The kernel loads its own GDT, IDT and page tables.
  - On a failure before `ExitBootServices`: a message, `Stall` 5 s,
    then return `EFI_LOAD_ERROR` to the firmware.
- **Assembler.** The seed and the port already had `call` through a
  register or memory operand and `rep movsb`/`stosb`; what was missing
  is the operand syntax `[rel label]` (RIP-relative), now in both with
  tests in `seed/src/asm/tests.rs`, `kernel/tamxl/tests/x86_test.tmxl`
  and `asm_test.tmxl`. The seed's host tests also run the loader's real
  machine code against a fake firmware (system table, boot services,
  GOP and memory map in host memory).
- **Kernel side:**
  - `BootInfo` with the new fields.
  - `acpi.tmxl`: `static acpi_rsdp_hint: u64`. When it is not 0,
    `acpi_init` parses the RSDP there and skips the EBDA/BIOS search,
    since page 0 holds no EBDA pointer under UEFI. The lead sets
    `acpi_rsdp_hint <- info.rsdp` before `acpi_init`.
  - `fb.tmxl`: the RAM shadow of the screen covers up to 1920×1200
    (`FB_SHADOW_PIXELS` 2304000), so the GOP size of OVMF (1280×800)
    and every mode the loader picks keep the shadow. The desktop and
    the remote desktop follow `fb_width`/`fb_height`; the web client
    already reads the size from the protocol.
  - Boot log: `kernel: firmware uefi` or `kernel: firmware bios` (in
    kmain, by the lead).
- **Tests:**
  - assembler and encoder cases in both compilers;
  - a host test of the E820 conversion from a fake UEFI memory map
    (`kernel/tests/efimap_test.tmxl`). The module `kernel/efimap.tmxl`
    holds the conversion rules (`efimap_kind`, `efimap_kernel_ok`,
    `efimap_covers`, `efimap_convert`); the loader stays asm and follows
    them;
  - tests of the `acpi_rsdp_hint` path.

## GPT and the migration (agent C: `kernel/gpt.tmxl`, `kernel/crc32.tmxl`, `kernel/blk.tmxl`, `kernel/virtio_blk.tmxl` (only the device size), `kernel/install.tmxl`, `kernel/fs.tmxl` and `kernel/crypt.tmxl` only where the window needs it, `kernel/shell.tmxl` only `disk`, tests)

- **Window.**
  - `blk.tmxl` gets `static blk_device_sectors: u64` (the whole device;
    `virtio_blk_init` sets it next to `blk_sectors`) and
    `blk_read_raw`/`blk_write_raw(sector, count, buf) -> bool`, bounded
    by `blk_device_sectors`.
  - `blk_sectors` becomes the end of the TamFS partition. The file
    system and the volume of M17 keep using `blk_sectors` and
    `fs_set_base`, so they see exactly their partition.
  - GPT, the ESP and `install` use the raw procedures. `crypt_read` and
    `crypt_write` pass sectors beyond the volume through unencrypted,
    so the ESP and the backup GPT stay plain on an encrypted disk.
- **`gpt.tmxl`**, all reads and writes raw:
  - `gpt_init() in boot` reads LBA 1. When it finds a valid primary
    header (signature, header CRC, entries CRC), it sets the results
    from the entries; otherwise it falls back to the backup at the last
    LBA (`gpt: primary damaged, using the backup`). A damaged primary
    is not repaired. Results:
    - `gpt_present: bool`;
    - `gpt_fs_start`/`gpt_fs_sectors`;
    - `gpt_esp_start`/`gpt_esp_sectors`;
    - `gpt_pending: bool` (the primary asks for a larger disk);
    - `gpt_alternate: u64`.
  - Without a GPT it logs `gpt: none, legacy layout` and still sets
    `gpt_fs_start` 8192 and `gpt_fs_sectors` D − 8192.
  - On a GPT that TamXOs wrote it brings the protective entry's size to
    the device's size, and it logs the layout:
    `gpt: tamfs <a>-<b>, esp <c>-<d>` with `, pending` while the disk
    has not grown (or `, no esp`).
  - `gpt_window()` then calls `fs_set_base(gpt_fs_start)` and sets
    `blk_sectors <- gpt_fs_start + gpt_fs_sectors`; the window is empty
    when the GPT has no TamFS partition that fits the device (`gpt: no
    TamFS partition, file system left alone`), and `[8192, device end)`
    without a GPT.
- **Creating the GPT** (`gpt_setup() in boot`, called after `gpt_init`
  when `not gpt_present`). Let D be the device size in sectors. It acts
  only when:
  - sector 0 holds TamXOs's stage 1, recognised by its message bytes
    `TamXOs: stage 2 read failed`, else `gpt: no TamXOs boot sector,
    disk left alone`;
  - bytes 0x1BE–0x1FD of sector 0 are zero, else `gpt: sector 0 holds
    a partition table or the old boot layout, disk left alone`. The old
    layout keeps stage 1's patch fields at 0x1F8, so an old stage 1 and
    its stage 2 at LBA 1–8 are never overwritten: the image of the new
    layout must be in the boot area first. `run-qemu.sh` writes it
    whole on a disk without GPT.
  - D is larger than 8192 + 2048 (`gpt: disk too small, legacy layout
    kept`).
  - *Fresh disk* (`fs_area_blank()` over `[8192, D)`):
    - the ESP is the last aligned 73728 sectors before the backup GPT;
    - TamFS runs from 8192 up to the ESP;
    - write the backup, then the primary entries, the primary header
      and the protective MBR last, so an interrupted write leaves a disk
      the next boot sets up again or reads;
    - a blank disk too small for an ESP keeps the legacy layout (`gpt:
      disk too small for an esp, legacy layout kept`);
    - log `gpt: written`; TamFS is formatted afterwards by today's rule.
  - *Existing TamFS or volume* (not blank):
    - TamFS keeps `[8192, D)`, exactly where it is;
    - the ESP goes at `align_up(D, 2048)` for 73728 sectors;
    - the backup GPT follows it, and `gpt_alternate` is its header LBA
      (ESP start + 73728 + 32);
    - write the primary entries, the primary header and the protective
      MBR; it describes a disk larger than the device, so `gpt_pending`
      is true.
    - Log `gpt: written; the disk must grow to <n> sectors for the ESP`.
  - `run-qemu.sh` grows the disk file on its next start to
    `(AlternateLBA + 1) × 512` bytes, read from the primary header's
    offset 32. On real hardware a pending GPT stays pending and only
    lacks the ESP.
  - The protective entry: type 0xEE, start LBA 1, size `min(D − 1,
    0xFFFFFFFF)`, CHS bytes `00 02 00` / `FF FF FF`; the rest of
    0x1BE–0x1FD zero; a disk signature from the random pool at 0x1B8.
- **Completing a pending GPT** (in `gpt_init`, when the device has grown
  to at least `gpt_alternate + 1`):
  - write the backup entries and header at `gpt_alternate`;
  - fix the protective size;
  - clear `gpt_pending`;
  - log `gpt: backup written, esp ready`.
  - A device grown beyond that keeps its partitions. Since 1.19.0 its
    backup moves to the device's end (`gpt_move_backup`, M97, ADR
    0147), as for an image copied onto a larger stick; the slack
    stays unused.
- **`install`** (`install.tmxl`):
  - `install_image` writes the boot area by the rules of "Disk layout"
    (sector 0 except 0x1B8–0x1FD, then from LBA 34) and refuses an
    old-layout image on a GPT disk with `INSTALL_ERR_LAYOUT`; the shell
    prints `install failed: the image has the old layout and the disk a
    GPT`.
  - After the boot area, when a file with the same stem and the suffix
    `.efi` exists next to the image (`tamxos.img` → `tamxos.efi`), it
    copies that file to `/boot/EFI/BOOT/BOOTX64.EFI` with
    `boot_write_file`. The shell reports `installed tamxos.img: <n>
    sectors` as before, plus a second line `installed tamxos.efi to
    /boot/EFI/BOOT/BOOTX64.EFI`, or `install: could not copy
    tamxos.efi to /boot/EFI/BOOT/BOOTX64.EFI` when the ESP is missing
    or full; the boot area stays installed either way.
  - Then the marker, as before.
- **`disk`** gets lines in the existing style. On a disk without GPT it
  prints `partitions: none (legacy layout)`; with a GPT:
  ```
  partitions: gpt, disk 237568 sectors
    1 BIOS boot  34-8191
    2 TamFS      8192-163839
    3 EFI system 163840-237567
  ```
  A pending GPT adds `partitions: pending, the disk must grow to <n>
  sectors for the ESP`.
- **`crc32.tmxl`**: CRC-32 (IEEE, reflected, 0xEDB88320), with the
  check value of `123456789` (0xCBF43926) in a test.
- **Tests** (`kernel/tests/gpt_test.tmxl`):
  - a fresh RAM disk gets the full layout, and its CRCs are checked
    against values computed independently in the test;
  - an old-layout RAM disk with a TamFS gets a pending primary that
    leaves every TamFS sector untouched; it "grows" (a larger RAM disk
    with the same bytes), and the next `gpt_init` writes the backup;
  - a corrupt primary falls back to the backup;
  - a foreign MBR is left alone;
  - `install` on a GPT disk keeps LBA 1–33 and the partition table, and
    refuses an old image;
  - a TamFS and an encrypted volume of M17 still mount through the
    window after the migration.

## FAT32, the ESP and `/boot` (agent D: `kernel/fat.tmxl`, `kernel/vfs.tmxl`, `kernel/shell.tmxl` for the file commands, tests)

- **FAT32** (`fat.tmxl`), on the raw procedures:
  - `fat_format(start: u64, sectors: u64) -> bool`:
    - 512 bytes per sector, 1 sector per cluster, 32 reserved sectors,
      2 FATs;
    - FSInfo at sector 1 and the backup boot sector at 6;
    - volume label `TAMXOS ESP`, serial from the random pool;
    - root cluster 2;
    - it refuses a volume with fewer than 65525 clusters.
  - `fat_area_blank(start, sectors) -> bool` (first and last 4 KiB
    zero).
  - `fat_mount(start, sectors) -> bool` checks the BPB (FAT32 only) and
    accepts any cluster size, so an ESP formatted elsewhere mounts too.
  - Paths with `/` separators. Names:
    - reading accepts 8.3 entries case-insensitively and skips long-name
      entries, matching on their 8.3 alias;
    - writing creates upper-case 8.3 names only and refuses a name that
      does not fit (`invalid name, FAT takes 8.3 names`);
    - removing a file also removes its long-name entries.
  - Operations:
    - `fat_list(path, out, cap) -> u64` (lines `name size` or `name/`);
    - `fat_size(path) -> u64`;
    - `fat_read(path, offset, buf, cap) -> u64`;
    - `fat_write_file(path, data, len) -> bool` (create or replace; a
      replace writes the new chain first, then frees the old one);
    - `fat_mkdir(path) -> bool` (with `.` and `..`);
    - `fat_remove(path) -> bool` (files and empty directories).
  - FSInfo's free count and next-free hint are kept up to date. Both
    FATs are written.
  - `fat_sync()` writes back any cache.
- **ESP** (`esp_init() in boot`, the lead calls it after the file
  system):
  - when `gpt_esp_sectors > 0` and not `gpt_pending`, format the ESP
    only when `fat_area_blank`, then mount it;
  - log `esp: formatted`, `esp: mounted, <n> KiB free` or `esp:
    unknown file system, left alone`.
- **Path layer** (`vfs.tmxl`):
  - `vfs_boot(path, len) -> bool` says whether a path lies under
    `/boot`.
  - `boot_write_file(path: @u8, len: u64, data: @u8, n: u64) -> bool`
    takes a path under `/boot`, creates the missing directories and
    writes the file.
  - `boot_kind`, `boot_size`, `boot_read`, `boot_list`, `boot_remove`
    and `boot_mkdir` are the shell's entry points.
  - FAT has no owners: everybody may read `/boot`, only admins may
    change it, and the shell checks the role.
  - `ls /` shows `boot/` when the ESP is mounted.
- **Shell.**
  - `ls` (also `ls -l`), `cat`, `hexdump`, `write`, `mkdir`, `rmdir`
    and `rm` route paths under `/boot` through the path layer; the
    changes are for admins. `ls /boot…` ends with `<n> entries, <k> KiB
    free`.
  - There is no `cp` command, so files reach `/boot` through `install`
    or `write`.
  - `cd`, `mv`, `chmod`, `chown`, `rm -r`, `parse`, `check`, `build`,
    `run` and `test` answer `/boot` paths with `<cmd>: /boot is not
    supported here`.
  - `scp` and `sftp` do not check for `/boot`: an upload to
    `/boot/...` lands in a TamFS directory `boot`, which the ESP hides
    in the shell as long as it is mounted. That is a known limit.
  - `help` has a new line for `/boot`, so it lists 48 lines; the
    course's lesson 12 counts 49 with its own command, and the
    calculator step there is 213.
- **Tests** (`kernel/tests/fat_test.tmxl`, `kernel/tests/vfs_test.tmxl`):
  - format a 36 MiB RAM disk and check the BPB, FSInfo and the backup
    sector against the FAT32 specification's fields;
  - files across many clusters, a replace that frees clusters,
    directories, removal, a full volume;
  - a long-name entry written by hand is skipped and its alias found;
  - the free count after each step;
  - `fat_area_blank` refusing a non-blank area;
  - the path layer and `boot_write_file` with missing directories.

## Container and scripts (lead)

- **Dockerfile.** Install `ovmf` and copy `bootstrap/tamxos.efi`.
- **`run-qemu.sh`:**
  - `TAMXOS_FIRMWARE=bios|uefi` (default `bios`). UEFI uses OVMF's
    `OVMF_CODE_4M.fd` as read-only pflash and a per-disk copy of
    `OVMF_VARS_4M.fd` at `/data/ovmf-vars.fd`.
  - The disk file grows to `(AlternateLBA + 1) × 512` bytes when the
    primary GPT asks for it (`run-qemu: disk grown to <n> bytes for the
    GPT`).
  - The bootstrap image is written by the layout rules; an old-layout
    image on a GPT disk is refused (`run-qemu: the bootstrap image has
    the old layout and would destroy the GPT; boot area left as it is`).
  - Under UEFI, when the bootstrap is needed (the same three conditions
    as before), this boot starts the bootstrap loader instead of the
    disk's ESP: a read-only QEMU `fat:` drive (vvfat) holding
    `EFI/BOOT/BOOTX64.EFI`, with `bootindex` 0 and the disk at 1.
    QEMU's `-kernel` was not used.
  - The boot log: `run-qemu: firmware uefi, bootstrap loader`,
    `run-qemu: firmware uefi, loader from the disk` or `run-qemu:
    firmware bios`.
  - The default size of a new disk grows to 256M.
- **Compose and instances.** `compose.yml` passes `TAMXOS_FIRMWARE`
  with the default `bios`. `instance-next.env` sets it to `uefi`, but
  only after the BIOS deploy has migrated that instance's disk.
- **Scripts.**
  - `deploy.ps1` copies `tamxos.efi` with the bootstrap and fetches it
    from a release when present; a release without one gets an empty
    placeholder, and such an instance boots through the BIOS only.
  - `bootstrap.ps1` publishes `tamxos.efi` next to the image.
  - The scripts that upload sources for a build on TamXOs
    (`deploy.ps1`, `selfhost-test.ps1`, `dev-test.ps1`,
    `install-test.ps1`) upload `boot/uefi.asm` too.
- **`scripts/uefi-test.ps1`:**
  - the boot log shows `firmware uefi`, the GOP size, the RSDP, the APIC
    mode, `esp: mounted` and the self-test;
  - `disk` lists three partitions, and `ls /boot/EFI/BOOT` shows
    `BOOTX64.EFI` with the size of the built `tamxos.efi`;
  - a `cat` of a test file written to `/boot` round-trips, and `rm`
    removes it again;
  - after a restart, the kernel booted from the disk's ESP
    (`loader from the disk`).

## Lead: wiring

After `virtio_blk_init`, the order is:
1. `gpt_init`, then `gpt_setup` when there is no GPT;
2. `gpt_window`;
3. today's unlock and mount;
4. `esp_init`;
5. `keys_load` and the rest.

Before `acpi_init`: `acpi_rsdp_hint <- info.rsdp`. Log the firmware line
right after the magic check.

## Deploy and results

- `tamxos-next` was migrated in place: first a BIOS deploy with the M19
  bootstrap, which wrote the pending primary; the next start grew the
  64 MiB disk to 204833 sectors, and the boot after it wrote the backup
  and formatted the ESP. The TamFS partition 8192–131071 stayed
  untouched and encrypted; the ESP is 131072–204799. A copy of the disk
  before the migration lies in the instance's volume as
  `/data/backup-m18.img`.
- Then `TAMXOS_FIRMWARE=uefi`: OVMF boots TamXOs's own loader from the
  ESP at 1280×800, ACPI finds an RSDP of revision 2 with an XSDT from
  UEFI, and ECAM sits at 0xe0000000 under OVMF.
- `tamxos` stays on SeaBIOS. A deploy of the M19 bootstrap migrates its
  disk the same way, and it keeps booting through SeaBIOS.

## Notes from later rounds

- FAT32 writes long names since M26c, so the 8.3-only rule above no
  longer holds ([m26d-design.md](m26d-design.md)), and `cp` (M25b)
  copies to and from `/boot`. `scp` and `sftp` still do not know
  `/boot`.
