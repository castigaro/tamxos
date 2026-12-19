# Declarations

A TamXL program is a set of files whose top level holds only declarations:
`use`, `type`, `record`, `union`, `const`, `static`, `arena`, `proc`,
`asm proc` and `handler`. This page describes each of them, the entry
procedure `kmain` and the statics the compiler provides. The checks
behind the rules are listed in [checker.md](checker.md).

## Program structure

- The compiler reads one or more root files and every file they `use`. A
  file is read once, however often it is used; cycles are harmless.
- Files are read depth first: a file, then the files it uses in the order of
  their `use` lines, each with its own uses before the next. This order
  decides where procedures and initialized statics land in the image
  ([codegen.md](codegen.md#program-image)); it does not matter for names.
- All declarations are global. Constants, statics, arenas, lifetimes,
  procedures and the built-in statics share one namespace across all
  files; a second declaration of a name is "'X' is already defined at
  file:line". Records, unions and named types share a separate namespace
  of type names.
- Declarations may refer to each other in any order: a procedure may call a
  procedure declared later or in a file read later, a constant may use a
  constant declared below it.
- Inside a procedure, locals and parameters shadow global names. A name is
  looked up as a local (innermost block first), a parameter, a constant, a
  static and finally a procedure. An arena name is not a value ("arena
  nodes cannot be used as a value"), and a lifetime name is not a name in
  expressions at all ("unknown name 'compile'").

## use

```
use "serial.tmxl"
use "../boot_info.tmxl"
use "net/net.tmxl"
```

`use` takes a string with a path relative to the directory of the file that
contains the `use`. On TamXOs the paths are TamFS names: `/` separates
directories and `..` climbs one level. A `use` may stand anywhere at the top
level; by convention the uses come first.

## type

```
type BlobIndex = u64
type ProcIndex = u64
type Offset = i32
```

- `type Name = Base` declares a distinct integer or floating-point type
  ([types.md](types.md#named-integer-types)). The base must be an integer
  type name, `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32` or `i64`, or
  `f32` or `f64` (`type Meter = f64`). `bool`, `str`, `u16be`, `u32be`,
  pointers, arrays, procedure types, `secret` types, records, unions and other
  named types are "a named type needs an integer or floating-point base
  type"; a `secret` label goes on the uses of a named integer type
  (`secret BlobIndex`).
- The name shares the namespace of type names with records, unions and
  the built-in types ("type 'BlobIndex' is already defined"). Named types
  are collected before records and unions, so a record or union with the
  name of a named type is reported at the record or union.
- Like every type name, a named type may be used before its declaration
  and in every file.
- A named type occupies no storage and produces no code.

## record

```
record PciDevice           -- pci.tmxl
    bus      : u8
    dev      : u8
    func     : u8
    vendor   : u16
    device   : u16
    class    : u8
    subclass : u8
    prog_if  : u8
    header   : u8
    bar      : [u32; 6]
    irq_line : u8
end
```

- Each field is `name : type`. A field may share a line with the next field
  or with `end` (`irq.tmxl` puts four registers on a line).
- `align N` on its own line moves the next field to a multiple of `N`, a
  power of two given as a constant expression.
- Field names must be distinct within a record. Record names must not be a
  built-in type name (`u8` ... `u64`, `i8` ... `i64`, `u16be`, `u32be`, `bool`,
  `str`) or the name of another record, union or named type.

The layout rules (no implicit padding, no tail padding) are in
[types.md](types.md#records).

## union

```
union Shape
    Circle : u64
    Rect   : @Pair
    Empty
end
```

- Each case is a name, optionally followed by `: type` for its payload. A
  case may share a line with the next case or with `end`, as fields do.
- Case names must be distinct within a union ("duplicate case 'Circle' in
  union 'Shape'"); different unions may reuse a case name.
- The union's name shares the namespace of type names with records,
  named types and the built-in types ("type 'Shape' is already
  defined").
- Payload types must be value types ("union payloads must be value types;
  use a pointer"); they may name records and unions declared anywhere,
  behind a pointer.
- The tags are the case indices in declaration order: `Circle` is 0, `Rect`
  1, `Empty` 2. Adding a case changes the tags of the cases after it and
  makes every `match` without `else` that misses it an error.

The layout is in [types.md](types.md#unions); literals, `match` and `is`
are in [expressions.md](expressions.md#union-literals) and
[statements.md](statements.md#match).

## const

```
const LSR_THR_EMPTY: u8 = 0x20
const TCP_SEND_WINDOW: u64 = 8 * 1460
const TCP_NONE: u64 = 0xFFFFFFFFFFFFFFFF
const SHELL_PROMPT: str = "tamxos:/# "
```

- The type must be a value type. Integer, `bool` and pointer constants need
  a value the compiler can compute: literals, other constants, `sizeof`,
  operators, `as` and `trust` over those.
- A pointer constant may be an integer literal, a fixed address.
- A `str` constant needs a string literal or an `embed`.
- A constant may use constants declared anywhere; a cycle is "constant 'A'
  depends on itself". Statics cannot be used ("static 'x' cannot be used in
  a constant"), and procedure names are not constant values.
- Constants occupy no storage; their value is inserted where they are used
  and takes part in constant folding
  ([expressions.md](expressions.md#constant-folding)).

## static

```
static com1 : port@u8 = 0x3F8
static gdt_table : [u64; 3] = [0, 0x00209A0000000000, 0x0000920000000000]
static tcp_iss_next : u32 = 0x00010000
static tcp_random : proc() -> u32 = tcp_random_unset
static pci_devices : [PciDevice; 32]
static shell_file_buf : [u8; 4096]
```

A static is a global variable. Without an initializer it is zero-filled (it
goes to bss); with one it is stored in the image (data). What an initializer
may be depends on the type:

| Static type | Initializer |
| --- | --- |
| integer (named types included), `bool` | a constant expression; `u16be`/`u32be` are stored in network order |
| pointer | a constant expression; any integer literal is accepted as a fixed address |
| `[T; N]` with integer `T` | `[a, b, c]` with at most `N` constant items; missing items are 0 |
| `str` | a string literal or `embed "file"` |
| procedure type | the name of a procedure of a compatible type |
| record | none ("records cannot have initializers") |
| union | none; a union literal there is "a union value can only be assigned to a place of its type" |
| array of non-integer elements | none ("only integer arrays can have initializers") |

An initializer cannot name another static or take an address; statics that
must point at each other are set up at run time by an init procedure.

A static whose type holds a pointer into an arena's lifetime – `static
first : nodes@Node`, a record with such a field, an array of such
pointers – is a **root** of that lifetime
([types.md](types.md#holding-a-pointer-into-a-lifetime)). A root takes
no initializer ("a root of lifetime compile takes no initializer"), may
be named only in procedures of its lifetime, and `arena.reset` zeroes
it.

A static declared `in core` after its type – `static core_slots :
[Core; 8] in core`, with an initializer after it as usual – may also be
used by procedures `in core`, the code on the machine's other cores
(ADR 0052, [types.md](types.md#the-context-core)). Only `core` or a
domain may follow a static's `in` ("only core or a domain may follow the
in of a static").

A static declared `in` a domain – `static files : u64 in fs` – belongs
to the domain and is used only by its code
([below](#domain), [types.md](types.md#domains)). After a procedure type
the first `in` is the type's context, so a hook of a domain says it
twice: `static read : proc(@u8, u64) -> u64 in fs in fs`.

A static declared `shared` after its type – `static total : u64 shared`
– is one that threads use; every context reaches it only through its
address, with the `atomic` intrinsics. A static declared `guarded by` a
lock – `static count : u64 guarded by m` – is used only inside `locked m
do ... end`; the lock `m` must be a shared static of type `u64` ("static
'count' is guarded by 'm', which must be a shared static of type u64").
Either mark comes after the type and before an initializer, and neither
goes with `in core`; outside this place `shared`, `guarded` and `by`
are ordinary names ([types.md](types.md#the-context-worker)).

Statics are mutable from every procedure in every context, roots from
the procedures of their lifetime, and the shared and guarded ones under
the rules above; the language guards no other concurrent access.

A static that nothing changes is **frozen** (M53b, ADR 0070): its type
is an integer, `bool`, `str` or an array of them, no assignment names it
or one of its elements, its address is taken only as `&s.bytes[...]` of
a string, and no `asm` procedure names it. A frozen static is read in
every context – in each domain, in `core` and in `worker` – since no
core can see it change. A procedure type or a pointer never freezes.
A table whose address is handed to procedures does not freeze; when
code of several domains uses it, it is declared `shared`, whose address
every context may take (M53c, ADR 0071): the kernel's X25519 and P-256
constants serve SSH on the first core and TLS in the domain `net` so.

## domain

```
domain compile
domain fs
domain net after fs, compile
```

`domain d` (M53, ADR 0069) declares a part of the program that one core
runs at a time; `after` names the domains its code may enter. The
order is closed over `after` and has no cycle ("the order of the domains
has a cycle through 'a'"); every name after `after` is a domain
("unknown domain 'zz' after after"), and each is declared once ("domain
'fs' is already declared"). A domain whose name is a lifetime's makes
that lifetime the domain: its arenas, its roots and its procedures
belong to it. A program has at most 63 domains.

The declaration also makes the static that holds who is inside, a
shared `u64` whose name `domain d` no program can write; `enter d`
hands its address to `domain_enter` and `domain_leave`
([statements.md](statements.md#enter)). The kernel's are in
`kernel/domain.tmxl`, a program's in `lib/thread.tmxl`. `domain` and
`after` stay free as names elsewhere.

## arena

```
arena nodes : [AstNode; 262144] in compile
arena words : [Word; 16] in command
arena text : [u8; 64] in command
```

`arena NAME : [T; N] in L` declares an arena: static storage for `N`
elements of type `T` and a fill counter, both zero at the start, which
belongs to the lifetime `L` (ADR 0020). How arenas, their pointers
`NAME@T` and their lifetimes are used is in
[types.md](types.md#arenas-and-lifetimes), the intrinsics that take,
count and empty them in [intrinsics.md](intrinsics.md#arena).

- The type is an array type: anything else after the `:` is "an arena is
  declared as: arena name : [T; N] in lifetime". `N` is a constant
  expression of at least 1 ("arena z needs at least one element"). `T`
  is any type with a size except a `secret` type ("arena z cannot hold
  secret elements"); a record with `secret` fields or an array of
  `secret` elements is allowed.
- The elements may hold pointers into the arena's own lifetime only
  ("arena bad of lifetime scratch cannot hold pointers into lifetime
  compile").
- `L` is an identifier other than `boot`, `irq`, `thread`, `any` and `core`
  ("'boot' is a built-in context, not a lifetime"). The first arena that
  names `L` declares the lifetime, and every further arena that names it
  joins it, in any file. A lifetime has no declaration of its own;
  procedures and procedure types may name it as their context before the
  arena that declares it.
- The arena's name may not be a built-in space ("'mem' is a built-in
  space, not an arena"). Arena names and lifetime names share the
  namespace of constants, statics and procedures, so neither may be
  declared twice or clash with another global name ("'text' is already
  defined at file:line", reported at the second occurrence); a record or
  union may have the same name.
- An arena has no initializer. Its name is not a value: it appears in
  `arena.new(A)`, `arena.used(A)`, `A[i]`, `&A[i]` and as the space of
  `A@T`, and the first three only in procedures `in L`.
- An arena takes two zero-filled statics at its position among the
  statics: its counter `A.used` (`u64`) and its elements `A` (`[T; N]`),
  laid out like any static without initializer
  ([codegen.md](codegen.md#arenas)). Both count among the statics that
  `tamxlc` reports, and the map lists them as `kernel.A.used` and
  `kernel.A`.

## proc

```
proc pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 in any
    pci_config_address[0] <- pci_address(bus, dev, func, offset)
    return pci_config_data[0]
end
```

- Parameters are `name: type` with distinct names and value types; a record
  is passed as a pointer ("parameter 'r' must have a value type; pass
  records by pointer"). Parameters are immutable inside the body.
- `-> T` declares a value-type result; without it the procedure returns
  nothing.
- `in ctx` sets the context (`boot`, `irq`, `thread`, `any`, `core` or the name
  of a lifetime); it defaults to `any`. See
  [types.md](types.md#contexts) for the call rule; another name is
  "unknown context 'x'".
- Procedures may be recursive. There is no overloading, no default argument
  and no variable argument list.
- The checker does not verify that a procedure with a result returns on
  every path. Falling off the end returns whatever the accumulator holds;
  end such procedures with a `return`.

## kmain

`kmain` is the program entry. It must be `in boot` and take exactly one
parameter ("kmain must take one parameter and run in boot").

- In the kernel it receives the boot-info pointer from stage 2:
  `proc kmain(info: @BootInfo) in boot` (`kernel/main.tmxl`). The entry stub
  halts if `kmain` returns.
- A host test declares `proc kmain(u: u64) -> u64 in boot`; it is called
  with 0 and its result is the test result, 0 meaning success
  ([tooling.md](tooling.md#host-tests)).
- `tamxlc build` and the shell commands `check` and `build` require a `kmain`
  ("no kmain procedure"); `tamxlc check`, `tamxlc run` and the shell commands
  `run` and `test` accept programs without one. The key `entry` in
  `tamxos.toml` is not read; the entry is always `kmain`.

## asm proc

```
asm proc gdt_reload_segments()       -- gdt.tmxl
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax
    push 0x08
    lea rax, [rip + .next]
    push rax
    retf
.next:
    ret
end
```

An `asm proc` has the header of a `proc` (parameters, result, context) and a
body in the project's assembler dialect ([asm.md](asm.md); for aarch64
[asm-a64.md](asm-a64.md), whose calling convention is in
[codegen.md](codegen.md#aarch64)). On x86-64 it follows the same calling
convention as a compiled procedure:

- on entry `[rsp]` holds the return address, the last argument is at
  `[rsp + 8]` and the first of `n` arguments at `[rsp + 8 * n]`;
- the result goes in `rax`;
- it must preserve `rsp` and `rbp` and leave the direction flag clear; it
  may change every other register and the other flags;
- it returns with `ret` and leaves the arguments on the stack; the caller
  removes them.

The body may refer to the program's procedures and statics by name
(`call double`, `add rax, [rip + counter]`). The checker does not look into
the body; it only checks calls to the procedure against its header. The
header must fit on one line and no body line may consist of `end` alone
([lexical.md](lexical.md#asm-proc-bodies)).

A program started by `run` on TamXOs may not declare one: in restricted
mode an `asm proc` is "asm procedures are not allowed in a run program"
([checker.md](checker.md#restricted-mode)).

## handler

```
handler pit_tick at 32 (f: @IrqFrame)        -- pit.tmxl
    pit_tick_count <- pit_tick_count + 1
    pic_eoi(PIT_IRQ)
end
```

A handler is an interrupt or exception entry for one vector:

- The vector after `at` is an integer literal, a constant name or a
  parenthesized constant expression, from 0 to 255. Each vector may have one
  handler.
- The handler takes exactly one parameter, a pointer to a record ("a
  handler takes exactly one parameter: a pointer to the frame record"). The
  record must match the frame the entry stub builds; the kernel declares it
  as `IrqFrame` in `kernel/arch/x86/ctx.tmxl`:

```
record IrqFrame
    r15 : u64   r14 : u64   r13 : u64   r12 : u64
    r11 : u64   r10 : u64   r9 : u64    r8 : u64
    rdi : u64   rsi : u64   rbp : u64   rbx : u64
    rdx : u64   rcx : u64   rax : u64
    vector : u64
    error : u64
    rip : u64   cs : u64   rflags : u64   rsp : u64   ss : u64
end
```

- A handler has no result and runs `in irq`, so it may call only `in irq`
  and `in any` procedures.
- The compiler emits an entry stub per handler that saves all general
  registers, supplies a zero error code where the CPU pushes none, calls the
  body and returns with `iretq`
  ([codegen.md](codegen.md#interrupt-entry-stubs)). Writes to the frame's
  register fields are restored into the registers on return.
- Handlers are not installed automatically: the kernel copies
  `handler_stubs` into its IDT (`idt.tmxl`).
- A program started by `run` on TamXOs may not declare one: in restricted
  mode a `handler` is "handlers are not allowed in a run program"
  ([checker.md](checker.md#restricted-mode)).

## Built-in statics

The compiler declares eight statics in every program, after the program's
own and the statics of its arenas; their names are reserved in the global
namespace ("'sys_services' is already defined at <builtin>:0").

| Name | Type | Value |
| --- | --- | --- |
| `handler_stubs` | `[u64; 256]` | absolute address of the entry stub per vector, 0 where no handler exists |
| `kernel_end` | `u64` | absolute address just past the program's bss and the boot stack behind it |
| `sys_services` | `u64` | the address `sys.write` calls; 0 in the image (bss), filled by whoever loads the program |
| `sys_low` | `u64` | the lowest address the sandbox checks admit; 0 in the image (bss) |
| `sys_high` | `u64` | the first address past the range the sandbox checks admit; 0 in the image (bss) |
| `sys_trap` | `u64` | the address a failed sandbox check calls; 0 in the image (bss) |
| `sys_call` | `u64` | the address `sys.call` calls; 0 in the image (bss), filled by whoever loads the program |
| `sys_index` | `u64` | the address a failed index check calls (ADR 0057); 0 in the image (bss), set by the kernel in `kmain` and by whoever loads a program |

`handler_stubs` and `kernel_end` are data with a value computed by the
compiler. `sys_services`, `sys_low`, `sys_high`, `sys_trap`, `sys_call` and
`sys_index` are ordinary zero-filled statics, the last six in the bss, in this order;
the environment writes them after loading. `sys_call` receives the
kernel's service dispatcher for a process started with `start`
(ADR 0049), `run_service_call` for `run` and `test`, and the same thunk as
`sys_services` under `tamxlc run`. The shell's `run` and `test` on
TamXOs store the address of the kernel's output procedure in
`sys_services`, `tamxlc run` on the developer machine a thunk that returns 0
([intrinsics.md](intrinsics.md#sys)). The other three serve the sandbox
checks of restricted programs ([codegen.md](codegen.md#sandbox-checks)):
`run` stores the bounds of the run buffer and the address of the kernel's
`run_trap`, `tamxlc run` the bounds of its mapping and a `ud2` thunk. The
kernel itself leaves those four at 0. `sys_index` receives
`kernel_index_fault` from the kernel's own `kmain`, `run_index_trap` for
`run` and `test`, `proc_index_gate` for `start`, and a thunk that ends
the command with the fault's line under `tamxlc run`
([codegen.md](codegen.md#index-checks)).

A program checked in restricted mode, as `run` on TamXOs does, may not
name any of the eight ("the built-in statics are not available in a run
program", [checker.md](checker.md#restricted-mode)); `sys.write` and the
sandbox checks still reach their slots through the code the compiler
emits for them.

```
for v in 0 .. VECTOR_COUNT do                -- idt.tmxl, simplified
    if handler_stubs[v] != 0 then
        idt_set(v, handler_stubs[v])
    end
end
pmm_init(info, kernel_end)                   -- main.tmxl: free memory starts here
```

See also: [types.md](types.md) · [statements.md](statements.md) ·
[asm.md](asm.md) · [codegen.md](codegen.md) · [checker.md](checker.md)
