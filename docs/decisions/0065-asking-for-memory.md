# ADR 0065 – Asking for memory

Status: accepted (M50)

## Context

Since M49 every program has a window as large as the RAM, but only its
image and its stack are mapped: a program's memory is what its statics
declared when it was compiled. A program that needs more for one file
than for another, such as the viewer, had to declare its largest case
(2.5 MiB) and refuse everything beyond it. M47 gave the kernel a reserve
and pressure levels, but nothing asked the reserve before taking frames.
Roadmap 4 wants programs to ask before they work, a refusal they cannot
ignore, and no overcommit: memory a program was given is never taken
back.

## Decision

- **A heap above the image.** `sys_reserve(g, bytes)` maps zeroed frames
  at the end of the program's heap, which starts on the page after its
  image (`Process.heap`), and answers at once. `sys_grow(g, bytes)` makes
  the last area longer in place, `sys_shrink(at)` gives back the heap
  from an area on, `sys_meminfo(m)` tells the level, what the program may
  still take, what it maps and the three largest programs. The heap is
  one piece that grows and shrinks at its end; a free page stays between
  it and the stack.
- **Granted means mapped.** A grant takes its frames at once, so nothing
  is charged that is not there and nothing is taken back later. What a
  program may take is the free memory above the reserve: above the
  kernel's part and the admins' share for a plain user, above the
  kernel's part for an admin (`mem_keep`). Loading a program follows the
  same rule (`proc_map_keep`), so a plain user cannot start programs into
  the admins' share either.
- **The refusal is a type.** The answer is the union `Grant` with the
  cases `granted : @u8` and `refused : u64` (what may be taken now). A
  union's payload is read only through `match` or `is`, so a program
  cannot reach the memory without a case for the grant, and an
  exhaustive `match` needs a case for the refusal: a refusal cannot pass
  for memory. This uses the checker's existing rules; no language
  feature was added, since none of the three call sites needed one. A
  program that wants another pointer type declares a union of the same
  two cases and calls `sys.call(SYS_RESERVE, &g, bytes, 0)`; the kernel
  writes the tag and the address, the layout is the same.
- **Pressure.** `mem_poll` works out the level each round and calls
  `mem_level_hook` when it changes; `proc_memory_level` puts `EV_MEMORY`
  with the level and what a plain user may take into every live
  program's queue. The reserve's floor counts the process table's real
  slots. The kernel's file cache is still a static megabyte, so there is
  nothing to shrink at yellow yet.
- **Libraries.** `lib/alloc.tmxl` divides a grant into blocks (first fit,
  neighbours merged, answers as a `Grant` too) and can grow its area
  through `sys_grow`. `lib/ui` has `ui_dialog_memory`, the standard dialog
  that names the need, the free memory and the largest programs.
- **Safe saving.** `fs_replace` takes the old file out of its directory
  and puts the new one in its place with the old one's owner and mode in
  one transaction, then frees the old blocks. A TamFS stream writes
  `<path>.saving` and replaces the file at its end; dropped, it leaves
  the old file. `sys_save` does the same for one buffer, and
  `sys_replace` is the rename that replaces. Where the directory does not
  allow the new name, the stream writes in place as before.

## Consequences

- The viewer reads a file of any size that fits the free memory, and is
  refused before it reads anything otherwise; the editor's and the file
  manager's writes no longer lose the old file to a full disk or a
  crash.
- Programs that keep their old fixed statics work unchanged.
- A crash after the replace's commit but before the old blocks are freed
  leaves those blocks in use without an inode in a directory; `disk
  check` reports them.
- One heap per program: memory given back in the middle stays mapped
  until everything after it goes too; `lib/alloc` reuses it inside.
- Threads (M51) share the heap; their stacks will come from it.
- Since 0.26.1 a window that is given back whole also gives back the
  page directories and tables under it (`paging_release`); before, a
  program that had mapped 16 GiB left 32 MiB of tables behind.
