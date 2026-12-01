# M56b – Sharing memory

ADR 0078 decides the shape; this page holds the details. Version 0.39.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/share.tmxl` | the table of 256 shares on the first core: `share_make`, `share_map_at`, `share_unmap_at`, `share_free`, `share_allowed`, `share_find`, `share_id_of`, `share_count`, `share_frames` |
| `kernel/winmap.tmxl` | `WIN_SHARED` (0x200), `win_share_map`, `win_share_unmap`, `win_entry`; `win_unmap_in` returns no frame for a shared entry |
| `kernel/proc.tmxl` | the band (`proc_share_lo`, `proc_share_hi`), `Process.share_*`, `proc_share_place`, `proc_share_add`, `proc_share_remove`, `proc_share_release` in `proc_win_free`, `proc_in_share`, `proc_range_read`, the services 48 to 51, `proc_win_room` |
| `kernel/desktop.tmxl`, `kernel/deskcore.tmxl` | `desktop_program_room` and the hook `desk_prog_room` |
| `lib/sys.tmxl` | `sys_share_make`, `sys_share_map`, `sys_share_drop`, `sys_win_room`, `SHARE_PRIVATE`, `SHARE_READ`, `SHARE_WRITE` |
| `programs/edit/main.tmxl`, `programs/files/main.tmxl` | pixels reserved for the room at start, the maximum from it |
| `boot/stage2.asm`, `boot/uefi.asm`, `kernel/install.tmxl` | modes up to 4096 × 2400 |
| `docker/run-qemu.sh` | `TAMXOS_SCREEN` and the one-shot file `/data/screen`: `-device VGA,xres,yres,vgamem_mb` |
| `programs/share.tmxl` | the test program |

## A program's window

```
base                                                                   base + cap
| image | heap ... low |  free  | gap | share band (cap / 4) | gap | thread stacks | stack |
                                      proc_share_lo   proc_share_hi
```

The heap's room ends a page below `proc_share_lo`. A share takes the
first free place of its pages in the band (`proc_share_place`); the
program's record keeps offset, pages, entry and whether writable for up
to 8 shares.

## The services

| Number | Service | Answer |
| --- | --- | --- |
| 48 | `share_make(g, bytes, mode)` | the id, the address granted in `g`, or refused with what the program may take |
| 49 | `share_map(g, id, writable)` | the bytes, the address granted in `g`, or refused with 0 |
| 50 | `share_drop(at)` | 1, or failed while the share holds the window's pixels or another entry of the program is busy |
| 51 | `win_room()` | the largest window pixels, width << 32 \| height |

A share's frames come from `pmm` as frames of programs and are zeroed;
the list of their addresses takes kernel frames. A make checks the pages
and the list against `proc_mem_avail` first. Ids carry a generation, so
the id of a freed share names nothing.

A service's range check `proc_range_ok` accepts a range in a share the
program maps writable; `proc_range_read`, used only for a window's
pixels, which only the desktop reads, accepts read-only maps too.

## Entries

| Entry | Bits |
| --- | --- |
| the maker's and a writable map | frame, present, write, `WIN_SHARED`, no execute |
| a read-only map | frame, present, `WIN_SHARED`, no execute |

`win_unmap_in` clears a shared entry and returns 0, so neither
`win_drop` nor the window's teardown frees the frame; `share_unmap_at`
counts the window off and frees the share with the last one. The page
tables stay until `paging_release`. The swap's clock never sees a
shared entry, so a share's pages are never swapped.

## Dropping

`share_drop` needs the program quiet besides the caller
(`proc_share_quiet`): its pins at 1 (the drop itself) and no other entry
running, queued, away or owned by a core. Only the first core moves an
entry out of `SCHED_OWN_KERNEL`, and a core loads `cr3` before every
program it takes, so no TLB keeps the pages afterwards.
`proc_win_free` drops every share of the window after the program ended.

## The screen

The loaders list GOP and VBE modes up to 4096 × 2400 and take the
largest; from a width of 1600 the kernel draws at scale 2, so 3840 × 2160
is a desktop of 1920 × 1080, within the 64 × 48 tiles of the
framebuffer. `desktop_program_room` gives the screen less one pixel on
each side and less the status bar, the title bar and the frame, the
same as a maximize asks for.

## Numbers on `tamxos-next`

| What | Value |
| --- | --- |
| the screen without a one-shot | 2560 × 1600, drawn at 1280 × 800 |
| the editor maximized there | 1278 × 770 |
| the editor maximized on 3840 × 2160 | 1918 × 1050 |
| a share of 1 MiB made, mapped writable and read-only | every word read in both, the answer back, the write to the read-only one a `#PF` |

## Tests

- `kernel/tests/share_test.tmxl`: a share's zeroed frames, the same
  frames in two windows with and without write, a window's drop leaving
  them, the last unmap freeing them, who may map, a new id for a used
  entry, a refused share leaving nothing; the band below the stacks,
  places one after another and again, and a share mapped by two
  programs going with the second release.
- `kernel/tests/screen_test.tmxl`: `screen` takes 3840x2160 and refuses
  beyond 4096x2400; `seed/src/asm/tests.rs` lets the loader set a 4K
  mode, and `asm_test.tmxl` has the new bytes and hash.
- `scripts/share-test.ps1` (`tamxos-next`): a share made, mapped
  writable and read-only by two other programs, the read-only write
  faulting, the drop, `mem`'s line, a dropped and a private share
  refused.
- `scripts/edit-test.ps1` (`tamxos-next`) maximizes the editor and
  checks that it takes the whole room; with `-Screen 3840x2160` it runs
  once on a 4K start.
