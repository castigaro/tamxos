//! The wasm32 target (ADR 0158): the module's interface, its memory's layout and what the checker refuses; programs run under scripts/wasm/run.mjs.

use std::path::Path;

use super::codegen::{WasmOutput, generate_wasm};
use super::parse_source;
use super::sema::check_for;
use crate::target::Target;

fn wasm(src: &str, sandbox: bool) -> WasmOutput {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    let c = check_for(&prog, Path::new("."), false, sandbox, Target::Wasm32).unwrap_or_else(|e| panic!("{}", e));
    generate_wasm(&c, 65536, sandbox).unwrap_or_else(|e| panic!("{}", e))
}

fn refused(src: &str, restricted: bool) -> String {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    check_for(&prog, Path::new("."), false, restricted, Target::Wasm32).err().unwrap_or_default()
}

fn uleb(b: &[u8], i: &mut usize) -> u64 {
    let (mut v, mut shift) = (0u64, 0);
    loop {
        let byte = b[*i];
        *i += 1;
        v |= ((byte & 0x7F) as u64) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            return v;
        }
    }
}

fn sleb(b: &[u8], i: &mut usize) -> i64 {
    let (mut v, mut shift) = (0i64, 0);
    loop {
        let byte = b[*i];
        *i += 1;
        v |= ((byte & 0x7F) as i64) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            if shift < 64 && byte & 0x40 != 0 {
                v |= -1 << shift;
            }
            return v;
        }
    }
}

fn text(b: &[u8], i: &mut usize) -> String {
    let n = uleb(b, i) as usize;
    let s = String::from_utf8(b[*i..*i + n].to_vec()).unwrap();
    *i += n;
    s
}

/// The sections of a module by id, after checking the header.
fn sections(m: &[u8]) -> Vec<(u8, Vec<u8>)> {
    assert_eq!(&m[0..8], b"\0asm\x01\0\0\0");
    let mut out = Vec::new();
    let mut i = 8;
    while i < m.len() {
        let id = m[i];
        i += 1;
        let n = uleb(m, &mut i) as usize;
        out.push((id, m[i..i + n].to_vec()));
        i += n;
    }
    out
}

fn section(m: &[u8], id: u8) -> Vec<u8> {
    sections(m).into_iter().find(|(s, _)| *s == id).map(|(_, b)| b).unwrap_or_else(|| panic!("no section {}", id))
}

/// The function types as parameter and result bytes.
fn types(m: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let s = section(m, 1);
    let mut i = 0;
    (0..uleb(&s, &mut i))
        .map(|_| {
            assert_eq!(s[i], 0x60);
            i += 1;
            let np = uleb(&s, &mut i) as usize;
            let p = s[i..i + np].to_vec();
            i += np;
            let nr = uleb(&s, &mut i) as usize;
            let r = s[i..i + nr].to_vec();
            i += nr;
            (p, r)
        })
        .collect()
}

const PROGRAM: &str = "static a: [u64; 4]
static f: proc() -> u64 = two
static s: str = \"abc\"
proc one() -> u64
    return 1
end
proc two() -> u64
    return 2
end
proc kmain(u: u64) -> u64 in boot
    a[1] <- f()
    return a[1] + s.len
end
";

#[test]
fn the_module_has_the_interface_of_the_runtime() {
    let out = wasm(PROGRAM, false);
    let m = &out.module;
    let ty = types(m);
    let imports = section(m, 2);
    let mut i = 0;
    let mut seen = Vec::new();
    for _ in 0..uleb(&imports, &mut i) {
        let module = text(&imports, &mut i);
        let name = text(&imports, &mut i);
        assert_eq!(imports[i], 0, "a function");
        i += 1;
        let t = &ty[uleb(&imports, &mut i) as usize];
        seen.push((format!("{}.{}", module, name), t.0.clone(), t.1.clone()));
    }
    assert_eq!(
        seen,
        vec![
            ("tamx.call".to_string(), vec![0x7E; 4], vec![0x7E]),
            ("tamx.write".to_string(), vec![0x7E; 2], vec![]),
            ("tamx.fault".to_string(), vec![0x7E; 2], vec![]),
        ]
    );
    let exports = section(m, 7);
    let mut i = 0;
    let mut names = Vec::new();
    for _ in 0..uleb(&exports, &mut i) {
        let n = text(&exports, &mut i);
        names.push((n, exports[i]));
        i += 1;
        uleb(&exports, &mut i);
    }
    assert_eq!(names, vec![("memory".to_string(), 2), ("kmain".to_string(), 0), ("heap_base".to_string(), 3)]);
    let heap_base = out.layout.blob.len() as u64 + out.layout.bss_size;
    let globals = section(m, 6);
    let mut i = 0;
    assert_eq!(uleb(&globals, &mut i), 2);
    assert_eq!((globals[i], globals[i + 1], globals[i + 2]), (0x7F, 1, 0x41), "the stack pointer, a mutable i32");
    i += 3;
    assert_eq!(sleb(&globals, &mut i) as u64, heap_base, "the stack starts below heap_base");
    i += 1;
    assert_eq!((globals[i], globals[i + 1], globals[i + 2]), (0x7F, 0, 0x41), "heap_base, a constant i32");
    i += 3;
    assert_eq!(sleb(&globals, &mut i) as u32 as u64, heap_base);
    let memory = section(m, 5);
    let mut i = 0;
    assert_eq!((uleb(&memory, &mut i), memory[i]), (1, 0x01), "one memory, not shared, with a maximum");
    i += 1;
    assert_eq!(uleb(&memory, &mut i), heap_base.div_ceil(65536));
    assert_eq!(uleb(&memory, &mut i), 16384);
    let data = section(m, 11);
    let mut i = 0;
    for _ in 0..uleb(&data, &mut i) {
        assert_eq!((data[i], data[i + 1]), (0, 0x41));
        i += 2;
        let at = sleb(&data, &mut i) as u64;
        assert!(at >= 65536, "data at {:#x} lies in the guard", at);
        i += 1;
        let n = uleb(&data, &mut i) as usize;
        assert_eq!(&data[i..i + n], &out.layout.blob[at as usize..at as usize + n]);
        i += n;
    }
}

#[test]
fn statics_lie_above_the_guard_and_procedures_are_slots_of_the_table() {
    let out = wasm(PROGRAM, false);
    let l = &out.layout;
    assert!(l.blob[..65536].iter().all(|b| *b == 0), "the guard holds nothing");
    let word = |at: u64| u64::from_le_bytes(l.blob[at as usize..at as usize + 8].try_into().unwrap());
    assert!(l.static_offsets.iter().all(|o| *o >= 65536));
    // The statics a, f and s are the first; one and two are procedures 0 and 1, slots 1 and 2.
    assert_eq!(word(l.static_offsets[1]), 2, "f holds the slot of two");
    let s = word(l.static_offsets[2]);
    assert!(l.blob_offsets.contains(&s), "s points at its blob");
    assert_eq!(word(s), 3);
    assert_eq!(&l.blob[s as usize + 8..s as usize + 11], b"abc");
    let table = section(&out.module, 4);
    assert_eq!(table, vec![1, 0x70, 0x01, 4, 4], "procedures one, two and kmain after the empty slot 0");
    let restricted = wasm(PROGRAM, true);
    assert!(restricted.module.len() > out.module.len(), "the sandbox checks add code");
}

#[test]
fn the_checker_refuses_what_wasm32_cannot_have() {
    let cases = [
        ("static p: mmio@u32 = 0\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n", "test.tmxl:1: mmio@ is not available on wasm32"),
        ("static p: phys@u8 = 0\n", "test.tmxl:1: phys@ is not available on wasm32"),
        ("static p: port@u8 = 0x60\n", "test.tmxl:1: port@ is x86-64 only; this build targets wasm32"),
        ("asm proc f()\n    ret\nend\n", "test.tmxl:1: asm procedures are not available on wasm32"),
        ("proc kmain(u: u64) in boot\n    cpu.hlt()\nend\n", "test.tmxl:2: cpu.hlt is not available on wasm32"),
        ("proc kmain(u: u64) in boot\n    cpu.sti()\nend\n", "test.tmxl:2: cpu.sti is not available on wasm32"),
        ("proc kmain(u: u64) -> u64 in boot\n    return cpu.rdtsc()\nend\n", "test.tmxl:2: cpu.rdtsc is x86-64 only; this build targets wasm32"),
        ("proc kmain(u: u64) -> u64 in boot\n    return float.flags()\nend\n", "test.tmxl:2: float.flags is not available on wasm32"),
        ("proc kmain(u: u64) in boot\n    float.clear_flags()\nend\n", "test.tmxl:2: float.clear_flags is not available on wasm32"),
        (
            "record R\n    b: u8\n    w: u64\nend\nstatic r: R\nproc kmain(u: u64) -> u64 in boot\n    return atomic.load(&r.w)\nend\n",
            "test.tmxl:7: atomic.load needs an 8-byte aligned word on wasm32; this one lies at byte 1 of its record",
        ),
    ];
    for (src, want) in cases {
        assert_eq!(refused(src, false), want, "{:?}", src);
    }
    assert_eq!(refused("static p: mmio@u32 = 0\n", true), "test.tmxl:1: port@, mmio@ and phys@ are not allowed in a run program", "the restricted mode reports first");
    let accepted = "static w: u64 shared\nproc kmain(u: u64) -> u64 in boot\n    cpu.pause()\n    float.set_rounding(0)\n    return atomic.add(&w, 1) + float.rounding()\nend\n";
    assert_eq!(refused(accepted, true), "");
}

#[test]
fn x86_and_aarch64_keep_their_messages() {
    let mut id = 0;
    let prog = parse_source("proc kmain(u: u64) in boot\n    cpu.hlt()\nend\n", "test.tmxl", &mut id).unwrap();
    for t in [Target::X86_64, Target::Aarch64] {
        assert!(check_for(&prog, Path::new("."), false, false, t).is_ok());
    }
    let prog = parse_source("record R\n    b: u8\n    w: u64\nend\nstatic r: R\nproc kmain(u: u64) -> u64 in boot\n    return atomic.load(&r.w)\nend\n", "test.tmxl", &mut id).unwrap();
    assert!(check_for(&prog, Path::new("."), false, false, Target::X86_64).is_ok());
    assert_eq!(
        check_for(&prog, Path::new("."), false, false, Target::Aarch64).err().as_deref(),
        Some("test.tmxl:7: atomic.load needs an 8-byte aligned word on aarch64; this one lies at byte 1 of its record")
    );
}
