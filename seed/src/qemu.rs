//! Runs generated AArch64 code in QEMU's `virt` machine for `tamxlc run --target aarch64` (ADR 0130).

use crate::lang::codegen::Output;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Where the harness starts, after the 1 MiB QEMU gives the device tree; its vectors and page table follow it.
const STUB: u64 = 0x4010_0000;
/// The program's load address, the start of `[sys_low, sys_high)`.
pub const PROG: u64 = 0x4020_0000;
/// The end of the 2 GiB of RAM the harness maps.
const RAM_END: u64 = 0xC000_0000;
/// The program's stack follows its bss, as the stack of `run` lies in the run buffer.
const STACK_SIZE: u64 = 8 << 20;
/// A run that takes longer is stopped.
const TIMEOUT: Duration = Duration::from_secs(600);

/// The harness: turns on the FPU, the MMU (device memory below 1 GiB, normal memory from 1 to 3 GiB) and the caches, fills the program's slots, calls its entry on its own stack and prints the result on the UART; `sys_trap`, `sys_index` and every exception print what happened. PSCI's SYSTEM_OFF ends QEMU.
fn stub_source(stack_top: u64, patches: &[(u64, u64)]) -> String {
    let mut s = String::from(
        "start:
    mov x0, #0x300000
    msr cpacr_el1, x0
    isb
    adr x0, vectors
    msr vbar_el1, x0
    ldr x0, mair
    msr mair_el1, x0
    ldr x0, tcr
    msr tcr_el1, x0
    adr x0, table
    msr ttbr0_el1, x0
    isb
    mrs x0, sctlr_el1
    ldr x1, sctlr_on
    orr x0, x0, x1
    ldr x1, sctlr_off
    bic x0, x0, x1
    msr sctlr_el1, x0
    isb
    adr x1, patches
.patch:
    ldr x2, [x1], #8
    cbz x2, .go
    ldr x3, [x1], #8
    str x3, [x2]
    b .patch
.go:
    ldr x0, stack_top
    mov sp, x0
    ldr x16, entry
    blr x16
    mov x19, x0
    mov x0, #0x52
    bl putc
    mov x0, x19
    bl hex
    mov x0, #10
    bl putc
    b off
putc:
    ldr x9, uart
    strb w0, [x9]
    ret
hex:
    mov x10, x30
    mov x11, x0
    mov x12, #60
.digit:
    lsr x0, x11, x12
    and x0, x0, #15
    cmp x0, #10
    b.lo .num
    add x0, x0, #0x57
    b .put
.num:
    add x0, x0, #0x30
.put:
    bl putc
    subs x12, x12, #4
    b.pl .digit
    mov x30, x10
    ret
space:
    mov x13, x30
    mov x0, #0x20
    bl putc
    mov x30, x13
    ret
services:
    mov x0, #0
    ret
trap:
    mov x0, #0x54
    bl putc
    mov x0, #10
    bl putc
    b off
index:
    mov x20, sp
    mov x0, #0x49
    bl putc
    ldr x0, [x20]
    bl hex
    bl space
    ldr x0, [x20, #16]
    bl hex
    bl space
    ldr x0, [x20, #32]
    bl hex
    bl space
    ldr x0, [x20, #48]
    bl hex
    mov x0, #10
    bl putc
    b off
fault:
    mov x0, #0x45
    bl putc
    mrs x0, esr_el1
    bl hex
    bl space
    mrs x0, elr_el1
    bl hex
    bl space
    mrs x0, far_el1
    bl hex
    mov x0, #10
    bl putc
off:
    ldr x0, psci_off
    hvc #0
.hang:
    wfi
    b .hang
    align 8
mair: dq 0xFF00
tcr: dq 0x100803519
sctlr_on: dq 0x100D
sctlr_off: dq 0x80002
uart: dq 0x09000000
psci_off: dq 0x84000008
",
    );
    s.push_str(&format!("stack_top: dq {:#x}\nentry: dq {:#x}\npatches:\n", stack_top, PROG));
    for (addr, value) in patches {
        s.push_str(&format!("    dq {:#x}, {:#x}\n", addr, value));
    }
    s.push_str("    dq 0\n    align 2048\nvectors:\n");
    for _ in 0..16 {
        s.push_str("    b fault\n    align 128\n");
    }
    s.push_str("    align 4096\ntable:\n    dq 0x401\n    dq 0x40000705\n    dq 0x80000705\n");
    s
}

/// The QEMU for AArch64: `TAMXLC_QEMU`, else `qemu-system-aarch64` on the path, else the Windows installer's folder.
fn qemu_path() -> PathBuf {
    if let Ok(p) = std::env::var("TAMXLC_QEMU") {
        return PathBuf::from(p);
    }
    let name = if cfg!(windows) { "qemu-system-aarch64.exe" } else { "qemu-system-aarch64" };
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let p = dir.join(name);
            if p.is_file() {
                return p;
            }
        }
    }
    let installed = PathBuf::from(r"C:\Program Files\qemu").join(name);
    if cfg!(windows) && installed.is_file() {
        return installed;
    }
    PathBuf::from(name)
}

/// The name of the procedure that holds a program offset, for fault reports.
fn proc_at(out: &Output, off: u64) -> String {
    if off >= out.text_size as u64 {
        return format!("{:#x}", off);
    }
    match out.symbols.iter().filter(|(_, v)| *v <= off).max_by_key(|(_, v)| *v) {
        Some((name, v)) => format!("{}+{:#x}", name, off - v),
        None => format!("{:#x}", off),
    }
}

/// A string blob at a program address: its length word and its bytes.
fn blob_text(out: &Output, addr: u64) -> String {
    let off = addr.wrapping_sub(PROG) as usize;
    if off + 8 > out.blob.len() {
        return format!("{:#x}", addr);
    }
    let len = u64::from_le_bytes(out.blob[off..off + 8].try_into().unwrap()) as usize;
    let end = (off + 8 + len.min(256)).min(out.blob.len());
    String::from_utf8_lossy(&out.blob[off + 8..end]).into_owned()
}

fn hex_words(line: &str) -> Vec<u64> {
    line.split(' ').filter_map(|w| u64::from_str_radix(w, 16).ok()).collect()
}

/// Runs the program, generated for `PROG`, and returns kmain's result.
pub fn run(out: &Output) -> Result<u64, String> {
    let end = PROG + out.blob.len() as u64 + out.bss_size;
    let stack_top = (end + 15) / 16 * 16 + STACK_SIZE;
    if stack_top > RAM_END {
        return Err(format!("the program needs {} MiB, more than the harness maps", (stack_top - PROG) >> 20));
    }
    let slot = |name: &str| out.symbols.iter().find(|(n, _)| n == name).map(|(_, v)| PROG + v);
    let a = crate::asm::assemble_a64(&stub_source(stack_top, &[]), "qemu harness", STUB as i64, &|_| false)?;
    let label = |name: &str| -> Result<u64, String> {
        a.symbols.iter().find(|(n, _)| n == name).map(|(_, v)| *v as u64).ok_or(format!("internal error: no {} in the harness", name))
    };
    let mut patches = Vec::new();
    for (name, value) in [
        ("sys_services", label("services")?),
        ("sys_call", label("services")?),
        ("sys_trap", label("trap")?),
        ("sys_index", label("index")?),
        ("sys_low", PROG),
        ("sys_high", stack_top),
    ] {
        if let Some(addr) = slot(name) {
            patches.push((addr, value));
        }
    }
    let stub = crate::asm::assemble_a64(&stub_source(stack_top, &patches), "qemu harness", STUB as i64, &|_| false)?;
    let dir = std::env::temp_dir().join(format!("tamxlc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    let (stub_file, prog_file, out_file) = (dir.join("stub.bin"), dir.join("prog.bin"), dir.join("serial.txt"));
    let write = |p: &PathBuf, b: &[u8]| std::fs::write(p, b).map_err(|e| format!("cannot write {}: {}", p.display(), e));
    write(&stub_file, &stub.bytes)?;
    write(&prog_file, &out.blob)?;
    write(&out_file, b"")?;
    let qemu = qemu_path();
    let mut child = Command::new(&qemu)
        .args(["-M", "virt", "-cpu", "cortex-a72", "-m", "2048", "-nodefaults", "-display", "none"])
        .arg("-serial")
        .arg(format!("file:{}", out_file.display()))
        .arg("-device")
        .arg(format!("loader,file={},addr={:#x},cpu-num=0", stub_file.display(), STUB))
        .arg("-device")
        .arg(format!("loader,file={},addr={:#x}", prog_file.display(), PROG))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start {}: {} (set TAMXLC_QEMU)", qemu.display(), e))?;
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("the program ran longer than {} s in QEMU", TIMEOUT.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let serial = std::fs::read_to_string(&out_file).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    for line in serial.lines() {
        let (kind, rest) = line.split_at(line.len().min(1));
        let v = hex_words(rest);
        match (kind, v.as_slice()) {
            ("R", [r]) => return Ok(*r),
            ("T", _) => return Err("fault: sandbox check failed".to_string()),
            ("I", [file, line, len, index]) => {
                return Err(format!("fault: index {} out of range {} at {}:{}", *index as i64, len, blob_text(out, *file), line));
            }
            ("E", [esr, elr, far]) => {
                let class = esr >> 26;
                let at = proc_at(out, elr.wrapping_sub(PROG));
                if class == 0x3C && esr & 0xFFFF == 0xD1 {
                    return Err(format!("fault: division by zero in {}", at));
                }
                return Err(format!("fault: exception class {:#x} (esr {:#x}) in {}, address {:#x}", class, esr, at, far));
            }
            _ => {}
        }
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut e, &mut err);
    }
    Err(format!("QEMU ended ({}) without a result: {}{}", status, serial.trim(), err.trim()))
}
