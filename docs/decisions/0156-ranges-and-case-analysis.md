# ADR 0156 – Ranges and case analysis

Status: accepted

## Context

`match` read only unions, and `for` counted upwards in steps of one over
a half-open range, so the last value of a type could not be reached:
`for i in 0 as u8 .. 256` does not check, since 256 is no `u8`. Programs
wrote chains of `if` and `elif` over a value and `while` loops with a
counter of their own for steps and downward loops. C, Rust, Go and Zig
have a case statement on integers, and Rust and Zig check that it covers
every value. Roadmap 9 (ADR 0155) plans this as M106.

## Decision

**`..=`** is a new punctuation mark, matched before `..`; `a..=b` was
`..` followed by `=` before and valid nowhere.

**`match` on integers and `bool`:**

- The subject is a value of an integer type, a named integer type or
  `bool`; a big-endian field reads as its host-order type. A `secret`
  subject is "secret values cannot steer control flow"; anything that is
  neither such a value nor a union or a pointer to one is "match needs a
  union, an integer, a bool or a pointer to a union, found f64" (the old
  message named only unions).
- An item is a compile-time constant of the subject's type, `lo .. hi`
  (half-open) or `lo ..= hi` (inclusive); literals take the subject's
  type. Messages: "expected a compile-time constant", the type messages
  of the operands, "empty range 5 .. 5" and "empty range 6 ..= 5".
- No value may be matched twice ("value 5 is matched twice", the
  smallest such value, at the arm of the second item that holds it).
  Without `else` every value of the type must be covered ("match does not
  cover 7", the smallest missing one, printed signed for a signed type
  and as `true` or `false` for a `bool`); with `else` and every value
  covered it is "else is unreachable: every value is covered". A binding
  `case A(x)` in such a match is "a binding needs a union case".
- The subject is evaluated once into the hidden slot; the arms are tried
  in source order and none falls through.
- The parser reads every item as an expression with an optional range.
  A single item `Name(name)` is the union binding as before; beside other
  items it is the parse error "a binding needs a single case". In a
  union match an item that is not a plain case name is "expected a case
  name".

**`for` with `..=`, `by` and `reverse`:**

- `for i in a ..= b` runs to `b` inclusive. `by s` takes a constant
  `s > 0` of the counter's type ("for step must be a constant above 0").
  `reverse` runs the same range from the top down: `a .. b reverse` gives
  `b − 1, …, a`, `a ..= b reverse` gives `b, …, a`, with `by s` in steps
  from the top. The range is empty when `a >= b` (half-open) or `a > b`
  (inclusive), signed for a signed counter.
- The step never overflows: after the body, the target of `continue`,
  the loop ends when the distance from the counter to the end, unsigned
  in 64 bits, lies below `s`, and otherwise moves the counter by `s`. So
  `for i in 0 as u8 ..= 255` runs 256 times and `for i in 0 ..= n
  reverse` ends at 0.
- `by` and `reverse` are context words after the end of the range,
  where the expression parser stops before a name; they stay free as
  names. `a .. b` without both keeps exactly the code it had.
- A counter that never goes below 0 and stops at a constant `c` with
  `..=` is below `c + 1` for the index proofs (ADR 0057), as one of
  `.. c` is below `c`.

**Code:** four new emitter operations in both emitters of both
compilers, since a jump on a value and the overflow-safe step cannot be
lowered onto the existing ones:

| Operation | x86-64 | AArch64 |
| --- | --- | --- |
| `case_eq(v, label)` | `cmp rax, imm32` or through rcx, `je` | `cmp x0` with `#imm12` or x17, `b.eq` |
| `case_range(lo, width, label)` | `mov rcx, rax; sub rcx, lo; cmp rcx, width; jb`, rdx for 64-bit immediates | x16 = x0 − lo, `cmp`, `b.lo` |
| `for_range_test(low, high, signed, inclusive, end)` | `cmp`, `jge`/`jae`/`jg`/`ja`, `dec qword [high]` without `..=` | `cmp`, `b.ge`/`b.hs`/`b.gt`/`b.hi`, `sub`, `str` |
| `for_range_step(counter, bound, step, down, end)` | distance in rax, `cmp`, `jb`, `add`/`sub qword [counter]` | distance in x1, `cmp`, `b.lo`, `add`/`sub`, `str` |

The checker computes the width of a range, `hi − lo + 1` in 64 bits; a
range that holds every value of its type becomes an unconditional jump.
Per arm the subject is loaded, every item jumps into the body, and a jump
goes on to the next arm. Upwards the counter starts at `a` and the limit
slot holds the top; reverse the counter starts at the top and the limit
slot holds `a`; both slots stay those of today.

**Two tables** of the compiler in TamXL double under the rule of the
tables: the symbols from 16384 to 32768 entries (512 KiB more in
`compile`), since `shell_test` reached 16392 symbols with this round,
and the source buffer from 256 to 512 KiB per file (256 KiB more),
since `check_test.tmxl` outgrew it. The round deploys with a bootstrap
and installs the seed's image on a real PC first.

## Left out

- Jump tables: M110 turns dense value matches into tables; until then
  every item is a comparison.
- Non-constant items and patterns beyond values and ranges (guards,
  bindings of the value, nested patterns): the case statements of C, Go
  and Zig take constants too, and a condition is an `if`.
- Floating-point subjects: equality of floating-point values is a poor
  case analysis, and NaN matches nothing.
- A step that is not a constant, and negative steps: `reverse` gives the
  direction, and a constant step keeps the end test free of a division.
- `match` as an expression: an arm assigns a `var` declared before it,
  as with `if`.

## Consequences

- `match` covers integers and bools with the same rules of coverage as
  unions; code without the new forms keeps its bytes, union matches
  included.
- M108 can rely on value matches for its return check, and M110 on the
  comparison chains it replaces with tables.
