# ADR 0157 – The signed integers i8 and i16

Status: accepted

## Context

`i32` and `i64` were the only signed types. A signed byte or a signed
16-bit value – an audio sample, a mouse delta, a field of a network
protocol, a coordinate of a game – lay in a `u8` or `u16` and was
sign-extended by hand. C, Rust, Go and Zig have both widths. Roadmap 9
(ADR 0155) plans them as M107.

## Decision

**Type names, not keywords.** `i8` and `i16` join the built-in type names
in the namespace of types: a record, a union or a named type may not take
them ("type 'i8' is already defined"), while values, fields and
procedures may still be named so. No file of the repository or of
`tamxos-apps` used either as the name of a type.

**Everything `i32` has:**

- A value is kept sign-extended in its 64-bit word; arithmetic wraps to
  the type, so `127 + 1` as `i8` is -128.
- Comparisons, `/`, `%` and `>>` are signed; `/` truncates toward zero
  and the remainder has the dividend's sign.
- `as` converts in every direction: between the integer types by cutting
  and extending, from `bool`, to and from `f32` and `f64`, from floating
  point truncated toward zero and saturated to -128 … 127 and
  -32768 … 32767, NaN giving 0; constants fold to the same values.
- Named types over `i8` and `i16`, `secret i8` and `secret i16`, fields,
  array elements, statics with initializers, constants, union payloads,
  pointer targets, `for` counters with signed tests and `match` subjects
  whose coverage runs over the signed range.
- An `i8` or `i16` index is never proven in range by its type, since it
  may be negative; a negative index is a large unsigned one and fails the
  index check.
- `port@` takes neither, as it takes no `i32` ("port@ accesses must be
  u8, u16 or u32, found i8").

**Literals** take `i8` and `i16` where they are expected and must fit:
0 to 127 or 32767, and the sign-extended negative patterns. A negative
value is the folded minus of a literal, as for `i32`, so the smallest
value is written `-127 - 1` or `-32767 - 1`: the literal 128 does not
fit `i8`, as 2147483648 does not fit `i32`.

**Code:** loads sign-extend, normalizing truncates and sign-extends,
stores move one and two bytes as for `u8` and `u16`:

| | x86-64 | AArch64 |
| --- | --- | --- |
| load `i8` | `movsx rax, byte [m]` (`48 0F BE`) | `ldrsb x, [m]` |
| load `i16` | `movsx rax, word [m]` (`48 0F BF`) | `ldrsh x, [m]` |
| normalize `i8` | `movsx rax, al` (`48 0F BE C0`) | `sxtb x, w` |
| normalize `i16` | `movsx rax, ax` (`48 0F BF C0`) | `sxth x, w` |
| from floating point | `ucomisd` against -128.0 and 127.0 (-32768.0 and 32767.0), `cvttsd2si`, the normalize | `fcvtzs`, a clamp to the range with `cmp` and `csel`, the normalize |

Both encoders and assemblers had these instructions; no instruction and
no emitter operation is new.

**The compiler in TamXL** numbers the kinds in the seed's order, `IK_I8`
9 and `IK_I16` 10. Its predefined type ids no longer follow the kinds:
`TY_ID_I8` 14 and `TY_ID_I16` 15 come after `TY_ID_F64`, and
`ik_type_id` maps a kind to its id; the kinds 1 to 8 keep their own
numbers as ids.

## Left out

- Signed big-endian storage types (`i16be`, `i32be`): the big-endian
  types are storage for protocol fields, and a signed one is `as i16`
  after the load.
- `-128` as a literal of `i8`: the literal is checked before its minus,
  as for `i32`.
- `i128` and `u128`: ADR 0155.

## Consequences

- Code that does not use the new types compiles to the same bytes: the
  listings of every program, course, series and host test file, the
  images of the three manifests and the programs of `tamxos-apps` are
  the same with the new seed.
- Kernel sources may use the types once the bootstrap release of this
  round knows them; M124's vectors `i8x16` and `i16x8` have their
  element types.
