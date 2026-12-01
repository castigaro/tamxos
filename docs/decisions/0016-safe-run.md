# ADR 0016 – Safe run: the checker as the sandbox

Status: accepted (M11)

## Context

Since M7 `run <test.tmxl>` compiles a program on TamXOs and calls it inside
the kernel, in ring 0, on the kernel stack, with every intrinsic and
every space available. A faulting program halts the whole system, a
looping one never returns, and nothing stops a program from reading a
port or writing a kernel static. TamXOs has no processes and no MMU
protection by design; the only boundary it can offer is the type
checker.

## Decision

- A program started by `run` runs on its own stack at the top of the run
  buffer and with a saved return context. An exception whose faulting
  address lies in the run buffer, and a timer tick that finds the program
  in its own code after its time limit, unwind to that context instead
  of halting: the shell reports the fault or the timeout and the kernel
  goes on. Exceptions elsewhere halt as before.
- `run` checks its program in a restricted mode: no `trust`, no
  `port@`, `mmio@` or `phys@` types, no `asm proc`, no `handler`, no
  `cpu` intrinsic but `pause`, no integer literal that becomes a pointer
  (0 stays null), and no access to the built-in statics `handler_stubs`,
  `kernel_end` and `sys_services` (writing the slot would let a program
  call any address). A program the restricted checker accepts holds no
  forged pointer and touches no hardware; what it can still do
  is index out of range, because TamXL v0 has no bounds checks, and
  that remains the documented limit of this sandbox.
- Programs get an output channel: the intrinsic `sys.write(p, n)` calls
  through a slot the environment fills, the built-in static
  `sys_services`. On TamXOs the slot points at a kernel procedure that
  accepts bytes from the program's own memory only and appends them to
  the session; `tamxlc run` on the developer machine points it at a thunk
  that discards the output. The slot exists in every program, so the
  kernel image is unchanged apart from eight bytes of bss.

## Consequences

- The development loop on TamXOs survives mistakes: a null pointer, a
  division by zero or an endless loop costs one `run`, not a container
  restart.
- The isolation is as strong as the checker and no stronger. Removing
  the escape hatches is cheap and nominal; bounding memory would need
  slices or fat pointers, which is a later language round. ADR 0001's
  research question gets a precise answer here: nominal labels take away
  privilege, they do not by themselves bound memory.
- Course programs can print, which lesson 15 uses.
