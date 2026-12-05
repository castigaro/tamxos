# ADR 0145 – The AArch64 emitter keeps the top of the machine in registers

Status: accepted (1.17.1)

## Context

The lowering drives a stack machine (ADR 0129): the accumulator, a
second register and pushes of 16 bytes. The AArch64 emitter of M87
(ADR 0130) took it literally: every binary operator stored its left
operand to the stack and loaded it back, and every floating-point
operation moved its operands from x0 and x1 into d0 and d1 and its
result back (ADR 0111: values live in the accumulator, SSE only inside
one operation).

On the real Pi 400 an integer loop of 20 million rounds took 750 ms
against 170 ms on `tamxos-next`, an f64 loop 4770 ms against 260 ms
(at 600 MHz, as 1.18.1 found out).
The Cortex-A72 pays for every transfer between the general and the
floating-point registers and for a store and load on every operator's
path, and TamX Invaders, which draws with f64, was not smooth. Roadmap
8 plans a performance pass of the AArch64 code generator for M96.

## Decision

- **The lowering stays as it is**; the AArch64 emitter of both
  compilers keeps the top of the machine in registers between
  operations of straight-line code:
  - a **push is held back** while its value lies in a register; the
    next value then goes to the other register (x0 or x1), and a pop
    takes the held-back value without touching memory;
  - `pop_left` leaves the left operand **on the stack** until the
    operator pops it straight into the register it needs, an x or a d
    register;
  - an **f64 stays in d0 or d1**: loads of an f64 local, field or
    element go to a d register, arithmetic leaves its result in d0,
    stores and pushes write the d register, and only a consumer that
    needs an integer register moves it out with `fmov`;
  - operators, stores, index checks, conversions and the narrowing work
    on whichever register holds their operands.
- **Settling:** every label the lowering binds (`join`), every jump,
  branch and call, and every operation that knows only the plain shape
  first brings the machine back to it: no push held back, the
  accumulator in x0, a live second value in x1. No value lies in a
  register across a label, a branch or a call, so the kernel's FPU
  rules of ADR 0111 hold: only programs use d0 and d1, the kernel
  refuses floating point, and preemption saves a program's FPU state
  as before.
- The accumulator is dead after `store` and `store_frame`, as the
  lowering never reads it there.
- Both compilers make the same decisions in the same order, so they
  keep giving the same bytes; the x86 emitter does not change.
- `f32` keeps living in x registers (its operations move through s0
  and s1 as before), since neither the Pi's programs nor the course
  depend on its speed.

## Consequences

- On the real Pi 400 at the same 600 MHz the integer loop takes 570 ms
  instead of 750 and the f64 loop 1300 ms instead of 4770; at 1800 MHz
  190 and 430 ms. The Pi's kernel image is 12 % smaller.
- Corrected in 1.18.1: the first measurements compared 600 MHz before
  with the firmware's start-up turbo at 1800 MHz after (190 against 750
  ms, 430 against 4770), and the Pi's build times (7.4 s against 11 s)
  were taken at an unknown clock. The firmware runs the cores at their
  least unless the system asks for more; since 1.18.1 the kernel asks
  for the most at boot.
- ADR 0111's "SSE only inside one operation" stays true for x86; on
  AArch64 d0 and d1 may hold an f64 between operations of straight-line
  code of a program.
- Tests: the seed's listing tests, `gen_a64_test` with the seed's
  bytes of every snippet, `arm-host-test`, `cross-selfhost-test`,
  `selfhost-test` on `tamxos-next` and on the real Pi.
