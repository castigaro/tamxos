# ADR 0004 – Toolchain: everything by hand, Rust only as the seed

Status: accepted (M0)

## Context

The user chose "nothing from outside, all by hand": no Limine or GRUB, no GNU
as or ld, no libc. A first compiler must still be written in an existing
language.

## Decision

- The seed compiler is written in Rust, std only, no crates, and is the only
  external toolchain. It contains the x86 encoder, the assembler, the TamXL
  front end, the code generator and the image writer.
- Allowed runtime pieces: Docker, QEMU (the machine), SeaBIOS (firmware), the
  browser (desktop client runtime).
- The seed is retired at M6 when the compiler is rewritten in TamXL.

## Consequences

- Encoder test vectors are derived by hand from the Intel SDM; an external
  assembler would only ever be used as a test oracle, never in the build.
- Builds run inside the Docker build on the server; the developer machine
  needs only Rust for the seed's tests and an in-process execution harness.
