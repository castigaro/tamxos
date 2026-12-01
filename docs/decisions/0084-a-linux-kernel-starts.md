# ADR 0084 – A Linux kernel starts

Status: accepted (0.44.0)

## Context

ADR 0083 gave TamXOs a hypervisor core: a guest is a scheduled entry
that a core beyond the first runs in slices under VMX, with EPT tables
over frames of the owner `guest`. Its only guest was 256 bytes of
real-mode code; every `rdmsr`, `wrmsr` and control register access
ended it. M59 is to boot a Linux kernel, Debian's 6.12 first, and M59
is split in two: M59a brings the kernel up to its init without
interrupts, M59b the interrupts, the timer, the serial input and the
console. The questions of M59a were how the kernel gets into the guest,
which control registers and MSRs the guest may own, what it learns of
the processor and its devices, and how both test machines can serve it
when neither virtualizes APIC registers.

## Decision

- **The Linux 32-bit boot protocol, no firmware in the guest.**
  `vm start <name>` reads `/vm/<name>/kernel` (a `bzImage`, protocol
  2.12 or later), the optional `initrd` and `cmdline` from TamFS
  straight into the guest's frames: the protected-mode kernel at
  1 MiB, the initrd at the highest page that fits below the memory and
  the header's limit, the zero page with the setup header, an e820 map
  and the command line pointer at `0x10000`, a flat GDT at `0xF000`.
  The guest starts in protected mode without paging at `0x100000` with
  `rsi` at the zero page, as the protocol asks; the kernel switches to
  long mode itself.
- **An MP table, no ACPI tables yet.** A floating pointer and a
  configuration table at `0xF0000` name one processor, the ISA bus and
  ExtINT and NMI on the local APIC's LINT0 and LINT1. Linux then takes
  its processor list from the table and skips `init_bsp_APIC`, which
  would read the xAPIC page it never mapped. The command line carries
  `noapic`, which keeps Linux off an I/O APIC the hypervisor does not
  emulate; ACPI tables (MADT, FADT) come with M59b or later.
- **The guest owns CR0 and CR4 behind masks of NE and VMXE.** The
  guest/host masks hold only CR0.NE and CR4.VMXE, which VMX operation
  forces; everything else the guest changes without an exit, and the
  read shadows show the guest its own values. A CR exit (`mov` to or
  from a masked register, `clts`, `lmsw`) updates the record, which
  `vmx_slice` writes back before the next entry. The IA-32e mode guest
  entry control follows EFER.LMA as the VMCS holds it before every
  entry, so a guest switches to long mode without the hypervisor
  following each step; this needs IA32_VMX_MISC bit 5 (an exit stores
  LMA into the control), which `vmx_prepare` requires.
- **An MSR bitmap with a pass-through list.** One frame, filled once:
  every access exits except FS_BASE, GS_BASE, KERNEL_GS_BASE, STAR,
  LSTAR, CSTAR, SFMASK and the three SYSENTER MSRs. FS_BASE, GS_BASE
  and SYSENTER are VMCS guest fields that an exit saves; the five
  others `vmx_slice` loads from the record before the first entry of a
  slice and reads back after the last exit, leaving 0 in the host's
  MSRs. Every other MSR goes through `vmmsr.tmxl`: EFER, the APIC
  base, the TSC, the TSC deadline, PAT and the x2APIC registers are
  emulated, a list of platform MSRs reads 0 quietly, and an unknown one
  reads 0, drops a write and is named in the guest's log, up to 16.
- **FPU state per guest, saved per slice.** The guest's FPU, MMX and
  SSE registers live in a state frame of the guest with `fxsave` and
  `fxrstor` around every slice, which both assemblers learn. TamXL
  code never uses floats or SSE, so the host has no state of its own
  to save: the core only needs CR4.OSFXSR and CR0 without EM and TS.
- **CPUID hides what cannot be served.** `vmcpuid.tmxl` passes the
  processor's answer through and takes away what the guest must not
  use: VMX, MONITOR, XSAVE and AVX, PCID, the performance and thermal
  leaves, MTRR and MCA, more than one logical processor. It says
  hypervisor, one core with x2APIC id 0, and synthesizes leaf `0x15`
  (and `0x16`) from the kernel's TSC rate, so Linux takes the TSC
  frequency from CPUID and needs no timer to calibrate it.
- **The local APIC is an x2APIC through MSR exits.** Neither the
  home server nor the Lenovo offers APIC-register virtualization, so an
  xAPIC page would mean decoding the instructions that touch it. The
  guest's APIC base says x2APIC enabled, and its registers are MSRs
  `0x800` to `0x8FF` that exit like any other MSR; in M59a a register
  file without effect, in M59b the timer and the interrupts.
- **Devices on ports only.** `vmdev.tmxl` answers every I/O exit: a
  16550A at `0x3F8` that passes Linux's 8250 probe, the 8254 with the
  speaker gate counting from the TSC, the masks of both 8259s, the
  CMOS status registers, A20 at `0x92`, all ones for every other port.
  No device sits behind an EPT violation yet.
- **The console is a ring per guest.** What the guest sends through
  the 16550 lands in a 64 KiB ring in its `Guest` record, which `vm
  output <id>` shows, also after the guest ended until its slot is used
  again; the process log keeps the hypervisor's own lines.

## Consequences

- `vm start linux` on `tamxos-next` boots Debian's kernel 6.12 with a
  busybox initramfs: the kernel decompresses, enters long mode, finds
  the MP table, switches to x2APIC and reads the TSC rate from CPUID,
  enables its serial console and reaches `Run /init as init process`
  after less than 1.5 s of guest time. Then it ends as `done 0`, since no
  interrupt reaches it and its idle `hlt` still ends a guest as in M58;
  output of user space stalls after the 16550's FIFO for the same
  reason. `vm stop <id>` ends a guest; `vm hello` works as before.
  `scripts/vm-linux-test.ps1` checks it on `tamxos-next`, the guest
  image comes from `docker/guest/`.
- Known limits of M59a: no interrupt into the guest, `hlt` ends it, no
  I/O APIC and no ACPI tables, unknown MSRs read 0, the load runs on
  the first core and holds the shell while it copies, EPT pages of
  4 KiB up to 1 GiB, no `vm console`.
- M59b adds interrupt injection, the APIC timer and the 8259s with
  LINT0, `hlt` as a wait for the next interrupt, the serial input and
  `vm console`, ACPI tables, and the guest up to a shell prompt.
- A kernel of this round needs a bootstrap that knows `fxsave` and
  `fxrstor`: deploy with `-Bootstrap` until a new `bootstrap-` release
  exists.
