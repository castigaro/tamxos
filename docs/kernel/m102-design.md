# M102 – The framebuffer write-combining (1.24.0)

x86 writes the firmware's framebuffer write-combining instead of
uncached (ADR 0153).

## Files

| File | Holds |
| --- | --- |
| `kernel/arch/x86/mmu.tmxl` | `IA32_PAT`, `MMU_PAT`, `mmu_pat_init` |
| `kernel/arch/x86/boot.tmxl` | `arch_boot_firmware` loads the PAT and maps the framebuffer |
| `kernel/arch/x86/cores.tmxl` | `core_start` loads the PAT on every further core |
| `kernel/paging.tmxl` | `paging_map_screen` |
| `kernel/page_flags.tmxl` | what `PAGE_WRITE_THROUGH` means on each architecture |
| `kernel/tests/paging_test.tmxl` 101–103 | the test |

## The PAT

| Entry | PAT, PCD, PWT | Reset | Now |
| --- | --- | --- | --- |
| 0 | 0 0 0 | write-back | write-back |
| 1 | 0 0 1 | write-through | write-combining |
| 2 | 0 1 0 | uncached minus | uncached minus |
| 3 | 0 1 1 | uncached | uncached |
| 4 to 7 | 1 … | as 0 to 3 | as 0 to 3 |

The identity map's 2 MiB pages carry none of the three bits and stay
write-back, with the MTRRs deciding. The local APIC keeps PCD and PWT
(entry 3).

## The boot

```
paging_init                    the identity map in 2 MiB pages
arch_boot_firmware
  mmu_pat_init                 IA32_PAT = MMU_PAT on the first core
  paging_map_screen(info)      the framebuffer's 4 KiB pages with PWT
    "kernel: framebuffer write-combining"
  acpi_init
paging_harden                  NX on, data not executable
arch_boot_cores
  core_start (each core)       IA32_GS_BASE, mmu_pat_init, IDT, APIC
```

`paging_map_screen` maps `fb_pitch × fb_height` bytes from `fb_addr`
with `map_page`, which splits a 2 MiB page and flushes each page from
the TLB. It refuses a missing framebuffer, one without 32-bit pixels,
one that reaches past 4 GiB and one in usable RAM.

## Tests

- `paging_test` 101: a framebuffer of 1280×1024 at `0xE0000000` maps.
- 102: its first and last 4 KiB pages carry `PAGE_WRITE_THROUGH`; the
  page after it in the split 2 MiB page, the next 2 MiB page and the one
  before keep their entries.
- 103: a framebuffer in RAM, one above 4 GiB and one of 24-bit pixels
  are refused.
- The core set (`memory-test`, `cores-test`, `smp-test`, `sched-test`,
  `reboot-test`), since the boot and every core's start changed.
- On the Lenovo: TamX Puck's frame rate and `flush` time in its log,
  and `snd`'s longest poll gap while its window is moved.
