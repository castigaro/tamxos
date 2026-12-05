# ADR 0124 – The MMU, port I/O and the run area behind arch_* names

Status: accepted (1.6.4)

## Context

After step 2 (ADR 0123) three portable places still held x86 code:
`kernel/paging.tmxl` loaded cr3, set CR4.PGE, flushed the TLB with
`invlpg` and through PGE, asked CPUID for 1 GiB pages and NX, set
EFER.NXE and CR0.WP; `kernel/winmap.tmxl` flushed with `invlpg`; the
virtio drivers read their legacy window through `port@`; and
`kernel/tamxl/run.tmxl` held the asm that calls a run program and its two
traps and read the interrupt frame field by field. Nothing guarded the
split itself: a portable file could `use` an x86 file again, or call an
x86 intrinsic, and only a manual scan would notice.

## Decision

- **The MMU's control:** `kernel/arch/x86/mmu.tmxl`, part of the closed
  provider, gives `arch_mmu_load(root)`, `arch_mmu_global_on()`,
  `arch_mmu_has_giant()`, `arch_mmu_no_exec()` (EFER.NXE, false without
  NX), `arch_mmu_write_protect()` (CR0.WP), `arch_tlb_flush_page(virt)`
  and `arch_tlb_flush_global()` beside `arch_tlb_flush()`. `paging.tmxl`
  keeps its walker, `paging_dry_run` and `paging_split_giant`;
  `IA32_EFER` moves from `cores.tmxl` to `mmu.tmxl`.
- **The entry format stays:** the `PAGE_*` bits of `paging.tmxl` and the
  `WIN_*` bits of `winmap.tmxl` stay where they are. AArch64's 4 KiB
  granule has the same four levels of 512 entries, but its bits mean
  other things (a set bit marks a page read-only, a block is a cleared
  bit, an access flag must be set, the memory type is an index), so
  constants per architecture could not carry it; M88 gives both walkers
  entry helpers when the second format exists. The uncached mapping of
  PCI goes with them.
- **Port I/O:** `kernel/arch/x86/io.tmxl` gives `arch_io_read8`, `16`,
  `32` and `arch_io_write8`, `16`, `32` on a port number; `virtio_net`
  and `virtio_blk` keep the window's first port as a number. On AArch64
  (M90) the same names reach PCI's I/O window as memory.
- **The run area:** `arch_run_call` (was `run_call`), `run_trap`,
  `run_index_trap` and their entries move to `kernel/arch/x86/switch.tmxl`,
  since the asm reads `run_ctx`, `run_outcome_`, `run_fault_addr_` and
  `run_index_fault` of `run.tmxl` by name; `arch_gate_run_trap` and
  `arch_gate_run_index` give the slots' addresses. `run.tmxl` reads the
  frame through `arch_frame_*`, with the new `arch_frame_error`. A program
  that reaches `run.tmxl` takes `kernel.tmxl`.
- **A seed test keeps the split:** `seed/src/split_tests.rs` fails when a
  portable kernel file `use`s a file under `kernel/arch/`, and checks the
  portable files for aarch64 in one program with the stand-ins. Until
  M85d it leaves out what reaches the hypervisor (`HYPERVISOR`) and the
  fragments whose owner is left out (`FRAGMENTS`); M85d empties both.

## Consequences

- `paging.tmxl`, `winmap.tmxl`, `run.tmxl` and the virtio drivers hold
  no asm and no x86 intrinsic; 139 portable files check for aarch64, the
  rest reach the hypervisor or are fragments of a file that does.
- `run_test` takes `kernel.tmxl`; the VS Code extension takes it for a
  file that reaches `tamxl/run.tmxl`.
- The stand-ins add the new names: no tables, no TLB, neither 1 GiB
  pages nor NX, ports that read as absent, and no run program.
