# M51 – Threads

ADR 0066 decides the shape; this page holds the details. Version 0.27.0.

## The pieces

| File | What |
| --- | --- |
| `seed/src/lang/ast.rs`, `parser.rs` | `Ctx::Worker`, `StaticDecl.shared` and `guard`, `StmtKind::Locked` with its two calls (`lock_call`) |
| `seed/src/lang/sema.rs` | `check_atomic`, `shared_statics`, `guard_of`, `held`, `addr_roots`, `worker_reason`, `worker_pending`, `check_worker_calls` |
| `seed/src/lang/codegen.rs` | `gen_atomic`, `check_word`, `Locked` as two calls around the body |
| `seed/src/lang/thread_tests.rs` | the seed's tests |
| `kernel/tamxl/ast.tmxl`, `parser.tmxl` | `N_LOCKED`, `CTX_WORKER` (and `CTX_LIFE` 6), `STATIC_CORE`, `STATIC_SHARED`, `FLAG_ADDR_ROOT`, `ps_stmt_locked`, `ps_lock_call` |
| `kernel/tamxl/check.tmxl` | `INTR_ATOMIC_*`, `StaticOut.shared` and `guard`, `ck_resolve_guards`, `ck_stmt_locked`, `ck_holds`, `ck_check_atomic`, `ck_worker_note`, `ck_worker_check` |
| `kernel/tamxl/gen.tmxl` | `gen_atomic`, `gen_check_word`, `N_LOCKED` |
| `kernel/proc.tmxl` | `Process.owner`, `tslot`, `threads`, `tmask`, `text`, `wait_addr`, `join_tid`, `req`; `WinUse.stacks`; `PROC_BLOCK`; `PROC_SYS_THREAD` to `PROC_SYS_CORES` (43 to 47); `proc_sys_thread`, `proc_sys_join`, `proc_req_in`, `proc_req_done`, `proc_stack_top`, `proc_in_stacks`, `proc_main_of`, `proc_group_busy`, `proc_mem_of` |
| `kernel/shell.tmxl` | `ps` per program |
| `lib/sys.tmxl` | `ThreadReq`, `sys_thread`, `sys_join`, `sys_wait`, `sys_wake`, `sys_cores` |
| `lib/thread.tmxl` | `lock_take`, `lock_give`, `thread_start`, `thread_join`, `Chan`, `chan_send`, `chan_recv`, `par_for` |
| `programs/par.tmxl` | the test program: `sum`, `count`, `spin` |

## A window with threads

```
[base, base + low)                       image and heap
...                                      free
[top - high - k*(G+S), ... + S)          thread slot k: its stack, S = 256 KiB
[top - high - (k-1)*(G+S) - G, ... + G)  the guard page above slot k's stack
[top - high, top)                        the program's own stack
```

`G` is 4 KiB, there are 64 slots, and the heap stays below all of them
(`proc_sys_reserve` leaves 64 × (G + S) for them). `proc_range_ok`
accepts the image and heap, the program's stack and every mapped slot's
stack, never a guard page; the mapped slots are bits in `WinUse.stacks`.
A new thread's stack holds the return address to `proc_return_gate` at
`top - 16` and the argument at `top - 8`, as a call leaves them, and its
`rsp` is `top - 16`.

## The services

| Service | Arguments | Answer |
| --- | --- | --- |
| 43 thread | `p` a `ThreadReq` (entry, arg) | the thread's id; `SYS_FAIL` when the entry is outside the code, no slot of the 64 is free, no process entry is free or the stack gets no memory |
| 44 join | `b` a thread's id | what its entry returned, after waiting; `SYS_FAIL` for an id that is no thread of the program, or the caller |
| 45 wait | `p` an aligned word, `b` a value | 1 at once when the word holds another value, else 0 after a wake |
| 46 wake | `p` the word, `b` how many | the threads woken |
| 47 cores | – | `smp_online()` |

A thread's services use `pr`, its program's entry (`proc_main_of`), for
everything but `me.state`, `me.wake_at`, `me.wait_addr`, `me.join_tid`
and `me.req`. Every service that reads a record copies `sizeof` of it
into `me.req` (256 bytes, checked in `proc_test`) with `proc_req_in` and
back with `proc_req_done` while the program still maps it. `EV_*` events
go to the program's entry; a waiting `sys_event` from another thread is
`PROC_E_STATE`.

## Ending

- `proc_after`: a thread that returned ends alone (`proc_end` of the
  thread: the program's `threads` and `tmask` drop, joiners in
  `PROC_BLOCK` with its id wake). An exit, a fault, a bounds or an index
  fault of a thread copies the fault into the program's entry and ends
  the program.
- `proc_end` of a program kills every live thread of it, on a core
  through `kill_pending`.
- `proc_reap` frees a program's window only when no thread of it lives
  or sits on a core (`proc_group_busy`), and `proc_take_slot` never takes
  such an entry or one a core holds.
- `proc_win_free` unmaps the thread stacks with the rest.

## Tests

- `cargo test`: `thread_tests` (atomics run on the host in both modes,
  `locked`, the checker's cases).
- `kernel/tamxl/tests/check_test.tmxl` `test_threads`: the same 33 cases
  in the compiler in TamXL; `gen_test.tmxl` `test_thread_bytes`: the
  seed's bytes of the atomics in both modes and of `locked`, and the
  programs run.
- `kernel/tests/proc_test.tmxl` 46: three threads counting under a lock
  with yields, a channel, joins and their results, `par_for` over ten
  indexes, a join of a stranger refused, and a crashing thread that ends
  its program with every thread.
- `scripts/threads-test.ps1` on `tamxos-next`: a sum over the cores
  checked against one thread and faster, 64 threads counting to 128000
  under one lock, a program spinning on every core in `top` and `ps`
  while the shell answers, `kill`, and the memory back.

## Notes from later rounds

- The language in short: `atomic.load`, `store`, `swap`, `add` and
  `cas` work on 64-bit words. The context `worker` reaches only statics
  that are `shared` (only under `&`, in every context) or `guarded by`
  a shared `u64` (only inside `locked` of it, in every context);
  worker-safety is worked out like core-safety over the same call
  edges. `locked m do ... end` becomes `lock_take(&m)`, the body,
  `lock_give(&m)`, so programs that use it `use "/lib/thread.tmxl"`.
  `shared`, `guarded`, `by` and `locked` are words only in their
  places, never keywords. `CTX_LIFE` is 6 since `CTX_WORKER` is 5.
- A thread is a `Process` entry whose `owner` is its program's index;
  a program's `owner` is `PROC_NONE`. `ps` shows a program once with
  `+N` for its threads.
- Host tests that build a process table set `owner` to `PROC_NONE` and
  make `proc_thread_stack` and `proc_threads_max` small.
