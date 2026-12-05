# M58 – A hypervisor core

ADR 0083 decides the shape; this page holds the details. Version 0.43.0,
the second milestone of roadmap 5: the first guest runs on a core of
`tamxos-next`, where VT-x is nested in KVM.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/guest.tmxl` | the records `VmRegs`, `VmExit` and `Guest`, the table `vm_guests` (4 slots, `in core`), the constants `VM_*` and the output helpers `vm_out_*` |
| `kernel/virt/vmx.tmxl` | VMX on a core: `vmx_ready`, `vmx_prepare`, `vmx_core_on`, `vmx_core_off` (since M85d called through `virt_core_off`), the VMCS (`vmx_write_controls`, `vmx_write_guest`, `vmx_write_host`), `vmx_slice`, `vmx_enter`, and every VMX instruction as an `asm proc … in core` |
| `kernel/virt/ept.tmxl` | the guest's memory: `ept_build`, `ept_free`, `ept_host_frame`, `ept_pointer` |
| `kernel/virt/vmexit.tmxl` | what an exit means: `vmexit_handle`; the first guest `vm_hello_code` |
| `kernel/virt/vm.tmxl` | a guest's life: `vm_start_hello`, `vm_end` |
| `kernel/virt/shellvm.tmxl` | the shell command `vm` |
| `kernel/proc.tmxl` | `Process.guest`, `proc_start_guest`, `proc_mem_of`, `proc_core_may`, `proc_place`, `proc_place_guest`, `proc_after`, `proc_end` |
| `kernel/sched.tmxl` | `sched_pop` leaves guests to the cores |
| `kernel/smp.tmxl` | `core_run_guest` (since M85d `virt_core_run` in `kernel/virt/hyp.tmxl`); `vmx_core_off` in `core_trap` |
| `kernel/pmm.tmxl` | the owner `PMM_OWN_GUEST` |
| `kernel/shell.tmxl` | the help line, the dispatch, `guests:` in `mem` |
| `kernel/virt/tests/ept_test.tmxl`, `vmexit_test.tmxl`, `vmx_test.tmxl` | host tests of the tables, the exits and the arithmetic |
| `kernel/tests/proc_test.tmxl` (`test_guests`), `shell_test.tmxl` | the entry in the scheduler; the command without VT-x |
| `scripts/vm-test.ps1` | the test on `tamxos-next` |

## VMX on a core

`vmx_ready()` is true when `virt.tmxl` (M57) found VMX usable with EPT,
four-level tables, write-back and unrestricted guests. Only cores beyond
the first enter VMX root operation: the first core runs the kernel's
own code, every service and the kernel tests, and nothing there may
depend on what VMX leaves behind.

`vmx_prepare()` runs on the first core before the first guest, once. It
works out `vmx_setup` (a `VmxSetup` `in core`) from the capability MSRs
and takes a VMXON region for every core:

| Field | From |
| --- | --- |
| `revision` | `virt_cpu.revision` (IA32_VMX_BASIC bits 30:0) |
| `pin`, `proc1`, `exit`, `entry` | the wanted bits adjusted by the true MSRs `0x48D` to `0x490` when IA32_VMX_BASIC bit 55 is set, else by `0x481` to `0x484` |
| `proc2` | the wanted secondary bits adjusted by `0x48B`, with VPID when the processor has it |
| `cr0_fixed0`, `cr0_fixed1`, `cr4_fixed0`, `cr4_fixed1` | `0x486` to `0x489` |
| `guest_cr0`, `guest_cr4` | the real-mode guest's control registers from the fixed bits |
| `invept_single`, `invept_all` | `0x48C` bit 20 with bit 25 or 26 |
| `tss_base`, `tss_size` | the TSS table of `tss.tmxl` and `sizeof(Tss)` |
| `efer` | the host's IA32_EFER |
| `gdtr` | the GDT pointer after `tss_init`, last in the record since its 10 bytes leave what follows unaligned |

A control is `vmx_adjust(wanted, msr) = (wanted | msr & 0xFFFFFFFF) &
(msr >> 32)`: the low half's bits are forced on, the high half allows
the rest. A control register is `vmx_fixed(v, fixed0, fixed1) = (v |
fixed0) & fixed1`. The VMXON region of a core is one frame of the owner
`PMM_OWN_KERNEL` with the revision in its first dword, kept in
`vmx_cores[k].region` (64 slots; a core with a higher index never runs a
guest).

`vmx_core_on(c, p)` runs on the core at the start of every slice and
does its work once, again when a reset cleared CR4.VMXE: an unlocked
IA32_FEATURE_CONTROL (`0x3A`) is written with the lock and VMX outside
SMX, one locked without that bit fails; CR0 becomes `(cr0 | fixed0) &
fixed1`, CR4 `(cr4 | fixed0 | VMXE) & fixed1`; `vmxon` takes the region.
Without a TSS per core, without a region or with `vmxon` refused, the
core is marked `failed`, the process's log gets `vm: vmxon failed on
cpuN`, and the slice ends with `PROC_WHY_FAULT`.

`vmx_core_off(c)` runs `vmxoff` on a core that stops after a fault in
its own code (`core_trap`, before `core_halt` (since M85c `arch_core_halt`)), since an INIT cannot
start a core again while it is in VMX operation, and `smp_restart` and
`cores fault <n>` need that.

## The VMCS

A guest's VMCS is one frame of the owner `PMM_OWN_GUEST` with the
revision in its first dword (`vmx_vcpu_make`), freed with the entry
(`vmx_vcpu_free`). `vmx_slice` writes it whole on the guest's first
slice (`g.fresh`): `vmclear`, `vmptrld`, the controls, the guest state;
on every later slice `vmptrld` alone. Then, every slice: INVEPT
(single-context for the guest's EPTP when the processor has it, else
all-context), the host state of this core, and the guest's `rip`, `rsp`
and `rflags` from the `Guest` record.

The controls wanted, and why:

| Control | Wanted | Why |
| --- | --- | --- |
| pin-based (`0x4000`) | bit 0 external-interrupt exiting, bit 3 NMI exiting | the slice's timer and the wake IPI exit the guest |
| primary (`0x4002`) | bit 7 HLT exiting, bit 24 unconditional I/O exiting, bit 31 secondary controls | the guest ends by halting; every port goes through `vmexit_handle`; no MSR bitmap, so every `rdmsr` and `wrmsr` exits |
| secondary (`0x401E`) | bit 1 EPT, bit 7 unrestricted guest, bit 5 VPID when `virt_cpu.vpid` | real mode without paging in the guest; the VPID is the slot plus one |
| exit (`0x400C`) | bit 9 host address-space size, bits 20 and 21 save and load IA32_EFER; not bit 15 | the interrupt that ended the slice is not acknowledged, so it stays pending and reaches `core_trap` after `sti` |
| entry (`0x4012`) | bit 15 load IA32_EFER; not bit 9 | the guest's EFER is 0 and it is not in IA-32e mode |

The other control fields are 0: the exception bitmap, the page-fault
mask and match, the CR3-target count, the MSR lists, the entry
interruption information, the CR0 and CR4 guest/host masks (the read
shadows hold the guest's values); the EPT pointer is `ept_pointer(g.ept)`
and the link pointer all ones.

The host state (`vmx_write_host`), written every slice, since the guest
may have run on another core before: CR0, CR3 and CR4 as the core has
them; CS `0x08`, ES, SS, DS, FS and GS `0x10`, TR `TSS_FIRST + 16 ×
(index + 1)`; FS base 0, GS base the core's mailbox (what `core_self`
reads from IA32_GS_BASE), TR base `tss_base + (index + 1) × tss_size`;
the GDTR base of the setup, the IDTR base `&core_idt[0]`; SYSENTER CS,
ESP and EIP 0; the host EFER. HOST_RSP and HOST_RIP are written by
`vmx_enter` on every entry.

The guest state of the real-mode guest (`vmx_write_guest`): CR0
`((fixed0 & ~(PE | PG)) & fixed1) | ET` (an unrestricted guest may leave
PE and PG clear; NE stays set), CR4 `fixed0 & fixed1` (VMXE), CR3 0; CS
with access rights `0x9B`, ES, SS, DS, FS and GS with `0x93`, all with
selector 0, base 0 and limit `0xFFFF`; LDTR unusable (`0x10000`); TR a
busy 32-bit TSS (`0x8B`) with limit `0xFFFF`; GDTR and IDTR base 0, limit
`0xFFFF`; DR7 `0x400`; IA32_DEBUGCTL, IA32_EFER, the activity state, the
interruptibility state, the pending debug exceptions and the SYSENTER
fields 0. RIP, RSP and RFLAGS come from the record with every slice
(`VM_HELLO_LOAD`, `VM_HELLO_STACK` and 2 at the start).

`vmx_enter(regs, launch)` saves rbx, rbp and r12 to r15, keeps the
pointer to the `VmRegs` on the stack, turns interrupts off, writes
HOST_RSP (`0x6C14`) and HOST_RIP (`0x6C16`, its label `.exit`), loads
the guest's registers from the record (offsets 0 to 112, rdi last) and
runs `vmlaunch` on the first entry of a slice and `vmresume` after an
exit that goes on. A refused entry falls through and answers 1, which
`vmx_slice` logs as `fault: entry refused, error N` with the
VM-instruction error field `0x4400`. At `.exit` the processor arrives
with the guest's registers and interrupts off: they are stored into the
record, interrupts come on again and the answer is 0. Interrupts are off
from `cpu.cli()` in `core_run_guest` before `core_arm` until the entry,
so the slice's timer cannot fire before the guest runs and be lost.

After an exit `vmx_read_exit` reads the reason (`0x4402`), the
qualification (`0x6400`), the instruction length (`0x440C`), the guest
physical address (`0x2400`) and the interruption information (`0x4404`)
into `g.exit`, RIP, RSP and RFLAGS into the record, counts the exit,
and for a CPUID exit runs the processor's own `cpuid` for the guest's
leaf and subleaf into `g.exit.raw`. Then `vmexit_handle` decides, what
the guest printed or its fault line goes from `g.out` into the
process's log, and with `VM_ACT_RUN` the new `rip` and `rflags` are
written back and the loop goes on, unless `Core.stop` or
`kill_pending` is set.

`vmx_slice_end` ends every slice: `vmclear`, so the guest may go to
another core and the first core may free the VMCS; `lgdt` and `lidt`,
since a VM exit leaves both limits at `0xFFFF`; `sti`.

## EPT

`ept_build(bytes, &frames)` maps guest physical `[0, bytes)` (a
multiple of 4 KiB, at most 1 GiB) to fresh frames through four levels,
PML4, PDPT, PD and PT, with 4 KiB pages only; the tables and the pages
are frames of the owner `PMM_OWN_GUEST`, zeroed by the pmm. It answers
the PML4's physical address and the frames taken, or 0 with everything
freed again when a frame runs out. A MiB takes 256 pages and 4 tables,
260 frames; 2 MiB and a page cross into a second page table, 518.

| Entry | Bits |
| --- | --- |
| PML4E, PDPTE, PDE | bits 2:0 read, write, execute (`0x7`); bits 51:12 the next table |
| PTE | `0x77`: read, write, execute, memory type 6 (write-back) in bits 5:3, ignore PAT in bit 6; bits 51:12 the frame |
| EPTP | the PML4 with `0x1E`: memory type 6 in bits 2:0, a walk of four levels in bits 5:3, no accessed and dirty flags |

`ept_free(root)` walks the tables, frees every page and table and
answers how many. `ept_host_frame(root, gpa)` gives the frame that holds
a guest page, 0 when none; the loader of the first guest copies its code
through it. `ept_pointer(root)` is the EPTP for the VMCS.

The owner `guest` (`PMM_OWN_GUEST` 7, `PMM_OWNERS` 8) counts as used
like a program's frames, never as the kernel's or a cache's. The EPT
tables, the pages and the VMCS belong to it, the VMXON regions to the
kernel. `vm_start_hello` first checks `proc_mem_avail(admin)` against
the guest's memory plus 8 pages, like a program's start, so the user's
reserve holds; `ps` shows a guest's memory as its frames times 4 KiB,
`vm` the same in KiB, and `mem` a line `guests: N MiB` while any frames
are held. Nothing swaps them: they lie in no program window, so the
swap's clock never sees them.

## The exits

`vmexit_handle(g)` reads `g.exit`, `g.regs`, `g.rip` and `g.rflags`,
may change the registers and `g.rip`, appends to `g.out`, and answers
one of `VM_ACT_RUN` (enter again), `VM_ACT_SLICE` (the slice ends, the
guest stays ready), `VM_ACT_HALT` (the guest ended) and `VM_ACT_FAULT`
(the guest ended with the message in `g.out`). Bits 15:0 of the reason
are the basic reason, bit 31 a failed entry. Every fault line ends with
a newline.

| Reason | Action | Message or effect |
| --- | --- | --- |
| failed entry (bit 31) | fault | `fault: entry failed, reason N, qualification 0x…` |
| 1 external interrupt | slice | the timer or the wake IPI; the interrupt stays pending |
| 0 exception, an NMI (bits 10:8 of the information 2) | slice | |
| 0 any other exception | fault | `fault: exception N at 0x<rip>` |
| 2 triple fault | fault | `fault: triple fault at 0x<rip>` |
| 10 CPUID | run | the processor's answer, zero-extended; leaf 1 with ECX bit 5 (VMX) clear and bit 31 (hypervisor) set; leaf `0x40000000` answers `0x40000000` and `TamXOs      ` in EBX, ECX, EDX |
| 12 HLT | halt | |
| 30 I/O | run | OUT of a byte to `0x3F8` appends it to `g.out`, OUT elsewhere is dropped; IN from `0x3FD` (the line status) answers `0x60`, IN elsewhere all ones in the size asked (the upper half of RAX cleared for 4 bytes, kept for 1 and 2); a string instruction is `fault: string i/o at 0x<rip>` |
| 31 RDMSR | fault | `fault: rdmsr 0x<ecx> at 0x<rip>` |
| 32 WRMSR | fault | `fault: wrmsr 0x<ecx> at 0x<rip>` |
| 18 VMCALL | fault | `fault: vmcall at 0x<rip>` |
| 28 CR access | fault | `fault: cr access at 0x<rip>` |
| 48 EPT violation | fault | `fault: ept violation at 0x<gpa> (read|write|fetch) rip 0x<rip>` |
| 49 EPT misconfiguration | fault | `fault: ept misconfiguration at 0x<gpa> rip 0x<rip>` |
| anything else | fault | `fault: exit N at 0x<rip>` |

Two more messages come from `vmx.tmxl`: `fault: entry refused, error N`
when `vmlaunch`, `vmresume`, `vmclear` or `vmptrld` is refused, and
`vm: vmxon failed on cpuN`. The slice's timer (vector 32) and the wake
IPI (52) end a guest through the external-interrupt exit; since the exit
controls do not acknowledge the interrupt, it reaches `core_trap` after
`sti`, where it is only acknowledged, since `Core.running` stays false
while a guest runs.

## The scheduler

A guest is a `Process` entry (M34, M51) with `guest` set to its slot in
`vm_guests` plus one, 0 for a program or a thread. `proc_start_guest`
makes it like `proc_start_as` without a compile, a window or a context:
`base`, `cap`, `low`, `high` and `heap` 0, `owner` and `win` `PROC_NONE`,
the name `vm hello`, the state `PROC_READY`; `vm_guests[slot].entry`
names the entry. `proc_mem_of` answers the guest's frames times 4 KiB.

- Never the first core. `sched_pop(k, me, region)` skips every entry with
  `guest != 0` when `me` is 0, whatever queue it looks at, so the first
  core steals programs from a busy core's queue but leaves guests there.
  `proc_core_may` is true for a guest (it has no region), so a core
  takes it. `proc_place` never chooses queue 0 for a guest, and when no
  core is idle and free of a job, `proc_place_guest` picks a core's
  queue: a started core before one that never answered, the fewest
  waiting entries among equals, never a core that stopped, queue 1 when
  every core stopped. `vm_start_hello` refuses without a second core
  (`smp_online() < 2` or `sched_nq < 2`).
- `core_run` hands an entry with `guest != 0` to `core_run_guest`: `base`
  and `cap` 0, `stop` 0, `held` the entry, `running` left false. Each
  round: `kill_pending` ends it as killed; `cpu.cli()`, `core_arm(c)`,
  `vmx_slice(c, g, p)`; the time is charged to `busy_us` and through
  `sched_charge`; a slice that ends preempted without `stop` or
  `kill_pending` pumps the network and the desktop and goes on, or,
  when something waits (`sched_waiting`), pushes the entry back into
  the core's own queue. Any other way back goes through the back queue
  with `back_why` and the answer IPI.
- `proc_after` on the first core: `PROC_WHY_EXIT` ends the entry with
  `PROC_END_EXIT` and code 0; `PROC_WHY_FAULT` ends it with
  `PROC_END_FAULT` without `proc_log_fault`, since the message is in the
  log already; `PROC_WHY_PREEMPTED` makes it ready; a kill is handled by
  `proc_back` as for programs.
- `proc_end` calls `vm_end(slot)` and clears `guest`: the VMCS frame,
  the EPT tables with the pages and the slot go back. `proc_end` runs
  only while the first core holds the entry, and every slice ended with
  `vmclear`, so no core has the VMCS loaded then.
- `kill <id>` (`proc_kill_index`): a queued guest is removed and ended
  at once; one on a core gets `Core.stop` and a wake IPI, which exits
  the guest, and `vmx_slice` or `core_run_guest` answers
  `PROC_WHY_KILLED`. There is no `vm kill` or `vm stop` yet.

## The shell

`vm` prints `vmx: ready` or `vmx: not available` (`vmx_ready`), then one
line per guest in use, `guest <slot> pid <pid> <state> exits <n> <KiB>K`
with the state as `ps` shows it, or `no guests`. `vm hello` starts the
first guest for the shell's user, any user may: `started <pid> vm hello`,
or `vm: no vt-x with ept and unrestricted guests`, `vm: no core for
guests`, `vm: too many guests` (4 slots), `vm: too many processes`, `vm:
not enough memory`. Anything else answers `usage: vm [hello]`. `ps`
shows the entry as `vm hello` with its frames as memory and the core it
ran on, `log <pid>` what it printed and its fault line, `kill <pid>` ends
it; `mem` adds `guests: N MiB` while any frames of guests are held. The
formats are in `kernel/virt/shellvm.tmxl`, the examples in the guide
(`docs/guide/shell.md`).

## The first guest

`vm_hello_code()` in `vmexit.tmxl` is an `asm proc` whose 64-bit prologue
answers the address of its `.start`; from there `bits 16` code runs at
`VM_HELLO_LOAD` (`0x1000`) with CS, DS and SS 0 and SP at
`VM_HELLO_STACK` (`0x7000`) in a guest of `VM_HELLO_MEM` (1 MiB), every
address `LOAD + .label - .start` as the SMP trampoline does. It clears
DS, points SI at its text, loads DX with `0x3F8` and sends `hello from
the guest` and a newline byte by byte with `lodsb` and `out dx, al`,
runs `cpuid` with EAX 1 once, so that the exit is exercised, and halts
(`hlt` in a loop). `vm_start_hello` builds the memory, copies
`VM_HELLO_SIZE` (256) bytes from that address into the frame
`ept_host_frame(g.ept, VM_HELLO_LOAD)`, makes the VMCS and the entry.
The guest takes 23 exits, 21 for the bytes, one for `cpuid` and one for
`hlt`, plus any interrupt, and ends as `done 0` with the line in its
log.

## Guests that exist

Since 1.2.0 (ADR 0114) TamXOs brings only the small Linux guest of
`docker/guest/`; the sets beyond it, such as the graphics card's GPU,
are packages of the repository `tamxos-apps`, built on a PC with
Docker. Their sets are copied to a machine and keep running across
TamXOs versions, so the hypervisor stays compatible with them: the
boot protocol, the devices and the guest's map below 4 GiB, the vsock
and the share. A change that breaks a guest that exists comes as an
issue in `tamxos-apps`, so its sets are built again.

## Tests

- `kernel/virt/tests/ept_test.tmxl`: a pmm over a static arena; a MiB takes
  260 frames of the owner `guest` and none of the kernel's; the entry
  bits at every level; every table and page a frame met once; the host
  frame of the first, the last and unmapped pages at every level; the
  pages zeroed and apart; the EPTP; the free gives everything back;
  2 MiB and a page cross into a second page table (518 frames); no size,
  an odd size and more than a GiB refused; exactly enough frames, one
  short, 8, 2, 1 and none, each leaving nothing taken.
- `kernel/virt/tests/vmexit_test.tmxl`: a `Guest` filled by hand for every
  reason of the table: OUT and IN in every size, string I/O, CPUID leaf 1
  and `0x40000000`, HLT, an external interrupt, an NMI and a #GP, a
  triple fault, EPT violations for a read, a write and a fetch, a
  misconfiguration, a failed entry, `rdmsr`, `wrmsr`, `vmcall`, a CR
  access and an unknown reason, with the action, the registers, `rip`
  and the bytes in `out`; the first guest's opcodes, port, text, `cpuid`
  right before `hlt` and the text's address in its `mov`.
- `kernel/virt/tests/vmx_test.tmxl`: `vmx_adjust` with the wanted controls
  through typical MSRs, `vmx_fixed`, the host's and the guest's CR0 and
  CR4; the only parts of `vmx.tmxl` that run without a VMX instruction.
- `kernel/tests/proc_test.tmxl`, `test_guests` (442 to 447): a guest's
  entry without code, window or context and its memory from the frames;
  placed in the core's queue even while programs run on the first core;
  the first core steals a program but leaves the guest; the core takes
  it; a halt ends it as `done` with the slot free; a fault ends it with
  the message the core logged and no `fault: #` line; a preempted guest
  waits again; one placed while the core is in a job, off or stopped
  still goes to a core's queue; a kill of a queued guest ends it with
  its slot.
- `kernel/tests/shell_test.tmxl`: the help line, and on a host without
  VT-x `vm` answers `vmx: not available` and `no guests`, `vm hello` is
  refused, `vm x` prints the usage.
- `scripts/vm-test.ps1` (`tamxos-next`, nested): `vm` names VT-x ready
  and no guest; `vm hello` twice, each guest `done 0` on a core beyond
  the first within 10 s with `hello from the guest` in its log and no
  fault, `version` answering right after the start; afterwards no guest
  listed, the cores running with their restarts unchanged, no `smp: cpu
  N stopped` line added to the boot log, the free memory back within a
  MiB and no `guests:` line in `mem`.

## Known limits of M58

No MSR bitmap, so every `rdmsr` and `wrmsr` ends the guest; EPT pages
of 4 KiB only and at most 1 GiB per guest; no `vm kill` or `vm stop`
(`kill <id>` works); one virtual CPU per guest; at most 4 guests
(`VM_SLOTS`); guests only on cores beyond the first and never on a
machine with one core; a core that dies inside a guest's exit handling
leaves no fault message in the log (the first core ends the entry as
faulted without a line); the VMCS is written whole on the first slice
and the host state on every slice; an EPT violation ends the guest
instead of emulating a device; no interrupt reaches a guest.

## What M59 needs

The Linux boot protocol (`bzImage` and an initramfs from TamFS,
`boot_params`, a guest in protected and long mode with its own CR0 and
CR4 behind the masks and the IA-32e entry control); more memory per
guest with 2 MiB EPT pages; the MSR bitmap and the MSRs Linux expects;
a 16550 with input and the guest's console in a shell window; a local
APIC per virtual CPU with interrupt injection, an I/O APIC, a timer and
the ACPI tables; EPT violations as the way to emulated devices; `vm
start <name>` and `vm stop`; the guest image from `docker/guest/`.
