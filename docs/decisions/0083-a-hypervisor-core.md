# ADR 0083 – A hypervisor core

Status: accepted (0.43.0)

## Context

ADR 0082 read what the machines offer; nothing ran under it yet. The
Linux guest of M59 and the devices of M62 need a core that enters VMX
root operation, a VMCS with the host's and the guest's state, EPT
tables for the guest's memory and a reading of every exit, in a kernel
whose first core runs the kernel's own code, every service and the
kernel tests, and whose other cores run programs in slices of the
scheduler of M52. The questions were where VMX may run, what a guest is
to the scheduler, where its memory comes from, and how much of it can
be tested without a VMX instruction.

## Decision

- **VMX root operation only on the cores beyond the first.** A core
  enters it (`vmx_core_on`: the feature control, the fixed bits of CR0
  and CR4, `vmxon` with a region of its own) the first time it runs a
  guest, and leaves it (`vmx_core_off`) before it halts after a fault,
  since an INIT cannot start a core in VMX operation again. The first
  core never executes a VMX instruction, so the kernel's code and
  `test` stay outside it: `sched_pop` skips guests for it, `proc_place`
  puts them into a core's queue only, and a guest needs a second core.
- **A guest is a scheduled entry like a thread.** `Process.guest` names
  its slot in `vm_guests` plus one; `proc_start_guest` makes the entry
  without a compile, a window or a context, and `core_run_guest` runs it
  in slices of `vmx_slice` with the timer armed under `cli`, so no slice
  loses its end. `ps`, `log` and `kill` treat it as a program; `kill`
  reaches a running guest through `Core.stop` and the wake IPI, which
  exits the guest.
- **The VMCS is cleared at the end of every slice** (`vmclear`), so a
  guest may move between cores and the first core frees the VMCS when
  the entry ends. The VMCS is written whole on the first slice and the
  host state on every slice, since the guest may have run on another
  core before.
- **The guest's memory comes from frames of the owner `guest`**
  (`PMM_OWN_GUEST`) through four-level EPT tables with 4 KiB pages
  (`ept_build`), checked against what the user may take like a
  program's memory, counted by `ps`, `vm` and `mem`, and never swapped,
  since no program window maps them.
- **Exits are evaluated by a pure module.** `vmexit_handle` reads the
  `Guest` record alone and answers go on, end the slice, halt, or fault
  with the message in the record; host tests cover every reason without
  a VMX instruction, and only `vmx.tmxl` executes one, in `asm proc …
  in core`.
- **The first guest** is 256 bytes of real-mode code in `vmexit.tmxl`:
  it prints `hello from the guest` byte by byte over an emulated 16550
  at `0x3F8` into the entry's log, runs `cpuid` once and halts.
- **No MSR bitmap yet**: every `rdmsr` and `wrmsr` of a guest ends it
  with a fault line, as does every exit M58 does not handle.

## Consequences

- `vm` lists the guests and `vm hello` starts the first one; `ps`,
  `log <id>`, `kill <id>` and `mem` show it. `scripts/vm-test.ps1`
  runs it twice on `tamxos-next`, where VT-x is nested.
- Known limits of M58: no MSR bitmap, 4 KiB EPT pages only, up to
  1 GiB per guest, no `vm kill` or `vm stop` (`kill <id>` works), one
  virtual CPU per guest, at most 4 guests (`VM_SLOTS`), guests only on
  cores beyond the first and never on a machine with one core, a core
  that dies inside a guest's exit handling leaves no fault message in
  the log, and an EPT violation ends the guest instead of emulating a
  device.
- M59 builds on it: the Linux boot protocol with `bzImage` and an
  initramfs from TamFS, a serial port with input, a local APIC per
  virtual CPU, an I/O APIC, a timer and ACPI tables, the MSR bitmap,
  interrupt injection, a guest in protected and long mode, `vm start`
  and `vm stop`.
