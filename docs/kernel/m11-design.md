# M11 design – safe run

M11 makes `run` survive faults and endless loops, checks run programs in
a restricted mode, and gives them an output channel (ADR 0016). The
compilers change in lockstep as always; the kernel part is the run
module, two hooks and the shell.

## Language and compilers (seed: agent A; port: agent B)

- Intrinsic `sys.write(p: @u8, n: u64) -> u64`: a third namespace `sys`
  next to `cpu` and `mem` (shadowing rule as for the others). Lowering,
  exactly: `gen_expr(p)`; `push rax`; `gen_expr(n)`; `push rax`; `lea
  rax, [rip + sys_services]` (a rip fixup to the built-in static); `mov
  rax, [rax]`; `call rax`; `add rsp, 16`. The result is in `rax` like any
  call.
- Built-in static `sys_services : u64`, appended after `kernel_end` in
  `collect_statics` (reserved name like the other two), zero-initialized
  (bss). The code generator resolves `Sym::Static` for it as for every
  static; the host harness and the kernel fill the slot after loading.
- Restricted mode: the checker gets a flag (seed `check_with(prog, dir,
  require_entry, restricted)`, port `static check_restricted : bool` set
  by the caller before `check_program`). With the flag, these are errors
  with the texts verbatim: `trust` → "trust is not allowed in a run
  program" (at the `trust` line); a pointer type with space `port`,
  `mmio` or `phys` anywhere a type is resolved → "port@, mmio@ and phys@
  are not allowed in a run program" (at the line of the type's use);
  an `asm proc` → "asm procedures are not allowed in a run program" (at
  the proc's line); a `handler` → "handlers are not allowed in a run
  program"; any `cpu.*` intrinsic except `cpu.pause` → "cpu intrinsics
  are not allowed in a run program" (at the call's line); any name that
  resolves to `handler_stubs`, `kernel_end` or `sys_services` (read, write,
  `&`) → "the built-in statics are not available in a run program" (at the
  name's line, checked where the name resolves, before its type is
  recorded); an integer literal other than 0 in a pointer position,
  including static and constant initializers → "integer literals cannot
  become pointers in a run program" (at the literal's line, before the
  existing rule for procedures). `mem.copy`, `mem.set`, `sys.write`,
  `embed` and `secret` stay allowed. The checks happen where the construct is
  checked, before its other rules (so a restricted program with `trust`
  reports the restriction, not a type error inside it).
- Seed command line: `tamxlc check --restricted <file>` and `tamxlc run
  --restricted <file>`; the host harness fills `sys_services` with the
  address of a thunk it writes into the spare 4096 bytes of the mapping
  (`31 C0 C3`: `xor eax, eax; ret`), so `sys.write` returns 0 there and
  prints nothing. The seed's host tests run a program that calls
  `sys.write` and gets 0 back.
- Tests: seed sema tests for every restricted rule (accepted without the
  flag, rejected with it) and for `sys.write`'s signature; a host test
  for the lowering bytes and the thunk; port `check_test.tmxl`,
  `gen_test.tmxl` (bytes from the seed), `run_test.tmxl` (restricted mode
  through `run_set_restricted`, see below), the differential check.
- Manual: `intrinsics.md` (`sys.write`), `tooling.md` (`--restricted`,
  what `run` does on TamXOs: own stack, faults, the time limit, the
  output), `checker.md` (the restricted rules and texts), `codegen.md`
  (the lowering, the built-in static), `declarations.md` (the third
  built-in), `overview.md`; German pages follow.

## Kernel (agent C)

### Hooks

- `kernel/arch/x86/exceptions.tmxl`: `static exception_recover : proc(@IrqFrame) ->
  bool in irq = exception_recover_unset`; `exception_report` calls it
  first and returns when it answers true (the handler then returns and
  the stub's `iretq` continues at the patched frame). Everything else
  stays.
- `kernel/arch/x86/pit.tmxl`: `static pit_watchdog : proc(@IrqFrame) in irq =
  pit_watchdog_unset`, called by the tick handler after counting and
  before the EOI.

### Run module (`kernel/tamxl/run.tmxl`)

- Layout of the run buffer: blob at the start, the program's bss behind
  it, a guard of 4096 bytes, and the program's stack of `RUN_STACK_SIZE`
  (1 MiB) at the top of the buffer; `run_program` refuses a program whose
  blob + bss + guard + stack exceed the buffer ("the program needs N
  bytes, the run buffer holds M").
- `record RunContext kernel_rsp: u64 recover_rip: u64 stack_top: u64 end`
  in `static run_ctx`, and the asm procedure that calls the program:

  ```
  asm proc run_call(entry: u64) -> u64
      push rbx
      push rbp
      push r12
      push r13
      push r14
      push r15
      lea rcx, [rip + run_ctx]
      mov [rcx], rsp
      lea rax, [rip + .recover]
      mov [rcx + 8], rax
      mov rax, [rsp + 56]
      mov rsp, [rcx + 16]
      call rax
      lea rcx, [rip + run_ctx]
      mov rsp, [rcx]
      pop r15
      pop r14
      pop r13
      pop r12
      pop rbp
      pop rbx
      ret
  .recover:
      pop r15
      pop r14
      pop r13
      pop r12
      pop rbp
      pop rbx
      ret
  end
  ```

  (`[rsp + 56]` is the argument after six pushes and the return address;
  the TamXL convention passes it on the stack.) `run_program` sets
  `run_ctx.stack_top` to the 16-byte-aligned top of the buffer, fills
  `sys_services` (found through `gen_symbol_name`/`gen_symbol_value`:
  the slot holds the address of `run_write`), sets `run_active <- true`,
  `run_deadline <- arch_ticks() + RUN_TIME_LIMIT` (1000 ticks = 10 s),
  calls `run_call(base)` (since M85c `arch_run_call` in `kernel/arch/x86/switch.tmxl`), clears `run_active`, and reports: result,
  fault (`run_fault_vector`, `run_fault_error`, `run_fault_rip`,
  `run_fault_addr` for page faults) or timeout (`run_outcome`:
  `RUN_OK`, `RUN_FAULT`, `RUN_TIMEOUT`).
- `run_recover(f)`: when `run_active` and `f.rip` lies in
  `[run_base, run_base + run_cap)`: record the fault (vector, error, rip,
  `cpu.cr2()` for vector 14), set `run_outcome <- RUN_FAULT`, clear
  `run_active`, patch the frame (`f.rip <- run_ctx.recover_rip`, `f.rsp
  <- run_ctx.kernel_rsp`, `f.rflags <- f.rflags | 0x200`) and return
  true; otherwise false. The callee-saved registers come back through the
  pops at `.recover`, so the frame's register fields need no change.
- `run_watchdog(f)`: when `run_active`, `arch_ticks() >= run_deadline` and
  `f.rip` lies in the run buffer: `run_outcome <- RUN_TIMEOUT`, clear
  `run_active`, patch the frame the same way. A program caught inside a
  kernel service call is aborted at the next tick that finds it in its
  own code.
- `run_write(p: @u8, n: u64) -> u64`: the kernel side of `sys.write`;
  accepts only `[p, p + n)` inside the run buffer (else returns 0), caps
  `n` at 65536, and forwards to `static run_output : proc(@u8, u64) =
  run_output_unset` (the shell sets it to the session's write hook).
- `run_program(root, len, restricted: bool)` runs the checker with
  `check_restricted <- restricted` (and resets it afterwards); the shell
  command `run <file>` passes true, the new command `test <file>` passes
  false for the kernel's own tests (they use `trust`, hardware spaces
  and `cpu` intrinsics, because they test kernel modules); fault recovery
  and the time limit apply to both. `check` and `build` stay unrestricted.
- `main.tmxl` installs the hooks after `run_set_buffer`:
  `exception_recover <- run_recover`, `pit_watchdog <- run_watchdog`.

### Shell

- `run <file>` and `test <file>` (same mechanics, `test` unrestricted): before the call `run_output <- s.write`-style forwarding
  (a procedure that appends to the current shell's output hook); after
  it, `result: N`, or `fault: #PF at 0x... (address 0x...)` (vector names
  for 0, 6, 13, 14, others as `#<n>`), or `timeout after 10 s`. Output the
  program wrote appears before the result line.
- `help` text of `run` mentions the limits.

### Test (`scripts/run-safety-test.ps1`, agent C)

Uploads four programs under `tests/run/` on the disk (created by the
script in a staging directory, not in the repository's kernel tree):
`hello.tmxl` (writes "hello from TamXOs\n" with `sys.write` and returns
7), `fault.tmxl` (dereferences a null pointer after writing "before\n"),
`loop.tmxl` (loops forever), `forbidden.tmxl` (uses `trust`); runs each with
`run` over SSH and expects: the hello text and `result: 7`; `before` and
`fault: #PF`; `timeout after 10 s` within about 12 s; the restriction
error text. After each, `version` must still answer. The script joins
the server suite; `dev-test.ps1` switches to `test <file>` for the
kernel's tests (they are kernel code and use `trust`), and all 34 must
keep passing.

## Course (agent D, after A)

Lesson 15 "Output and limits": `sys.write`, what happens on a fault and
a timeout (with the real shell texts), the restricted mode and the error
texts, why the sandbox stops at bounds, and a small interactive-looking
program that prints a table; three exercises with solutions. The README
and the appendix follow; the German pages follow.
