# Boot protocol

TamXOs boots from a raw GPT disk through a BIOS (SeaBIOS in QEMU) or
through UEFI (OVMF in QEMU, since M19, ADR 0029). No external bootloader
is involved: the BIOS path runs stage 1 and stage 2 from the boot area,
the UEFI path the own loader `BOOTX64.EFI` from the EFI system partition.
Both hand the kernel the same boot info.

## Disk layout

| Sectors | Content | Loaded at |
| --- | --- | --- |
| 0 | stage 1 (MBR, 512 bytes) with the protective partition entry | `0x7C00` |
| 1–33 | primary GPT | – |
| 34– | stage 2 (`stage2_sectors`, 4 KiB) | `0x7E00` |
| 34 + `stage2_sectors` – | kernel blob, padded to whole sectors | read through `0x10000` in chunks, copied to `0x100000` |
| 8191 | install marker `TAMXOS-SELF` | – |
| 8192– | TamFS partition, then the ESP and the backup GPT | – |

Sectors 34–8191 form the BIOS boot partition. Stage 1 keeps two fields
the image writer patches: at offset `0x1B0` a `u32` with the number of
kernel sectors, at offset `0x1B4` a `u16` with the number of stage-2
sectors. Before them, at `0x1A4`, the tag `TXPB` and at `0x1A8` a `u64`
`part_base`: the first sector of the partition stage 1 boots from, 0 on a
whole disk (M24). Bytes `0x1B8`–`0x1FD` hold the disk signature and the protective
partition entry, which the image leaves zero and the disk keeps; the
`0x55 0xAA` signature follows. The image `tamxos.img` has zeros in
sectors 1–33, and `install` and `run-qemu.sh` skip them on a GPT disk.
The partitions are described in
[docs/kernel/tamfs.md](../kernel/tamfs.md#disk-layout).

## Stage 1

Runs in real mode with `DL` = boot drive. Its first instruction jumps over
bytes 3–89, where some BIOSes patch a FAT parameter block into a USB stick's
boot sector. It sets up segments and a stack at `0x7C00`, prints a `J`
through `int 10h`, reads stage 2 from LBA `part_base` + 34 with `int 13h`
function `42h` (LBA packet) and jumps to `0x7E00`.

On a disk shared with another system, a TamXOs partition holds the same
8192 sectors from its first one on, with TamFS behind them, and another
boot loader such as GRUB chainloads its first sector; `install-part`
fills in `part_base` ([docs/kernel/m24-design.md](../kernel/m24-design.md)).

## Stage 2

Until the video mode is set, every message goes to COM1 and through
`int 10h` to the screen.

1. Enables A20 (fast gate `0x92`).
2. Collects the E820 memory map into 64 KiB of its own at `0x20000` (up to
   2730 entries) and points the boot info's `map_addr` and `map_count` at it.
3. With `part_base` 0 it reads LBA 1 of the boot drive; when it holds a
   GPT header (`EFI PART`), copies its disk GUID to `boot_guid`, sets
   `boot_match = 1` and logs `stage2: boot disk guid`. Otherwise it reads
   LBA 0, copies the MBR's disk signature to bytes 0–3 of `boot_guid` and
   `part_base` to bytes 8–15, sets `boot_match = 3` and logs `stage2: boot
   partition`.
4. Reads the kernel from LBA `part_base` + 34 + `stage2_sectors` in chunks of 64
   sectors with `int 13h` `42h` into the staging buffer at `0x10000` and
   copies each chunk with `int 15h` `87h` to its place from `0x100000` on
   (M16). The kernel may fill the sectors up to the install marker, `8191
   − (34 + stage2_sectors)`, a limit stage 2 computes at run time.
5. Picks a VBE mode from the BIOS's mode list (`int 10h` `4F00h`): every
   mode is queried with `4F01h` and must be a supported graphics mode with
   32 bpp, a linear framebuffer and 640x480 to 4096x2400; 1024x768 wins,
   else the first such mode. Without a list it tries QEMU's fixed numbers
   `0x144` (1024x768x32), `0x143` (800x600x32) and `0x142` (640x480x32).
   It sets the mode with `4F02h` and the LFB bit; the pitch is the linear
   one from VBE 3.0 on. If none matches, `fb_addr` stays 0, the kernel is
   serial-only and the screen shows `stage2: no 32-bit linear framebuffer`.
6. Builds page tables at `0x1000`–`0x6FFF`: one PML4, one PDPT, four page
   directories with 2 MiB pages that identity-map the first 4 GiB.
7. Loads a GDT, enters protected mode, enables PAE and long mode, enables
   paging, jumps to a 64-bit code segment.
8. Sets `rsp = 0x7C00`,
   `rdi = 0x9000` (boot info) and jumps to `0x100000`.

Stage 2 leaves `rsdp` and `firmware` zero.

## The UEFI loader

`tamxos.efi`, installed on the ESP as `EFI/BOOT/BOOTX64.EFI`, is a PE32+
EFI application from `boot/uefi.asm` with the kernel blob inside it.
Details in [docs/kernel/m19-design.md](../kernel/m19-design.md).
1. Prints `TamXOs loader`, turns the watchdog off, and refuses 5-level
   paging and an image without a kernel.
2. Allocates one block of 11 pages below 4 GiB for the boot info, the
   page tables and a stack.
3. Takes the framebuffer from GOP: the current mode when it is 32-bit
   BGRX within 640x480 to 4096x2400, else 1024x768, else the first such
   mode.
4. Stores the ACPI 2.0 table of the configuration table, else the 1.0
   one, in `rsdp`. Asks the loaded image's device for its device path;
   when it has a hard drive node with a GPT partition GUID, copies that
   GUID to `boot_guid` and sets `boot_match = 2`.
5. Builds the same identity map of the first 4 GiB as stage 2.
6. Gets the memory map, checks that `[0x100000, kernel end)` is usable
   or ACPI NVS, and exits the boot services.
7. Without further output: loads its own `cr3`, copies the kernel to
   `0x100000`, zeroes bss and stack, converts the memory map into E820
   entries (usable, reserved, ACPI, NVS; its block and the kernel
   reserved) in a work area after the map's pages, every one of them,
   points `map_addr` and `map_count` at them, sets `firmware = 1` and
   `efi_system` to the system table, and jumps to `0x100000` with `rdi`
   = boot info.

## Boot info (at `0x9000` from stage 2, in the loader's block under UEFI)

```
record BootInfo
    magic      : u64        -- 0x54616D584F532121 ("TamXOS!!")
    fb_addr    : u64
    fb_pitch   : u32
    fb_width   : u32
    fb_height  : u32
    fb_bpp     : u32
    e820_count : u32
    reserved   : u32
    e820       : [E820Entry; 32]
    rsdp       : u64        -- physical address of the RSDP, 0 = search EBDA and BIOS area
    firmware   : u32        -- 0 = BIOS, 1 = UEFI
    boot_match : u32        -- 0 = none, 1 = boot_guid is the GPT disk GUID, 2 = a GPT partition GUID, 3 = an MBR signature and part_base
    boot_guid  : [u8; 16]   -- the boot disk, for the choice of the root disk
    efi_system : u64        -- the UEFI system table for the runtime services; set by the loader only
    mode_count : u32        -- the screen modes of M39
    mode_pad   : u32
    modes      : [u32; 32]
    map_addr   : u64        -- the whole memory map (M47); e820 stays empty when it is set
    map_count  : u64
end

record E820Entry
    base   : u64
    length : u64
    kind   : u32          -- 1 = usable, 2 = reserved, 3 = ACPI, 4 = NVS
    attrs  : u32
end
```

## Kernel entry

The kernel blob starts with the entry stub the seed compiler emits: it zeroes
bss, loads `rsp` with the end of the kernel's own stack, pushes `rdi` and
calls `kmain`. `kmain` never returns. It logs `kernel: firmware uefi` or
`kernel: firmware bios`, and hands `rsdp` to ACPI.

## aarch64 (M88a)

On ARM, QEMU's `-kernel` loads `tamxos-arm.img` as an arm64 Linux Image
at RAM + 2 MiB (`0x40200000` in the `virt` machine) and enters it with
the device tree's address in x0, at EL2 or EL1. The loader
`boot/a64.asm` fills the image's first 12 KiB: the Image header with
`image_size`, the step from EL2 to EL1, a boot map of four levels with
four 1 GiB blocks (device memory, then normal memory) with the MMU and
caches on. It jumps to the kernel at `0x40203000` with x0 unchanged;
the kernel then builds its own tables (M88b, ADR 0133). The kernel's
boot stub zeroes bss and stack, takes its stack and calls `kmain` with
the tree's address. Since M89a this is `main.tmxl`'s `kmain`, whose
first step `arch_boot_start` makes the BootInfo from the tree through
`kernel/fdt.tmxl` (`BOOT_FIRMWARE_DT`, ADR 0135); it logs `kernel:
firmware device tree`. The image, the loader's steps and the stub are
on [docs/kernel/m88-design.md](../kernel/m88-design.md) (ADR 0132,
ADR 0133).
