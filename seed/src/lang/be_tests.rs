//! Big-endian storage types: byte order in memory, host order in values.

use super::host_tests::run_program;
use super::sema_tests::{KMAIN, fails, ok};

#[test]
fn big_endian_fields_swap_bytes() {
    let src = "record H\n len: u16be\n seq: u32be\n tail: u8\nend\nstatic h: H\nstatic big: u16be = 0x1234\nproc kmain(u: u64) -> u64 in boot\n h.len <- 0x1234\n h.seq <- 0xDEADBEEF\n b = trust @u8 &h\n var ok: u64 = 0\n if b[0] == 0x12 and b[1] == 0x34 then ok <- ok + 1 end\n if b[2] == 0xDE and b[3] == 0xAD and b[4] == 0xBE and b[5] == 0xEF then ok <- ok + 1 end\n if h.len == 0x1234 and h.seq == 0xDEADBEEF then ok <- ok + 1 end\n p = &h.seq\n p^ <- p^ + 1\n if b[5] == 0xF0 then ok <- ok + 1 end\n q = trust @u8 &big\n if q[0] == 0x12 and q[1] == 0x34 and big == 0x1234 then ok <- ok + 1 end\n if sizeof(H) == 7 then ok <- ok + 1 end\n return ok\nend\n";
    assert_eq!(run_program(src), 6);
}

#[test]
fn big_endian_is_storage_only() {
    fails(&format!("proc f()\n    var x: u16be = 1\nend\n{}", KMAIN), "storage types");
    fails(&format!("proc f(a: u32be)\nend\n{}", KMAIN), "value type");
    fails(&format!("static p: port@u16be = 0x3F8\n{}", KMAIN), "big-endian");
    ok(&format!("record H\n len: u16be\nend\nstatic h: H\nproc f() -> u16\n    h.len <- h.len + 1\n    return h.len\nend\n{}", KMAIN));
}
