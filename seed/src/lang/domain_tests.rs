//! Tests of M53 (ADR 0069): domains run on the host, and the checker keeps their statics, procedures and order apart.

use super::host_tests::run_program;
use super::sema_tests::{fails, ok};

/// The lock of a domain in the shape kernel/domain.tmxl gives: a spin on the word.
const ENTER: &str = "proc domain_enter(d: @u64) in any
    loop
        if atomic.cas(d, 0, 1) then return end
        cpu.pause()
    end
end
proc domain_leave(d: @u64) in any
    atomic.store(d, 0)
end
";

const FS: &str = "record Frame
    rip : u64
end
domain fs
domain net after fs
static files : u64 in fs
static packets : u64 in net
static plain : u64
";

fn with(body: &str) -> String {
    format!("{}{}{}", ENTER, FS, body)
}

#[test]
fn domains_run_on_the_host() {
    let src = with(
        "proc add_file(n: u64) -> u64 in fs
    files <- files + n
    return files
end
proc send(n: u64) -> u64 in net
    packets <- packets + 1
    var r: u64 = 0
    enter fs do
        r <- add_file(n)
    end
    return r + packets
end
proc twice(n: u64) -> u64 in any
    return n * 2
end
proc kmain(u: u64) -> u64 in boot
    var a: u64 = 0
    enter fs do
        a <- add_file(twice(3))
    end
    var b: u64 = 0
    enter net do
        b <- send(4)
    end
    if atomic.load(&domain_probe) != 0 then return 99 end
    return a * 100 + b
end
static domain_probe : u64 shared
",
    );
    assert_eq!(run_program(&src), 6 * 100 + 10 + 1);
}

#[test]
fn domain_statics_stay_inside() {
    fails(&with("proc kmain(u: u64) in boot\n    files <- 1\nend\n"), "static 'files' is in domain fs and can only be used there; enter fs first");
    fails(&with("proc f() in fs\n    plain <- 1\nend\nproc kmain(u: u64) in boot\nend\n"), "static 'plain' is not in domain fs and cannot be used there");
    fails(&with("proc f() in fs\n    packets <- 1\nend\nproc kmain(u: u64) in boot\nend\n"), "static 'packets' is in domain net and can only be used there");
    fails(&with("proc f() in fs\nend\nproc kmain(u: u64) in boot\n    f()\nend\n"), "cannot call 'f' (context fs) from context boot");
    fails(&with("proc f() in fs\nend\nproc g() in net\n    f()\nend\nproc kmain(u: u64) in boot\nend\n"), "cannot call 'f' (context fs) from context net");
    fails(&with("proc kmain(u: u64) in boot\n    enter fs do\n        plain <- 1\n    end\nend\n"), "static 'plain' is not in domain fs");
    fails("static x : u64 in disk\nproc kmain(u: u64) in boot\nend\n", "unknown domain 'disk'");
    ok(&with("proc kmain(u: u64) in boot\n    enter fs do\n        files <- 1\n    end\n    plain <- 2\nend\n"));
}

#[test]
fn any_procedures_carry_what_they_reach() {
    let peek = "proc peek() -> u64 in any\n    return files\nend\nproc mid() -> u64 in any\n    return peek()\nend\n";
    fails(&with(&format!("{}proc kmain(u: u64) in boot\n    peek()\nend\n", peek)), "cannot call 'peek' (context any) outside domain fs: it uses the static 'files'");
    fails(&with(&format!("{}proc kmain(u: u64) in boot\n    mid()\nend\n", peek)), "cannot call 'mid' (context any) outside domain fs: it calls 'peek', which needs domain fs");
    fails(&with(&format!("{}proc g() in net\n    mid()\nend\nproc kmain(u: u64) in boot\nend\n", peek)), "cannot call 'mid' (context any) from domain net: it calls 'peek', which is not safe in net");
    ok(&with(&format!("{}proc g() -> u64 in fs\n    return mid()\nend\nproc kmain(u: u64) in boot\n    enter fs do\n        mid()\n    end\nend\n", peek)));
    ok(&with(&format!("{}proc wraps() in any\n    enter fs do\n        mid()\n    end\nend\nproc kmain(u: u64) in boot\n    wraps()\nend\n", peek)));
    let first = "proc bump() in any\n    plain <- plain + 1\nend\n";
    fails(&with(&format!("{}proc f() in fs\n    bump()\nend\nproc kmain(u: u64) in boot\nend\n", first)), "cannot call 'bump' (context any) from domain fs: it uses the static 'plain'");
    let raw = "asm proc raw() in any\n    lea rax, [rip + plain]\n    ret\nend\n";
    fails(&with(&format!("{}proc f() in fs\n    raw()\nend\nproc kmain(u: u64) in boot\nend\n", raw)), "cannot call 'raw' (context any) from domain fs: it is an asm procedure");
    let bare = "asm proc bare() in any\n    ret\nend\n";
    ok(&with(&format!("{}proc f() in fs\n    bare()\nend\nproc kmain(u: u64) in boot\nend\n", bare)));
    ok(&with("asm proc raw() in fs\n    ret\nend\nproc f() in fs\n    raw()\nend\nproc kmain(u: u64) in boot\nend\n"));
}

#[test]
fn enter_keeps_the_order() {
    fails(&with("proc f() in fs\n    enter net do\n    end\nend\nproc kmain(u: u64) in boot\nend\n"), "domain fs cannot enter net, which does not come before it (domain fs after net)");
    fails(&with("proc f() in fs\n    enter fs do\n    end\nend\nproc kmain(u: u64) in boot\nend\n"), "domain fs is entered already here");
    let opens = "proc opens() in any\n    enter net do\n    end\nend\n";
    fails(&with(&format!("{}proc f() in fs\n    opens()\nend\nproc kmain(u: u64) in boot\nend\n", opens)), "cannot call 'opens' (context any) from domain fs: it enters net, which does not come before fs");
    ok(&with(&format!("{}proc f() in net\n    enter fs do\n    end\nend\nproc kmain(u: u64) in boot\n    opens()\nend\n", opens)));
    fails(&with(&format!("{}handler tick at 32 (f: @Frame)\n    opens()\nend\nproc kmain(u: u64) in boot\nend\n", opens)), "cannot call 'opens' (context any) from context irq: it enters net");
    fails(&with("handler tick at 32 (f: @Frame)\n    enter fs do\n    end\nend\nproc kmain(u: u64) in boot\nend\n"), "enter cannot be used in context irq");
    fails(&format!("{}domain a after b\ndomain b after a\nproc kmain(u: u64) in boot\nend\n", ENTER), "the order of the domains has a cycle through 'a'");
    fails(&format!("{}domain a after zz\nproc kmain(u: u64) in boot\nend\n", ENTER), "unknown domain 'zz' after after");
    fails(&format!("{}domain a\ndomain a\nproc kmain(u: u64) in boot\nend\n", ENTER), "domain 'a' is already declared");
    fails("domain fs\nproc kmain(u: u64) in boot\n    enter fs do\n    end\nend\n", "enter needs the procedures domain_enter and domain_leave");
    fails("domain thread\n", "'thread' is a built-in context, not a domain");
}

#[test]
fn enter_cannot_be_left_early() {
    fails(&with("proc kmain(u: u64) -> u64 in boot\n    enter fs do\n        return 1\n    end\n    return 0\nend\n"), "return cannot leave enter fs; the domain would stay taken");
    fails(&with("proc kmain(u: u64) in boot\n    loop\n        enter fs do\n            break\n        end\n    end\nend\n"), "break and continue cannot leave enter fs; the domain would stay taken");
    ok(&with("proc kmain(u: u64) in boot\n    enter fs do\n        loop\n            break\n        end\n    end\nend\n"));
}

#[test]
fn procedure_values_carry_the_domain() {
    let hook = "proc plain_read(n: u64) -> u64 in thread\n    return n\nend\nproc fs_read(n: u64) -> u64 in fs\n    return n\nend\nstatic hook : proc(u64) -> u64 in fs in fs = fs_read\n";
    fails(&with(&format!("{}proc f() in fs\n    var p: proc(u64) -> u64 = plain_any\n    p(1)\nend\nproc plain_any(n: u64) -> u64 in any\n    return n\nend\nproc kmain(u: u64) in boot\nend\n", hook)), "a call through a procedure value in domain fs needs a procedure type in fs");
    ok(&with(&format!("{}proc f() -> u64 in fs\n    return hook(2)\nend\nproc kmain(u: u64) in boot\nend\n", hook)));
    fails(&with(&format!("{}proc plain_any(n: u64) -> u64 in any\n    return n + plain\nend\nproc kmain(u: u64) in boot\n    enter fs do\n        hook <- plain_any\n    end\nend\n", hook)), "expected proc(u64) -> u64 in fs, found proc(u64) -> u64");
    let c = ok(&with(&format!("{}proc kmain(u: u64) in boot\n    enter fs do\n        hook <- trust proc(u64) -> u64 in fs plain_read\n    end\nend\n", hook)));
    assert_eq!(c.trust_count, 1);
    fails(&with(&format!("{}proc kmain(u: u64) in boot\n    enter fs do\n        hook <- trust proc(u64) in fs plain_read\n    end\nend\n", hook)), "trust converts a procedure value only to the same signature");
}

#[test]
fn a_lifetime_can_be_a_domain() {
    let src = "arena nodes : [u64; 8] in compile
domain compile
static count : u64 in compile
static plain : u64
";
    let body = |b: &str| format!("{}{}{}", ENTER, src, b);
    ok(&body("proc take() -> u64 in compile\n    p = arena.new(nodes)\n    count <- count + 1\n    return count\nend\nproc kmain(u: u64) in boot\n    enter compile do\n        take()\n    end\nend\n"));
    fails(&body("proc take() in compile\n    plain <- 1\nend\nproc kmain(u: u64) in boot\nend\n"), "static 'plain' is not in domain compile");
    fails(&body("proc take() in compile\nend\nproc kmain(u: u64) in thread\n    take()\nend\n"), "cannot call 'take' (context compile) from context thread");
}

#[test]
fn code_inside_enter_is_safe_for_cores_and_threads() {
    let body = "proc touch() in fs\n    files <- files + 1\nend\nproc moves() -> u64 in any\n    enter fs do\n        touch()\n        files <- files + 1\n    end\n    return 0\nend\n";
    ok(&with(&format!("{}proc work(i: u64) -> u64 in worker\n    return moves()\nend\nproc run() in core\n    moves()\nend\nproc kmain(u: u64) in boot\nend\n", body)));
    fails(&with("proc moves() -> u64 in any\n    plain <- 1\n    return 0\nend\nproc work(i: u64) -> u64 in worker\n    return moves()\nend\nproc kmain(u: u64) in boot\nend\n"), "cannot call 'moves' (context any) from context worker: it uses the static 'plain'");
}

#[test]
fn statics_nothing_changes_are_read_everywhere() {
    let table = "static table : [u32; 4] = [1, 2, 3, 4]\nstatic name : str = \"fs\"\nproc pick(i: u64) -> u64 in any\n    return table[i & 3] as u64 + name.len\nend\n";
    ok(&with(&format!("{}proc f() -> u64 in fs\n    return pick(1)\nend\nproc work(i: u64) -> u64 in worker\n    return pick(i)\nend\nproc run() in core\n    pick(2)\nend\nproc kmain(u: u64) in boot\n    enter fs do\n        files <- table[0] as u64\n    end\nend\n", table)));
    let changed = "static table : [u32; 4] = [1, 2, 3, 4]\nproc f() -> u64 in fs\n    return table[0] as u64\nend\nproc kmain(u: u64) in boot\n";
    fails(&with(&format!("{}    table[1] <- 5\nend\n", changed)), "static 'table' is not in domain fs and cannot be used there");
    fails(&with(&format!("{}    mem.set(&table[0], 0, 16)\nend\n", changed)), "static 'table' is not in domain fs and cannot be used there");
    fails(&with("static hook : proc() -> u64 = zero\nproc zero() -> u64 in any\n    return 0\nend\nproc f() -> u64 in fs\n    return hook()\nend\nproc kmain(u: u64) in boot\nend\n"), "static 'hook' is not in domain fs and cannot be used there");
    fails(&with("static at : @u64\nproc f() -> u64 in fs\n    return at^\nend\nproc kmain(u: u64) in boot\nend\n"), "static 'at' is not in domain fs and cannot be used there");
    ok(&with("static name : str = \"fs\"\nproc f() -> u8 in fs\n    p = &name.bytes[0]\n    return p^\nend\nproc kmain(u: u64) in boot\nend\n"));
    fails(&with("static t : u64 = 1\nproc f() -> u64 in fs\n    return t\nend\nasm proc g() in any\n    mov qword [rel t], 2\n    ret\nend\nproc kmain(u: u64) in boot\nend\n"), "static 't' is not in domain fs and cannot be used there");
}
