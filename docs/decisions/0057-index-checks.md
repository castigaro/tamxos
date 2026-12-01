# ADR 0057 – Index checks in the language

Status: accepted (M42)

## Context

TamXL checked an array index only when it was a constant (ADR 0017); a
variable index ran unchecked, in the kernel and in programs alike, and a
restricted program was only kept inside the run buffer, not inside its
array. An index one past the end wrote into whatever static followed.
Roadmap 3 asks the checker to prove what it can and the code to check the
rest, in both compilers, with the place of a failure named.

## Decision

- **What is checked.** Every index into an array type `[T; N]` with
  `N > 0` – a static, a local, a field, an element, an arena – whose
  index is not a constant. An index through a pointer (`p[i]` with
  `p: @T`) and into a zero-length array such as the bytes of a `str`
  has no bound and stays unchecked.
- **What the checker proves.** No check is emitted when the index
  - is a `for` counter whose range ends at a constant of at most `N`
    and starts at a value that cannot be negative (an unsigned counter, or
    a constant start of at least 0), used in the loop's own body;
  - has a type whose largest value is below `N` (a `u8` into 256
    elements or more, a `u16` into 65536 or more);
  - is `e & C` with a constant `C` below `N`, or `e % C` with a
    constant `C` from 1 to `N`, both unsigned.
  The proofs are local: no data flow, no ranges of variables, nothing
  that would need the checker to follow assignments. Novelty stays in
  the checker; the code generator only asks whether an index carries a
  check.
- **The address of the end.** `&a[i]` may take `i` up to `N`: the
  address just past the last element is the end of a range, as in
  `mem.set(&buf[n], 0, 64 - n)`; a load, a store or `&a[i].field`
  needs `i` below `N`.
- **The check.** With the index in `rax`: `cmp rax, N` and `jae` (`ja`
  for the end) to a block after the epilogue, one per check, `mov ecx,
  line; mov rdx, N; jmp tail`; the procedure's tail pushes the index,
  the length, the line and the base name of the source file as a `str`
  and calls through a new built-in static `sys_index`. A negative index
  is a large unsigned one and fails the same way.
- **Who answers.** The kernel points `sys_index` at
  `kernel_index_fault` first thing in `kmain`: it writes `kernel:
  fault: index <i> out of range <n> at <file>:<line>` on the serial port
  and halts the core. `run` and `test` fill a program's slot with
  `run_index_trap`, which ends the program with the same line instead
  of a result; `start` with `proc_index_gate`, which ends the process
  (`ps` shows `index`) with the line in its log, also on another core,
  where the mailbox carries the address of what the check pushed.
  `tamxlc run` ends with the same line as its error. A restricted
  program may not name `sys_index`, like the other built-in statics.
- **The file's name.** Each file that has a check gets one blob with
  its base name, made at its first check, in the same order in both
  compilers, so the image TamXOs builds stays the seed's byte for byte.

## Consequences

- The kernel has about 2300 checks and 380 proven indexes; it grew by
  4.5 % (4145 to 4333 sectors), and its build of itself on TamXOs takes
  as long as before within the noise (4.0 to 4.5 s).
- Five places in the kernel used the address of an array's end and now
  rely on the end rule; no out-of-range access turned up in the tests.
- A bug that indexes past an array halts the kernel with its place
  instead of corrupting a neighbour; for a network parser that is a
  denial of service rather than a write into foreign memory.
- A bootstrap from before M42 does not know `sys_index` and cannot build
  the kernel; a deploy then needs `-Bootstrap` from `scripts/bootstrap.ps1`.
