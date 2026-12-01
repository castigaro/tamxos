*Deutsche Fassung von [docs/course/11-project-calculator.md](../../course/11-project-calculator.md); das englische Original ist maßgeblich.*

# Lektion 11 – Projekt: ein Taschenrechner

**Ziel:** die bisherigen Lektionen zu einem Modul von etwa 150 Zeilen
verbinden: ein Tokenizer und ein rekursiv absteigender Auswerter, der
`"2 + 3 * (4 - 1)"` berechnet und Fehler wie eine fehlende Klammer meldet.
Lektion 12 setzt dieses Modul in den Kernel ein.

Zur Erinnerung: Das Ergebnis eines Programms ist der Rückgabewert von
`proc kmain(u: u64) -> u64 in boot` (Lektion 1). Das Modul verwendet Records
und Zeiger (Lektion 6), Konstanten (Lektion 8) und den Teststil aus
Lektion 10.

## Die Aufgabe

Die Eingabe ist Text: Ziffern, die Operatoren `+ - * /`, Klammern und
Leerzeichen. Die Ausgabe ist der Wert als `i64` oder der Grund, warum es
keinen gibt. `*` und `/` binden stärker als `+` und `-`, Operatoren einer
Ebene gruppieren von links (`10 - 4 - 3` ist 3), und ein Minuszeichen darf
vor einer Zahl oder einer Klammer stehen (`-(2 - 7)` ist 5).

Zwei Schichten leisten die Arbeit:

- Der **Tokenizer** zerlegt die Bytes in Token: eine Zahl mit ihrem Wert, ein
  Operator, eine Klammer, das Ende der Eingabe oder ein ungültiges Byte.
  Leerzeichen zwischen Token werden übersprungen.
- Der **Auswerter** folgt einer Grammatik mit einer Prozedur pro Regel. Jede
  Prozedur liest die Token ihrer Regel und gibt deren Wert zurück:

| Regel | Bedeutung |
| --- | --- |
| `expr = term { ("+" \| "-") term }` | eine Summe von Termen |
| `term = factor { ("*" \| "/") factor }` | ein Produkt von Faktoren |
| `factor = number \| "-" factor \| "(" expr ")"` | eine Zahl, ein negierter Faktor oder ein geklammerter Ausdruck |

Weil `term` unterhalb von `expr` liegt, ist ein Produkt abgeschlossen, bevor
die Summe weiterläuft – mehr ist Vorrang nicht. `factor` ruft `expr` für das
Innere einer Klammer auf, die Prozeduren sind also rekursiv.

## Entwurfsentscheidungen

- **Eingabe als Zeiger und Länge.** `calc_eval(c, src, n)` nimmt ein `@u8`
  und eine Länge entgegen, keinen `str`. Ein Test kann für ein Literal
  `&e.bytes[0], e.len` übergeben, und die Shell in Lektion 12 kann den Teil
  ihres Zeilenpuffers übergeben, der das Argument enthält.
- **Aller Zustand in einem Record.** `Calc` hält die Eingabe, den Cursor, das
  aktuelle Token und das Ergebnis. Nichts ist global, sodass zwei Auswertungen
  einander nie stören und ein Aufrufer den Record in einem Static oder einer
  lokalen Variable halten kann.
- **Der erste Fehler gewinnt.** `calc_fail` merkt sich nur die erste Meldung.
  Nach einem Fehler enden die Schleifen, und `calc_eval` liefert false und
  lässt den Wert bei 0, gleich, was der Auswerter auf dem Rückweg
  berechnet hat, sodass eine spätere, irreführende Meldung die Ursache
  nicht überschreiben kann.
- **Die Division ist abgesichert.** Ein Divisor 0 ist ein Fehler, statt eines
  Divisionsfehlers im Prozessor (der den Lauf mit einem Fault-Bericht beenden
  würde). Auch der kleinste `i64` geteilt durch -1 löst auf x86 eine
  Ausnahme aus, daher wird in diesem Fall negiert, statt zu teilen.
- **Namen tragen das Modulpräfix** `calc_`, `CALC_` und `Calc`, weil das Modul
  im einzigen globalen Namensraum des Kernels leben wird.

## Das Modul

```
-- Integer calculator: a tokenizer and a recursive-descent evaluator for + - * / and parentheses over i64.

-- Token kinds.
const CALC_END: u64 = 0
const CALC_NUM: u64 = 1
const CALC_PLUS: u64 = 2
const CALC_MINUS: u64 = 3
const CALC_STAR: u64 = 4
const CALC_SLASH: u64 = 5
const CALC_OPEN: u64 = 6
const CALC_CLOSE: u64 = 7
const CALC_BAD: u64 = 8

-- One evaluation: the input, the cursor, the current token, the result and the first error.
record Calc
    src    : @u8
    len    : u64
    pos    : u64
    tok    : u64
    num    : i64
    start  : u64
    value  : i64
    failed : bool
    error  : str
end

proc calc_is_digit(c: u8) -> bool in any
    return c >= '0' and c <= '9'
end

-- Records the first error only, so the message names the cause and not a consequence.
proc calc_fail(c: @Calc, msg: str) in any
    if not c.failed then
        c.failed <- true
        c.error <- msg
    end
end

-- Reads the next token into c.tok; a number also sets c.num, and c.start is where the token begins.
proc calc_next(c: @Calc) in any
    while c.pos < c.len and c.src[c.pos] == ' ' do c.pos <- c.pos + 1 end
    c.start <- c.pos
    if c.pos == c.len then
        c.tok <- CALC_END
        return
    end
    ch = c.src[c.pos]
    c.pos <- c.pos + 1
    if calc_is_digit(ch) then
        var n = (ch - '0') as i64
        while c.pos < c.len and calc_is_digit(c.src[c.pos]) do
            n <- n * 10 + (c.src[c.pos] - '0') as i64
            c.pos <- c.pos + 1
        end
        c.num <- n
        c.tok <- CALC_NUM
    elif ch == '+' then
        c.tok <- CALC_PLUS
    elif ch == '-' then
        c.tok <- CALC_MINUS
    elif ch == '*' then
        c.tok <- CALC_STAR
    elif ch == '/' then
        c.tok <- CALC_SLASH
    elif ch == '(' then
        c.tok <- CALC_OPEN
    elif ch == ')' then
        c.tok <- CALC_CLOSE
    else
        c.tok <- CALC_BAD
    end
end

-- factor = number | "-" factor | "(" expr ")"
proc calc_factor(c: @Calc) -> i64 in any
    if c.tok == CALC_NUM then
        v = c.num
        calc_next(c)
        return v
    elif c.tok == CALC_MINUS then
        calc_next(c)
        return -calc_factor(c)
    elif c.tok == CALC_OPEN then
        calc_next(c)
        v = calc_expr(c)
        if c.tok != CALC_CLOSE then
            calc_fail(c, "missing )")
            return 0
        end
        calc_next(c)
        return v
    elif c.tok == CALC_BAD then
        calc_fail(c, "unexpected character")
        return 0
    end
    calc_fail(c, "expected a number")
    return 0
end

-- term = factor { ("*" | "/") factor }
proc calc_term(c: @Calc) -> i64 in any
    var v = calc_factor(c)
    while not c.failed and (c.tok == CALC_STAR or c.tok == CALC_SLASH) do
        op = c.tok
        calc_next(c)
        r = calc_factor(c)
        if op == CALC_STAR then
            v <- v * r
        elif r == 0 then
            calc_fail(c, "division by zero")
        elif r == -1 then
            v <- -v                    -- the smallest i64 divided by -1 would trap
        else
            v <- v / r
        end
    end
    return v
end

-- expr = term { ("+" | "-") term }
proc calc_expr(c: @Calc) -> i64 in any
    var v = calc_term(c)
    while not c.failed and (c.tok == CALC_PLUS or c.tok == CALC_MINUS) do
        op = c.tok
        calc_next(c)
        r = calc_term(c)
        if op == CALC_PLUS then
            v <- v + r
        else
            v <- v - r
        end
    end
    return v
end

-- Evaluates the n bytes at src; true with the result in c.value, false with the reason in c.error.
proc calc_eval(c: @Calc, src: @u8, n: u64) -> bool in any
    c.src <- src
    c.len <- n
    c.pos <- 0
    c.value <- 0
    c.failed <- false
    c.error <- "no error"
    calc_next(c)
    v = calc_expr(c)
    if c.tok != CALC_END then calc_fail(c, "unexpected input") end
    if c.failed then return false end
    c.value <- v
    return true
end
```

Stellen, die man langsam lesen sollte:

- `calc_next` hält den Cursor in `c.pos` und den Beginn des aktuellen Tokens in
  `c.start`. Eine Zahl wird Ziffer für Ziffer gelesen:
  `n <- n * 10 + (c.src[c.pos] - '0') as i64`.
- `calc_factor` entscheidet anhand des aktuellen Tokens und verbraucht es mit
  `calc_next`, bevor es rekursiv aufruft. `return -calc_factor(c)` ist das
  unäre Minus, angewandt auf einen Aufruf.
- Die Schleifen in `calc_term` und `calc_expr` merken sich den Operator in
  `op`, bevor sie den rechten Operanden lesen, weil `calc_next` `c.tok`
  überschreibt.
- `calc_eval` setzt den Record zurück, liest das erste Token, wertet ein
  `expr` aus und verlangt, dass die Eingabe aufgebraucht ist; `"1 2"` endet
  nach `1` und wird zu `unexpected input`.
- `c.error` ist ein Feld vom Typ `str`. Ein `str`-Wert ist nur ein Zeiger auf
  ein Literal in schreibgeschützten Daten, sodass es billig und sicher ist,
  einen in einem Record abzulegen.

## Den Tokenizer allein ausführen

Ein Programm, das das Modul nur verwendet, um Token zu zählen:

```
-- Lesson 11: runs only the tokenizer of the calculator module and counts the tokens (result: 9).
use "11-calc.tmxl"

proc kmain(u: u64) -> u64 in boot
    e = "2 + 3 * (4 - 1)"
    var c: Calc
    c.src <- &e.bytes[0]
    c.len <- e.len
    var count: u64 = 0
    calc_next(&c)
    while c.tok != CALC_END do
        if c.tok == CALC_BAD then return 1000 end
        count <- count + 1
        calc_next(&c)
    end
    if c.start != e.len then return 1001 end
    return count
end
```

Die Token sind `2 + 3 * ( 4 - 1 )`, insgesamt neun; am Ende ist `c.start`
die Länge der Eingabe.

## Den Ausdruck auswerten

```
-- Lesson 11: evaluates "2 + 3 * (4 - 1)" with the calculator module (result: 11).
use "11-calc.tmxl"

proc kmain(u: u64) -> u64 in boot
    e = "2 + 3 * (4 - 1)"
    var c: Calc
    if not calc_eval(&c, &e.bytes[0], e.len) then return 1000 end
    return c.value as u64
end
```

Die Aufrufe für `"2 + 3 * (4 - 1)"`, nach Tiefe eingerückt:

```
calc_expr
  calc_term
    calc_factor          number 2
  calc_term              after "+"
    calc_factor          number 3
    calc_factor          after "*": "(" starts a nested expr
      calc_expr
        calc_term
          calc_factor    number 4
        calc_term        after "-"
          calc_factor    number 1
      ->  4 - 1 = 3, then ")" is consumed
  ->  3 * 3 = 9
->  2 + 9 = 11
```

`c.value` ist ein `i64`; `kmain` gibt ihn als `u64` zurück, was für nicht
negative Ergebnisse in Ordnung ist. Ein negativer Wert würde als große Zahl
erscheinen, daher gibt Lektion 12 das Vorzeichen selbst aus.

## Zum Ausprobieren

- Werten Sie in `11-calc-main.tmxl` `"(1 + 2"`, `"1 / 0"` und `"2 $ 3"` aus und
  geben Sie für jede Fehlermeldung eine andere Zahl zurück (vergleichen Sie
  die Bytes von `c.error`, nicht den Zeiger: `==` auf `str` vergleicht
  Adressen).
- Entfernen Sie die Klammerregel aus `calc_factor` und sehen Sie, welche
  Ausdrücke weiterhin funktionieren.
- Rufen Sie in `calc_expr` für beide Operanden `calc_factor` statt
  `calc_term` auf. `"2 + 3"` funktioniert weiterhin, aber `"2 + 3 * 4"`
  scheitert jetzt mit `unexpected input`: Nichts liest das `*` mehr.

## Übungen

**11.1** Fügen Sie den Rest-Operator `%` auf der Ebene von `*` und `/` hinzu,
mit denselben Absicherungen: Ein Divisor 0 ist ein Fehler, und ein Divisor -1
ergibt 0. Schreiben Sie ein vollständiges Programm (das Modul plus ein
`kmain`), das den Wert von `"17 % 5 + 1"` zurückgibt. Erwartetes Ergebnis: 3.

**11.2** Schreiben Sie einen Test für das Taschenrechner-Modul im Stil des
Kernels, in einer Datei, die `"../examples/11-calc.tmxl"` einbindet. Decken Sie
Vorrang, Gruppierung von links, unäres Minus, Leerzeichen, Division in
Richtung null, den größten `i64` und jede Fehlermeldung ab. Erwartetes
Ergebnis: 0.

**11.3** Bringen Sie dem Tokenizer hexadezimale Zahlen bei: `0x` gefolgt von
mindestens einer Hexadezimalziffer in Groß- oder Kleinschreibung. `0x` ohne
Ziffer ist ein ungültiges Token. Schreiben Sie ein vollständiges Programm, das
den Wert von `"0x10 * 2 + 0xf"` zurückgibt. Erwartetes Ergebnis: 47.

Lösungen: [Anhang](appendix-solutions.md#lektion-11).

Siehe auch: [statements.md](../language/statements.md) ·
[types.md](../language/types.md#records) ·
[style.md](../language/style.md)
