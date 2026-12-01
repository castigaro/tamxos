# ADR 0013 – Secret values: a nominal label against timing leaks

Status: accepted (M8)

## Context

The research question of the project is how much kernel correctness
nearly free nominal labels can enforce. Spaces and contexts are in place;
the third label promised in ADR 0001 is `secret@`, for the cryptographic
code of M3: keys and derived values must never steer a branch, index
memory or feed a division, because the time such code takes would then
depend on the secret.

## Decision

- A value type may carry the qualifier `secret`: `secret u8`, `secret u64`,
  `secret bool`. A pointer to secret elements in RAM is written
  `secret@T` and is the mem space with a `secret T` element; `[secret u8;
  32]` and record fields `k : secret u64` work the same way.
- The label follows values inside a procedure and across typed
  parameters and results: arithmetic, bit operations, comparisons and
  `as` with a secret operand give a secret result; a load through
  `secret@T` gives `secret T`; `&` of a secret place gives `secret@T`.
- The checker rejects the four uses that leak time: a secret condition
  of `if` or `while`, a secret bound of `for`, a secret index, and a
  secret operand of `/` or `%`. Passing a secret value where a plain
  parameter is declared, and returning one where a plain result is
  declared, is an error too, so helper procedures must say what they
  handle.
- `trust T expr` declassifies a secret value (the number of such `trust`
  sites in the source is reported next to the trust count; it is a static
  count, not a run-time one). Storing a secret value
  into a plain place and handing a `secret@T` to a `@T` parameter are
  allowed and counted as hand-overs, like `frame@` to `mem@`: memory is
  not where the time leaks, and the crypto code writes its results into
  ordinary buffers.
- The code generator ignores the label: the image of a program is the
  same with and without `secret`, so the byte comparison between the seed
  and the port keeps holding.
- The crypto modules and the key exchange label their keys, seeds,
  scalars and derived keys; the number of places the checker flagged in
  that conversion, and how many of them were real variable-time code, is
  recorded in the roadmap as the research result.

## Consequences

- A label that costs one keyword and a few checker rules; nothing changes
  in generated code.
- The label is lost when a secret value is written to unlabeled memory
  and read back, which is the known limit of a nominal, intraprocedural
  label and is documented in the manual.
- Shifts by secret amounts stay allowed (constant time on x86); a port to
  another architecture would revisit that.
