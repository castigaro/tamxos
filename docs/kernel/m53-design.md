# M53 – Domains and the compiler on its own core

ADR 0069 decides the shape; this page holds the details. Version 0.30.0.
M53 is the first of four rounds of "the kernel on all cores": the
domains in both compilers and the compiler as the first domain. The file
system, the network and the desktop follow as M53b, M53c and M53d.

## The pieces

| File | What |
| --- | --- |
| `seed/src/lang/ast.rs`, `parser.rs` | `DomainDecl`, `StaticDecl.domain`, `Ctx::Domain`; `domain d after a, b`, `static x : T in d`, `enter d do ... end` as a `Locked` with `domain` set |
| `seed/src/lang/sema.rs` | `collect_domains`, `dom_of`, `callable`, `note_reach`, `check_enter`, `check_domain_calls`, `reach_reason`; `trust` of procedure values |
| `kernel/tamxl/parser.tmxl`, `ast.tmxl`, `check.tmxl` | the same over the node arena: `N_DOMAIN`, `FLAG_DOMAIN`, `ck_collect_domains`, `ck_stmt_enter`, `ck_domain_check` |
| `kernel/domain.tmxl` | `domain_enter`, `domain_leave`, `domain_try`, `domain_owner`, `domain_free_owner`, `domain_boot` |
| `kernel/tamxl/strings.tmxl` | `domain compile`; every static of `kernel/tamxl` outside `run.tmxl` is `in compile` |
| `kernel/compiler.tmxl` | `CompileStats`, `compile_last`, `compile_note`, `compile_open`, `compile_parse`, `compile_check`, `compile_build`; the build away: `BuildJob`, `FirstCall`, `compile_build_away`, `compile_build_job`, `compile_far_*`, `compile_away_poll`, `compile_busy` |
| `kernel/smp.tmxl` | `CoreJob`, `core_job`, `smp_job_start`; `Core.job`, `jobbing`, `job_at` |
| `kernel/sched.tmxl`, `kernel/proc.tmxl` | a core in a job counts as busy for stealing and takes no new entries; `proc_cores` fails the job of a stopped core and frees its domains; `ProcDbg` |
| `kernel/shell.tmxl` | the compiler commands through `compiler.tmxl`, `SHELL_JOB_BUILD`, `cores` shows `job` |
| `lib/thread.tmxl` | `domain_enter` and `domain_leave` for programs |
| `kernel/tests/domain_test.tmxl`, `kernel/tamxl/tests/reset.tmxl`, `scripts/build-load-test.ps1` | the tests |

## The language

```
domain fs
domain net after fs                -- net may enter fs, never fs net
static files : u64 in fs
proc add_file() in fs
    files <- files + 1
end
proc send() in net
    enter fs do                    -- net comes after fs
        add_file()
    end
end
proc kmain(u: u64) in boot
    enter net do
        send()
    end
end
```

- `domain` declares a static named `domain <name>`, a `u64` that holds
  who is inside; the space keeps the name apart from every name a
  program can write. `enter d do ... end` is made by the parser into
  `domain_enter(&domain d)`, the body, `domain_leave(&domain d)`. The
  code generator meets nothing new.
- A domain without arenas is the context `Ctx::Domain(d)`; a lifetime of
  the same name stays `Ctx::Life(l)` and is the domain too. The
  self-hosted compiler writes both as `CTX_LIFE` plus the name id.

## The checker's rules

| Where | May reach |
| --- | --- |
| in domain `d` | statics `in d`, `shared` statics through `&`, `guarded` statics in `locked`; procedures in `d`; `any` procedures that reach only `d`; calls through values of type `in d`; `enter e` for `e` before `d` |
| `boot`, `thread`, `core`, `worker` | no domain's statics or procedures outside `enter`; any `enter` |
| `irq` | no `enter`, also not through an `any` procedure |
| `any` | notes what it reaches and enters; its callers are checked |

- **Reach.** Every procedure carries two masks: the domains whose
  statics it reaches, with bit 63 for the first core's own statics (an
  unmarked static, an `asm` procedure, a call through a value),
  and the domains it enters. An `any` procedure's masks spread to its
  callers over the calls it makes outside `enter`, until nothing
  changes. Then every call from another context to an `any` procedure
  is checked against that context. The messages name the reason:
  `cannot call 'mid' (context any) from domain net: it calls 'peek',
  which is not safe in net`.
- **Order.** `after` is closed transitively; a domain in its own closure
  is a cycle. `enter e` inside `d` needs `e` in `d`'s closure; entering
  `d` inside `d` is refused, since the lock does not count.
- **Procedure values.** An `any` procedure no longer converts to a
  procedure type in a domain; only one of the domain does, or `trust`,
  which now also converts a procedure value to the same signature in
  another context.
- **Shared statics in core code.** Since only atomics reach them, core
  code may use them now; the domain's own static is one.
- **`sys` in a domain** stays allowed: the services are safe from every
  thread, and a program's threads keep their shared state in a domain
  through `domain_enter` and `domain_leave` of `lib/thread.tmxl`, the
  same lock as `locked`.
- **arena.reset** of a lifetime that is a domain stands right inside an
  `enter` of it from `thread`, `boot` or `core`, where no pointer into
  the lifetime lives yet.

## The lock

`domain_enter` spins with `pause` until `atomic.cas(d, 0, owner)`
succeeds; the owner is the core's GS base, its mailbox, or 1 on the
first core, whose GS base `domain_boot` clears. Every word entered is
kept once in `domain_known`, so `domain_free_owner` frees what a stopped
core held. On the host `domain_msr` stays 0 and the owner is 1.

## The compiler as the domain compile

- Every static of the compiler is `in compile`, so are its readers and
  writer (`src_read`, `embed_read`, `build_write`, `asm_is_extern`) and
  the load's hooks `run_ensure` and `run_after_load` in `run.tmxl`. The
  rest of `run.tmxl` – the run buffer, the traps, the watchdog – stays
  the first core's; `run_load` enters around `run_load_into`.
- The kernel reaches it only through `kernel/compiler.tmxl`:
  `compile_open` empties the lifetime and sets the readers, converting
  the kernel's with `trust`, since the first core runs them;
  `compile_parse`, `compile_check` and `compile_build` enter, work and
  copy the figures and the diagnostic into the first core's
  `compile_last` through a pointer taken outside. The shell's output,
  `ps`'s diagnostics and the services read `compile_last`.
- The debug line table of a start (`proc_dbg`, a `ProcDbg` record) is
  the first core's; `proc_dbg_take` fills it from inside the domain.
- The compiler's host tests run inside the domain: their kmain enters
  `compile` and calls `t_main`; between cases they empty the lifetime
  through `t_reset_hook`, a thread procedure that `trust` converts.

## Kernel jobs on a core

```
first core                         core k
smp_job_start(jb):                 core_loop:
  a running core without a job,      jb = swap(job, 0)
  one without a process first        core_job: jobbing, RUNNING,
  cas job 0 -> jb, wake                jb.run(jb), DONE, IPI 51
```

A core in a job takes no new entries (`proc_place`), and its queue
counts as busy, so the other cores steal from it (`sched_longest`,
`sched_waiting`). Its time counts as its load in `cores`, which shows
`job`. When it stops in the job, `proc_cores` marks the job
`CORE_JOB_FAILED` and frees the domains it held.

## A build away

```
shell build ──► compile_build_away: copy the manifest, the user, the
                readers; compile_away; smp_job_start
core k:         enter compile; readers = compile_far_*; build_run;
                compile_note(&job.stats)
compile_far_ask: fill FirstCall, state ASKED, spin until DONE;
                an output goes in pieces of 64 KiB, the first replacing
                the file, the others at their offset
first core:     main loop: compile_away_poll answers with the user's
                rights, takes DONE or FAILED, copies the figures
shell:          SHELL_JOB_BUILD waits; prints the build or the
                diagnostic
```

- The first core answers once per round of its main loop and does not
  sleep while a request waits; a shell that steps its own job also
  answers, since the main loop waits for it. A source read or a piece
  written holds it for at most about 60 ms on `tamxos-next`; the whole
  image and loader in one write each held it for a second.
- While a build runs away, `compile_busy` refuses every other compile
  of the first core with "the compiler is busy with a build on another
  core": the first core never waits for `compile` while its holder
  waits for the first core.
- A build's outputs are resolved against the working directory copied
  at its start, so a session that closes meanwhile changes nothing.
- Without a free core the build runs on the first core as before.

## Measured on tamxos-next

| | idle | during builds |
| --- | --- | --- |
| a build of the kernel on a core | – | 4.8 s, the image the seed's byte for byte |
| TCP echo, median of 20 | 2.61 ms | 1.88 ms |
| 4 MiB scp round trip | 17.7 s | 23.4 s, during four builds |
| the longest wait of the first core's main loop | – | about 66 ms |

## Tests

- `seed/src/lang/domain_tests.rs` and `test_domains` in
  `kernel/tamxl/tests/check_test.tmxl` (4901 to 4937): a program with
  two domains runs on the host; every rule above with its message.
- `kernel/tests/domain_test.tmxl`: the lock, freeing a stopped core's
  words, a kernel job, the refusal while a build is away, the first
  calls and the end of a build away.
- `scripts/build-load-test.ps1` on `tamxos-next`, after
  `selfhost-test`, with one SSH session kept open, since a build takes
  only seconds: `cores` showing the job, the TCP echo, another compile
  refused and another shell answering during a build, the image
  written, and a 4 MiB scp round trip idle and during builds that follow
  each other.

## Notes from later rounds

- The self-hosted parser makes `enter d do ... end` an `N_LOCKED` node
  with `FLAG_DOMAIN`.
- Host tests that ask the compiler from outside the domain wrap the
  calls in `enter compile`.
- A bootstrap from before M53 does not know `domain`: deploy with
  `-Bootstrap` or after a new `bootstrap-` release.
- M53b, M53c and M53d made the file system, the network and the desktop
  domains; `kernel/domain.tmxl` holds every domain and its order since
  M53b.
