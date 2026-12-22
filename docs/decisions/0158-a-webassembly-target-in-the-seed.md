# ADR 0158 – A WebAssembly target in the seed

Status: accepted (1.29.0); the user decided both exceptions below on 2026-12-22

## Context

The games of `tamxos-apps` – TamX Invaders, TamX Puck and TamX Mars –
run only on TamXOs. They are to run in a browser as well, unchanged,
behind the login of the portal, which builds a runtime for their
services. A program of TamXOs is portable code over `lib/sys.tmxl`: it
draws into its own pixels, makes its own sound and reaches the system
only through `sys.call` and `sys.write`. A compiler target that writes
such a program as a WebAssembly module, with `sys.call` as an import,
lets the same sources and their host tests run in the browser.

Two rules of the repository stand against the simplest way:

- **Features come complete** and **both compilers give the same bytes**:
  a feature enters the seed and the compiler in TamXL in one round, and
  `selfhost-test` and `cross-selfhost-test` compare their output.
- **From scratch**: the only external toolchain is Rust for the seed;
  the browser is an allowed runtime, Node is not named.

## Decision

**A target `wasm32` in the seed** (`tamxlc build --target wasm32
<file.tmxl> -o <file.wasm>`), with an emitter for the lowering of ADR
0129 (`seed/src/lang/codegen/wasm.rs`) and a module writer
(`seed/src/wasm/`), std only like the rest of the seed. No emitter
operation is new and no byte of x86 or AArch64 output changes; the
design page [wasm-design.md](../kernel/wasm-design.md) holds the
machine and the interface.

- **Values and memory:** values are `i64`, normalized as on x86;
  `f64` and `f32` are native; a pointer is an `i64` whose low 32 bits
  address a 32-bit memory, so records keep x86's layout. The memory
  holds a guard of 64 KiB at 0, the data, the statics and the stack;
  its end is exported as `heap_base`, above which the runtime serves the
  heap with `memory.grow`.
- **The machine:** the accumulator, the second register and the operand
  stack are locals of each function, the frames and the arguments lie
  on a stack in linear memory, as they do in x86's memory, so that `&`
  on a local or a parameter works unchanged.
- **Control flow** becomes blocks and loops: a backward target opens a
  loop, a forward target closes a block, and the two nest because every
  loop of TamXL is entered at its top. A dispatcher of `br_table` would
  handle any jump but hides the program's loops from the engine; the
  structure refuses a jump into a loop, which the lowering does not
  make.
- **Procedure values** are slots of a function table, called with
  `call_indirect`; every procedure has one type, `() -> i64`.
- **The interface** is the one the portal's runtime implements: imports
  `tamx.call(n, a, b, c) -> i64`, `tamx.write(p, len)` and
  `tamx.fault(kind, at)`, exports `memory`, `kmain(u) -> i64` and
  `heap_base`.
- **As start runs a program:** `build` checks in the restricted mode and
  generates the sandbox checks, here against the guard and the memory's
  end, which catch a null pointer; `--unrestricted` builds as `test`.
  Index checks are on in both, as on TamXOs. The checks cost about 15 %
  of the run time of the tests of TamX Mars.
- **Refused** at compile time with the line: `asm proc`, handlers,
  `port@`, `mmio@`, `phys@` and `guest@`, every `cpu` intrinsic but
  `cpu.pause`, `float.flags` and `float.clear_flags`, and an atomic on a
  field off its 8-byte boundary, as on aarch64. `float.set_rounding`
  faults for a mode other than nearest.
- **The test runtime is Node:** `scripts/wasm/run.mjs`, without npm
  packages, builds a program and runs it with every service answering
  0, as `seed/src/host.rs` does for x86, and prints `result: N`;
  `scripts/wasm/run.test.mjs` compares small programs with `tamxlc run`.

## The two exceptions, both accepted

**1. The target lives only in the seed.** The compiler in TamXL gets no
`wasm32`, so the rule "features come complete" and the comparison of
both compilers do not reach it.

- What it costs: TamXOs cannot build a module itself; a module comes
  from the seed on the developer machine, as the portal's build does.
  `selfhost-test` and `cross-selfhost-test` say nothing about the
  target; its correctness rests on the seed's tests, the Node tests and
  the host tests run as modules. A change to the lowering must keep the
  wasm emitter in step, which `cargo test` and the Node tests show.
- The alternative: a port to `kernel/tamxl/` – an emitter
  `gen_wasm.tmxl`, a module writer and `check --target wasm32` in the
  shell – of an estimated 1500 lines of TamXL, with the module's bytes compared
  between both compilers like the AArch64 images, a bootstrap release,
  and the compiler's tables and bss growing. It brings nothing to the
  browser, which loads a module built beforehand, and can follow in a
  later round if TamXOs should build modules.

**2. Node runs the tests.** "From scratch" names Rust for the seed and
the browser as a runtime, not Node.

- What it costs: Node (V8, the engine of Chrome and Edge, without a
  page) becomes a tool of the developer machine for this target, like
  QEMU for `tamxlc run --target aarch64`; without it the target's
  programs do not run there, and `cargo test` checks the modules'
  structure but runs none. Node runs the tests of the VS Code extension
  already (`node --test editors/vscode/test`); the exception widens its
  role from the editor to the compiler.
- The alternative: an interpreter of the WebAssembly the emitter writes,
  in the seed with std only, so that `tamxlc run --target wasm32` runs a
  module in-process as `host.rs` runs x86 code – an estimated 1500 lines that
  would test the module against an interpreter of the same author, not
  against the engine the games run in; or the tests in a browser page,
  the allowed runtime, which needs a person or a browser driver.

## Left out

- Threads: the memory is not shared, `SYS_THREAD` fails and `SYS_CORES`
  is 1. A shared, imported memory, passive data segments, an export per
  thread start and a stack per instance follow when TamX Mars needs
  them (the design page has the plan).
- The flags of floating point and rounding modes other than nearest,
  which WebAssembly does not have.
- memory64, SIMD, exceptions and tail calls, which the programs do not
  need, and the removal of procedures no one calls.

## Consequences

- The listings of every program, test, lesson and series file for both
  machines, restricted and not, and the images of the three manifests
  are byte for byte those of the seed before the target; nothing that
  TamXOs runs changes, and no bootstrap is needed.
- The games' sources and host tests run in Node as they run under
  `tamxlc run`; the portal builds its modules with the seed of this
  repository.
