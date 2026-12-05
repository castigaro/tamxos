# M49 – A window per program

ADR 0064 decides the shape; this page holds the details. Version 0.25.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/proc.tmxl` | `procs` (`@Process`), `proc_slots`, `WinUse`, `proc_wins`, `proc_window_of`, `proc_window_at`, `proc_map_fresh`, `proc_unmap`, `proc_win_ensure`, `proc_win_ready`, `proc_win_free`, `proc_reap`, `proc_run_release`, `proc_run_mapped`, `Process.low` and `high`, `PROC_START_MEM` |
| `kernel/tamxl/run.tmxl` | the hooks `run_ensure`, `run_after_load`, `run_release`, `run_mapped`; `run_page_text`, `run_no_memory`; the doubling loop of `run_load_into` |
| `kernel/tamxl/gen.tmxl` | `gen_page_text`, `gen_out_full` |
| `kernel/arch/x86/tss.tmxl` | `Tss`, `tss_init`, `tss_unbusy`, `tss_load` |
| `kernel/smp.tmxl` | `core_tss`, `core_ltr`, `core_flush` (since M85c `arch_tlb_flush` in `kernel/arch/x86/mmu.tmxl`), IST entries in the cores' IDT |
| `kernel/paging.tmxl` | `PAGE_GLOBAL`, `paging_set_pge` (since M85c `arch_mmu_global_on` in `kernel/arch/x86/mmu.tmxl`), `paging_flush_global` (since M85c `arch_tlb_flush_global`) |
| `kernel/main.tmxl` | the slots and the window size, `tss_init` before `smp_init` |
| `kernel/shell.tmxl` | `ps` shows mapped memory, in MiB beyond 999999 KiB |

## A window

```
proc_window_of(i) = 0xFFFF800000000000 + i * size
[base, base + low)          blob: text (read-only, executable), blobs, data; bss; guard
[base + low, top - high)    nothing mapped
[top - high, top)           stack, 1 MiB
top = base + size           sys_high; the return address lies at top - 8
```

The slots: `usable / 32 MiB`, at least 16, at most 4096, and no more than
fit below `0xFFFF800000000000 + 128 TiB` with one window for `run`. The
size: 1 GiB, doubled while below the RAM, at most 512 GiB.

## A load

1. `proc_start_as` takes a slot, gives back what an earlier process left,
   and calls `run_load_into` with `run_page_text` set.
2. `run_load_into` asks `run_ensure` for 4 MiB (`RUN_OUT_FIRST`) and
   generates into it; when the generator reports `gen_out_full`, it asks
   for twice as much and generates again, up to the window.
3. With blob and bss known, `run_ensure` maps blob + bss + guard; a
   window that gets no more frames ends the load with
   `run_no_memory` (`PROC_START_MEM`).
4. `run_after_load` (`proc_win_ready`) unmaps the rest of the 4 MiB,
   maps the stack and marks the text pages executable and read-only,
   then reloads `cr3`.

`test` (unrestricted) takes another way: `run_load` asks `run_test_take`
(`proc_test_take`) for 256, 128 or 64 MiB of frames in a row on the
identity map, made executable, loads into them once and puts the run
window back after the run (`run_test_end`, `proc_test_give` sets NX again
and frees the frames). Kernel tests such as `pmm_test` and `paging_test`
take their statics for physical memory, and `run_test` or `proc_test` run
code they generate in their statics.

`proc_win_ensure` and `proc_win_ready` find their window by the address
they get, so the same hooks serve the run window, which `run_load` and
the end of `run_start` give back through `run_release`.

## Faults

| What | How it ends |
| --- | --- |
| a write into the code | `#PF`, the program ends with `fault` |
| a read or write in the hole | `#PF`, the program ends with `fault` |
| a stack below its 1 MiB | `#PF` on IST 1, the program ends with `fault` |
| an address outside the window | the range check, `bounds` |
| a service handed a pointer into the hole | the service refuses it |

`tss_init(cpus)` puts the GDT's three entries and one TSS descriptor per
core (selector `0x18 + 16 * k`) into frames, two stacks of 16 KiB per
core behind them, loads the first core's TSS and sets IST 1 for vector
14 and IST 2 for vector 8; `core_start` loads its core's TSS, and a
restart clears the busy bit first (`tss_unbusy`).

## Tests

- `proc_test`: eight unpaged windows of 256 KiB and a ninth for `run`.
- `desktop_test`: a process table of its own.
- `paging_test`: the global bit on the identity map.
- `scripts/windows-test.ps1` on `tamxos-next`: 100 MiB of statics with
  `mem` and `ps`, the write into the code, the stack overflow, the read
  from a hole, the service with a pointer into a hole, twelve processes
  at once, and the memory coming back.

## Notes from later rounds

- Rule: services check pointers with `proc_range_ok` against
  `Process.low` and `high`, never against the whole window.
- `gen_page_text` ends the text on a page; the seed never sets it, so
  the kernel's bytes and those of `gen_test` stay.
- An ended process's window goes back in `proc_reap`, not in
  `proc_end`, since `sys_exit` ends a program on its own stack; since
  0.26.1 the page tables under the window go back too
  (`paging_release`).
- The kernel's identity map is global, so flag changes of kernel pages
  use `paging_flush_global`, and a core reloads `cr3` before every
  program it takes.
- An index fault's file name is copied out (`run_index_keep`) before
  the window goes back.
- Host tests pass `paged` false and windows in a static area.
