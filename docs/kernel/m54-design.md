# M54 – Pages on demand

ADR 0074 decides the shape; this page holds the details. Version 0.35.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/winmap.tmxl` | the domain `win`: `WinHeap`, `win_setup`, `win_fresh`, `win_drop`, `win_grow`, `win_cut`, `win_clear`, `win_fill`, `win_pin`, its own walk of the tables (`win_step`, `win_leaf`) |
| `kernel/domain.tmxl` | `domain win after mem`; `fs` and `compile` after `win` |
| `kernel/pmm.tmxl` | `pmm_promised`, `pmm_promise`, `pmm_unpromise`, `pmm_alloc_promised_as`, `pmm_pick`, `pmm_pick_high`; the free frames less the promised ones |
| `kernel/proc.tmxl` | `PROC_WHY_PAGE` (11), `proc_page_fault`, `proc_save_frame` (since M85c through `arch_ctx_save`), `proc_heap_map` and `proc_sys_shrink` through `win`, `proc_range_ok` pins, `Process.pins`, `proc_serve`, `proc_bsp_pages` |
| `kernel/smp.tmxl` | `core_trap` sends a page fault back with the registers, `core_run` fills it (`core_page`), `Core.pages` |
| `kernel/main.tmxl` | the heap records from `smp_room`, `win_setup` after `proc_init` |
| `kernel/shell.tmxl` | `cores` shows `pages N` |
| `programs/touch.tmxl` | the test program |

## Charging

```
reserve(bytes)       proc_heap_map: win_grow(i, base + heap, base + goal)
                     pmm_promise(pages + pages / 512 + 2), nothing mapped
first touch          #PF, error bit 0 clear, rip in the window
                     -> registers saved, PROC_WHY_PAGE, the address
                     -> win_fill(base, addr): 16 pages of the aligned 64 KiB
                        that lie in [lo, hi), each a zeroed frame from the promise
                     -> the instruction runs again
shrink(at)           win_cut(i, at): the pages from at on back, the promise cut
                     to what the rest may need
end of the program   proc_win_free: win_clear(i) gives the promise back, the
                     window's pages and tables go back as before
```

A promised frame is counted out of the free frames at once:
`pmm_free_frames` is `nfree - promised`, so `mem`, the levels and what a
program may take see a charged area as used. `pmm_alloc_as`, the frames
above 4 GiB and runs of frames refuse while only promised frames are
left; only `pmm_alloc_promised_as` takes them, and it turns one promise
into one frame. `pmm_take` zeroes every frame, so a filled page needs
no work of its own.

`WinHeap` per window: `lo` and `hi` (the charged range as addresses),
`promised` (frames still promised to it, pages and tables), `present`
(its pages mapped now) and `filled` (pages filled on first use since
boot). A frame for a page table comes from the window's promise first,
then from the free frames.

## The domain win

The tables below the windows are changed only inside `win`: the first
core's loads (`proc_win_ensure`, `proc_win_ready` through
`proc_map_fresh`/`proc_unmap`), thread stacks, `reserve`, `shrink`, the
end of a program, and every core's fills. `win_setup` creates the PDPTs
over all windows at boot, so a fill writes only below a window's own
1 GiB entries and needs neither `paging_root` nor `paging.tmxl`'s other
statics; it walks the tables through the identity map. `paging_flags`
(the text of a load) and `paging_release` (a window given back) still
run through `paging.tmxl`, on windows in which nothing runs.

`win` comes after `mem` and before `fs` and `compile`: a file service on
a core checks its ranges inside `fs`, and the compiler's load hooks map
inside `compile`.

## The fault

| Where | What |
| --- | --- |
| first core | `proc_recover`: vector 14 with error bit 0 clear and `rip` in the window calls `proc_page_fault(f, cr2)`, which saves the frame as the context and unwinds with `PROC_WHY_PAGE`; `proc_after` calls `win_fill` and makes the entry ready, or turns it into `PROC_WHY_FAULT` |
| other cores | `core_trap`: the same test, `core_save` (since M85c through `arch_ctx_save`), `c.fault_addr`, `core_unwind(PROC_WHY_PAGE)`; `core_run` calls `core_page` and goes on with the slice, or gives the entry back as a page fault, which the first core tries once more and then ends |

A fault on a present page (error bit 0 set), outside the charged heap
or in kernel code is what it was before. The registers go back exactly
as at the fault, so the instruction that faulted runs again.

## Pins

`proc_range_ok` is the check every service makes before it touches
program memory. For a range that reaches into the heap it calls
`win_pin(base, addr, len)`, which fills every missing page of the range
in the charged heap; a range it cannot fill is refused. `proc_service`
and `proc_core_service` add one to `Process.pins` of the program for the
whole service and take it back at the answer; `proc_end` of a program
clears it, since a blocked service of an ended program never answers,
and `proc_reap` gives a window back only at 0. A program's pixels are
checked by `sys_window` and `sys_resizable`, so the desktop reads only
filled pages.

## Numbers on `tamxos-next`

| What | Time |
| --- | --- |
| `reserve` of 1 GiB | 0 ms (before: every page mapped and zeroed) |
| 64 MiB touched page by page | 20 ms, 1024 fills of 64 KiB |
| a charge's frames | held back at once, taken page by page |

## Tests

- `kernel/tests/winmap_test.tmxl`: a pmm over a static arena, the tree
  of its frames as the tables (`win_setup` with `live` false, which
  leaves out `invlpg`); a charge promises and maps nothing; a
  charge too large is refused; a fill takes 16 pages and two tables from
  the promise, writable and not executable, zeroed; again, outside the
  heap and in another window nothing; the heap's end bounds a fill; a
  pin fills only its range; a cut and a regrow; a clear; with every
  frame promised a plain allocation is refused while the heap still
  gets its pages; fresh frames stop at what they must leave.
- `kernel/tests/proc_test.tmxl` section 53: a program's charge, a page
  fault through `proc_page_fault` with a frame (reading `cr2` faults on
  the host, so the test passes the address), the context saved, the
  fill in `proc_after`, a pinned range, a fault beyond the heap ending
  the program with `#PF`, the promise back after `proc_reap`.
- `scripts/pages-test.ps1` (`tamxos-next`): `touch 256 100` (the charge
  at once, the free memory down by 256 MiB, eight pages far apart, 64 MiB
  page by page, 100 reads into fresh pages, everything back after
  `shrink`), four `touch 128 400` at once while `par spin 4` is started
  and killed five times (no core stops, the cores fill pages
  themselves), `touch beyond` ending with `fault: #PF`, and the memory
  back.
