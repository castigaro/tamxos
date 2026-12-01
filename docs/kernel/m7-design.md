# M7 design – developing on TamXOs

After M6 TamXOs builds and installs itself. M7 moves the daily loop onto
the system: tests run on TamXOs, several developers (or scripts) can be
logged in at once, and the language gets a complete manual in English and
German. The ground rules of `docs/kernel/m1-design.md` apply.

## Target

- `run <test.tmxl>` in the shell compiles a host-style test (a program with
  `kmain(u: u64) -> u64`) from the disk with the compiler in TamXL,
  executes it in the kernel and prints `result: N`, exactly as `tamxlc run`
  does on the developer machine. `scripts/dev-test.ps1` uploads the tree
  and runs every test under `kernel/**/tests/` on TamXOs.
- The SSH server takes up to four sessions at a time, each with its own
  shell or scp transfer; `scripts/ssh-test.ps1` opens two sessions side by
  side and checks that both answer.
- `docs/language/` is a complete reference of TamXL; `docs/de/` mirrors
  every documentation page in German (ADRs stay English).

## Running tests on TamXOs (lead)

`kernel/tamxl/run.tmxl`:

```
proc run_program(root: @u8, len: u64) -> bool in any    -- loads, checks (kmain not required), generates with ENTRY_HOST into run_buf, relocates and calls the stub
proc run_result() -> u64 in any
```

The buffer `run_buf` is a static of 192 MiB (the container gives the
machine 512 MiB): the blob first, the test's bss behind it; a test that
includes the shell carries the compiler, the build and the run buffers
of its own and needs more than 100 MiB.
Relocations are patched with the buffer's address; the stub is called
through a procedure-typed static whose slot is overwritten with the
buffer address (`trust @u64`), as `gen_test.tmxl` does. The test runs on the
kernel stack with interrupts enabled; it has its own statics and cannot
reach the kernel's, but it also must not touch hardware (the host tests
never do). The shell prints `checked: ...` and `result: N`, or the
diagnostic. Errors inside the test (a page fault) end in the kernel's
exception handler like any other.

## Several SSH sessions (agent A)

`kernel/ssh/ssh.tmxl` keeps every per-session value in `record SshSession`
(packet state, state machine, channel, windows, input queue, shell output
buffer, the `Shell` and the `ScpSession`, rekey and auth counters, the
key-exchange state that today lives in `kex.tmxl` statics) and holds
`SSH_MAX_SESSIONS = 4` of them in a static array. `ssh_poll` accepts while
a slot is free and polls every active session; a fifth client is closed at
once. The random pool, the host key and the authorized key stay global.
`ssh_selftest` and the counters keep working. `scripts/ssh-test.ps1`
replaces the "second session refused" step by: hold one session (raw TCP),
run `version` in a second one (must answer), open a third and fourth with
`-tt` sessions that run `uptime`, and check the fifth is refused. The exec
tail, the rekeying and the scp transfers must keep passing their tests.

## Language manual (agent B, English; agent D, German)

`docs/language/` becomes a reference with these pages, each standing on
its own and cross-linked from `overview.md` (which turns into the index
and the one-page tour): `lexical.md` (characters, comments, tokens,
literals, newlines and parentheses, keywords), `grammar.md` (the full
grammar in EBNF with precedence), `types.md` (integers, bool, `str`,
pointers with spaces, records and layout, arrays, procedure types,
contexts, big-endian storage, `frame@`), `declarations.md` (`use`,
`record`, `const`, `static` and initializers, `proc`, `asm proc`,
`handler`, the built-ins `handler_stubs` and `kernel_end`), `statements.md`
(binding and mutation, blocks, `if`, loops, `return`), `expressions.md`
(operators, casts, `trust`, `sizeof`, `embed`, constant folding rules),
`checker.md` (what the checker enforces: spaces, contexts, mutability,
value types, literal pointers, frame escapes, the error texts),
`codegen.md` (calling convention, stack frames, loads and stores per
space, the entry stubs, the image layout), `intrinsics.md`, `asm.md` (the
assembler dialect), `tooling.md` (`tamxlc` on the developer machine, the shell
commands `parse`, `check`, `build`, `install`, `run` on TamXOs, host tests)
and `style.md` (the project's conventions: one-sentence comments,
`_print` procedures, static buffers, hooks for tests). The source of truth
is the compiler (`seed/src/lang/`, `kernel/tamxl/`); every claim is
checked against it, examples come from the kernel and compile.

The German pages under `docs/de/language/` follow the English ones page
for page; `docs/de/` also carries `README.md`, `roadmap.md`,
`boot/protocol.md` and `kernel/*-design.md`.
