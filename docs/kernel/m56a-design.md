# M56a – Caches from frames

ADR 0077 decides the shape; this page holds the details. Version 0.38.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/memlevel.tmxl` | `mem_level_now` and `mem_grow_ok`, shared words that `mem_poll` writes; `mem_caches_grow`, `mem_caches_drop` |
| `kernel/memory.tmxl` | `mem_cache_bytes` (the floor's cache part), the caches' frames counted as free in `mem_reserve`, `MEM_CALM_TICKS` (30 s) |
| `kernel/fs.tmxl` | the file cache: `FsCacheEntry`, `fs_cache_dir`, `fs_cache_index`, `fs_cache_holds`, `fs_cache_mark`, `fs_cache_bytes_of`, `fs_cache_size`, `fs_cache_poll`, `fs_cache_shrink` |
| `kernel/fb.tmxl` | the screen's copy: `fb_shadow` as a pointer, `fb_shadow_take`, `fb_shadow_give`, `fb_shadow_lend` for host tests, `FbInfo.shadow` |
| `kernel/desktop.tmxl` | `desk_shadow_poll` once a second; 32 slots, `desk_windows`, `desk_set_windows`, `Window.term` as a pointer, `desk_term_take`/`desk_term_give` |
| `kernel/deskcore.tmxl` | 32 shells as pointers, `desk_shell_take`, an output hook per slot |
| `kernel/main.tmxl` | the cache's goal and the slots from the RAM; `fs_cache_poll` in `kernel_fs_poll` |
| `kernel/shell.tmxl` | a `caches` line in `mem`, the cache's size in `df` |

## The file cache

| Entries | Where |
| --- | --- |
| 0 to 255 | the static base, `fs_cache_data`, `fs_cache_tag`, `fs_cache_valid` |
| 256 to n − 1 | a frame each, the tag and the frame in an `FsCacheEntry` of 16 bytes, 256 to a page, the pages in `fs_cache_dir` (1024, so 262144 entries, 1 GiB) |

A block's entry is its sector's block number masked with n − 1. The goal
is the floor's cache part, a hundredth of the RAM from 4 MiB to 1 GiB,
less the screen's copy, rounded down to a power of two of entries.

```
kernel_fs_poll (every 100 ms, inside fs)
  fs_cache_poll
    yellow or worse      -> fs_cache_shrink: every frame and page back, n = 256, all entries cleared
    may grow, n < goal   -> up to 1024 frames for the entries n .. 2n - 1, then n = 2n
```

A larger cache leaves the old copy of a block at the entry the smaller
one used; nothing looks there while the cache is larger, and the shrink
clears the base before the base is used again. Writes go to the device
first and then into the block's entry, so a dropped cache loses nothing.

## The screen's copy

`fb_init` takes `width × height × 4` bytes of contiguous frames of the
owner `cache` for the copy; a failed take leaves reads on the device.
`desk_shadow_poll` (from `desktop_tick`, once a second) gives the copy
back at yellow and takes it again once the caches may grow and the
desktop owns the screen, then repaints the whole desktop so that the
copy holds every pixel.

No copy is taken while the desktop is in RAM for a viewer
or a phone, where `fb_read` reads the picture itself. A change of the
screen (`fb_set_raw`) marks the copy invalid but keeps its frames;
`fb_shadow_take` reuses them when the new size fits and gives them back
otherwise, and `fb_shadow_give` gives them back at yellow even then.
Before this was so, a copy taken in RAM was lost when the desktop went back onto
the device: 3 MiB of the owner `cache` that no one held, and the
cache-test found them at red. `fb_shadow_test` covers it.

## The levels

`mem_reserve` takes the free frames plus the caches' frames as free
memory. A cache that grows takes frames out of the floor's cache part,
so no level changes with it; at yellow the caches give real frames back
to the programs' promises. What programs may take counts only the real
free frames (`MemReserve.cache` is taken off in `mem_for_programs`, and
`proc_mem_avail` reads `pmm`), so a charge never counts on a cache;
programs that come close to their limit bring the level to yellow
first, which frees the caches for them. `mem_poll` notes when the level turned green
and sets `mem_grow_ok` after `MEM_CALM_TICKS`. It publishes the level and
`mem_grow_ok` as shared words in `kernel/memlevel.tmxl`, since `fs` and
`desk` cannot read the clock and so cannot work out the calm time
themselves.

## The window table

| Part | Size | When |
| --- | --- | --- |
| `desk_wins`, `desk_order` | 32 slots of about 1 KiB | static |
| a terminal (`Term`) | 79 frames, 322 KiB | taken when a shell window opens, given back when it closes |
| a shell (`Shell`) | 18 frames, 72 KiB | taken the first time its slot opens, then kept |

`desk_windows` is one per 256 MiB of RAM, 8 to 32; `desk_find_free`
looks only at those slots.

## Numbers on `tamxos-next`

| What | Value |
| --- | --- |
| the cache's goal on 2973 MiB with a screen copy of 2 MiB | 16 MiB, reached 30 s after the boot |
| the kernel image with its statics | 93 MiB, about 12 MiB less than in 0.37.0 |
| four growers to red | the file cache down to its static MiB, the screen's copy gone, both back 30 s after kill |

## Tests

- `kernel/tests/fscache_test.tmxl`: a RAM disk of 8 MiB and a test pmm;
  the goal rounded down, growth in steps only while the memory may grow,
  a file of 600 blocks read twice without the disk, a shrink at yellow
  with every frame back, no growth at yellow, and a block written after
  the growth that reads as written after a shrink.
- `kernel/tests/desktop_test.tmxl` sections 26 to 28: reads go to the
  device without a copy; with a lent copy they read the copy, which goes
  at yellow and comes back with a repaint; section 61: a shell window's
  terminal from the pool and back, the slots from `desk_set_windows`,
  and a window refused when the pool is empty.
- `kernel/tests/desk_pool.tmxl` and `desk_outside.tmxl`: terminals and
  shells for host tests from static pools.
- `scripts/cache-test.ps1` (`tamxos-next`): the cache at its goal and the
  screen's copy there after 30 s of green, growers on every core to red,
  both caches given back, a file of 4 MiB intact, the shell answering,
  and both back after kill.
