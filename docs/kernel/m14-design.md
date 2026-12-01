# M14 design – arenas

M14 adds arenas with lifetimes (ADR 0020) to both compilers and converts
the compiler's own tables. This page is the contract between the seed
(agent A), the port (agent B), the conversion of the kernel (agent C) and
the documentation (agent D).

## Syntax (A and B)

- New keyword `arena`, the 39th, after `type`.
- Declaration at the top level: `arena NAME : [T; N] in L`. `N` is a
  constant expression of at least 1; `T` is any type with a size except
  a `secret` type. `L` is an identifier other than `boot`, `irq`,
  `thread` and `any`; the first arena that names `L` declares the
  lifetime. Arena names and lifetime names are global names like
  statics and procedures (a clash is the usual "already declared" error).
- Types: `NAME@T` where `NAME` is an arena. The parser accepts any
  identifier before `@` in a type; `mem`, `port`, `mmio`, `phys` and
  `frame` stay the built-in spaces, every other name must be an arena
  ("unknown space 'x'").
- Contexts: after `in` (procedures and procedure types) a lifetime name
  is accepted besides `boot`, `irq`, `thread` and `any`; any other name
  is "unknown context 'x'". Lifetimes may be used before the arena that
  declares them.
- Intrinsics, written like `cpu.` and `mem.`: `arena.new(A)` and
  `arena.new(A, n)` are expressions of type `A@T`; `arena.used(A)` is a
  `u64`; `arena.reset(L)` is a statement-level call without a value. `A`
  must name an arena, `L` a lifetime; `n` may have any integer type.
- Places: `A[i]` is an element like that of a static array (any integer
  index); `&A[i]` has the type `A@T`, `&A[i].f` the type `A@F`. An arena
  name is not a value on its own.

## Checker (A and B)

A type **holds a pointer into L** when it is `A@T` for an arena `A` of
`L`, or a record, union or array whose fields, case payloads or elements
hold one. Pointer targets and procedure types do not count.

1. Arena pointers behave like `@T` in every form: `p^`, `p[i]`, `p.f`,
   `&`, `==`/`!=`, the literal `0`, operands of `match` and `is`,
   arguments of `mem.copy` and `mem.set`. `A@T`, `B@T`, `@T` and
   `frame@T` are four different types.
2. Handing an `A@T` to a parameter of type `@T` is allowed and counted
   like the `frame@` hand-over; `tamxlc build` prints
   `checker: N arena pointers handed to mem@ parameters` after the
   `frame@` line when N > 0, and the shell commands `check` and `build`
   print the same sentence.
3. `trust` converts arena pointers to and from `u64` and other `mem`
   pointers (counted as every `trust`); between an arena pointer and a
   `phys@`, `mmio@` or `port@` type, in either direction, it is refused:
   "trust cannot convert between an arena pointer and phys@, mmio@ or port@".
4. Calls: `callable_from(callee, caller)` is true when the callee is
   `any`, when both contexts are equal, when the callee is `thread` and
   the caller `boot`, or when the callee is a lifetime and the caller is
   `boot` or `thread`. The existing message is used ("cannot call 'f'
   (context compile) from context any").
5. A parameter, result, local or expression whose type holds a pointer
   into `L` is allowed only in procedures `in L` and `in any`:
   "a pointer into lifetime L cannot be used in context C".
   `sizeof(T)` is exempt.
6. `arena.new`, `arena.used` and `A[i]` are allowed only in procedures
   `in L` for the arena's lifetime: "arena A can only be used in context L".
7. A static whose type holds a pointer into `L` is a **root** of `L`. It
   takes no initializer ("a root of lifetime L takes no initializer")
   and may be named only in procedures `in L`:
   "static s holds pointers into lifetime L and can only be used in context L".
8. `arena.reset(L)` is allowed only in `thread` and `boot` procedures:
   "arena.reset can only be used in context thread or boot".
9. A type may hold pointers into at most one lifetime, and an arena's
   element type only into the arena's own lifetime:
   "type T holds pointers into two lifetimes" and
   "arena A of lifetime L cannot hold pointers into lifetime M"
   (checked where the record, union, arena or static is declared).
10. Restricted mode (`run`) allows arenas; accesses through arena
    pointers get the sandbox checks of `mem@` accesses.

The seed fixes the exact wording of any further messages it needs (an
arena used as a value, a non-arena passed to `arena.new`, a non-lifetime
passed to `arena.reset`, a declaration that is not an array) and reports
them; the port uses the same text.

## Code generation (A fixes the sequences, B copies them)

- Layout: an arena takes two zero-initialized statics at its declaration
  position, the counter `A.used` (`u64`) and then the elements `A`
  (`[T; N]`), each placed like any zero static. The map lists both
  names.
- `arena.new(A, n)`: if `n <= N - used` the result is the address of
  element `used`, the counter grows by `n` and the `n * sizeof(T)` bytes
  are zeroed with `rep stosb`; otherwise the result is 0 and the counter
  stays. `arena.new(A)` is the same with `n = 1`. No interrupt
  protection: no interrupt handler can reach an arena (ADR 0020).
- `arena.used(A)` loads the counter.
- `arena.reset(L)` zeroes every root of `L` completely, in static order,
  then sets the counter of every arena of `L` to 0, in declaration order.
- The seed's agent reports the exact instruction sequences as numbered
  interpretations; the port reproduces them byte for byte.

## Tests

- A: lexer and parser tests for every form, checker tests for every rule
  and message above, host tests (allocation, a full arena returning 0,
  zeroed memory after a reset, roots cleared by the reset, `&A[i]`,
  arena pointers handed to `@T`, an arena in a `run`-style restricted
  program), and the code bytes of the three sequences.
- B: the same rules in `kernel/tamxl/tests/check_test.tmxl`, the code in
  `gen_test.tmxl`, and the differential against the seed on the new test
  programs (the scratchpad's `gdiff.py` with `genref` compares a whole
  root; earlier rounds used it for `kernel/main.tmxl`).

## Conversion of the kernel (agent C, after A and B)

- Lifetime `compile`. Every compiler table that is emptied only at the
  start of a shell command (string bytes, names, syntax tree nodes,
  source texts and files, blobs, checker tables, types, …) becomes an
  arena of `compile`; the hand-written counters and their resets go.
  Tables emptied inside one command (per file, per procedure, per line)
  stay plain arrays; the report lists both groups with reasons.
- A `thread` procedure in `kernel/tamxl/build.tmxl` begins every command
  of the compiler: `arena.reset(compile)` plus the resets of the plain
  tables. The shell commands `parse`, `check`, `build`, `run` and `test`
  call it first. The compiler's procedures change from `in any` to
  `in compile` where the rules require it; procedures used as values of
  `in any` procedure types, or reached from `irq` code, stay `any`.
- The path from the main loop to the shell becomes `thread`: the shell
  command procedures, the shell's line handling, the SSH session code
  and the desktop terminal code that lead there, with the procedure
  types they are called through. `kmain` stays `boot` and calls them.
- The host tests under `kernel/tamxl/tests/` follow: helpers that reset
  the compiler become `thread` procedures and inspect results through
  `compile` procedures.
- Report: procedures relabeled per context, tables converted and kept,
  `trust` added or removed, every refusal the checker raised during the
  conversion and whether it was a real escape, lines changed, image size
  and host-test times before and after. `front_test.tmxl` hard-codes
  declaration counts of `tcp.tmxl` and `ssh.tmxl`; adjust them if needed.
- Both compilers must build the converted kernel byte for byte alike.

## Documentation (agent D)

Manual: `declarations.md` (arena), `types.md` (arena pointers, lifetimes;
the sentence that arenas are not part of the language goes), `checker.md`
(rules and messages), `codegen.md` (layout and sequences), `intrinsics.md`
(`arena.`), `grammar.md`, `lexical.md` (keyword 39), `overview.md`,
`tooling.md` (the new count line). Course: lesson 16 "Arenas and
lifetimes" with examples and exercises whose solutions go to the
appendix, every example compiling with its stated result. German pages
under `docs/de/` for all of it.

## Lead

Deploys, runs the server suite, measures, writes the roadmap entry with
the answer to the research question, and the German roadmap.
