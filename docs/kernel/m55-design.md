# M55 – Swap

ADR 0076 decides the shape; this page holds the details. Version 0.37.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/swap.tmxl` | in `fs`: the file `/var/swap`, its extents, the key, `swap_write`/`swap_read`, `swap_page_in`, `swap_evict`, the setting in `/etc/swap`, the size rules (`swap_target`), `swap_start_fs`, `swap_stop_fs`, `swap_boot`, `swap_switch`, `swap_info` |
| `kernel/winmap.tmxl` | in `win`: swapped entries (`WIN_SWAPPED`), the slot table (`WinSlot`, `win_slot_dir`), the clock (`win_victim`), `win_swap_out`, `win_slot_of`, `win_swap_in`, `win_keep`, `win_pin_at`; fills answer `WIN_IN_SLOT` and `WIN_NO_FRAME` |
| `kernel/pmm.tmxl` | `pmm_backing` (the free slots as room for promises), `pmm_stalled`, `pmm_frames_left`, `pmm_pick_as`, `pmm_backing_give`/`take`/`drop`, `pmm_stall` |
| `kernel/fs.tmxl` | `fs_hold` (the guard), `fs_place` (blocks without data), `fs_extents_of`, `fs_block_sector` |
| `kernel/crypt.tmxl` | `crypt_below_read`/`crypt_below_write`: sectors below the volume |
| `kernel/proc.tmxl` | `PROC_PAGE` (7), `proc_page_fill`, `proc_pin` and `proc_range_ok_fs`, `proc_block_now`, `proc_swap_poll`, `proc_swap_victim`, `proc_swap_idle`, `proc_swap_window`, `proc_keep_pixels` |
| `kernel/smp.tmxl` | `core_page` through `proc_page_fill` |
| `kernel/shell.tmxl` | `swap`, a `swap` line in `mem`, `page` in `ps`, `encrypt` refused while swap is on |
| `kernel/main.tmxl` | `swap_boot` after the mounts, also after an unlock over SSH |
| `programs/fill.tmxl` | the test program |

## The file

`swap_start_fs` works out the blocks (`swap_target`), gives `/var/swap`
exactly that many with `fs_place`, which takes blocks through
`fs_bmap_alloc` in one transaction with a commit point every 4096 blocks
and writes no data, and reads its extents back (at most 349). Each
extent must follow the one before it and lie in the data area, or swap
stays off. Slot `s` is file block `s`, at sector `fs_base + 8 ×
(start + s − logical)` of its extent; `swap_sector_of` finds it by a
binary search. `fs_hold(ino)` makes `fs_file_for_write`, `fs_delete_at`,
`fs_rename_at` and `fs_replace` refuse that inode with `FS_E_DENIED`.

| Rule | Value |
| --- | --- |
| without `/etc/swap` | half the RAM, 512 MiB to 8 GiB; none on a volume below 16 GiB |
| `/etc/swap` with a size | that size, at most 8 GiB, also on a small volume |
| always | at most a quarter of the free blocks plus the file's own; none below 256 blocks, on a USB root or a live stick, or with `off` |

A start without swap removes the file, so `swap off` gives its blocks
back at the next boot.

## A page out

```
main loop (first core)    proc_swap_poll: frames below the kernel's share of the reserve,
                          or an entry in PROC_PAGE
                          -> proc_swap_victim: the idle program furthest above its floor
                          -> swap_evict(base, 16), inside fs:
win                         win_victim: the clock over the heap's tables, accessed bits
                            cleared, a page with a clear bit and a slot held for it
fs                          swap_write: counter + 1, the frame copied and sealed,
                            8 sectors written below the volume
win                         win_swap_out: the entry becomes slot << 12 | WIN_SWAPPED,
                            invlpg, the tag and counter kept, the frame freed
```

A program is idle (`proc_swap_idle`) while none of its entries runs, waits
in a queue, is away for a file service or holds a pin. Only the first
core moves an entry out of `SCHED_OWN_KERNEL`, and it is the one taking
pages, so no core can start the program meanwhile and no TLB holds its
pages: a core loads `cr3` before every program it takes. A blocking
service (sleep, yield, a word's wait, join, an event's wait) lets its pin
go while it waits (`proc_block_now`); what it touches afterwards goes
through `proc_req_done`, which checks and pins again.

The clock walks the entries of one page table at a time and skips the
2 MiB of an absent table. The pages of `win_keep` (the pixels from
`sys_window` and `sys_resizable`) are passed over. Each round takes at
most 64 pages; the floor is 256 present pages, 512 for the program in
focus.

## A page back

| Where | What |
| --- | --- |
| a fault on the first core | `proc_after` → `proc_page_fill`: `win_fill` answers `WIN_IN_SLOT`, `swap_page_in` brings the page back, the fill runs again |
| a fault on a core | `core_page` → `proc_page_fill` right there |
| a range check | `proc_range_ok` → `proc_pin` (`proc_pin_fs` inside `fs`): `win_pin_at` names the first page in a slot, `swap_page_in` brings it back, until the range is present |

`proc_range_ok` enters `fs` for that, so services that already run
inside `fs` check with `proc_range_ok_fs`, `proc_path_fs` and
`proc_req_done_fs` instead.

`swap_page_in_fs` reads the slot's tag and counter (`win_slot_of`), takes
a frame whatever is promised (`pmm_pick_as`), reads and opens the page
into it and maps it with `win_swap_in`, which gives the slot back only
when the entry still holds it. A wrong tag answers `SWAP_IN_BAD` and the
program ends with its page fault. No frame (`SWAP_IN_NO_FRAME`), or a fill
that finds only the low mark of 256 frames (`WIN_NO_FRAME`), puts the
entry into `PROC_PAGE`; `proc_swap_poll` takes pages out and lets it try
again.

## The seal

ChaCha20-Poly1305 under `swap_key`, 32 bytes from `random_bytes` at each
start; the nonce is the slot as 4 bytes and the write counter as 8, the
associated data the slot as 8 bytes. The tag (16 bytes), the counter and
the slot's state live in a `WinSlot` of 32 bytes, 128 to a frame, the
frames in `win_slot_dir` (16384 of them, 8 GiB). The disk gets only the
ciphertext.

## The commit

| Event | Free frames | Free slots | Promised | Room |
| --- | --- | --- | --- | --- |
| a charge of n | | | + n | − n |
| a fill | − 1 | | − 1 | |
| a page out | + 1 | − 1 | | |
| a page back | − 1 | + 1 | | |
| a kernel frame | − 1 | | | − 1 |

The room, `pmm_free_frames`, is the free frames plus the free slots less
the promised frames; `pmm_promise` and every plain allocation see it, and
so do `mem` and what programs may take. `win_swap_stop` takes the slots
out of the room only when no page is in them and the promises still fit
(`pmm_backing_drop`).

## Stalls

`proc_swap_window` adds up, each second, the time entries waited in
`PROC_PAGE` and the time page reads took (`proc_swap_wait_us`) against
the time programs ran (`proc_swap_run_us`, from the CPU window). Above a
tenth swap stalls: `pmm_stall(true)` makes `pmm_promise` refuse what the
free frames cannot hold, until a second below the mark. `swap` shows it.

## Numbers on `tamxos-next`

| What | Value |
| --- | --- |
| the swap of `swap on 64` on the 59 MiB volume | 10 MiB, 3 or 4 extents |
| two programs of 2893 and 9 MiB, four rounds each over every page | about 15000 pages out and back, no bad seal |

## Tests

- `kernel/tests/winmap_test.tmxl` sections 14 to 21: slots as room, the
  clock clearing a bit and taking the next page, a page out with its
  frame back and the room unchanged, the slot named by a fault and a pin,
  the kept range passed over, a page back and a stale slot refused, a
  cut giving slots back, a charge beyond the frames, a stop refused and
  a stall refusing.
- `kernel/tests/swap_test.tmxl`: a RAM disk of 8 MiB; sizes in MiB, the
  setting in `/etc/swap`, the size rules, the file with its extents and
  its guard, pages out with no plain copy on the disk and back with
  their contents, a changed byte breaking the seal, stopping, and the
  file given back with `off`.
- `kernel/tests/proc_test.tmxl` sections 60 and 61: a fault with no frame
  above the low mark waits in `PROC_PAGE` and goes on after a round, and
  a stall refuses a charge that needs the slots. Host tests set the low
  mark `win_low` small.
- `scripts/swap-test.ps1` (`tamxos-next`): `swap on 64`, the file held
  against `rm` and `mv`, `encrypt` refused, two `fill` programs together
  beyond the RAM with every page intact in four rounds each, a third
  charge refused, no marker in the plain on the disk image, a killed
  container starting with swap on and empty, then `swap off` and the
  file removed. `tamxos-next`'s volume is below 16 GiB, so it has swap
  only while this test runs.
