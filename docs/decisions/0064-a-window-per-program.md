# ADR 0064 – A window per program

Status: accepted (M49)

## Context

Since M34 programs lived in eight regions of 6 MiB at the top of a
contiguous run area of 224 MiB, with `run` and `test` in the rest; a
kernel test larger than a region was lent the run buffer. The sandbox
kept a program inside its region by range checks, but everything in the
region was writable and executable, nothing caught a stack that grew
past its bottom, and a fault on that stack could not even be delivered,
since programs run in ring 0 and the processor pushes the frame onto the
same stack: a double fault, then a reset of the machine.

## Decision

- **A window per program.** `proc_init` takes a process table and a
  table of what each window maps, both from frames at boot, and lays the
  windows out from `0xFFFF800000000000`, one per slot and one more for
  `run` and `test`. A slot comes per 32 MiB of RAM (16 to 4096); a window
  is the RAM rounded up to a power of two (1 to 512 GiB). The range check
  of the sandbox covers the window; inside it only what the program uses
  is mapped, with frames from anywhere.
- **Mapping while compiling.** `run_load_into` asks `run_ensure` for 4
  MiB to generate into and doubles it while the generator runs out
  (`gen_out_full`), then for the bss; `run_after_load` gives back what
  the program did not use, maps the stack of 1 MiB at the window's top
  and marks the code executable and read-only. The kernel's loader sets
  `gen_page_text`, so the text ends on a page; the seed never does, and
  the bytes of the kernel and of `gen_test` stay the same.
- **Code read-only, data not executable.** With CR0.WP a write into the
  code faults and ends the program.
- **Services see only mapped memory.** `proc_range_ok` checks the
  window's lower part and its stack, so a pointer into a hole is refused
  instead of faulting in the kernel; `run_write` does the same for `run`.
- **Interrupt stacks.** `kernel/tss.tmxl` builds a GDT with a TSS per
  core; page faults (IST 1) and double faults (IST 2) take stacks of
  their own on every core, so a stack that overflows into the unmapped
  page below it ends only its program.
- **Kernel tests stay identity-mapped.** `test` (admins) loads an
  unrestricted program into frames in a row on the identity map
  (`run_test_take`, the largest of 256, 128 or 64 MiB that is free),
  executable while it runs and given back after it: kernel tests take
  their statics for physical memory and run code they generate there.
  A program compiles once, so the area is chosen before it.
- **Memory comes back.** An ended process gives its window back once
  nothing runs in it (`proc_reap`); `run` gives the run window back
  after each run.
- **TLB.** The kernel's identity map is global; a core reloads `cr3`
  before every program it takes, which drops whatever it kept of windows
  that were mapped anew, and `paging_flush_global` drops everything when
  the kernel changes its own flags.
- **The copy of request records into kernel memory** moves to M51: with
  one thread per program nothing can change a record while its service
  runs.

## Consequences

- No limit of eight programs, no 6 MiB per program, no reserved run area;
  `tamxos-next` has 92 slots and windows of 4 GiB, the Lenovo 510 and
  16 GiB.
- `windows-test.ps1` runs a program with 100 MiB of statics, a write
  into its own code, a stack overflow, a read from a hole, a service
  handed a pointer into a hole and twelve programs at once.
- A program still pays a frame per 4 KiB page and a page table per
  2 MiB; larger pages for large statics can come later.
- Programs still cannot grow; M50 adds `sys_reserve` and `sys_grow`.
