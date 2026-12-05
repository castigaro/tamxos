# M11b design – bounded run

M11b adds memory range checks to restricted programs (ADR 0017) in both
compilers, the kernel's trap procedure and report, and a compile-time
check for constant indices. The ground rules of M11 apply; the sequences
are fixed here so the seed and the port stay byte-identical.

## Built-in statics

Three more reserved names after `sys_services`, in this order:
`sys_low : u64`, `sys_high : u64`, `sys_trap : u64` (all zero, bss). The
restricted checker's rule 6 covers them like the other built-ins. The
kernel fills `sys_low` with `run_base` and `sys_high` with `run_base +
run_cap`, and `sys_trap` with the address of `run_trap` (since M85c in `kernel/arch/x86/switch.tmxl`, its address from `arch_gate_run_trap`); the host harness
fills `sys_low`/`sys_high` with the mapping's start and end and
`sys_trap` with a second thunk that returns... (see below).

## Code generation in restricted mode (both compilers)

- The generator gets a `sandbox` flag (seed: `generate(..., sandbox:
  bool)` chosen by `run_host` when `--restricted` is given and by
  `compile_kernel` as false; port: `static gen_sandbox : bool` set by the
  runner next to `check_restricted`).
- Range check of the address in `rax` against `[sys_low, sys_high)` for
  an access of `width` bytes, emitted exactly as:
  ```
  lea rcx, [rip + sys_low]
  cmp rax, [rcx]
  jb trap
  lea rcx, [rip + sys_high]
  mov rcx, [rcx]
  sub rcx, width          -- width = 1, 2, 4 or 8 (imm32 form 48 83 E9 ib)
  cmp rax, rcx
  ja trap
  ```
  where `trap` is one label per procedure bound at the procedure's end
  after the epilogue: `lea rcx, [rip + sys_trap]; call [rcx]` (the trap
  never returns; the `call` keeps the faulting procedure's frame intact
  for the unwinder). With no checks in a procedure the trap block is not
  emitted.
- Where the check goes: in `gen_expr` for `Field`/`Index`/`Deref` loads,
  after `gen_addr(e)` and before `load`, with the loaded type's width;
  in `gen_stmt` Assign to a place that is not a local name, after
  `pop rcx` would clobber `rcx` – so the check runs right after
  `gen_addr(target)`, before `push rax`, with the stored type's width;
  for union literal assignment after `gen_addr(place)` with width 16 (8
  when the union has no payload); for `match`/`is` subjects after the
  subject's address is in `rax` with width 16 (8); for `mem.copy` and
  `mem.set` after the length is in `rax` and the two pointers are on the
  stack: the check becomes a range check `[p, p + n)` for each pointer:
  ```
  (after gen_expr(len): rax = n)
  mov rdx, rax
  mov rax, [rsp]          -- src for copy, value for set is not a pointer: for set only dst
  check_range(rax, rdx)
  mov rax, [rsp + 8]      -- dst
  check_range(rax, rdx)
  mov rax, rdx
  ```
  with `check_range(addr, n)`: `lea rcx, [rip + sys_low]; cmp rax, [rcx];
  jb trap; lea rcx, [rip + sys_high]; mov rcx, [rcx]; sub rcx, rdx; jb
  trap (n larger than the buffer); cmp rax, rcx; ja trap`. Loads of
  locals, parameters and statics by name need no check (they are the
  program's own words); `&place` computes an address without access and
  needs none; `sys.write` is checked by the kernel.
- Port and seed emit identical bytes; `jb`/`ja`/`jmp` use the 32-bit
  forms like every other jump.

## Checker (both compilers, both modes)

Indexing a `[T; N]` array (a static, local, field or element of array
type) with a constant index `i >= N` is "index i is out of range for
[T; N]" at the index's line. Pointer indexing is not checked.

## Kernel

- `run.tmxl`: fills the three new slots (`sys_low`, `sys_high`, `sys_trap`
  found by name like `sys_services`, the trap slot with the word of a
  procedure-typed static holding `run_trap`). The trap is reached by a
  `call` with the faulting address in `rax`, so `run_trap` is an asm
  procedure that records the address and the outcome and unwinds through
  `run_ctx` exactly like a fault:

  ```
  asm proc run_trap()
      lea rcx, [rip + run_fault_addr]
      mov [rcx], rax
      lea rcx, [rip + run_outcome]
      mov qword [rcx], 3
      lea rcx, [rip + run_ctx]
      mov rsp, [rcx]
      jmp [rcx + 8]
  end
  ```

  (`run_fault_addr` and `run_outcome` are the existing `u64` statics;
  `RUN_BOUNDS` is 3; `run_program` clears `run_active` after `run_call` (since M85c `arch_run_call`)
  returns, which it does through `.recover`.) The shell prints `fault:
  bounds at 0x<addr>`.
- `scripts/run-safety-test.ps1` gains `oob.tmxl` (writes through an index
  far outside a static array) expecting `fault: bounds at 0x...` and
  `version` afterwards; `dev-test.ps1` is unchanged (`test` is
  unrestricted).

## Host harness

`host.rs` fills `sys_low` and `sys_high` with the start and end of the
mapping and `sys_trap` with a second thunk `0F 0B` (`ud2`): the harness
cannot unwind, so a bounds violation ends the host process with an
illegal-instruction fault. Host tests therefore only check the emitted
bytes and run restricted programs that stay in bounds; the out-of-range
behaviour is verified on TamXOs by the safety script.

## Tests and docs

- Seed: codegen tests for the exact sequences (loads, stores, union
  literal, match subject, `mem.copy`, `mem.set`, the trap block once per
  procedure, no block without checks), a host test running a restricted
  program that stays in bounds and returns its value, sema tests for the
  constant index rule; `cargo test`; the kernel image unchanged except
  the three bss statics (+24, alignment as before).
- Port: `gen_test.tmxl` bytes from the seed, `check_test.tmxl`, `run_test.tmxl`
  (the sandbox flag set by `run_program(..., true)`), the differential
  check in both modes (add a restricted root).
- Manual: `codegen.md` (the sandbox sequences), `checker.md` (the index
  rule, rule 6 extended), `tooling.md` (`fault: bounds`), `declarations.md`
  (six built-ins), `overview.md`; lesson 15 gains a paragraph; German
  pages follow.

## Outcome

Implemented as specified, with these adjustments: no check is emitted
for any place that is a plain name (local, parameter or static), not
only for locals; `match`, `is` and the is-binding check their subject
once, with the union's size, before the tag compare; `mem.copy` checks
the source before the destination. The trap procedure writes the
statics `run_fault_addr_` and `run_outcome_` (the names without the
underscore are their getters). The host harness runs programs on an
8 MiB stack of their own at the end of the mapping, so that local
arrays lie inside the checked range there as well. Both compilers agree
on all roots with and without the sandbox flag.

One finding changed the claims of ADR 0017: the bound slots, the stack
with its return addresses and the code lie inside the checked range, so
an in-range write can widen the bound or redirect control, and a
program written to escape can. The checks therefore make `run` robust
against mistakes, not a defence against a hostile program; moving the
slots and the code out of the range, checking indirect call targets and
protecting return addresses is open work.
