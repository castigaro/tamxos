# ADR 0155 – The language grows complete

Status: accepted

## Context

TamXL grew by need: a feature entered the seed when three call sites
asked for it (ADR 0001), and ADR 0111 kept that rule for future features
after floating point departed from it. The manual lists what this left
out: compound assignment and labels, `match` on integers, `i8` and
`i16`, a check for missing returns, integer intrinsics, records as
values, literals for aggregates, slices, methods, modules, `defer`,
generics, variadic parameters, nested procedures, operators for records,
nested lifetimes and vectors. Programs beyond the kernel – games, tools,
the apps of `tamxos-apps` – need most of them, and counting call sites in
the kernel does not see those programs.

## Decision

**The rule.** This ADR replaces ADR 0111's sentence "The rule of three
call sites stands for future features"; ADR 0111 stays as history.
`CONTRIBUTING.md` says, in both languages:

- Novelty lives in the type checker, never in the code generator: a
  language feature is a rule of the checker and a lowering onto the
  emitters' operations (ADR 0129). A new emitter operation comes only
  where a feature cannot be lowered onto the existing ones, or with the
  optimizer, and always in both emitters of both compilers.
- Features come complete. The language grows by the rounds of roadmap 9,
  not by counting call sites: a feature enters both compilers in one
  round, at the level of the common systems languages (C, Rust, Go,
  Zig), with its tests, its bytes in `gen_test` and `gen_a64_test` and
  its pages of the language manual; its ADR names what it leaves out and
  why. Code that does not use a new feature compiles to the same bytes
  as before, the optimizer's rounds excepted. A feature outside roadmap
  9 comes by the user's decision.

**Roadmap 9** ([roadmap9.md](../roadmap9.md)) holds twenty rounds, M105
to M124, in this order: compound assignment and labels; `match` on
integers and stepped and reverse `for`; `i8` and `i16`; the return
check; integer intrinsics; the optimizer's first stage; records, unions
and arrays as values; literals for aggregates; slices; methods; modules
and `private`; `defer`; generics for procedures, then for records and
unions; variadic parameters with `lib/fmt.tmxl`; nested procedures;
operators for records and unions; nested lifetimes and arenas with
memory at run time; registers for locals; vectors of 128 bits.

**Principles of every round:**

- New words are context words, never reserved keywords (`defer`,
  `module`, `private`, `lifetime`, `reverse`, the names of constraints
  and of the new types), so no program of `tamxos-apps`, the course or
  the series breaks. New punctuation: `+=`, `-=`, `*=`, `/=`, `%=`, `&=`,
  `|=`, `<<=`, `>>=`, `xor=` (one token) and `..=`.
- Bytes stay: the listings of files that neither use the new feature nor
  include a changed file are the same before and after a round, with and
  without the restricted mode; the optimizer's rounds are the exception.
- Existing code is not rewritten for a new feature. New code may use it;
  the kernel's sources, the compiler in TamXL included, use a feature at
  the earliest in the round after its introduction, once the bootstrap
  release that knows it is published.
- No hidden allocation: intermediate values are frame slots the checker
  fixes at compile time, as the hidden slots of `for` and `match` are
  today; slots are never reused.
- Every new feature is allowed in a run program as long as it forges no
  pointer; the sandbox checks every new memory access as it checks the
  old ones.
- Error messages are English, word for word the same in both compilers,
  with the line, and listed in `checker.md`.
- No target is left out: every feature runs on x86-64 and AArch64, in the
  seed and in the compiler in TamXL; a new emitter operation enters
  `codegen/x86.rs`, `codegen/a64.rs`, `gen_x86.tmxl`, `gen_a64.tmxl` and
  `gen_emit.tmxl` at once.
- The manual in both languages names every feature, and the overview of
  the series for the advanced names it too; no new lesson and no video.

**Left out for good**, with the reasons:

| Feature | Reason |
| --- | --- |
| `++`, `--` | `--` starts a comment; Rust, Python and Swift have neither; `x += 1` is the same code |
| `goto` | labelled loops and `defer` cover its uses |
| exceptions, `try`, `?` | errors travel explicitly through unions, `match` and `if … is`; a propagation operator would need a built-in result type, and the language has no built-in library types |
| tuples, several results | records as values with literals (M111, M112) do the same |
| `u128`, `i128` | `int.mul_hi`, `int.carry` and `int.borrow` (M109) cover cryptography; a value is one word |
| interfaces, traits, dynamic dispatch | procedure fields bind dynamically, as the drivers do, generics statically |
| overloading, default values, named arguments | one way to call, as in C, Go and Zig; named fields only in record literals |
| lambdas as expressions, escaping closures | an escaping closure needs memory the language never takes by itself, and a lambda in an expression does not fit the line-based syntax; nested procedures that do not escape come with M120 |
| string operators (`+`, `==` on bytes) | they would need memory or hide costs; `lib/fmt` formats (M119) |
| bit fields, unions without a tag | shifts and masks; `trust` |
| enumerations with fixed values | named types with constants; unions without payloads |
| overflow checks at run time | wrapping is the definition; `int.add_overflows` and its siblings (M109) check explicitly |
| conditional compilation | roots and providers per target (ADR 0120) |
| inline assembler | `asm proc` |
| thread-local statics | threads get their data as parameters |
| AVX, vectors of 256 bits | the kernel would need XSAVE and the Pi has no 256 bits; vectors of 128 bits come with M124 |

**M105, compound assignment and labelled loops:**

- `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `xor=`, `<<=` and `>>=`.
  `t op= e` works like `t <- t op e`, but the place is evaluated once: its
  address, its load, the value, the operator, the narrowing, the store.
  The target follows the rules of `<-`, the operands those of `t op e`;
  both keep their messages, and no new message comes. A store to a local
  writes its whole 64-bit slot, as `<-` does. On `mmio@` it is one load
  and one store, on `port@` one `in` and one `out`, in a run program one
  address check.
- `xor=` is one token when `=` follows the word `xor` directly and starts
  no `==`. The other marks are matched before the marks they start with;
  none of them was valid outside strings and comments before.
- A label `name:` stands directly before `while`, `loop` or `for` ("a
  label stands before while, loop or for"), and `break name` and
  `continue name` leave or continue that enclosing loop. Labels have a
  name space of their own per procedure. "unknown loop label 'x'" and
  "loop label 'x' is already used by an enclosing loop" are the new
  messages of the checker; leaving `locked` or `enter` through a label
  keeps the existing ones.
- The lowering uses the emitters' operations only: `gen_addr`,
  `check_addr` (not for a local or static named directly), `push`, `load`
  (a local through `load_frame`), `push`, the value, `pop_left`, `binary`
  or `float_binary`, `normalize`, `pop_second`, `store`. The loop stack of
  the lowering carries the labels.
- In the compiler in TamXL `N_ASSIGN` holds the operator's `BIN_*` in
  `val` (0 for `<-`), and the loops, `N_BREAK` and `N_CONTINUE` hold a
  label's name id in `e`. The compound marks take the token numbers 31
  to 40.

**Deviations from the plan:** two, both forced by keeping the old token
numbers. Before M105 `<<=` and `>>=` lexed as `<<` or `>>` followed by
`=`, so the lexer test of `front_test` that showed this changed with the
round. `punct_lookup` tries the marks 31 to 40 before 1 to 30 instead of
taking them in table order, so the numbers of the old punctuation, which
the parser and the editor's lexer copy use, stay as they were.

## Consequences

- Twenty rounds, each a milestone with its bootstrap release and the
  whole suite.
- The tables of the compiler in TamXL feel the pressure of generics,
  modules and methods; they grow by the rule of the tables.
- Only the return check of M108 can break a program in `tamxos-apps`; that
  round stops before its merge and asks.
