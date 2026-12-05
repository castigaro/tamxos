-- The loader of TamXOs for aarch64: an arm64 Image header for QEMU's -kernel and the Pi's firmware, the step from EL2 to EL1, a boot map with the caches on, then the kernel with the device tree's address in x0 (ADR 0132).

start:
    b entry
    dd 0
    -- text_offset: the image lies on a 2 MiB boundary, at RAM + 2 MiB in QEMU.
    dq 0
-- The image's bytes with the kernel's bss and stack; the image writer fills it in.
image_size:
    dq 0
    -- flags: little endian, 4 KiB pages, as close to the start of RAM as the loader likes.
    dq 2
    dq 0
    dq 0
    dq 0
    -- The magic "ARM\x64".
    dd 0x644D5241
    dd 0

entry:
    mov x19, x0
    -- A device tree inside the kernel's memory would be zeroed with its bss.
    adr x1, start
    ldr x2, image_size
    add x2, x1, x2
    cmp x19, x1
    b.lo .placed
    cmp x19, x2
    b.lo .hang
.placed:
    mrs x1, currentel
    lsr x1, x1, #2
    cmp x1, #2
    b.ne .el1
    -- At EL2: EL1 runs AArch64, reads the counter and the timer, and nothing of it traps to EL2.
    mov x1, #0x80000000
    msr hcr_el2, x1
    mov x1, #3
    msr cnthctl_el2, x1
    msr cntvoff_el2, xzr
    mov x1, #0x33FF
    msr cptr_el2, x1
    msr hstr_el2, xzr
    ldr x1, sctlr_reset
    msr sctlr_el1, x1
    -- EL1 with its own stack pointer and every exception masked.
    mov x1, #0x3C5
    msr spsr_el2, x1
    adr x1, .el1
    msr elr_el2, x1
    eret
.el1:
    -- Floating point and SIMD without traps, for the programs of later rounds.
    mov x1, #0x300000
    msr cpacr_el1, x1
    isb
    ldr x1, mair
    msr mair_el1, x1
    -- A loader in the first GiB runs on the Raspberry Pi, whose RAM starts at 0 and whose devices lie in the last GiB: the boot map turns those two blocks around.
    adr x1, start
    lsr x1, x1, #30
    cbnz x1, .mapped
    adr x2, blocks
    ldr x3, pi_ram
    str x3, [x2]
    ldr x3, pi_devices
    str x3, [x2, #24]
.mapped:
    -- The physical address size the processor reports goes into TCR's IPS.
    mrs x2, id_aa64mmfr0_el1
    and x2, x2, #7
    lsl x2, x2, #32
    ldr x1, tcr
    orr x1, x1, x2
    msr tcr_el1, x1
    adr x1, table
    msr ttbr0_el1, x1
    tlbi vmalle1
    dsb ish
    isb
    mrs x1, sctlr_el1
    ldr x2, sctlr_on
    orr x1, x1, x2
    ldr x2, sctlr_off
    bic x1, x1, x2
    msr sctlr_el1, x1
    isb
    mov x0, x19
    b kernel
.hang:
    wfi
    b .hang

    align 8
-- SCTLR_EL1's reserved ones with the MMU and the caches off.
sctlr_reset: dq 0x30D00800
-- Attribute 0 device nGnRnE, attribute 1 normal write-back, attribute 2 normal non-cacheable.
mair: dq 0x44FF00
-- 48-bit addresses from TTBR0 in 4 KiB pages through four levels, walks cached and inner shareable, no TTBR1 walks.
tcr: dq 0x803510
-- The MMU, the data cache, the stack alignment check and the instruction cache.
sctlr_on: dq 0x100D
-- No alignment check and no write-implies-never-execute.
sctlr_off: dq 0x80002
-- The Pi's first GiB as normal memory and its last as device memory that never executes.
pi_ram: dq 0x705
pi_devices: dq 0x600000C0000401

-- The boot map, four levels as the kernel's own tables: one level-0 entry, then 1 GiB blocks, the first GiB device memory that never executes and three GiB normal memory, as QEMU's virt machine lays it out; the Pi's are set above.
    align 4096
table:
    dq blocks + 3
    align 4096
blocks:
    dq 0x60000000000401
    dq 0x40000705
    dq 0x80000705
    dq 0xC0000705
    align 4096
kernel:
