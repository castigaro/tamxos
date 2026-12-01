# ADR 0070 – The file system with the disks as a domain

Status: accepted (M53b)

## Context

M53 made the compiler a domain and let `build` run on a core of its
own, but the compiler still asked the first core for every source and
wrote every output through it. The services that work on files went
back to the first core, too. TamFS, its journal, the encryption, the
disk drivers and the mounts reached the first core's statics freely:
1096 statics and the drivers' hooks, the log through `serial_*`, the
frame allocator, the random pool, the firmware's variables and the USB
sticks behind xHCI. The roadmap asks for the file system with the
disks as a domain, for the file services on their caller's core
inside it, and for a compiler that reads and writes without the first
core.

## Decision

- **Six domains in one order** in `kernel/domain.tmxl`: `mem` (the
  frame allocator), `rand` (the random pool), `efi` (the runtime
  services), `usb after mem`, `fs after mem, rand, usb, efi` and
  `compile after fs, mem`. A leaf domain is entered by a thin public
  procedure around an `_in` one (`pmm_alloc_as` enters `mem` around
  `pmm_alloc_as_in`), so callers anywhere keep their names.
- **`fs` holds everything that touches a disk**: `blk`, `blkdev`, the
  drivers (AHCI, NVMe, virtio-blk, USB storage), GPT and MBR, TamFS
  with its journal and the encryption, `vfs`, the mounts and every
  file system behind them, the shrink and its log, the live stick, the
  setup block, `users` (whose credentials the file system checks) and
  `parts`, `install` and `setup`.
- **Frozen statics.** A plain static of an integer, `bool` or `str`
  type, or an array of them, that nothing assigns, whose address is
  taken nowhere but through a string's `.bytes`, and that no `asm`
  names, is read in every context. Tables, names and constants filled
  at their declaration thus serve every domain without copies. This is
  the round's novelty in the checker (both compilers); the code
  generator meets nothing new.
- **The log** goes through `kernel/klog.tmxl`, a ring under a lock that
  any core fills and the first core prints between its own lines and
  in its main loop. Code in a domain logs with `klog_*`, never
  `serial_*`.
- **The first core keeps PCI.** The drivers' `init` reads and maps the
  device on the first core and enters `fs` (or `usb`) for the rest.
  The few hooks a domain calls into the first core's code – the
  mapping of a BAR, MSI and the halt line – are installed in `kmain`
  with `trust`, since they run before any core starts or only touch
  page tables under their own lock.
- **USB storage changes hands.** `usb` notes a mass-storage interface
  as waiting (`UsbStorage`), `fs` takes it from `blkdev_add_plugged`
  (`usb_storage_take`, `msc_poll`) and reaches the bulk endpoints
  through `msc_usb_*`, which enter `usb`; a pulled stick reaches `fs`
  through a FIFO of gone devices.
- **The shell enters `fs` per command.** Commands on files, disks and
  users run in `shell_execute_fs` inside one `enter fs` with the
  session's credentials (`users_enter`, `mnt_allowed`); the output
  stays in the `Shell` record until `shell_flush` outside the domain.
  scp and SFTP queue their answers the same way; files under `/etc`
  that code outside the domain needs go through `kernel/etc.tmxl`.
- **The file services run on the caller's core.** On a core the gate
  hands a file service to `proc_core_service`, which runs it inside
  `enter fs` and lets the slice go on. On the first core such a call
  is not run there while a core takes programs: `proc_away_now` saves
  the process as waiting at the call gate (`PROC_WHY_AWAY`,
  `Process.away`), and `proc_place` queues it on a core, whose gate
  makes the call again. Every other service still runs on the first
  core.
- **The first core goes first.** While it waits for a domain,
  `domain_enter` on the cores holds back from that domain, so a stream
  of services on the cores never shuts the main loop out.
- **The compiler reads and writes through `fs` itself.** The hooks
  `compile_reader`, `compile_embedder` and `compile_writer` of the
  domain `compile` enter `fs` with the user's rights that
  `compile_setup` copied in; an output goes in pieces of 64 KiB. The
  first calls of M53 are gone.

## Consequences

- The checker now covers the file system: no code outside `fs` reaches
  a disk's statics by name, and no code in `fs` reaches the first
  core's. The hooks installed with `trust` in `kmain` are the places
  where that rests on a promise instead of a proof.
- Sixteen threads of one program write, read back and remove files at
  once on the cores while the echo answers as fast as idle; every one
  of their file calls ran on a core.
- `fs` is one lock: file services of all cores take turns, about 7 ms
  each on the polled disk of `tamxos-next`, and the first core waits for
  the call in progress whenever it enters `fs` itself. A 4 MiB scp
  round trip during four builds takes 30 s against 18 s idle, more than
  under M53, since each build now holds `fs` while it reads and writes.
  Finer domains inside `fs` are left for later.
- A service still works on program memory that may not be mapped yet
  only because programs map everything at once; pinning pages for a
  service on another core comes with M54.
- A bootstrap from before M53b does not know frozen statics and cannot
  build the kernel; deploy with `-Bootstrap` or after a new
  `bootstrap-` release.
