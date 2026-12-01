# ADR 0078 – Sharing memory

Status: accepted (0.39.0)

## Context

Every program window is a range of one page tree, and every frame in it
belonged to that window alone: an unmap freed it, the swap's clock could
take it, and a program's pins covered only its own services. Programs
could not hand each other memory. Roadmap 4 also asks that the desktop
"maps a program's pixels instead of copying them, so windows fill any
screen". The desktop never copied: `desk_blit` reads a program's pixels
in place through the shared tree. What kept windows small was the
programs' static pixel arrays of 1024 × 768 and the loaders, which took
no mode above 1920 × 1200.

## Decision

- **A share is frames with a count.** `kernel/share.tmxl` keeps 256
  shares on the first core: their pages, a list of their frames, the
  maker's user, a mode and the windows that map them. Ids carry a
  generation, so the id of a freed share names nothing. The maker pays
  for the frames like a reservation, from what it may take.
- **Shared entries are never freed by an unmap.** A share's pages are
  mapped with the available bit `WIN_SHARED`; `win_unmap_in` clears such
  an entry and returns no frame, so `win_drop`, `win_cut` and the
  window's teardown leave the frames to the share. The last unmap frees
  them.
- **A band of each window holds the shares.** The quarter of the window
  below the gap under the thread stacks; the heap ends below it. The
  swap's clock walks only the heap, so shared pages are never swapped.
  A program maps up to 8 shares; `proc_range_ok` accepts a writable one
  for services, `proc_range_read` a read-only one too for window pixels.
- **Who may map.** The maker always maps writable. Others of the same
  user, or admins, map a share made `SHARE_READ` read-only and one made
  `SHARE_WRITE` either way; a `SHARE_PRIVATE` share is the maker's
  alone. A write to a read-only mapping is a page fault that ends the
  program.
- **Dropping waits for quiet.** `share_drop` is refused while the share
  holds the window's pixels or another entry of the program runs, waits
  in a queue, is away or serves, so no core keeps the pages in a TLB;
  the window's teardown drops every share after the program ended.
- **Windows take the room the screen gives.** The service `win_room`
  names the largest pixels a window can show; Files and Edit reserve
  that many from their heap at start instead of static arrays, so
  maximized they fill any screen. The loaders take modes up to
  4096 × 2400; drawn at scale 2, a 4K screen is a desktop of
  1920 × 1080.

## Consequences

- The services 48 to 51: `share_make`, `share_map`, `share_drop`,
  `win_room`. `mem` names the shares while any live.
- A 4K firmware mode is taken by default; a PC whose monitor offers one
  now draws its desktop at 1920 × 1080 with glyphs of 16 × 16.
- The heap of a program may grow to three quarters of its window less
  the stacks. Windows are as large as the RAM rounded up to a power of
  two, so on a machine whose RAM is a power of two one program alone
  may charge a quarter less than before; with any other RAM size little
  or nothing changes.
- A share is not swapped and not cut; a program that maps a large share
  holds real memory as long as any window maps it.
