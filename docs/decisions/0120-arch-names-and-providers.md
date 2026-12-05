# ADR 0120 – Portable files call arch_* names; a provider chooses

Status: accepted (1.6.0)

## Context

M85 splits the kernel into a portable part and an x86 part (ADR 0119,
[roadmap8.md](../roadmap8.md)). A survey after M84 found 49 of 200
kernel files with x86-only constructs, and a few small services that
many portable files `use` directly: `pit.tmxl` (29 users, ticks),
`serial.tmxl` (27, COM1), `domain.tmxl` (13, the GS base MSR),
`ssh/random.tmxl` (12, rdrand and rdtsc) and `rtc.tmxl` (5, CMOS). Any
portable file that reaches one of them fails `tamxlc check --target
aarch64`.

TamXL has no declarations without a body. Its names are global: a
program is its root files and every file they `use`, and a procedure
may be called from any file of the program, whether or not the caller
`use`s the file that declares it (declarations.md).

## Decision

- **Portable files call `arch_*` procedures by name** and never `use` the
  file that implements them. M85a brings `arch_serial_init`,
  `arch_serial_out`, `arch_ticks`, `arch_tick_hz`, `arch_clock_read`,
  `arch_entropy_has`, `arch_entropy`, `arch_cycles` and `arch_core_word`.
- **A provider file defines them**, and every program uses exactly one:
  `kernel/arch/x86/arch.tmxl` for x86 (it `use`s `uart.tmxl`,
  `entropy.tmxl`, `gsbase.tmxl`, `pit.tmxl` and `rtc.tmxl`) or
  `kernel/arch/test/arch.tmxl` with stand-ins for host tests. The
  kernel's root `kernel/main.tmxl` uses the x86 provider; M85c gives
  each target a root file of its own.
- **Only a provider `use`s an implementation.** No other file, x86 or
  portable, `use`s `pit.tmxl`, `rtc.tmxl` or a file under
  `kernel/arch/x86/`; x86 files that call `timer_us` and the like rely on
  the provider of their program.
- **Host tests choose:** a test of portable code uses the stand-ins, a
  test that reaches x86 code beyond the `arch_*` names uses the x86
  provider. Two providers in one program define every name twice, so the
  compiler catches the mistake.
- **Hooks were the alternative:** procedure statics set at boot, with
  defaults, need no provider. They lose twice: a procedure static never
  freezes, so domain code may not read it (`domain_owner` runs in every
  domain, `arch_entropy` in `rand`), and a forgotten hook is a silent
  default instead of an "unknown name".

## Consequences

- A lone portable file no longer checks by itself; `tamxlc check` takes
  the provider as a second root (`tamxlc check kernel/fs.tmxl
  kernel/arch/test/arch.tmxl`). The VS Code extension adds the x86
  provider when a file's uses reach none.
- The stand-ins answer as the host did before: no timer, no clock, no
  hardware random source, the core word 0. A test with the stand-ins
  lets time pass through `arch_test_ticks`, and the random pool takes
  the jitter path over a counter.
- `serial.tmxl`, `domain.tmxl` and `ssh/random.tmxl` become portable;
  with the stand-ins they, `klog.tmxl`, `blk.tmxl` and `fs.tmxl` pass
  `tamxlc check --target aarch64`.
- The seed test over `use` lines and the move of the processor layer
  under `kernel/arch/x86/` follow in M85c.
