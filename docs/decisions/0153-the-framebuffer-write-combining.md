# ADR 0153 – The framebuffer write-combining

Status: accepted (1.24.0)

## Context

On the Lenovo, TamX Puck ran at 16 frames a second in its window of
1024×640. Its drawing took 6 to 9 ms a frame, the copy into the
framebuffer 51 ms, about 50 MB/s. x86's kernel maps everything below
4 GiB in 2 MiB pages of the default memory type and leaves the type to
the firmware's MTRRs. The Lenovo's firmware makes the framebuffer
uncached, so every pixel goes to the graphics memory as a store of its
own. While a program's picture or a window's move was copied, the
desktop held its domain and the main loop stalled for up to 146 ms,
which broke the sound up (ADR 0152).

x86's PAT gives a page one of eight memory types, chosen by the entry's
PWT, PCD and PAT bits. Over an uncached MTRR range, a page of type
write-combining is write-combining: the processor gathers stores into
bursts of a cache line.

## Decision

- **Entry 1 of the PAT is write-combining.** The reset value with entry
  1, which PWT alone selects, set to write-combining (`MMU_PAT`,
  `0x0007040600070106`). The first core loads it in `arch_boot_firmware`
  right after the tables are built, and every other core in
  `core_start` before it draws. Nothing on x86 used PWT alone before; the
  local APIC keeps PCD and PWT, uncached.
- **The framebuffer takes PWT.** `paging_map_screen` maps the firmware's
  framebuffer of 32-bit pixels below 4 GiB with `PAGE_WRITE |
  PAGE_WRITE_THROUGH | PAGE_GLOBAL` in 4 KiB pages. The rest of its 2 MiB
  pages keeps the old entries. A framebuffer in usable RAM stays cached,
  and one above 4 GiB, which the identity map does not hold, is left as
  it is. The boot logs `kernel: framebuffer write-combining`.
- **No NX at this point.** NX comes on later in the boot, so the entry
  carries no `PAGE_NO_EXEC`, as the identity map's did not.
- `PAGE_WRITE_THROUGH` keeps one meaning across the architectures: the
  framebuffer's pages, normal memory without caching on aarch64 and
  write-combining on x86.

## Consequences

- Writes to the screen go in bursts. The copy of a picture costs a
  fraction of the time before, so the desktop holds its domain for less
  time and the main loop stalls less.
- Reading the framebuffer stays as slow as before, which the RAM copy
  of the screen (M56a) already avoids.
- The hypervisor reads the host's PAT on every core when it sets up
  VMX and loads it back on each exit, so a guest's PAT does not stay.
- QEMU emulates the framebuffer, so `tamxos-next` shows no gain; the
  Lenovo does.
- `paging_test` 101 to 103 cover the mapping.
