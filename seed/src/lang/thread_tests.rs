//! Tests of M51 (ADR 0066): the atomic intrinsics run on the host, the worker context, shared and guarded statics and locked are checked.

use super::host_tests::{generate_mode, run_program};
use super::sema_tests::{fails, ok};
use crate::host;

/// A lock of the shape lib/thread.tmxl gives, without the services: a spin on the word.
const LOCKS: &str = "proc lock_take(m: @u64) in any
    loop
        if atomic.cas(m, 0, 1) then return end
        cpu.pause()
    end
end
proc lock_give(m: @u64) in any
    atomic.store(m, 0)
end
";

#[test]
fn atomics_run_on_the_host() {
    let src = "static w: u64 shared = 5
static n: i64 shared
type Count = u64
static c: Count shared
proc kmain(u: u64) -> u64 in boot
    var v: u64 = 0
    if atomic.load(&w) != 5 then return 1 end
    atomic.store(&w, 9)
    if atomic.swap(&w, 11) != 9 or atomic.load(&w) != 11 then return 2 end
    if atomic.add(&w, 4) != 11 or atomic.load(&w) != 15 then return 3 end
    if atomic.cas(&w, 14, 1) or atomic.load(&w) != 15 then return 4 end
    if not atomic.cas(&w, 15, 2) or atomic.load(&w) != 2 then return 5 end
    atomic.add(&n, -3)
    if atomic.load(&n) != -3 then return 6 end
    if atomic.add(&c, 2) != 0 then return 7 end
    atomic.store(&v, 8)
    return atomic.load(&v) + atomic.load(&c) as u64
end
";
    assert_eq!(run_program(src), 10);
    let out = generate_mode(src, true);
    assert_eq!(host::run(&out).unwrap_or_else(|e| panic!("{}", e)), 10);
}

#[test]
fn locked_takes_and_gives_the_lock() {
    let src = format!(
        "{}static m: u64 shared
static total: u64 guarded by m
static calls: u64
proc lock_count(p: @u64) in any
    calls <- calls + 1
end
proc kmain(u: u64) -> u64 in boot
    var held = true
    for i in 0 .. 10 do
        locked m do
            total <- total + i
            if atomic.load(&m) != 1 then held <- false end
        end
    end
    if not held or atomic.load(&m) != 0 then return 98 end
    var t: u64 = 0
    locked m do t <- total end
    return t
end
",
        LOCKS
    );
    assert_eq!(run_program(&src), 45);
}

#[test]
fn atomics_need_a_word() {
    fails("static b: u32\nproc kmain(u: u64) in boot\n    atomic.add(&b, 1)\nend\n", "atomic.add needs a pointer to a 64-bit integer, found @u32");
    fails("proc kmain(u: u64) in boot\n    var x: u64 = 0\n    atomic.load(x)\nend\n", "atomic.load needs a pointer to a 64-bit integer, found u64");
    fails("static w: u64\nproc kmain(u: u64) in boot\n    atomic.store(&w)\nend\n", "atomic.store takes 2 arguments, found 1");
    fails("static w: u64\nproc kmain(u: u64) in boot\n    atomic.inc(&w)\nend\n", "unknown intrinsic atomic.inc");
    fails("static w: u64\nproc kmain(u: u64) in boot\n    atomic.cas(&w, 0, true)\nend\n", "expected u64, found bool");
    fails("static w: secret u64\nproc kmain(u: u64) in boot\n    atomic.load(&w)\nend\n", "needs a pointer to a 64-bit integer");
    // A local or parameter named atomic hides the intrinsics.
    ok("proc kmain(atomic: u64) in boot\nend\n");
}

#[test]
fn shared_statics_are_used_through_their_address() {
    fails("static w: u64 shared\nproc kmain(u: u64) in boot\n    w <- 1\nend\n", "shared static 'w' is used only through its address, as in atomic.add(&w, 1)");
    fails("static w: u64 shared\nproc kmain(u: u64) -> u64 in boot\n    return w\nend\n", "shared static 'w' is used only through its address");
    fails("static a: [u64; 4] shared\nproc kmain(u: u64) -> u64 in boot\n    return a[1]\nend\n", "shared static 'a' is used only through its address");
    ok("static a: [u64; 4] shared\nproc kmain(u: u64) -> u64 in boot\n    return atomic.load(&a[1])\nend\n");
    fails("static p: @u64 shared\n".to_string().as_str(), "shared static 'p' cannot be a pointer");
    // The words stay free as names elsewhere.
    ok("static shared: u64\nstatic guarded: u64\nproc kmain(u: u64) in boot\n    var locked: u64 = 1\n    locked <- 2\n    shared <- locked\nend\n");
}

#[test]
fn guarded_statics_need_their_lock() {
    let base = format!("{}static m: u64 shared\nstatic g: u64 guarded by m\n", LOCKS);
    fails(&format!("{}proc kmain(u: u64) in boot\n    g <- 1\nend\n", base), "static 'g' is guarded by 'm' and can only be used inside locked m");
    ok(&format!("{}proc kmain(u: u64) in boot\n    locked m do g <- 1 end\nend\n", base));
    fails(&format!("{}static n: u64 shared\nproc kmain(u: u64) in boot\n    locked n do g <- 1 end\nend\n", base), "static 'g' is guarded by 'm'");
    fails(&format!("{}static x: u64\nstatic h: u64 guarded by x\nproc kmain(u: u64) in boot\nend\n", LOCKS), "static 'h' is guarded by 'x', which must be a shared static of type u64");
    fails(&format!("{}static x: u64\nproc kmain(u: u64) in boot\n    locked x do end\nend\n", LOCKS), "locked needs a shared static of type u64, found 'x'");
    fails(&format!("{}proc kmain(u: u64) in boot\n    locked m do locked m do end end\nend\n", base), "lock 'm' is already held here");
    fails(&format!("{}proc kmain(u: u64) in boot\n    locked m do return end\nend\n", base), "return cannot leave locked m; the lock would stay taken");
    fails(&format!("{}proc kmain(u: u64) in boot\n    loop\n        locked m do break end\n    end\nend\n", base), "break and continue cannot leave locked m");
    ok(&format!("{}proc kmain(u: u64) in boot\n    locked m do\n        loop break end\n    end\nend\n", base));
    fails("static m: u64 shared\nproc kmain(u: u64) in boot\n    locked m do end\nend\n", "locked needs the procedures lock_take and lock_give of lib/thread.tmxl");
}

#[test]
fn workers_reach_only_shared_and_guarded_statics() {
    let base = format!("{}static m: u64 shared\nstatic g: u64 guarded by m\nstatic count: u64 shared\nstatic plain: u64\n", LOCKS);
    ok(&format!(
        "{}proc work(i: u64) in worker\n    atomic.add(&count, i)\n    locked m do g <- g + i end\n    helper()\nend\nproc helper() in any\n    atomic.add(&count, 1)\nend\nproc kmain(u: u64) in boot\n    var f: proc(u64) in worker = work\nend\n",
        base
    ));
    fails(&format!("{}proc work(i: u64) in worker\n    plain <- i\nend\nproc kmain(u: u64) in boot\nend\n", base), "static 'plain' is neither shared nor guarded and cannot be used in context worker");
    fails(
        &format!("{}proc work(i: u64) in worker\n    touch()\nend\nproc touch() in any\n    deeper()\nend\nproc deeper() in any\n    plain <- 1\nend\nproc kmain(u: u64) in boot\nend\n", base),
        "cannot call 'touch' (context any) from context worker: it calls 'deeper', which is not worker-safe",
    );
    fails(
        &format!("{}proc work(i: u64) in worker\n    say()\nend\nproc say() in any\n    asmish(1)\nend\nasm proc asmish(v: u64)\n    lea rax, [rip + plain]\n    ret\nend\nproc kmain(u: u64) in boot\nend\n", base),
        "cannot call 'say' (context any) from context worker: it calls 'asmish', which is not worker-safe",
    );
    ok(&format!("{}proc work(i: u64) in worker\n    bare(i)\nend\nasm proc bare(v: u64)\n    ret\nend\nproc kmain(u: u64) in boot\nend\n", base));
    fails(&format!("{}proc work(i: u64) in worker\nend\nproc kmain(u: u64) in boot\n    work(1)\nend\n", base), "cannot call 'work' (context worker) from context boot");
    fails(&format!("{}proc slow() in thread\nend\nproc work(i: u64) in worker\n    slow()\nend\nproc kmain(u: u64) in boot\nend\n", base), "cannot call 'slow' (context thread) from context worker");
    fails(
        &format!("{}proc work(i: u64) in worker\n    var f: proc() in boot = kmain2\n    f()\nend\nproc kmain2() in boot\nend\nproc kmain(u: u64) in boot\nend\n", base),
        "a call through a procedure value in context worker needs a procedure type in worker or any",
    );
    fails("proc work(i: u64) in worker\nend\nproc kmain(u: u64) in boot\n    var f: proc(u64) = work\nend\n", "expected proc(u64), found proc(u64) in worker");
    // A worker reaches a worker through a procedure value.
    ok("proc work(i: u64) in worker\nend\nproc spawn(f: proc(u64) in worker) in worker\n    f(1)\nend\nproc kmain(u: u64) in boot\nend\n");
}

#[test]
fn restricted_programs_may_use_threads() {
    let src = format!(
        "{}static m: u64 shared\nstatic g: u64 guarded by m\nproc work(i: u64) in worker\n    locked m do g <- i end\nend\nproc kmain(u: u64) -> u64 in boot\n    var f: proc(u64) in worker = work\n    locked m do g <- 3 end\n    var r: u64 = 0\n    locked m do r <- g end\n    return r\nend\n",
        LOCKS.replace("        cpu.pause()\n", "")
    );
    let out = generate_mode(&src, true);
    assert_eq!(host::run(&out).unwrap_or_else(|e| panic!("{}", e)), 3);
}
