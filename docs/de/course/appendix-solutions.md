*Deutsche Fassung von [docs/course/appendix-solutions.md](../../course/appendix-solutions.md); das englische Original ist maßgeblich.*

# Anhang – Lösungen

Jede Übung des Kurses mit einer vollständigen Lösung und einer kurzen
Erklärung. Jede Lösung ist auch eine Datei unter
[`solutions/`](../../course/solutions/), benannt `NN-exercise-M.tmxl`; ihre
erste Zeile endet mit dem erwarteten Ergebnis. Eine Lösung führen Sie so aus:

```
cd seed
cargo run -q --release -- run ../docs/course/solutions/04-exercise-2.tmxl
```

Andere Lösungen sind genauso richtig, wenn sie das erwartete Ergebnis liefern
und die Regeln der Lektion befolgen.

## Lektion 1

### Übung 1.1

```
-- Exercise 1.1: the number of seconds in a day (result: 86400).
proc kmain(u: u64) -> u64 in boot
    return 24 * 60 * 60
end
```

Der Compiler faltet `24 * 60 * 60` zur Konstante 86400; der erzeugte Code ist
derselbe wie bei `return 86400`.

### Übung 1.2

```
-- Exercise 1.2: the number of minutes in a week, as a one-line program (result: 10080).
proc kmain(u: u64) -> u64 in boot return 7 * 24 * 60 end
```

Ein Block darf direkt vor `end` enden, sodass die ganze Prozedur in eine
Zeile passt. In der TamXOs-Shell:
`write week.tmxl proc kmain(u: u64) -> u64 in boot return 7 * 24 * 60 end`,
danach `run week.tmxl`.

### Übung 1.3

```
-- Exercise 1.3: a hexadecimal and a binary literal added (result: 425).
proc kmain(u: u64) -> u64 in boot
    return 0xFF + 0b1010_1010
end
```

`0xFF` ist 255 und `0b1010_1010` ist 170; das `_` gruppiert nur Ziffern.

## Lektion 2

### Übung 2.1

```
-- Exercise 2.1: the digit sum of 4096 with / and % only (result: 19).
proc kmain(u: u64) -> u64 in boot
    n = 4096
    ones = n % 10
    tens = n / 10 % 10
    hundreds = n / 100 % 10
    thousands = n / 1000
    return ones + tens + hundreds + thousands
end
```

`/` und `%` haben denselben Vorrang und gruppieren von links, also ist
`n / 10 % 10` gleich `(n / 10) % 10`: 409 % 10 = 9.

### Übung 2.2

```
-- Exercise 2.2: swapping two variables with xor and without a third variable (result: 83).
proc kmain(u: u64) -> u64 in boot
    var a: u64 = 3
    var b: u64 = 8
    a <- a xor b
    b <- a xor b
    a <- a xor b
    return a * 10 + b
end
```

Nach der ersten Zeile hält `a` den Wert `3 xor 8`; ein Xor davon mit `b` ergibt
das alte `a`, und ein weiteres Xor ergibt das alte `b`. Das Exklusiv-Oder ist
das Schlüsselwort `xor`; `^` wäre eine Dereferenzierung.

### Übung 2.3

```
-- Exercise 2.3: wrapping at 8 and 16 bits (result: 65539).
proc kmain(u: u64) -> u64 in boot
    var x: u8 = 250
    x <- x + 10                   -- 260 - 256 = 4
    var y: u16 = 0
    y <- y - 1                    -- wraps to 65535
    return x as u64 + y as u64
end
```

250 + 10 = 260 passt nicht in 8 Bit und läuft auf 4 um; 0 - 1 läuft auf das
größte `u16` um, 65535. Beide werden mit `as u64` erweitert, bevor sie
addiert werden.

## Lektion 3

### Übung 3.1

```
-- Exercise 3.1: a procedure that calls another one (result: 91).
proc cube(x: u64) -> u64 in any
    return x * x * x
end

proc sum_of_cubes(a: u64, b: u64) -> u64 in any
    return cube(a) + cube(b)
end

proc kmain(u: u64) -> u64 in boot
    return sum_of_cubes(3, 4)
end
```

27 + 64 = 91. `kmain` darf die `in any`-Prozeduren aufrufen, weil Boot-Code
`boot`- und `any`-Code aufrufen darf.

### Übung 3.2

Die Meldung lautet `cannot call 'double' (context boot) from context any`:
`quadruple` hat keine `in`-Klausel, ist also `in any`, und `in any`-Code darf
nur `in any`-Code aufrufen. Die kleinste Korrektur ist, `double` zu einer
`in any`-Prozedur zu machen:

```
-- Exercise 3.2: the context error fixed by making double an in any procedure (result: 20).
proc double(x: u64) -> u64 in any
    return x * 2
end

proc quadruple(x: u64) -> u64
    return double(double(x))
end

proc kmain(u: u64) -> u64 in boot
    return quadruple(5)
end
```

`quadruple` zu einer `in boot`-Prozedur zu machen, würde ebenfalls
übersetzt, beschränkte `quadruple` aber ohne Grund auf Start-up-Code.

### Übung 3.3

```
-- Exercise 3.3: an account balance in a static changed by procedures without a result (result: 125).
static balance : u64

proc deposit(amount: u64) in any
    balance <- balance + amount
end

proc withdraw(amount: u64) in any
    balance <- balance - amount
end

proc kmain(u: u64) -> u64 in boot
    deposit(100)
    deposit(50)
    withdraw(30)
    deposit(5)
    return balance
end
```

100 + 50 - 30 + 5 = 125. Mehr abzuheben, als der Kontostand hergibt, würde zu
einer riesigen Zahl umlaufen; ein echtes Konto würde zuerst prüfen und ein
`bool` zurückgeben (Lektion 4).

## Lektion 4

### Übung 4.1

```
-- Exercise 4.1: the factorial of 10, once with a for loop and once recursively (result: 3628800).
proc fact_loop(n: u64) -> u64 in any
    var f: u64 = 1
    for i in 2 .. n + 1 do
        f <- f * i
    end
    return f
end

proc fact_rec(n: u64) -> u64 in any
    if n < 2 then return 1 end
    return n * fact_rec(n - 1)
end

proc kmain(u: u64) -> u64 in boot
    a = fact_loop(10)
    if a != fact_rec(10) then return 1 end
    return a
end
```

Der Bereich `2 .. n + 1` schließt `n` ein, weil Bereiche halboffen sind. Die
Rekursion endet bei `n < 2`, was auch 0! = 1 abdeckt.

### Übung 4.2

```
-- Exercise 4.2: the number of Collatz steps from 27 down to 1 (result: 111).
proc collatz_steps(start: u64) -> u64 in any
    var n = start
    var steps: u64 = 0
    loop
        if n == 1 then break end
        if n % 2 == 0 then
            n <- n / 2
        else
            n <- 3 * n + 1
        end
        steps <- steps + 1
    end
    return steps
end

proc kmain(u: u64) -> u64 in boot
    return collatz_steps(27)
end
```

`n` ist eine Kopie des Parameters, weil Parameter sich nicht ändern lassen.
Das `break` kommt zuerst, sodass ein Startwert 1 null Schritte braucht.

### Übung 4.3

```
-- Exercise 4.3: the 100th prime number (result: 541).
proc is_prime(n: u64) -> bool in any
    if n < 2 then return false end
    var d: u64 = 2
    while d * d <= n do
        if n % d == 0 then return false end
        d <- d + 1
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    var found: u64 = 0
    var n: u64 = 1
    loop
        n <- n + 1
        if not is_prime(n) then continue end
        found <- found + 1
        if found == 100 then break end
    end
    return n
end
```

`continue` überspringt das Zählen für Zahlen, die keine Primzahlen sind;
`break` verlässt die Schleife bei der 100. Primzahl, und `n` hält sie noch.

## Lektion 5

### Übung 5.1

```
-- Exercise 5.1: how often a word occurs in a text, overlaps included (result: 4).
proc count_occurrences(hay: str, needle: str) -> u64 in any
    if needle.len == 0 or needle.len > hay.len then return 0 end
    var n: u64 = 0
    for pos in 0 .. hay.len - needle.len + 1 do
        var same = true
        for i in 0 .. needle.len do
            if hay.bytes[pos + i] != needle.bytes[i] then
                same <- false
                break
            end
        end
        if same then n <- n + 1 end
    end
    return n
end

proc kmain(u: u64) -> u64 in boot
    if count_occurrences("abababa", "aba") != 3 then return 1000 end
    return count_occurrences("the theory of the thermos", "the")
end
```

Die äußere Schleife probiert jede Startposition, die noch Platz für die Nadel
lässt; die innere Schleife vergleicht Byte für Byte und hält beim ersten
Unterschied an. „the theory of the thermos“ enthält „the“ an den Positionen 0,
4, 14 und 18.

### Übung 5.2

```
-- Exercise 5.2: palindromes among five words (result: 3).
proc is_palindrome(s: str) -> bool in any
    if s.len < 2 then return true end
    var i: u64 = 0
    var j = s.len - 1
    while i < j do
        if s.bytes[i] != s.bytes[j] then return false end
        i <- i + 1
        j <- j - 1
    end
    return true
end

proc count(s: str) -> u64 in any
    if is_palindrome(s) then return 1 end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    return count("level") + count("kayak") + count("tamxos") + count("noon") + count("abca")
end
```

`j` beginnt beim letzten Byte, daher werden die leere und die
Ein-Byte-Zeichenfolge zuerst behandelt (`s.len - 1` würde für die leere
Zeichenfolge umlaufen). „level“, „kayak“ und „noon“ sind Palindrome.

### Übung 5.3

```
-- Exercise 5.3: parsing hexadecimal digits in upper and lower case (result: 755).
const HEX_BAD: u64 = 0xFFFFFFFFFFFFFFFF

-- Value of one hex digit, or HEX_BAD.
proc hex_digit(c: u8) -> u64 in any
    if c >= '0' and c <= '9' then return (c - '0') as u64 end
    if c >= 'a' and c <= 'f' then return (c - 'a') as u64 + 10 end
    if c >= 'A' and c <= 'F' then return (c - 'A') as u64 + 10 end
    return HEX_BAD
end

-- Value of the hex digits of s, or HEX_BAD when one is not a digit.
proc parse_hex(s: str) -> u64 in any
    var v: u64 = 0
    for i in 0 .. s.len do
        d = hex_digit(s.bytes[i])
        if d == HEX_BAD then return HEX_BAD end
        v <- v * 16 + d
    end
    return v
end

proc kmain(u: u64) -> u64 in boot
    if parse_hex("12g") != HEX_BAD then return 1000 end
    return parse_hex("1F4") + parse_hex("ff")
end
```

`(c - 'a') as u64 + 10` subtrahiert in `u8` und erweitert dann: `'f'` ergibt
15. 0x1F4 ist 500 und 0xff ist 255.

## Lektion 6

### Übung 6.1

```
-- Exercise 6.1: a time of day in a record, advanced by a number of seconds through a pointer (result: 15).
const DAY: u64 = 86400

record Time
    h : u8
    m : u8
    s : u8
end

static now : Time

proc time_seconds(t: @Time) -> u64 in any
    return t.h as u64 * 3600 + t.m as u64 * 60 + t.s as u64
end

-- Adds secs to t and wraps around midnight.
proc time_add(t: @Time, secs: u64) in any
    total = (time_seconds(t) + secs) % DAY
    t.h <- (total / 3600) as u8
    t.m <- (total / 60 % 60) as u8
    t.s <- (total % 60) as u8
end

proc kmain(u: u64) -> u64 in boot
    now.h <- 23
    now.m <- 59
    now.s <- 30
    time_add(&now, 45)
    if now.h != 0 or now.m != 0 then return 1000 end
    return time_seconds(&now)
end
```

23:59:30 sind 86370 Sekunden; mit 45 Sekunden dazu sind es 86415, und modulo
einem Tag sind das 15 Sekunden nach Mitternacht. Die Felder sind `u8`,
daher kommen die Umwandlungen nach `u64` vor jeder Arithmetik, und zurück nach
`u8` erst, wenn die Werte nachweislich passen.

### Übung 6.2

```
-- Exercise 6.2: the smallest and the largest of three values through two out-parameters (result: 4207).
proc min_max3(a: u64, b: u64, c: u64, lo: @u64, hi: @u64) in any
    var small = a
    var big = a
    if b < small then small <- b end
    if c < small then small <- c end
    if b > big then big <- b end
    if c > big then big <- c end
    lo^ <- small
    hi^ <- big
end

proc kmain(u: u64) -> u64 in boot
    var lo: u64 = 0
    var hi: u64 = 0
    min_max3(42, 7, 19, &lo, &hi)
    return hi * 100 + lo
end
```

`&lo` und `&hi` sind `frame@u64`-Zeiger auf die lokalen Variablen von `kmain`;
sie an `@u64`-Parameter zu übergeben ist erlaubt, weil `min_max3` sie nur
verwendet, solange `kmain` auf die Prozedur wartet.

### Übung 6.3

```
-- Exercise 6.3: a linked list of static nodes, walked until the null pointer (result: 63).
record Node
    value : u64
    next  : @Node
end

static n1 : Node
static n2 : Node
static n3 : Node

proc kmain(u: u64) -> u64 in boot
    n1.value <- 10
    n2.value <- 20
    n3.value <- 30
    n1.next <- &n2                -- addresses of statics may be stored anywhere
    n2.next <- &n3
    var sum: u64 = 0
    var length: u64 = 0
    var p = &n1
    while p != 0 do
        sum <- sum + p.value
        length <- length + 1
        p <- p.next
    end
    return sum + length
end
```

`&n2` ist die Adresse eines Statics und damit ein gewöhnliches `@Node`, das
in einem Feld abgelegt werden darf. Die Adresse einer lokalen Variable könnte
dort nicht abgelegt werden. `n3.next` wurde nie gesetzt, ist also der
Null-Zeiger, der den Durchlauf beendet.

## Lektion 7

### Übung 7.1

```
-- Exercise 7.1: reversing an array in place (result: 54321).
static a : [u64; 5] = [1, 2, 3, 4, 5]

proc reverse(p: @u64, n: u64) in any
    if n < 2 then return end
    var i: u64 = 0
    var j = n - 1
    while i < j do
        t = p[i]
        p[i] <- p[j]
        p[j] <- t
        i <- i + 1
        j <- j - 1
    end
end

proc kmain(u: u64) -> u64 in boot
    reverse(&a[0], 5)
    var digits: u64 = 0
    for i in 0 .. 5 do
        digits <- digits * 10 + a[i]
    end
    return digits
end
```

Zwei Positionen wandern aufeinander zu und tauschen; die Schleife endet, wenn
sie sich treffen. Die Absicherung `n < 2` verhindert, dass `n - 1` bei einem
leeren Array umläuft.

### Übung 7.2

```
-- Exercise 7.2: insertion sort of eight values (result: 12346789).
static a : [u64; 8] = [9, 4, 7, 1, 8, 2, 6, 3]

proc insertion_sort(p: @u64, n: u64) in any
    for i in 1 .. n do
        v = p[i]
        var j = i
        while j > 0 and p[j - 1] > v do
            p[j] <- p[j - 1]
            j <- j - 1
        end
        p[j] <- v
    end
end

proc kmain(u: u64) -> u64 in boot
    insertion_sort(&a[0], 8)
    var digits: u64 = 0
    for i in 0 .. 8 do
        digits <- digits * 10 + a[i]
    end
    return digits
end
```

Jede Runde nimmt `p[i]` und schiebt größere Elemente des sortierten Teils um
eine Stelle nach rechts, bis die Lücke dort ist, wo `v` hingehört.
`j > 0 and p[j - 1] > v` verlässt sich darauf, dass `and` seine rechte Seite
nicht auswertet, wenn `j` gleich 0 ist.

### Übung 7.3

```
-- Exercise 7.3: balanced brackets checked with a stack of open brackets (result: 2).
const STACK_MAX: u64 = 64

record Stack
    items : [u8; 64]
    count : u64
end

static st : Stack

proc closer_of(c: u8) -> u8 in any
    if c == '(' then return ')' end
    if c == '[' then return ']' end
    return '}'
end

-- True when every bracket in s is closed by the matching bracket in the right order.
proc balanced(s: str) -> bool in any
    st.count <- 0
    for i in 0 .. s.len do
        c = s.bytes[i]
        if c == '(' or c == '[' or c == '{' then
            if st.count == STACK_MAX then return false end
            st.items[st.count] <- closer_of(c)
            st.count <- st.count + 1
        elif c == ')' or c == ']' or c == '}' then
            if st.count == 0 then return false end
            st.count <- st.count - 1
            if st.items[st.count] != c then return false end
        end
    end
    return st.count == 0
end

proc one(b: bool) -> u64 in any
    return b as u64
end

proc kmain(u: u64) -> u64 in boot
    return one(balanced("(a[b]{c})")) + one(balanced("([)]")) + one(balanced("((")) + one(balanced(""))
end
```

Der Stack speichert die schließende Klammer, die als Nächstes erwartet wird,
sodass eine schließende Klammer nur mit dem obersten Element verglichen werden
muss. `"([)]"` scheitert bei `)` (oben liegt `]`), `"(("` lässt zwei Einträge
übrig, und die leere Zeichenfolge ist ausgewogen.

## Lektion 8

### Übung 8.1

```
-- Exercise 8.1: the size of a record with align, alone and in an array (result: 120).
record Entry
    kind : u8            -- offset 0
    id   : u32           -- offset 1
    align 4
    size : u16           -- offset 8
    name : [u8; 3]       -- offset 10
    align 8
    next : u64           -- offset 16; size 24
end

proc kmain(u: u64) -> u64 in boot
    return sizeof(Entry) + sizeof([Entry; 4])
end
```

`kind` belegt 1 Byte und `id` 4 (Offsets 0 und 1). `align 4` verschiebt
`size` auf 8, `name` folgt bei 10 und endet bei 13, `align 8` verschiebt
`next` auf 16, und der Record endet bei 24. Vier davon sind 96 Bytes.

### Übung 8.2

```
-- Exercise 8.2: an IPv4 address in a u32be field and its bytes in memory (result: 391).
record Ipv4Addr
    addr : u32be
end

static host : Ipv4Addr

proc kmain(u: u64) -> u64 in boot
    host.addr <- 0xC0A800C7                -- 192.168.0.199
    b = trust @u8 &host                    -- the bytes of the record
    if host.addr != 0xC0A800C7 then return 1000 end
    return b[0] as u64 + b[3] as u64
end
```

Ein `u32be`-Feld legt sein höherwertiges Byte zuerst ab, die Bytes sind also
C0 A8 00 C7: 192 + 199 = 391. Das Lesen von `host.addr` vertauscht sie
zurück zu 0xC0A800C7.

### Übung 8.3

```
-- Exercise 8.3: big-endian reads and writes by hand, checked against a u32be field (result: 65538).
record Word
    v : u32be
end

static bytes : [u8; 4] = [0x00, 0x01, 0x00, 0x02]
static out : [u8; 4]

proc read_be32(p: @u8) -> u32 in any
    return p[0] as u32 << 24 | p[1] as u32 << 16 | p[2] as u32 << 8 | p[3] as u32
end

proc write_be32(p: @u8, v: u32) in any
    p[0] <- (v >> 24) as u8
    p[1] <- (v >> 16) as u8
    p[2] <- (v >> 8) as u8
    p[3] <- v as u8
end

proc kmain(u: u64) -> u64 in boot
    v = read_be32(&bytes[0])
    w = trust @Word &bytes[0]
    if w.v != v then return 1 end
    write_be32(&out[0], 0x11223344)
    if out[0] != 0x11 or out[3] != 0x44 then return 2 end
    o = trust @Word &out[0]
    if o.v != 0x11223344 then return 3 end
    return v as u64
end
```

`as` bindet stärker als `<<`, und `<<` stärker als `|`, daher braucht
`read_be32` keine Klammern. Die Bytes 00 01 00 02 sind 0x00010002 = 65538.

## Lektion 9

### Übung 9.1

```
-- Exercise 9.1: counting the values that satisfy a predicate passed as a procedure value (result: 33).
static values : [u64; 6] = [3, 12, 7, 20, 8, 15]

proc is_even(v: u64) -> bool in any
    return v % 2 == 0
end

proc is_big(v: u64) -> bool in any
    return v > 10
end

proc count_if(a: @u64, n: u64, pred: proc(u64) -> bool) -> u64 in any
    var c: u64 = 0
    for i in 0 .. n do
        if pred(a[i]) then c <- c + 1 end
    end
    return c
end

proc kmain(u: u64) -> u64 in boot
    return count_if(&values[0], 6, is_even) * 10 + count_if(&values[0], 6, is_big)
end
```

Gerade: 12, 20, 8. Größer als 10: 12, 20, 15. Beide Prädikate sind `in any`
und passen damit zum Parametertyp `proc(u64) -> bool`.

### Übung 9.2

```
-- Exercise 9.2: a table of procedure values filled at run time and driven by opcodes (result: 16).
const OP_ADD: u64 = 0
const OP_SUB: u64 = 1
const OP_MUL: u64 = 2
const OP_DIV: u64 = 3

static ops : [proc(u64, u64) -> u64; 4]
static program : [u64; 4] = [OP_ADD, OP_MUL, OP_SUB, OP_DIV]
static operands : [u64; 4] = [5, 3, 4, 2]

proc op_add(a: u64, b: u64) -> u64 in any
    return a + b
end

proc op_sub(a: u64, b: u64) -> u64 in any
    return a - b
end

proc op_mul(a: u64, b: u64) -> u64 in any
    return a * b
end

proc op_div(a: u64, b: u64) -> u64 in any
    return a / b
end

proc kmain(u: u64) -> u64 in boot
    ops[OP_ADD] <- op_add
    ops[OP_SUB] <- op_sub
    ops[OP_MUL] <- op_mul
    ops[OP_DIV] <- op_div
    var acc: u64 = 7
    for i in 0 .. 4 do
        f = ops[program[i]]
        acc <- f(acc, operands[i])
    end
    return acc
end
```

Ein Array aus Prozeduren kann keinen Initialisierer haben (nur Ganzzahl-Arrays
können das), daher füllt `kmain` es zur Laufzeit. Die Opcodes sind
Konstanten, die im Ganzzahl-Initialisierer von `program` vorkommen dürfen. Die
Schritte ergeben 7 + 5 = 12, 12 × 3 = 36, 36 - 4 = 32 und 32 / 2 = 16.

### Übung 9.3

```
-- Exercise 9.3: a clock hook replaced by a fake clock in a test (result: 0).

-- Module side: the time source is a hook; the default clock never advances.
static clock_now : proc() -> u64 = clock_now_unset

proc clock_now_unset() -> u64 in any
    return 0
end

-- True when at least limit ticks have passed since start.
proc timeout_expired(start: u64, limit: u64) -> bool in any
    return clock_now() - start >= limit
end

-- Test side: the fake clock returns whatever the test put into fake_time.
static fake_time : u64

proc fake_now() -> u64 in any
    return fake_time
end

proc kmain(u: u64) -> u64 in boot
    -- 1: with the default clock nothing ever expires after start 0 and limit 5.
    if timeout_expired(0, 5) then return 1 end
    clock_now <- fake_now
    fake_time <- 100
    start = clock_now()
    -- 2: no time passed.
    if timeout_expired(start, 10) then return 2 end
    -- 3: one tick short.
    fake_time <- 109
    if timeout_expired(start, 10) then return 3 end
    -- 4: exactly at the limit.
    fake_time <- 110
    if not timeout_expired(start, 10) then return 4 end
    return 0
end
```

Die Modulseite weiß nie, welche Uhr sie verwendet. Prüfung 1 läuft gegen den
Standardwert; nach `clock_now <- fake_now` verschiebt der Test die Zeit,
indem er `fake_time` schreibt. Prüfung 3 und Prüfung 4 liegen auf beiden
Seiten der Grenze, wo Off-by-one-Fehler zu Hause sind.

## Lektion 10

### Übung 10.1

```
-- Exercise 10.1: a host test of wc_longest from the example module in the other directory (result: 0).
use "../examples/10-wordcount.tmxl"

proc longest(s: str) -> u64 in any
    return wc_longest(&s.bytes[0], s.len)
end

proc kmain(u: u64) -> u64 in boot
    -- 1: no words, no length.
    if longest("") != 0 or longest("  \t ") != 0 then return 1 end
    -- 2: a single word is its own longest word.
    if longest("kernel") != 6 then return 2 end
    -- 3: the longest word may come first, in the middle or last.
    if longest("seven is odd") != 5 then return 3 end
    if longest("a long b") != 4 then return 3 end
    if longest("x yy zzz") != 3 then return 3 end
    -- 4: every separator ends a word.
    if longest("ab\tcd\nef\rgh ij") != 2 then return 4 end
    return 0
end
```

Der Test liegt in `solutions/` und erreicht das Modul über einen relativen
Pfad. Jeder Schritt erhält eine eigene Nummer, sodass ein Fehlschlag auf eine
Situation zeigt, nicht auf eine Zeile.

### Übung 10.2

Prüfung 3 schlägt fehl, weil die zweite Absicherung `lo` statt `hi`
zurückgibt. Die Korrektur ist ein Wort:

```
-- Exercise 10.2: the clamp bug fixed; every check of the test passes (result: 0).

-- Limits v to the range lo to hi.
proc clamp(v: u64, lo: u64, hi: u64) -> u64 in any
    if v < lo then return lo end
    if v > hi then return hi end
    return v
end

proc kmain(u: u64) -> u64 in boot
    -- 1: a value inside the range stays.
    if clamp(5, 1, 10) != 5 then return 1 end
    -- 2: a value below the range becomes lo.
    if clamp(0, 1, 10) != 1 then return 2 end
    -- 3: a value above the range becomes hi.
    if clamp(99, 1, 10) != 10 then return 3 end
    -- 4: the bounds themselves stay.
    if clamp(1, 1, 10) != 1 or clamp(10, 1, 10) != 10 then return 4 end
    return 0
end
```

### Übung 10.3

Das Modul:

```
-- Bit utilities: counting set bits and reversing the bit order of a byte.

-- Number of bits set in v.
proc bits_count(v: u64) -> u64 in any
    var n: u64 = 0
    var x = v
    while x != 0 do
        x <- x & (x - 1)
        n <- n + 1
    end
    return n
end

-- The eight bits of b in reverse order.
proc bits_reverse8(b: u8) -> u8 in any
    var r: u8 = 0
    for i in 0 .. 8 do
        if (b >> i) & 1 != 0 then
            r <- r | (1 << (7 - i)) as u8
        end
    end
    return r
end
```

Der Test:

```
-- Exercise 10.3: host test of the bit utilities module 10-bits.tmxl (result: 0).
use "10-bits.tmxl"

proc kmain(u: u64) -> u64 in boot
    -- 1: zero has no bits set, all ones has 64.
    if bits_count(0) != 0 or bits_count(0xFFFFFFFFFFFFFFFF) != 64 then return 1 end
    -- 2: single bits at both ends and a mixed pattern.
    if bits_count(1) != 1 or bits_count(1 << 63) != 1 or bits_count(0xF0F0) != 8 then return 2 end
    -- 3: reversing moves the low bit to the top and keeps symmetric patterns.
    if bits_reverse8(1) != 0x80 or bits_reverse8(0x81) != 0x81 then return 3 end
    -- 4: an asymmetric pattern, and reversing twice gives the start value.
    if bits_reverse8(0b0000_0110) != 0b0110_0000 then return 4 end
    if bits_reverse8(bits_reverse8(0x3A)) != 0x3A then return 4 end
    return 0
end
```

`x & (x - 1)` löscht das niedrigste gesetzte Bit, sodass die Schleife in
`bits_count` einmal pro gesetztem Bit läuft. In `bits_reverse8` ist
`(b >> i) & 1 != 0` gleich `((b >> i) & 1) != 0`, weil `&` stärker bindet als
`!=`. Prüfen Sie das Modul allein mit
`tamxlc check ../docs/course/solutions/10-bits.tmxl`.

## Lektion 11

### Übung 11.1

Drei Änderungen am Modul aus Lektion 11: eine Token-Art, ein Zweig im
Tokenizer und ein dritter Operator auf der Ebene von `*` und `/`.

```
const CALC_PERCENT: u64 = 9
```

```
    elif ch == '%' then
        c.tok <- CALC_PERCENT
```

```
    while not c.failed and (c.tok == CALC_STAR or c.tok == CALC_SLASH or c.tok == CALC_PERCENT) do
        op = c.tok
        calc_next(c)
        r = calc_factor(c)
        if op == CALC_STAR then
            v <- v * r
        elif r == 0 then
            calc_fail(c, "division by zero")
        elif r == -1 then
            -- The smallest i64 divided by -1 would trap; the quotient is -v and the remainder 0.
            if op == CALC_SLASH then v <- -v else v <- 0 end
        elif op == CALC_SLASH then
            v <- v / r
        else
            v <- v % r
        end
    end
```

`%` auf `i64` hat ein Vorzeichen: -7 % 2 ist -1. 17 % 5 + 1 = 3. Das
vollständige Programm:

<details>
<summary>solutions/11-exercise-1.tmxl</summary>

```
-- Exercise 11.1: the calculator with the remainder operator % (result: 3).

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
const CALC_PERCENT: u64 = 9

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
    elif ch == '%' then
        c.tok <- CALC_PERCENT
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

-- term = factor { ("*" | "/" | "%") factor }
proc calc_term(c: @Calc) -> i64 in any
    var v = calc_factor(c)
    while not c.failed and (c.tok == CALC_STAR or c.tok == CALC_SLASH or c.tok == CALC_PERCENT) do
        op = c.tok
        calc_next(c)
        r = calc_factor(c)
        if op == CALC_STAR then
            v <- v * r
        elif r == 0 then
            calc_fail(c, "division by zero")
        elif r == -1 then
            -- The smallest i64 divided by -1 would trap; the quotient is -v and the remainder 0.
            if op == CALC_SLASH then v <- -v else v <- 0 end
        elif op == CALC_SLASH then
            v <- v / r
        else
            v <- v % r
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

-- Evaluates a str with the calculator; the sentinel 1000000 stands for an error.
proc calc_str(e: str) -> i64 in any
    var c: Calc
    if not calc_eval(&c, &e.bytes[0], e.len) then return 1000000 end
    return c.value
end

proc kmain(u: u64) -> u64 in boot
    if calc_str("17 % 5") != 2 or calc_str("2 * 7 % 4") != 2 then return 1000 end
    if calc_str("-7 % 2") != -1 or calc_str("5 % 0") != 1000000 then return 1001 end
    return calc_str("17 % 5 + 1") as u64
end
```

</details>

### Übung 11.2

```
-- Exercise 11.2: host test of the calculator module, values and error messages (result: 0).
use "../examples/11-calc.tmxl"

static calc : Calc

-- True when a and b hold the same bytes; == on str compares addresses only.
proc same_text(a: str, b: str) -> bool in any
    if a.len != b.len then return false end
    for i in 0 .. a.len do
        if a.bytes[i] != b.bytes[i] then return false end
    end
    return true
end

proc gives(e: str, want: i64) -> bool in any
    return calc_eval(&calc, &e.bytes[0], e.len) and calc.value == want
end

proc fails(e: str, msg: str) -> bool in any
    return not calc_eval(&calc, &e.bytes[0], e.len) and same_text(calc.error, msg)
end

proc kmain(u: u64) -> u64 in boot
    -- 1: the lesson's expression.
    if not gives("2 + 3 * (4 - 1)", 11) then return 1 end
    -- 2: * and / bind tighter than + and -.
    if not gives("2 * 3 + 4", 10) or not gives("2 + 3 * 4", 14) then return 2 end
    -- 3: operators of one level group from the left.
    if not gives("10 - 4 - 3", 3) or not gives("100 / 10 / 5", 2) then return 3 end
    -- 4: unary minus and negative results.
    if not gives("-5 + 2", -3) or not gives("-(2 - 7)", 5) or not gives("--4", 4) then return 4 end
    -- 5: spaces are optional and may surround everything.
    if not gives("  42  ", 42) or not gives("1+2*3", 7) then return 5 end
    -- 6: division truncates toward zero.
    if not gives("-7 / 2", -3) or not gives("7 / -2", -3) then return 6 end
    -- 7: the largest i64 is read exactly.
    if not gives("9223372036854775807", 9223372036854775807) then return 7 end
    -- 8: each error names its cause.
    if not fails("", "expected a number") or not fails("1 +", "expected a number") then return 8 end
    if not fails("(1 + 2", "missing )") or not fails("1 / 0", "division by zero") then return 8 end
    if not fails("$", "unexpected character") or not fails("1 2", "unexpected input") then return 8 end
    -- 9: two literals with the same text are different str values.
    if "abc" == "abc" then return 9 end
    return 0
end
```

`same_text` vergleicht Bytes, denn `c.error == "missing )"` würde zwei Zeiger
auf zwei verschiedene Literale vergleichen und wäre immer falsch – Prüfung 9
zeigt genau das. Der Record `Calc` ist hier ein Static, sodass die Helfer ihn
teilen können, ohne ihn weiterzureichen.

### Übung 11.3

Ein Helfer und ein Tokenizer-Zweig vor dem dezimalen:

```
-- Value of a hex digit, 16 for any other byte.
proc calc_hex_value(c: u8) -> u64 in any
    if c >= '0' and c <= '9' then return (c - '0') as u64 end
    if c >= 'a' and c <= 'f' then return (c - 'a') as u64 + 10 end
    if c >= 'A' and c <= 'F' then return (c - 'A') as u64 + 10 end
    return 16
end
```

```
    if ch == '0' and c.pos < c.len and c.src[c.pos] == 'x' then
        c.pos <- c.pos + 1
        var h: i64 = 0
        var digits: u64 = 0
        while c.pos < c.len and calc_hex_value(c.src[c.pos]) < 16 do
            h <- h * 16 + calc_hex_value(c.src[c.pos]) as i64
            c.pos <- c.pos + 1
            digits <- digits + 1
        end
        if digits == 0 then
            c.tok <- CALC_BAD
            return
        end
        c.num <- h
        c.tok <- CALC_NUM
    elif calc_is_digit(ch) then
```

Der Test `c.pos < c.len` kommt vor dem Lesen von `c.src[c.pos]`, und `and`
bricht früh ab, sodass der Tokenizer nie über die Eingabe hinaus liest. Ein
ungültiges Token lässt `calc_factor` `unexpected character` melden.
0x10 × 2 + 0xf = 47. Das vollständige Programm:

<details>
<summary>solutions/11-exercise-3.tmxl</summary>

```
-- Exercise 11.3: the calculator with hexadecimal numbers such as 0x1F (result: 47).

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

-- Value of a hex digit, 16 for any other byte.
proc calc_hex_value(c: u8) -> u64 in any
    if c >= '0' and c <= '9' then return (c - '0') as u64 end
    if c >= 'a' and c <= 'f' then return (c - 'a') as u64 + 10 end
    if c >= 'A' and c <= 'F' then return (c - 'A') as u64 + 10 end
    return 16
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
    if ch == '0' and c.pos < c.len and c.src[c.pos] == 'x' then
        c.pos <- c.pos + 1
        var h: i64 = 0
        var digits: u64 = 0
        while c.pos < c.len and calc_hex_value(c.src[c.pos]) < 16 do
            h <- h * 16 + calc_hex_value(c.src[c.pos]) as i64
            c.pos <- c.pos + 1
            digits <- digits + 1
        end
        if digits == 0 then
            c.tok <- CALC_BAD
            return
        end
        c.num <- h
        c.tok <- CALC_NUM
    elif calc_is_digit(ch) then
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

-- Evaluates a str with the calculator; the sentinel 1000000 stands for an error.
proc calc_str(e: str) -> i64 in any
    var c: Calc
    if not calc_eval(&c, &e.bytes[0], e.len) then return 1000000 end
    return c.value
end

proc kmain(u: u64) -> u64 in boot
    if calc_str("0xFF - 255") != 0 or calc_str("0x7fffffffffffffff") != 9223372036854775807 then return 1000 end
    if calc_str("0x") != 1000000 or calc_str("0xg") != 1000000 or calc_str("0 x1") != 1000000 then return 1001 end
    if calc_str("10") != 10 or calc_str("0") != 0 then return 1002 end
    return calc_str("0x10 * 2 + 0xf") as u64
end
```

</details>

## Lektion 12

Beide Lösungen testen einen neuen Befehl gegen die echte `kernel/shell.tmxl`,
bevor er in den Kernel kommt. Sie übersetzen die ganze Shell, brauchen also
einen Moment länger als die anderen Dateien. Sobald eine Prozedur nach
`kernel/shell.tmxl` verschoben wurde, entfernen Sie sie aus der Testdatei (sonst
ist der Name doppelt definiert) – besser noch, verschieben Sie die Prüfungen
nach `kernel/tests/shell_test.tmxl`.

### Übung 12.1

Der Host-Test:

```
-- Exercise 12.1: a hello command for the kernel shell, tested on a shell instance with a capturing hook (result: 0).
use "../../../kernel/shell.tmxl"
use "../../../kernel/arch/x86/kernel.tmxl"

-- Greets the argument, or the world when there is none.
proc shell_cmd_hello(s: @Shell) in any
    shell_puts(s, "hello, ")
    if s.arg_end > s.arg_start then
        shell_emit(s, &s.line[s.arg_start], s.arg_end - s.arg_start)
    else
        shell_puts(s, "world")
    end
    shell_newline(s)
end

-- Test side: a shell whose output hook appends to a capture buffer.
const HELLO_CAP_MAX: u64 = 256

static hello_cap : [u8; 256]
static hello_cap_len : u64
static hello_shell : Shell

proc hello_cap_write(p: @u8, n: u64) in any
    for i in 0 .. n do
        if hello_cap_len < HELLO_CAP_MAX then
            hello_cap[hello_cap_len] <- p[i]
            hello_cap_len <- hello_cap_len + 1
        end
    end
end

-- The shell keeps its output until shell_flush, so the comparison writes out what it held first.
proc hello_cap_is(s: str) -> bool in any
    shell_flush(&hello_shell)
    if hello_cap_len != s.len then return false end
    for i in 0 .. s.len do
        if hello_cap[i] != s.bytes[i] then return false end
    end
    return true
end

-- Puts text into the line buffer and splits it as the shell does before it picks a command.
proc hello_type(text: str) -> bool in any
    mem.copy(&hello_shell.line[0], &text.bytes[0], text.len)
    hello_shell.len <- text.len
    hello_cap_len <- 0
    return shell_parse(&hello_shell)
end

proc kmain(u: u64) -> u64 in boot
    sh = &hello_shell
    shell_new(sh, hello_cap_write)
    -- 1: without an argument the command greets the world.
    if not hello_type("hello") or not shell_word_is(sh, "hello") then return 1 end
    shell_cmd_hello(sh)
    if not hello_cap_is("hello, world\r\n") then return 1 end
    -- 2: the argument is greeted with the outer spaces trimmed.
    if not hello_type("  hello   Ada  ") then return 2 end
    shell_cmd_hello(sh)
    if not hello_cap_is("hello, Ada\r\n") then return 2 end
    -- 3: inner spaces of the argument stay.
    if not hello_type("hello big  world") then return 3 end
    shell_cmd_hello(sh)
    if not hello_cap_is("hello, big  world\r\n") then return 3 end
    return 0
end
```

`hello_type` tut, was die Shell mit einer fertigen Zeile tut: Es füllt `line`
und `len` und ruft `shell_parse` auf, das `arg_start` und `arg_end` setzt. Die
Namen im Test tragen das Präfix `hello_`, weil die Shell und alles, was sie
verwendet, den globalen Namensraum des Programms teilen. Das Argument geht an
`shell_emit`, das Bytes ab einer Adresse nimmt wie `shell_puts` einen `str`;
`hello_cap_is` ruft zuerst `shell_flush` auf, weil die Shell bis dahin
behält, was ein Befehl ausgibt.

Einbau in den Kernel: Verschieben Sie `shell_cmd_hello` oberhalb von
`proc shell_execute` in `kernel/shell.tmxl` und fügen Sie

```
    elif shell_word_is(s, "hello") then
        shell_cmd_hello(s)
```

zur Kette in `shell_execute` hinzu, sowie
`shell_help_line(s, "hello", "greet the argument or the world")` zu
`shell_cmd_help`. In `kernel/tests/shell_test.tmxl` zählt Schritt 6 jetzt eine
Zeile mehr (44 mit `calc` aus der Lektion), und ein neuer Schritt neben
Schritt 90 der Lektion kann `run_line("hello Ada\r")` gegen `"hello Ada\r\nhello, Ada\r\ntamxos:/# "`
prüfen. Laden Sie dann hoch, `build tamxos.toml`, `install tamxos.img` und
`reboot` wie in den Schritten 5 bis 8.

### Übung 12.2

```
-- Exercise 12.2: a hex command that prints a decimal argument in hexadecimal, tested like 12-exercise-1.tmxl (result: 0).
use "../../../kernel/shell.tmxl"
use "../../../kernel/arch/x86/kernel.tmxl"

-- Prints the decimal argument in hexadecimal without leading zeros, such as 0xff for 255.
proc shell_cmd_hex(s: @Shell) in any
    if shell_need_name(s, "hex <number>") then return end
    var v: u64 = 0
    for i in s.arg_start .. s.arg_end do
        c = s.line[i]
        if c < '0' or c > '9' then
            shell_puts(s, "hex: not a decimal number")
            shell_newline(s)
            return
        end
        v <- v * 10 + (c - '0') as u64
    end
    var digits: u64 = 1
    while digits < 16 and v >> (digits * 4) != 0 do digits <- digits + 1 end
    shell_puts(s, "0x")
    shell_put_hex_bytes(s, v, digits)
    shell_newline(s)
end

-- Test side: a shell whose output hook appends to a capture buffer.
const HEX_CAP_MAX: u64 = 256

static hex_cap : [u8; 256]
static hex_cap_len : u64
static hex_shell : Shell

proc hex_cap_write(p: @u8, n: u64) in any
    for i in 0 .. n do
        if hex_cap_len < HEX_CAP_MAX then
            hex_cap[hex_cap_len] <- p[i]
            hex_cap_len <- hex_cap_len + 1
        end
    end
end

-- The shell keeps its output until shell_flush, so the comparison writes out what it held first.
proc hex_cap_is(s: str) -> bool in any
    shell_flush(&hex_shell)
    if hex_cap_len != s.len then return false end
    for i in 0 .. s.len do
        if hex_cap[i] != s.bytes[i] then return false end
    end
    return true
end

-- Types a whole line, runs the hex command on it and compares the output.
proc hex_gives(line: str, want: str) -> bool in any
    mem.copy(&hex_shell.line[0], &line.bytes[0], line.len)
    hex_shell.len <- line.len
    hex_cap_len <- 0
    if not shell_parse(&hex_shell) or not shell_word_is(&hex_shell, "hex") then return false end
    shell_cmd_hex(&hex_shell)
    return hex_cap_is(want)
end

proc kmain(u: u64) -> u64 in boot
    shell_new(&hex_shell, hex_cap_write)
    -- 1: small values, zero included.
    if not hex_gives("hex 255", "0xff\r\n") or not hex_gives("hex 0", "0x0\r\n") then return 1 end
    -- 2: no leading zeros, and the largest u64.
    if not hex_gives("hex 4096", "0x1000\r\n") then return 2 end
    if not hex_gives("hex 18446744073709551615", "0xffffffffffffffff\r\n") then return 2 end
    -- 3: a byte that is not a digit is reported.
    if not hex_gives("hex 12a", "hex: not a decimal number\r\n") then return 3 end
    -- 4: a missing argument prints the usage line.
    if not hex_gives("hex", "usage: hex <number>\r\n") then return 4 end
    return 0
end
```

Das Argument wird wie `parse_dec` in Lektion 5 geparst, aber jedes Byte wird
zuerst geprüft. `digits` beginnt bei 1, damit 0 als `0x0` ausgegeben wird, und
wächst, solange oberhalb der bisher gezählten Ziffern noch Bits übrig sind;
`v >> (digits * 4) != 0` ist `(v >> (digits * 4)) != 0`.
`shell_put_hex_bytes` schreibt genau so viele Hexadezimalziffern. Der Einbau
ist derselbe wie bei `hello`:

```
    elif shell_word_is(s, "hex") then
        shell_cmd_hex(s)
```

plus eine Hilfezeile und eine weitere Zeile in der Zählung von Schritt 6 von
`shell_test.tmxl`.

## Lektion 13

### Übung 13.1

```
-- Exercise 13.1: an expression tree of unions, evaluated recursively with match (result: 42).
union Expr
    Num : i64                     -- a number
    Add : @Bin                    -- l + r
    Sub : @Bin                    -- l - r
    Mul : @Bin                    -- l * r
    Neg : @Expr                   -- -x
end

-- The two operands of a binary operator, stored in place.
record Bin
    l : Expr
    r : Expr
end

static bins : [Bin; 4]
static inner : Expr
static root : Expr

-- Value of the expression e points to.
proc eval(e: @Expr) -> i64 in any
    match e
    case Num(v) then return v
    case Add(b) then return eval(&b.l) + eval(&b.r)
    case Sub(b) then return eval(&b.l) - eval(&b.r)
    case Mul(b) then return eval(&b.l) * eval(&b.r)
    case Neg(x) then return -eval(x)
    end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    -- (7 + 3) * -(4 - 10) - 18
    bins[0].l <- Expr.Num(7)
    bins[0].r <- Expr.Num(3)
    bins[1].l <- Expr.Num(4)
    bins[1].r <- Expr.Num(10)
    inner <- Expr.Sub(&bins[1])
    bins[2].l <- Expr.Add(&bins[0])
    bins[2].r <- Expr.Neg(&inner)
    bins[3].l <- Expr.Mul(&bins[2])
    bins[3].r <- Expr.Num(18)
    root <- Expr.Sub(&bins[3])
    if eval(&inner) != -6 or sizeof(Bin) != 32 then return 1000 end
    return eval(&root) as u64
end
```

`Expr` nennt `Bin`, bevor es deklariert ist, und sich selbst hinter einem
Zeiger; beides funktioniert, weil die Größe einer Union nie von den Typen
ihrer Payloads abhängt. `Bin` hält zwei `Expr` als Wert, 32 Bytes. `&b.l`
eines `@Bin` ist das `@Expr`, das `eval` nimmt, die Rekursion folgt also dem
Baum: 7 + 3 ist 10, -(4 - 10) ist 6, und 10 * 6 - 18 ist 42. `inner` ist ein
Static, weil `Neg` ein `@Expr` braucht; `&` einer lokalen Variable wäre ein
`frame@Expr`.

### Übung 13.2

```
-- Exercise 13.2: a door lock with the code 4-7-2 as a state machine over a union state (result: 222).
const DOOR_CODE: str = "472"
const DOOR_OPEN_TICKS: u64 = 3

-- The state of the lock; a zeroed Door starts as Locked(0).
union Lock
    Locked : u64                  -- digits of the code typed correctly so far
    Open   : u64                  -- clock ticks until the door locks again
    Alarm                         -- three mistakes; ignores everything from now on
end

record Door
    state    : Lock
    openings : u64
    mistakes : u64
end

static door : Door
static thief : Door

-- Feeds one byte to the lock: a digit is a key press, '.' a clock tick.
proc door_step(d: @Door, c: u8) in any
    match d.state
    case Locked(n) then
        if c >= '0' and c <= '9' then
            if c != DOOR_CODE.bytes[n] then
                d.mistakes <- d.mistakes + 1
                if d.mistakes == 3 then
                    d.state <- Lock.Alarm
                else
                    d.state <- Lock.Locked(0)
                end
            elif n + 1 == DOOR_CODE.len then
                d.state <- Lock.Open(DOOR_OPEN_TICKS)
                d.openings <- d.openings + 1
            else
                d.state <- Lock.Locked(n + 1)
            end
        end
    case Open(t) then
        if c == '.' then
            if t == 1 then
                d.state <- Lock.Locked(0)
            else
                d.state <- Lock.Open(t - 1)
            end
        end
    case Alarm then                 -- the alarm ignores every byte
    end
end

-- Feeds every byte of s to the lock.
proc door_run(d: @Door, s: str) in any
    for i in 0 .. s.len do door_step(d, s.bytes[i]) end
end

-- Ticks until an open door locks again, 0 when it is not open.
proc door_ticks_left(d: @Door) -> u64 in any
    match d.state
    case Open(t) then return t
    else return 0
    end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    door_run(&thief, "123472")
    if not (thief.state is Alarm) or thief.openings != 0 then return 1000 end
    door_run(&door, "472...13472.9")
    return door.openings * 100 + door.mistakes * 10 + door_ticks_left(&door)
end
```

Ein mit Nullen belegtes `Door` ist `Locked(0)` ohne Öffnungen und ohne
Fehler, weshalb `Locked` der erste Fall ist. Jeder Zweig hat den Payload in
seine Bindung kopiert, bevor er `d.state` überschreibt, sodass
`Lock.Locked(n + 1)` auf dem alten Zähler aufbaut. `case Alarm then` hat
einen leeren Block: Den Fall zu nennen hält das `match` ohne `else`
vollständig. `door_ticks_left` verwendet `else`, weil jeder Fall außer `Open`
0 bedeutet. Der Ablauf: `472` öffnet die Tür, drei Ticks schließen sie ab,
`1` und `3` sind zwei Fehler, `472` öffnet sie erneut, ein Tick lässt 2
übrig, und die `9` wird ignoriert: 200 + 20 + 2 = 222. In `"123472"` kommt der
dritte Fehler vor dem Code, und der Alarm ignoriert die `472`.

### Übung 13.3

Die Konstanten und die Felder `tok` und `num` weichen einer Union und einem
Feld:

```
union CalcTok
    End
    Num   : i64
    Plus
    Minus
    Star
    Slash
    Open
    Close
    Bad
end
```

```
    tok    : CalcTok
```

Der Tokenizer schreibt Literale, sodass eine Zahl und ihr Wert zusammen
gespeichert werden:

```
        c.tok <- CalcTok.Num(n)
    elif ch == '+' then
        c.tok <- CalcTok.Plus
```

`calc_factor` wird zu einem `match`:

```
    match c.tok
    case Num(v) then
        calc_next(c)
        return v
    case Minus then
        calc_next(c)
        return -calc_factor(c)
    case Open then
        calc_next(c)
        v = calc_expr(c)
        if not (c.tok is Close) then
            calc_fail(c, "missing )")
            return 0
        end
        calc_next(c)
        return v
    case Bad then
        calc_fail(c, "unexpected character")
        return 0
    else
        calc_fail(c, "expected a number")
        return 0
    end
```

Und die Schleifen prüfen mit `is`:

```
    while not c.failed and (c.tok is Star or c.tok is Slash) do
        star = c.tok is Star
        calc_next(c)
        r = calc_factor(c)
        if star then
            v <- v * r
```

- `case Num(v)` kopiert den Payload, bevor `calc_next` `c.tok`
  überschreibt, sodass `v` erhalten bleibt. Der Zweig `Open` deklariert ein
  eigenes `v`; jeder Zweig ist ein Gültigkeitsbereich.
- `else` sammelt `End`, `Plus`, `Star`, `Slash` und `Close`, die alle
  „expected a number“ bedeuten. Ein später hinzugefügtes Token würde dort
  ebenfalls landen, was für diese Meldung richtig ist.
- Die Schleifen können `op = c.tok` nicht mehr behalten: Eine Union ist kein
  Wert („a value is needed here, found CalcTok“). Sie merken sich die eine
  Tatsache, die sie brauchen, als `bool`. `is` bindet enger als `or`, also
  braucht `c.tok is Star or c.tok is Slash` keine Klammern.
- Die Fallnamen brauchen kein Präfix `CALC_`; die Union behält das
  Modulpräfix in `CalcTok`, weil Typnamen einen gemeinsamen Namensraum
  teilen.

(1 + 2) * -(3 - 17) ist 3 * 14 = 42. Das vollständige Programm:

<details>
<summary>solutions/13-exercise-3.tmxl</summary>

```
-- Exercise 13.3: the calculator of lesson 11 with its tokens as a union (result: 42).

-- A token: the case says what it is, and only a number carries a value.
union CalcTok
    End
    Num   : i64
    Plus
    Minus
    Star
    Slash
    Open
    Close
    Bad
end

-- One evaluation: the input, the cursor, the current token, the result and the first error.
record Calc
    src    : @u8
    len    : u64
    pos    : u64
    tok    : CalcTok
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

-- Reads the next token into c.tok; c.start is where the token begins.
proc calc_next(c: @Calc) in any
    while c.pos < c.len and c.src[c.pos] == ' ' do c.pos <- c.pos + 1 end
    c.start <- c.pos
    if c.pos == c.len then
        c.tok <- CalcTok.End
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
        c.tok <- CalcTok.Num(n)
    elif ch == '+' then
        c.tok <- CalcTok.Plus
    elif ch == '-' then
        c.tok <- CalcTok.Minus
    elif ch == '*' then
        c.tok <- CalcTok.Star
    elif ch == '/' then
        c.tok <- CalcTok.Slash
    elif ch == '(' then
        c.tok <- CalcTok.Open
    elif ch == ')' then
        c.tok <- CalcTok.Close
    else
        c.tok <- CalcTok.Bad
    end
end

-- factor = number | "-" factor | "(" expr ")"
proc calc_factor(c: @Calc) -> i64 in any
    match c.tok
    case Num(v) then
        calc_next(c)
        return v
    case Minus then
        calc_next(c)
        return -calc_factor(c)
    case Open then
        calc_next(c)
        v = calc_expr(c)
        if not (c.tok is Close) then
            calc_fail(c, "missing )")
            return 0
        end
        calc_next(c)
        return v
    case Bad then
        calc_fail(c, "unexpected character")
        return 0
    else
        calc_fail(c, "expected a number")
        return 0
    end
    return 0
end

-- term = factor { ("*" | "/") factor }
proc calc_term(c: @Calc) -> i64 in any
    var v = calc_factor(c)
    while not c.failed and (c.tok is Star or c.tok is Slash) do
        star = c.tok is Star
        calc_next(c)
        r = calc_factor(c)
        if star then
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
    while not c.failed and (c.tok is Plus or c.tok is Minus) do
        plus = c.tok is Plus
        calc_next(c)
        r = calc_term(c)
        if plus then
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
    if not (c.tok is End) then calc_fail(c, "unexpected input") end
    if c.failed then return false end
    c.value <- v
    return true
end

-- Evaluates a str with the calculator; the sentinel 1000000 stands for an error.
proc calc_str(e: str) -> i64 in any
    var c: Calc
    if not calc_eval(&c, &e.bytes[0], e.len) then return 1000000 end
    return c.value
end

proc kmain(u: u64) -> u64 in boot
    if calc_str("2 + 3 * (4 - 1)") != 11 or calc_str("10 - 4 - 3") != 3 then return 1000 end
    if calc_str("(1 + 2") != 1000000 or calc_str("1 / 0") != 1000000 then return 1001 end
    if calc_str("2 $ 3") != 1000000 or calc_str("1 2") != 1000000 or calc_str("") != 1000000 then return 1002 end
    return calc_str("(1 + 2) * -(3 - 17)") as u64
end
```

</details>

## Lektion 14

### Übung 14.1

```
-- Exercise 14.1: constant-time equality of two secret buffers, declassified once to 1 or 0 (result: 101).
const KEY_LEN: u64 = 8

static k1 : [secret u8; 8]
static k2 : [secret u8; 8]
static k3 : [secret u8; 8]

-- Copies the bytes of s into the secret buffer at dst.
proc fill(dst: secret@u8, s: str) in any
    for i in 0 .. s.len do dst[i] <- s.bytes[i] end
end

-- 1 when the n bytes at a and b are equal, else 0; the time depends on n alone.
proc ct_equal(a: secret@u8, b: secret@u8, n: u64) -> u64 in any
    var d: secret u64 = 0
    for i in 0 .. n do
        d <- d | (a[i] xor b[i]) as u64
    end
    return trust u64 ((d | (0 - d)) >> 63 xor 1)
end

proc kmain(u: u64) -> u64 in boot
    fill(&k1[0], "tamxos-1")
    fill(&k2[0], "tamxos-1")
    fill(&k3[0], "tamxos-2")
    return ct_equal(&k1[0], &k2[0], KEY_LEN) * 100 + ct_equal(&k1[0], &k3[0], KEY_LEN) * 10 + ct_equal(&k3[0], &k3[0], KEY_LEN)
end
```

`d` sammelt das xor jedes Byte-Paares; `(a[i] xor b[i]) as u64` behält das
Label, sodass `d` ein `secret u64` bleibt. `(d | (0 - d)) >> 63` ist für jedes
`d` außer 0 gleich 1, und `xor 1` macht daraus genau für gleiche Schlüssel 1,
weiterhin geheim. `trust u64` deklassifiziert dieses eine Bit: Das Ergebnis
ist ein einfaches `u64`, und ohne das `trust` ist das `return` „expected u64,
found secret u64“. `trust` nimmt einen Präfixoperanden, also sind die äußeren
Klammern wichtig: `trust u64 (d | (0 - d)) >> 63 xor 1` ergibt dasselbe
Ergebnis, deklassifiziert aber ganz `d | (0 - d)`, eine größere Aussage als
die Antwort. `fill` speichert einfache Bytes in geheime Elemente, was keine
Markierung braucht. Gleiche Schlüssel ergeben 1, Schlüssel, die sich im
letzten Byte unterscheiden, 0: 100 + 0 + 1 = 101.

### Übung 14.2

```
-- Exercise 14.2: a file table and a block table with two index types, a file's size from its block chain (result: 1290).
type FileId = u64
type BlockId = u64

const FILES: FileId = 4
const BLOCKS: BlockId = 16
const NO_BLOCK: BlockId = 0             -- block 0 is never used, so it ends a chain

static file_first : [BlockId; FILES]    -- the first block of each file
static block_next : [BlockId; BLOCKS]   -- the block after each block of a chain
static block_used : [u64; BLOCKS]       -- the bytes used in each block

-- The first block of file f, NO_BLOCK for an empty file.
proc first_block(f: FileId) -> BlockId in any
    return file_first[f]
end

-- The block after b in its chain, NO_BLOCK at the end.
proc next_block(b: BlockId) -> BlockId in any
    return block_next[b]
end

-- The bytes used in block b.
proc block_bytes(b: BlockId) -> u64 in any
    return block_used[b]
end

-- Puts block b with n bytes after block prev, or first into file f when prev is NO_BLOCK.
proc append(f: FileId, prev: BlockId, b: BlockId, n: u64) in any
    if prev == NO_BLOCK then
        file_first[f] <- b
    else
        block_next[prev] <- b
    end
    block_used[b] <- n
end

-- The size of file f: the bytes of every block in its chain.
proc file_size(f: FileId) -> u64 in any
    var size: u64 = 0
    var b = first_block(f)
    while b != NO_BLOCK do
        size <- size + block_bytes(b)
        b <- next_block(b)
    end
    return size
end

proc kmain(u: u64) -> u64 in boot
    append(0, NO_BLOCK, 1, 512)
    append(0, 1, 4, 88)
    append(1, NO_BLOCK, 2, 512)
    append(1, 2, 6, 512)
    append(1, 6, 3, 266)
    append(2, NO_BLOCK, 5, 7)
    if file_size(0) != 600 or file_size(2) != 7 or file_size(3) != 0 then return 1 end
    return file_size(1)
end
```

Jede Tabelle wird über Prozeduren erreicht, die mit ihrem Index getypt sind:
`first_block` nimmt eine `FileId` und gibt eine `BlockId` zurück,
`next_block` und `block_bytes` nehmen eine `BlockId`. `var b =
first_block(f)` ist eine `BlockId`, `b != NO_BLOCK` vergleicht zwei davon, und
die Literale in `append(1, 2, 6, 512)` nehmen die Parametertypen an. Eine
Konstante eines benannten Typs ist eine Ganzzahlkonstante, also sind `FILES`
und `BLOCKS` Array-Längen. Datei 1 hat 512 + 512 + 266 = 1290 Bytes.

`block_bytes(f)` in `file_size` stoppt den Build:

```
error: ../docs/course/solutions/14-exercise-2.tmxl:43: expected BlockId, found FileId
```

Mit `u64`-Indizes übersetzt das Programm. Datei 0 addiert dann den
unbenutzten Block 0 zweimal, ihre Größe ist 0 statt 600, und das Programm gibt
1 zurück; ohne die Größenprüfungen wäre es 1536, Block 1 dreimal für Datei 1
gezählt. Beide Fassungen übersetzen zu demselben Code – die Namen kosten zur
Laufzeit nichts.

### Übung 14.3

```
-- Exercise 14.3: a keyed tag over a message, checked in constant time instead of with an early exit (result: 1000).
const TAG_LEN: u64 = 8

static key : [secret u8; 8]
static tag : [u8; 8]                    -- the tag as it travels with the message: plain bytes

-- Copies the bytes of s into the secret buffer at dst.
proc fill(dst: secret@u8, s: str) in any
    for i in 0 .. s.len do dst[i] <- s.bytes[i] end
end

-- A keyed 64-bit tag of msg; a toy for the exercise, not a real MAC.
proc mac(k: secret@u8, msg: str) -> secret u64 in any
    var t: secret u64 = 0x6A09E667F3BCC908
    for i in 0 .. msg.len do
        t <- (t << 5 | t >> 59) xor (msg.bytes[i] xor k[i % 8]) as u64
        t <- t * 0x100000001B3
    end
    return t
end

-- Writes the tag of msg into out, as the sender does: a secret store into plain bytes.
proc mac_write(k: secret@u8, msg: str, out: @u8) in any
    t = mac(k, msg)
    for j in 0 .. TAG_LEN do
        out[j] <- (t >> (j * 8)) as u8
    end
end

-- True when the n bytes at tg are the tag of msg; the time depends on the lengths alone.
proc mac_check(k: secret@u8, msg: str, tg: @u8, n: u64) -> bool in any
    if n != TAG_LEN then return false end            -- the length is public
    t = mac(k, msg)
    var d: secret u64 = 0
    for j in 0 .. TAG_LEN do
        d <- d | ((t >> (j * 8)) as u8 xor tg[j]) as u64
    end
    ok = d == 0                                       -- a secret bool
    return trust u8 (ok as u8) == 1                   -- the one declassification
end

proc kmain(u: u64) -> u64 in boot
    fill(&key[0], "k3y-0f-8")
    msg = "transfer 100 to tam"
    mac_write(&key[0], msg, &tag[0])
    genuine = mac_check(&key[0], msg, &tag[0], TAG_LEN)
    forged = mac_check(&key[0], "transfer 900 to tam", &tag[0], TAG_LEN)
    short = mac_check(&key[0], msg, &tag[0], 7)
    tag[7] <- tag[7] xor 1
    flipped = mac_check(&key[0], msg, &tag[0], TAG_LEN)
    return genuine as u64 * 1000 + forged as u64 * 100 + short as u64 * 10 + flipped as u64
end
```

Der Tag `t` stammt vom geheimen Schlüssel, also ist jedes seiner Bytes geheim,
und der frühe Ausstieg

```
    for j in 0 .. TAG_LEN do
        if (t >> (j * 8)) as u8 != tg[j] then return false end
    end
    return true
```

stoppt am `if` mit „secret values cannot steer control flow“. Die Fassung in
konstanter Zeit sammelt die Unterschiede aller acht Bytes in `d`, vergleicht
einmal und deklassifiziert das `secret bool` über `u8`. Der Längentest bleibt
eine Verzweigung, weil `n` öffentlich ist.

- `mac` ist reine Secret-Arithmetik: `k[i % 8]` lädt über `secret@u8` mit
  einem einfachen Index, und xor, Shifts und die Multiplikation brauchen für
  jeden Wert gleich lang.
- `mac_write` speichert geheime Bytes in den einfachen Puffer bei `out`, ein
  gezählter Secret-Store. `tamxlc build` und das `check` der Shell melden
  „checker: 1 secret values declassified, 1 secret stores, 0 secret pointers
  handed to plain pointers“.
- `t >> (j * 8)` braucht seine Klammern: `>>` und `*` teilen sich eine Stufe,
  und `t >> j * 8` ist `(t >> j) * 8`. Sender und Empfänger würden dieselben
  falschen Bytes berechnen, und das Ergebnis wäre trotzdem 1000 – ein Fehler,
  den kein Test dieses Programms sieht.
- `t = trust u64 mac(k, msg)` ließe den frühen Ausstieg übersetzen, ebenfalls
  mit einer Deklassifizierung. Der Zähler sagt, wie viele Werte deklassifiziert
  wurden, nicht welche; jedes solche `trust` zu lesen ist das Review, das es
  verlangt.

Der echte Tag besteht; die geänderte Nachricht, der kurze Tag und das
umgedrehte Byte schlagen fehl: 1000.

## Lektion 15

Die Lösungen geben nur auf TamXOs aus; `tamxlc run` zeigt allein das Ergebnis. Ein
Static `sys` mit einer Aufnahmeprozedur (Zum Ausprobieren in Lektion 15) lässt
den Entwicklungsrechner auch den Text prüfen.

### Übung 15.1

```
-- Exercise 15.1: print_hex and a hex dump of a message in the format of the shell's hexdump; the result is the number of bytes printed (result: 66).
const MSG: str = "hello from TamXOs\n"

static printed : u64                    -- bytes handed to sys.write so far

-- Writes the bytes of s.
proc print(s: str) in any
    if s.len == 0 then return end
    sys.write(&s.bytes[0], s.len)
    printed <- printed + s.len
end

-- Writes s and a line feed.
proc print_line(s: str) in any
    print(s)
    print("\n")
end

-- Writes the lowest digits hex digits of v (1 to 16), with leading zeros.
proc print_hex(v: u64, digits: u64) in any
    var buf: [u8; 16]
    for i in 0 .. digits do
        nibble = (v >> ((digits - 1 - i) * 4)) & 0xF
        if nibble < 10 then
            buf[i] <- nibble as u8 + '0'
        else
            buf[i] <- (nibble - 10) as u8 + 'a'
        end
    end
    sys.write(&buf[0], digits)
    printed <- printed + digits
end

-- Prints the n bytes at p, 16 to a line, each line led by the offset of its first byte.
proc dump(p: @u8, n: u64) in any
    var row: u64 = 0
    while row < n do
        print_hex(row, 4)
        print(":")
        var col: u64 = 0
        while col < 16 and row + col < n do
            print(" ")
            print_hex(p[row + col] as u64, 2)
            col <- col + 1
        end
        print_line("")
        row <- row + 16
    end
end

proc kmain(u: u64) -> u64 in boot
    dump(&MSG.bytes[0], MSG.len)
    return printed
end
```

`print_hex` füllt die Stellen von links: Stelle `i` von `digits` enthält die vier
Bits ab `(digits - 1 - i) * 4`, und `& 0xF` behält sie. Die Werte 10 bis 15
werden zu `'a'` bis `'f'`, wie in `serial_put_hex`. `dump` erweitert jedes Byte
mit `as u64`, und sein inneres `while` hält nach 16 Bytes oder am Ende an, sodass
die letzte Zeile kurz sein kann. Auf TamXOs:

```
0000: 68 65 6c 6c 6f 20 66 72 6f 6d 20 4a 61 6d 58 4f
0010: 73 0a
```

Eine volle Zeile hat 5 + 16 × 3 + 1 = 54 Bytes, die zweite 5 + 2 × 3 + 1 = 12:
66. Eine Datei mit denselben 18 Bytes ergibt mit dem `hexdump` der Shell
dieselben zwei Zeilen. Ein `digits` über 16 würde über `buf` hinausschreiben;
seit M42 hält es die Indexprüfung mit `fault: index 16 out of range 16` an
(Lektion 18).

### Übung 15.2

```
-- Exercise 15.2: the COM1 program as a run program: sys.write instead of the port, no BIOS data area, no timing (result: 1091).
proc kmain(u: u64) -> u64 in boot
    s = "restricted\n"
    sys.write(&s.bytes[0], s.len)
    var sum: u64 = 0
    for i in 0 .. s.len do
        sum <- sum + s.bytes[i] as u64
    end
    return sum
end
```

Als `seed/15-2.tmxl` gespeichert und mit
`cargo run -q --release -- check --restricted 15-2.tmxl` geprüft, hält das Programm
der Übung an seinem ersten eingeschränkten Konstrukt an:

```
error: 15-2.tmxl:2: port@, mmio@ and phys@ are not allowed in a run program
```

- Zeile 2, der Port: Es gibt dafür keine Form für Run-Programme. `static com1 :
  @u8 = 0x3F8` verschiebt den Fehler nur zu „integer literals cannot become
  pointers in a run program“ in derselben Zeile, und `static com1 : @u8` ohne
  Wert besteht den Checker, ist aber der Nullzeiger – `com1[5]` ist dann ein
  Seitenfehler an Adresse 0x5. Die Zeile geht mit `sys.write` hinaus.
- Zeile 5, „trust is not allowed in a run program“: Die BIOS-Datenzone ist nicht
  der Speicher des Programms. Ohne den Port hat die Prüfung keinen Zweck.
- Zeilen 7 und 15, „cpu intrinsics are not allowed in a run program“: kein
  Zeitstempelzähler; stattdessen wacht das Zeitlimit von `run` über das
  Programm. `cpu.pause()` in Zeile 11 war erlaubt und wäre geblieben.

Ohne `--restricted` übersetzt das Original – „checked: 1 procedures, 4 statics,
text 406 bytes, 1 trust casts“ –, weshalb `test` nur für Kernel-Code gedacht ist.
Die elf Bytes von `"restricted\n"` summieren sich zu 1091.

### Übung 15.3

```
-- Exercise 15.3: Collatz step counts with a step limit and a progress line every 10000 start values (result: 10753840).
const LIMIT: u64 = 1000                 -- the most steps one sequence may take
const TOP: u64 = 100000                 -- the last start value
const EVERY: u64 = 10000                -- start values between two progress lines

static printed : u64                    -- bytes handed to sys.write so far

-- Writes the bytes of s.
proc print(s: str) in any
    if s.len == 0 then return end
    sys.write(&s.bytes[0], s.len)
    printed <- printed + s.len
end

-- Writes v in decimal, built from the right in a local buffer.
proc print_dec(v: u64) in any
    var digits: [u8; 20]
    var n = v
    var i: u64 = 20
    loop
        i <- i - 1
        digits[i] <- (n % 10) as u8 + '0'
        n <- n / 10
        if n == 0 then break end
    end
    sys.write(&digits[i], 20 - i)
    printed <- printed + (20 - i)
end

-- Writes s and a line feed.
proc print_line(s: str) in any
    print(s)
    print("\n")
end

-- The steps from n down to 1, or limit when the sequence has not arrived by then.
proc collatz_steps(n: u64, limit: u64) -> u64 in any
    var x = n
    for s in 0 .. limit do
        if x == 1 then return s end
        if x % 2 == 0 then
            x <- x / 2
        else
            x <- 3 * x + 1
        end
    end
    return limit
end

proc kmain(u: u64) -> u64 in boot
    var sum: u64 = 0
    var capped: u64 = 0
    var best: u64 = 0
    var best_steps: u64 = 0
    for n in 1 .. TOP + 1 do
        s = collatz_steps(n, LIMIT)
        sum <- sum + s
        if s == LIMIT then capped <- capped + 1 end
        if s > best_steps then
            best <- n
            best_steps <- s
        end
        if n % EVERY == 0 then
            print_dec(n)
            print(": best ")
            print_dec(best)
            print(" with ")
            print_dec(best_steps)
            print_line(" steps")
        end
    end
    print("capped: ")
    print_dec(capped)
    print_line("")
    return sum
end
```

`collatz_steps` läuft höchstens `limit` Runden und prüft vor jedem Schritt auf 1,
sodass `collatz_steps(1, limit)` gleich 0 ist. Jeder Wert bleibt weit unter 2^64:
der höchste unter 100000 ist 1570824736, erreicht von 77671. `best` ändert sich
nur bei mehr Schritten (`>`), behält also den ersten Startwert eines Rekords. Auf
TamXOs:

```
10000: best 6171 with 261 steps
20000: best 17647 with 278 steps
30000: best 26623 with 307 steps
40000: best 35655 with 323 steps
50000: best 35655 with 323 steps
60000: best 52527 with 339 steps
70000: best 52527 with 339 steps
80000: best 77031 with 350 steps
90000: best 77031 with 350 steps
100000: best 77031 with 350 steps
capped: 0
```

Keine Folge kommt dem Limit nahe, es kostet also nichts und macht aus einer
Schleife, von der niemand beweisen kann, dass sie endet, eine, die endet. Etwa
10,8 Millionen Schritte laufen auf dem Entwicklungsrechner in einem Bruchteil
einer Sekunde. Mit einem Limit von 300 erreichen 71 Startwerte es, der beste
bleibt ab 30000 bei 26623 mit 300 Schritten, und das Ergebnis ist 10752849.

## Lektion 16

### Übung 16.1

```
-- Exercise 16.1: blocks of numbers taken from an arena until it is full, then once more after a reset (result: 3403945).
arena nums : [u64; 10] in job

-- Takes n zeroed numbers and fills them with 1 to n; n, or 0 when the arena is full or an element was not zero.
proc take(n: u64) -> u64 in job
    p = arena.new(nums, n)
    if p == 0 then return 0 end
    for i in 0 .. n do
        if p[i] != 0 then return 0 end
        p[i] <- i + 1
    end
    return n
end

-- The sum of every number taken so far.
proc total() -> u64 in job
    var s: u64 = 0
    for i in 0 .. arena.used(nums) do s <- s + nums[i] end
    return s
end

proc kmain(u: u64) -> u64 in boot
    var r: u64 = 0
    r <- r * 10 + take(3)
    r <- r * 10 + take(4)
    r <- r * 10 + take(5)                  -- only 3 of 10 are left
    r <- r * 10 + take(3)
    arena.reset(job)
    r <- r * 10 + take(9)                  -- the same memory again, zeroed
    return r * 100 + total()
end
```

Ein `arena.new(nums, n)` nimmt den ganzen Block oder nichts: Nach 3 und 4
Zahlen sind nur noch 3 der 10 übrig, also bekommt `take(5)` 0 und nimmt
nichts, und `take(3)` passt noch. `kmain` darf die Lebensdauer selbst
zurücksetzen, denn `boot` ist einer der beiden Kontexte, die das dürfen. Die 9
Zahlen nach dem Reset liegen dort, wo die alten lagen – `p[i]` hielt 1, 2, 3,
1, 2, ... –, und jede ist wieder 0, weil `arena.new` nullt, was es ausgibt.
`kmain` ruft `take` und `total` auf, nennt aber weder `nums` noch
`arena.used`; beide sind nur `in job` erlaubt. Die Ziffern sind 3, 4, 0, 3 und
9, und 1 + 2 + ... + 9 = 45: 3403945.

### Übung 16.2

```
-- Exercise 16.2: a binary search tree in an arena whose root is a static; a thread procedure empties the lifetime before each word (result: 405506404).
record Node
    key   : u8
    left  : nodes@Node
    right : nodes@Node
end

arena nodes : [Node; 32] in tree

static top : nodes@Node                 -- a root of the lifetime tree: the tree's first node

-- Inserts k; true when k is in the tree afterwards, false when the arena is full.
proc insert(k: u8) -> bool in tree
    if top == 0 then
        top <- arena.new(nodes)
        if top == 0 then return false end
        top.key <- k
        return true
    end
    var n = top
    loop
        if k == n.key then return true end
        var next = n.right
        if k < n.key then next <- n.left end
        if next == 0 then
            c = arena.new(nodes)
            if c == 0 then return false end
            c.key <- k
            if k < n.key then n.left <- c else n.right <- c end
            return true
        end
        n <- next
    end
    return false
end

-- The number of levels of the tree at n; 0 for an empty tree.
proc depth(n: nodes@Node) -> u64 in any
    if n == 0 then return 0 end
    l = depth(n.left)
    r = depth(n.right)
    if l > r then return l + 1 end
    return r + 1
end

-- Levels times 100 plus the nodes taken.
proc shape() -> u64 in tree
    return depth(top) * 100 + arena.used(nodes)
end

-- True when the root is cleared and the arena is empty.
proc empty() -> bool in tree
    return top == 0 and arena.used(nodes) == 0
end

-- Builds the tree of the letters of w in a fresh lifetime and returns its shape, or 0 when something went wrong.
proc load(w: str) -> u64 in thread
    arena.reset(tree)
    if not empty() then return 0 end
    for i in 0 .. w.len do
        if not insert(w.bytes[i]) then return 0 end
    end
    return shape()
end

proc kmain(u: u64) -> u64 in boot
    a = load("TamXL")
    b = load("tamxos")
    c = load("arena")
    return a * 1000000 + b * 1000 + c
end
```

`top` ist eine Wurzel von `tree`: Nur die `tree`-Prozeduren nennen sie, sie hat
keinen Initialisierer, und `arena.reset(tree)` in `load` setzt sie auf 0,
bevor es die Arena leert; so gilt `empty` zu Beginn jedes Worts, und der alte
Baum ist unerreichbar. `insert` läuft von `top` abwärts und hängt den neuen
Knoten dort ein, wo es 0 findet. `depth` ist `in any` und rekursiv; es liest
nur die Knoten, die man ihm gibt. `load` ist eine `thread`-Prozedur, weil es
zurücksetzt, `kmain` darf sie seit M14 aufrufen, und keine der drei darf ein
`nodes@Node` halten.

Die Buchstaben von `TamXL` ergeben `J` oben, `a` rechts davon, `X` und `m`
unter `a` und `L` links von `X`: vier Ebenen, fünf Knoten. `tamxos` geht
hinab über `j`, `m`, `x`, `o`, `s`: fünf Ebenen, sechs Knoten. `arena` hat
vier verschiedene Buchstaben entlang `a`, `r`, `e`, `n`, und sein zweites `a`
wird gefunden und nicht noch einmal eingefügt: 404. Ein Wort aus 33
verschiedenen Bytes fände die Arena voll und ergäbe 0.

### Übung 16.3

```
-- Exercise 16.3: the name table repaired: two roots without initializer, the readers in table, the reset in a thread procedure (result: 906).
record Entry
    name : names@u8
    len  : u64
    next : entries@Entry
end

arena entries : [Entry; 8] in table
arena names : [u8; 128] in table

static newest : entries@Entry           -- the entry added last
static last_name : names@u8             -- the bytes of the name added last

-- Adds a copy of s to the table; false when it is full.
proc add(s: str) -> bool in table
    e = arena.new(entries)
    b = arena.new(names, s.len)
    if e == 0 or b == 0 then return false end
    mem.copy(b, &s.bytes[0], s.len)
    e.name <- b
    e.len <- s.len
    e.next <- newest
    newest <- e
    last_name <- b
    return true
end

-- The total length of all names in the table.
proc total() -> u64 in table
    var n: u64 = 0
    var e = newest
    while e != 0 do
        n <- n + e.len
        e <- e.next
    end
    return n
end

-- The number of entries in the table.
proc count() -> u64 in table
    return arena.used(entries)
end

-- Empties the table.
proc clear() in thread
    arena.reset(table)
end

proc kmain(u: u64) -> u64 in boot
    add("alpha")
    add("beta")
    a = total()
    clear()
    add("gamma")
    return a * 100 + total() + count()
end
```

Als `seed/16-3.tmxl` gespeichert und mit `cargo run -q --release -- check 16-3.tmxl`
geprüft, schlägt das Programm der Übung fünfmal fehl, einmal je Änderung:

- Zeile 11, „a root of lifetime table takes no initializer": `newest` hält einen
  Zeiger in `table`, und eine Wurzel beginnt als 0 und geht mit jedem Reset
  auf 0 zurück. Das ` = 0` entfällt.
- Zeile 24, „expected @u8, found names@u8": Ein einfacher `@u8`-Static würde
  den Namen über den Reset hinaus behalten. Als `names@u8` ist er eine zweite
  Wurzel, und der Reset räumt sie.
- Zeile 31, „static newest holds pointers into lifetime table and can only be
  used in context table": `total` liest die Wurzel, läuft also `in table`.
  `in any` wäre für einen Helfer in Ordnung gewesen, der die Liste als
  Parameter nimmt.
- Zeile 41, „arena.reset can only be used in context thread or boot": Keine
  Prozedur der Lebensdauer darf sie leeren, weil sie einen Zeiger in sie
  halten könnte. `clear` wird `in thread`, und `kmain` darf es aufrufen.
- Zeile 50, „arena entries can only be used in context table": `kmain` fragt
  stattdessen eine neue Prozedur `count`.

Nach `alpha` und `beta` haben die Namen 9 Bytes, der Reset leert die Tabelle,
und `gamma` ist ihr einziger Eintrag: 900 + 5 + 1 = 906.


## Lektion 17

### Übung 17.1

```
-- Exercise 17.1: prints the arguments in reverse order on one line and returns the number of their letters (start course/17-exercise-1.tmxl one two three: 11; tamxlc run: 0).
use "/lib/sys.tmxl"

static args : [u8; 256]
static first : [u64; 64]                 -- where each word starts
static after : [u64; 64]                 -- where each word ends

proc kmain(u: u64) -> u64 in boot
    n = sys_args(&args[0], 256)
    var words: u64 = 0
    var i: u64 = 0
    loop
        while i < n and args[i] == ' ' do i <- i + 1 end
        if i == n or words == 64 then break end
        first[words] <- i
        while i < n and args[i] != ' ' do i <- i + 1 end
        after[words] <- i
        words <- words + 1
    end
    var letters: u64 = 0
    var w = words
    while w > 0 do
        w <- w - 1
        sys.write(&args[first[w]], after[w] - first[w])
        letters <- letters + after[w] - first[w]
        if w > 0 then sys_print(" ") end
    end
    sys_print("\n")
    return letters
end
```

Die erste Schleife ist die Wortsuche aus `17-args.tmxl`, merkt sich aber, wo
jedes Wort beginnt und endet, statt es auszugeben; 64 Wörter füllen die
Tabellen, und dort hält die Schleife an. Die zweite Schleife geht die Tabellen
rückwärts durch, mit `w`, das von `words` herunterzählt, als `while w > 0` mit
dem Herunterzählen zuerst, da eine `for`-Schleife in TamXL nur aufwärts zählt.
Das Leerzeichen steht zwischen den Wörtern, nicht nach dem letzten.

### Übung 17.2

```
-- Exercise 17.2: makes a directory with three files, lists it, removes it again and returns the sum of the sizes listed (on TamXOs: 60; tamxlc run: 0).
use "/lib/sys.tmxl"

const DIR: str = "box"

static file : FileReq
static list : ListReq
static entry : Entry
static data : [u8; 30]
static path : [u8; 64]

-- Builds "box/<name>" in path and returns its length.
proc inside(name: @u8, n: u64) -> u64 in any
    mem.copy(&path[0], &DIR.bytes[0], DIR.len)
    path[DIR.len] <- '/'
    mem.copy(&path[DIR.len + 1], name, n)
    return DIR.len + 1 + n
end

proc put(name: str, size: u64) -> bool in any
    file.path <- &path[0]
    file.path_len <- inside(&name.bytes[0], name.len)
    file.offset <- 0
    file.buf <- &data[0]
    file.len <- size
    return sys_write_file(&file, true)
end

proc kmain(u: u64) -> u64 in boot
    mem.set(&data[0], 'x', 30)
    if not sys_mkdir(&DIR.bytes[0], DIR.len) then
        sys_print("mkdir: ")
        sys_print(sys_error_text(sys_errno()))
        sys_print("\n")
        return 0
    end
    put("a.txt", 10)
    put("b.txt", 20)
    put("c.txt", 30)
    list.path <- &DIR.bytes[0]
    list.path_len <- DIR.len
    list.out <- &entry
    var sum: u64 = 0
    list.index <- 0
    while sys_list(&list) == 1 do
        sys.write(&entry.name[0], entry.name_len)
        sys_print(" ")
        sys_print_dec(entry.size)
        sys_print("\n")
        sum <- sum + entry.size
        list.index <- list.index + 1
    end
    for k in 0 .. 3 do
        name = "a.txt"
        n = inside(&name.bytes[0], name.len)
        path[DIR.len + 1] <- 'a' + k as u8
        sys_remove(&path[0], n)
    end
    sys_remove(&DIR.bytes[0], DIR.len)
    return sum
end
```

`inside` baut `box/<name>` in einem einzigen statischen Puffer, auf den jede
Anfrage zeigt. `sys_write_file` mit `true` legt jede Datei an; die 30 Bytes
von `data` reichen für alle drei Größen. Die Auflistung fragt nach Index 0, 1,
2 und so weiter, bis `sys_list` etwas anderes als 1 antwortet, und addiert die
Größen, die sie erfährt; die Dateien werden erst danach entfernt, denn
Entfernen während des Durchlaufs würde die Indizes verschieben. Die drei Namen
unterscheiden sich nur im ersten Buchstaben, deshalb schreibt das Aufräumen
`'a' + k` darüber. `sys_remove` lehnt ein Verzeichnis ab, das nicht leer ist,
deshalb zählt die Reihenfolge: erst die Dateien, dann `box`. Gibt es `box`
schon, scheitert `sys_mkdir` mit `exists`, und das Programm hält an, bevor es
etwas ändert.

### Übung 17.3

```
-- Exercise 17.3: the counter with a third button that sets it to 0 and the mouse wheel, which counts up away from you and down towards you (the number shown at the end; tamxlc run: 0).
use "/lib/ui/widgets.tmxl"

const W: u64 = 200
const H: u64 = 104

static pixels : [u32; 20800]             -- W * H pixels
static req : WinReq
static ev : Event
static ui : Ui
static minus : UiButton
static plus : UiButton
static zero : UiButton
static count : u64
static hot : u64                         -- 1: mouse over minus, 2: over plus, 3: over zero

proc draw() in any
    ui_fill(&ui, 0, 0, W, H, UI_BG)
    ui_str(&ui, 16, 16, "count", UI_TEXT_DIM, UI_BG)
    ui_dec_right(&ui, 120, 16, count, 8, UI_ACCENT, UI_BG)
    ui_button_draw(&ui, &minus, hot == 1)
    ui_button_draw(&ui, &plus, hot == 2)
    ui_button_draw(&ui, &zero, hot == 3)
    ui_flush(&ui)
end

-- True when the mouse event in ev lies on the button.
proc over(b: @UiButton) -> bool in any
    return ui_button_hit(b, ev.a, ev.b)
end

-- Counts up, or down but never below 0.
proc change(up: bool) in any
    if up then
        count <- count + 1
    elif count > 0 then
        count <- count - 1
    end
end

proc kmain(u: u64) -> u64 in boot
    title = "counter"
    req.pixels <- &pixels[0]
    req.width <- W
    req.height <- H
    req.title <- &title.bytes[0]
    req.title_len <- title.len
    ok = ui_init(&ui, &pixels[0], W, H) and sys_window(&req)
    if not ok then
        sys_print("counter: no desktop session\n")
        return 0
    end
    ui_button_init(&minus, 16, 40, 72, 20, "-")
    ui_button_init(&plus, 112, 40, 72, 20, "+")
    ui_button_init(&zero, 16, 68, 168, 20, "0")
    draw()
    loop
        sys_event(&ev, true)                 -- sleeps until something happens
        if ev.kind == EV_CLOSE then return count end
        if ev.kind == EV_KEY then
            if ev.a == 'q' as u64 then return count end
            if ev.a == '+' as u64 then change(true) end
            if ev.a == '-' as u64 then change(false) end
        elif ev.kind == EV_MOVE then
            hot <- 0
            if over(&minus) then hot <- 1 end
            if over(&plus) then hot <- 2 end
            if over(&zero) then hot <- 3 end
        elif ev.kind == EV_DOWN then
            if over(&minus) then change(false) end
            if over(&plus) then change(true) end
            if over(&zero) then count <- 0 end
        elif ev.kind == EV_WHEEL then
            notches = ev.a as i64                -- positive towards the user
            if notches < 0 then
                count <- count + (0 - notches) as u64
            elif notches as u64 > count then
                count <- 0
            else
                count <- count - notches as u64
            end
        end
        draw()
    end
    return count
end
```

Der dritte Knopf reicht unter den beiden anderen über die ganze Breite, und
das Fenster wächst um 24 Zeilen, um ihn aufzunehmen. Die Rasten des Mausrads
kommen als `u64`, das ein `i64` enthält; `as i64` macht sie wieder dazu. Eine
negative Zahl – von Ihnen weg – addiert `0 - notches`, eine positive
subtrahiert, und der mittlere Fall verhindert, dass der Zähler unter 0
überläuft, was ein `u64` täte (Lektion 2).

## Lektion 18

### Übung 18.1

Das Programm gibt aus

```
error: fault: index 10 out of range 10 at 18-marks.tmxl:7
```

Zeile 7 ist `marks[i] <- i`, und der Index 10 liegt eins hinter den zehn
Noten: `i <= N` lässt die Schleife einmal öfter laufen, als das Array
Platz hat.

```
-- Exercise 18.1: the marks loop stops before N, so every index stays in the array (result: 45).
const N: u64 = 10
static marks : [u64; N]

proc kmain(u: u64) -> u64 in boot
    var i: u64 = 0
    while i < N do
        marks[i] <- i
        i <- i + 1
    end
    var s: u64 = 0
    for k in 0 .. N do s <- s + marks[k] end
    return s
end
```

`i < N` hält rechtzeitig an: Die Noten 0 bis 9 ergeben 45. Eine Schleife
`for k in 0 .. N` wäre noch kürzer, und der Compiler beweist ihren Index;
die `while`-Schleife behält ihre Prüfung, denn der Compiler verfolgt keine
Zuweisungen an `i`.

### Übung 18.2

```
-- Exercise 18.2: sixteen buckets indexed by the key modulo 16, which the compiler proves (result: 7).
const BUCKETS: u64 = 16
static table : [u64; BUCKETS]

proc kmain(u: u64) -> u64 in boot
    for k in 0 .. 100 do
        table[k % BUCKETS] <- table[k % BUCKETS] + 1
    end
    return table[3]
end
```

Die Schlüssel 3, 19, 35, 51, 67, 83 und 99 landen in Fach 3: 7.
`k % BUCKETS` ist ein Rest durch eine Konstante, die nicht größer als die
Tabelle ist, beide `table[...]` kommen also ohne Prüfung aus. Eine
Prozedur `bucket(k)`, die `k % BUCKETS` zurückgibt, ergäbe dieselben
Fächer, aber `table[bucket(k)]` wird geprüft: Der Beweis sieht den
Index-Ausdruck, nicht, was ein Aufruf zurückgibt.

### Übung 18.3

```
-- Exercise 18.3: counts the different bytes of a text with a table of 256 indexed by the byte (result: 18).
static seen : [bool; 256]

proc kmain(u: u64) -> u64 in boot
    s = "Programs keep their bounds"
    for i in 0 .. s.len do seen[s.bytes[i]] <- true end
    var n: u64 = 0
    for b in 0 .. 256 do
        if seen[b] then n <- n + 1 end
    end
    return n
end
```

Der Text hat 18 verschiedene Bytes, das Leerzeichen und das große `P`
eingeschlossen. Beide Indizes sind bewiesen: `s.bytes[i]` ist ein `u8`,
der in 256 Einträge passt, und `b` ist der Zähler einer Schleife, die bei
256 endet.

