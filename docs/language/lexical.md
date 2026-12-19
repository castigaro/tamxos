# Lexical structure

This page describes how TamXL source text is cut into tokens: characters,
comments, newlines, identifiers, keywords, literals and punctuation. The
reference is the seed's lexer (`seed/src/lang/lexer.rs`, with the number and
quote readers shared with the assembler in `seed/src/asm/lexer.rs`); the
compiler in TamXL (`kernel/tamxl/lexer.tmxl`) reproduces it token for token.

## Source text

- A source file is a sequence of bytes, normally UTF-8. Outside comments,
  string literals and `asm proc` bodies only ASCII characters are
  meaningful; any other byte there is an error ("unexpected character").
- Space, tab and carriage return are whitespace and separate tokens. A line
  feed ends a line, so files with LF or CRLF line endings read the same.
- Files conventionally end in `.tmxl`.

## Comments

A comment starts with `--` and runs to the end of the line. There are no
block comments.

```
-- COM1 serial output: the kernel's diagnostic channel.
static com1 : port@u8 = 0x3F8   -- a comment may follow code
```

Because `--` always starts a comment, `a--b` is the name `a` followed by a
comment. Write `a - -b` for "a minus negative b".

## Newlines and parentheses

A newline is a token: it ends a declaration or a statement. The lexer drops
newlines while it is inside parentheses `( )` or brackets `[ ]` (it keeps a
nesting counter), so an expression, a parameter list or an argument list may
span lines only inside a pair of them.

```
proc kmain(u: u64) -> u64 in boot
    x = (1 +
         2)        -- continues: the newline is inside ( )
    return x
end
```

Consequences:

- A binary operator at the end of a line does not continue the expression;
  `x = 1 +` followed by `2` on the next line is the error
  "expected an expression, found end of line". Wrap the expression in
  parentheses instead.
- `then` and `do` must stand on the same line as their condition (unless the
  condition itself is parenthesized across lines).
- There is no statement separator other than the newline. `;` is not
  accepted between statements ("unexpected ';' after statement"); it only
  appears in array types `[T; N]`.
- A statement may also end directly before `end`, `else`, `elif` or
  `case`, which makes one-line forms possible:
  `if n == 0 then break end`, `loop cpu.hlt() end`,
  `if hi < 10 then putc('0') else putc('a') end`.
- Inside a `record`, a field may be followed directly by the next field or
  by `end` on the same line, and so may a case inside a `union` (see
  [declarations.md](declarations.md)).

## Identifiers

An identifier is an ASCII letter or `_`, followed by letters, digits and
`_`: `[A-Za-z_][A-Za-z0-9_]*`. Identifiers are case-sensitive. Keywords
(below) cannot be used as identifiers, not even as field names.

Several words have a fixed meaning in some positions but are ordinary
identifiers to the lexer:

| Word | Where it is special |
| --- | --- |
| `u8 u16 u32 u64 i8 i16 i32 i64 u16be u32be bool str` | type names; no record, union or named type may take these names |
| `mem port mmio phys frame` | a built-in space when followed by `@` in a type; another name there is an arena |
| `boot irq thread any` | a built-in context after `in`; another name there is a lifetime |
| `at` | between the name and the vector of a `handler` |
| `cpu`, `mem` | namespace of an intrinsic call such as `cpu.hlt()` |
| `kmain` | the program entry |
| `handler_stubs`, `kernel_end` | statics the compiler provides |

## Keywords

There are 39 keywords. All are reserved everywhere.

| Group | Keywords |
| --- | --- |
| Declarations | `use` `type` `record` `union` `const` `static` `arena` `proc` `asm` `handler` `align` |
| Bindings | `var` |
| Types | `secret` |
| Control flow | `if` `then` `elif` `else` `while` `do` `loop` `for` `in` `break` `continue` `return` `end` `match` `case` |
| Operators | `and` `or` `not` `xor` `as` `is` `trust` `sizeof` `embed` |
| Literals | `true` `false` |

`in` serves both `for i in a .. b` and the context clause `proc f() in irq`.
`by` and `reverse` after the range of a `for` (M106) are no keywords:
they are words only there and stay free as names everywhere, like
`locked`, `enter`, `shared` and `guarded`.
`union`, `match`, `case` and `is` were added in M9 (keywords 34 to 37),
`type` in M10 (keyword 38) and `arena` in M14 (keyword 39); code that
used one of them as a name must rename it ("expected a name, found
'arena'"). `arena` also starts the arena intrinsics, `arena.new(nodes)`,
so no local can hide them.

## Integer literals

| Form | Example | Value |
| --- | --- | --- |
| decimal | `1460` | 1460 |
| hexadecimal, prefix `0x` | `0x3F8`, `0xffff` | 1016, 65535 |
| binary, prefix `0b` | `0b1010` | 10 |
| with separators | `0x0000_FFFF`, `1_000_000` | 65535, 1000000 |

- A literal starts with a digit and continues over letters, digits and `_`.
  The lexer then removes every `_` and looks at the prefix, so `_` may stand
  anywhere after the first digit. A known oddity follows from this order:
  `0_x1F` reads as `0x1F` (31).
- The prefixes are lowercase only; `0X1F` is "bad number 0X1F". Hex digits
  may be upper- or lowercase.
- There are no octal literals, no suffixes and no negative literals; `-1` is
  the unary minus applied to `1`.
- The value must fit in 64 bits unsigned; `18446744073709551616` is
  "bad number".
- A literal has no type of its own. It takes the type the context expects
  and is `u64` where nothing is expected (see
  [expressions.md](expressions.md#literals)).

## Floating-point literals

| Form | Example | Value |
| --- | --- | --- |
| decimal with a point | `1.5`, `0.25`, `1_000.5` | 1.5, 0.25, 1000.5 |
| with an exponent | `6.022e23`, `2.5E-3`, `1e9` | 6.022 × 10^23, 0.0025, 10^9 |
| hexadecimal with a power of two | `0x1.8p3`, `0x1p-1074` | 12, the smallest subnormal |

- A point makes a floating-point literal only with a digit after it, so
  `0 .. n`, `1..2` and `a.b` stay as they were, and `1.` is the integer
  `1` and a point.
- An exponent is `e` or `E`, an optional sign and digits; `1e5` is a
  floating-point literal, `1e` is "bad number 1e".
- A hexadecimal floating-point literal is `0x`, hex digits with an
  optional point and more hex digits, then `p` or `P`, an optional sign
  and decimal digits, the power of two. Without `p` it is "a hexadecimal
  floating-point literal needs an exponent p"; `0x1e5` stays the hex
  integer 485.
- `_` may stand between digits as in integers; letters right after the
  literal make it "bad number 1.5f", since there are no suffixes.
- The value is rounded correctly to nearest-even from the exact decimal
  or hexadecimal value, directly into the format the context expects:
  `f32` without passing through `f64`. Any number of digits is read.
- A literal has no type of its own: it takes the floating-point type the
  context expects and is `f64` where nothing is expected. A value that
  rounds to infinity is "literal does not fit f64" (or `f32`), reported
  by the checker; one below the smallest subnormal becomes zero.

## Character literals

A character literal is one byte between single quotes, after escape
processing: `'a'`, `'\n'`, `'\''`, `'\x1b'`. It is exactly an integer
literal with the byte's value, so it takes its type from the context like
`97` would:

```
proc put(c: u8) in any
end

proc demo() in any
    put('a')          -- 'a' becomes a u8 here
    x = 'a'           -- no expected type: x is a u64
    put(x as u8)
end
```

A character that needs more than one byte in UTF-8 (`'ä'`) is the error
"character literal must hold one byte".

## String literals

A string literal is a sequence of bytes between double quotes on one line,
with the same escapes. Its type is `str`: a pointer to a length-prefixed
byte block in read-only data (see [types.md](types.md#str)). Raw UTF-8
bytes may appear inside. There is no implicit concatenation of adjacent
literals, and every literal gets its own block, even when two literals
have the same text.

```
const SHELL_PROMPT: str = "tamxos:/# "
shell_puts(s, "\x1b[2J\x1b[H")       -- clear screen, cursor home
```

## Escape sequences

The same escapes apply to character literals, string literals and to the
quoted data of the assembler.

| Escape | Byte |
| --- | --- |
| `\n` | 0x0A, line feed |
| `\r` | 0x0D, carriage return |
| `\t` | 0x09, tab |
| `\0` | 0x00 |
| `\\` | backslash |
| `\'` | single quote |
| `\"` | double quote |
| `\xNN` | the byte with the two hex digits `NN` (exactly two) |

Any other character after a backslash is "unknown escape".

## Operators and punctuation

The lexer matches the longest punctuation first:

| Tokens | Use |
| --- | --- |
| `->` | result type of a procedure or procedure type |
| `<-` | mutation `target <- value` |
| `+=` `-=` `*=` `/=` `%=` `&=` `\|=` `<<=` `>>=` `xor=` | compound assignment `target += value` (M105) |
| `..` | half-open range in `for` and in the items of `match` |
| `..=` | inclusive range in `for` and in the items of `match` (M106) |
| `==` `!=` `<` `<=` `>` `>=` | comparisons |
| `<<` `>>` | shifts |
| `+` `-` `*` `/` `%` | arithmetic (`-` is also unary minus) |
| `&` | bitwise and; unary: address of |
| `\|` | bitwise or |
| `~` | bitwise complement (unary) |
| `^` | dereference (postfix); exclusive or is the keyword `xor` |
| `@` | pointer type: `@T`, `mmio@T` |
| `=` | binding, initializer, constant value |
| `.` | field access, intrinsic namespace |
| `,` `:` `;` | separators; `;` only in `[T; N]` |
| `(` `)` `[` `]` | grouping, calls, parameters; indexing, arrays |

Because `<-` is matched before `<`, `a<-1` is the mutation `a <- 1`, not a
comparison with `-1`; write `a < -1`. In the same way `<<=` and `>>=` are
matched before `<<`, `<=`, `>>` and `>=`, `..=` before `..`, and `+=`
before `+`, so `0..=5` is one range. `xor=` is
one token when `=` follows the word `xor` directly and starts no `==`:
`a xor= b` assigns, while in `a xor==b`, `a xor == b` and `a xor = b` the
word stays the keyword `xor`.
None of these marks was valid outside strings, comments and asm bodies
before, so no program changes its meaning. A lone `!` is not a token (`not` is
the logical negation), and `{ } $ # ?` do not occur in TamXL outside
comments, strings and asm bodies.

## asm proc bodies

When the keyword `asm` is the first token on a line, the lexer treats the
rest of that line as the procedure header and captures every following line
verbatim, as one token, up to the first line that consists of the word `end`
alone (leading and trailing whitespace allowed). The captured text is
assembled by the project's assembler (see [asm.md](asm.md)), which has its
own comment rule (`--`), numbers and escapes.

- The header `asm proc name(params) -> T` must fit on one line; a newline
  inside its parentheses already starts the body.
- No line of the body may consist of `end` alone.
- A missing closing line is the error "asm proc without a closing 'end'
  line" (reported without a line number).
- The lines of the body and the closing `end` line count like any other
  line, so line numbers after an `asm proc` are those of the file. Errors
  inside a body name the header line and the line within the body
  ([asm.md](asm.md#asm-proc-bodies)).

## Lexer errors

Lexer errors are reported as `file:line N: message`; the parser and the
checker use `file:N: message`.

| Message | Cause |
| --- | --- |
| `bad number 0X1F` | malformed digits, an unknown prefix or a value above 64 bits; a floating-point literal with letters after it or a hexadecimal one without digits before its point or after `p` |
| `a hexadecimal floating-point literal needs an exponent p` | `0x1.8` without `p` |
| `character literal must hold one byte` | empty or multi-byte character literal |
| `unterminated literal` | a line feed or the end of the file before the closing quote |
| `unterminated escape` | a backslash at the end of the file |
| `bad \x escape` | `\x` not followed by two hex digits |
| `unknown escape \c` | a backslash before a character not in the escape table |
| `unexpected character '!'` | a byte that starts no token |
| `asm proc without a closing 'end' line` | the file ends inside an asm body |

See also: [grammar.md](grammar.md) · [expressions.md](expressions.md) ·
[asm.md](asm.md) · [overview.md](overview.md)
