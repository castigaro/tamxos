# M59a – A Linux kernel starts

ADR 0084 decides the shape; this page holds the details. Version 0.44.0,
the first half of M59 in roadmap 5: Debian's kernel 6.12 boots in a
guest on `tamxos-next` up to `Run /init as init process`. M58
(`docs/kernel/m58-design.md`) describes the hypervisor core this
builds on.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/guest.tmxl` | the records `VmBoot`, `VmMsrs`, `VmApic`, `VmSerial`, `VmDev` and the new fields of `Guest`, the console ring (`vm_con_put`, `vm_con_at`, `VM_CON_CAP`), the exit reasons `VM_EXIT_*`, `VM_KIND_*`, `VM_MODE_*` |
| `kernel/virt/vmx.tmxl` | IA32_VMX_MISC bit 5, the MSR bitmap (`vmx_msr_bitmap_*`), the protected-mode guest (`vmx_prot_cr0`, `vmx_prot_cr4`, `vmx_write_guest(g)`), the CR masks, `vmx_sync`, `vmx_guest_load`, `vmx_guest_save`, `vmx_fxsave`, `vmx_fxrstor` |
| `kernel/virt/vmexit.tmxl` | RDMSR, WRMSR, CR, WBINVD and INVD exits, `vmexit_cr`, the ports through `vmdev.tmxl` |
| `kernel/virt/vmcpuid.tmxl` | `vmcpuid_answer`: what the guest sees of CPUID |
| `kernel/virt/vmmsr.tmxl` | `vmmsr_read`, `vmmsr_write`: the emulated MSRs and the x2APIC register file |
| `kernel/virt/vmdev.tmxl` | `vmdev_in`, `vmdev_out`: the port map, the 8254, the 8259 masks, CMOS |
| `kernel/virt/vmserial.tmxl` | the 16550A: `vmserial_init`, `vmserial_in`, `vmserial_out`, `vmserial_push` |
| `kernel/virt/vmboot.tmxl` | the Linux boot protocol: `vmboot_parse`, `vmboot_layout`, `vmboot_zero_page`, `vmboot_e820`, `vmboot_gdt`, `vmboot_mptable`, `vmboot_load`, `vmboot_mp` |
| `kernel/virt/vm.tmxl` | `vm_start_linux`, `vm_slot_of`, the pids and users of the last guest per slot |
| `kernel/virt/shellvm.tmxl` | `vm start`, `vm stop`, `vm output`, the kind and the console in the list |
| `kernel/proc.tmxl` | `proc_start_guest` takes the name as bytes |
| `seed/src/x86/`, `kernel/tamxl/x86.tmxl` | `fxsave [reg]` and `fxrstor [reg]` in both assemblers |
| `kernel/virt/tests/vmboot_test.tmxl`, `vmcpuid_test.tmxl`, `vmmsr_test.tmxl`, `vmdev_test.tmxl`, `vmserial_test.tmxl` | host tests of the new modules |
| `kernel/virt/tests/vmx_test.tmxl`, `vmexit_test.tmxl`, `shell_test.tmxl`, `x86_test.tmxl` | the additions to the existing tests |
| `docker/guest/` | the helper that makes the guest image |
| `scripts/vm-linux-test.ps1` | the test on `tamxos-next` |

## The guest record

`Guest` keeps every field of M58 and gains:

| Field | Meaning |
| --- | --- |
| `kind` | `VM_KIND_HELLO` (0) or `VM_KIND_LINUX` (1) |
| `boot` (`VmBoot`) | how the guest starts: `mode` (`VM_MODE_REAL` or `VM_MODE_PROT`), `rip`, `rsp`, and for protected mode `gdt_base`, `gdt_limit` and the selectors `cs` and `ds`; filled by the loader before `vmx_vcpu_make` |
| `cr0`, `cr4` | the control registers as the VMCS guest fields hold them, fixed bits applied |
| `cr0_shadow`, `cr4_shadow` | what the guest reads, the read shadows |
| `efer` | the guest's IA32_EFER as the VMCS holds it |
| `cr_dirty`, `efer_dirty` | set by the exit handling, cleared by `vmx_sync` once it wrote the fields |
| `state` | the physical address of the guest's state frame (owner `guest`): the 512-byte `fxsave` area at offset 0 |
| `msrs` (`VmMsrs`) | KERNEL_GS_BASE, STAR, LSTAR, CSTAR, SFMASK, the emulated MSRs (APIC base, TSC deadline, PAT, MISC_ENABLE, DEBUGCTL), the count of unknown accesses, whether the reset values are set, the processor's highest basic CPUID leaf |
| `apic` (`VmApic`) | the x2APIC register file: id, version, TPR, SPIV, ESR, ICR, the six LVT entries, the timer's initial count and divider, LDR, DFR |
| `serial` (`VmSerial`) | the 16550: IER, LCR, MCR, FCR, SCR, the divisor, a receive FIFO of 256 bytes |
| `dev` (`VmDev`) | the CMOS index, both 8259 masks, port `0x61` with its refresh toggle, the three 8254 channels |
| `tsc_hz` | the TSC rate the guest is told, `timer_tsc_ms × 1000` |
| `con`, `con_head`, `con_len`, `con_total` | the console ring of 64 KiB (`VM_CON_CAP`), the oldest byte dropped first, and every byte ever sent |

`vm_reset(k)` zeroes the record, so every field starts at 0;
`vmmsr_reset` sets the reset values of the MSRs and the APIC on the
first MSR access. Only the owner of a record changes it, and new fields
of the guest's records are appended at the end.

## The boot protocol

`vmboot_load(g, name, n)` runs in the domain `fs` with the shell's user
(`users_enter`), reads the files of `/vm/<name>/` (a name of 1 to 32
letters, digits, dots, dashes and underscores) and writes them page by
page into the guest's frames through `ept_host_frame`:

1. The first 4096 bytes of `kernel` go into a buffer; `vmboot_parse`
   wants the boot flag `0xAA55` at `0x1FE`, `HdrS` at `0x202`, a
   protocol of at least 2.12 (`0x020C`) at `0x206`, a header that ends
   (`0x202` + the byte at `0x201`) within what was read and past
   `0x268`, and a protected-mode kernel after the setup sectors
   (`setup_sects` at `0x1F1`, 0 meaning 4; the kernel starts at
   `(setup_sects + 1) × 512`). Anything else is `vm: not a linux
   kernel`.
2. `vmboot_layout` places the kernel at `0x100000` and an initrd at the
   highest page below `min(memory, initrd_addr_max + 1)` that leaves it
   whole above both the kernel and `pref_address + init_size`, the
   area the kernel unpacks into; a kernel, an unpack area or an initrd
   that does not fit is `vm: kernel too big for <MiB> MiB`.
3. The initrd, then the kernel are copied; the zero page, the GDT and
   the command line are written; `vmboot_mp` writes the MP table.

The guest's low memory:

| Guest physical | What |
| --- | --- |
| `0xF000` | the GDT: two null entries, flat code `0x00CF9A000000FFFF` at `0x10`, flat data `0x00CF92000000FFFF` at `0x18`, limit `0x1F` |
| `0x10000` | the zero page (`boot_params`, 4 KiB) |
| `0x20000` | the command line, NUL-terminated, at most `cmdline_size` and 4095 bytes |
| `0x9F000` | the stack top at the start |
| `0xF0000` | the MP table (104 bytes) |
| `0x100000` | the protected-mode kernel |
| top of memory | the initrd, page-aligned |

The zero page starts cleared; the file's setup header is copied to the
same offsets (`0x1F1` to the header's end), then the loader sets:

| Offset | Field | Value |
| --- | --- | --- |
| `0x1E8` | `e820_entries` | 4 |
| `0x1FA` | `vid_mode` | `0xFFFF` |
| `0x210` | `type_of_loader` | `0xFF` |
| `0x211` | `loadflags` | the file's with `CAN_USE_HEAP` (`0x80`) set and `QUIET` (`0x20`) clear |
| `0x218`, `0x21C` | `ramdisk_image`, `ramdisk_size` | the initrd's place and size, 0 without one |
| `0x224` | `heap_end_ptr` | `0xFE00` |
| `0x228` | `cmd_line_ptr` | `0x20000` |
| `0x2D0` | `e820_table` | `[0, 0x9FC00)` RAM, `[0x9FC00, 0xA0000)` reserved, `[0xF0000, 0x100000)` reserved, `[0x100000, memory)` RAM; 20 bytes each (address, size, type) |

`screen_info` stays zero. The command line from `cmdline` has line
ends and tabs turned into spaces, ends at a NUL and loses trailing
spaces; without the file, or with an empty one, it is `console=ttyS0,115200
earlyprintk=serial,ttyS0,115200 noapic`. `vmboot_guest` then sets
`g.boot`: protected mode, `rip` `0x100000`, `rsp` `0x9F000`, the GDT
at `0xF000` with limit `0x1F`, CS `0x10`, the data segments `0x18`, and
`rsi` `0x10000` with every other register 0.

## The MP table

`vmboot_mptable` writes the Intel MultiProcessor Specification 1.4
structures at `0xF0000`; the CPU signature and feature flags are the
processor's CPUID leaf 1 eax and edx with what `vmcpuid.tmxl` hides
taken away.

| Bytes | What |
| --- | --- |
| 0–15 | the floating pointer: `_MP_`, the configuration table at `0xF0010`, length 1, revision 4, checksum at byte 10, no default configuration |
| 16–59 | the header: `PCMP`, base table length 88, revision 4, checksum at byte 7, OEM `TamXOs  `, product `guest       `, 4 entries, local APIC at `0xFEE00000` |
| 60–79 | processor: APIC id 0, version `0x14`, enabled and bootstrap (flags 3), signature, features |
| 80–87 | bus 0, `ISA   ` |
| 88–95 | local interrupt: ExtINT (3) from bus 0 IRQ 0 to all APICs (`0xFF`), LINT0 |
| 96–103 | local interrupt: NMI (1) to all APICs, LINT1 |

With the table Linux knows its one processor and the local APIC
without ACPI, and skips `init_bsp_APIC`, which would otherwise read the
xAPIC page at `0xFEE00000` that Linux never mapped in x2APIC mode.

## Control registers and long mode

A guest in protected mode starts with CR0 `((fixed0 & ~PG) & fixed1) |
PE | ET` (NE comes from fixed0) and the shadow `PE | ET`, CR4 `fixed0 &
fixed1` (VMXE) and the shadow 0, EFER 0; CS with the selector of
`g.boot.cs`, base 0, limit `0xFFFFFFFF` and access rights `0xC09B`, the
data segments with `g.boot.ds` and `0xC093`, the GDTR from `g.boot`,
the IDTR base 0 and limit `0xFFFF`. The real-mode hello guest is as in
M58.

The CR0 guest/host mask is NE (`0x20`), the CR4 mask VMXE (`0x2000`),
for both modes: the guest changes every other bit without an exit, and
`vmx_read_exit` reads CR0, CR4 and EFER back after each exit. A CR exit
goes to `vmexit_cr`: the qualification's bits 3:0 name the register,
5:4 the access, 11:8 the general register, 31:16 the LMSW source.

| Access | Effect |
| --- | --- |
| `mov` to CR0 | the shadow takes the value, the VMCS field `(v \| fixed0 & ~(PE \| PG)) & fixed1`; with EFER.LME set, LMA follows PG |
| `mov` to CR4 | the shadow takes the value, the field `(v \| fixed0) & fixed1` |
| `mov` from CR0 or CR4 | the shadow into the register |
| `clts` | TS cleared in both |
| `lmsw` | the low four bits of the source into both, PE never cleared |
| CR3, CR8 | `fault: cr3 access`, `fault: cr8 access` (CR8 loads and stores exit since M59a) |

Before every entry `vmx_sync` writes CR0, CR4 and their shadows when
`cr_dirty` is set and EFER when `efer_dirty` is set, then sets the
IA-32e mode guest entry control (bit 9) from EFER.LMA (bit 10) as the
VMCS holds it. `vmx_prepare` refuses a processor whose IA32_VMX_MISC
(`0x485`) lacks bit 5, with which an exit stores LMA into the control.

## The controls

M59a adds to the controls of M58:

| Control | Added | Why |
| --- | --- | --- |
| primary (`0x4002`) | bit 19 CR8-load and bit 20 CR8-store exiting, bit 28 MSR bitmaps | no TPR through CR8 yet; the bitmap decides which MSR exits |
| secondary (`0x401E`) | bit 6 WBINVD exiting | the guest's cache flushes go on without touching the host's caches |
| entry (`0x4012`) | bit 9 from EFER.LMA before every entry | long mode |

The MSR bitmap (`0x2004`) is one frame of the owner `kernel`, filled
once in `vmx_prepare`: bytes 0–1023 the read bits of MSRs `0` to
`0x1FFF`, 1024–2047 those of `0xC0000000` to `0xC0001FFF`, 2048–4095
the write bits in the same order; a set bit exits. All bits are set,
then cleared in both directions for:

| MSR | Name | Switched by |
| --- | --- | --- |
| `0xC0000100`, `0xC0000101` | FS_BASE, GS_BASE | the VMCS guest fields |
| `0x174`, `0x175`, `0x176` | SYSENTER CS, ESP, EIP | the VMCS guest fields |
| `0xC0000102` | KERNEL_GS_BASE | `vmx_guest_load` and `vmx_guest_save` |
| `0xC0000081` to `0xC0000084` | STAR, LSTAR, CSTAR, SFMASK | `vmx_guest_load` and `vmx_guest_save` |

## FPU state

`vmx_vcpu_make` takes the state frame with a fresh `fxsave` image (FCW
`0x37F` at offset 0, MXCSR `0x1F80` at offset 24, the rest 0);
`vmx_vcpu_free` gives it back. `vmx_guest_load` runs `fxrstor` from it
and loads the five MSRs before the first entry of a slice;
`vmx_guest_save` runs `fxsave` into it, reads the five MSRs back and
writes 0 into them after the last exit, also on a refused entry.
`vmx_core_on` sets CR4.OSFXSR and clears CR0.EM and TS on the core, so
`fxsave` covers the XMM registers. The kernel's own code uses no floating
point, and since M80 a program's state is saved in its FXSAVE area when it
leaves the core (ADR 0111), so the host's state needs no saving here.

## CPUID

`vmcpuid_answer(g)` takes the processor's answer from `g.exit.raw` and
the leaf and subleaf from rax and rcx, and writes the guest's, each
zero-extended:

| Leaf | Guest sees |
| --- | --- |
| 0 | eax `0x16`, the vendor; the processor's highest leaf is noted in `msrs.cpuid_max` |
| 1 | ebx: APIC id 0, one logical processor, bits 15:0 kept; ecx without MONITOR, VMX, SMX, EST, TM2, FMA, xTPR, PDCM, PCID, DCA, XSAVE, OSXSAVE, AVX, F16C, with x2APIC, TSC deadline and RDRAND kept and bit 31 (hypervisor) set; edx without MCE, MTRR, MCA, DS, ACPI, HTT, TM, PBE |
| 4 | the core and thread counts (eax bits 31:14) cleared |
| 6, `0xA`, `0xD`, `0x14` | zero |
| 7 | subleaf 0: ebx only FSGSBASE, BMI1, SMEP, BMI2, ERMS, RDSEED, ADX, SMAP, CLFLUSHOPT; the rest and other subleaves zero |
| `0xB` | subleaf 0: `1, 1, 0x100, 0`; subleaf 1: `1, 1, 0x201, 0`; higher: `0, 0, subleaf, 0` (one thread on one core, x2APIC id 0) |
| `0x15` | `1, 1, tsc_hz, 0`: the crystal is the TSC itself |
| `0x16` | `tsc_hz / 1000000` in eax, ebx and ecx |
| above the processor's highest leaf up to `0x16`, and above `0x16` | zero |
| `0x40000000` | `0x40000000` and `TamXOs      ` in ebx, ecx, edx |
| `0x40000001` to `0x400000FF` | zero |
| `0x80000001` | ecx only LAHF, LZCNT, PREFETCHW; edx only SYSCALL, NX, 1 GiB pages, LM (no RDTSCP) |
| `0x80000007` | edx `0x100` (invariant TSC) |
| `0x80000008` | eax kept (the address sizes), the rest zero |
| anything else | the processor's answer |

With leaf `0x15` Linux prints `tsc: Detected 3210.000 MHz processor` on
`tamxos-next` without a calibration.

## MSRs

`vmexit_handle` passes RDMSR (ecx, the answer into edx:eax with both
upper halves cleared) and WRMSR (edx:eax) to `vmmsr.tmxl`; both go on
after the instruction.

| MSR | Read | Write |
| --- | --- | --- |
| `0xC0000080` EFER | `g.efer` | SCE, LME and NXE kept; LMA when LME is set and CR0.PG is on (or LMA was set); `efer_dirty` |
| `0x1B` APIC base | `0xFEE00100` (BSP) with the x2APIC (bit 10) and enable (bit 11) bits, both on at reset | bits 10 and 11 stored |
| `0x10` TSC | the processor's TSC | ignored |
| `0x6E0` TSC deadline, `0x277` PAT (reset `0x0007040600070406`), `0x1D9` DEBUGCTL | stored | stored |
| `0x1A0` MISC_ENABLE | 1 (fast strings) | ignored |
| `0x3A` FEATURE_CONTROL | 1 (locked, no VMX) | ignored |
| `0xCE`, `0x8B`, `0x17`, `0x34`, `0xE2`, `0x1A2`, `0x1AD`, `0x198`, `0x199`, `0x19A`, `0x1FC`, `0x606`, `0x64E`, `0x64F`, `0x1B0` | 0 | ignored |
| `0x800` to `0x8FF` | the x2APIC registers below | |
| any other | 0, counted, the first 16 named in the log | ignored, counted, named |

The x2APIC registers (MSR `0x800` + the xAPIC offset / 16) go through
MSR exits, since neither `tamxos-next` nor the Lenovo has
APIC-register virtualization:

| MSR | Register | Behaviour |
| --- | --- | --- |
| `0x802` | ID | 0 |
| `0x803` | version | `0x1050014`: version `0x14`, highest LVT 5 |
| `0x808`, `0x80A` | TPR, PPR | PPR reads TPR |
| `0x80B` | EOI | write ignored |
| `0x80D` | LDR | cluster 0, bit 0 |
| `0x80F` | SPIV | `0xFF` at reset |
| `0x810` to `0x827` | ISR, TMR, IRR | 0 |
| `0x828` | ESR | a write clears it |
| `0x830` | ICR | stored, 64-bit |
| `0x832` to `0x837` | LVT timer, thermal, PMC, LINT0, LINT1, error | stored, masked at reset |
| `0x838`, `0x839` | timer initial and current count | stored; the current count reads 0 |
| `0x83E` | divide configuration | stored |
| `0x83F` | self-IPI | ignored |

On `tamxos-next` Linux 6.12 touches three unknown MSRs, `0x140`,
`0x179` and `0xC0011029`; `log <pid>` names them as `vm: unknown msr
0x140 read` and the like.

## The ports

Every I/O exit goes through `vmdev_in(g, port, size)` and
`vmdev_out(g, port, size, value)`; every device is a byte wide, so a
wider access reads all ones and writes nothing.

| Port | Device |
| --- | --- |
| `0x3F8`–`0x3FF` | the 16550A (below) |
| `0x20`, `0xA0` | 8259 commands: read 0, writes ignored |
| `0x21`, `0xA1` | 8259 masks: stored and read back |
| `0x40`–`0x43` | the 8254: three channels counting at 1193182 Hz from the TSC and `tsc_hz`, modes 0 to 5, latch and read-back commands, low, high or both bytes |
| `0x61` | channel 2's gate and the speaker bit as written, bit 4 toggling on every read, bit 5 channel 2's output |
| `0x70`, `0x71` | the CMOS index; status A reads `0x26`, B `0x02`, D `0x80`, everything else 0 |
| `0x80` | reads 0, writes ignored |
| `0x92` | reads `0x02` (A20 on) |
| `0x60`, `0x64`, `0xCF8`, `0xCFC`–`0xCFF`, `0x3B0`–`0x3DF`, any other | all ones, writes ignored |

The 16550A answers the probe of Linux's 8250 driver (`autoconfig`): IER
keeps its low four bits; FCR bit 0 turns the FIFO on, so IIR reads
`0xC1` (a 16550A, no interrupt) instead of `0x01`, and bit 5 stays
clear (no 16750); in loopback (MCR bit 4) MSR mirrors DTR, RTS, OUT1 and
OUT2 as DSR, CTS, RI and DCD and a transmitted byte comes back through
the FIFO, otherwise MSR reads `0xB0` (CTS, DSR, DCD); the scratch
register keeps what was written; the divisor sits behind LCR bit 7. LSR
reads `0x60` (both transmitter bits empty) with bit 0 while the receive
FIFO holds a byte; IIR names received data (`0x04`) before an empty
transmitter (`0x02`) when IER enables them. A transmitted byte goes to
the console ring, and for the hello guest also to its log as in M58.

## A guest's life

`vm_start_linux(name, n, mib, uid, admin, out)` checks VT-x, a second
core and `vmx_prepare`, takes a slot, checks `proc_mem_avail(admin)`
against the memory plus its EPT tables and 8 pages (`vm_linux_extra`),
builds the memory, loads the files with the user's rights, writes the
MP table, sets `kind` and `tsc_hz`, resets the serial port, makes the
VMCS and the state frame and starts the entry named `vm <name>`. It
runs on the first core, so the shell that started it waits while the
files are copied. `vm_pids` and `vm_uids` keep the pid and user of the
last guest of each slot, so its console stays readable after it ended
until the slot is used again.

## The shell

`vm` prints `vmx: ready` or `vmx: not available` and one line per guest
in use, `guest <slot> pid <pid> <state> <kind> exits <n> <KiB>K con
<bytes>` with the kind `hello` or `linux` and every byte the console
received, or `no guests`.

| Command | Answer |
| --- | --- |
| `vm hello` | as in M58 |
| `vm start <name> [<MiB>]` | `started <pid> vm <name>`; 256 MiB by default, 64 to 1024 |
| `vm stop <id>` | `stopped <id>`; ends the guest as `kill` does, for its user or an admin |
| `vm output <id> [<bytes>]` | the last bytes of the console (4096 by default, at most 65536) as the guest wrote them |

Errors: those of `vm hello` (`vm: no vt-x with ept and unrestricted
guests`, `vm: no core for guests`, `vm: too many guests`, `vm: too many
processes`, `vm: not enough memory`), and `vm: no kernel at
/vm/<name>/kernel`, `vm: not a linux kernel`, `vm: kernel too big for
<MiB> MiB`, `vm: no such guest` (no guest with that id, or it ended
before `vm stop`), `vm: permission denied`; anything else is
`usage: vm [hello | start <name> [<MiB>] | stop <id> | output <id>
[<bytes>] | send <id> [<text>] | console <id>]`.

## The guest image

`docker/guest/Dockerfile` is a Debian trixie slim image with
`linux-image-amd64`, `busybox-static`, `cpio` and `gzip`;
`/make-guest.sh [<dir>]` writes into `/out` by default:

- `kernel`: the `vmlinuz` of the installed kernel (Debian's 6.12, a
  `bzImage` of 12 MiB, protocol 2.15, relocatable);
- `initrd`: a gzip cpio of about 1 MiB with `/bin/busybox` and links
  for `sh`, `mount`, `setsid`, `cttyhack`, `ls`, `cat` and a few more,
  and `/init`, which mounts `proc`, `sysfs` and `devtmpfs`, prints
  `TamXOs guest ready` and runs `setsid cttyhack sh`;
- `cmdline`: `console=ttyS0,115200 earlyprintk=serial,ttyS0,115200
  rdinit=/init nokaslr noapic panic=-1`.

`scripts/vm-linux-test.ps1` builds the helper on the home server, runs
it into `/tmp/tamxos-guest` and copies the three files through the
developer machine into `/vm/linux/` with `scp -O`.

A bootstrap from before M59a does not know `fxsave` and cannot build
this kernel: deploy with `-Bootstrap` until a newer `bootstrap-` release
exists.

## Tests

- `kernel/virt/tests/vmboot_test.tmxl`: a protocol 2.15 header built by
  hand; the refusals (no signature, no boot flag, an old protocol, a
  short header, nothing after the setup); the kernel at 1 MiB and the
  initrd at the top, capped by the header, fitting exactly or a page
  short; the zero page, the memory map, the GDT, the command line, how
  the guest starts, guest names and paths; the MP table byte for byte
  with both checksums.
- `kernel/virt/tests/vmcpuid_test.tmxl`: every leaf rule against answers
  like the Lenovo's (highest leaf `0x16`) and like `tamxos-next`'s
  (highest leaf `0xD`).
- `kernel/virt/tests/vmmsr_test.tmxl`: the reset values, EFER with LMA, the
  APIC base, the stored and quiet MSRs, the x2APIC registers, unknown
  MSRs counted and named.
- `kernel/virt/tests/vmdev_test.tmxl`: the port map with a TSC given by
  hand, CMOS, both 8259s, the 8254 as Linux's PIT calibrations use it
  (`pit_calibrate_tsc`, `quick_pit_calibrate`), latches, read-back,
  the gate.
- `kernel/virt/tests/vmserial_test.tmxl`: the 8250 driver's probe, the
  divisor, the console ring, the FIFO, loopback and IIR.
- `kernel/virt/tests/vmx_test.tmxl`: the protected-mode CR0 and CR4, IA32_VMX_MISC
  bit 5, the IA-32e control from EFER, the MSR bitmap's bytes and bits
  and the ten MSRs it passes, the fresh `fxsave` image.
- `kernel/virt/tests/vmexit_test.tmxl`: RDMSR and WRMSR, every CR access,
  WBINVD and INVD, the new fault lines, the ports through `vmdev.tmxl`.
- `kernel/tests/shell_test.tmxl`: `vm start`, `vm stop` and `vm output`
  without VT-x, their sizes and usage.
- `seed/src/x86/tests.rs`, `seed/src/asm/tests.rs`,
  `kernel/tamxl/tests/x86_test.tmxl`: `fxsave` and `fxrstor` in both
  assemblers with the same bytes.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, nested): the helper
  builds the image, it reaches `/vm/linux/`; `vm start linux` answers,
  `version` answers right after; within 60 s the console holds `Linux
  version`, `found SMP MP-table`, `console [ttyS0] enabled` and `Run
  /init as init process`, and `ps` shows the guest `done 0` on a core
  beyond the first; `vm output` works after the end, with no `Oops` and
  no panic; a second guest of 128 MiB is stopped with `vm stop`;
  afterwards no guest, no `guests:` line in `mem`, the free memory back
  within 2 MiB, the cores running with their restarts unchanged and no
  core stopped in the boot log; `vm hello` still ends `done 0` with its
  line.

## Known limits of M59a

No interrupt reaches the guest, and a `hlt` ends it as in M58, so Linux
ends as `done 0` after `Run /init as init process` when it first idles;
output of user space stalls after the 16550's FIFO for the same
reason. No I/O APIC and no ACPI tables: the command line needs `noapic`.
Unknown MSRs read 0 and drop writes instead of a #GP. The load runs on
the first core and holds the shell for the moment it copies. EPT pages
of 4 KiB only, up to 1 GiB per guest. No `vm console` and no serial
input from the host side. One virtual CPU per guest, at most 4 guests.

## What M59b needs

Interrupt injection into the guest with the interrupt window; the APIC
timer and the TSC deadline from `VmApic`, the 8259s with LINT0 as the
way for the 8254 and the serial interrupt; `hlt` as a wait for the next
interrupt instead of the end; the serial input from `vmserial_push` and
`vm console` in a shell window; ACPI tables (MADT, FADT) so that
`noapic` can go; the guest up to a shell prompt.
