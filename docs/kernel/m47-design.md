# M47 – Memory that scales

ADR 0062 decides the shape; this page holds the details. Version 0.23.0.

## The pieces

| File | What |
| --- | --- |
| `boot/stage2.asm` | the E820 map at `0x20000` (`E820_SEG`, `E820_MAX` 2730), `map_addr` and `map_count` |
| `boot/uefi.asm` | `convert` points the BootInfo at its work area; `drop_entry` is gone |
| `kernel/boot_info.tmxl` | `map_addr`, `map_count`, `boot_map_count`, `boot_map_at` |
| `kernel/efimap.tmxl` | `efimap_convert` keeps every entry; `efimap_drop` is gone |
| `kernel/pmm.tmxl` | the frame table, groups, owners, the peak, `pmm_place`, `pmm_table_size` |
| `kernel/paging.tmxl` | `paging_init(info)`, `paging_map_high` with 1 GiB pages, `paging_split_giant`, `paging_pdpt_of` |
| `kernel/memory.tmxl` | `MemReserve`, `mem_floor`, `mem_admin`, `mem_reserve`, `mem_load`, `mem_poll` |
| `kernel/shell.tmxl` | `mem`, the memory line of `top` |
| `docker/run-qemu.sh` | `/data/machine` with `<memory> <cores>` for one start |

## The frame table

```
bitmap: frames / 8 bytes, a set bit is a used frame
groups: frames / 512 u16, the free frames of each group of 512
```

`frames` counts from `pmm_base` (0 on hardware) to the highest usable
end below `PMM_LIMIT` (`0x7F0000000000`), rounded to a group.
`pmm_set_used` and `pmm_set_free` keep the group counts in step;
`pmm_scan` returns the first group with a free frame, `pmm_take` the
first free frame in it. `pmm_find_run` skips full groups and full bytes
whole.

`pmm_place` takes the first usable range below 4 GiB, starting no lower
than 1 MiB, moved past the kernel image and the map's own pages.
`pmm_init` reserves the low MiB, the kernel, the map and the table as
the owner `boot`; ranges that are not usable leave the total. When no
place fits, the range that ends at the top is left out and the next
lower end becomes the top; its bytes count in `pmm_ignored_bytes`.

| Machine | Table |
| --- | --- |
| 2 GiB | 68 KiB |
| 3 GiB on q35 (top 5 GiB) | 168 KiB |
| 12 GiB on q35 (top 14 GiB) | 464 KiB |
| 1 TiB above 4 GiB | 33 MiB |

## Owners and the peak

| Owner | Frames of |
| --- | --- |
| `PMM_OWN_BOOT` | the low MiB, the kernel image, the memory map, the table |
| `PMM_OWN_TABLE` | page tables (`pmm_alloc_table`, paging's default) |
| `PMM_OWN_KERNEL` | core stacks, ext4 work buffers, selftests (`pmm_alloc`) |
| `PMM_OWN_DMA` | xHCI rings (`pmm_alloc_dma`) |
| `PMM_OWN_CACHE` | caches, from M56 |
| `PMM_OWN_COMPILE` | the compiler's work memory, later |
| `PMM_OWN_PROGRAM` | the run area today, program windows from M49 |

`pmm_peak` is the largest sum of tables, kernel, DMA and compiler frames
seen at once. Under UEFI the loader reports the kernel's range as
reserved, so the image is not part of the usable total there; `mem`
names the image from `pmm_kernel_lo` and `pmm_kernel_hi`.

## The identity map

The low 4 GiB keep their four page directories of 2 MiB pages, which
the MMIO mappings split. For every usable range above 4 GiB,
`paging_map_high` adds a PDPT per PML4 entry as needed and maps a GiB
with one entry when `paging_giant` (CPUID 0x80000001, EDX bit 26) is
set, the range covers it whole and the entry is empty; everything else
takes 2 MiB pages. `paging_find_pt` splits a 1 GiB page on the way down
(`paging_split_giant`), `paging_flags` changes a whole one in place and
splits a partly covered one.

## The reserve

```
floor  = 16 MiB + 512 KiB × cores + usable / 512 + 8 × 64 KiB + clamp(usable / 100, 4 MiB, 1 GiB)
kernel = max(floor, 1.25 × max(peak, 0.9 × stored peak))
admins = max(32 MiB, usable / 256)
total  = kernel + admins
```

| Level | Free memory |
| --- | --- |
| green | at least `2 × total` |
| yellow | at least `total` |
| red | at least `kernel`: plain users get no more |
| black | below `kernel`: only the kernel gets memory |

`mem_for_programs` is what is left above `total`, or above `kernel`
for an admin. `mem_load` runs in `kmain` and in `kernel_after_unlock`
beside `hostname_load`; `mem_poll` runs in the main loop and writes
`/etc/memhwm` (KiB in decimal, owned by the system) at most every
6000 ticks when the peak moved by a MiB.

## Tests

- `pmm_test`: an arena of 12 frames; a split at frame 512 with frames
  below and above; a map up to 129 GiB counted only; 300 entries through
  `map_addr`; the size and place of the table for a terabyte; a table
  that does not fit.
- `paging_test`: the old checks with a frame table given; 1 GiB pages
  for a terabyte, a whole GiB changed in place, parts split, a 4 KiB
  mapping inside a 1 GiB page.
- `memory_test`: the floor for 256 MiB, 2 GiB and a terabyte, the admin
  share, the learned peak, the four levels, the file's number.
- `efimap_test` 6 and 7: forty and three hundred entries all stay.
- `shell_test` 16: `mem` on the host.
- Seed: `uefi_loader_converts_the_memory_map` reads the entries through
  `map_addr`.
- `scripts/memory-test.ps1` on `tamxos-next`: 2 GiB with one core,
  12 GiB with four, 2 GiB with two through SeaBIOS, then the instance's
  own size; the frame table's boot line, the selftest, `mem` against the
  formula and `top`.

## Notes from later rounds

- Rule: read the memory map only through `boot_map_count` and
  `boot_map_at` (the BootInfo's `map_addr` and `map_count` at offsets
  984 and 992). `pmm` keeps the map's pages reserved, since
  `paging_harden`, `efirt_set` and `smp_note_page` read it later.
- Rule: every allocation names an owner (`pmm_alloc_as`,
  `pmm_free_as`, `pmm_alloc_table`, `pmm_alloc_dma`; `pmm_alloc` is the
  kernel's), and a free names the same owner.
- Rule: code that walks page tables must expect a huge PDPT entry and
  split it through `paging_split_giant`.
- Host tests hand `pmm` a buffer for its table through
  `pmm_table_given`, and `pmm_split` must be a multiple of 512.
