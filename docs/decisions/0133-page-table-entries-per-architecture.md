# ADR 0133 – The page tables' entry format per architecture

Status: accepted (1.9.1)

## Context

`paging.tmxl` and `winmap.tmxl` are portable files, but they wrote x86
entries directly: the present bit, bit 7 for a large page, the write and
user bits, NX in bit 63 and the address masks. AArch64's VMSAv8-64 with
4 KiB pages has the same tree as x86-64: four levels of 512 entries, and
1 GiB and 2 MiB blocks at levels 1 and 2. Its entries differ:
- bit 1 tells a table from a block;
- AP[2] makes a page read-only;
- AttrIndx picks a memory type, which x86 takes from the MTRRs;
- the access flag must be set, since the Cortex-A72 does not set it.

The ARM kernel of M88a ran on the loader's boot map, which covers only
4 GiB, and `pmm` and `paging_harden` took the kernel's image from x86's
`KERNEL_LOAD`.

## Decision

- **Portable flags:** `kernel/page_flags.tmxl` holds the flags as
  portable code names them: `PAGE_PRESENT`, `PAGE_WRITE`, `PAGE_USER`,
  `PAGE_WRITE_THROUGH`, `PAGE_NO_CACHE`, `PAGE_ACCESSED`, `PAGE_GLOBAL`,
  `PAGE_SHARED`, `PAGE_NO_EXEC` and, in `paging_flags_of`, `PAGE_HUGE`.
  Their values are x86's own bits.
- **Entry procedures:** every provider gives `arch_pte_table(phys,
  user)`, `arch_pte_open(e, user)`, `arch_pte_leaf(phys, flags, big)`,
  `arch_pte_present`, `arch_pte_big`, `arch_pte_addr`, `arch_pte_flags`
  and `arch_pte_change(e, set, clear)`. `paging.tmxl` and `winmap.tmxl`
  read and write present entries only through them.
  - A swapped entry, `(slot << 12) | WIN_SWAPPED` with the valid bit
    clear, stays as it is, since both architectures ignore an invalid
    entry.
  - On x86 every entry keeps its bits, so the kernel's tables are the
    same as before.
- **The aarch64 format** (`kernel/arch/a64/pte.tmxl`):
  - a table is the address with bits 0 and 1; a block has bit 1 clear;
  - `PAGE_NO_CACHE` selects device nGnRnE with PXN and UXN,
    `PAGE_WRITE_THROUGH` normal non-cacheable, anything else normal
    write-back, inner shareable;
  - a missing `PAGE_WRITE` sets AP[2], `PAGE_USER` sets AP[1], a missing
    `PAGE_GLOBAL` sets nG, `PAGE_NO_EXEC` sets PXN and UXN, and
    `PAGE_SHARED` sets software bit 55;
  - every new entry has the access flag; `arch_pte_change` clears it
    when `PAGE_ACCESSED` is cleared.
- **Memory types below 4 GiB:** `paging_init` asks
  `arch_mmu_device_unless_ram()`. On aarch64 every 2 MiB page below
  4 GiB that overlaps no usable RAM of the BootInfo becomes device
  memory that never executes; on x86 the answer is false and the map
  stays as it was.
- **`KERNEL_LOAD`** moves from `boot_info.tmxl` into the providers:
  `0x100000` on x86 and in the stand-ins, `0x40203000` on aarch64.
- **The loader's boot map** becomes the same tree with 48-bit
  addresses: one level-0 entry, a level-1 table of four 1 GiB blocks,
  TCR with T0SZ 16 and the IPS of `ID_AA64MMFR0_EL1`, and MAIR with
  attribute 2 normal non-cacheable. The kernel's `arch_mmu_load` only
  swaps TTBR0 and drops the TLB. The loader grows to 12 KiB, and the
  kernel loads at `0x40203000`.
- **The ARM kernel** builds its tables with `paging_init`, unmaps page 0,
  hardens code and data with `paging_harden`, and runs `paging_selftest`
  and a check of the tables' rights for code and stack.

## Consequences

- TamXOs on ARM runs on its own page tables over all RAM, above 4 GiB
  included, with devices as device memory. The vectors of M88c will turn
  a write to code into a reported fault; until then the rights are
  checked in the tables.
- The windows (`winmap.tmxl`) are ready for aarch64's format. Programs
  at EL0, the access-flag faults that the swap's clock needs, and TTBR1
  for the windows in the upper half come with M89.
- `paging_test` checks the device map through the stand-ins' switch
  `arch_test_device`, and `pte_test` checks the aarch64 format on both
  targets.
