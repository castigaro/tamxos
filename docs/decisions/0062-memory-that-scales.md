# ADR 0062 – Memory that scales

Status: accepted (M47)

## Context

Roadmap 4 replaces the fixed numbers of earlier rounds with a resource
management built from the hardware at boot. Memory comes first. The
frame allocator kept a static bitmap of 2 MiB over a window of 64 GiB,
the BootInfo carried at most 32 entries of the firmware's memory map
(the UEFI loader dropped the smallest beyond that), the identity map
ended at 512 GiB in one PDPT of 2 MiB pages, and a kernel heap of
2 MiB had no callers. Nothing told how much memory the system needs
for itself, which the later rounds need before programs may take
memory freely.

## Decision

- **The memory map at any length.** The BootInfo gains `map_addr` and
  `map_count` (offsets 984 and 992). Stage 2 collects the E820 map into
  64 KiB of its own at `0x20000` (2730 entries); the loader leaves its
  sorted and merged entries in its work area and points there instead
  of cutting them to 32. `boot_map_count` and `boot_map_at` read
  either form; the inline array stays for host tests.
- **A frame table sized from the RAM.** One bit per frame up to the
  highest usable address, then a free count per group of 512 frames,
  so searches skip full groups: 33 bytes per MiB, 68 KiB for 2 GiB,
  33 MiB for a terabyte. `pmm_init` places it in usable RAM below
  4 GiB above the kernel and the map's pages; when it does not fit, the
  highest range is left out (and counted as unused) until it does.
- **Owners.** Every used frame is counted by owner: boot (low MiB,
  image, map, table), page tables, kernel, DMA, cache, compiler,
  programs. Callers name the owner (`pmm_alloc_as`, `pmm_free_as`,
  `pmm_alloc_table`, `pmm_alloc_dma`); `pmm_alloc` stays the kernel's.
  The allocator keeps the peak of the kernel's own owners.
- **All RAM in the identity map.** Above 4 GiB whole GiBs take 1 GiB
  pages when CPUID says so, the rest 2 MiB pages, with a PDPT per
  512 GiB up to PML4 entry 253 (127 TiB). `paging_flags`, `map_page`
  and `paging_flags_of` split a 1 GiB page where they need a part of
  it.
- **The reserve.** `kernel/memory.tmxl` works out what the system keeps
  back: a floor of 16 MiB, 512 KiB per core, the page tables of the RAM
  (a 512th), 64 KiB per process slot and a file cache of a hundredth
  (4 MiB to 1 GiB); the kernel's part is the larger of that and 1.25
  times its peak; the admins' share is 32 MiB or a 256th. The peak is
  learned across boots in `/etc/memhwm`, read with a decay of 0.9 and
  written at most once a minute when it moved by a MiB. Pressure
  levels green, yellow, red and black follow from the free memory
  against twice the reserve, the reserve and the kernel's part.
- **`mem` reports it**, `top` shows the free memory and the level. The
  kernel heap goes.
- **Global pages wait for M49.** Marking the kernel's pages global only
  pays off once cores reload `cr3` for program windows, so it moves
  there.

## Consequences

- TamXOs uses all RAM a PC reports, from 2 GB to beyond a terabyte,
  with one kernel; the 1 TB case is covered by host tests only.
- Nothing is enforced yet: programs still live in the run area, which
  counts as theirs. M49 and M50 use the reserve and the levels.
- The table costs a 31 000th of the RAM, below 4 GiB.
- A change to `boot/stage2.asm` and `boot/uefi.asm` changes the bytes
  in `asm_test.tmxl` and `UEFI_LOADER_FNV`; the loader shrank to 3794
  bytes.
- `scripts/memory-test.ps1` boots `tamxos-next` once in each of 2 GiB
  with one core, 12 GiB with four and 2 GiB with two through SeaBIOS
  (`/data/machine` with `<memory> <cores>` sizes one start).
