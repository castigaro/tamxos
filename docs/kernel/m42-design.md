# M42 – Bounds checks in the language

ADR 0057 decides the shape; this page holds the details. Version 0.19.0.

## The pieces

| File | What |
| --- | --- |
| `seed/src/lang/sema.rs` | `index_proven`, `file_blob`, `loop_bounds`; `Checked.index_checks` (file blob, line, end allowed) and `index_proven`; `sys_index` in `SANDBOX_STATICS` |
| `seed/src/lang/codegen.rs` | `check_index` after the index, `emit_index_blocks` after the trap block |
| `seed/src/host.rs` | the stack thunk keeps the host's registers and stack in memory; `INDEX_THUNK` copies the fault and comes back through it; `run` returns `fault: index …` as its error |
| `kernel/tamxl/check.tmxl` | `ck_index_proven`, `ck_file_blob_of`, `ck_bound_*`; a checked `N_INDEX` holds its file blob plus one in `c` and the end flag in `d` |
| `kernel/tamxl/gen.tmxl` | `gen_check_index`, `gen_index_blocks`, `GEN_SYS_INDEX` |
| `kernel/tamxl/run.tmxl` | `IndexFault`, `run_index_trap` (since M85c in `kernel/arch/x86/switch.tmxl`), `run_index_info`, `RUN_INDEX`; `run_load_into` takes the target for `sys_index` |
| `kernel/proc.tmxl` | `proc_index_trap`, `proc_index_gate`, `PROC_WHY_INDEX` (9), `PROC_END_INDEX` |
| `kernel/main.tmxl` | `kernel_index_fault`, set as `sys_index` first in `kmain` |
| `kernel/shell.tmxl` | `run`'s and `test`'s line for `RUN_INDEX`, `index` in `ps` |
| `seed/src/lang/index_tests.rs` | proofs, checks, the end rule, the fault line, the restricted name |
| `kernel/tamxl/tests/gen_test.tmxl` | the seed's bytes for every snippet; `test_index_run` |

## The proofs

The checker keeps, per `for` statement, the counter's local and the
constant end while it checks the body, when the counter cannot start
below 0: its type is unsigned, or the start is a constant of at least
0. An index that names such a counter is proven when the end is at most
the array's length. The other rules look at the index alone:

| Index | Proven when |
| --- | --- |
| type `u8` | the length is above 255 |
| type `u16`, `u16be` | the length is above 65535 |
| type `u32`, `u32be` | the length is above 4294967295 |
| `e & C`, `C & e` (unsigned) | `C` is below the length |
| `e % C` (unsigned) | `C` is 1 to the length |

The code keeps narrow values narrow (loads zero-extend, arithmetic and
casts normalize), so a `u8` value really is below 256.

## The code

```
...                      -- the array's address, pushed
...                      -- the index into rax
cmp rax, N               -- 48 83 F8 ib below 128, 48 3D id below 2^31, else mov rcx, imm64; cmp rax, rcx
jae check_k              -- 0F 83 rel32; ja (0F 87) for &a[i]
...
ret                      -- the procedure's end, then its sandbox trap block
check_k:
mov ecx, line            -- B9 id
mov rdx, N               -- 48 C7 C2 id
jmp tail                 -- E9 rel32
tail:
push rax                 -- the index
push rdx                 -- the length
push rcx                 -- the line
lea rax, [rip + file]    -- the file's base name, a str
push rax
lea rcx, [rip + sys_index]
call [rcx]               -- never returns
```

The target sees the four values as a procedure's arguments, the index
first: `kernel_index_fault(i, n, line, file)`. The asm targets read them
at `[rsp + 8]` (file) to `[rsp + 32]` (index) and keep them in an
`IndexFault` record of that layout.

## Who answers

| Where | Target | Outcome |
| --- | --- | --- |
| the kernel | `kernel_index_fault` | `kernel: fault: index I out of range N at F:L` on the serial port, the core halts |
| `run`, `test` | `run_index_trap` | `fault: index I out of range N at F:L` in place of `result:` |
| `start`, first core | `proc_index_trap` | the line in the log, `ps` shows `index` |
| `start`, another core | `proc_index_gate` | the mailbox's `ret` holds the address of the pushed values, `why` is 9; the first core logs as above |
| `tamxlc run` | `INDEX_THUNK` | the line as the command's error, exit code 1 |

A process's values stay on its own stack until the first core has logged
them, since the region is reused only by the next `start`.

## Size and speed

| | M41 | M42 |
| --- | --- | --- |
| kernel sectors | 4145 | 4333 (+4.5 %) |
| index checks / proven | – | 2313 / 378 |
| `build tamxos.toml` on TamXOs | 4.0 to 4.4 s | 4.1 to 4.5 s |
| the 107 host tests on TamXOs (`dev-test`) | 168.8 s | 169 s |

## Tests

- `index_tests` in the seed: every proof rule and its limits, the fault
  line with a negative index, the end rule, a record's array behind a
  pointer, pointers and `str` bytes unchecked, `sys_index` refused in
  restricted mode, one blob per file.
- `gen_test`: the seed's bytes of every snippet (regenerated), the
  symbol table with `sys_index`, `test_index_run` with a thunk that
  returns the index; the sandbox snippets that went past an array now
  go through a pointer, since the index check would stop them first.
- `run_test` 38: `run_index_trap` with what the check pushed.
- `run-safety-test`, `proc-test` and `smp-test` end a program at an
  index past its array under `run`, `test`, `start` and on a core.
- The course's examples and solutions keep their results.

## Notes from later rounds

- Every computed index into `[T; N]` with `N` above 0 is checked unless
  the checker proves it; `&a[i]` may take `i` = `N`. `sys_index` is the
  eighth built-in static.
- Rule: both compilers must give the same bytes (`selfhost-test`), and
  `kernel/tamxl/tests/gen_test.tmxl` holds the seed's bytes of every
  snippet; regenerate them with a scratch tool over the seed library
  when the code changes.
- A bootstrap from before M42 does not know `sys_index`: deploy with
  `-Bootstrap` or after a new `bootstrap-` release.
