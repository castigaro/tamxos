# Expressions

An expression computes one 64-bit word. This page covers literals and how
they get their type, names, every operator, places and the address
operator, calls, union literals and `is`, the conversions `as` and `trust`,
how secret values propagate, `sizeof`, `embed` and constant folding.
Precedence and associativity are in
[grammar.md](grammar.md#precedence-and-associativity).

## Evaluation order

Operands are evaluated left to right: the left operand of a binary operator
before the right one, the arguments of a call from the first to the last.
`and` and `or` evaluate the right operand only when the left one does not
decide the result. A mutation computes the target's address before the
value.

## Literals

| Literal | Type |
| --- | --- |
| integer (`42`, `0xFF`, `0b1010`) and character (`'a'`) | the expected type, else `u64` |
| floating point (`1.5`, `2e-3`, `0x1.8p3`) | the expected `f32`, `f64` or named floating-point type, else `f64` |
| `true`, `false` | `bool` |
| string (`"text"`) | `str` |

An integer literal takes the type its context expects:

- the declared type of a `var`, a constant or a static;
- the parameter type when it is an argument, the result type after
  `return`, the target type after `<-`;
- the type of the other operand of a binary operator. When only the left
  operand is a literal, the right operand decides, so `1 + a` with `a: u8`
  is a `u8` addition;
- the expected type passed through unary `-` and `~`;
- the element type in an array initializer.

A named integer type is an expected type like any other: for
`b: BlobIndex`, `b + 1` and `var c: BlobIndex = 5` make the literals
`BlobIndex` values ([types.md](types.md#named-integer-types)). The fit is
checked against the base type.

Where a `secret T` is expected, the literal takes the plain type `T`:
literals are never secret, and a plain value may go into a secret place.

The literal must fit the expected type: `u8` takes 0 to 255, `u16` 0 to
65535, `u32` 0 to 4294967295, `i8` 0 to 127, `i16` 0 to 32767, `i32` 0 to
2147483647, `u64` and `i64` any 64-bit pattern. Otherwise it is "literal 300 does not fit u8". Negative
values are the unary minus applied to a literal of the expected type, which
wraps for unsigned types:

```
var b: u8 = -1                  -- 255
var lim: i32 = -2147483647 - 1  -- the smallest i32; -2147483648 does not fit
var low: i8 = -127 - 1          -- the smallest i8, likewise
```

Where a floating-point type is expected, an integer literal becomes that
type's value, rounded to nearest-even like the literal `16777217.0` in an
`f32` context: `x * 2` with `x: f64` multiplies by `2.0`. A floating-point
literal where an integer is expected is a type error ("expected u64, found
f64"). A floating-point literal must stay finite in its format ("literal
does not fit f32").

Where a pointer is expected, the literal `0` is the null pointer. Other
integer literals become pointers only in static and constant initializers,
as fixed addresses; inside a procedure that is "integer literals become
pointers only in static and constant initializers; use trust".

## Names

A name in an expression is, in lookup order, a local, a parameter, a
constant (its value is inserted), a static (its current value is loaded)
or a procedure (its address, a value of procedure type). A static of type
`u16be` or `u32be` reads as `u16` or `u32`.

## Arithmetic and bitwise operators

| Operator | Operands | Result | Notes |
| --- | --- | --- | --- |
| `a + b`, `a - b`, `a * b` | two integers of the same type | that type | wraps at the type's width |
| `a / b`, `a % b` | two integers of the same type | that type | signed for `i8` to `i64` (truncates toward zero, remainder has the dividend's sign), unsigned otherwise |
| `a & b`, `a \| b`, `a xor b` | two integers of the same type | that type | |
| `a << n`, `a >> n` | integer `a`, integer `n` of any type | type of `a` | `>>` is arithmetic for `i8` to `i64`, logical otherwise |
| `-a` | integer | same type | two's complement; wraps for unsigned types |
| `~a` | integer | same type | bitwise complement |
| `a + b`, `a - b`, `a * b`, `a / b` | two `f32` or two `f64` (or the same named floating-point type) | that type | IEEE 754, rounded to nearest-even in that format |
| `-a` | `f32` or `f64` | same type | flips the sign bit, also of zero and NaN |

- Mixed types are an error ("+ needs two integers of the same type, found
  u8 and u16"); convert one side with `as`. A named integer type is its own
  type, so `b + n` for `b: BlobIndex` and `n: u64` is "... found BlobIndex
  and u64" as well.
- Shifts work on the 64-bit word and the result is cut to the type: for
  `b: u8`, `b << 8` is 0. The processor takes the shift count modulo 64.
- Division by zero in a constant expression is "division by zero in
  constant"; at run time it raises the processor's divide error
  (vector 0), on aarch64 the code generator's `brk #0xD1` (ADR 0130).
- A secret operand makes the result secret (see
  [Secret values](#secret-values)); `/` and `%` reject secret operands.
- Floating point knows no `%` ("% needs integers; the remainder of
  floating-point values is math_fmod in /lib/math.tmxl"), no bitwise
  operators ("& needs integers, found f64") and no shifts. Division by
  zero gives an infinity or NaN, as IEEE 754 says, also in constants.

```
proc pci_address(bus: u8, dev: u8, func: u8, offset: u8) -> u32 in any   -- arch/x86/pcicfg.tmxl
    return 0x80000000 | (bus as u32) << 16 | ((dev & 0x1F) as u32) << 11 | ((func & 0x07) as u32) << 8 | (offset & 0xFC) as u32
end
```

## Comparisons and logic

| Operator | Operands | Result |
| --- | --- | --- |
| `==` `!=` `<` `<=` `>` `>=` | two integers of the same type (signed comparison for `i8` to `i64`) | `bool` |
| `==` `!=` `<` `<=` `>` `>=` | two floating-point values of the same type (IEEE 754: a NaN is unequal to everything, ordered comparisons with it are false, `-0.0 == 0.0`) | `bool` |
| `==` `!=` | two `bool`s, or two pointers of the same type (including `str`) | `bool` |
| `a and b`, `a or b` | two `bool`s | `bool`, short-circuit |
| `not a` | `bool` | `bool` |

Pointers of different spaces or targets cannot be compared ("cannot compare
@u8 with mmio@u8"), and pointers have no order (`<` on pointers is
rejected). `str` comparison compares addresses, not text. A comparison with
a secret operand gives a `secret bool`, `not` keeps the label, and `and`
and `or` reject secret operands because they branch.

```
fb_shadow_ok <- fb_width as u64 * fb_height as u64 <= 786432   -- fb.tmxl
if info.fb_addr == 0 or info.fb_bpp != 32 then return false end
```

## Places, access and the address operator

A place is an expression that denotes memory: a local, a parameter, a
static, a dereference `p^`, an element `a[i]` or `p[i]`, or a field `r.f` or
`p.f`. Places can be read, assigned with `<-` and have their address taken.

| Expression | Requires | Type |
| --- | --- | --- |
| `p^` | `p` a pointer, not `phys@` or `guest@` | target type (host order for big-endian targets) |
| `x[i]` | `x` a pointer (not `phys@`, nor `guest@` as a value), an array or an arena; `i` any integer type, not secret | element type |
| `x.f` | `x` a record place, a pointer to a record, or a `str` | field type; on a union "payloads are read with match" |
| `&place` | a place | pointer to the place's declared type |

The space of `&place` comes from the place:

| Place | Type of `&place` |
| --- | --- |
| local or parameter | `frame@T` |
| static, element or field of a static | `@T` |
| element of an arena `A`, or a field of one | `A@T` |
| through a pointer `p` (`p^`, `p[i]`, `p.f`) | the space of `p` |
| field or element of a local record or array | `frame@T` |

A `guest@` place is reached only this way: `&p.f` and `&p[i]` of a
`guest@` pointer give `guest@T` and use the place once, while `p^`, `p.f`
and `p[i]` as values are refused ([types.md](types.md#guest-pointers)).
For a big-endian place the pointer keeps the storage type: `&h.seq` is
`@u32be`. For a place with a secret element the pointer keeps the label:
`&key[0]` for `key: [secret u8; 32]` is `secret@u8`. `&` on anything that
is not a place is "& needs a place: a local, a static, a field, an element
or a dereference".

```
d = &pci_devices[pci_device_count]       -- pci.tmxl
d.vendor <- vendor
slot = trust @u64 &run_entry             -- run.tmxl
slot^ <- base
```

## Calls

`f(a, b)` calls a procedure by name, a value of procedure type (a local, a
parameter, a static, a field such as `s.write`) or an intrinsic
(`cpu.hlt()`, see [intrinsics.md](intrinsics.md)).

- The number of arguments must match ("call takes 2 arguments, 1 given")
  and each argument must have the parameter's type; a `frame@T` argument is
  accepted for a `@T` parameter and counted, and so is a `secret@T`
  argument. A plain value may be passed for a secret parameter; a secret
  value for a plain parameter is "expected u64, found secret u64".
- The callee's context must be `any` or the caller's context; a `boot`
  caller may also call `thread`, and `boot` and `thread` callers may call
  into a lifetime ([types.md](types.md#contexts); "cannot call 'sleepy'
  (context thread) from context irq").
- An arena pointer `A@T` passed for a `@T` parameter is accepted and
  counted as well; assigned or returned as a `@T` it is a mismatch.
- `arena.new`, `arena.used` and `arena.reset` take the name of an arena
  or a lifetime as their first argument ([intrinsics.md](intrinsics.md#arena)).
- A call of a procedure without a result is not a value.

## Union literals

`U.Case(e)` and `U.Case` write a case of the union `U`
([types.md](types.md#unions)); they are the only way to give a union place
a value:

```
shape <- Shape.Circle(5)          -- payload 5, tag 0
shape <- Shape.Rect(&pair)
holder.kind <- Shape.Empty        -- no payload, tag 2
p^ <- Shape.Circle(r + 1)         -- p: @Shape
```

- A literal is allowed only on the right of `<-` whose target is a place
  of the same union. Anywhere else – bound with `=` or `var`, passed,
  returned, in an initializer, a constant, under `&`, or assigned to a
  place of another type – it is "a union value can only be assigned to a
  place of its type".
- The case must exist ("union 'Shape' has no case 'Square'"). A payload is
  written exactly when the case has one: `Shape.Circle` is "case 'Circle'
  takes a payload", `Shape.Empty(1)` is "case 'Empty' takes no payload".
  The payload takes the case's type as its expected type and must have it.
- `U` is a literal's union only when no local, parameter or static of that
  name hides it; then `U.f` is an ordinary field access.
- The address is computed first, then the payload, then the payload word
  and the tag are stored. A literal is never a constant.

A field access on a union, `shape.Circle`, is "payloads are read with
match": the payload is read only by binding it in a `match` arm.

## is

`expr is Case` is `true` when the union holds the case. The operand is a
union place or a `@U`, `frame@U` or arena `A@U` pointer, as for `match`
("is needs a union or a pointer to one, found u64"), and the case must
exist. The result is a `bool` and never a constant. `is` binds like `as`, so
`s is Circle as u64` is `(s is Circle) as u64` and `not s is Circle` is
`(not s) is Circle`; write `not (s is Circle)`.

```
if shape is Empty then return 0 end
```

`expr is Case(x)` also binds the payload of the case to `x`. It is
allowed only as the whole condition of `if` or `elif`
([statements.md](statements.md#if)); anywhere else it is "a binding on is
is only allowed as the condition of if or elif".

## Conversions with as

`expr as T` converts an integer or a `bool` to the integer type `T`. The
64-bit word is cut to the width of `T` and zero- or sign-extended according
to `T`:

| Expression | Value |
| --- | --- |
| `300 as u8` | 44 |
| `x as i32` with `x: u64 = 0xFFFFFFFF` | -1 |
| `m as u64` with `m: i32 = -1` | 0xFFFFFFFFFFFFFFFF |
| `m as u32` with `m: i32 = -1` | 0xFFFFFFFF |
| `m as i8` with `m: i32 = 200` | -56 |
| `b as i16` with `b: i8 = -3` | -3 |
| `true as u8` | 1 |
| `(class_reg >> 24) as u8` | the top byte of a `u32` |

Named integer types take part in both directions: `p as BlobIndex` for
`p: ProcIndex`, `b as u64` and `n as BlobIndex` for `n: u64` are the
deliberate conversions between a named type and any integer type, cut and
extended by the base type.

`as` also converts between the integer types and `f32` and `f64` in both
directions, between `f32` and `f64`, and to and from named floating-point
types (ADR 0111):

| Conversion | Rule |
| --- | --- |
| integer → `f64`/`f32` | rounded to nearest-even; `u64` from 2^63 on is converted unsigned |
| `f32` → `f64` | exact |
| `f64` → `f32` | rounded to nearest-even, to infinity beyond the largest `f32` |
| `f64`/`f32` → integer | truncated toward zero and saturated: below the range the type's smallest value, above it the largest, NaN gives 0 |

| Expression | Value |
| --- | --- |
| `-2.75 as i64` | -2 |
| `300.5 as u8` | 255 |
| `-300.5 as i8` | -128 |
| `-1.0 as u32` | 0 |
| `1e19 as u64` | 10000000000000000000 |
| `(0.0 / 0.0) as i32` | 0 |
| `16777217 as f32` | 16777216.0 |

`bool` does not convert to or from floating point ("cannot convert bool to
f64 with as"), and a secret integer does not become floating point ("a
secret value cannot become floating point").

`as` does not convert pointers ("as only converts to integer and
floating-point types; use trust for pointers") and does not produce `bool`. It keeps the label of a
secret operand (`k as u32` is a `secret u32` for `k: secret u8`), and
`x as secret u8` adds it.

## trust

`trust T expr` reinterprets the word of `expr` as type `T`. `T` must be a
pointer or an integer type, a named one included; `expr` must be an
integer or a pointer (including `str`). It is the only way to move a pointer into another space,
to turn an address into a pointer at run time, or a pointer into a number.
For an integer `T` the word is normalized like `as` does.

```
gdtr.base <- trust u64 &gdt_table[0]                 -- gdt.tmxl
fb_init_raw(trust mmio@u32 info.fb_addr, ...)        -- fb.tmxl
return trust @u8 &x                                  -- lets a frame@ pointer escape
```

A procedure value converts to the same signature in another context
(M53): `trust proc(@u8, u64) -> u64 in compile shell_read` hands the
first core's reader to the compiler's domain, vouching that it runs
there ("trust converts a procedure value only to the same signature,
not proc(u64)").

The compiler counts every `trust` and every build reports the number
("N trust casts"), so their growth is visible. `trust` cannot convert
`bool` or records, and cannot produce a `str`. It
converts arena pointers to and from integers and other RAM pointers, but
never between an arena pointer and a `phys@`, `mmio@` or `port@` type
("trust cannot convert between an arena pointer and phys@, mmio@ or
port@").

`trust` also declassifies: with a secret operand, `trust T k` has the plain
type `T`, and the build counts it as a declassified value besides the
trust cast ("checker: N secret values declassified, ..."). `trust` cannot
produce a secret type, and a `secret bool` is declassified through an
integer:

```
return trust u32 ct_is_zero(d) == 1        -- d: secret u32
ok = trust u8 (equal as u8) == 1           -- equal: secret bool
```

## Secret values

A value of a `secret T` type ([types.md](types.md#secret-values)) keeps its
label through every expression that computes with it:

| Expression | Result for a secret operand |
| --- | --- |
| `a + b`, `a - b`, `a * b`, `a & b`, `a \| b`, `a xor b` | `secret T`; the operands are matched by their plain types |
| `a << n`, `a >> n` | `secret T` when `a` or `n` is secret |
| `-a`, `~a`, `not a` | the label of `a` |
| `==` `!=` `<` `<=` `>` `>=` | `secret bool` |
| `a as T` | `secret T` |
| `trust T a` | plain `T` (declassified, counted) |
| `p^`, `p[i]`, `p.f` with a secret element | `secret T` |
| `&place` with a secret element | `secret@T`, or `frame@secret T` for a local |
| call of a procedure with a secret result | the declared result type |

Rejected for secret operands: `a / b` and `a % b` ("division by or of a
secret value is not constant-time"), `and` and `or` ("secret values cannot
steer control flow"), and a secret index `x[k]` ("secret values cannot
index memory"). A binding with `=` keeps the label (`x = k + 1` is a
`secret u64` for `k: secret u64`); a store into a plain place drops it and
is counted ([checker.md](checker.md#secret-values)).

## sizeof

`sizeof(T)` is the size of type `T` in bytes as a `u64` constant
([types.md](types.md#sizeof)): `sizeof(E820Entry)`, `sizeof([u64; 3])`.

## embed

`embed "path"` is a `str` holding the bytes of a file, read at compile time.
The path is relative to the directory of the file that contains the
`embed`, as for `use`. It is usually the value of a `str` constant or
static.

```
static remote_page : str = embed "../../clients/web/index.html"    -- net/remote.tmxl
static kex_host_seed : str = embed "../keys/host_seed.bin"         -- ssh/kex.tmxl
```

On TamXOs the shell's compiler reads embedded files from the disk and falls
back to the running kernel's own copies when the disk lacks them.

## Array literals

`[a, b, c]` is only allowed as the initializer of an integer array static
([declarations.md](declarations.md#static)); anywhere else it is "array
literals are only allowed as static initializers".

## Constant folding

The checker computes every expression whose operands are known at compile
time and emits it as a single immediate:

- literals, `true`, `false`, constants and `sizeof(T)` are constant;
- unary `-`, `~`, `not`, all binary operators, `as` and `trust` applied to
  constants are constant, computed at the operand type with the same
  wrapping, signedness and normalization as at run time;
- comparisons and `and`/`or` of constants fold to `true` or `false`;
- floating-point constants fold with IEEE 754 arithmetic rounded to
  nearest-even, as the processor computes at run time with the default
  rounding mode: `const TAU: f64 = 2.0 * PI`, `const H: f32 = 1.0 / 3.0`,
  also `as`, comparisons and `float.sqrt` of constants. The compiler in
  TamXL folds them with integer code of its own
  (`kernel/tamxl/float.tmxl`) and gets the seed's bits;
- folding keeps the label: `K * 2` for `const K: secret u64 = 5` is the
  constant 10 of type `secret u64`; it keeps a named type as well.

Places, calls, string literals, `embed`, union literals and `is` are not
constant; neither is `S.len` of a `str` constant `S`. Constant expressions
are required for constant values, array lengths, `align` amounts, handler
vectors and the initializers of integer, floating-point, `bool` and pointer statics
("expected a compile-time constant", "static initializers must be
constants"). An index that is constant becomes a fixed offset in the
generated code.

```
const TCP_SEND_WINDOW: u64 = 8 * 1460
const K: u64 = (1 << 12) - 1
const T: bool = K > 4000 and not false
```

See also: [grammar.md](grammar.md) · [types.md](types.md) ·
[intrinsics.md](intrinsics.md) · [checker.md](checker.md)
