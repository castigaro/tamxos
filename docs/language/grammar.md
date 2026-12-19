# Grammar

This page gives the complete syntax of TamXL as the seed's recursive-descent
parser (`seed/src/lang/parser.rs`) accepts it, in EBNF, followed by the
operator precedence and the parser's error messages. The grammar says what
parses; which programs are valid is the checker's business
([checker.md](checker.md)).

## Notation

- `"word"` is a keyword or punctuation token, `ident` an identifier,
  `integer`, `char` and `string` are literals ([lexical.md](lexical.md)).
- `{ x }` means zero or more `x`, `[ x ]` means optional, `|` separates
  alternatives, `(* ... *)` is a comment.
- `newline` is the newline token. The lexer never produces it inside
  parentheses or brackets.
- `eos` (end of statement) is a `newline`, or nothing when the next token is
  `end`, `else`, `elif`, `case` or the end of the file. This is what allows
  `if c then f() end` on one line.

## Programs and declarations

```
program        = { newline | declaration } ;

declaration    = use_decl | type_decl | record_decl | union_decl
               | const_decl | static_decl | arena_decl | domain_decl
               | proc_decl | asm_proc_decl | handler_decl ;

use_decl       = "use" string eos ;

type_decl      = "type" ident "=" type eos ;
                 (* the checker requires an integer type name *)

const_decl     = "const" ident ":" type "=" expr eos ;

static_decl    = "static" ident ":" type
                 [ "in" ident | "shared" | "guarded" "by" ident ]
                 [ "=" expr ] eos ;
                 (* "in" takes core or a domain; shared, guarded and
                    by are identifiers, words only here *)

domain_decl    = "domain" ident [ "after" ident { "," ident } ] eos ;
                 (* domain is an identifier followed by another one,
                    after a word only here *)

arena_decl     = "arena" ident ":" type "in" ident eos ;
                 (* the type must start with "[", the name may not be a
                    built-in space and the lifetime not a built-in
                    context *)

record_decl    = "record" ident { record_item } "end" ;
record_item    = newline
               | "align" expr eos
               | ident ":" type [ eos ] ;
                 (* eos may be left out when the next token is a field
                    name or "end", so fields can share a line *)

union_decl     = "union" ident { union_item } "end" ;
union_item     = newline
               | ident [ ":" type ] [ eos ] ;
                 (* a case with an optional payload type; eos may be left
                    out before the next case name or "end", as in a
                    record *)

proc_decl      = "proc" ident "(" [ params ] ")" [ "->" type ]
                 [ "in" context ] block "end" eos ;

asm_proc_decl  = "asm" "proc" ident "(" [ params ] ")" [ "->" type ]
                 [ "in" context ] newline asm_body "end" eos ;
                 (* asm_body is the raw text the lexer captured up to the
                    line holding only "end"; see asm.md *)

handler_decl   = "handler" ident "at" atom "(" [ params ] ")"
                 block "end" eos ;
                 (* "at" is the identifier at, not a keyword *)

params         = param { "," param } ;
param          = ident ":" type ;

context        = ident ;
                 (* "boot", "irq", "thread", "any" or a lifetime; the
                    checker reports any other name as "unknown
                    context" *)
```

Declarations may appear in any order and in any file; all names are global
and resolved after parsing ([declarations.md](declarations.md)). Only
declarations may stand at the top level.

## Statements

```
block          = { newline | statement } ;
                 (* ends before "end", "else", "elif" or "case" *)

statement      = var_stmt | bind_stmt | assign_stmt | expr_stmt
               | if_stmt | match_stmt | while_stmt | loop_stmt | for_stmt
               | locked_stmt | enter_stmt | "break" [ ident ] eos
               | "continue" [ ident ] eos | return_stmt ;

var_stmt       = "var" ident [ ":" type ] [ "=" expr ] eos ;
                 (* at least one of type and value *)

bind_stmt      = ident "=" expr eos ;

assign_stmt    = expr ( "<-" | compound_op ) expr eos ;
compound_op    = "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "xor="
               | "<<=" | ">>=" ;

expr_stmt      = expr eos ;
                 (* the checker accepts only calls here *)

if_stmt        = "if" expr "then" block
                 { "elif" expr "then" block }
                 [ "else" block ] "end" eos ;

match_stmt     = "match" expr { newline } match_arm { match_arm }
                 [ "else" block ] "end" eos ;
match_arm      = "case" case_item { "," case_item } "then" block ;
case_item      = expr [ ( ".." | "..=" ) expr ] ;
                 (* the subject normally ends its line; the parser skips
                    newlines before the first "case" without requiring
                    one; a single item Name(name) binds a union case's
                    payload, and beside other items it is "a binding needs
                    a single case" (M106) *)

while_stmt     = [ loop_label ] "while" expr "do" block "end" eos ;

loop_stmt      = [ loop_label ] "loop" block "end" eos ;

for_stmt       = [ loop_label ] "for" ident "in" expr ( ".." | "..=" ) expr
                 [ "by" expr ] [ "reverse" ] "do" block "end" eos ;
                 (* by and reverse are words after the range's end, where
                    the expression stops before a name (M106) *)

loop_label     = ident ":" ;
                 (* directly before while, loop or for; anything else after
                    a name and a colon at the start of a statement is "a
                    label stands before while, loop or for" *)

locked_stmt    = "locked" ident "do" block "end" eos ;
                 (* locked is an identifier followed by another one *)

enter_stmt     = "enter" ident "do" block "end" eos ;
                 (* enter is an identifier followed by another one *)

return_stmt    = "return" [ expr ] eos ;
                 (* without a value only before a newline, "end" or the
                    end of the file *)
```

The parser decides between the statement forms by their first tokens: `var`
and the control keywords start their statements, an identifier directly
followed by `:` is a loop label, an identifier directly followed by `=`
starts a binding, and everything else is parsed as an expression that
becomes an assignment if `<-` or a compound operator follows. A name after
`break` or `continue` on the same line is the label of the loop it leaves.

## Types

```
type           = "@" type                       (* same as mem@ *)
               | space "@" type
               | ident "@" type                 (* a pointer into the arena ident *)
               | "secret" "@" type              (* same as @secret type *)
               | "secret" type
               | "[" type ";" expr "]"
               | "proc" "(" [ type { "," type } ] ")" [ "->" type ]
                 [ "in" context ]
               | ident ;                        (* u8 ... bool, record, union, named type *)

space          = "mem" | "port" | "mmio" | "phys" | "frame" ;
                 (* identifiers; another name before "@" names an
                    arena, and the checker reports any other name as
                    "unknown space" *)
```

`secret` applies to the type that follows it. Directly before `@` it forms
the pointer type: `secret@u8`, like `secret @u8`, parses as
`@secret u8`, while `secret mmio@u8` puts the label on a pointer type,
which the checker rejects. A labeled type may stand wherever a type is
expected: `[secret u8; 32]`, `proc(secret u64) -> secret bool`,
`x as secret u32`.

## Expressions

```
expr           = or_expr ;
or_expr        = and_expr { "or" and_expr } ;
and_expr       = cmp_expr { "and" cmp_expr } ;
cmp_expr       = add_expr { cmp_op add_expr } ;
cmp_op         = "==" | "!=" | "<" | "<=" | ">" | ">=" ;
add_expr       = mul_expr { add_op mul_expr } ;
add_op         = "+" | "-" | "|" | "xor" ;
mul_expr       = cast_expr { mul_op cast_expr } ;
mul_op         = "*" | "/" | "%" | "<<" | ">>" | "&" ;
cast_expr      = unary { "as" type | "is" ident [ "(" ident ")" ] } ;
                 (* the binding form is valid only as the whole condition
                    of if or elif *)
unary          = "-" unary
               | "~" unary
               | "not" unary
               | "&" unary
               | "trust" type unary
               | postfix ;
postfix        = atom { "^"
                      | "[" expr "]"
                      | "." ident
                      | "(" [ expr { "," expr } ] ")" } ;
atom           = integer | float | char | string | "true" | "false" | ident
               | "sizeof" "(" type ")"
               | "embed" string
               | "arena" "." ident "(" ident { "," expr } ")"
               | "(" expr ")"
               | "[" [ expr { "," expr } ] "]" ;
                 (* the array literal is only valid as a static
                    initializer *)
```

`u is Case(x)` parses wherever `is` does; the checker accepts it only as
the whole condition of `if` or `elif`, where parentheses around it change
nothing ([statements.md](statements.md#if)).

An arena intrinsic starts with the keyword `arena`, and its first
argument is a name, not an expression: `arena.new(nodes, n + 1)`. The
postfix operators may follow it like any atom (`arena.new(nodes).value`),
and as an expression it may stand alone as a statement
(`arena.reset(compile)`). At the top level `arena` always starts a
declaration ([intrinsics.md](intrinsics.md#arena)).

A union literal has no syntax of its own: `Shape.Circle(5)` parses as a
call of the field access `Shape.Circle`, and `Shape.Empty` as a field
access. The checker turns them into literals when `Shape` names a union
and no local, parameter or static of that name hides it
([expressions.md](expressions.md#union-literals)).

## Precedence and associativity

From lowest to highest:

| Level | Operators | Form | Associativity |
| --- | --- | --- | --- |
| 1 | `or` | binary | left |
| 2 | `and` | binary | left |
| 3 | `==` `!=` `<` `<=` `>` `>=` | binary | left (see below) |
| 4 | `+` `-` `\|` `xor` | binary | left |
| 5 | `*` `/` `%` `<<` `>>` `&` | binary | left |
| 6 | `as T`, `is Case`, `is Case(x)` | postfix conversion, case test, case test with binding | left: `x as u8 as u64`, `s is Circle as u64` |
| 7 | `-` `~` `not` `&` `trust T` | prefix | right (they nest) |
| 8 | `^` `[i]` `.f` `(args)` | postfix | left |

Comparisons parse left-associatively like the other binary operators, so
`a < b < c` is `(a < b) < c`. The checker then rejects it ("cannot compare
bool with u64"); the only chains that pass are `==` and `!=` on bools, as in
`a == b == true`. In practice comparisons do not chain.

The levels differ from C in a few places that matter:

| Expression | Means | Note |
| --- | --- | --- |
| `a & m == 0` | `(a & m) == 0` | `&` binds tighter than comparisons |
| `x + y << 2` | `x + (y << 2)` | shifts are multiplicative |
| `0x80000000 \| bus << 16` | `0x80000000 \| (bus << 16)` | the usual way to assemble fields |
| `a xor b + c` | `(a xor b) + c` | `xor` and `+` share a level |
| `(n % 10) as u8 + '0'` | `((n % 10) as u8) + '0'` | `as` binds tighter than `*` and `+` |
| `-x as u64` | `(-x) as u64` | prefix operators bind tighter than `as` |
| `trust u64 p + 1` | `(trust u64 p) + 1` | `trust` takes a type and one prefix operand |
| `not a == b` | `(not a) == b` | write `not (a == b)` |
| `not s is Empty` | `(not s) is Empty` | write `not (s is Empty)` |
| `s is Circle and t is Empty` | `(s is Circle) and (t is Empty)` | `is` binds like `as` |
| `&a[i]`, `&p.f` | `&(a[i])`, `&(p.f)` | postfix binds tightest |

`and` and `or` evaluate their right operand only when needed.

## Parser errors

Parser errors are reported as `file:N: message`, where `N` is the line of the
token at which parsing stopped.

| Message | Cause |
| --- | --- |
| `expected a declaration, found X` | a statement or stray token at the top level |
| `use needs a file name string, found X` | `use` without a string |
| `expected 'p', found X` | a required keyword or punctuation is missing, e.g. `then` on the next line, or `match s` followed by `end` instead of a `case` |
| `expected a name, found X` | an identifier is required, e.g. a keyword used as a name |
| `unexpected X after statement` | more tokens on the line, e.g. `;` between statements |
| `expected an expression, found X` | an operand is missing, e.g. an operator at the end of a line, or `return else` |
| `var needs a type or an initial value` | `var x` alone |
| `a binding needs a single case` | `case A, B(x) then` or `case A(x), B then` |
| `align must be followed by a field` | `align N` directly before `end` |
| `array types are written [T; N]` | `[T, N]` or `[T]` |
| `an arena is declared as: arena name : [T; N] in lifetime` | an arena whose type does not start with `[` |
| `'mem' is a built-in space, not an arena` | an arena named `mem`, `port`, `mmio`, `phys` or `frame` |
| `'boot' is a built-in context, not a lifetime` | an arena `in boot`, `irq`, `thread` or `any` |
| `a handler is declared as: handler name at <vector> (f: @IrqFrame)` | `at` missing after the handler name |
| `expected the asm body, found X` | the token after an `asm proc` header is not the body |
| `unexpected end of file inside a block` | a missing `end` |
| `embed needs a file name string, found X` | `embed` without a string |
| `a label stands before while, loop or for` | `name:` before another statement |

Since M14 an unknown name before `@` or after `in` is no longer a parser
error: it may be an arena or a lifetime declared anywhere, and the
checker reports "unknown space 'x'" or "unknown context 'x'"
([checker.md](checker.md#error-messages)).

## A note on `trust` and places

`trust T e` takes a unary expression, so `trust @T &buf[0].f` means
`trust @T (&(buf[0].f))`: the postfix chain binds first, then `&`, then
`trust`. To apply a field access to the result of `trust`, write
`(trust @R p).f`.

See also: [lexical.md](lexical.md) · [statements.md](statements.md) ·
[expressions.md](expressions.md) · [checker.md](checker.md)
