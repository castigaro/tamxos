# M84 – The target in both compilers (1.5.0)

The first round of [roadmap 8](../roadmap8.md): every build names the
machine it is for, and both checkers refuse what that machine lacks. The
decision is ADR 0119; the language rules are in
[checker.md](../language/checker.md#targets) and
[tooling.md](../language/tooling.md).

## Files

| File | Holds |
| --- | --- |
| `seed/src/target.rs` | `Target` (`X86_64`, `Aarch64`), `Target::parse`, `Target::name`, `no_code_generator` |
| `seed/src/lang/sema.rs` | the checker's `target`, `check_for`, `check_kernel_for`, `X86_ONLY_CPU`, `x86_only` and the refusals |
| `seed/src/build.rs` | `[kernel] target` in `produce`, `--target` in `run_host` |
| `seed/src/manifest.rs` | `string_or` for optional strings |
| `kernel/tamxl/check.tmxl` | `check_target`, `TARGET_X86_64`, `TARGET_AARCH64`, `target_name`, `ck_x86_only` and the refusals |
| `kernel/tamxl/build.tmxl` | `build_target`, `build_read_kernel`, `build_check_only` |

## The target

- A manifest without `[kernel] target` targets `x86_64`; a name other
  than `x86_64` or `aarch64` is "unknown target 'arm64'; use x86_64 or
  aarch64".
- `tamxlc check --target aarch64` checks for aarch64 and prints `checked
  for aarch64: …`; `tamxlc run --target aarch64` stops with "no code
  generator for aarch64 yet; this build only checks", after the check.
- A manifest build for aarch64 reads only `[kernel]`: it loads the
  sources, checks them as a kernel (floating point refused) for the
  target and stops with the same message. The compiler in TamXL does the
  same in `build_check_only`, so a TamXOs that builds an ARM manifest
  reports what the seed reports.
- On TamXOs the shell's `check` and `run` keep x86-64; they have no
  `--target`.

## The refusals

At the places where the restricted mode refuses its constructs, after
its rules:

- the type of a pointer in `port@` or `guest@`, at the line of its use;
- an `asm proc` or a `handler`, at its line;
- `cpu.lgdt`, `cpu.lidt`, `cpu.invlpg`, `cpu.cr2`, `cpu.cr3`,
  `cpu.set_cr3`, `cpu.rdtsc`, `cpu.rdmsr` and `cpu.wrmsr`, after the
  name is found, at the call's line (in TamXL the intrinsic numbers
  `INTR_LGDT` to `INTR_WRMSR`).

The message is `<what> x86-64 only; this build targets aarch64`.
`cpu.hlt`, `cpu.cli`, `cpu.sti` and `cpu.pause` stay, since AArch64 has
`wfi`, the DAIF mask and `yield`. `mmio@` and `phys@` stay too.

## Left for later

- The code generator stays one piece until M87, where the AArch64
  emitter shapes the split into a lowering and emitters.
- Atomics on 8-byte aligned fields only: with M87.
- `tamxlc check --target aarch64` on a kernel file fails today on the
  first x86 piece it reaches, often `domain.tmxl` and its MSR; M85
  splits the kernel so that portable files pass.

## Tests

- `seed/src/target.rs`: both names, a wrong one, the default.
- `seed/src/lang/sema_tests.rs` `aarch64_refuses_what_only_x86_64_has`:
  each refusal at its line, the portable intrinsics and `mmio@` and
  `phys@` accepted, the restricted mode reporting first.
- `seed/src/build.rs` `an_aarch64_manifest_checks_its_kernel_and_stops`:
  the stop after a clean check, a refusal from the kernel, a wrong name.
- `kernel/tamxl/tests/check_test.tmxl` 5201 to 5211: the seed's cases
  in the compiler in TamXL.
- Without the refusal for `port@`, the test of either compiler fails.
- Tier 1 with `selfhost-test` on `tamxos-next`: the image built on
  TamXOs equals the seed's byte for byte.

## Notes from later rounds

- M86b (1.7.1, ADR 0128): `asm proc` is no longer refused for aarch64;
  both checkers assemble its body in the dialect of
  [asm-a64.md](../language/asm-a64.md) and report its errors.
