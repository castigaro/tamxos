# ADR 0020 – Arenas: lifetimes as contexts

Status: accepted (M14)

## Context

ADR 0001 left one label open: regions as "spaces with a lifetime". The
compiler written in TamXL keeps all its data in static arrays with fill
counters that are emptied at the start of each shell command. Nothing
checks that a pointer into such an array does not outlive the emptying,
that no static keeps one, or that an interrupt handler never touches one
while it is being emptied. Cyclone's regions were lexical and ran into
exactly these cases: interrupt handlers and DMA buffers have lifetimes
that no block of the program encloses.

## Decision

- `arena nodes : [AstNode; 262144] in compile` declares an arena: static
  storage for the elements plus a fill counter, belonging to the
  lifetime `compile`. A lifetime is declared by its arenas, and its name
  is a new context next to `boot`, `irq`, `thread` and `any`.
- A pointer into an arena has the arena's name as its space:
  `nodes@AstNode`. It behaves like `@AstNode` in every expression.
- `arena.new(A)` and `arena.new(A, n)` take the next one or `n` elements,
  zeroed, and return a pointer to the first, or 0 when the arena is full.
  `arena.used(A)` is the number of elements taken. `A[i]` and `&A[i]`
  reach elements like those of a static array.
- `arena.reset(L)` empties every arena of the lifetime `L` and zeroes
  every static whose type holds a pointer into `L` (the lifetime's
  roots). It is allowed only in `thread` and `boot` procedures.
- Contexts: a procedure `in L` may call procedures `in L` and `in any`;
  `boot` and `thread` procedures may call procedures `in L`; `boot` may
  now call `thread`. `irq` and `any` procedures cannot call into a
  lifetime. Allocation, `arena.used`, the elements of an arena and the
  roots of `L` are used only in procedures `in L`. A type that holds a
  pointer into `L` may appear only in procedures `in L` and `in any`.
- Therefore, when `arena.reset(L)` runs, no procedure that can hold a
  pointer into `L` is active: such procedures cannot call `thread`
  procedures, and `thread` and `boot` procedures cannot hold the
  pointers. No interrupt handler reaches `L` at all, so allocation needs
  no locking. A pointer into `L` can be stored only in locals, in the
  memory of `L` and in the roots of `L`, which the reset clears.
- Handing an `A@T` to a `@T` parameter is allowed and counted, as for
  `frame@`. `trust` between an arena pointer and `phys@`, `mmio@` or
  `port@` is refused: memory a device writes stays static.
- Lifetimes do not nest. A table that is emptied inside one command (per
  file, per procedure) stays a plain array with a counter.

## Consequences

- The checker gains one space kind, one context kind and a handful of
  rules; the code generator gains three short sequences and no checks at
  run time.
- The compiler's tables that live for one command become arenas of the
  lifetime `compile`, its procedures change from `in any` to
  `in compile`, and the main loop's path to the shell becomes `thread`.
- The research question of the roadmap – whether a nominal lifetime
  label stays cheap when pointers must not escape into statics or
  interrupt handlers – is answered by what this conversion costs; the
  roadmap entry for M14 records it.
