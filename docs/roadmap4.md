# Roadmap 4 – resources without fixed limits

[roadmap3.md](roadmap3.md) ends with version 0.22.1. TamXOs runs on a
real PC, but it uses that PC through fixed numbers chosen in early
rounds: eight program regions of 6 MiB in a reserved area of 224 MiB,
eight programs, eight cores, a frame bitmap for 64 GiB, 32 entries of
the firmware's memory map, one thread per program, and every service on
the first core.

This roadmap replaces those numbers with a resource management built
from the hardware at boot. The same kernel is to run on one core with
2 GB and on hundreds of cores with a terabyte, and it always keeps a
reserve for itself. Since TamXOs owns its kernel, its compilers and its
programs, it can take designs that other systems cannot change any
more without breaking their programs:

- **No overcommit, no OOM killer.** Memory is charged when it is asked
  for; a request either gets real memory or a precise refusal, never a
  later kill.
- **A reserve that learns.** The kernel measures its own peak use,
  keeps it across boots and holds more than that back.
- **Ask before working.** A program reserves what a task needs before
  it starts the task; what was granted stays granted.
- **The checker in charge of the hard parts.** A refusal that a program
  does not handle, a race on shared data and a cycle between kernel
  domains are compile errors.
- **Domains instead of locks.** The kernel is split into parts that
  each run on one core at a time, rather than retrofitting locks.

The rules stay: every milestone ends with a state that boots on
`tamxos-next`, passes its tests, is described in the docs in both
languages, and reaches the Lenovo after the merge. Sizes beyond the
machines at hand (the home server and the Lenovo) are covered by host
tests with simulated memory maps and processor tables.

## The reserve

**Memory.** Programs may commit up to `usable − R + S`, where `S` is
the active swap. `R` is the larger of a floor and 1.25 times the
kernel's measured peak, plus an admin reserve:

- the floor: 16 MiB, 512 KiB per core, the page tables of the memory
  programs may map, 64 KiB per process slot, the largest compile
  workspace seen, and a minimum file cache of `usable / 100` (4 MiB to
  1 GiB);
- the peak: the largest use of the kernel's own frames (tables, DMA,
  compiler), written to `/etc/memhwm` at shutdown and read at boot with
  a decay of 0.9;
- the admin reserve: `max(32 MiB, usable / 256)`, so that a shell,
  `kill` and a login always work.

Pressure levels: green; yellow when free memory falls below `2R` (the
kernel shrinks its caches and programs get `EV_MEMORY`); red below `R`
(requests of plain users are refused); black below `R` minus the admin
reserve (only the kernel allocates).

**Processor.** The kernel takes what it needs at once, and programs use
the rest:

- urgent kernel work (input, network, the screen) runs at once, in
  passes of at most 0.5 ms;
- longer kernel work (the compiler, large copies, key derivation) gets
  at least 25 % of the first core under load, otherwise what is idle;
- programs use the rest of the first core in slices of 1 ms that the
  kernel can take back at any moment; on eight cores and more, about
  one core in 32 belongs to the kernel, and more join under load;
- the share is fair per program, not per thread; the focused window's
  program counts twice; time the kernel spends for a program is
  charged to it.

**Disk.** 2 % of a TamFS volume (64 MiB to 8 GiB) may be used by admins
only, so that the journal and the logs keep running on a full disk.

## M47 – Memory that scales, version 0.23.0 (reached)

- The frame bitmap is sized from the highest usable address (64 KiB
  for 2 GB, 32 MiB for 1 TB), with a summary level so that searches
  stay short, and every frame carries its owner (kernel table, DMA,
  cache, compiler, program data, program table).
- The memory map has no fixed number of entries: stage 2, the UEFI
  loader and the BootInfo pass it at any length.
- The identity map uses 1 GiB pages where the processor has them and
  covers all RAM; kernel pages are global.
- The reserve formula, and `mem` for total, free, reserve, kernel use
  and pressure level; the unused kernel heap goes.

Test: host tests on simulated maps of 2 GB, 64 GB and 1 TB with
hundreds of entries and holes; QEMU with 2, 3 and 12 GB and one and
four cores; the Lenovo.

Reached (ADR 0062, `docs/kernel/m47-design.md`): stage 2 and the loader
pass the whole memory map through `map_addr`; the frame table takes
33 bytes per MiB of RAM below 4 GiB, with the free frames of every
group of 512 and the used ones counted by owner; RAM above 4 GiB is
mapped in 1 GiB pages up to 127 TiB; `mem` shows the reserve and the
level, the peak is kept in `/etc/memhwm`, and the heap is gone.
`scripts/memory-test.ps1` boots 2 GiB with one core, 12 GiB with four
and 2 GiB through SeaBIOS. Global kernel pages moved to M49, where
cores start reloading `cr3`.

## M48 – Processors that scale, version 0.24.0 (reached)

- Per-core records are sized from the processor table at boot; x2APIC
  with the MADT's x2APIC entries, 32-bit APIC ids everywhere.
- The cores start in parallel, so 64 cores are up in less than a
  second; the trampoline takes page tables above 4 GiB.
- A core no longer oversleeps work that arrived just before `hlt`.
- `lock cmpxchg`, `lock xadd`, `xchg` with memory and `mfence` in both
  assemblers.

Test: QEMU with 1, 4, 16 and 64 cores, x2APIC on and off; a host test
with a processor table of 300 entries; the Lenovo.

Reached (ADR 0063, `docs/kernel/m48-design.md`): the MADT's local APIC
and x2APIC entries give every core, the mailboxes come from the frame
allocator, the local APIC runs in x2APIC mode where the processor has
it, and all cores start at once through a trampoline that finds its
core by its APIC id: 64 cores in 30 ms on `tamxos-next`. Cores and the
main loop no longer sleep over a wake. Both assemblers have `cmpxchg`,
`xadd`, `xchg` with memory, `mfence` and `lock`. More than 255 cores
need interrupt remapping for devices, which waits for M52.

## M49 – A window per program, version 0.25.0 (reached)

- Every program gets a large virtual window in the upper half of the
  address space, backed by frames from anywhere; the fixed regions,
  the reserved area and the limit of eight programs go.
- Code becomes read-only and data not executable; guard pages below
  the stack and between windows; a stack that grows too deep ends its
  program instead of reaching another one.
- The compiler writes into the window directly and gets more pages
  when the program is larger than the first guess.
- Services check program pointers against the mapped parts and copy
  each request into kernel memory before checking it.
- Pages freed on one core are reused only after every core has passed
  a new epoch, so no core keeps a stale mapping.

Test: host tests of the process table; programs that overflow their
stack, write to their code, touch an unmapped page or hold 100 MiB of
statics; processes ending on other cores in a loop.

Reached (ADR 0064, `docs/kernel/m49-design.md`): every program has a
window as large as the RAM in the upper half, the process table is
sized from the RAM, and the run area is gone; code is read-only, the
rest not executable, a stack that overflows or a read from a hole ends
only its program, since page faults and double faults now have stacks
of their own on every core. Services refuse pointers into holes. The
kernel's pages are global and cores reload `cr3` per program. The copy
of request records into kernel memory moved to M51, where threads make
it necessary.

## M50 – Asking for memory, version 0.26.0 (reached)

- `sys_reserve(bytes)` answers at once with a grant or with the free
  amount; what was granted stays granted. `sys_grow`, `sys_shrink` and
  `sys_meminfo` beside it.
- The checker makes a program handle both answers; ignoring a refusal
  does not compile.
- `lib/alloc.tmxl` divides granted memory; `lib/ui` gets the standard
  dialog for too little memory, with the largest users named; a safe
  save writes a new file and swaps it in one step.
- The pressure levels, `EV_MEMORY`, the admin reserve and the learned
  peak in `/etc/memhwm`.

Test: four programs on four cores grow until they are refused while
the shell and SSH answer; after `kill` the numbers return; the viewer
refuses an image that does not fit before loading it; on 2 GB and on
the Lenovo.

Reached (ADR 0065, `docs/kernel/m50-design.md`): `sys_reserve`,
`sys_grow`, `sys_shrink` and `sys_meminfo` work on one heap above a
program's image; a grant is mapped at once, so nothing is charged that
is not there. The answer is a union of `granted` and `refused`, and since
a payload is read only through `match`, the checker already makes a
program handle both; no language feature was needed. Loading a program
keeps the same reserve. `lib/alloc.tmxl`, the dialog `ui_dialog_memory`,
`EV_MEMORY` on every change of level, and a safe save: `fs_replace`, a
TamFS stream through `<file>.saving`, `sys_save`. The viewer asks for a
file's size before it reads it. The file cache is still static, so the
kernel has no cache to shrink at yellow yet.

## M51 – Threads, version 0.27.0 (reached)

- Atomic operations as intrinsics (`atomic.load`, `store`, `swap`,
  `cas`, `add`) on aligned words, checked in the sandbox.
- A `worker` context for thread entries: worker code reaches only
  statics marked `shared`, a shared integer only through `atomic.*`,
  and data `guarded by` a lock only inside that lock; a race on named
  statics is a compile error. Both compilers, the same bytes.
- Services for starting, ending and joining threads and for waiting
  on and waking a word; `lib/thread.tmxl` with a lock, a channel and
  `par_for`.
- A program's threads share its window; each stack has its own guard.

Test: checker cases in both compilers; a program that splits a
computation over all cores with a checked result and the speed-up in
`top`; 64 threads counting under a lock to an exact total; kill of a
program with threads on several cores.

Reached (ADR 0066, `docs/kernel/m51-design.md`): `atomic.load`,
`store`, `swap`, `add` and `cas`, the context `worker`, statics marked
`shared` and `guarded by` a lock, and `locked m do ... end`, the same in
both compilers with the same bytes. A thread is an entry of the process
table in its program's window with a stack slot of its own and a guard
page; the services copy their requests first. `lib/thread.tmxl` has the
lock, a channel and `par_for`. On `tamxos-next` a sum over four cores
takes 240 ms against 670 ms on one, 64 threads count to an exact total,
and `kill` ends a program spinning on every core.

## M52 – A scheduler on every core, version 0.28.0 (reached)

- Each core schedules itself from its own queue and takes work from
  others when idle; the first core no longer scans every core.
- The reserve of the processor as above; slices of 1 ms where the
  kernel shares a core; timers without a fixed tick on program cores.
- Device interrupts go to the kernel's cores; network cards and USB
  wake the kernel through MSI and MSI-X, and receive rings grow to 256
  entries.

Test: one thread against sixteen gets about half; under full load the
SSH echo and a key press stay within 5 ms of their idle times, the
network loses no packets; on one core, four and sixteen, and the
Lenovo.

Reached (ADR 0067, `docs/kernel/m52-design.md`): a run queue per
processor behind a lock of `atomic.cas`; every core takes from its own
queue and from the longest other one when idle, and goes back to the
first core only for services and endings. The share is fair per program
through a virtual time that its threads share, charged in microseconds
from the time stamp counter, with the focused window's program at twice
the weight. The timer steps in 1 ms, the first core's program slices end
after 1 to 2 ms, and from eight cores on it keeps to the kernel; program
cores take a one-shot slice of 4 ms only while another entry waits. The
receive rings hold 256 buffers. On `tamxos-next` a program of one thread
beside one of sixteen gets 49 % of one core and a whole core of four or
sixteen; the TCP echo, key presses and an scp round trip stay within
their idle times under full load. Device interrupts already went to the
first core through MSI and MSI-X; the kernel's longer work still shares
the first core with services until M53.

## M52b – The live stick, version 0.29.0 (reached)

An interim round, worked out with the user: the stick becomes a live
system that leaves nothing behind.

- `tamxlc stick` writes a live stick, `--persistent` one that keeps its
  session; the kind is a tag in the stick's boot area.
- A live session keeps its file system in RAM; only the boot log and
  the undo log of `shrink` reach the stick.
- No stick asks for a password or offers encryption; the console starts
  the session with Enter, and remote access stays closed.
- `stick persist`, `stick user` and `stick live erase` move between the
  kinds.
- An install from a stick asks for the user name, the password, the
  encryption and the remote access, or takes them from `install-user`;
  the installed system's first start sets them up without a dialog.

Reached (ADR 0068, `docs/kernel/m52b-design.md`): `scripts/stick-test.ps1`
boots a live stick without a password, loses a file over a restart,
keeps one after `stick persist` with a login at the console, wipes the
stick after `stick live erase`, and installs onto the NVMe test disk,
which then boots with its own admin testuser.

## M53 – The kernel on all cores

- Kernel parts become domains (`domain fs`, `static x : T in fs`): a
  domain runs on one core at a time and needs no locks inside; the
  checker allows no domain to reach another's statics and refuses a
  cycle in the declared order (`domain net after fs`).
- A service call runs on its caller's core inside the domain it needs;
  cheap services (time, yield, sleep, wait and wake) stay there anyway.
- In this order, a round each: the compiler (M53), the file system with
  the disks (M53b), the network (M53c), the desktop and its input
  (M53d).

Test: the whole suite; sixteen threads working on files at once;
network throughput while a compile runs.

### M53 – Domains and the compiler, version 0.30.0 (reached)

Reached (ADR 0069, `docs/kernel/m53-design.md`): `domain`, `static x : T
in d`, procedures `in d` and `enter d do ... end` in both compilers, with
the reach of `any` procedures worked out like core-safety and the order
of `after` without cycles; programs may use domains through
`lib/thread.tmxl`. The compiler is the domain `compile`, and `build`
runs on a core of its own: the compiler there asks the first core for
its sources and writes its outputs through it in pieces. On
`tamxos-next` the TCP echo answers in 1.9 ms during a build against 2.6
ms idle, a 4 MiB scp round trip takes 23 s during four builds against 18
s idle, and the image built on a core still matches the seed's byte for
byte.

### M53b – The file system with the disks, version 0.31.0 (reached)

- TamFS, its journal and its encryption, the disk drivers and the mounts
  become a domain; the services that work on files run on their
  caller's core inside it, and the compiler reads and writes without
  the first core.

Test: sixteen threads working on files at once; the suite.

Reached (ADR 0070, `docs/kernel/m53b-design.md`): the domains `mem`,
`rand`, `efi`, `usb` and `fs` beside `compile`, with frozen statics –
those nothing changes – read in every context; the log of any core goes
through `klog`. The file services run on the caller's core inside `fs`,
and the first core leaves its programs' file calls to the cores; the
compiler reads and writes through `fs` itself. On `tamxos-next`
sixteen threads write, read back and remove 16 MiB with no wrong byte,
all 8256 of their file calls on the cores, while the TCP echo answers
in 2.2 ms against 2.6 ms idle.

### M53c – The network, version 0.32.0 (reached)

- The network stack, its cards and TLS become a domain driven from any
  core; SSH sessions and the web desktop follow it.

Test: throughput and the echo while every core runs programs.

Reached (ADR 0071, `docs/kernel/m53c-design.md`): the domain `net` holds
the drivers after their PCI part, the stack and TLS; whoever holds it
pumps the card's ring, the timers, the echo and the TLS sessions, the
first core in its main loop and the cores between slices and when a
card's interrupt wakes one. Port 443 is a TLS socket of the domain, and
SSH, the web desktop and the shell reach the network only through its
socket calls. On `tamxos-next`, with `par spin 16` keeping every core
busy, the TCP echo answers in 1.9 ms against 2.2 ms idle and 2 MiB come
back through it at 17 MiB/s against 21 MiB/s idle, where M53b managed
3.0 MiB/s against 8.3 MiB/s; HTTPS pages and an scp round trip keep
their pace.

### M53d – The desktop and its input, version 0.33.0 (reached)

- The desktop, the console and the input become a domain; the first
  core keeps only what has no domain yet.

Test: the desktop's tests while builds and transfers run.

Reached (ADR 0072, `docs/kernel/m53d-design.md`): the domain `desk`
holds the framebuffer, the windows with their terminals, the pointer,
the bar, the console's login and the keymap; shells, process events,
starting programs and the power stay the first core's, which carries
out the domain's queued requests after each round. A program on a core
draws its window there, and the PS/2 handlers wake an idle core that
reads the keyboard and the mouse. On `tamxos-next` `desktop-test` and
`console-test` pass while 20 builds and 17 scp round trips of 4 MiB
run, and `apps-test` while the transfers go on; without the cores
reading the input the main loop waited up to 0.94 s for a key under
this load and a dragged window lost its pointer motion. With M53d the
four rounds of M53 are done.

0.33.1 fixes a PC that does not find the stick it booted from: Intel's
7 to 9 series chipsets have their USB ports handed from EHCI to xHCI
first, a PC without a root disk opens the console's session without a
password instead of asking for one it cannot keep, and the shell's
`bootlog` prints the boot log from memory. 0.33.2 and 0.33.3 bring up
the mini PC's Intel 82579LM: it joins the e1000 table, and the driver
keeps the bits the reset leaves in TCTL, without which a PCH part
fetches nothing to send; `net` shows the card's own counters.

## A boot menu, version 0.34.0 (reached, brought forward)

- The UEFI loader offers the other systems on its ESP and starts them
  itself, for firmware that starts only Windows' entry.

Test: the menu against fake firmware in the seed; under OVMF a key in
the menu starts GRUB; the mini PC next to Windows.

Reached (ADR 0073, `docs/kernel/bootmenu-design.md`): the loader looks
for Windows', Debian's, Ubuntu's and Fedora's loaders on its ESP and,
with one there, shows a menu that starts TamXOs after 3 s or the chosen
loader through `LoadImage` and `StartImage`. The mini PC's firmware
starts only "Windows Boot Manager", and Windows' boot manager starts no
foreign EFI program (`0xc000007b`), so there `bcdedit /set {bootmgr}
path \EFI\TamXOs\TAMXOS.EFI` lets Windows' entry start the menu.

## M54 – Pages on demand, version 0.35.0 (reached)

- A program can wait for a page instead of ending: pages that are
  charged but not yet touched are filled with zeros on first use.
- Services pin the program memory they work on before they touch it
  and release it afterwards.

Test: host tests of the fault path; programs touching memory far
apart; services on pinned ranges while other cores end processes.

Reached (ADR 0074, `docs/kernel/m54-design.md`): `reserve` and `grow`
promise their frames in `pmm` and map nothing; a page fault in the
charged heap comes back with the program's registers, and the kernel
fills the 64 KiB around it with zeroed frames from the promise and runs
the instruction again, on the first core or right on the core that ran
the program. The window tables belong to the new domain `win`, which
builds the windows' PDPTs at boot and walks the tables itself, so any
core may change them. Every range check of a service pins its range:
the pages are filled before the service touches them. A charge of
1 GiB answers in 0 ms; 64 MiB touched page by page take 20 ms on
`tamxos-next`.

## The boot menu's time, version 0.36.0 (reached, brought forward)

- The menu counts down 5 s again; `bootmenu <seconds>` changes it in the
  installed loader without a new install.

Reached (ADR 0075): the loader keeps the seconds after the tag `TXBM`,
`bootmenu` writes them there and into `/etc/bootmenu`, which `install`
puts into every new loader.

## M55 – Swap, version 0.37.0 (reached)

- A swap file of half the RAM, at least 512 MiB, at most 8 GiB and
  never more than a quarter of the free space, set up at boot and
  grown with the RAM at the next boot; none on removable disks, a live
  stick or volumes below 16 GiB.
- Always encrypted with a key drawn at each boot; it is counted in
  what programs may commit.
- The kernel, keys, DMA buffers and pixel buffers on the screen are
  never swapped out; pages leave by a clock over the accessed bits,
  first from the program furthest above its floor.
- When programs wait more than a tenth of their time for pages, new
  requests are refused instead of the machine slowing down; nothing is
  ever killed. `swap` shows and switches it.

Test: programs committing more than the RAM on a small instance; the
stall limit; a reboot leaves nothing readable.

Reached (ADR 0076, `docs/kernel/m55-design.md`): `/var/swap` takes its
blocks through TamFS without data, and its pages go straight to their
sectors below the journal and the volume, sealed with ChaCha20-Poly1305
under a key drawn at each start; the file system refuses to change the
file while swap is on. `pmm` counts the free slots as room for
promises. The main loop keeps the kernel's share of the reserve free in
frames by taking pages of idle programs out, the program furthest above
its floor first, by a clock over the accessed bits of its heap; a
blocking service lets its pin go while it waits, so sleeping programs
count as idle. A swapped page's entry holds its slot, so a touch faults
and the page comes back right where the fault lands, on the first core
or a core, and a range check brings back the pages it pins. A fault
without a frame waits in the new state `page`; above a tenth of the
time in waits swap stalls and charges beyond the RAM are refused. On
`tamxos-next`, whose volume gets no swap by the rule, `swap on 64` gives
10 MiB, and two programs together beyond the RAM sent about 15000 pages
out and back with every page intact; the disk image never held one of
their pages in the plain.

## M56 – Caches and sharing

Split into three rounds, each of the size of M55.

### M56a – Caches from frames, version 0.38.0 (reached)

- The file cache, the screen's shadow copy and the window table are
  sized from the RAM and given back at yellow.

Reached (ADR 0077, `docs/kernel/m56a-design.md`): the file cache keeps
its static base of 256 blocks and grows beyond it from frames, a frame
per block, in powers of two up to a hundredth of the RAM less the
screen's copy; the screen's copy takes frames sized to the screen. Both
go back at yellow and return after 30 s of green, and since their
frames count as free in the levels, neither moves the level itself. The
desktop opens one window slot per 256 MiB, 8 to 32, and a shell window
takes its terminal from frames while it is open. The kernel's statics
shrink by about 12 MiB; `tamxos-next` caches 16 MiB, and growers that
drive it to red leave the static megabyte, with both caches back 30 s
after they are killed.

### M56b – Sharing memory, version 0.39.0 (reached)

- Programs can share memory, read-only or writable; the desktop maps a
  program's pixels instead of copying them, so windows fill any
  screen.

Test: a 4K screen in QEMU with a maximized editor; two programs
exchanging data through shared memory.

Reached (ADR 0078, `docs/kernel/m56b-design.md`): a share is a set of
frames with a count of the windows that map it, mapped in a band of each
window as entries marked shared, which no unmap and no swap frees; the
last unmap does. Its maker maps it writable, other programs of the same
user read-only or, when the maker allows it, writable, and a write to a
read-only share is a page fault. The desktop never copied a program's
pixels; what kept windows small were the static pixels of Files and Edit
and the loaders' limit of 1920 × 1200. Both programs now reserve pixels
for the room the screen gives a window, and the loaders take modes up to
4096 × 2400. On `tamxos-next` the editor maximizes to 1918 × 1050 on a
one-shot 4K start, and two programs exchange a megabyte through a share
while a third, read-only, faults on its write.

### M56c – The admins' share of the disk, version 0.40.0 (reached)

- The admin share of the disk in TamFS and in `tamfs`.

Test: a disk filled by a plain user.

Reached (ADR 0079, `docs/kernel/m56c-design.md`): TamFS keeps 5 % of its
data area, at most 1 GiB, for admins and the system, by a rule rather
than a field, so the disk format stays. The allocator refuses those
blocks to plain users wherever a block is taken, `df` and `disk` name
them, the service `space` answers what the caller may take, and `tamfs`
shows them in `info` and leaves them out of FUSE's available blocks. On
`tamxos-next` a throwaway user's upload stops with 756 blocks left, and
tam still writes into them. With M56c roadmap 4 is complete.

## How the rounds run

As in roadmap 3: one milestone is one round and one pull request, with
the ADR and the design page first, the host tests and the scripts on
`tamxos-next`, the whole suite before the PR, the docs in both
languages, then the merge and the Lenovo. The user's part: try each
round on the Lenovo's own screen, and change the order whenever
another item matters more.

[roadmap5.md](roadmap5.md) continues with foreign drivers in a guest.
