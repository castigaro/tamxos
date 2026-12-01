# ADR 0011 – The compiler in TamXL: a port of the seed on static arenas

Status: accepted (M6b)

## Context

Self-hosting means a TamXL compiler that runs on TamXOs and produces the
same image the Rust seed produces. TamXL v0 has no heap, no growable
containers, no tagged unions and no strings beyond `str` literals, while
the seed leans on `Vec`, `HashMap`, `enum` and `String`.

## Decision

- The compiler is a port, not a redesign: each Rust module becomes one
  TamXL module with the same procedures (`lexer.rs` → `lexer.tmxl`,
  `parser.rs` → `parser.tmxl`, `encode.rs` → `x86.tmxl`, ...), the same decision
  order and the same user-visible error texts. Novelty stays in the type
  checker of the seed until the port is complete; the port's job is to
  reproduce the seed byte for byte.
- Data lives in static arenas addressed by index: a string arena with name
  interning, a token arena per file, one node arena for the whole program
  (`AstNode`, 64 bytes, children and lists as indices, 0 = none), a file
  table, and later the type and symbol tables of the checker. The arenas
  are bss, so the image does not grow by them; the kernel needs about
  28 MiB of bss and the container gives it 256 MiB.
- Errors are a single first-error record (`diag.tmxl`) with file, line and a
  message built from pieces; procedures return `false` and callers
  propagate. The compiler never prints; the shell does.
- Sources come from TamFS through a read hook, so host tests run the same
  code on embedded or literal sources, and the differential check against
  the seed compares the seed's tokens and syntax trees with the port's
  arenas over every kernel file.
- The compiler lives in the kernel image under `kernel/tamxl/` and is
  driven from the shell (`parse <file>` now, `build` later); there is no
  process model yet, so the compiler is a kernel module like everything
  else.

## Consequences

- Round 1 of M6b delivers the front end and the encoder; the checker, the
  code generator, the assembler and the image writer follow in the same
  style.
- Capacities are fixed (2 MiB of strings, 16384 names, 131072 tokens per
  file, 262144 nodes, 256 files) and reported as errors when exceeded;
  the kernel uses roughly a third of the node arena.
- When the port can reproduce the seed, the question of new language
  features for the compiler itself (tagged unions, `match`, arenas) comes
  back with real call sites behind it.
