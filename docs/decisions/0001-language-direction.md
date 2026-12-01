# ADR 0001 – Language direction: spaces and contexts on a conventional core

Status: accepted (M0)

## Context

TamXOs is written in its own language. The user asked for "something of its
own" rather than a Rust, C or Python look-alike. Three advisors (language
design, kernel engineering, compiler bootstrapping) evaluated four
directions: regions instead of ownership, messages instead of calls, a tiny
core plus macros, and a familiar base with distinctive details.

## Decision

A conventional imperative core (integers, records, pointers, procedures)
carries two nominal labels checked by a subset rule and no inference:

- Spaces on pointers (`mem@`, `port@`, `mmio@`, `phys@`) say where bytes live
  and dictate code generation (port accesses become `in`/`out`, mmio accesses
  are emitted once and in order, physical addresses cannot be dereferenced).
- Contexts on procedures (`boot`, `irq`, `thread`, `any`) say when code runs;
  a procedure may only call procedures of its own context or `any`.

`=` binds names, `<-` is the only mutation. Novelty lives in the type checker,
never in the code generator.

## Consequences

- The seed compiler stays small (about 7k lines of Rust) and the labels cost
  about 1.5k lines when the compiler is rewritten in TamXL.
- Regions become "spaces with a lifetime" (M2), constant-time crypto becomes
  a `secret@` space (M3), capabilities can become unforgeable spaces later.
- Messages-as-architecture and Forth-style cores were rejected as language
  foundations: the first needs linear types and a managed runtime, the second
  is untyped and hard to audit for TCP and crypto code.
- The compiler logs what the checker caught. If the log stays empty after M2
  the idea has failed honestly and the language still works as a conventional
  systems language.
