# The checker

The checker (`seed/src/lang/sema.rs`, ported as `kernel/tamxl/check.tmxl`)
resolves names, computes types, constants, record and union layouts, and
enforces the rules that make TamXL more than a C dialect: spaces,
contexts, mutability, value types, literal pointers, frame escapes, secret
values, exhaustive `match`, distinct named integer types and arenas with
their lifetimes, and for programs started by `run` a restricted mode
without escape hatches.
Novelty in the language lives here, never in the code generator (ADR 0001).
This page lists what is checked, what is not, and every error message.

## How it reports

- The first error stops the compilation. It is printed as
  `file:N: message` (`tamxlc` prefixes `error: `); the shell on TamXOs prints
  the same `file:N: message` from the compiler in TamXL, which reproduces
  the seed's texts.
- A successful check reports its counters. `tamxlc check` and `tamxlc run` print
  only the number of `trust` conversions ("N trust casts"); `tamxlc build`
  and the shell's `check` and `build` on TamXOs print, when it is not
  zero, the number of
  `frame@` pointers handed to `@T` parameters ("checker: N frame@ pointers
  handed to mem@ parameters"); when it is not zero, the number of arena
  pointers handed to `@T` parameters ("checker: N arena pointers handed
  to mem@ parameters"); and when any of them is not zero, the
  hand-overs of secret values ("checker: N secret values declassified, M
  secret stores, K secret pointers handed to plain pointers"). They make
  the use of escapes visible from build to build; ADR 0001 asks how much
  correctness the labels enforce, and these counters are the measure the
  build keeps.

## Order of work

1. Named types: collect the names and their base types, reject
   duplicates, clashes with built-in type names and bases that are not
   integer type names.
2. Records: collect the names, reject duplicates and clashes with built-in
   and named type names.
3. Unions: collect the names in the same namespace, reject duplicate cases.
4. Global names: constants, statics, arenas, lifetimes, procedures and
   the built-in statics in one namespace. Each arena reserves its two
   statics at its position, and the first arena that names a lifetime
   declares it.
5. Constants: evaluate every constant, following references in any order.
6. Record layouts: field offsets and sizes; detect records that contain
   themselves.
7. Union layouts: resolve the payload types in declaration order. A
   union's size needs no payload type (8, or 16 when a case declares one),
   so records, `sizeof` and constants may use it before this step.
8. Lifetimes of types: every record and union may hold pointers into one
   lifetime at most.
9. Procedure signatures: parameter and result types, contexts, handler
   vectors; in restricted mode, `asm proc` and `handler` are rejected
   first, procedure by procedure.
10. Statics and arenas, in declaration order: types, sizes and
    initializers, the element count, element type and lifetime of each
    arena, and the roots of each lifetime; then `handler_stubs`,
    `kernel_end`, `sys_services`, `sys_low`, `sys_high` and `sys_trap`
    are added.
11. Procedure bodies, in declaration order.
12. Core-safety: the calls from `core` to `any` procedures, once every
    body has said which statics it uses and what it calls.
13. The entry: `kmain` must exist (where required), be `in boot` and take
    one parameter.

## Spaces

- A pointer's space is part of its type. Pointers of different spaces are
  different types ("expected @u32, found mmio@u32"), and no pointer converts
  to or from an integer except through `trust`.
- `phys@` pointers cannot be dereferenced, indexed or used for field access
  ("phys@ addresses cannot be dereferenced; map them first").
- Accesses through `port@` must have the type `u8`, `u16` or `u32` ("port@
  accesses must be u8, u16 or u32, found u64"); `port@` cannot point to
  `u16be` or `u32be`.
- `&place` takes its space from the place, so an address computed from an
  `mmio@` pointer stays `mmio@`.
- `guest@` pointers (ADR 0088) are never dereferenced, and each binding
  is used once; see [Guest reads](#guest-reads).

## Contexts

- A call is allowed when the callee's context is `any`, when it equals
  the caller's, when the callee is `thread` and the caller `boot`, and
  when the callee is a lifetime and the caller `boot` or `thread`
  ("cannot call 'sleepy' (context thread) from context irq", "cannot
  call 'push' (context compile) from context any"):

| Caller \ callee | `boot` | `irq` | `thread` | `any` | lifetime `L` |
| --- | --- | --- | --- | --- | --- |
| `boot` | yes | no | yes | yes | yes |
| `irq` | no | yes | no | yes | no |
| `thread` | no | no | yes | yes | yes |
| `any` | no | no | no | yes | no |
| lifetime `L` | no | no | no | yes | `L` itself only |

- A procedure value carries its context in its type. It fits a procedure
  type with the same signature when its context is `any` or equal; calls
  through it are checked against the type's context. A procedure `in L`
  fits only `proc(...) in L` ("expected proc(), found proc() in
  compile").
- `core` code (M37) uses only statics declared `in core` and calls
  only `core` procedures and core-safe `any` procedures; core-safety is
  worked out once every body is checked, by spreading "not core-safe"
  from a procedure to its callers until nothing changes
  ([types.md](types.md#the-context-core)). `core` is called from
  nowhere else. An `asm proc` is not core-safe when its body names a
  static or a procedure of the program, found by the word scan of the
  frozen statics; one that names neither is core-safe, worker-safe and
  safe in every domain (M89a, ADR 0135).
- `worker` code (M51) uses only statics declared `shared` or `guarded
  by` a lock and calls only `worker` procedures and worker-safe `any`
  procedures, worked out like core-safety
  ([types.md](types.md#the-context-worker)); a shared static is used only
  under `&`, a guarded one only inside `locked` of its lock, in every
  context. `worker` is called from nowhere else.
- Code of a domain (M53) uses only the domain's statics and shared and
  guarded ones, calls the domain's procedures and the `any` procedures
  safe in it, and enters only domains before it; nothing else reaches
  the domain but `enter` ([types.md](types.md#domains)). What an `any`
  procedure reaches and enters is worked out after every body, like
  core-safety, over the calls made outside `enter`.
- A frozen static (M53b), one that nothing assigns or takes the address
  of but through a string's `.bytes` and no `asm` names, counts as
  reaching nothing and is read in every context
  ([declarations.md](declarations.md#static)).
- After `in`, a name other than `boot`, `irq`, `thread`, `any`, `core` and `worker` must
  be a lifetime or a domain ("unknown context 'x'"); a lifetime may be named before
  the arena that declares it.
- Handlers run `in irq`; `kmain` must be `in boot`.
- The `cpu`, `mem` and `sys` intrinsics have no context and may be called
  anywhere; the `arena` intrinsics follow the rules below.

## Mutability

- `=` binds an immutable local; only `var` locals, statics and places
  reached through pointers or arrays can be assigned.
- Parameters are immutable.
- Records, arrays and unions cannot be assigned as a whole; a union place
  takes only a union literal of its own union.
- A compound assignment `t op= e` (M105) checks its target as `<-` does
  and its operands as `t op e` does: the target's messages are those of
  `<-`, the operator's those of the binary operator, at the statement's
  line. A secret result stored into a plain place counts as a secret
  store, as `t <- t op e` does.

## Loop labels

- A label names the `while`, `loop` or `for` it stands before (M105);
  labels have their own name space per procedure.
- A loop cannot repeat the label of a loop around it; the label is
  checked before the loop's condition or range.
- The step of `for` after `by` (M106) is a compile-time constant of the
  counter's type above 0, checked after the range. A counter that never
  goes below 0 and ends at a constant `c` with `..=` proves an index
  below `c + 1`, as one ending with `.. c` proves it below `c`.
- `break name` and `continue name` need an enclosing loop of that name.
  Leaving `locked` or `enter` is refused when the loop they name lies
  outside it, with the messages of an unlabelled `break`.

## Value types

Parameters, results, constants, bindings and initial values of `var` must
have value types: integers, `f32` and `f64`, `bool`, pointers, `str` and procedure types.
Records, unions, arrays and the big-endian storage types are rejected
there; they live in memory and are reached through places. Union payloads
must be value types as well.

## Types and literals

- Types must match exactly. There are no implicit conversions between
  integer types, between integers and `bool`, or between pointer types.
- Integer literals adapt to the expected type and must fit it; in a
  floating-point context they become that type's value.
- Floating-point literals take the expected `f32`, `f64` or named
  floating-point type, else `f64`, and must stay finite in it.
- A kernel build from a manifest (`tamxlc build`, `tamxlc stick`, the
  shell's `build`) refuses every floating-point type, literal and
  `float` intrinsic: "floating point is only for programs" (ADR 0111;
  `check_kernel` in the seed, `check_no_float` in the compiler in TamXL).
  `tamxlc check` and `run`, `start`, `run`, `test` and the shell's
  `check` allow it, in restricted mode too.
- An integer literal becomes a pointer only in static and constant
  initializers; inside procedures only `0` does. In restricted mode only
  `0` does anywhere ([Restricted mode](#restricted-mode)).
- Conditions must be `bool`; only calls may stand alone as statements;
  `break` and `continue` need a loop; `return` must match the result type.

## Named integer types

A named type (`type BlobIndex = u64`, ADR 0015) is kept apart from every
other type by the existing rules; nothing else is needed:

- Compatibility is exact. A `u64` value for a `BlobIndex` place,
  parameter or result is "expected BlobIndex, found u64", the reverse
  "expected u64, found BlobIndex", and two named types over one base do
  not fit each other either.
- The check happens where typed values meet: parameters, results,
  fields, elements, operands. An array has no index type, so `table[i]`
  accepts an index of any integer type, including the wrong named one;
  only a typed accessor around the array (`blob_ptr(i: BlobIndex)`) makes
  the mix-up visible.
- Literals take a named expected type; the fit is checked against the base
  type and the message names the base type ("literal 300 does not fit
  u8").
- Binary operators need operands of the same type, so a named value mixes
  only with its own type and with literals; the result keeps the named
  type and comparisons give `bool` ("cannot compare BlobIndex with u64").
- `as` converts between a named type and any integer type in both
  directions, `trust` likewise; constant folding normalizes to the base
  type and keeps the named type.
- A named value is an integer: it may index (unless it is secret), be a
  shift amount and bound a `for` range of its own type.
- `secret BlobIndex` behaves like `secret u64` for the secret rules and
  like `BlobIndex` for compatibility; a store into a plain `BlobIndex`
  place is a counted secret store, a `u64` place does not take it.

## Unions and match

- A union literal `U.Case(e)` or `U.Case` is recognized when `U` names a
  union and no local, parameter or static of that name hides it. It is
  allowed only as the right side of `<-` whose target is a place of the
  same union; everywhere else, including `=`, `var`, initializers,
  constants, arguments, `return`, `&` and a target of another type, it is
  rejected before its case or payload is looked at.
- For an allowed literal the target's space is checked as for any store
  (`port@` rejects a union, `phys@` cannot be dereferenced), then the case
  must exist, a payload must be given exactly when the case has one, and
  the payload must have the case's type (a secret value for a plain
  payload is a mismatch). A case whose payload type is `frame@T` may only
  be written into a local union, as for any `frame@` store; a case of type
  `@T` does not take `&local` at all ("expected @T, found frame@T").
- `s.Case` on a union place or pointer is rejected: payloads are read only
  through `match`.
- The subject of `match` and the operand of `is` is a union place or a
  `@U`, `frame@U` or arena `A@U` pointer. A place reached through
  `port@` is rejected by the access rule; a `phys@` pointer cannot be
  dereferenced; any other type, `mmio@U` among them, is "is needs a union
  or a pointer to one, found T", and for `match`, which also takes
  integers and bools, "match needs a union, an integer, a bool or a
  pointer to a union, found T".
- `match` declares a hidden immutable `u64` local `match.N` (N is the
  statement's id) that holds the union's address and gets a slot. An arm
  names one or more existing cases, and each case appears in one arm at
  most; a binding, allowed only on a single-case arm (the parser rejects
  `case A, B(x)`), is an immutable local of the payload type in a scope of
  its own around the arm's block. Without `else` every case needs an arm;
  with `else` at least one case must be left to it. Every case listed on
  a multi-case arm counts. An item that is not a plain case name is
  "expected a case name".
- `match` on an integer, a named integer type or a `bool` (M106) checks
  its subject as a value (a `port@` place by the access rule) and refuses
  a secret one. It declares the same hidden `match.N` slot, which holds
  the value. Every item and both ends of a range are compile-time
  constants of the subject's type, a range holds at least one value, no
  value is matched twice and, without `else`, every value of the type is
  covered; with `else`, at least one value is left to it. Values order
  as the type orders them, signed for `i32` and `i64`. The checker
  records the width of each range, and 0 for a range of the whole type.
  A binding is refused.
- `is` gives a `bool` and is never a constant.
- `u is Case(x)` is allowed only as the whole condition of `if` or
  `elif`; in every other position (`while`, inside `and`, `or` or `not`,
  a binding, an argument, a `return`, an initializer) it is rejected at
  the line of `is`. The case must exist and have a payload; `x` is an
  immutable local of the payload type in a scope of its own around that
  branch's block, and its slot is recorded on the condition.

## Arenas and lifetimes

An arena `A : [T; N] in L` belongs to the lifetime `L`, and the lifetime
is a context (ADR 0020, [types.md](types.md#arenas-and-lifetimes)). A
type **holds a pointer into L** when it is `A@T` for an arena `A` of
`L`, or a record, union or array whose fields, case payloads or
elements hold one by value. Pointer targets and procedure types do not
count: `@Node` and `proc(nodes@Node) in compile` hold nothing, even when
`Node` does.

### Arena pointers

- After `@`, a name other than `mem`, `port`, `mmio`, `phys` and `frame`
  must be an arena ("unknown space 'x'"); a lifetime is not a space.
- `A@T` behaves like `@T` in every form: `p^`, `p[i]`, `p.f`, `&`, `==`
  and `!=`, the literal 0, the subject of `match` and the operand of
  `is`. `&p.f` has the type `A@F`, `&A[i]` the type `A@T`.
- `A@T`, `B@T`, `@T` and `frame@T` are four different types. Assigning,
  binding with a type, storing or returning an `A@T` where a `@T` is
  expected is the ordinary mismatch ("expected @Node, found
  nodes@Node"), and so is the reverse.
- The hand-over: an `A@T` passed for a parameter of type `@T`, with the
  same `T`, is allowed and counted as an arena pointer handed to a
  `mem@` parameter. It covers calls of procedures and procedure values
  and the intrinsics `mem.copy`, `mem.set`, `sys.write` and `sys.call`. A `@u64`
  parameter does not take a `nodes@Node` ("expected @u64, found
  nodes@Node").
- `trust` converts arena pointers to and from `u64`, `mem@`, `frame@`
  and pointers into other arenas, and a `str` into one, counted like
  every `trust`. Between an arena pointer and a `phys@`, `mmio@` or
  `port@` type it is refused in either direction ("trust cannot convert
  between an arena pointer and phys@, mmio@ or port@"): memory a device
  writes stays static.
- An arena's name is not a value: `x = A`, `&A`, `A.f`, `A^`, `A <- 0`,
  `A(1)` and an argument `A` are "arena A cannot be used as a value". A
  local or parameter of the same name hides the arena as always.

### The rules

1. **Calls**: a procedure `in L` is called only from `L`, `boot` and
   `thread` procedures, and calls only `L` and `any` procedures
   ([Contexts](#contexts)).
2. **Pointers stay in L and any**: a parameter, a result, a local
   (bindings of `match` and `is` included) or any expression in a body
   whose type holds a pointer into `L` is allowed only in procedures
   `in L` and `in any`: "a pointer into lifetime compile cannot be used
   in context boot", at the line of the innermost offending expression.
   The type inside `sizeof` is exempt, and so are constants, static
   declarations and array lengths, which have no context. `match p` and
   `p is Leaf` for `p: @Item` pass anywhere, because a `@Item` holds
   nothing; binding a payload whose type holds a pointer into `L` does
   not.
3. **Arenas stay in L**: `arena.new(A)`, `arena.used(A)`, `A[i]` and
   `&A[i]` are allowed only in procedures `in L`: "arena nodes can only
   be used in context compile". In a constant, a static initializer or
   an array length they always fail this way. `A[i]` is then checked
   like an element of a static array: "index 4 is out of range for
   [Node; 4]" for a constant index past the end, "secret values cannot
   index memory" for a secret one.
4. **Roots stay in L**: a static whose type holds a pointer into `L` is
   a root of `L`. It takes no initializer ("a root of lifetime compile
   takes no initializer"), and naming it – reading, writing, `&` – is
   allowed only in procedures `in L`, not even `in any`: "static head
   holds pointers into lifetime compile and can only be used in context
   compile".
5. **Reset in thread and boot**: `arena.reset(L)` is allowed only in
   procedures `in thread` and `in boot`: "arena.reset can only be used
   in context thread or boot".
6. **One lifetime per type**: a record or union may hold pointers into
   one lifetime only ("type Two holds pointers into two lifetimes", at
   the line of the declaration), and an arena's element type only into
   the arena's own lifetime ("arena bad of lifetime scratch cannot hold
   pointers into lifetime compile").
7. **Declarations**: an arena has at least one element ("arena z needs
   at least one element") and no top-level `secret` element type
   ("arena z cannot hold secret elements"); records with `secret` fields
   and arrays of `secret` elements are allowed. Arena and lifetime names
   are global names ("'nodes' is already defined at file:N").

Restricted mode allows arenas: they need no `trust` and no hardware
space, and the sandbox checks cover accesses through arena pointers and
to `A[i]` like those through `@T` ([codegen.md](codegen.md#arenas)).

### Why the rules are sound

`arena.reset(L)` runs in a `thread` or `boot` procedure. Only `boot` and
`thread` procedures can call those, so every procedure active below it
on the stack is a `boot` or `thread` procedure as well, and neither kind
may hold a pointer into `L` (rule 2): no procedure `in L` or `in any`
that could hold one is active. Interrupt handlers do not matter: `irq`
code can neither call into a lifetime nor hold its pointers, so
allocation needs no lock and the reset no wait. Outside locals, a
pointer into `L` can be stored only in the memory of `L`'s arenas
(rule 6) and in the roots of `L` (rule 4); the reset zeroes the roots,
and the old elements can be reached again only through `arena.new`,
which zeroes them. Two doors stay open and are counted: an arena pointer
handed to a `@T` parameter, which the callee could keep in a plain
static, and `trust`.

## Frame escapes

`&` of a local or a parameter has the type `frame@T`. The checker lets such
a pointer be bound, kept in a `var` local, dereferenced, indexed and passed
to a `@T` parameter (counted), and rejects storing it into a static, a field
or through a pointer, and returning it. `trust @T` is the explicit way out.

## Guest reads

`guest@T` ([types.md](types.md#guest-pointers), ADR 0088) is the
address of a `T` in a guest's memory. The checker keeps the guest's
memory out of reach and every read single:

- No access: `p^`, `p.f`, `p[i]` as values and stores through them are
  "guest@ addresses cannot be dereferenced; read them through a
  procedure" (also through `check_access`, so a `guest@` place never
  reaches a load or store). On the chain under `&` a field or index step
  with a `guest@` base is an address: `&p.f`, `&p[i]`, `&p.a[i].b` give
  `guest@F`.
- Affine bindings: per local and parameter of a `guest@` type the checker
  keeps the loop depth of the binding and the paths into it used so far.
  An occurrence of the name uses the whole binding (the empty path);
  `&p...` uses the path of fields, constant indexes and "any" indexes
  from the root; a comparison's operands and an assignment's target use
  nothing. Two paths overlap unless they differ at a step where both name
  distinct fields or distinct constant indexes; an overlap is "guest@
  pointer 'p' was already used; a place in the guest is read once". A
  `var` assigned anew forgets its uses and takes the current loop depth.
- Loops: a use at a loop depth above the binding's needs, for every
  loop level between, an index in the path that is the counter of the
  `for` statement standing at that level; else "guest@ pointer 'p' is
  used in a loop it was bound outside; bind it in the loop or index it
  with the loop's counter".
- Where it lives: the type of a static, record field, union payload,
  constant, array element, pointer target or arena element is never
  `guest@T` ("guest@ pointers live only in locals and parameters"); a
  procedure or a procedure type does not return one ("a guest@ pointer
  cannot be returned"); a store of one into anything but a `var` local
  is "a guest@ pointer cannot be stored outside a local; bind it with =
  or pass it as an argument"; `&p` is "the address of a guest@ pointer
  cannot be taken"; the any-pointer parameter of `sys.call` refuses it
  ("expected a pointer into memory, found guest@u8"); restricted mode
  refuses the type ("guest@ is not allowed in a run program").
- The rule is intraprocedural and flow-insensitive like the frame and
  secret rules: the branches of an `if` count as one path, so a value
  needed in both branches is read before the branch. `trust guest@T`
  makes a fresh pointer each time and is counted like every `trust`; the
  build's trust count is the measure of how many guest pointers the
  kernel makes.

The code generator is unchanged: a `guest@` pointer is an address like
`mem@`, and since nothing loads or stores through it, no code for the
space exists. Both compilers give the same answers; the seed's
`guest_tests.rs` and the self-hosted `check_test.tmxl` hold the accepted
and the refused programs.

## Secret values

`secret T` marks integer and `bool` values whose timing must not leak
(ADR 0013, [types.md](types.md#secret-values)). The checker follows the
label through a procedure and across typed parameters and results:

- Arithmetic, bitwise, shift and comparison operators, unary `-`, `~` and
  `not`, and `as` give a secret result when an operand is secret;
  comparisons give `secret bool`. The operands are matched by their plain
  types, so a `secret u64` and a `u64` may be added. `x as secret u8`
  labels a value.
- A load from a place whose element type is `secret T` gives `secret T`;
  `&` of such a place gives `secret@T` (or `frame@secret T` for a local).
- A plain value may go into a secret local, field, static, parameter or
  result without a mark. A secret value for a plain parameter or result,
  and a secret constant for a plain constant, is the ordinary mismatch
  ("expected u64, found secret u64").
- Pointers match exactly: a `@u8` for a `secret@u8` parameter or place is
  "expected secret@u8, found @u8"; `trust secret@u8 p` converts it.
- Procedure types compare parameter and result types exactly, so
  `proc(secret u64)` and `proc(u64)` do not fit each other.

Rejected, because the time the code takes would depend on the secret:

| Use of a secret value | Message |
| --- | --- |
| condition of `if`, `elif` or `while` | `secret values cannot steer control flow` |
| operand of `and` or `or` (they branch) | `secret values cannot steer control flow` |
| subject of a value `match` (M106) | `secret values cannot steer control flow` |
| start or end of a `for` range | `secret values cannot bound a loop` |
| index of `a[i]` or `p[i]` | `secret values cannot index memory` |
| dividend or divisor of `/` or `%` | `division by or of a secret value is not constant-time` |

Shifts by a secret amount stay allowed (constant time on x86).

Allowed and counted:

- `trust T k` with a secret operand declassifies it: the result is plain.
  It counts as a declassification and, like every `trust`, as a trust cast.
- Assigning or binding a secret value to a plain place (`var x: u8 = k`,
  `x <- k`, `buf[i] <- k`, `p.f <- k`) counts as a secret store; the value
  read back from there is plain. Binding with `=` or with `var` and no type
  keeps the label instead.
- Passing a `secret@T` for a `@T` parameter, intrinsics included, counts as
  a secret pointer handed to a plain pointer; a `frame@secret T` for a `@T`
  parameter counts as that and as a `frame@` pointer handed to a `mem@`
  parameter.

## Constants, layouts and initializers

- Constant values, array lengths, `align` amounts and handler vectors must
  be compile-time constants; constants may not depend on themselves or on
  statics.
- `align` must be a power of two; a record may not contain itself.
- Static initializers follow the table in
  [declarations.md](declarations.md#static).
- Handler vectors are 0 to 255, one handler per vector, and a handler takes
  exactly one parameter that points to a record.
- A constant index into an array – a static, local, field or element of
  type `[T; N]` – must be below `N`: `a[4]` on a `[u8; 4]` is "index 4 is
  out of range for [u8; 4]" at the line of the index, in both modes and
  also under `&`. The index may be any constant expression (`a[K - 1]`).
  An index through a pointer and an index into a zero-length array such
  as the `bytes` of a `str`, which its data follows, have no bound.
- A variable index into an array is proven in range or left to a check
  at run time (ADR 0057). It is proven when it is a `for` counter whose
  range ends at a constant of at most `N` and cannot start below 0 (an
  unsigned counter, or a constant start of at least 0), in that loop's
  body; when its type's largest value is below `N` (a `u8` into an array
  of 256 or more, a `u16` into one of 65536 or more); and when it is
  `e & C` with a constant `C` below `N` or `e % C` with a constant `C`
  from 1 to `N`, both unsigned. Any other index gets a check, which ends
  the program at an index of `N` or more with `fault: index <i> out of
  range <n> at <file>:<line>` ([codegen.md](codegen.md#index-checks));
  under `&` the index may also be `N`, the address just past the last
  element. `tamxlc build` prints how many indexes it checks and proves.

## Restricted mode

`run` on TamXOs runs a program inside the kernel, in ring 0, with no MMU
protection between the two, so the checker is the sandbox (ADR 0016). It
checks such a program in the restricted mode: `check_with(prog, dir,
require_entry, true)` in the seed, the static `check_restricted` set
before `check_program` in the compiler in TamXL. `tamxlc check --restricted`
and `tamxlc run --restricted` apply the same mode on the developer machine
([tooling.md](tooling.md#tamxlc-on-the-developer-machine)). Every other use
of the checker – `tamxlc build`, `tamxlc check` and `tamxlc run` without the flag,
and the shell's `check`, `build` and `test` – is unrestricted.

In restricted mode seven constructs are errors, and since M37 an
eighth: `in core` on a static or a procedure is "core is not allowed in
a run program" (an `asm proc` reports the asm rule first):

| Construct | Message | Line |
| --- | --- | --- |
| `trust T e`, also in constants and initializers | `trust is not allowed in a run program` | the line of `trust` |
| a pointer type `port@T`, `mmio@T` or `phys@T`, wherever a type is resolved | `port@, mmio@ and phys@ are not allowed in a run program` | the line of the type's use |
| `asm proc` | `asm procedures are not allowed in a run program` | the line of `asm proc` |
| `handler` | `handlers are not allowed in a run program` | the line of `handler` |
| a `cpu` intrinsic other than `cpu.pause` | `cpu intrinsics are not allowed in a run program` | the line of the call |
| a name that resolves to `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap`, `sys_call` or `sys_index`: read, written or under `&` | `the built-in statics are not available in a run program` | the line of the name |
| an integer literal other than 0 where a pointer is expected, also in static and constant initializers | `integer literals cannot become pointers in a run program` | the line of the literal |

- Each rule sits where its construct is checked and comes before that
  construct's other rules. `trust` is rejected before its target type is
  resolved, so `trust bool x` reports the restriction and not "trust
  converts to pointer or integer types", and `trust port@u8 x` reports
  `trust`. A hardware pointer type is rejected before its target type, so
  `port@u16be` reports the space, not the big-endian rule, and
  `port@Missing` not the unknown type. `asm proc` and `handler` are
  rejected at the start of the procedure's signature, before parameter
  types and vector. A `cpu` call is rejected as soon as the namespace is
  recognized, before its name and arguments. A built-in static is
  rejected as soon as the name resolves to it, before the rule for statics
  in constants; a local or parameter of the same name hides it as always.
  A literal is rejected where it would become a pointer, before the rule
  that allows that only in initializers, so `p == 0x1000` reports the
  restriction. `0` stays the null pointer.
- A type is resolved for statics, constants, parameters, results, typed
  bindings, record fields, union payloads, procedure types, pointer
  targets, `as`, `trust` and `sizeof`. For fields and payloads the line is
  that of the record or union, as for every layout error.
- The checker keeps its order of work: the first restricted construct in
  that order is reported, and a program can fail on an ordinary error
  before it reaches one.
- Allowed: `@T`, `frame@T` and `secret@T` pointers, `mem.copy`, `mem.set`,
  `sys.write`, `sys.call`, `cpu.pause`, `embed` and `secret` values. A local,
  parameter or static named `cpu` hides the namespace as always, so its
  fields are not intrinsics.
- Without the built-in statics a program cannot name the slots that
  `sys.write` and the sandbox checks go through, and holds no absolute
  address as a plain number; without literal pointers and `trust` every
  pointer it holds comes from `&`, a string or a pointer it was given.

The restricted mode takes away privilege – instructions and spaces that
reach hardware, and every way to forge a pointer – but the checker does
not bound memory. That part is the code generator's: a program compiled
for `run` is generated in sandbox mode, which checks every access through
a place, `mem.copy` and `mem.set` against the run buffer at run time
([codegen.md](codegen.md#sandbox-checks), ADR 0017). Those checks bound
memory, not objects: an index that lands on another of the program's own
objects inside the run buffer is not caught. Since those objects include
the program's control data (the bound slots, return addresses, its
code), a program written to escape can do so; the mode guards against
mistakes, not against a hostile author (ADR 0017).

## Targets

A build targets x86-64 unless its manifest names another `[kernel]
target` or `tamxlc check` gets `--target` (ADR 0119); `aarch64` is the
second, for the Raspberry Pi 400 of [roadmap 8](../roadmap8.md). The
checker knows the target (`check_for(prog, dir, require_entry,
restricted, target)` in the seed, the static `check_target` in the
compiler in TamXL, set like `check_restricted`) and refuses what only
x86-64 has: `port@` and `guest@` types, `handler` until the aarch64
vectors exist, and every `cpu` intrinsic but `cpu.hlt`, `cpu.cli`,
`cpu.sti` and `cpu.pause`, which every target has. For aarch64 the
checker assembles every `asm proc` body in the dialect of
[asm-a64.md](asm-a64.md) right after collecting procedures and statics
and reports its first error at its line (ADR 0128). A rule of the
restricted mode reports first. For aarch64 an atomic's `&place` must
lie on an 8-byte boundary by the record offsets the checker sees,
since AArch64's exclusive loads fault otherwise (ADR 0130, ADR 0131).
Both compilers generate AArch64 code: the seed for `tamxlc check` and
`run` from M87b on, the compiler in TamXL for the shell's `check
--target aarch64` from M87c on; from M88a on both build the aarch64
image of a manifest (ADR 0132).

## What the checker does not check

The checker is deliberately small. It does not detect:

- out-of-bounds indexing through a pointer (an index into an array is
  checked at compile time or at run time; restricted programs also get
  the sandbox's range checks on every access) or null-pointer
  dereferences;
- a procedure with a result that can reach its end without `return`;
- stores through a pointer to an `=` binding (`p = &x` then `p^ <- 6`
  changes `x`) or into the bytes of a `str`;
- concurrent access to statics from different contexts;
- what a procedure does with an arena pointer it received as a `@T`
  argument, or with one converted by `trust`: both are counted, not
  followed;
- anything inside `asm proc` bodies; only calls to them are checked against
  their headers;
- integer overflow, which wraps by definition, and division by zero at run
  time;
- unused names, unreachable code, or a `var x: u16be` declared without a
  value (accepted, but unreadable);
- the timing of a secret value after it was stored into a plain place and
  read back, of code that does not use the `secret` label, and of
  `asm proc` bodies.

## Error messages

All messages are prefixed with `file:N: ` unless noted.

### Names and declarations

| Message | Cause |
| --- | --- |
| `'X' is already defined at file:N` | a second constant, static, arena, lifetime or procedure named `X` (built-ins report `<builtin>:0`) |
| `type 'R' is already defined` | a named type, record or union named like a built-in type or another named type, record or union |
| `a named type needs an integer or floating-point base type` | `type B = T` with a `T` that is not `u8` ... `u64`, `i32`, `i64`, `f32` or `f64` |
| `duplicate field 'f' in record 'R'` | two fields with one name |
| `duplicate case 'A' in union 'U'` | two cases with one name (reported at the union's line) |
| `union payloads must be value types; use a pointer` | a record, array, union or big-endian payload (at the union's line) |
| `duplicate parameter 'x'` | two parameters with one name |
| `'x' is already defined in this block` | a second local of the same name in one block |
| `unknown name 'x'` | no local, parameter, constant, static or procedure `x` |
| `unknown type 'T'` | no built-in type, named type, record or union `T` |
| `unknown space 'x'` | `x@T` where `x` is neither a built-in space nor an arena |
| `unknown context 'x'` | `in x` where `x` is neither a built-in context nor a lifetime nor a domain |
| `record 'R' contains itself` | a record that embeds itself, directly or indirectly |
| `align must be a power of two` | `align 0` or `align 6` |
| `kmain must take one parameter and run in boot` | wrong `kmain` signature |
| `no kmain procedure` | (no prefix) `kmain` missing where it is required |

### Constants and statics

| Message | Cause |
| --- | --- |
| `constant 'A' depends on itself` | a cycle between constants |
| `constants must have a value type` | a record or array constant |
| `str constants need a string literal or an embed` | another expression for a `str` constant |
| `the value of constant 'A' is not a compile-time constant` | e.g. a procedure name or a call |
| `static 'x' cannot be used in a constant` | a static in a constant, array length, vector or static initializer |
| `expected an integer constant` | a non-integer where a constant integer is required |
| `expected a compile-time constant` | a run-time value in an array length, `align` or vector |
| `division by zero in constant` | `/ 0` or `% 0` in a constant expression |
| `static initializers must be constants` | a non-constant initializer of an integer, `bool` or pointer static |
| `array statics are initialized with [a, b, c]` | an array static with another initializer |
| `only integer arrays can have initializers` | an initializer for an array of records, pointers or `bool` |
| `initializer has 3 items, the array holds 2` | too many items |
| `array initializers must be constants` | a non-constant item |
| `records cannot have initializers` | `static r: R = ...` |
| `expected U, found u64` | `static u: U = 0` for a union `U`: unions have no initializer, a literal gives the placement text |
| `str statics are initialized with a string literal or embed` | another expression for a `str` static |
| `procedure statics are initialized with a procedure name` | another expression for a procedure-typed static |
| `array too large` | (no prefix) an array whose size overflows 64 bits |

### Procedures and handlers

| Message | Cause |
| --- | --- |
| `parameter 'r' must have a value type; pass records by pointer` | a record, union, array or big-endian parameter |
| `procedures can only return value types` | a record or array result |
| `handler vectors range from 0 to 255` | vector out of range |
| `vector 3 already has a handler` | two handlers for one vector |
| `a handler takes exactly one parameter: a pointer to the frame record` | wrong handler parameters |
| `cannot call 'f' (context irq) from context boot` | context rule, also `cannot call 'push' (context compile) from context any`; for a call through a value: `cannot call this procedure (...)` |
| `cannot call 'touch' (context any) from context core: it uses the static 'procs'` | a call from `core` to an `any` procedure that is not core-safe; the reason may also be `it calls through a procedure value`, `it uses sys.write`, `it is an asm procedure` (one whose body names a static or a procedure) or `it calls 'x', which is not core-safe` |
| `static 'procs' is not in core and cannot be used in context core` | a static without `in core` in `core` code |
| `a call through a procedure value in context core needs a procedure type in core` | a call through a value whose type is not `in core` |
| `sys.write cannot be used in context core` | a `sys` intrinsic in `core` code |
| `only core or a domain may follow the in of a static` | `static x : u64 in boot` |
| `unknown domain 'disk'` | a static or `enter` naming no domain |
| `static 'files' is in domain fs and can only be used there; enter fs first` | a domain's static outside it |
| `static 'plain' is not in domain fs and cannot be used there` | a plain static in a domain's code |
| `cannot call 'peek' (context any) outside domain fs: it uses the static 'files'` | an `any` procedure reaching a domain, called from outside it; also `it calls 'x', which needs domain fs` |
| `cannot call 'mid' (context any) from domain net: it calls 'peek', which is not safe in net` | an `any` procedure reaching another domain or the first core's statics, called from a domain; also `it uses the static 'x'`, `it is an asm procedure`, `it calls through a procedure value` |
| `cannot call 'opens' (context any) from domain fs: it enters net, which does not come before fs` | an `any` procedure entering a domain out of order |
| `a call through a procedure value in domain fs needs a procedure type in fs` | a call through a value of another context in a domain |
| `the order of the domains has a cycle through 'a'` | `domain a after b` with `domain b after a` |
| `unknown domain 'zz' after after` | a name after `after` that is no domain |
| `domain 'fs' is already declared` | two declarations of one domain |
| `'thread' is a built-in context, not a domain` | `domain thread` |
| `cannot call 'touch' (context any) from context worker: it calls 'deeper', which is not worker-safe` | a call from `worker` to an `any` procedure that is not worker-safe; also `it uses the static 'x'`, `it calls through a procedure value`, `it is an asm procedure` |
| `static 'plain' is neither shared nor guarded and cannot be used in context worker` | a plain static in `worker` code |
| `a call through a procedure value in context worker needs a procedure type in worker or any` | a call through a value of another context |
| `shared static 'w' is used only through its address, as in atomic.add(&w, 1)` | a shared static read or written directly |
| `shared static 'p' cannot be a pointer; share what it points to` | `static p : @u64 shared` |
| `static 'g' is guarded by 'm' and can only be used inside locked m` | a guarded static outside its lock |
| `static 'h' is guarded by 'x', which must be a shared static of type u64` | a guard that is no shared `u64` |
| `atomic.add needs a pointer to a 64-bit integer, found @u32` | an atomic on anything but a 64-bit integer word |
| `atomic.store takes 2 arguments, found 1` | argument count of an atomic |
| `unknown intrinsic atomic.inc` | an atomic that does not exist |
| `call takes 2 arguments, 1 given` | argument count; for intrinsics the name replaces `call`: `cpu.wrmsr takes 2 arguments, 1 given` |
| `unknown intrinsic cpu.frob` | a `cpu.`, `mem.`, `sys.` or `arena.` call that is not an intrinsic |
| `u64 cannot be called` | calling something that is not a procedure |

### Statements

| Message | Cause |
| --- | --- |
| `u16be and u32be are storage types; declare the local as u16 or u32` | big-endian local with a value |
| `records and arrays cannot be initialized; declare them without a value` | `var buf: [u8; 4] = ...` |
| `records and arrays cannot be assigned as a whole` | `a <- b` for records, arrays or unions |
| `'x' was bound with '=' and cannot change; declare it with var` | `<-` to an `=` binding, a `for` counter, a `match` binding or an `is` binding (all immutable) |
| `parameter 'a' cannot be assigned` | `<-` to a parameter |
| `'X' is not assignable` | `<-` or a compound assignment to a constant or procedure |
| `locked needs a shared static of type u64, found 'x'` | `locked` of anything else |
| `lock 'm' is already held here` | `locked m` inside `locked m` |
| `return cannot leave locked m; the lock would stay taken` | `return` inside `locked` |
| `break and continue cannot leave locked m; the lock would stay taken` | `break` or `continue` of a loop around `locked` |
| `locked needs the procedures lock_take and lock_give of lib/thread.tmxl` | `locked` without the two procedures |
| `enter needs the procedures domain_enter and domain_leave` | `enter` without the two procedures |
| `enter cannot be used in context irq` | `enter` in a handler |
| `domain fs is entered already here` | `enter fs` inside `fs` |
| `domain fs cannot enter net, which does not come before it (domain fs after net)` | `enter` against the order |
| `return cannot leave enter fs; the domain would stay taken` | `return` inside `enter`; the same for `break` and `continue` |
| `not an assignable place` | `<-` to an expression that is not a place |
| `condition must be bool, found u64` | `if`, `elif` or `while` with a non-`bool` condition |
| `secret values cannot steer control flow` | `if`, `elif` or `while` with a secret condition, or a value `match` with a secret subject |
| `for ranges must be integers` | a non-integer range start |
| `secret values cannot bound a loop` | a secret start or end of a `for` range |
| `for step must be a constant above 0` | `by s` with a step that is not a constant, 0, or negative (M106) |
| `break and continue need an enclosing loop` | `break` or `continue` outside a loop |
| `unknown loop label 'x'` | `break x` or `continue x` without an enclosing loop of that label (M105) |
| `loop label 'x' is already used by an enclosing loop` | a labelled loop inside a loop of the same label (at the inner loop's line) |
| `this procedure returns nothing` | `return x` without a declared result |
| `return needs a value here` | bare `return` with a declared result |
| `only calls can stand alone as statements` | an expression statement that is not a call |
| `match needs a union, an integer, a bool or a pointer to a union, found f64` | a `match` subject that is no union place, `@U`, `frame@U` or `A@U`, no integer and no `bool` (M106) |
| `expected a case name` | an item of a union `match` that is not a plain case name, such as a number or a range (at the arm's line) |
| `union 'Shape' has no case 'Square'` | a `case` arm (at its line, also for one case of a multi-case arm), a literal or an `is` naming an unknown case |
| `case 'Circle' is matched twice` | a case named a second time in one `match`, in another arm or in the same one (at its line) |
| `case 'Empty' has no payload to bind` | `case Empty(e)` (at the arm's line) or `if u is Empty(e)` (at the line of `is`) for a case without payload |
| `a binding on is is only allowed as the condition of if or elif` | `u is Case(x)` anywhere but as the whole condition of `if` or `elif` (at the line of `is`) |
| `match does not cover case 'Rect'` | a `match` without `else` that misses a case; the first missing one in declaration order is named (at the `match` line) |
| `else is unreachable: every case is covered` | a `match` whose arms cover every case and that has an `else` (at the `match` line) |
| `expected a compile-time constant` | an item of a value `match` that is no constant, such as a local |
| `empty range 5 .. 5` | a range of a value `match` without a value, `5 .. 5` or `6 ..= 5` (at the arm's line) |
| `value 5 is matched twice` | a value held by two items of a value `match`, the smallest such value (at the arm of the second item) |
| `match does not cover 7` | a value `match` without `else` that misses a value; the smallest missing one, signed for a signed type, `true` or `false` for a `bool` (at the `match` line) |
| `else is unreachable: every value is covered` | a value `match` whose items cover every value and that has an `else` (at the `match` line) |
| `a binding needs a union case` | `case A(x)` in a value `match` (at the arm's line) |

### Expressions and types

| Message | Cause |
| --- | --- |
| `expected @u8, found frame@u8` | type mismatch (any pair of types) |
| `a value is needed here, found [u8; 4]` | a record, union, array, big-endian or `unit` where a value is needed |
| `literal 300 does not fit u8` | literal out of range for the expected type |
| `integer literals become pointers only in static and constant initializers; use trust` | a non-zero literal used as a pointer in a procedure |
| `+ needs two integers of the same type, found u8 and u16` | arithmetic or bitwise operands differ, also `f32` with `f64` or two named floating-point types |
| `% needs integers; the remainder of floating-point values is math_fmod in /lib/math.tmxl` | `%` on floating point |
| `& needs integers, found f64` | a bitwise operator on floating point |
| `literal does not fit f64` | a floating-point literal that rounds to infinity in its format |
| `cannot convert bool to f64 with as` | `as` between `bool` and floating point |
| `a secret value cannot become floating point` | `as` from a secret integer to floating point |
| `port@ cannot hold floating-point types` | `port@f32` or `port@f64` |
| `float.sqrt needs a floating-point value, found u64` | `float.sqrt` or `float.bits` of a non-floating-point value |
| `floating point is only for programs` | floating point in a kernel build from a manifest |
| `shifts need integer operands` | `<<`/`>>` on non-integers |
| `cannot compare bool with u64` | comparison of different types, ordered comparison of `bool` or pointers |
| `and needs bool operands` | `and`/`or` on non-`bool` operands |
| `secret values cannot steer control flow` | `and`/`or` with a secret operand |
| `division by or of a secret value is not constant-time` | `/` or `%` with a secret operand |
| `not needs a bool` | `not` on a non-`bool` |
| `unary operator needs an integer` | `-` or `~` on a non-integer |
| `as only converts to integer and floating-point types; use trust for pointers` | `as` with a target that is neither an integer nor a floating-point type |
| `cannot convert @u8 with as` | `as` on a pointer or other non-integer |
| `trust converts to pointer or integer types` | `trust` to `bool`, `str`, a record, a `secret` type ... |
| `trust cannot convert proc() -> u64` | `trust` of a procedure value or a `bool` |
| `phys@ addresses cannot be dereferenced; map them first` | `^`, `[ ]` or `.` on a `phys@` pointer |
| `port@ accesses must be u8, u16 or u32, found u64` | wrong width or signed type through `port@` |
| `port@ cannot hold big-endian types` | `port@u16be` |
| `secret applies to integer and bool types` | `secret` before a pointer, record, array, `str`, procedure type or another `secret` |
| `secret@ cannot hold big-endian types` | `secret@u16be` |
| `u64 has no fields` | `.f` on something that is not a record, record pointer or `str` |
| `record 'R' has no field 'z'` | unknown field |
| `index must be an integer` | a non-integer index |
| `secret values cannot index memory` | a secret index |
| `index the bytes of a str with s.bytes[i]` | `s[i]` on a `str` |
| `u64 cannot be indexed` | `[ ]` on a non-pointer, non-array |
| `index 4 is out of range for [u8; 4]` | a constant index of at least `N` into a `[T; N]` array, `N` > 0 (at the index's line) |
| `u64 cannot be dereferenced` | `^` on a non-pointer |
| `& needs a place: a local, a static, a field, an element or a dereference` | `&` of a value |
| `a frame@ pointer to a local cannot be stored outside the frame; bind it with = or pass it as an argument` | frame escape through a store |
| `a frame@ pointer to a local cannot be returned` | frame escape through `return` |
| `guest@ addresses cannot be dereferenced; read them through a procedure` | `p^`, `p.f`, `p[i]` as a value or a store through a `guest@` pointer |
| `guest@ pointer 'd' was already used; a place in the guest is read once` | a second use of a `guest@` binding or of a used place in it |
| `guest@ pointer 'd' is used in a loop it was bound outside; bind it in the loop or index it with the loop's counter` | a use in a loop without a `for` counter of that loop in the path |
| `guest@ pointers live only in locals and parameters` | a static, field, payload, constant, array element or pointer target of type `guest@T` |
| `a guest@ pointer cannot be returned` | a result type `guest@T` |
| `a guest@ pointer cannot be stored outside a local; bind it with = or pass it as an argument` | a `guest@` pointer stored into a static, a field or through a pointer |
| `the address of a guest@ pointer cannot be taken` | `&p` of a `guest@` binding |
| `array literals are only allowed as static initializers` | `[a, b]` in a procedure |
| `a union value can only be assigned to a place of its type` | a union literal anywhere but on the right of `<-` to a place of its union |
| `case 'Circle' takes a payload` | `Shape.Circle`, `Shape.Circle()` or more than one payload for a case with a payload |
| `case 'Empty' takes no payload` | `Shape.Empty(x)` or `Shape.Empty()` for a case without payload |
| `payloads are read with match` | `.Case` on a union place or a pointer to a union |
| `is needs a union or a pointer to one, found u64` | an `is` operand that is no union place, `@U`, `frame@U` or `A@U` |
| `cannot embed path: reason` | the file of an `embed` cannot be read |

### Arenas and lifetimes

| Message | Cause |
| --- | --- |
| `arena z needs at least one element` | an arena `[T; 0]` |
| `arena z cannot hold secret elements` | an arena whose element type is `secret T` |
| `arena bad of lifetime scratch cannot hold pointers into lifetime compile` | an element type that holds pointers into another lifetime |
| `type Two holds pointers into two lifetimes` | a record or union with pointers into two lifetimes (at its line) |
| `a root of lifetime compile takes no initializer` | a static that holds pointers into a lifetime, with `=` |
| `a pointer into lifetime compile cannot be used in context boot` | a parameter, result, local or expression holding such a pointer outside `in compile` and `in any` |
| `arena nodes can only be used in context compile` | `arena.new`, `arena.used` or `nodes[i]` outside `in compile`, also in constants, initializers and array lengths |
| `static head holds pointers into lifetime compile and can only be used in context compile` | a root named outside `in compile` |
| `arena.reset can only be used in context thread or boot` | `arena.reset` in any other context; for a lifetime that is a domain `..., or in enter of its domain from there` |
| `arena nodes cannot be used as a value` | an arena name as a value, under `&`, `.`, `^`, `<-` or as a callee |
| `unknown arena 'x'` | `arena.new` or `arena.used` with a name that is no arena |
| `unknown lifetime 'x'` | `arena.reset` with a name that is no lifetime |
| `arena.new takes 1 or 2 arguments, 3 given` | a wrong argument count; `arena.used` and `arena.reset` say `takes 1 arguments` |
| `the count of arena.new must be an integer` | a count of another type |
| `secret values cannot steer control flow` | a secret count for `arena.new` |
| `trust cannot convert between an arena pointer and phys@, mmio@ or port@` | `trust` between an arena pointer and a device space, either way |

### Restricted mode

Only with the restricted flag ([Restricted mode](#restricted-mode)).

| Message | Cause |
| --- | --- |
| `trust is not allowed in a run program` | a `trust` conversion (at the line of `trust`) |
| `port@, mmio@ and phys@ are not allowed in a run program` | a pointer type of a hardware space (at the line of the type's use) |
| `asm procedures are not allowed in a run program` | an `asm proc` (at its line) |
| `handlers are not allowed in a run program` | a `handler` (at its line) |
| `cpu intrinsics are not allowed in a run program` | a `cpu.` call other than `cpu.pause`, also an unknown one (at the call's line) |
| `the built-in statics are not available in a run program` | a name that resolves to `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap`, `sys_call` or `sys_index` (at the name's line) |
| `integer literals cannot become pointers in a run program` | a non-zero integer literal where a pointer is expected, initializers included (at the literal's line) |

### Targets

Only for a target other than x86-64 ([Targets](#targets)).

| Message | Cause |
| --- | --- |
| `port@ is x86-64 only; this build targets aarch64` | a `port@` type (at the line of its use) |
| `guest@ is x86-64 only; this build targets aarch64` | a `guest@` type (at the line of its use) |
| `handlers are x86-64 only; this build targets aarch64` | a `handler` (at its line) |
| `atomic.add needs an 8-byte aligned word on aarch64; this one lies at byte 13 of its record` | an atomic on `&place` off its 8-byte boundary, for aarch64 |
| `cpu.rdmsr is x86-64 only; this build targets aarch64` | `cpu.lgdt`, `cpu.lidt`, `cpu.invlpg`, `cpu.cr2`, `cpu.cr3`, `cpu.set_cr3`, `cpu.rdtsc`, `cpu.rdmsr` or `cpu.wrmsr`, each with its name (at the call's line) |

See also: [types.md](types.md) · [declarations.md](declarations.md) ·
[statements.md](statements.md) · [expressions.md](expressions.md)
