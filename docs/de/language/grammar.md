*Deutsche Fassung von [docs/language/grammar.md](../../language/grammar.md); das englische Original ist maßgeblich.*

# Grammatik

Diese Seite gibt die vollständige Syntax von TamXL so an, wie der
rekursiv absteigende Parser des Seeds (`seed/src/lang/parser.rs`) sie
akzeptiert, in EBNF, gefolgt von der Operatorrangfolge und den
Fehlermeldungen des Parsers. Die Grammatik sagt, was sich parsen lässt; welche
Programme gültig sind, ist Sache des Checkers ([checker.md](checker.md)).

## Notation

- `"word"` ist ein Schlüsselwort oder Satzzeichen-Token, `ident` ein
  Bezeichner, `integer`, `char` und `string` sind Literale
  ([lexical.md](lexical.md)).
- `{ x }` bedeutet null oder mehr `x`, `[ x ]` bedeutet optional, `|` trennt
  Alternativen, `(* ... *)` ist ein Kommentar.
- `newline` ist das Zeilenumbruch-Token. Der Lexer erzeugt es nie innerhalb
  von runden oder eckigen Klammern.
- `eos` (Anweisungsende, end of statement) ist ein `newline` oder nichts,
  wenn das nächste Token `end`, `else`, `elif`, `case` oder das Dateiende
  ist. Das erlaubt `if c then f() end` in einer Zeile.

## Programme und Deklarationen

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
                 (* "in" nimmt core oder eine Domain; shared, guarded
                    und by sind Bezeichner, Wörter nur hier *)

domain_decl    = "domain" ident [ "after" ident { "," ident } ] eos ;
                 (* domain ist ein Bezeichner, gefolgt von einem weiteren,
                    after ein Wort nur hier *)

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

Deklarationen dürfen in beliebiger Reihenfolge und in beliebigen Dateien
stehen; alle Namen sind global und werden nach dem Parsen aufgelöst
([declarations.md](declarations.md)). Auf der obersten Ebene dürfen nur
Deklarationen stehen.

## Anweisungen

```
block          = { newline | statement } ;
                 (* ends before "end", "else", "elif" or "case" *)

statement      = var_stmt | bind_stmt | assign_stmt | expr_stmt
               | if_stmt | match_stmt | while_stmt | loop_stmt | for_stmt
               | locked_stmt | enter_stmt
               | "break" [ ident ] eos | "continue" [ ident ] eos
               | return_stmt ;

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
                 (* das Subjekt beendet normalerweise seine Zeile; der
                    Parser überspringt Zeilenumbrüche vor dem ersten
                    "case", ohne einen zu verlangen; ein einzelner Eintrag
                    Name(name) bindet den Payload eines Union-Falls, neben
                    anderen Einträgen ist er "a binding needs a single
                    case" (M106) *)

while_stmt     = [ loop_label ] "while" expr "do" block "end" eos ;

loop_stmt      = [ loop_label ] "loop" block "end" eos ;

for_stmt       = [ loop_label ] "for" ident "in" expr ( ".." | "..=" ) expr
                 [ "by" expr ] [ "reverse" ] "do" block "end" eos ;
                 (* by und reverse sind Wörter hinter dem Ende des
                    Bereichs, wo der Ausdruck vor einem Namen endet (M106) *)

loop_label     = ident ":" ;
                 (* directly before while, loop or for; anything else after
                    a name and a colon at the start of a statement is "a
                    label stands before while, loop or for" *)

locked_stmt    = "locked" ident "do" block "end" eos ;
                 (* locked ist ein Bezeichner, gefolgt von einem weiteren *)

enter_stmt     = "enter" ident "do" block "end" eos ;
                 (* enter ist ein Bezeichner, gefolgt von einem weiteren *)

return_stmt    = "return" [ expr ] eos ;
                 (* without a value only before a newline, "end" or the
                    end of the file *)
```

Der Parser entscheidet anhand der ersten Token zwischen den
Anweisungsformen: `var` und die Kontrollfluss-Schlüsselwörter beginnen ihre
Anweisungen, ein Bezeichner, auf den unmittelbar `:` folgt, ist ein
Schleifen-Label, ein Bezeichner, auf den unmittelbar `=` folgt, beginnt eine
Bindung, und alles Übrige wird als Ausdruck geparst, der zu einer Zuweisung
wird, wenn `<-` oder ein zusammengesetzter Operator folgt. Ein Name nach
`break` oder `continue` in derselben Zeile ist das Label der Schleife, die
es verlässt.

## Typen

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

`secret` gilt für den Typ, der darauf folgt. Unmittelbar vor `@` bildet es den
Zeigertyp: `secret@u8` wird wie `secret @u8` als `@secret u8` geparst, während
`secret mmio@u8` das Label auf einen Zeigertyp setzt, was der Checker
zurückweist. Ein markierter Typ darf überall stehen, wo ein Typ erwartet
wird: `[secret u8; 32]`, `proc(secret u64) -> secret bool`,
`x as secret u32`.

## Ausdrücke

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

`u is Case(x)` wird überall geparst, wo `is` steht; der Checker akzeptiert es
nur als gesamte Bedingung von `if` oder `elif`, wobei Klammern darum nichts
ändern ([statements.md](statements.md#if)).

Ein Arena-Intrinsic beginnt mit dem Schlüsselwort `arena`, und sein erstes
Argument ist ein Name, kein Ausdruck: `arena.new(nodes, n + 1)`. Die
Postfix-Operatoren dürfen ihm wie jedem Atom folgen
(`arena.new(nodes).value`), und als Ausdruck darf es allein als Anweisung
stehen (`arena.reset(compile)`). Auf oberster Ebene beginnt `arena` immer eine
Deklaration ([intrinsics.md](intrinsics.md#arena)).

Ein Union-Literal hat keine eigene Syntax: `Shape.Circle(5)` wird als Aufruf
des Feldzugriffs `Shape.Circle` geparst und `Shape.Empty` als Feldzugriff.
Der Checker macht daraus Literale, wenn `Shape` eine Union benennt und keine
lokale Variable, kein Parameter und kein Static dieses Namens sie verdeckt
([expressions.md](expressions.md#union-literale)).

## Rangfolge und Assoziativität

Von der niedrigsten zur höchsten:

| Stufe | Operatoren | Form | Assoziativität |
| --- | --- | --- | --- |
| 1 | `or` | binär | links |
| 2 | `and` | binär | links |
| 3 | `==` `!=` `<` `<=` `>` `>=` | binär | links (siehe unten) |
| 4 | `+` `-` `\|` `xor` | binär | links |
| 5 | `*` `/` `%` `<<` `>>` `&` | binär | links |
| 6 | `as T`, `is Case`, `is Case(x)` | postfixe Konvertierung, Fall-Test, Fall-Test mit Bindung | links: `x as u8 as u64`, `s is Circle as u64` |
| 7 | `-` `~` `not` `&` `trust T` | präfix | rechts (sie verschachteln) |
| 8 | `^` `[i]` `.f` `(args)` | postfix | links |

Vergleiche werden wie die übrigen binären Operatoren linksassoziativ
geparst, also ist `a < b < c` gleich `(a < b) < c`. Der Checker weist das
dann zurück („cannot compare bool with u64“); die einzigen Ketten, die
durchgehen, sind `==` und `!=` auf Bools, wie in `a == b == true`. In der
Praxis werden Vergleiche nicht verkettet.

Die Stufen unterscheiden sich von C an einigen Stellen, auf die es ankommt:

| Ausdruck | Bedeutung | Anmerkung |
| --- | --- | --- |
| `a & m == 0` | `(a & m) == 0` | `&` bindet stärker als Vergleiche |
| `x + y << 2` | `x + (y << 2)` | Shifts sind multiplikativ |
| `0x80000000 \| bus << 16` | `0x80000000 \| (bus << 16)` | der übliche Weg, Felder zusammenzusetzen |
| `a xor b + c` | `(a xor b) + c` | `xor` und `+` teilen sich eine Stufe |
| `(n % 10) as u8 + '0'` | `((n % 10) as u8) + '0'` | `as` bindet stärker als `*` und `+` |
| `-x as u64` | `(-x) as u64` | Präfixoperatoren binden stärker als `as` |
| `trust u64 p + 1` | `(trust u64 p) + 1` | `trust` nimmt einen Typ und einen Präfix-Operanden |
| `not a == b` | `(not a) == b` | `not (a == b)` schreiben |
| `not s is Empty` | `(not s) is Empty` | `not (s is Empty)` schreiben |
| `s is Circle and t is Empty` | `(s is Circle) and (t is Empty)` | `is` bindet wie `as` |
| `&a[i]`, `&p.f` | `&(a[i])`, `&(p.f)` | Postfix bindet am stärksten |

`and` und `or` werten ihren rechten Operanden nur aus, wenn es nötig ist.

## Parserfehler

Parserfehler werden als `file:N: message` gemeldet, wobei `N` die Zeile des
Tokens ist, an dem das Parsen stehen blieb.

| Meldung | Ursache |
| --- | --- |
| `expected a declaration, found X` | eine Anweisung oder ein verirrtes Token auf der obersten Ebene |
| `use needs a file name string, found X` | `use` ohne String |
| `expected 'p', found X` | ein erforderliches Schlüsselwort oder Satzzeichen fehlt, z. B. `then` in der nächsten Zeile oder `match s` gefolgt von `end` statt von einem `case` |
| `expected a name, found X` | ein Bezeichner ist erforderlich, z. B. wurde ein Schlüsselwort als Name verwendet |
| `unexpected X after statement` | weitere Token in der Zeile, z. B. `;` zwischen Anweisungen |
| `expected an expression, found X` | ein Operand fehlt, z. B. ein Operator am Zeilenende oder `return else` |
| `var needs a type or an initial value` | `var x` allein |
| `a binding needs a single case` | `case A, B(x) then` oder `case A(x), B then` |
| `align must be followed by a field` | `align N` unmittelbar vor `end` |
| `array types are written [T; N]` | `[T, N]` oder `[T]` |
| `an arena is declared as: arena name : [T; N] in lifetime` | eine Arena, deren Typ nicht mit `[` beginnt |
| `'mem' is a built-in space, not an arena` | eine Arena namens `mem`, `port`, `mmio`, `phys` oder `frame` |
| `'boot' is a built-in context, not a lifetime` | eine Arena `in boot`, `irq`, `thread` oder `any` |
| `a handler is declared as: handler name at <vector> (f: @IrqFrame)` | `at` fehlt nach dem Handler-Namen |
| `expected the asm body, found X` | das Token nach einem `asm proc`-Kopf ist nicht der Rumpf |
| `unexpected end of file inside a block` | ein fehlendes `end` |
| `embed needs a file name string, found X` | `embed` ohne String |
| `a label stands before while, loop or for` | `name:` vor einer anderen Anweisung |

Seit M14 ist ein unbekannter Name vor `@` oder nach `in` kein Parserfehler
mehr: Er kann eine irgendwo deklarierte Arena oder Lebensdauer sein, und der
Checker meldet „unknown space 'x'“ oder „unknown context 'x'“
([checker.md](checker.md#fehlermeldungen)).

## Ein Hinweis zu `trust` und Places

`trust T e` nimmt einen unären Ausdruck, sodass `trust @T &buf[0].f` für
`trust @T (&(buf[0].f))` steht: Die Postfix-Kette bindet zuerst, dann `&`,
dann `trust`. Um einen Feldzugriff auf das Ergebnis von `trust` anzuwenden,
schreibt man `(trust @R p).f`.

Siehe auch: [lexical.md](lexical.md) · [statements.md](statements.md) ·
[expressions.md](expressions.md) · [checker.md](checker.md)
