# TamXL – overview

TamXL, the TamX Language, is the systems language TamXOs is written in;
the X stands for cross, as in cross compiler (files `.tmxl`,
compiler `tamxlc`; until M16 it was called mylang with `.ml` files). Version 0 is what the seed compiler
implements: a small imperative core of integers, distinct named integer
types, records, tagged unions, pointers, arenas and procedures, compiled
straight to x86-64 machine code without
an assembler, linker or runtime from outside. Two ideas carry the design:
**spaces** say where bytes live, **contexts** say when code runs; an
arena is both, a space whose **lifetime** is a context. A third label,
**secret**, marks values whose timing must not leak. This page is
the index of the reference and a one-page tour. Where a page and the
compiler disagree, the compiler (`seed/src/lang/`, `kernel/tamxl/`) is
right.

## Pages

| Page | Content |
| --- | --- |
| [lexical.md](lexical.md) | characters, comments, newlines and parentheses, identifiers, keywords, literals, escapes, punctuation |
| [grammar.md](grammar.md) | the whole grammar in EBNF, operator precedence, parser errors |
| [types.md](types.md) | integers, named integer types, `bool`, pointers and spaces, `frame@`, `str`, records, tagged unions, arrays, procedure types, contexts, arenas and lifetimes, big-endian storage, `secret` values |
| [declarations.md](declarations.md) | `use`, `type`, `record`, `union`, `const`, `static` and initializers, roots, `arena`, `proc`, `kmain`, `asm proc`, `handler`, `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap` |
| [statements.md](statements.md) | `=` and `var`, mutation with `<-`, calls, `if` with the is-binding, `match` with multi-case arms and on integers and bools with ranges, `while`, `loop`, `for` with `..=`, `by` and `reverse`, `locked`, `enter`, `break`, `continue`, `return` |
| [expressions.md](expressions.md) | literal typing, operators, places and `&`, calls, union literals, `is`, `as`, `trust`, secret propagation, `sizeof`, `embed`, constant folding |
| [checker.md](checker.md) | what the checker enforces and what not, including exhaustive `match`, named integer types, arenas and lifetimes, constant indices and the restricted mode of run programs, with every error message |
| [codegen.md](codegen.md) | calling convention, stack frames, loads and stores per space, union layout, `match`, `is` and the is-binding, arenas, the `sys.write` call, the sandbox checks of run programs, entry stubs, image layout, known issues |
| [intrinsics.md](intrinsics.md) | the `cpu.*`, `mem.*`, `sys.*`, `atomic.*` and `arena.*` built-ins with signatures and expansions |
| [asm.md](asm.md) | the assembler dialect of the boot code and `asm proc` bodies |
| [asm-a64.md](asm-a64.md) | the AArch64 dialect of the same assembler, for `asm proc` bodies on aarch64 |
| [tooling.md](tooling.md) | `tamxlc build/check/run` and `--restricted`, `tamxos.toml`, the shell commands `parse`, `check`, `build`, `install`, `run`, `test`, faults and the time limit of `run`, host tests |
| [style.md](style.md) | the project's conventions: names, comments, static buffers, hooks, `_print` and `_selftest`, tests |

## Spaces

Every pointer type names the space its target lives in, and the space
decides the machine code:

| Type | Space | Access |
| --- | --- | --- |
| `@T` = `mem@T` | RAM | ordinary loads and stores |
| `port@T` | x86 I/O ports | `in` and `out` with the width of `T` |
| `mmio@T` | device registers | every access emitted once, in order |
| `phys@T` | physical addresses | no access at all until converted |
| `frame@T` | locals and parameters | like `mem@`, but may not outlive the call |
| `guest@T` | the memory of a guest of the hypervisor | no access; a procedure copies the value out once (ADR 0088) |
| `A@T` | the arena `A` | like `mem@`, but only in code of the arena's lifetime |

Spaces never mix: a `mmio@u32` is not a `@u32`, and no pointer is an
integer. `trust T expr` is the one way across, and the compiler counts every
use; the count appears in every build. See [types.md](types.md#pointers-and-spaces).

## Contexts

Every procedure runs in a context: `boot` (start-up), `irq` (interrupt
handlers), `thread`, `any` (the default), `core` (code on the machine's
other cores, which reaches only statics declared `in core`), `worker`
(a program's threads, which reach only statics declared `shared`,
through `atomic.*`, and statics `guarded by` a lock inside `locked`),
the lifetime of an arena, or a domain (a part that one core runs at a
time, whose statics and procedures only its code and `enter` blocks
reach). A
procedure may call procedures of its own context and `in any`
procedures; in addition `boot` may call `thread`, and both may call into
a lifetime. A handler therefore cannot reach code that may only run at
boot, and nothing reaches a lifetime from `irq` or `any` code. `kmain`
runs `in boot`, every `handler` `in irq`. See
[types.md](types.md#contexts).

## Secret values

`secret u8`, `secret u64` and `secret bool` label values that must not
steer a branch, index memory or feed a division, because the time such code
takes would depend on them – keys and derived values in cryptographic code.
`secret@T` points to secret elements in RAM. The label follows values
through operators, loads and typed parameters and results; `trust T k`
declassifies, storing into a plain place or passing a `secret@T` for a `@T`
parameter is allowed, and the build counts all three. The generated code is
the same with and without the label. See [types.md](types.md#secret-values).

## Named integer types

`type BlobIndex = u64` declares an integer type that has the layout and
the code of `u64` but does not mix with it, nor with another type declared
over `u64`: passing a `ProcIndex` where a `BlobIndex` is expected is a
compile error at the point of the mix, and `as` is the deliberate
conversion. See [types.md](types.md#named-integer-types).

## Arenas

`arena nodes : [Node; 4096] in compile` declares static storage for 4096
`Node`s with a fill counter, owned by the lifetime `compile` (ADR 0020).
`arena.new(nodes)` takes the next element, zeroed, as a `nodes@Node`, or
0 when the arena is full, and `arena.reset(compile)` empties every arena
of the lifetime at once – bump allocation without a heap. The checker
keeps every pointer into `compile` in procedures `in compile` and
`in any`, allows the allocation only `in compile` and the reset only in
`thread` and `boot` procedures, and the reset zeroes the statics that
hold such pointers. So no pointer survives a reset, no interrupt handler
reaches an arena, and the generated code needs neither a lock nor a
check at run time. Handing an arena pointer to a `@T` parameter is
allowed and counted. See [types.md](types.md#arenas-and-lifetimes).

Everything else is a conventional core: `=` binds a name, `<-` is the only
mutation, records, arrays and unions live in memory and are reached through
places and pointers, `match` reads a union, an integer or a bool and covers
every case or value, and the
language never allocates on its own – an arena hands out memory only
through `arena.new`.

## Run programs

`run` on TamXOs compiles a program and executes it inside the kernel, on
its own stack, with a time limit and recovery from faults. Its sandbox has
two parts. The checker takes away privilege: in restricted mode a program
may not use `trust`, `port@`, `mmio@` or `phys@` types, `asm proc`,
`handler`, `cpu` intrinsics other than `cpu.pause`, the built-in statics
or integer literals as pointers, and it prints with `sys.write(p, n)`, a
call through the built-in static `sys_services`. The code generator
bounds memory: every access through a place, `mem.copy` and `mem.set` is
checked against the run buffer, and one out of range ends the program
with `fault: bounds at 0x...`. The checks bound memory, not objects;
objects are bound by the index checks every program has since M42: an
index into an array that the checker cannot prove in range is checked,
and one past the array ends the program with `fault: index <i> out of
range <n> at <file>:<line>`. See
[checker.md](checker.md#restricted-mode),
[codegen.md](codegen.md#sandbox-checks) and
[tooling.md](tooling.md#the-compiler-on-tamxos).

## Tour

```
-- A tour of TamXL: `tamxlc run tour.tmxl` prints result: 0.
const LSR_THR_EMPTY: u8 = 0x20

record Point
    x : u32
    y : u32
end

static com1 : port@u8 = 0x3F8            -- I/O port base of COM1
static points : [Point; 4]               -- zero-filled bss
static greeting : str = "hello"

proc serial_putc(c: u8) in any           -- port@ accesses become in and out
    while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
    com1[0] <- c
end

proc sum(p: @Point, n: u64) -> u64 in any
    var total: u64 = 0
    for i in 0 .. n do
        total <- total + p[i].x as u64 + p[i].y as u64
    end
    return total
end

proc kmain(u: u64) -> u64 in boot        -- boot code may call boot and any
    for i in 0 .. 4 do
        points[i].x <- i as u32
        points[i].y <- 10
    end
    var buf: [u8; 8]                     -- a zeroed local array
    buf[0] <- greeting.bytes[0]
    first = &buf[0]                      -- frame@u8: cannot leave kmain
    addr = trust u64 &points[0]          -- the only way from pointer to number
    if sum(&points[0], 4) != 46 or first^ != 'h' or addr % 8 != 0 then return 1 end
    return 0
end
```

What the tour shows:

- Declarations in any order; `--` comments; newlines end statements.
- A `port@u8` static: `com1[5]` reads port `0x3FD` with `in`, `com1[0] <- c`
  writes `0x3F8` with `out`. Host programs must not call such code;
  `serial_putc` is declared but never called here.
- Records without padding, a static array of records, field access through
  a pointer (`p[i].x`) and on a static (`points[i].x`).
- Integer types do not mix: `p[i].x as u64` widens before the addition,
  and `i as u32` narrows the loop counter.
- `str` is a pointer to a length and bytes: `greeting.bytes[0]`.
- `&buf[0]` of a local is a `frame@u8`; it may be dereferenced and passed
  down, never stored globally or returned.
- `trust u64` turns an address into a number and is counted by the build.
- `kmain(u: u64) -> u64 in boot` makes this a host-style program: `tamxlc run`
  and the shell's `run` call it and print its result.

## Deferred

Done since the first version: interrupt handlers (M1), big-endian storage
types (M2), `frame@` pointers (M5), `secret` values (M8), tagged unions with
`match` and `is` (M9, ADR 0014), named integer types, multi-case arms and
the is-binding (M10, ADR 0015), the restricted mode and `sys.write` (M11,
ADR 0016), arenas with lifetimes (M14, ADR 0020), compound assignment
and labelled loops (M105, ADR 0155), `match` on integers and bools with
ranges, `..=` and `for` with `by` and `reverse` (M106, ADR 0156), the
signed `i8` and `i16` (M107, ADR 0157). Still
deferred, each with its round
of [roadmap 9](../roadmap9.md) (ADR 0155):

- nested lifetimes and arenas with memory at run time (M122); a table
  emptied within one lifetime stays a plain array with a counter
  (ADR 0020);
- the integer intrinsics `int.*`, which take the place of the planned
  `mul_wide` and `add_carry` (M109);
- modules with their own namespaces (M115), slices (M113), `defer`
  (M116), generics (M117, M118) and methods (M114);
- closures only as nested procedures that do not escape (M120), and
  operators only for records and unions (M121).

What the language leaves out for good, with the reasons, is in
ADR 0155.

See also: `docs/decisions/0001-language-direction.md` ·
`docs/decisions/0002-codegen-strategy.md` ·
`docs/decisions/0005-interrupt-model.md` ·
`docs/decisions/0011-compiler-in-TamXL.md` ·
`docs/decisions/0014-tagged-unions.md` ·
`docs/decisions/0015-index-types-and-match-forms.md` ·
`docs/decisions/0016-safe-run.md` · `docs/decisions/0020-arenas.md` ·
`docs/decisions/0155-the-language-grows-complete.md` ·
`docs/decisions/0156-ranges-and-case-analysis.md` ·
`docs/roadmap.md` · `docs/roadmap9.md`
