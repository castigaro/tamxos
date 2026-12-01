# ADR 0077 – Caches from frames

Status: accepted (0.38.0)

## Context

Roadmap 4 gives the kernel a floor that holds a file cache of a
hundredth of the RAM (ADR 0062) and asks the caches to shrink at yellow.
Until 0.37.0 nothing could: the file cache was a static megabyte of
256 direct-mapped blocks, the screen's RAM copy a static array of
1920 × 1200 pixels (9 MiB on every machine), and the desktop's table of
eight windows carried a terminal of 322 KiB in each slot, open or not.

## Decision

- **Cache frames count as free.** Frames of the owner `cache` belong to
  memory the kernel can take back at once, so `mem_reserve` adds them to
  the free memory that sets the level. Growing or dropping a cache never
  moves the level itself, which keeps the caches from flapping at a
  border.
- **The file cache grows from frames.** The static base of 256 entries
  stays; beyond it every entry is a frame of its own, its record in
  pages of 256. kmain sets the goal: the floor's cache part less the
  screen's copy, rounded down to a power of two of entries, up to 1 GiB.
  The cache grows from the domain's poll by up to 1024 frames per round
  and doubles its entries when a step is complete, but only once the
  level has been green for 30 s. It stays direct mapped and write
  through, so a resize only drops copies: a larger cache leaves old
  copies at entries it no longer looks at, and only a shrink, which must
  look there again, clears them.
- **The screen's copy is sized to the screen.** It takes contiguous
  frames of the owner `cache` at boot; without it reads go to the device
  as before. At yellow it is given back; once the caches may grow again
  the desktop takes it and repaints, so the copy holds what is shown.
- **Both give back at yellow.** `mem_poll` publishes the level and
  whether the caches may grow in two shared words (`kernel/memlevel.tmxl`),
  since the domains `fs` and `desk` cannot read the clock; each cache
  reads them in its own poll.
- **The window table opens slots by the RAM.** It holds 32 slots, and a
  session uses one per 256 MiB, 8 to 32. A shell window takes its
  terminal from frames when it opens and gives it back when it closes;
  a shell keeps its record once its slot was opened, since a job of the
  shell may still name it. A window whose terminal finds no frames is
  not opened.

## Consequences

- The kernel image's statics shrink by about 12 MiB, which every
  machine gets back; a 16 GiB PC caches 128 MiB of its disk.
- After yellow the caches stay small for 30 s of green. A machine that
  sits just above yellow keeps them; one below it runs with the static
  megabyte and reads the screen from the device.
- The frames of open terminals count in the kernel's peak, the caches'
  frames do not, since the floor already holds their part.
- M56b builds on the window table for program windows that fill any
  screen; M56c is the admins' share of the disk.
