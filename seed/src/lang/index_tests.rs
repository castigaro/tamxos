//! Index checks (ADR 0057): what the checker proves in range, the checks it leaves to the code, and how a failed one ends a program.

use super::codegen::{EntryKind, generate};
use super::parse_source;
use super::sema::{Checked, check, check_with};
use crate::host;
use std::path::Path;

fn checked(src: &str) -> Checked {
    let mut id = 0;
    let prog = parse_source(src, "dir/test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    check(&prog, Path::new(".")).unwrap_or_else(|e| panic!("{}", e))
}

fn run(src: &str) -> Result<u64, String> {
    let c = checked(src);
    let out = generate(&c, 0, 0, EntryKind::Host, false).unwrap_or_else(|e| panic!("{}", e));
    host::run(&out)
}

/// The number of index checks left in `body`, a procedure body over `static a : [u8; 16]`.
fn checks_in(body: &str) -> (usize, usize) {
    let src = format!(
        "static a : [u8; 16]\nstatic big : [u8; 256]\nstatic wide : [u16; 70000]\nconst N: u64 = 16\nproc f(i: u64, b: u8, w: u16, s: i64) -> u64\n{}    return 0\nend\nproc kmain(u: u64) -> u64 in boot\n    return f(0, 0, 0, 0)\nend\n",
        body
    );
    let c = checked(&src);
    (c.index_checks.len(), c.index_proven)
}

#[test]
fn the_checker_proves_constants_loops_types_masks_and_remainders() {
    // A constant index is checked when compiling; it needs neither a proof nor a check.
    assert_eq!(checks_in("    a[3] <- 1\n"), (0, 0));
    // A for counter over the array's range or a smaller one.
    assert_eq!(checks_in("    for k in 0 .. 16 do a[k] <- 1 end\n"), (0, 1));
    assert_eq!(checks_in("    for k in 2 .. N do a[k] <- 1 end\n"), (0, 1));
    assert_eq!(checks_in("    for k in 0 .. 10 do a[k] <- 1 end\n"), (0, 1));
    // Past the length, to a variable end, or from a signed start that may be negative: checked.
    assert_eq!(checks_in("    for k in 0 .. 17 do a[k] <- 1 end\n"), (1, 0));
    assert_eq!(checks_in("    for k in 0 .. i do a[k] <- 1 end\n"), (1, 0));
    assert_eq!(checks_in("    for k in s .. 16 do a[k] <- 1 end\n"), (1, 0));
    assert_eq!(checks_in("    var t: i64 = 0\n    for k in t .. 16 do a[k] <- 1 end\n"), (1, 0));
    // The counter keeps its bound only inside its own loop's body, not an expression of it.
    assert_eq!(checks_in("    for k in 0 .. 16 do a[k + 1] <- 1 end\n"), (1, 0));
    // A type whose largest value is below the length.
    assert_eq!(checks_in("    big[b] <- 1\n"), (0, 1));
    assert_eq!(checks_in("    a[b] <- 1\n"), (1, 0));
    assert_eq!(checks_in("    wide[w] <- 1\n"), (0, 1));
    // A mask or a remainder by a constant.
    assert_eq!(checks_in("    a[i & 15] <- 1\n    a[15 & i] <- 1\n    a[i % 16] <- 1\n"), (0, 3));
    assert_eq!(checks_in("    a[i & 16] <- 1\n    a[i % 17] <- 1\n    a[s & 15] <- 1\n"), (3, 0));
    // Everything else.
    assert_eq!(checks_in("    a[i] <- 1\n    x = a[i]\n    p = &a[i]\n"), (3, 0));
}

#[test]
fn a_failed_check_names_the_index_the_length_and_the_place() {
    let src = "static a : [u64; 4]\nproc get(i: u64) -> u64\n    return a[i]\nend\nproc kmain(u: u64) -> u64 in boot\n    x = get(3)\n    return get(x + 4)\nend\n";
    assert_eq!(run(src), Err("fault: index 4 out of range 4 at test.tmxl:3".to_string()));
    // A negative index is a large unsigned one.
    let neg = "static a : [u8; 4]\nproc kmain(u: u64) -> u64 in boot\n    var i: i64 = -2\n    return a[i] as u64\nend\n";
    assert_eq!(run(neg), Err(format!("fault: index {} out of range 4 at test.tmxl:4", -2i64)));
    // In range, and the end of the array as an address, run on.
    let ok = "static a : [u64; 4]\nproc kmain(u: u64) -> u64 in boot\n    var i: u64 = 3\n    a[i] <- 9\n    i <- 4\n    p = &a[i]\n    q = &a[0]\n    return a[3] + trust u64 p - trust u64 q\nend\n";
    assert_eq!(run(ok), Ok(9 + 32));
    let past = "static a : [u64; 4]\nproc kmain(u: u64) -> u64 in boot\n    var i: u64 = 5\n    p = &a[i]\n    return 0\nend\n";
    assert_eq!(run(past), Err("fault: index 5 out of range 4 at test.tmxl:4".to_string()));
    // A record's array behind a pointer is checked against its own length.
    let rec = "record R\n    v : [u32; 3]\nend\nstatic r : R\nproc kmain(u: u64) -> u64 in boot\n    p = &r\n    var i: u64 = 3\n    return p.v[i] as u64\nend\n";
    assert_eq!(run(rec), Err("fault: index 3 out of range 3 at test.tmxl:8".to_string()));
}

#[test]
fn pointers_and_open_arrays_have_no_bound() {
    let src = "static a : [u64; 4]\nproc kmain(u: u64) -> u64 in boot\n    p = &a[0]\n    var i: u64 = 2\n    s = \"abc\"\n    return p[i] + s.bytes[i] as u64\nend\n";
    let c = checked(src);
    assert_eq!(c.index_checks.len(), 0);
}

#[test]
fn sys_index_is_a_built_in_slot_that_run_programs_cannot_name() {
    let mut id = 0;
    let prog = parse_source("proc kmain(u: u64) -> u64 in boot\n    return sys_index\nend\n", "test.tmxl", &mut id).unwrap();
    let err = check_with(&prog, Path::new("."), true, true).err().unwrap();
    assert!(err.contains("the built-in statics are not available in a run program"), "{}", err);
    assert!(check_with(&prog, Path::new("."), true, false).is_ok());
}

#[test]
fn the_file_blob_is_the_base_name_made_once_per_file() {
    let c = checked("static a : [u8; 4]\nproc f(i: u64) -> u8\n    return a[i] + a[i + 1]\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n");
    let blobs: Vec<usize> = c.index_checks.values().map(|v| v.0).collect();
    assert_eq!(blobs.len(), 2);
    assert_eq!(blobs[0], blobs[1]);
    assert_eq!(c.blobs[blobs[0]], b"test.tmxl");
}
