# ADR 0017 – Bounded run: memory checks for sandboxed programs

Status: accepted (M11b)

## Context

M11 removed every privilege from a `run` program through the restricted
checker, but TamXL v0 has no bounds checks, so an out-of-range index
can still read or write memory outside the program. Slices or fat
pointers would make bounds part of the type, which is a language round
of its own. The question is whether the sandbox can be closed now
without them.

## Decision

- In restricted mode the code generator emits a range check before
  every memory access the program makes: a load or store through a
  place (field, element, dereference), `mem.copy` and `mem.set` on both
  ranges. The address must lie in `[sys_low, sys_high)`, two built-in
  statics the environment fills with the run buffer's bounds (and the
  host harness with the mapping's). A failing check jumps through a
  third slot, `sys_trap`, which the kernel points at a procedure that
  records a bounds fault and unwinds like an exception; the shell reports
  `fault: bounds at 0x<address>`.
- The checks are a code-generation mode, not a type: the unrestricted
  kernel image is unchanged, the restricted program pays two compares
  per access, and both compilers emit the same sequence so the byte
  comparison keeps holding for every root compiled in either mode.
- Static arrays with a constant index are checked at compile time by
  the checker in both modes ("index N is out of range for [T; M]"); that
  is the only bounds rule the checker gains, because it costs nothing.

## Consequences

- A stray index in a sandboxed program cannot read or write outside the
  run buffer, so the dev loop on TamXOs survives mistakes in a program:
  the checker takes away privilege, a two-compare software fault
  isolation bounds memory, and no MMU is involved.
- The bound is not a defence against a hostile program. The slots
  `sys_low`, `sys_high` and `sys_trap`, the program's stack with its
  return addresses and its code all lie inside the checked range, so an
  in-bounds write can redirect control or widen the bound, and the next
  access goes anywhere. Closing that needs the slots and the code outside
  the range (bounds and trap as patched immediates, text below
  `sys_low`), checks on indirect call targets and protected return
  addresses; it is recorded as open work. On the home server everyone who
  may log in may also `build` and `install` a kernel, so the sandbox's
  job is robustness, not isolation between users.
- The check bounds memory, not objects: an index that lands in another
  of the program's own arrays is still unchecked. Object bounds remain
  the slice round.
- Programs that index the kernel's memory on purpose were never valid
  `run` programs; the kernel's own tests run through `test` unchecked.
