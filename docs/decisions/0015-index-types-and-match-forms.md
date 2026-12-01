# ADR 0015 – Distinct index types and two match forms

Status: accepted (M10)

## Context

M9 showed that tagged unions make dispatch exhaustive but cannot tell
one `u64` payload from another: a blob index used as a procedure index
compiles. M9 also left two ergonomic gaps: every case needs its own arm,
even when several cases share a body, and taking a payload out in
straight-line code needs a `match` with an `else return`.

## Decision

- `type Name = IntType` declares a distinct integer type: it has the
  width and signedness of its base type, literals adapt to it, and
  arithmetic and comparisons work between values of the same named
  type, but it never mixes with its base type or another named type
  without `as`. Named types may be `secret`, may be payloads, fields,
  parameters and constants, and may index arrays like any integer. The
  code generator treats a named type as its base kind, so the image is
  unchanged by the names.
- `case A, B then` lists several cases in one arm; such an arm cannot
  bind a payload. Exhaustiveness and duplicate checks count every listed
  case.
- `if u is Case(x) then ... end` (also in `elif`) binds the payload for
  the body; the binding form is only allowed as the whole condition of
  `if` or `elif`, so the scope of `x` is the body and nothing else.
- The compiler written in TamXL gives its blob, procedure, static, type
  and node indices distinct types; the messages the checker raises during
  that conversion are the research result of M10.

## Consequences

- A nominal integer type costs one keyword and no code; the checker's
  rules are the existing compatibility rules with named types kept
  apart.
- Mixing indices by mistake becomes a compile error where typed values
  meet (a call, a field, a payload, an operand), not a wrong test result
  later; arrays carry no index type, so a raw `table[i]` is not checked
  and the protection comes from typed accessors around the tables. The
  price is an `as` at every deliberate conversion, which is where a
  reader should look anyway.
- `match` arms get shorter where cases share a body, and payload access
  in straight-line code loses the guard boilerplate.
