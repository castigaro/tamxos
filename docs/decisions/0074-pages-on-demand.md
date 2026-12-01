# ADR 0074 – Pages on demand

Status: accepted (M54, 0.35.0)

## Context

Since M50 `reserve` and `grow` map and zero every page of an area
before they answer: a program that reserves 512 MiB for a table it
fills sparsely waits for 131072 frames to be taken and zeroed, and those
frames are gone for every other program at once. A page fault in a
program always ended it, even in memory it was granted. The window's
page tables were changed only by the first core, through `paging.tmxl`,
whose state is the first core's, so no other core could map a page.
Services touch program memory after `proc_range_ok`, which only
compared offsets.

## Decision

- **Charged at once, mapped on first use.** `reserve` and `grow` charge
  an area: `pmm` promises its frames (`pmm_promise`), and free memory
  for everybody is the free frames less the promised ones. A promised
  frame is taken only by a page of that area, and no other allocation
  may take the last promised frames, so a grant stays real memory with
  no overcommit. Nothing is mapped until the program touches a page.
- **A fault in the heap waits for its page.** A page fault of a program
  on a page that is not present is not an end any more: the program
  goes back to the kernel with `PROC_WHY_PAGE` and its registers, the
  kernel fills the 16 pages around the address that lie in the charged
  heap (64 KiB, aligned) with zeroed frames and lets the program run the
  instruction again. A fault outside the heap, or on a present page,
  ends the program as before.
- **The window's tables belong to a domain.** `domain win after mem`
  (`kernel/winmap.tmxl`) holds every change to the tables below the
  program windows, the heaps' charged ranges and their promises. It
  walks the tables through the identity map from its own root and
  creates the windows' PDPTs at boot, so it needs none of the first
  core's statics: a core fills a page of the program it runs right
  where the fault came back (`core_run`), the first core in
  `proc_after`. `fs` and `compile` enter it after their own.
- **Services pin what they touch.** Every service checks a range of
  program memory with `proc_range_ok` before it touches it, so that
  check now pins the range: the heap pages in it are filled first, and
  a range it cannot fill is refused as before. Each service holds a pin
  on its program from its start to its answer (`Process.pins`), and a
  window goes back only without pins. Pages never leave a heap except
  through `shrink` and the end of the program, so a pinned page stays
  until the service answers; swap (M55) will make the pin the rule for
  taking pages away.
- **Stacks and the image stay mapped at once.** The image, the stack
  and the thread stacks are mapped when they are made, as before.

## Consequences

- `reserve` answers in the time of its bookkeeping, and memory that is
  charged but never touched costs no frames, though it is held back.
- A first touch costs a trip into the kernel per 64 KiB; on a core it
  stays on that core.
- A frame for a page table may come from a promise too, so a grant
  that needs tables does not fail when memory is tight; the promise of
  an area counts one table per 2 MiB and two more.
- `cores` shows the pages each processor filled (`pages N`).
- Host tests drive the fault path with frames: the window tables are a
  tree of frames from a test `pmm`, and `proc_page_fault` stands in for
  the exception, since the host cannot read `cr2`.
