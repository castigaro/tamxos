# M50 – Asking for memory

ADR 0065 decides the shape; this page holds the details. Version 0.26.0, the page tables 0.26.1.

## The pieces

| File | What |
| --- | --- |
| `kernel/proc.tmxl` | `ProcGrant`, `ProcMemInfo`, `Process.heap`, `proc_mem_avail`, `proc_map_keep`, `proc_heap_map`, `proc_sys_reserve`, `proc_sys_shrink`, `proc_meminfo`, `proc_memory_level`, `PROC_SYS_RESERVE` to `PROC_SYS_MEMINFO` (39 to 42), `PROC_EV_MEMORY` (11), the stream's `.saving` file (`proc_stream_tmp`, `Process.stream_direct`) |
| `kernel/memory.tmxl` | `mem_keep`, `mem_slots`, `mem_cores`, `mem_level_hook`, the level in `mem_poll` |
| `kernel/fs.tmxl` | `fs_replace` |
| `kernel/main.tmxl` | `mem_slots`, `mem_level_hook`, `mem_cores`; `lib/alloc.tmxl` embedded |
| `lib/sys.tmxl` | `Grant`, `MemInfo`, `MEM_GREEN` to `MEM_BLACK`, `EV_MEMORY`, `sys_reserve`, `sys_grow`, `sys_shrink`, `sys_meminfo`, `sys_replace`, `sys_save` |
| `lib/alloc.tmxl` | `Alloc`, `alloc_init`, `alloc_take`, `alloc_give`, `alloc_free` |
| `lib/ui/widgets.tmxl` | `ui_put_size`, `ui_dialog_memory` |
| `programs/view/main.tmxl` | `view_take`: the file's area before the read, the dialog on a refusal |
| `programs/grow.tmxl` | the test program: steps of memory until a refusal |

## The heap

```
[base, base + heap)          the image: text, blobs, data, bss, guard
[base + heap, base + low)    the heap: the areas reserve and grow mapped
[base + low, top - high - 4096)   free for the heap
[top - high - 4096, top - high)   a page that stays free
[top - high, top)            the stack
```

`heap` is the image's bytes rounded up to a page, `blob + bss +
RUN_GUARD`. `low` is where the heap ends.

## The services

| Service | Arguments | Answer |
| --- | --- | --- |
| 39 reserve | `p` the grant, `b` bytes | the grant: `granted(base + low)` with `low` moved by `b` rounded up to a page, or `refused(may)` |
| 40 grow | `p` the grant holding the area, `b` bytes | `granted(area)` with the heap ending at the area plus `b` rounded up, or `refused(may)` with nothing changed |
| 41 shrink | `p` an area's start | 0, the heap ending at `p`; `SYS_FAIL` outside the heap |
| 42 meminfo | `p` the `MemInfo` | 0 |

`may` is `proc_mem_avail(admin)` capped by the room left before the
stack's free page. A size of 0, a size larger than the window, and a
grow from an address that is not a page of the heap answer
`refused(0)` with `SYS_E_ARG`. A granted area is zeroed (`mem.set` after
the frames are mapped). Both unions have the tag at offset 0 (0 for
`granted`, 1 for `refused`) and the payload at 8.

`proc_mem_avail_frames(admin)` is the free frames' bytes above
`mem_keep(admin)`: `R`, the kernel's part plus the admins' share, for a
plain user, the kernel's part for an admin. While a program loads,
`proc_map_keep` makes `proc_map_fresh` stop at the same line, so the
load ends with `PROC_START_MEM`.

## Page tables

`proc_win_free`, which runs when a window is given back whole (an ended
process in `proc_reap`, `run` after each run), calls
`paging_release(base, base + size)`: a window is whole 1 GiB entries of
the PDPT, so every page directory and page table below them is freed
and the entries cleared, and the first core reloads `cr3`; the other
cores reload it before their next program. Shrinking a heap keeps the
tables, so they are bounded by what live windows once mapped.

## Pressure

`mem_poll` works out the reserve every round of the main loop; when the
level differs from the one before, `mem_level_hook` (`proc_memory_level`)
gives every live program `EV_MEMORY` with the level in `a` and what a
plain user may take in `b`. Levels as in M47: green above `2R`, yellow
above `R`, red above the kernel's part, black below it. The floor counts
64 KiB for each of `mem_slots` process slots, set from the table at boot.

## Safe saving

`fs_replace(old, new)` in one call of the file system: both files must
exist as files (an absent `new` is a plain rename); `new`'s directory
entry goes, `old` is renamed to `new` and takes `new`'s owner and mode,
and the transaction point commits that; then `new`'s old blocks and
inode are freed in steps. The service rename with `b` 1 is the replace;
on `/boot` it removes and renames.

A stream on TamFS writes `<path>.saving`. Its end with keep truncates it
to the bytes written and replaces `<path>` with it; a failure removes
it and keeps the first error. Its end without keep removes it, so the
old file stays. When `<path>.saving` cannot be made because of the
rights or the name, the stream writes `<path>` in place as before
(`stream_direct`). A program that ends during a stream leaves
`<path>.saving`.

## Tests

- `proc_test` 37: a dropped stream keeps the file on TamFS too; 44: the
  program `t/mem.tmxl` with `proc_mem_avail` at 64 KiB: reserve, grow in
  place, a refusal of 200000 bytes with 65536, `meminfo`, shrink, a size
  of 0, a reserve that reuses the given-back page zeroed, and
  `EV_MEMORY` after `proc_memory_level(MEM_YELLOW)`; 45: `sys_save` twice
  over a file with mode 52.
- `alloc_test`: blocks, a refusal with the largest free block, a merge,
  zeroing.
- `ui_test` 17: the dialog's lines.
- `memory_test` 16: the floor with 4096 slots.
- `paging_test` 95 to 97: a directory and two tables of the upper half
  given back after their pages, and mapped again.
- `scripts/reserve-test.ps1` on `tamxos-next`: one grower per core in
  the instance's size and with 2 GiB and two cores; every grower
  refused, what they got against what admins could take, a new SSH
  login and the shell answering, `mem` at red or yellow with nothing for
  plain users, the growers on the cores, and the memory back after
  `kill`.
- `scripts/apps-test.ps1` 6: the viewer refused the memory for a file
  while `grow.tmxl` of tam holds the rest, and the file shown after the
  kill.

## Notes from later rounds

- The program's union `Grant` holds `granted : @u8` first and `refused
  : u64`; the kernel's `ProcGrant` has the same layout. The pointer is
  read only through `match`: that is the checker's part, and no
  language feature was added for it.
- `mem_slots` and `mem_cores` are set in `kmain`.
