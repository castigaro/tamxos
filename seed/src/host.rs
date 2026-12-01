//! In-process execution of generated code for end-to-end tests on Windows and Linux.

use crate::lang::codegen::Output;

#[cfg(windows)]
pub(crate) mod sys {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualAlloc(addr: *mut c_void, size: usize, alloc_type: u32, protect: u32) -> *mut c_void;
        fn VirtualFree(addr: *mut c_void, size: usize, free_type: u32) -> i32;
    }

    pub unsafe fn alloc_exec(size: usize) -> *mut u8 {
        unsafe { VirtualAlloc(std::ptr::null_mut(), size, 0x3000, 0x40) as *mut u8 }
    }

    pub unsafe fn free_exec(p: *mut u8, _size: usize) {
        unsafe {
            VirtualFree(p as *mut c_void, 0, 0x8000);
        }
    }
}

#[cfg(unix)]
pub(crate) mod sys {
    use std::ffi::c_void;

    unsafe extern "C" {
        fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut c_void;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
    }

    pub unsafe fn alloc_exec(size: usize) -> *mut u8 {
        let p = unsafe { mmap(std::ptr::null_mut(), size, 7, 0x22, -1, 0) };
        if p as isize == -1 { std::ptr::null_mut() } else { p as *mut u8 }
    }

    pub unsafe fn free_exec(p: *mut u8, size: usize) {
        unsafe {
            munmap(p as *mut c_void, size);
        }
    }
}

/// `xor eax, eax; ret`: the host's `sys_services`, which discards the output and returns 0.
const DISCARD_THUNK: [u8; 3] = [0x31, 0xC0, 0xC3];

/// `ud2`: the host's `sys_trap`; the harness cannot unwind, so a failed sandbox check ends the process.
const TRAP_THUNK: [u8; 2] = [0x0F, 0x0B];

/// Saves the host's callee-saved registers and its stack pointer in memory, calls the entry on the program's own stack, and restores both; a failed index check comes back through the same restore.
const STACK_THUNK: [u8; 73] = [
    0x53, 0x55, 0x57, 0x56, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push rbx, rbp, rdi, rsi, r12-r15
    0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0x48, 0x89, 0x20, // mov rax, save; mov [rax], rsp
    0x48, 0xBC, 0, 0, 0, 0, 0, 0, 0, 0, // mov rsp, top
    0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xD0, // mov rax, entry; call rax
    0x48, 0xB9, 0, 0, 0, 0, 0, 0, 0, 0, 0x48, 0x8B, 0x21, // mov rcx, save; mov rsp, [rcx]
    0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, 0x5E, 0x5F, 0x5D, 0x5B, 0xC3, // pop r15-r12, rsi, rdi, rbp, rbx; ret
];
const SAVE_FIELD: usize = 14;
const STACK_TOP_FIELD: usize = 27;
const ENTRY_FIELD: usize = 37;
const SAVE_FIELD_2: usize = 49;

/// The host's `sys_index`: copies the file, line, length and index the failed check pushed into the fault record, marks it, and leaves through the stack thunk's restore.
const INDEX_THUNK: [u8; 79] = [
    0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, // mov rax, fault
    0x48, 0x8B, 0x4C, 0x24, 0x08, 0x48, 0x89, 0x08, // file
    0x48, 0x8B, 0x4C, 0x24, 0x10, 0x48, 0x89, 0x48, 0x08, // line
    0x48, 0x8B, 0x4C, 0x24, 0x18, 0x48, 0x89, 0x48, 0x10, // length
    0x48, 0x8B, 0x4C, 0x24, 0x20, 0x48, 0x89, 0x48, 0x18, // index
    0x48, 0xC7, 0x40, 0x20, 0x01, 0x00, 0x00, 0x00, // mark
    0x48, 0xB9, 0, 0, 0, 0, 0, 0, 0, 0, 0x48, 0x8B, 0x21, // mov rcx, save; mov rsp, [rcx]
    0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, 0x5E, 0x5F, 0x5D, 0x5B, 0xC3, // pop r15-r12, rsi, rdi, rbp, rbx; ret
];
const INDEX_FAULT_FIELD: usize = 2;
const INDEX_SAVE_FIELD: usize = 55;

/// An FXSAVE area, which must be 16-byte aligned.
#[repr(C, align(16))]
struct FxArea([u8; 512]);

#[target_feature(enable = "fxsr")]
unsafe fn fx_save(p: *mut u8) {
    unsafe { std::arch::x86_64::_fxsave(p) }
}

#[target_feature(enable = "fxsr")]
unsafe fn fx_restore(p: *const u8) {
    unsafe { std::arch::x86_64::_fxrstor(p) }
}

/// The program's stack ends the mapping, so it lies inside `[sys_low, sys_high)` as the stack of `run` lies in the run buffer.
const STACK_SIZE: usize = 8 << 20;

/// Copies the blob into executable memory, applies absolute relocations, fills the built-in slots and calls the host entry stub on its own stack.
pub fn run(out: &Output) -> Result<u64, String> {
    let thunk = out.blob.len() + out.bss_size as usize;
    let trap = thunk + DISCARD_THUNK.len();
    let call = thunk + 16;
    let index = thunk + 128;
    let save = thunk + 256;
    let fault = thunk + 264;
    let size = thunk + 4096 + STACK_SIZE;
    unsafe {
        let base = sys::alloc_exec(size);
        if base.is_null() {
            return Err("cannot allocate executable memory".to_string());
        }
        let addr = |off: usize| base as u64 + off as u64;
        std::ptr::copy_nonoverlapping(out.blob.as_ptr(), base, out.blob.len());
        for (pos, target) in &out.abs_relocs {
            let value = base as u64 + *target;
            std::ptr::write_unaligned(base.add(*pos) as *mut u64, value);
        }
        std::ptr::copy_nonoverlapping(DISCARD_THUNK.as_ptr(), base.add(thunk), DISCARD_THUNK.len());
        std::ptr::copy_nonoverlapping(TRAP_THUNK.as_ptr(), base.add(trap), TRAP_THUNK.len());
        std::ptr::copy_nonoverlapping(STACK_THUNK.as_ptr(), base.add(call), STACK_THUNK.len());
        std::ptr::write_unaligned(base.add(call + SAVE_FIELD) as *mut u64, addr(save));
        std::ptr::write_unaligned(base.add(call + STACK_TOP_FIELD) as *mut u64, addr(size) & !15);
        std::ptr::write_unaligned(base.add(call + ENTRY_FIELD) as *mut u64, addr(0));
        std::ptr::write_unaligned(base.add(call + SAVE_FIELD_2) as *mut u64, addr(save));
        std::ptr::copy_nonoverlapping(INDEX_THUNK.as_ptr(), base.add(index), INDEX_THUNK.len());
        std::ptr::write_unaligned(base.add(index + INDEX_FAULT_FIELD) as *mut u64, addr(fault));
        std::ptr::write_unaligned(base.add(index + INDEX_SAVE_FIELD) as *mut u64, addr(save));
        std::ptr::write_bytes(base.add(fault), 0, 40);
        for (name, value) in [("sys_services", addr(thunk)), ("sys_low", addr(0)), ("sys_high", addr(size)), ("sys_trap", addr(trap)), ("sys_call", addr(thunk)), ("sys_index", addr(index))] {
            if let Some((_, slot)) = out.symbols.iter().find(|(n, _)| n == name) {
                std::ptr::write_unaligned(base.add(*slot as usize) as *mut u64, value);
            }
        }
        let entry: extern "C" fn() -> u64 = std::mem::transmute(base.add(call));
        // The program may change MXCSR and the xmm registers that the host's ABI keeps (ADR 0111), so the host's state is saved around the call.
        let mut fx = FxArea([0; 512]);
        fx_save(fx.0.as_mut_ptr());
        let result = entry();
        fx_restore(fx.0.as_ptr());
        let read = |off: usize| std::ptr::read_unaligned(base.add(fault + off) as *const u64);
        let failed = if read(32) != 0 {
            let file = read(0) as *const u8;
            let len = std::ptr::read_unaligned(file as *const u64) as usize;
            let name = String::from_utf8_lossy(std::slice::from_raw_parts(file.add(8), len.min(256))).into_owned();
            Some(format!("fault: index {} out of range {} at {}:{}", read(24) as i64, read(16), name, read(8)))
        } else {
            None
        };
        sys::free_exec(base, size);
        match failed {
            Some(msg) => Err(msg),
            None => Ok(result),
        }
    }
}
