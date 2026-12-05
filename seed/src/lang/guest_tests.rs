//! Tests of M61 (ADR 0088): the space `guest@T`, whose bindings are used once and never dereferenced.

use std::path::Path;

use super::host_tests::run_program;
use super::sema::check_with;
use super::sema_tests::{fails, ok, KMAIN};

/// A descriptor table in the guest and the readers that copy one value out, as kernel/virt/guestmem.tmxl does.
const READERS: &str = "record Desc
    addr : u64
    len : u32
    flags : u16
    next : u16
end
record Ring
    slots : [u16; 8]
end
proc rd64(p: guest@u64) -> u64 in any
    q = trust @u64 p
    return q^
end
proc rd16(p: guest@u16) -> u16 in any
    q = trust @u16 p
    return q^
end
";

fn with(body: &str) -> String {
    format!("{}{}{}", READERS, body, KMAIN)
}

fn accepted(body: &str) {
    ok(&with(body));
}

fn refused(body: &str, needle: &str) {
    fails(&with(body), needle);
}

const USED: &str = "was already used; a place in the guest is read once";
const LOOPED: &str = "is used in a loop it was bound outside; bind it in the loop or index it with the loop's counter";
const DEREF: &str = "guest@ addresses cannot be dereferenced; read them through a procedure";
const ONLY_LOCAL: &str = "guest@ pointers live only in locals and parameters";

#[test]
fn each_field_of_a_guest_record_is_read_once() {
    accepted("proc one(d: guest@Desc) -> u64 in any\n    a = rd64(&d.addr)\n    n = rd16(&d.next)\n    f = rd16(&d.flags)\n    return a + n as u64 + f as u64\nend\n");
    refused("proc two(d: guest@Desc) -> u64 in any\n    a = rd64(&d.addr)\n    b = rd64(&d.addr)\n    return a + b\nend\n", USED);
    refused("proc whole(p: guest@u64) -> u64 in any\n    return rd64(p) + rd64(p)\nend\n", USED);
    refused("proc one(d: guest@Desc) -> u64 in any\n    return rd64(&d.addr)\nend\nproc f(d: guest@Desc) -> u64 in any\n    a = one(d)\n    return a + rd64(&d.addr)\nend\n", USED);
    refused("proc one(d: guest@Desc) -> u64 in any\n    return rd64(&d.addr)\nend\nproc f(d: guest@Desc) -> u64 in any\n    a = rd64(&d.addr)\n    return a + one(d)\nend\n", USED);
    refused("proc f(p: guest@u64) -> u64 in any\n    q = p\n    return rd64(q) + rd64(p)\nend\n", USED);
}

#[test]
fn a_guest_pointer_is_never_dereferenced() {
    refused("proc f(p: guest@u64) -> u64 in any\n    return p^\nend\n", DEREF);
    refused("proc f(d: guest@Desc) -> u64 in any\n    return d.addr\nend\n", DEREF);
    refused("proc f(p: guest@u64) -> u64 in any\n    return p[0]\nend\n", DEREF);
    refused("proc f(d: guest@Desc) in any\n    d.addr <- 1\nend\n", DEREF);
    refused("proc f(d: guest@Desc) -> u64 in any\n    r = &d.addr\n    return r^\nend\n", DEREF);
    refused("proc f(p: guest@u8) in any\n    var buf: [u8; 4]\n    mem.copy(&buf[0], p, 4)\nend\n", "expected @u8, found guest@u8");
    refused("proc f(p: guest@u8) -> u64 in any\n    return sys.call(1, p, 0, 0)\nend\n", "expected a pointer into memory, found guest@u8");
    refused("proc f(p: guest@u64) -> u64 in any\n    q = &p\n    return rd64(q^)\nend\n", "the address of a guest@ pointer cannot be taken");
}

#[test]
fn constant_indexes_are_distinct_elements_and_any_index_is_every_element() {
    accepted("proc f(t: guest@Desc) -> u64 in any\n    return rd64(&t[0].addr) + rd64(&t[1].addr) + rd16(&t[0].next) as u64\nend\n");
    refused("proc f(t: guest@Desc) -> u64 in any\n    return rd64(&t[0].addr) + rd64(&t[0].addr)\nend\n", USED);
    refused("proc f(t: guest@Desc, k: u64) -> u64 in any\n    return rd64(&t[0].addr) + rd64(&t[k].addr)\nend\n", USED);
    refused("proc f(t: guest@Desc, k: u64) -> u64 in any\n    return rd64(&t[k].addr) + rd64(&t[1].addr)\nend\n", USED);
    accepted("proc f(t: guest@Desc, k: u64) -> u64 in any\n    return rd64(&t[k].addr) + rd16(&t[k].next) as u64\nend\n");
}

#[test]
fn a_for_counter_indexes_a_guest_table_once_per_round() {
    accepted("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        s <- s + rd64(&t[i].addr) + rd16(&t[i].next) as u64\n    end\n    return s\nend\n");
    accepted("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        d = &t[i]\n        s <- s + rd64(&d.addr) + rd16(&d.next) as u64\n    end\n    return s\nend\n");
    accepted("proc grid(r: guest@Ring, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        for j in 0 .. 8 do\n            s <- s + rd16(&r[i].slots[j]) as u64\n        end\n    end\n    return s\nend\n");
    refused("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        s <- s + rd64(&t[i].addr) + rd64(&t[i].addr)\n    end\n    return s\nend\n", USED);
    refused("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        s <- s + rd64(&t[i / 2].addr)\n    end\n    return s\nend\n", LOOPED);
    refused("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    var k: u64 = 0\n    while k < n do\n        s <- s + rd64(&t[k].addr)\n        k <- k + 1\n    end\n    return s\nend\n", LOOPED);
    refused("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        loop\n            s <- s + rd64(&t[i].addr)\n            if s > 9 then break end\n        end\n    end\n    return s\nend\n", LOOPED);
    refused("proc walk(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        for j in 0 .. n do\n            s <- s + rd64(&t[i].addr)\n        end\n    end\n    return s\nend\n", LOOPED);
    refused("proc again(t: guest@Desc, n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n do\n        s <- s + rd64(&t[i].addr)\n    end\n    for i in 0 .. n do\n        s <- s + rd64(&t[i].addr)\n    end\n    return s\nend\n", USED);
    refused("proc f(p: guest@u64) -> u64 in any\n    var s: u64 = 0\n    loop\n        s <- s + rd64(p)\n        if s > 9 then break end\n    end\n    return s\nend\n", LOOPED);
}

#[test]
fn a_var_binding_starts_fresh_with_every_assignment() {
    accepted("proc chain(base: u64) -> u64 in any\n    var s: u64 = 0\n    var d = trust guest@Desc base\n    s <- s + rd64(&d.addr)\n    d <- trust guest@Desc (base + 16)\n    s <- s + rd64(&d.addr)\n    return s\nend\n");
    accepted("proc chain(base: u64) -> u64 in any\n    var s: u64 = 0\n    var k: u64 = 0\n    while k < 4 do\n        d = trust guest@Desc (base + k * 16)\n        s <- s + rd64(&d.addr)\n        k <- k + 1\n    end\n    return s\nend\n");
    accepted("proc chain(base: u64) -> u64 in any\n    var s: u64 = 0\n    var k: u64 = 0\n    var d: guest@Desc = 0\n    while k < 4 do\n        d <- trust guest@Desc (base + k * 16)\n        s <- s + rd64(&d.addr)\n        k <- k + 1\n    end\n    return s\nend\n");
    accepted("proc next(d: guest@Desc) -> u64 in any\n    var e = d\n    e <- trust guest@Desc (rd16(&e.next) as u64 * 16)\n    return rd64(&e.addr)\nend\n");
    refused("proc chain(base: u64) -> u64 in any\n    var s: u64 = 0\n    var k: u64 = 0\n    var d: guest@Desc = 0\n    d <- trust guest@Desc base\n    while k < 4 do\n        s <- s + rd64(&d.addr)\n        k <- k + 1\n    end\n    return s\nend\n", LOOPED);
}

#[test]
fn comparisons_read_the_address_and_branches_count_as_one_path() {
    accepted("proc same(p: guest@u64, q: guest@u64) -> u64 in any\n    if p == q then return 0 end\n    return rd64(p) + rd64(q)\nend\n");
    accepted("proc same(p: guest@u64, q: guest@u64) -> bool in any\n    a = rd64(p)\n    return p != q and a == 1\nend\n");
    refused("proc pick(p: guest@u64, c: bool) -> u64 in any\n    var v: u64 = 0\n    if c then\n        v <- rd64(p)\n    else\n        v <- rd64(p) + 1\n    end\n    return v\nend\n", USED);
}

#[test]
fn guest_pointers_live_only_in_locals_and_parameters() {
    fails(&with("static g : guest@u64\n"), ONLY_LOCAL);
    fails(&with("record Hold\n    p : guest@u64\nend\n"), ONLY_LOCAL);
    fails(&with("union Maybe\n    Some: guest@u64\n    None\nend\n"), ONLY_LOCAL);
    fails(&with("const G: guest@u64 = 0\n"), ONLY_LOCAL);
    refused("proc f() in any\n    var a: [guest@u64; 2]\nend\n", ONLY_LOCAL);
    refused("proc f(p: @guest@u64) in any\nend\n", ONLY_LOCAL);
    refused("proc f(p: guest@guest@u64) in any\nend\n", ONLY_LOCAL);
    refused("proc f(p: guest@u64) -> guest@u64 in any\n    return p\nend\n", "a guest@ pointer cannot be returned");
    refused("proc f(g: proc(u64) -> guest@u64) in any\nend\n", "a guest@ pointer cannot be returned");
    refused("record Hold\n    x : u64\nend\nstatic h : Hold\nproc f(p: guest@u64) in any\n    h.x <- p\nend\n", "a guest@ pointer cannot be stored outside a local; bind it with = or pass it as an argument");
    refused("proc f(p: guest@u64, q: @u64) in any\n    q^ <- p\nend\n", "a guest@ pointer cannot be stored outside a local; bind it with = or pass it as an argument");
    accepted("proc take(p: guest@u64) -> u64 in any\n    return rd64(p)\nend\nproc f(g: proc(guest@u64) -> u64 in any, p: guest@u64) -> u64 in any\n    return g(p)\nend\n");
}

#[test]
fn guest_pointers_are_not_allowed_in_a_run_program() {
    let src = "proc f(p: guest@u64) -> u64 in any\n    return 0\nend\nproc kmain(info: u64) in boot\nend\n";
    let mut id = 0;
    let prog = super::parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    check_with(&prog, Path::new("."), true, false).unwrap_or_else(|e| panic!("{}", e));
    assert_eq!(check_with(&prog, Path::new("."), true, true).err().as_deref(), Some("test.tmxl:1: guest@ is not allowed in a run program"));
}

#[test]
fn a_guest_pointer_is_an_address_and_the_code_generator_is_unchanged() {
    let c = ok(&with("proc f(p: guest@u64) -> u64 in any\n    return rd64(p)\nend\n"));
    assert_eq!(c.trust_count, 2);
    let src = "static table : [u64; 4] = [10, 20, 30, 40]
record Pair
    lo : u64
    hi : u64
end
static pair : Pair
proc rd64(p: guest@u64) -> u64 in any
    q = trust @u64 p
    return q^
end
proc sum(t: guest@u64, n: u64) -> u64 in any
    var s: u64 = 0
    for i in 0 .. n do
        s <- s + rd64(&t[i])
    end
    return s
end
proc both(p: guest@Pair) -> u64 in any
    return rd64(&p.lo) * 100 + rd64(&p.hi)
end
proc kmain(unused: u64) -> u64 in boot
    pair.lo <- 7
    pair.hi <- 3
    t = trust guest@u64 trust u64 &table[0]
    p = trust guest@Pair trust u64 &pair
    return sum(t, 4) + both(p)
end
";
    assert_eq!(run_program(src), 100 + 703);
}
