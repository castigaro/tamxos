*Deutsche Fassung von [docs/language/lexical.md](../../language/lexical.md); das englische Original ist maßgeblich.*

# Lexikalische Struktur

Diese Seite beschreibt, wie TamXL-Quelltext in Token zerlegt wird: Zeichen,
Kommentare, Zeilenumbrüche, Bezeichner, Schlüsselwörter, Literale und
Satzzeichen. Referenz ist der Lexer des Seeds (`seed/src/lang/lexer.rs`, mit
den Zahlen- und Quote-Lesern, die er sich mit dem Assembler teilt, in
`seed/src/asm/lexer.rs`); der Compiler in TamXL (`kernel/tamxl/lexer.tmxl`)
bildet ihn Token für Token nach.

## Quelltext

- Eine Quelldatei ist eine Folge von Bytes, normalerweise UTF-8. Außerhalb
  von Kommentaren, String-Literalen und `asm proc`-Rümpfen sind nur
  ASCII-Zeichen bedeutsam; jedes andere Byte dort ist ein Fehler
  („unexpected character“).
- Leerzeichen, Tabulator und Wagenrücklauf (Carriage Return) sind
  Whitespace und trennen Token. Ein Zeilenvorschub (Line Feed) beendet eine
  Zeile, sodass Dateien mit LF- oder CRLF-Zeilenenden gleich gelesen werden.
- Dateien enden üblicherweise auf `.tmxl`.

## Kommentare

Ein Kommentar beginnt mit `--` und reicht bis zum Zeilenende. Es gibt keine
Blockkommentare.

```
-- COM1 serial output: the kernel's diagnostic channel.
static com1 : port@u8 = 0x3F8   -- a comment may follow code
```

Weil `--` stets einen Kommentar beginnt, ist `a--b` der Name `a`, gefolgt
von einem Kommentar. Für „a minus negatives b“ schreibt man `a - -b`.

## Zeilenumbrüche und Klammern

Ein Zeilenumbruch ist ein Token: Er beendet eine Deklaration oder eine
Anweisung. Der Lexer verwirft Zeilenumbrüche innerhalb von runden Klammern
`( )` oder eckigen Klammern `[ ]` (er führt einen Verschachtelungszähler);
ein Ausdruck, eine Parameterliste oder eine Argumentliste darf sich daher
nur innerhalb eines solchen Paares über mehrere Zeilen erstrecken.

```
proc kmain(u: u64) -> u64 in boot
    x = (1 +
         2)        -- continues: the newline is inside ( )
    return x
end
```

Folgerungen:

- Ein binärer Operator am Zeilenende setzt den Ausdruck nicht fort;
  `x = 1 +` mit `2` in der nächsten Zeile ist der Fehler
  „expected an expression, found end of line“. Stattdessen den Ausdruck in
  Klammern setzen.
- `then` und `do` müssen in derselben Zeile wie ihre Bedingung stehen (es
  sei denn, die Bedingung selbst ist über mehrere Zeilen geklammert).
- Außer dem Zeilenumbruch gibt es kein Anweisungstrennzeichen. `;` wird
  zwischen Anweisungen nicht akzeptiert („unexpected ';' after statement“);
  es tritt nur in Array-Typen `[T; N]` auf.
- Eine Anweisung darf auch unmittelbar vor `end`, `else`, `elif` oder
  `case` enden, was einzeilige Formen möglich macht:
  `if n == 0 then break end`, `loop cpu.hlt() end`,
  `if hi < 10 then putc('0') else putc('a') end`.
- Innerhalb eines `record` darf auf ein Feld direkt das nächste Feld oder
  `end` in derselben Zeile folgen, ebenso auf einen Fall innerhalb einer
  `union` (siehe [declarations.md](declarations.md)).

## Bezeichner

Ein Bezeichner ist ein ASCII-Buchstabe oder `_`, gefolgt von Buchstaben,
Ziffern und `_`: `[A-Za-z_][A-Za-z0-9_]*`. Bezeichner unterscheiden
Groß- und Kleinschreibung. Schlüsselwörter (unten) können nicht als
Bezeichner verwendet werden, auch nicht als Feldnamen.

Einige Wörter haben in manchen Positionen eine feste Bedeutung, sind für den
Lexer aber gewöhnliche Bezeichner:

| Wort | Wo es besonders ist |
| --- | --- |
| `u8 u16 u32 u64 i8 i16 i32 i64 u16be u32be bool str` | Typnamen; weder ein Record noch eine Union noch ein benannter Ganzzahltyp darf diese Namen tragen |
| `mem port mmio phys frame` | ein eingebauter Space, wenn in einem Typ `@` folgt; ein anderer Name dort ist eine Arena |
| `boot irq thread any` | ein eingebauter Kontext nach `in`; ein anderer Name dort ist eine Lebensdauer |
| `at` | zwischen dem Namen und dem Vektor eines `handler` |
| `cpu`, `mem` | Namensraum eines Intrinsic-Aufrufs wie `cpu.hlt()` |
| `kmain` | der Programmeinstieg |
| `handler_stubs`, `kernel_end` | Statics, die der Compiler bereitstellt |

## Schlüsselwörter

Es gibt 39 Schlüsselwörter. Alle sind überall reserviert.

| Gruppe | Schlüsselwörter |
| --- | --- |
| Deklarationen | `use` `type` `record` `union` `const` `static` `arena` `proc` `asm` `handler` `align` |
| Bindungen | `var` |
| Typen | `secret` |
| Kontrollfluss | `if` `then` `elif` `else` `while` `do` `loop` `for` `in` `break` `continue` `return` `end` `match` `case` |
| Operatoren | `and` `or` `not` `xor` `as` `is` `trust` `sizeof` `embed` |
| Literale | `true` `false` |

`in` dient sowohl für `for i in a .. b` als auch für die Kontextklausel
`proc f() in irq`. `by` und `reverse` hinter dem Bereich eines `for`
(M106) sind keine Schlüsselwörter: Sie sind nur dort Wörter und bleiben
überall sonst als Namen frei, wie `locked`, `enter`, `shared` und
`guarded`.
`union`, `match`, `case` und `is` kamen in M9 hinzu (Schlüsselwörter 34 bis
37), `type` in M10 (Schlüsselwort 38) und `arena` in M14 (Schlüsselwort 39);
Code, der eines davon als Namen verwendet hat, muss umbenannt werden
(„expected a name, found 'arena'“). `arena` leitet auch die Arena-Intrinsics
ein, `arena.new(nodes)`, sodass keine lokale Variable sie verdecken kann.

## Ganzzahl-Literale

| Form | Beispiel | Wert |
| --- | --- | --- |
| dezimal | `1460` | 1460 |
| hexadezimal, Präfix `0x` | `0x3F8`, `0xffff` | 1016, 65535 |
| binär, Präfix `0b` | `0b1010` | 10 |
| mit Trennzeichen | `0x0000_FFFF`, `1_000_000` | 65535, 1000000 |

- Ein Literal beginnt mit einer Ziffer und setzt sich über Buchstaben,
  Ziffern und `_` fort. Der Lexer entfernt dann jedes `_` und betrachtet das
  Präfix, sodass `_` an beliebiger Stelle nach der ersten Ziffer stehen
  darf. Aus dieser Reihenfolge ergibt sich eine bekannte Eigenheit:
  `0_x1F` wird als `0x1F` (31) gelesen.
- Die Präfixe gibt es nur in Kleinbuchstaben; `0X1F` ist „bad number 0X1F“.
  Hexziffern dürfen Groß- oder Kleinbuchstaben sein.
- Es gibt keine Oktal-Literale, keine Suffixe und keine negativen Literale;
  `-1` ist das unäre Minus, angewandt auf `1`.
- Der Wert muss in 64 Bit ohne Vorzeichen passen; `18446744073709551616` ist
  „bad number“.
- Ein Literal hat keinen eigenen Typ. Es nimmt den Typ an, den der Kontext
  erwartet, und ist `u64`, wo nichts erwartet wird (siehe
  [expressions.md](expressions.md#literale)).

## Gleitkomma-Literale

| Form | Beispiel | Wert |
| --- | --- | --- |
| dezimal mit Punkt | `1.5`, `0.25`, `1_000.5` | 1,5; 0,25; 1000,5 |
| mit Exponent | `6.022e23`, `2.5E-3`, `1e9` | 6,022 × 10^23; 0,0025; 10^9 |
| hexadezimal mit einer Zweierpotenz | `0x1.8p3`, `0x1p-1074` | 12; die kleinste subnormale Zahl |

- Ein Punkt macht ein Gleitkomma-Literal nur mit einer Ziffer dahinter,
  sodass `0 .. n`, `1..2` und `a.b` bleiben, was sie waren, und `1.` die
  Ganzzahl `1` und ein Punkt ist.
- Ein Exponent ist `e` oder `E`, ein optionales Vorzeichen und Ziffern;
  `1e5` ist ein Gleitkomma-Literal, `1e` ist „bad number 1e“.
- Ein hexadezimales Gleitkomma-Literal ist `0x`, Hexziffern mit einem
  optionalen Punkt und weiteren Hexziffern, dann `p` oder `P`, ein
  optionales Vorzeichen und Dezimalziffern, die Zweierpotenz. Ohne `p`
  ist es „a hexadecimal floating-point literal needs an exponent p“;
  `0x1e5` bleibt die Hex-Ganzzahl 485.
- `_` darf wie bei Ganzzahlen zwischen Ziffern stehen; Buchstaben direkt
  nach dem Literal machen es zu „bad number 1.5f“, da es keine Suffixe
  gibt.
- Der Wert wird aus dem exakten dezimalen oder hexadezimalen Wert korrekt
  zum nächsten Wert gerundet, bei Gleichstand zum geraden, und zwar
  direkt in das Format, das der Kontext erwartet: `f32`, ohne über `f64`
  zu gehen. Beliebig viele Ziffern werden gelesen.
- Ein Literal hat keinen eigenen Typ: Es nimmt den Gleitkommatyp an, den
  der Kontext erwartet, und ist `f64`, wo nichts erwartet wird. Ein Wert,
  der zu Unendlich rundet, ist „literal does not fit f64“ (oder `f32`),
  gemeldet vom Checker; einer unter der kleinsten subnormalen Zahl wird
  zu null.

## Zeichen-Literale

Ein Zeichen-Literal ist ein Byte zwischen einfachen Anführungszeichen, nach
der Escape-Verarbeitung: `'a'`, `'\n'`, `'\''`, `'\x1b'`. Es ist exakt ein
Ganzzahl-Literal mit dem Wert des Bytes und bekommt seinen Typ daher wie
`97` aus dem Kontext:

```
proc put(c: u8) in any
end

proc demo() in any
    put('a')          -- 'a' becomes a u8 here
    x = 'a'           -- no expected type: x is a u64
    put(x as u8)
end
```

Ein Zeichen, das in UTF-8 mehr als ein Byte braucht (`'ä'`), ist der Fehler
„character literal must hold one byte“.

## String-Literale

Ein String-Literal ist eine Folge von Bytes zwischen doppelten
Anführungszeichen in einer Zeile, mit denselben Escapes. Sein Typ ist `str`:
ein Zeiger auf einen Byteblock mit vorangestellter Länge in schreibgeschützten
Daten (siehe [types.md](types.md#str)). Rohe UTF-8-Bytes dürfen darin
vorkommen. Aneinandergrenzende Literale werden nicht implizit verkettet, und
jedes Literal bekommt seinen eigenen Block, auch wenn zwei Literale denselben
Text haben.

```
const SHELL_PROMPT: str = "tamxos:/# "
shell_puts(s, "\x1b[2J\x1b[H")       -- clear screen, cursor home
```

## Escape-Sequenzen

Dieselben Escapes gelten für Zeichen-Literale, String-Literale und für die
Quote-Daten des Assemblers.

| Escape | Byte |
| --- | --- |
| `\n` | 0x0A, Zeilenvorschub |
| `\r` | 0x0D, Wagenrücklauf |
| `\t` | 0x09, Tabulator |
| `\0` | 0x00 |
| `\\` | Backslash |
| `\'` | einfaches Anführungszeichen |
| `\"` | doppeltes Anführungszeichen |
| `\xNN` | das Byte mit den zwei Hexziffern `NN` (genau zwei) |

Jedes andere Zeichen nach einem Backslash ist „unknown escape“.

## Operatoren und Satzzeichen

Der Lexer erkennt zuerst das längste Satzzeichen:

| Token | Verwendung |
| --- | --- |
| `->` | Ergebnistyp einer Prozedur oder eines Prozedurtyps |
| `<-` | Mutation `target <- value` |
| `+=` `-=` `*=` `/=` `%=` `&=` `\|=` `<<=` `>>=` `xor=` | zusammengesetzte Zuweisung `target += value` (M105) |
| `..` | halboffener Bereich in `for` und in den Einträgen von `match` |
| `..=` | inklusiver Bereich in `for` und in den Einträgen von `match` (M106) |
| `==` `!=` `<` `<=` `>` `>=` | Vergleiche |
| `<<` `>>` | Shifts |
| `+` `-` `*` `/` `%` | Arithmetik (`-` ist auch unäres Minus) |
| `&` | bitweises Und; unär: Adresse von |
| `\|` | bitweises Oder |
| `~` | bitweises Komplement (unär) |
| `^` | Dereferenzierung (postfix); das exklusive Oder ist das Schlüsselwort `xor` |
| `@` | Zeigertyp: `@T`, `mmio@T` |
| `=` | Bindung, Initialisierer, Konstantenwert |
| `.` | Feldzugriff, Intrinsic-Namensraum |
| `,` `:` `;` | Trenner; `;` nur in `[T; N]` |
| `(` `)` `[` `]` | Gruppierung, Aufrufe, Parameter; Indizierung, Arrays |

Weil `<-` vor `<` erkannt wird, ist `a<-1` die Mutation `a <- 1` und kein
Vergleich mit `-1`; man schreibt `a < -1`. Ebenso werden `<<=` und `>>=`
vor `<<`, `<=`, `>>` und `>=` erkannt, `..=` vor `..` und `+=` vor `+`,
also ist `0..=5` ein Bereich. `xor=` ist ein
Token, wenn `=` direkt auf das Wort `xor` folgt und kein `==` beginnt:
`a xor= b` weist zu, in `a xor==b`, `a xor == b` und `a xor = b` bleibt
das Wort das Schlüsselwort `xor`. Keine dieser Zeichenfolgen war zuvor außerhalb von
Strings, Kommentaren und asm-Rümpfen gültig, also ändert kein Programm
seine Bedeutung. Ein einzelnes `!` ist kein Token
(`not` ist die logische Negation), und `{ } $ # ?` kommen in TamXL außerhalb
von Kommentaren, Strings und asm-Rümpfen nicht vor.

## asm proc-Rümpfe

Ist das Schlüsselwort `asm` das erste Token einer Zeile, behandelt der Lexer
den Rest dieser Zeile als Prozedurkopf und übernimmt jede folgende Zeile
wortwörtlich als ein einziges Token, bis zur ersten Zeile, die allein aus dem
Wort `end` besteht (führender und folgender Whitespace erlaubt). Der
übernommene Text wird vom Assembler des Projekts assembliert (siehe
[asm.md](asm.md)), der eine eigene Kommentarregel (`--`), eigene Zahlen und
Escapes hat.

- Der Kopf `asm proc name(params) -> T` muss in eine Zeile passen; ein
  Zeilenumbruch innerhalb seiner Klammern beginnt bereits den Rumpf.
- Keine Zeile des Rumpfes darf allein aus `end` bestehen.
- Eine fehlende abschließende Zeile ist der Fehler
  „asm proc without a closing 'end' line“ (ohne Zeilennummer gemeldet).
- Die Zeilen des Rumpfes und die abschließende `end`-Zeile zählen wie jede
  andere Zeile, sodass Zeilennummern nach einem `asm proc` die der Datei
  sind. Fehler innerhalb eines Rumpfes nennen die Zeile des Kopfes und die
  Zeile im Rumpf ([asm.md](asm.md#asm-proc-rümpfe)).

## Lexer-Fehler

Lexer-Fehler werden als `file:line N: message` gemeldet; der Parser und der
Checker verwenden `file:N: message`.

| Meldung | Ursache |
| --- | --- |
| `bad number 0X1F` | fehlerhafte Ziffern, ein unbekanntes Präfix oder ein Wert über 64 Bit; ein Gleitkomma-Literal mit Buchstaben dahinter oder ein hexadezimales ohne Ziffern vor seinem Punkt oder nach `p` |
| `a hexadecimal floating-point literal needs an exponent p` | `0x1.8` ohne `p` |
| `character literal must hold one byte` | leeres oder mehrbytiges Zeichen-Literal |
| `unterminated literal` | ein Zeilenvorschub oder das Dateiende vor dem schließenden Anführungszeichen |
| `unterminated escape` | ein Backslash am Dateiende |
| `bad \x escape` | auf `\x` folgen nicht zwei Hexziffern |
| `unknown escape \c` | ein Backslash vor einem Zeichen, das nicht in der Escape-Tabelle steht |
| `unexpected character '!'` | ein Byte, das kein Token beginnt |
| `asm proc without a closing 'end' line` | die Datei endet innerhalb eines asm-Rumpfes |

Siehe auch: [grammar.md](grammar.md) · [expressions.md](expressions.md) ·
[asm.md](asm.md) · [overview.md](overview.md)
