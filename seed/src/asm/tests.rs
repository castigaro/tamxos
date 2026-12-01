//! Assembler tests: whole programs with hand-computed bytes.

use super::*;
use crate::x86::Mode;

fn asm(src: &str, mode: Mode, org: i64) -> Assembled {
    assemble(src, "test.asm", mode, org, &|_| false).unwrap_or_else(|e| panic!("{}", e))
}

fn asm_ext(src: &str, mode: Mode, org: i64, externs: &[&str]) -> Assembled {
    let names: Vec<String> = externs.iter().map(|s| s.to_string()).collect();
    assemble(src, "test.asm", mode, org, &|s| names.iter().any(|n| n == s)).unwrap_or_else(|e| panic!("{}", e))
}

fn symbol(a: &Assembled, name: &str) -> i64 {
    a.symbols.iter().find(|(n, _)| n == name).map(|(_, v)| *v).unwrap_or_else(|| panic!("no symbol {}", name))
}

#[test]
fn boot_sector_shape() {
    let src = "
bits 16
org 0x7C00
start:
    cli
    xor ax, ax
    mov ds, ax
    mov si, msg
.loop:
    lodsb
    or al, al
    jz .done
    mov ah, 0x0E
    int 0x10
    jmp .loop
.done:
    hlt
    jmp .done
msg: db \"Hi\", 0
times 510 - ($ - $$) db 0
dw 0xAA55
";
    let a = asm(src, Mode::Real16, 0);
    assert_eq!(a.bytes.len(), 512);
    assert_eq!(&a.bytes[0..8], &[0xFA, 0x31, 0xC0, 0x8E, 0xD8, 0xBE, 0x1A, 0x7C]);
    assert_eq!(&a.bytes[8..15], &[0xAC, 0x08, 0xC0, 0x0F, 0x84, 0x07, 0x00]);
    assert_eq!(&a.bytes[15..22], &[0xB4, 0x0E, 0xCD, 0x10, 0xE9, 0xF2, 0xFF]);
    assert_eq!(&a.bytes[22..29], &[0xF4, 0xE9, 0xFC, 0xFF, 0x48, 0x69, 0x00]);
    assert!(a.bytes[29..510].iter().all(|b| *b == 0));
    assert_eq!(&a.bytes[510..512], &[0x55, 0xAA]);
    assert_eq!(symbol(&a, "start"), 0x7C00);
    assert_eq!(symbol(&a, "start.loop"), 0x7C08);
    assert_eq!(symbol(&a, "start.done"), 0x7C16);
    assert_eq!(symbol(&a, "msg"), 0x7C1A);
    assert!(a.fixups.is_empty());
    assert!(a.listing.contains("00007C00  FA"));
    assert!(a.listing.contains("cli"));
}

#[test]
fn rip_relative_and_externs() {
    let src = "
bits 64
    lea rax, [rip + data]
    call ext_proc
    mov rcx, [rip + ext_var + 8]
    jmp rax
data: dq 0x1122334455667788
    mov rax, ext_var
    dq ext_proc
";
    let a = asm_ext(src, Mode::Long64, 0, &["ext_proc", "ext_var"]);
    assert_eq!(&a.bytes[0..7], &[0x48, 0x8D, 0x05, 0x0E, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[7..12], &[0xE8, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[12..19], &[0x48, 0x8B, 0x0D, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[19..21], &[0xFF, 0xE0]);
    assert_eq!(&a.bytes[21..29], &[0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]);
    assert_eq!(&a.bytes[29..39], &[0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(a.bytes.len(), 47);
    assert_eq!(
        a.fixups,
        vec![
            Fixup { pos: 8, size: 4, kind: FixupKind::Rel { end: 12 }, symbol: "ext_proc".into(), addend: 0 },
            Fixup { pos: 15, size: 4, kind: FixupKind::Rel { end: 19 }, symbol: "ext_var".into(), addend: 8 },
            Fixup { pos: 31, size: 8, kind: FixupKind::Abs, symbol: "ext_var".into(), addend: 0 },
            Fixup { pos: 39, size: 8, kind: FixupKind::Abs, symbol: "ext_proc".into(), addend: 0 },
        ]
    );
}

#[test]
fn directives() {
    let src = "
bits 16
PORT equ 0x92
    in al, PORT
    align 4
    db 1, 2, \"ab\"
    times 3 db 0xCC
    dw 0x1234, label
label:
    dd 0xDEADBEEF
    dq -1
";
    let a = asm(src, Mode::Real16, 0);
    assert_eq!(&a.bytes[0..4], &[0xE4, 0x92, 0x00, 0x00]);
    assert_eq!(&a.bytes[4..11], &[0x01, 0x02, 0x61, 0x62, 0xCC, 0xCC, 0xCC]);
    assert_eq!(&a.bytes[11..15], &[0x34, 0x12, 0x0F, 0x00]);
    assert_eq!(&a.bytes[15..19], &[0xEF, 0xBE, 0xAD, 0xDE]);
    assert_eq!(&a.bytes[19..27], &[0xFF; 8]);
    assert_eq!(a.bytes.len(), 27);
    assert_eq!(symbol(&a, "PORT"), 0x92);
}

#[test]
fn mode_switch_and_far_jumps() {
    let src = "
bits 16
    cli
    jmp dword 0x08:pm
bits 32
pm:
    mov eax, cr0
    mov cr0, eax
    jmp 0x18:lm
bits 64
lm:
    mov rax, cr3
    mov cr3, rax
    jmp rax
";
    let a = asm(src, Mode::Real16, 0);
    assert_eq!(&a.bytes[0..9], &[0xFA, 0x66, 0xEA, 0x09, 0x00, 0x00, 0x00, 0x08, 0x00]);
    assert_eq!(&a.bytes[9..15], &[0x0F, 0x20, 0xC0, 0x0F, 0x22, 0xC0]);
    assert_eq!(&a.bytes[15..22], &[0xEA, 0x16, 0x00, 0x00, 0x00, 0x18, 0x00]);
    assert_eq!(&a.bytes[22..30], &[0x0F, 0x20, 0xD8, 0x0F, 0x22, 0xD8, 0xFF, 0xE0]);
    assert_eq!(a.bytes.len(), 30);
}

#[test]
fn addressing_forms() {
    let src = "
bits 64
    mov rax, [rbx + rcx*8 + 16]
    mov rax, [8*rcx + rbx]
    mov byte [rbp - 1], 7
    mov eax, [0x9000]
    lea rsi, [rdi + 0x100]
";
    let a = asm(src, Mode::Long64, 0);
    assert_eq!(&a.bytes[0..5], &[0x48, 0x8B, 0x44, 0xCB, 0x10]);
    assert_eq!(&a.bytes[5..9], &[0x48, 0x8B, 0x04, 0xCB]);
    assert_eq!(&a.bytes[9..13], &[0xC6, 0x45, 0xFF, 0x07]);
    assert_eq!(&a.bytes[13..20], &[0x8B, 0x04, 0x25, 0x00, 0x90, 0x00, 0x00]);
    assert_eq!(&a.bytes[20..27], &[0x48, 0x8D, 0xB7, 0x00, 0x01, 0x00, 0x00]);
}

#[test]
fn label_operands_use_full_fields() {
    let src = "
bits 64
    add rax, small
    mov rcx, [rbp + small]
small equ 4
";
    let err = assemble(src, "t.asm", Mode::Long64, 0, &|_| false).unwrap_err();
    assert!(err.contains("defined before use"), "{}", err);
    let src = "
bits 64
small equ 4
    add rax, small
    mov rcx, [rbp + small]
    add rax, lbl
lbl:
";
    let a = asm(src, Mode::Long64, 0);
    assert_eq!(&a.bytes[0..4], &[0x48, 0x83, 0xC0, 0x04]);
    assert_eq!(&a.bytes[4..8], &[0x48, 0x8B, 0x4D, 0x04]);
    assert_eq!(&a.bytes[8..15], &[0x48, 0x81, 0xC0, 0x0F, 0x00, 0x00, 0x00]);
}

#[test]
fn errors() {
    let fail = |src: &str| assemble(src, "t.asm", Mode::Real16, 0, &|_| false).unwrap_err();
    assert!(fail("jmp nowhere").contains("undefined symbol"));
    assert!(fail("a:\na:").contains("duplicate"));
    assert!(fail("times later db 0\nlater equ 3").contains("known"));
    assert!(fail("frob ax").contains("unknown instruction"));
    assert!(fail("mov [bx], 1").contains("size"));
    assert!(fail("mov ax, [bx - si]").contains("subtracted"));
    assert!(fail("db \"x").contains("unterminated"));
    assert!(fail("bits 48").contains("bits"));
}

#[test]
fn rel_operands_and_indirect_calls() {
    let src = "
bits 64
org 0x1000
start:
    lea rcx, [rel msg]
    mov rax, [rel slot + 8]
    mov qword [rel slot], 5
    call [rcx + 8]
    call qword [rel slot]
    call rax
    call r11
    rep movsb
    rep stosb
    mov rax, cr4
msg: dq 0
slot: dq 0, 0
";
    let a = asm(src, Mode::Long64, 0);
    assert_eq!(&a.bytes[0..7], &[0x48, 0x8D, 0x0D, 0x27, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[7..14], &[0x48, 0x8B, 0x05, 0x30, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[14..25], &[0x48, 0xC7, 0x05, 0x1D, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[25..28], &[0xFF, 0x51, 0x08]);
    assert_eq!(&a.bytes[28..34], &[0xFF, 0x15, 0x14, 0x00, 0x00, 0x00]);
    assert_eq!(&a.bytes[34..39], &[0xFF, 0xD0, 0x41, 0xFF, 0xD3]);
    assert_eq!(&a.bytes[39..43], &[0xF3, 0xA4, 0xF3, 0xAA]);
    assert_eq!(&a.bytes[43..46], &[0x0F, 0x20, 0xE0]);
    assert_eq!(symbol(&a, "msg"), 0x102E);
    assert_eq!(symbol(&a, "slot"), 0x1036);
    let rel = asm("bits 64\nrel: dq 0\n    mov rax, [rel]\n    mov rax, [rel + 8]\n", Mode::Long64, 0);
    assert_eq!(&rel.bytes[8..16], &[0x48, 0x8B, 0x04, 0x25, 0x00, 0x00, 0x00, 0x00]);
    let fail = |src: &str| assemble(src, "t.asm", Mode::Long64, 0, &|_| false).unwrap_err();
    assert!(fail("x: mov rax, [rel rbx + x]").contains("rip-relative addressing cannot have a base register"));
    assert!(fail("x: mov rax, [rip + rbx]").contains("rip-relative addressing cannot have a base register"));
    assert!(fail("x: mov rax, [rel x + rbx*2]").contains("rip-relative addressing cannot have an index"));
}

#[test]
fn atomics_and_lock() {
    let src = "
bits 64
    lock cmpxchg [rdi], rcx
    lock xadd qword [rbx + 8], rax
    xchg [rdi], eax
    xchg rdx, [rsi]
    mfence
    lock inc dword [rdi]
    lock add qword [rdi], 1
    lock or byte [rdi], 0x80
    cmpxchg rbx, rcx
";
    let a = asm(src, Mode::Long64, 0);
    assert_eq!(a.bytes.len(), 35);
    assert_eq!(&a.bytes[0..11], &[0xF0, 0x48, 0x0F, 0xB1, 0x0F, 0xF0, 0x48, 0x0F, 0xC1, 0x43, 0x08]);
    assert_eq!(&a.bytes[11..19], &[0x87, 0x07, 0x48, 0x87, 0x16, 0x0F, 0xAE, 0xF0]);
    assert_eq!(&a.bytes[19..31], &[0xF0, 0xFF, 0x07, 0xF0, 0x48, 0x83, 0x07, 0x01, 0xF0, 0x80, 0x0F, 0x80]);
    assert_eq!(&a.bytes[31..35], &[0x48, 0x0F, 0xB1, 0xCB]);
    let fail = |src: &str| assemble(src, "t.asm", Mode::Long64, 0, &|_| false).unwrap_err();
    assert!(fail("lock add rax, 1").contains("lock needs a memory destination"));
    assert!(fail("nop
lock cmpxchg rbx, rcx").contains("lock needs a memory destination"));
    assert!(fail("lock mov [rdi], rax").contains("unknown instruction 'lock mov'"));
}

#[test]
fn vmx_instructions() {
    let src = "
bits 64
    vmxon [rax]
    vmptrld qword [rdi]
    vmclear [rdi]
    vmwrite rcx, rax
    vmread rax, rcx
    vmlaunch
    vmresume
    invept rax, [rdi]
    vmxoff
";
    let a = asm(src, Mode::Long64, 0);
    assert_eq!(a.bytes.len(), 31);
    assert_eq!(&a.bytes[0..11], &[0xF3, 0x0F, 0xC7, 0x30, 0x0F, 0xC7, 0x37, 0x66, 0x0F, 0xC7, 0x37]);
    assert_eq!(&a.bytes[11..17], &[0x0F, 0x79, 0xC8, 0x0F, 0x78, 0xC8]);
    assert_eq!(&a.bytes[17..31], &[0x0F, 0x01, 0xC2, 0x0F, 0x01, 0xC3, 0x66, 0x0F, 0x38, 0x80, 0x07, 0x0F, 0x01, 0xC4]);
    let fail = |src: &str| assemble(src, "t.asm", Mode::Long64, 0, &|_| false).unwrap_err();
    assert!(fail("vmread eax, ecx").contains("needs 64-bit operands"));
}

#[test]
fn fxsave_instructions() {
    let src = "
bits 64
    fxsave [rax]
    fxrstor [rcx]
";
    let a = asm(src, Mode::Long64, 0);
    assert_eq!(a.bytes, vec![0x0F, 0xAE, 0x00, 0x0F, 0xAE, 0x09]);
    let fail = |src: &str| assemble(src, "t.asm", Mode::Long64, 0, &|_| false).unwrap_err();
    assert!(fail("fxsave qword [rax]").contains("takes a memory operand without a size"));
}

#[test]
fn sse_instructions() {
    let src = "
bits 64
    movq xmm0, rax
    movq rcx, xmm1
    movd xmm2, eax
    addsd xmm0, xmm1
    sqrtss xmm3, xmm3
    ucomisd xmm0, xmm1
    cvtsi2sd xmm0, rax
    cvttss2si rax, xmm0
    cvtsd2ss xmm15, xmm8
    ldmxcsr [rsp]
    stmxcsr dword [rsp]
";
    let a = asm(src, Mode::Long64, 0);
    let want: Vec<u8> = [
        &[0x66, 0x48, 0x0F, 0x6E, 0xC0][..],
        &[0x66, 0x48, 0x0F, 0x7E, 0xC9],
        &[0x66, 0x0F, 0x6E, 0xD0],
        &[0xF2, 0x0F, 0x58, 0xC1],
        &[0xF3, 0x0F, 0x51, 0xDB],
        &[0x66, 0x0F, 0x2E, 0xC1],
        &[0xF2, 0x48, 0x0F, 0x2A, 0xC0],
        &[0xF3, 0x48, 0x0F, 0x2C, 0xC0],
        &[0xF2, 0x45, 0x0F, 0x5A, 0xF8],
        &[0x0F, 0xAE, 0x14, 0x24],
        &[0x0F, 0xAE, 0x1C, 0x24],
    ]
    .concat();
    assert_eq!(a.bytes, want);
    let fail = |src: &str| assemble(src, "t.asm", Mode::Long64, 0, &|_| false).unwrap_err();
    assert!(fail("movq xmm0, eax").contains("needs a 64-bit register"));
    assert!(fail("addsd xmm0, rax").contains("expected an xmm register or memory operand"));
}

#[test]
fn uefi_loader_assembles() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../boot/uefi.asm");
    let src = std::fs::read_to_string(path).unwrap();
    let a = asm(&src, Mode::Long64, 0);
    assert_eq!(symbol(&a, "efi_main"), 0x1000);
    let off = symbol(&a, "kernel_offset");
    assert_eq!(off % 8, 0);
    assert_eq!(symbol(&a, "kernel_size"), off + 8);
    assert_eq!(symbol(&a, "kernel_memory"), off + 16);
    assert!(a.fixups.is_empty());
    assert!(a.bytes.len() < 8192, "the loader outgrew two pages: {} bytes", a.bytes.len());
    assert_eq!(&a.bytes[..8], &[0x53, 0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55]);
}

/// The loader with entry stubs for its map routines, copied into executable memory.
struct Loader {
    a: Assembled,
    base: *mut u8,
    size: usize,
}

const LOADER_STUBS: &str = "
test_convert:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    call convert
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret
test_covers:
    push rsi
    push rdi
    call covers
    pop rdi
    pop rsi
    ret
";

impl Loader {
    fn new() -> Loader {
        Loader::new_with(LOADER_STUBS)
    }

    fn at(&self, name: &str) -> *mut u8 {
        unsafe { self.base.add((symbol(&self.a, name) - 0x1000) as usize) }
    }

    fn set(&self, name: &str, v: u64) {
        unsafe { std::ptr::write_unaligned(self.at(name) as *mut u64, v) };
    }

    fn call(&self, name: &str) -> u64 {
        let f: extern "C" fn() -> u64 = unsafe { std::mem::transmute(self.at(name)) };
        f()
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        unsafe { crate::host::sys::free_exec(self.base, self.size) };
    }
}

/// A fake UEFI memory map with 48-byte descriptors, as OVMF reports them.
struct FakeMap {
    bytes: Vec<u8>,
}

impl FakeMap {
    fn add(&mut self, kind: u32, phys: u64, pages: u64) {
        let mut d = [0xAAu8; 48];
        d[0..4].copy_from_slice(&kind.to_le_bytes());
        d[4..8].copy_from_slice(&[0; 4]);
        d[8..16].copy_from_slice(&phys.to_le_bytes());
        d[16..24].copy_from_slice(&[0; 8]);
        d[24..32].copy_from_slice(&pages.to_le_bytes());
        self.bytes.extend_from_slice(&d);
    }
}

/// Runs the loader's convert on the map with the kernel's memory and the block at `block`; returns the E820 entries.
fn loader_convert(l: &Loader, map: &FakeMap, kernel_memory: u64, block: *mut u8) -> Vec<(u64, u64, u32, u32)> {
    let mut buf = vec![0u8; map.bytes.len() + 8 + 512 * 24];
    buf[..map.bytes.len()].copy_from_slice(&map.bytes);
    l.set("map_buf", buf.as_mut_ptr() as u64);
    l.set("map_size", map.bytes.len() as u64);
    l.set("desc_size", 48);
    l.set("work_off", ((map.bytes.len() + 7) & !7) as u64);
    l.set("work_cap", 512);
    l.set("kernel_memory", kernel_memory);
    l.set("block", block as u64);
    unsafe { std::ptr::write_bytes(block, 0, 4096) };
    l.call("test_convert");
    let rd64 = |off: usize| unsafe { std::ptr::read_unaligned(block.add(off) as *const u64) };
    // The BootInfo points at the sorted entries in the work area (map_addr at 984, map_count at 992).
    let entries = rd64(984) as *const u8;
    assert_eq!(entries as u64, buf.as_ptr() as u64 + ((map.bytes.len() + 7) & !7) as u64);
    let e32 = |off: usize| unsafe { std::ptr::read_unaligned(entries.add(off) as *const u32) };
    let e64 = |off: usize| unsafe { std::ptr::read_unaligned(entries.add(off) as *const u64) };
    (0..rd64(992) as usize).map(|i| (e64(i * 24), e64(8 + i * 24), e32(16 + i * 24), e32(20 + i * 24))).collect()
}

#[test]
fn uefi_loader_converts_the_memory_map() {
    let l = Loader::new();
    let block = unsafe { crate::host::sys::alloc_exec(0xB000) };
    let b = block as u64;
    assert!(!block.is_null() && b % 4096 == 0 && b > 0x10000000);
    let mut map = FakeMap { bytes: Vec::new() };
    map.add(3, 0, 1);
    map.add(7, 0x1000, 0x9F);
    map.add(7, 0x100000, 0x700);
    map.add(10, 0x800000, 8);
    map.add(7, 0x808000, 3);
    map.add(10, 0x80B000, 1);
    map.add(7, 0x80C000, 4);
    map.add(10, 0x810000, 0xF0);
    map.add(4, 0x900000, 0x1000);
    map.add(7, 0x1900000, (b - 0x1900000) >> 12);
    map.add(2, b, 0x10);
    map.add(1, b + 0x10000, 0x100);
    map.add(6, b + 0x110000, 0x20);
    map.add(9, b + 0x130000, 0x10);
    map.add(10, b + 0x140000, 0xC0);
    map.add(11, b + 0x10000000, 0x400);
    let e = loader_convert(&l, &map, 0x3C00000, block);
    let want = vec![
        (0, 0xA0000, 1, 1),
        (0x100000, 0x3C00000, 2, 1),
        (0x3D00000, b - 0x3D00000, 1, 1),
        (b, 0xB000, 2, 1),
        (b + 0xB000, 0x105000, 1, 1),
        (b + 0x110000, 0x20000, 2, 1),
        (b + 0x130000, 0x10000, 3, 1),
        (b + 0x140000, 0xC0000, 4, 1),
        (b + 0x10000000, 0x400000, 2, 1),
    ];
    assert_eq!(e, want);

    let mut rev = FakeMap { bytes: Vec::new() };
    for i in (0..map.bytes.len() / 48).rev() {
        rev.bytes.extend_from_slice(&map.bytes[i * 48..i * 48 + 48]);
    }
    assert_eq!(loader_convert(&l, &rev, 0x3C00000, block), want);

    l.set("map_buf", map.bytes.as_ptr() as u64);
    l.set("map_size", map.bytes.len() as u64);
    assert_eq!(l.call("test_covers") as u32, 1);
    l.set("kernel_memory", b - 0x100000 + 0x120000);
    assert_eq!(l.call("test_covers") as u32, 0);
    l.set("kernel_memory", 0x3C00000);
    let mut gap = FakeMap { bytes: Vec::new() };
    gap.add(7, 0x100000, 0x700);
    gap.add(7, 0x900000, 0x4000);
    l.set("map_buf", gap.bytes.as_ptr() as u64);
    l.set("map_size", gap.bytes.len() as u64);
    assert_eq!(l.call("test_covers") as u32, 0);

    let mut many = FakeMap { bytes: Vec::new() };
    for i in 0..40u64 {
        many.add(if i % 2 == 1 { 0 } else { 7 }, b + i * 0x1000000 + 0x100000, i + 1);
    }
    // Forty entries and the two reserved ones all stay, in the order of their bases.
    let e = loader_convert(&l, &many, 0x100000, block);
    assert_eq!(e.len(), 42);
    assert_eq!(e[0], (0x100000, 0x100000, 2, 1));
    assert_eq!(e[1], (b, 0xB000, 2, 1));
    for i in 0..40u64 {
        let kind = if i % 2 == 1 { 2 } else { 1 };
        assert_eq!(e[i as usize + 2], (b + i * 0x1000000 + 0x100000, (i + 1) * 4096, kind, 1), "entry {}", i + 2);
    }
    unsafe { crate::host::sys::free_exec(block, 0xB000) };
}

const LOADER_GOP_STUB: &str = "
test_gop:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    mov r15, [rel test_bs]
    sub rsp, 8
    call setup_gop
    call find_rsdp
    add rsp, 8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret
test_bs: dq 0
";

const GOP_GUID: [u8; 16] = [0xDE, 0xA9, 0x42, 0x90, 0xDC, 0x23, 0x38, 0x4A, 0x96, 0xFB, 0x7A, 0xDE, 0xD0, 0x80, 0x51, 0x6A];
const ACPI20_GUID: [u8; 16] = [0x71, 0xE8, 0x68, 0x88, 0xF1, 0xE4, 0xD3, 0x11, 0xBC, 0x22, 0x00, 0x80, 0xC7, 0x3C, 0x88, 0x81];
const ACPI10_GUID: [u8; 16] = [0x30, 0x2D, 0x9D, 0xEB, 0x88, 0x2D, 0xD3, 0x11, 0x9A, 0x16, 0x00, 0x90, 0x27, 0x3F, 0xC1, 0x4D];

#[repr(C)]
struct GopInfo {
    version: u32,
    h: u32,
    v: u32,
    format: u32,
    masks: [u32; 4],
    ppsl: u32,
}

#[repr(C)]
struct GopMode {
    max_mode: u32,
    mode: u32,
    info: *const GopInfo,
    size_of_info: u64,
    fb_base: u64,
    fb_size: u64,
}

/// EFI_GRAPHICS_OUTPUT_PROTOCOL followed by the fake's own state.
#[repr(C)]
struct FakeGop {
    query: extern "win64" fn(*mut FakeGop, u32, *mut u64, *mut *const GopInfo) -> u64,
    set: extern "win64" fn(*mut FakeGop, u32) -> u64,
    blt: u64,
    mode: *mut GopMode,
    modes: Vec<GopInfo>,
    sets: u32,
}

extern "win64" fn gop_query(this: *mut FakeGop, n: u32, size: *mut u64, info: *mut *const GopInfo) -> u64 {
    let g = unsafe { &*this };
    if n as usize >= g.modes.len() {
        return 0x8000000000000002;
    }
    unsafe {
        *size = 36;
        *info = &g.modes[n as usize];
    }
    0
}

extern "win64" fn gop_set(this: *mut FakeGop, n: u32) -> u64 {
    let g = unsafe { &mut *this };
    g.sets += 1;
    unsafe {
        (*g.mode).mode = n;
        (*g.mode).info = &g.modes[n as usize];
        (*g.mode).fb_base = 0x80000000 + n as u64 * 0x1000000;
    }
    0
}

static FAKE_GOP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

extern "win64" fn locate(guid: *const [u8; 16], reg: u64, out: *mut u64) -> u64 {
    let g = FAKE_GOP.load(std::sync::atomic::Ordering::SeqCst);
    if unsafe { *guid } != GOP_GUID || reg != 0 || g == 0 {
        return 0x800000000000000E;
    }
    unsafe { *out = g };
    0
}

fn info(h: u32, v: u32, format: u32) -> GopInfo {
    GopInfo { version: 0, h, v, format, masks: [0; 4], ppsl: h + 64 }
}

/// Runs setup_gop and find_rsdp against fake firmware; returns fb_addr, pitch, width, height, bpp, the SetMode calls and the RSDP.
fn loader_gop(modes: Vec<GopInfo>, current: u32, tables: &[([u8; 16], u64)]) -> (u64, u32, u32, u32, u32, u32, u64) {
    loader_gop_modes(modes, current, tables, (0, 0)).0
}

/// loader_gop with the modes the loader listed in the BootInfo, each as width << 16 | height.
fn loader_gop_modes(modes: Vec<GopInfo>, current: u32, tables: &[([u8; 16], u64)], pref: (u64, u64)) -> ((u64, u32, u32, u32, u32, u32, u64), Vec<u32>) {
    let _lock = GOP_LOCK.lock().unwrap();
    let l = Loader::new_with(LOADER_GOP_STUB);
    let mut block = vec![0u64; 4096 / 8];
    let mut mode = GopMode { max_mode: modes.len() as u32, mode: current, info: std::ptr::null(), size_of_info: 36, fb_base: 0xC0000000, fb_size: 0 };
    let mut gop = FakeGop { query: gop_query, set: gop_set, blt: 0, mode: &mut mode, modes, sets: 0 };
    unsafe { (*gop.mode).info = &gop.modes[current as usize] };
    FAKE_GOP.store(&mut gop as *mut FakeGop as u64, std::sync::atomic::Ordering::SeqCst);
    let mut bs = [0u64; 64];
    bs[320 / 8] = locate as *const () as u64;
    let mut config: Vec<u8> = Vec::new();
    for (g, p) in tables {
        config.extend_from_slice(g);
        config.extend_from_slice(&p.to_le_bytes());
    }
    let mut st = [0u64; 16];
    st[104 / 8] = tables.len() as u64;
    st[112 / 8] = config.as_ptr() as u64;
    l.set("test_bs", bs.as_mut_ptr() as u64);
    l.set("system_table", st.as_mut_ptr() as u64);
    l.set("block", block.as_mut_ptr() as u64);
    // The tag, then the width and height that screen patches in.
    l.set("screen_tag", u32::from_le_bytes(*b"TXSM") as u64 | (pref.0 << 16 | pref.1) << 32);
    l.call("test_gop");
    FAKE_GOP.store(0, std::sync::atomic::Ordering::SeqCst);
    let b = block.as_ptr() as *const u8;
    let rd32 = |off: usize| unsafe { std::ptr::read_unaligned(b.add(off) as *const u32) };
    let rd64 = |off: usize| unsafe { std::ptr::read_unaligned(b.add(off) as *const u64) };
    let listed = (0..rd32(848) as usize).map(|i| rd32(856 + 4 * i)).collect();
    ((rd64(8), rd32(16), rd32(20), rd32(24), rd32(28), gop.sets, rd64(808)), listed)
}

static GOP_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Loader {
    fn new_with(stub: &str) -> Loader {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../boot/uefi.asm");
        let src = std::fs::read_to_string(path).unwrap() + stub;
        let a = asm(&src, Mode::Long64, 0);
        let size = a.bytes.len();
        let base = unsafe { crate::host::sys::alloc_exec(size) };
        assert!(!base.is_null());
        unsafe { std::ptr::copy_nonoverlapping(a.bytes.as_ptr(), base, size) };
        Loader { a, base, size }
    }
}

#[test]
fn uefi_loader_picks_the_framebuffer_and_the_rsdp() {
    let both = [(ACPI10_GUID, 0xE0000), ([0x11; 16], 0x1234), (ACPI20_GUID, 0x7FB7E014)];
    // The current mode stays when it is the largest that fits, every fitting mode is listed, and the ACPI 2.0 table wins over the 1.0 one listed first.
    let (r, listed) = loader_gop_modes(vec![info(640, 480, 1), info(1280, 800, 1), info(1024, 768, 1)], 1, &both, (0, 0));
    assert_eq!(r, (0xC0000000, (1280 + 64) * 4, 1280, 800, 32, 0, 0x7FB7E014));
    assert_eq!(listed, [640 << 16 | 480, 1280 << 16 | 800, 1024 << 16 | 768]);
    // A mode above 4096x2400 and one that is not BGRX are left out, the largest other is set, and without ACPI 2.0 the 1.0 table is taken.
    let (r, listed) = loader_gop_modes(vec![info(800, 600, 1), info(5120, 2880, 1), info(1024, 768, 0), info(1024, 768, 1)], 1, &both[..2], (0, 0));
    assert_eq!(r, (0x83000000, (1024 + 64) * 4, 1024, 768, 32, 1, 0xE0000));
    assert_eq!(listed, [800 << 16 | 600, 1024 << 16 | 768]);
    // The widest wins over the first: 1920x1200 is set although the current mode does not fit; without ACPI tables the RSDP stays 0.
    let r = loader_gop(vec![info(5120, 2880, 1), info(800, 600, 0), info(800, 600, 1), info(1920, 1200, 1)], 0, &[]);
    assert_eq!(r, (0x83000000, (1920 + 64) * 4, 1920, 1200, 32, 1, 0));
    // A 4K mode is the largest that fits (M56b).
    let r = loader_gop(vec![info(1920, 1200, 1), info(3840, 2160, 1)], 0, &[]);
    assert_eq!(r, (0x81000000, (3840 + 64) * 4, 3840, 2160, 32, 1, 0));
    // As wide, the taller wins.
    let r = loader_gop(vec![info(1920, 1080, 1), info(1920, 1200, 1), info(1600, 1200, 1)], 2, &[]);
    assert_eq!(r, (0x81000000, (1920 + 64) * 4, 1920, 1200, 32, 1, 0));
    // The mode screen chose wins over larger ones, wherever it is listed; one that is not offered leaves the largest.
    let (r, _) = loader_gop_modes(vec![info(1920, 1200, 1), info(1280, 720, 1), info(1600, 900, 1)], 0, &[], (1280, 720));
    assert_eq!(r, (0x81000000, (1280 + 64) * 4, 1280, 720, 32, 1, 0));
    let (r, _) = loader_gop_modes(vec![info(1280, 720, 1), info(1920, 1200, 1)], 1, &[], (1280, 720));
    assert_eq!(r, (0x80000000, (1280 + 64) * 4, 1280, 720, 32, 1, 0));
    let (r, _) = loader_gop_modes(vec![info(1024, 768, 1), info(1920, 1200, 1)], 1, &[], (1366, 768));
    assert_eq!(r, (0xC0000000, (1920 + 64) * 4, 1920, 1200, 32, 0, 0));
    // No BGRX mode at all leaves the framebuffer fields zero.
    let r = loader_gop(vec![info(1280, 800, 0), info(1024, 768, 2)], 0, &both[1..2]);
    assert_eq!(r, (0, 0, 0, 0, 0, 0, 0));
}

/// FNV-1a of the assembled loader; kernel/tamxl/tests/asm_test.tmxl checks the port against the same value.
const UEFI_LOADER_FNV: u64 = 0xEF05CF2E37CCD32D;

#[test]
fn uefi_loader_matches_the_port() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../boot/uefi.asm");
    let a = asm(&std::fs::read_to_string(path).unwrap(), Mode::Long64, 0);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in &a.bytes {
        h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
    }
    assert_eq!((a.bytes.len(), h), (5748, UEFI_LOADER_FNV), "length {} hash {:#018X}", a.bytes.len(), h);
}

const LOADER_BOOT_STUB: &str = "
test_boot_part:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    mov r15, [rel test_bs]
    sub rsp, 8
    call find_boot_part
    add rsp, 8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret
test_bs: dq 0
";

const LOADED_IMAGE_GUID: [u8; 16] = [0xA1, 0x31, 0x1B, 0x5B, 0x62, 0x95, 0xD2, 0x11, 0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B];
const DEVICE_PATH_GUID: [u8; 16] = [0x91, 0x6E, 0x57, 0x09, 0x3F, 0x6D, 0xD2, 0x11, 0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B];
const FAKE_IMAGE: u64 = 0x1234;
const FAKE_DEVICE: u64 = 0x5678;

static FAKE_LOADED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static FAKE_PATH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

extern "win64" fn handle_protocol(handle: u64, guid: *const [u8; 16], out: *mut u64) -> u64 {
    let g = unsafe { *guid };
    let v = if handle == FAKE_IMAGE && g == LOADED_IMAGE_GUID {
        FAKE_LOADED.load(std::sync::atomic::Ordering::SeqCst)
    } else if handle == FAKE_DEVICE && g == DEVICE_PATH_GUID {
        FAKE_PATH.load(std::sync::atomic::Ordering::SeqCst)
    } else {
        0
    };
    if v == 0 {
        return 0x8000000000000003;
    }
    unsafe { *out = v };
    0
}

/// A device path node: type, subtype, the 16-bit length and the payload.
fn dp_node(kind: u8, sub: u8, payload: &[u8]) -> Vec<u8> {
    let mut n = vec![kind, sub];
    n.extend_from_slice(&((payload.len() + 4) as u16).to_le_bytes());
    n.extend_from_slice(payload);
    n
}

/// A hard drive node with the partition signature `sig` of signature type `sig_type`.
fn dp_hard_drive(sig: [u8; 16], sig_type: u8) -> Vec<u8> {
    let mut p = vec![0u8; 38];
    p[0..4].copy_from_slice(&2u32.to_le_bytes());
    p[20..36].copy_from_slice(&sig);
    p[36] = 2;
    p[37] = sig_type;
    dp_node(4, 1, &p)
}

/// Runs find_boot_part with the device path `path` (None: the device has no device path); returns boot_match and boot_guid.
fn loader_boot_part(path: Option<Vec<u8>>, device: u64) -> (u32, [u8; 16]) {
    let _lock = GOP_LOCK.lock().unwrap();
    let l = Loader::new_with(LOADER_BOOT_STUB);
    let mut block = vec![0u64; 4096 / 8];
    let mut loaded = [0u64; 8];
    loaded[3] = device;
    FAKE_LOADED.store(loaded.as_mut_ptr() as u64, std::sync::atomic::Ordering::SeqCst);
    FAKE_PATH.store(path.as_ref().map_or(0, |p| p.as_ptr() as u64), std::sync::atomic::Ordering::SeqCst);
    let mut bs = [0u64; 64];
    bs[152 / 8] = handle_protocol as *const () as u64;
    l.set("test_bs", bs.as_mut_ptr() as u64);
    l.set("image_handle", FAKE_IMAGE);
    l.set("block", block.as_mut_ptr() as u64);
    l.call("test_boot_part");
    FAKE_LOADED.store(0, std::sync::atomic::Ordering::SeqCst);
    FAKE_PATH.store(0, std::sync::atomic::Ordering::SeqCst);
    let b = block.as_ptr() as *const u8;
    let mut guid = [0u8; 16];
    unsafe { std::ptr::copy_nonoverlapping(b.add(824), guid.as_mut_ptr(), 16) };
    (unsafe { std::ptr::read_unaligned(b.add(820) as *const u32) }, guid)
}

#[test]
fn uefi_loader_names_the_partition_it_came_from() {
    let sig: [u8; 16] = core::array::from_fn(|i| 0xA0 + i as u8);
    let end = dp_node(0x7F, 0xFF, &[]);
    // PciRoot, Pci, Sata, then the GPT partition: its signature becomes the boot GUID.
    let mut path = dp_node(2, 1, &[0; 8]);
    path.extend(dp_node(1, 1, &[0; 2]));
    path.extend(dp_node(3, 18, &[0; 6]));
    path.extend(dp_hard_drive(sig, 2));
    path.extend(&end);
    assert_eq!(loader_boot_part(Some(path), FAKE_DEVICE), (2, sig));
    // An MBR partition, as QEMU's fat: drive has, names nothing.
    let mut path = dp_hard_drive(sig, 1);
    path.extend(&end);
    assert_eq!(loader_boot_part(Some(path), FAKE_DEVICE), (0, [0; 16]));
    // A path that ends before any hard drive node, a device without a path and a zero length node name nothing.
    let mut path = dp_node(2, 1, &[0; 8]);
    path.extend(&end);
    path.extend(dp_hard_drive(sig, 2));
    assert_eq!(loader_boot_part(Some(path), FAKE_DEVICE), (0, [0; 16]));
    assert_eq!(loader_boot_part(None, FAKE_DEVICE), (0, [0; 16]));
    assert_eq!(loader_boot_part(Some(vec![2, 1, 0, 0, 4, 1, 42, 0]), FAKE_DEVICE), (0, [0; 16]));
    assert_eq!(loader_boot_part(Some(dp_hard_drive(sig, 2)), 0), (0, [0; 16]));
}

const LOADER_MENU_STUB: &str = "
test_menu:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    mov r15, [rel test_bs]
    sub rsp, 8
    call boot_menu
    add rsp, 8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret
test_bs: dq 0
";

const SFS_GUID: [u8; 16] = [0x22, 0x5B, 0x4E, 0x96, 0x59, 0x64, 0xD2, 0x11, 0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B];
const FAKE_CHILD: u64 = 0x9999;

/// What the fake firmware of the menu tests holds and records.
#[derive(Default)]
struct MenuFw {
    files: Vec<String>,
    keys: Vec<(u32, u16, u16)>,
    stalls: u32,
    clears: u32,
    text: String,
    opened: Vec<String>,
    closes: u32,
    loaded: Vec<Vec<u8>>,
    started: u32,
    pools: Vec<Vec<u8>>,
    freed: u32,
    load_fails: bool,
}

static MENU_FW: std::sync::Mutex<Option<MenuFw>> = std::sync::Mutex::new(None);
static MENU_LOADED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static MENU_SFS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static MENU_PATH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static MENU_FILE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn fw<R>(f: impl FnOnce(&mut MenuFw) -> R) -> R {
    f(MENU_FW.lock().unwrap().as_mut().unwrap())
}

fn utf16_at(p: *const u16) -> String {
    let mut s = String::new();
    let mut i = 0;
    loop {
        let c = unsafe { *p.add(i) };
        if c == 0 {
            return s;
        }
        s.push(char::from_u32(c as u32).unwrap_or('?'));
        i += 1;
    }
}

extern "win64" fn menu_handle_protocol(handle: u64, guid: *const [u8; 16], out: *mut u64) -> u64 {
    let g = unsafe { *guid };
    let ord = std::sync::atomic::Ordering::SeqCst;
    let v = if handle == FAKE_IMAGE && g == LOADED_IMAGE_GUID {
        MENU_LOADED.load(ord)
    } else if handle == FAKE_DEVICE && g == SFS_GUID {
        MENU_SFS.load(ord)
    } else if handle == FAKE_DEVICE && g == DEVICE_PATH_GUID {
        MENU_PATH.load(ord)
    } else {
        0
    };
    if v == 0 {
        return 0x8000000000000003;
    }
    unsafe { *out = v };
    0
}

extern "win64" fn menu_open_volume(_this: u64, root: *mut u64) -> u64 {
    unsafe { *root = MENU_FILE.load(std::sync::atomic::Ordering::SeqCst) };
    0
}

extern "win64" fn menu_file_open(_this: u64, new: *mut u64, name: *const u16, mode: u64, attr: u64) -> u64 {
    let n = utf16_at(name);
    let found = fw(|f| {
        f.opened.push(n.clone());
        mode == 1 && attr == 0 && f.files.contains(&n)
    });
    if !found {
        return 0x800000000000000E;
    }
    unsafe { *new = MENU_FILE.load(std::sync::atomic::Ordering::SeqCst) };
    0
}

extern "win64" fn menu_file_close(_this: u64) -> u64 {
    fw(|f| f.closes += 1);
    0
}

extern "win64" fn menu_read_key(_this: u64, key: *mut [u16; 2]) -> u64 {
    fw(|f| match f.keys.first() {
        Some(&(at, scan, ch)) if f.stalls >= at => {
            f.keys.remove(0);
            unsafe { *key = [scan, ch] };
            0
        }
        _ => 0x8000000000000006,
    })
}

extern "win64" fn menu_output(_this: u64, s: *const u16) -> u64 {
    let t = utf16_at(s);
    fw(|f| f.text.push_str(&t));
    0
}

extern "win64" fn menu_clear(_this: u64) -> u64 {
    fw(|f| {
        f.clears += 1;
        f.text.push_str("<clear>");
    });
    0
}

extern "win64" fn menu_stall(_us: u64) -> u64 {
    fw(|f| f.stalls += 1);
    0
}

extern "win64" fn menu_pool(kind: u64, size: u64, out: *mut u64) -> u64 {
    assert_eq!(kind, 2);
    fw(|f| {
        f.pools.push(vec![0xEE; size as usize]);
        unsafe { *out = f.pools.last().unwrap().as_ptr() as u64 };
    });
    0
}

extern "win64" fn menu_free(_p: u64) -> u64 {
    fw(|f| f.freed += 1);
    0
}

extern "win64" fn menu_load(policy: u64, parent: u64, dp: *const u8, src: u64, size: u64, out: *mut u64) -> u64 {
    assert_eq!((policy & 0xFF, parent, src, size), (0, FAKE_IMAGE, 0, 0));
    let mut bytes = Vec::new();
    let mut at = 0usize;
    loop {
        let len = unsafe { u16::from_le_bytes([*dp.add(at + 2), *dp.add(at + 3)]) } as usize;
        let kind = unsafe { *dp.add(at) };
        for k in 0..len {
            bytes.push(unsafe { *dp.add(at + k) });
        }
        at += len;
        if kind == 0x7F || len < 4 {
            break;
        }
    }
    let fails = fw(|f| {
        f.loaded.push(bytes);
        f.load_fails
    });
    if fails {
        return 0x800000000000000E;
    }
    unsafe { *out = FAKE_CHILD };
    0
}

extern "win64" fn menu_start(child: u64, size: u64, data: u64) -> u64 {
    assert_eq!((child, size, data), (FAKE_CHILD, 0, 0));
    fw(|f| f.started += 1);
    0
}

/// Runs boot_menu with the files on the ESP and the keys, each as (stalls before it arrives, scan code, character); returns the fake firmware's record.
fn loader_menu(files: &[&str], keys: &[(u32, u16, u16)], load_fails: bool) -> MenuFw {
    loader_menu_secs(files, keys, load_fails, None)
}

/// The same with the field after the tag TXBM set to secs, as bootmenu writes it.
fn loader_menu_secs(files: &[&str], keys: &[(u32, u16, u16)], load_fails: bool, secs: Option<u32>) -> MenuFw {
    let _lock = GOP_LOCK.lock().unwrap();
    *MENU_FW.lock().unwrap() = Some(MenuFw {
        files: files.iter().map(|s| s.to_string()).collect(),
        keys: keys.to_vec(),
        load_fails,
        ..Default::default()
    });
    let ord = std::sync::atomic::Ordering::SeqCst;
    let l = Loader::new_with(LOADER_MENU_STUB);
    if let Some(s) = secs {
        unsafe { std::ptr::write_unaligned(l.at("menu_secs") as *mut u32, s) };
    }
    let mut loaded = [0u64; 8];
    loaded[3] = FAKE_DEVICE;
    let sfs: [u64; 2] = [0, menu_open_volume as *const () as u64];
    let file: [u64; 3] = [0, menu_file_open as *const () as u64, menu_file_close as *const () as u64];
    let mut path = dp_node(2, 1, &[0; 8]);
    path.extend(dp_hard_drive([0xAB; 16], 2));
    path.extend(dp_node(0x7F, 0xFF, &[]));
    MENU_LOADED.store(loaded.as_ptr() as u64, ord);
    MENU_SFS.store(sfs.as_ptr() as u64, ord);
    MENU_PATH.store(path.as_ptr() as u64, ord);
    MENU_FILE.store(file.as_ptr() as u64, ord);
    let con_in: [u64; 3] = [0, menu_read_key as *const () as u64, 0];
    let mut con_out = [0u64; 10];
    con_out[1] = menu_output as *const () as u64;
    con_out[6] = menu_clear as *const () as u64;
    let mut st = [0u64; 16];
    st[6] = con_in.as_ptr() as u64;
    st[8] = con_out.as_ptr() as u64;
    let mut bs = [0u64; 64];
    bs[64 / 8] = menu_pool as *const () as u64;
    bs[72 / 8] = menu_free as *const () as u64;
    bs[152 / 8] = menu_handle_protocol as *const () as u64;
    bs[200 / 8] = menu_load as *const () as u64;
    bs[208 / 8] = menu_start as *const () as u64;
    bs[248 / 8] = menu_stall as *const () as u64;
    l.set("test_bs", bs.as_mut_ptr() as u64);
    l.set("image_handle", FAKE_IMAGE);
    l.set("system_table", st.as_ptr() as u64);
    l.set("con_out", con_out.as_ptr() as u64);
    l.call("test_menu");
    MENU_FW.lock().unwrap().take().unwrap()
}

/// The device path a chained loader gets: the ESP's nodes, the file node with the path in UTF-16 and the end.
fn chained_path(file: &str) -> Vec<u8> {
    let mut p = dp_node(2, 1, &[0; 8]);
    p.extend(dp_hard_drive([0xAB; 16], 2));
    let mut name: Vec<u8> = file.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    name.extend([0, 0]);
    p.extend(dp_node(4, 4, &name));
    p.extend(dp_node(0x7F, 0xFF, &[]));
    p
}

const WINDOWS: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";
const DEBIAN: &str = "\\EFI\\debian\\grubx64.efi";

#[test]
fn uefi_loader_offers_the_other_systems() {
    // An ESP with TamXOs alone shows no menu and waits for nothing.
    let f = loader_menu(&[], &[], false);
    assert_eq!((f.clears, f.stalls, f.loaded.len()), (0, 0, 0));
    assert_eq!(f.opened, vec![WINDOWS, DEBIAN, "\\EFI\\ubuntu\\grubx64.efi", "\\EFI\\fedora\\grubx64.efi"]);
    assert_eq!(f.closes, 1);
    // With Windows and Debian beside it the menu counts down 5 s and starts TamXOs.
    let f = loader_menu(&[WINDOWS, DEBIAN], &[], false);
    assert_eq!((f.stalls, f.loaded.len()), (499, 0));
    assert!(f.text.contains("TamXOs boot menu\r\n\r\n > 1  TamXOs\r\n   2  Windows\r\n   3  Debian\r\n\r\nTamXOs starts in 5 s"), "{}", f.text);
    assert!(f.text.contains("TamXOs starts in 1 s"));
    assert_eq!(f.closes, 3);
    // The seconds bootmenu wrote count down with two digits; 0 and more than 60 fall back to 5.
    let f = loader_menu_secs(&[WINDOWS], &[], false, Some(12));
    assert_eq!(f.stalls, 1199);
    assert!(f.text.contains("TamXOs starts in 12 s") && f.text.contains("TamXOs starts in 10 s") && f.text.contains("TamXOs starts in 9 s"), "{}", f.text);
    assert_eq!(loader_menu_secs(&[WINDOWS], &[], false, Some(1)).stalls, 99);
    assert_eq!(loader_menu_secs(&[WINDOWS], &[], false, Some(0)).stalls, 499);
    assert_eq!(loader_menu_secs(&[WINDOWS], &[], false, Some(61)).stalls, 499);
    // Down and Enter start Windows from the ESP's device; when it returns, the menu waits without a countdown until 1.
    let f = loader_menu(&[WINDOWS, DEBIAN], &[(5, 2, 0), (5, 0, 13), (20, 0, '1' as u16)], false);
    assert_eq!(f.loaded, vec![chained_path(WINDOWS)]);
    assert_eq!((f.started, f.freed, f.pools.len()), (1, 1, 1));
    assert!(f.text.contains(" > 2  Windows"));
    assert!(f.text.ends_with("Arrows, a digit or Enter choose\r\n"), "{}", f.text);
    // A digit starts its entry at once; one past the list and keys without meaning change nothing.
    let f = loader_menu(&[DEBIAN], &[(1, 0, '7' as u16), (2, 23, 0), (3, 1, 0), (4, 0, '2' as u16), (9, 0, '1' as u16)], false);
    assert_eq!(f.loaded, vec![chained_path(DEBIAN)]);
    assert!(f.text.contains("   2  Debian"));
    // A loader that does not load says so and leaves the menu.
    let f = loader_menu(&[WINDOWS], &[(1, 0, '2' as u16), (300, 0, '1' as u16)], true);
    assert_eq!((f.loaded.len(), f.started, f.freed), (1, 0, 1));
    assert!(f.text.contains("TamXOs loader: that system did not start"));
}
