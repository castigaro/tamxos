*Deutsche Fassung von [docs/course/02-integers-and-bindings.md](../../course/02-integers-and-bindings.md); das englische Original ist maßgeblich.*

# Lektion 2 – Ganzzahlen und Bindungen

**Ziel:** Werte benennen, Variablen ändern, mit den Ganzzahltypen rechnen
und wissen, wo TamXL sich von C unterscheidet: Typen vermischen sich nie,
jede Operation läuft über, und Umwandlungen werden ausgeschrieben.

Wie in Lektion 1 ist ein Programm eine Datei mit einer Prozedur
`proc kmain(u: u64) -> u64 in boot`; sein Ergebnis ist der Wert, den `kmain`
zurückgibt. Führen Sie die Beispiele mit
`cargo run -q --release -- run <file>` aus `seed/` aus oder mit `run <file>`
in der TamXOs-Shell.

## Ganzzahltypen

| Typ | Größe | Wertebereich |
| --- | --- | --- |
| `u8` | 1 Byte | 0 bis 255 |
| `u16` | 2 Bytes | 0 bis 65535 |
| `u32` | 4 Bytes | 0 bis 4294967295 |
| `u64` | 8 Bytes | 0 bis 18446744073709551615 |
| `i32` | 4 Bytes | -2147483648 bis 2147483647 |
| `i64` | 8 Bytes | -9223372036854775808 bis 9223372036854775807 |

Die vorzeichenbehafteten `i8` und `i16` sowie Zahlen mit
Nachkommastellen, `f64` und `f32`, kamen nach dem Kurs; das
Sprachhandbuch beschreibt sie
([types.md](../language/types.md#ganzzahlen),
[types.md](../language/types.md#gleitkommazahlen)). `u64` ist der
Alltagstyp für Anzahlen, Größen und Indizes; die schmalen Typen beschreiben
Speicher wie Bytes in einem Puffer oder Felder eines Hardware-Registers.

## Bindungen und Variablen

TamXL hat zwei Möglichkeiten, einen lokalen Namen einzuführen, und eine,
etwas zu ändern:

- `name = expr` **bindet** einen Namen an einen Wert. Die Bindung ändert sich
  nie, und ihr Typ ist der Typ des Ausdrucks.
- `var name: T = expr` deklariert eine **Variable**. `var name = expr`
  übernimmt den Typ vom Wert, `var name: T` beginnt bei null.
- `target <- expr` **ändert** eine Variable (oder ein Static, ein Feld, ein
  Array-Element – spätere Lektionen). Es ist die einzige Anweisung, die
  etwas ändert, auch als `x += 1` und seine Geschwister
  ([statements.md](../language/statements.md#zusammengesetzte-zuweisung));
  ein `++` gibt es nicht.

```
-- Lesson 2: bindings with =, variables with var and the mutation <- (result: 55).
proc kmain(u: u64) -> u64 in boot
    n = 10                        -- an immutable binding; the literal makes it a u64
    triangle = n * (n + 1) / 2    -- 55: * and / bind tighter than +
    var check: u64 = 0            -- a variable with a type and a start value
    check <- check + n            -- <- is the only way to change it: 10
    check <- check * 11           -- 110
    check <- check / 2            -- 55
    var rest: u64                 -- without a value a variable starts at 0
    rest <- triangle % 7          -- 55 = 7 * 7 + 6, so rest is 6
    var steps = 3                 -- the type comes from the value: u64
    steps <- steps - 1
    return check + rest - steps * 3
end
```

Eine Bindung hat keine Typannotation. Für eine `u8`-Bindung schreiben Sie
`x = 5 as u8` oder verwenden `var x: u8 = 5`. Der Versuch, eine Bindung zu
ändern, ist ein Fehler, der sagt, was zu tun ist:
`'x' was bound with '=' and cannot change; declare it with var`.

## Literale übernehmen den Typ, der ihnen gegeben wird

Ein Literal wie `200` hat keinen eigenen Typ. Es übernimmt den Typ, den der
Kontext erwartet – den deklarierten Typ eines `var`, den Typ des anderen
Operanden, den Parametertyp in einem Aufruf – und muss in ihn passen:
`var b: u8 = 300` ergibt `literal 300 does not fit u8`. Wo nichts erwartet
wird, wie in `n = 10`, ist ein Literal ein `u64`. Ein Zeichenliteral wie
`'0'` ist nur eine weitere Schreibweise für eine Zahl (48).

## Typen vermischen sich nie

Beide Operanden von `+`, `-`, `*`, `/`, `%`, der bitweisen Operatoren und der
Vergleiche müssen denselben Typ haben. Ein `u8` und ein `u16` zu addieren,
ergibt den Fehler `+ needs two integers of the same type, found u8 and u16`.
Wandeln Sie mit `as` um:

| Ausdruck | Wert |
| --- | --- |
| `small as u64` mit `small: u8 = 44` | 44 |
| `300 as u8` | 44 (das Wort wird auf 8 Bit gekürzt) |
| `t as u64` mit `t: i64 = -1` | 0xFFFFFFFFFFFFFFFF |
| `true as u8` | 1 |

`as` wandelt zwischen Ganzzahltypen um (und von `bool`), nie zwischen
Zeigern; für diese gibt es `trust` in Lektion 6.

## Jede Operation läuft über

Arithmetik wird in 64 Bit ausgeführt und das Ergebnis auf den Operandentyp
gekürzt, sodass `u8`-Arithmetik bei 256 überläuft: 200 + 100 ist 44. Auch das
unäre Minus auf einem vorzeichenlosen Typ läuft über, weshalb
`var b: u8 = -1` den Wert 255 ergibt. Vorzeichenbehaftete Typen folgen dem
Zweierkomplement; `/` rundet zur Null hin und `%` übernimmt das Vorzeichen
des Dividenden, sodass -7 / 2 gleich -3 und -7 % 2 gleich -1 ist. Shifts
arbeiten auf dem 64-Bit-Wort und werden ebenfalls auf den Typ gekürzt.

```
-- Lesson 2: integer types, wrapping, conversions with as and signed division (result: 44255).
proc kmain(u: u64) -> u64 in boot
    var small: u8 = 200
    small <- small + 100          -- 300 does not fit in 8 bits and wraps to 44
    var all_ones: u8 = -1         -- unary minus wraps for unsigned types: 255
    wide = small as u64 * 1000    -- as widens before the u64 multiplication: 44000
    var t: i64 = -7
    q = t / 2                     -- signed division truncates toward zero: -3
    r = t % 2                     -- the remainder takes the dividend's sign: -1
    mask = 0xABCD & 0xFF          -- bitwise and keeps the low byte: 0xCD
    bits = 1 << 4 | 1             -- << binds tighter than |: 17
    sane = q + 3 + r + 1          -- 0 when q and r are what the comments say
    return wide + all_ones as u64 + sane as u64 + (mask - 0xCD) + (bits - 17)
end
```

Die Zeile `sane` ist eine nachahmenswerte Gewohnheit: Ein Programm prüft seine
eigenen Zwischenwerte und bezieht das Ergebnis der Prüfung in das Ergebnis
ein, sodass ein falscher Kommentar als falsches Ergebnis sichtbar würde.

## Operatoren und Vorrang

| Stufe (niedrig bis hoch) | Operatoren |
| --- | --- |
| 1 | `or` |
| 2 | `and` |
| 3 | `==` `!=` `<` `<=` `>` `>=` |
| 4 | `+` `-` `\|` `xor` |
| 5 | `*` `/` `%` `<<` `>>` `&` |
| 6 | `as T` |
| 7 | Präfix `-` `~` `not` `&` `trust T` |

Drei Stellen, an denen sich das von C unterscheidet und in der Praxis eine
Rolle spielt:

- `a & m == 0` bedeutet `(a & m) == 0`, weil `&` stärker bindet als
  Vergleiche.
- `x + y << 2` bedeutet `x + (y << 2)`; Shifts sind multiplikativ.
- `(n % 10) as u8 + '0'` wandelt zuerst um und addiert danach, weil `as`
  stärker bindet als `+`.

Das exklusive Oder ist das Schlüsselwort `xor`; `^` ist der
Dereferenzierungsoperator aus Lektion 6. `~` ist das bitweise Komplement.

## Zwei Warnungen

- **Division durch null.** In einem konstanten Ausdruck meldet der Compiler
  `division by zero in constant`. Zur Laufzeit löst der Prozessor einen
  Divisionsfehler aus: `tamxlc` stürzt ab, und auf TamXOs meldet `run`
  `fault: #DE at 0x...` und kehrt zur Shell zurück (Lektion 15). Prüfen Sie
  Divisoren, die aus Daten stammen.
- **Vorzeichenbehaftete Variablen.** Lokale `i32`-Variablen funktionieren seit
  M9 wie erwartet (Lesezugriffe erweitern auf 64 Bit); `i64` bleibt die
  natürliche Wahl für Arithmetik, schmale Typen beschreiben Speicher. Siehe
  [codegen.md](../language/codegen.md#stack-frames).

## Zum Ausprobieren

- Ändern Sie `small` in `02-wrapping.tmxl` zu `var small: u8 = 300` und lesen
  Sie den Fehler.
- Schreiben Sie `wide = small * 1000` ohne `as u64`. Das Literal übernimmt
  den Typ von `small`, und der Compiler meldet `literal 1000 does not fit u8`.
- Ersetzen Sie `1 << 4 | 1` durch `1 << (4 | 1)` und sagen Sie den neuen
  Wert von `bits` voraus.

## Übungen

**2.1** Berechnen Sie die Quersumme von 4096 nur mit `/` und `%` (noch keine
Schleifen). Erwartetes Ergebnis: 19.

**2.2** Beginnen Sie mit `var a: u64 = 3` und `var b: u64 = 8`, vertauschen
Sie ihre Werte ohne dritte Variable (dreimal `xor`) und geben Sie
`a * 10 + b` zurück. Erwartetes Ergebnis: 83.

**2.3** Sagen Sie voraus und prüfen Sie dann: Eine `u8`-Variable beginnt bei
250 und bekommt 10 hinzuaddiert; eine `u16`-Variable beginnt bei 0 und
bekommt 1 abgezogen. Geben Sie die Summe beider als `u64` zurück. Erwartetes
Ergebnis: 65539.

Lösungen: [Anhang](appendix-solutions.md#lektion-2).

Siehe auch: [types.md](../language/types.md#ganzzahlen) ·
[statements.md](../language/statements.md) ·
[expressions.md](../language/expressions.md) ·
[grammar.md](../language/grammar.md#rangfolge-und-assoziativität)
