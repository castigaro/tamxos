# M1 design – kernel basics

This is the contract between the M1 kernel modules. Every module is one file
under `kernel/`, written in TamXL v0 (see `docs/language/overview.md`). The
modules are developed in parallel, so names, signatures and side effects
below are fixed; details inside a module are free.

## Ground rules

- No serial output from init or work procedures. Printing lives only in
  procedures whose name ends in `_print`, so the logic can run on the host.
- Everything a module needs from another module comes through the
  procedures listed here; no module reads another module's statics.
- Contexts: hardware init runs `in boot`; procedures that interrupt
  handlers may call are `in any` and must not block or allocate; nothing
  else is `in irq` except handlers.
- Each module ships `<module>_selftest() -> bool in any` that exercises the
  module on real hardware without printing, plus a host test under
  `kernel/tests/<module>_test.tmxl` where the logic is hardware-free.
- Host tests: `kmain(u: u64) -> u64 in boot` returns 0 on success, otherwise
  the number of the failing check. Run with
  `cd seed && cargo run --release -- run ../kernel/tests/<module>_test.tmxl`.
  `cargo run --release -- check <file.tmxl>` only compiles. Host tests cannot
  touch ports, MMIO, control registers or `cpu.invlpg`; guard such calls
  with the module's `_dry_run` static where noted.
- Keep numbers typed: coordinates and counters `u64` unless a hardware
  register dictates the width. Mixed-width arithmetic needs `as`.

## Memory map after boot

| Range | Content | Owner |
| --- | --- | --- |
| `0x0000`–`0x0FFF` | real-mode IVT and BIOS data, untouched | firmware |
| `0x1000`–`0x6FFF` | stage-2 page tables (identity map of the first 4 GiB with 2 MiB pages) | stage 2, replaced by paging.tmxl |
| `0x7C00`–`0x8DFF` | stage 1 and stage 2 code, dead after hand-over | – |
| `0x9000`–`0x932F` | boot info (`BootInfo` in `boot_info.tmxl`) | stage 2, read-only for the kernel |
| `0x10000`–`0x7FFFF` | kernel staging buffer, dead after hand-over | – |
| `0x100000`–`kernel_end` | kernel image (text, rodata, data) and bss including the 64 KiB stack | kernel |
| `kernel_end`– | free for the physical frame allocator | pmm.tmxl |
| framebuffer (`BootInfo.fb_addr`) | device memory, not RAM | fb.tmxl |

`kernel_end` is a `u64` static the compiler provides; it holds the physical
address just past the kernel's bss. `KERNEL_LOAD` is the constant
`0x100000` in `boot_info.tmxl`.

## Interrupt frame

Handlers are declared with the M1 language addition

```
handler timer at 32 (f: @IrqFrame)
    ticks <- ticks + 1
    pic_eoi(0)
end
```

The compiler emits the entry stub (push of all general registers, uniform
frame, call, pops, `iretq`) and fills the static `handler_stubs: [u64; 256]`
with the stub addresses; `idt.tmxl` installs them. The body runs `in irq` and
sees the saved state through `f` (the record lies in `kernel/arch/x86/ctx.tmxl` since M85c):

```
record IrqFrame
    r15 : u64   r14 : u64   r13 : u64   r12 : u64
    r11 : u64   r10 : u64   r9 : u64    r8 : u64
    rdi : u64   rsi : u64   rbp : u64   rbx : u64
    rdx : u64   rcx : u64   rax : u64
    vector : u64
    error : u64
    rip : u64   cs : u64   rflags : u64   rsp : u64   ss : u64
end
```

`error` is the CPU error code for vectors 8, 10–14, 17, 21 and 0 otherwise.

## Modules and their interfaces

### gdt.tmxl (lead)

`proc gdt_init() in boot` – loads the kernel's own GDT (null, code 0x08,
data 0x10) and reloads the segment registers.

### idt.tmxl, exceptions.tmxl (lead)

`proc idt_init() in boot` – builds the IDT from `handler_stubs` and loads
it. `exceptions.tmxl` declares handlers for vectors 0–31 that print the frame
and halt.

### pic.tmxl (agent B)

- `proc pic_init() in boot` – remaps the two 8259 PICs to vectors 32–47 and
  masks every line.
- `proc pic_enable(irq: u8) in any`, `proc pic_disable(irq: u8) in any`
- `proc pic_eoi(irq: u8) in any` – end of interrupt for `irq` 0–15.
- `proc pic_selftest() -> bool in any` – mask register reads back what was
  written.

### pit.tmxl (agent B)

- `proc pit_init(hz: u32) in boot` – programs channel 0 for `hz` ticks per
  second and enables IRQ 0.
- `handler pit_tick at 32 (f: @IrqFrame)` – increments the tick counter and
  sends the EOI.
- `proc arch_ticks() -> u64 in any`
- `proc pit_sleep(ticks: u64) in any` – busy waits with `cpu.hlt()` in the
  loop.
- `proc pit_selftest() -> bool in any` – ticks advance during a wait.

### pci.tmxl (agent B)

- `record PciDevice` with `bus: u8`, `dev: u8`, `func: u8`, `vendor: u16`,
  `device: u16`, `class: u8`, `subclass: u8`, `prog_if: u8`, `header: u8`,
  `bar: [u32; 6]`, `irq_line: u8`.
- `proc pci_scan() in boot` – enumerates all buses, devices and functions
  through ports `0xCF8`/`0xCFC` into a static table of up to 32 devices.
- `proc pci_count() -> u64 in any`, `proc pci_device(i: u64) -> @PciDevice
  in any`
- `proc pci_find(vendor: u16, device: u16) -> @PciDevice in any` – pointer
  to the first match or 0.
- `proc pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 in any`,
  `proc pci_write32(...)`.
- `proc pci_print() in any` – one line per device over serial.
- `proc pci_selftest() -> bool in any` – at least the host bridge was found.

### pmm.tmxl (agent A)

- `const FRAME_SIZE: u64 = 4096`
- `proc pmm_init(info: @BootInfo, reserved_end: u64) in boot` – builds a
  frame bitmap from the usable E820 ranges below 4 GiB, marks everything
  below `reserved_end` (the kernel's end) and the first 1 MiB as used.
- `proc pmm_alloc() -> u64 in any` – physical address of a zeroed free
  frame, 0 when exhausted.
- `proc pmm_free(addr: u64) in any`
- `proc pmm_total_frames() -> u64 in any`, `proc pmm_free_frames() -> u64 in
  any`
- `proc pmm_selftest() -> bool in any`

### heap.tmxl (agent A)

- `proc heap_init() in boot` – prepares a first-fit free-list allocator over
  a static arena of 2 MiB.
- `proc kalloc(size: u64) -> @u8 in any` – 16-byte aligned, 0 when
  exhausted.
- `proc kfree(p: @u8) in any` – coalesces neighbours.
- `proc heap_used() -> u64 in any`, `proc heap_free() -> u64 in any`
- `proc heap_selftest() -> bool in any`

### paging.tmxl (agent C)

- Flags: `PAGE_PRESENT`, `PAGE_WRITE`, `PAGE_USER`, `PAGE_WRITE_THROUGH`,
  `PAGE_NO_CACHE`, `PAGE_HUGE`, `PAGE_NO_EXEC`.
- `proc paging_init() in boot` – allocates kernel-owned tables from the pmm,
  identity-maps the first 4 GiB with 2 MiB pages, maps the framebuffer range
  with write-through, loads `cr3`.
- `proc map_page(virt: u64, phys: u64, flags: u64) -> bool in any` – 4 KiB
  mapping, creates tables on demand and splits a 2 MiB page when needed.
- `proc unmap_page(virt: u64) in any`
- `proc virt_to_phys(virt: u64) -> u64 in any` – 0 when unmapped.
- `static paging_dry_run: bool` – when true, `set_cr3` and `invlpg` (since M85c `arch_mmu_load` and `arch_tlb_flush_page`) are
  skipped so the logic runs on the host.
- `proc paging_selftest() -> bool in any`

### selftest.tmxl (agent D)

- `proc selftest_check(name: str, ok: bool) in any` – prints
  `selftest: <name> ok` or `selftest: <name> FAIL` and counts failures.
- `proc selftest_run() in boot` – runs every module's selftest and prints
  `SELFTEST OK` or `SELFTEST FAIL <count>`.

## Init order in main.tmxl (lead)

serial → gdt → idt → pic → pit → `cpu.sti()` → pmm → paging → heap → pci →
fb → selftest → banner.
