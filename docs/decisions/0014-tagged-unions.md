# ADR 0014 – Tagged unions and match

Status: accepted (M9)

## Context

Since M2 the roadmap has deferred tagged unions and `match`. The kernel
encodes "a kind plus a payload" by hand in many places (tokens, static
initializers, constant values, the scp and SSH states, TCP connection
states), with a `u64` kind and fields that are only meaningful for some
kinds. The checker cannot see which payload belongs to which kind, and
nothing checks that a dispatch covers every kind. With the compiler
written in TamXL there are enough call sites to justify the feature.

## Decision

- A `union` declares named cases with an optional payload of a value
  type (integers, `bool`, pointers, `str`, procedure values, `secret`
  values). A union is a memory type like a record: it lives in statics,
  locals, fields and arrays and is reached through places and pointers.
  Layout: the tag (`u64`, the case index in declaration order) at offset
  0, the payload at offset 8; the size is 8 when no case has a payload,
  16 otherwise.
- A union value is written only by assigning a union literal to a place
  of the union's type: `shape <- Shape.Circle(5)` or `shape <-
  Shape.Empty`. There is no partial write of a payload and no reading of
  a payload outside `match`.
- `match` reads a union: it names every case exactly once (or ends with
  `else`), binds the payload to an immutable local of the payload type,
  and the checker rejects a missing, duplicate or unknown case and a
  binding on a case without payload. `expr is Case` asks for one case
  and yields `bool`.
- The code generator lowers a literal to two stores, `match` to a chain
  of tag comparisons over a hidden local that holds the union's address,
  and `is` to one comparison; the exact instruction sequences are fixed
  in the M9 contract so that the seed and the port stay byte-identical.
- No runtime check reads a payload of the wrong case, because `match` is
  the only reader; the checker guarantees the shape statically, which is
  the whole point of the nominal design: cheap rules, no inference.

## Consequences

- Dispatch on a kind becomes exhaustive by construction; adding a case
  to a union makes every `match` without `else` a compile error until it
  is handled, which is the behaviour the hand-written `if` chains lacked.
- Payloads larger than one word are passed as pointers, so the union
  stays two words and the "everything is a 64-bit word" model holds.
- The first call sites are in the compiler written in TamXL; the
  hand-written kinds elsewhere in the kernel are converted when touched.
