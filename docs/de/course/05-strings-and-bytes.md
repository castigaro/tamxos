*Deutsche Fassung von [docs/course/05-strings-and-bytes.md](../../course/05-strings-and-bytes.md); das englische Original ist maßgeblich.*

# Lektion 5 – Strings und Bytes

**Ziel:** mit Text arbeiten, wie TamXOs es tut: `str`-Literale für festen
Text, statische Bytepuffer für zur Laufzeit aufgebauten Text und Schleifen,
die Bytes zählen, suchen und parsen.

Zur Erinnerung: Das Ergebnis von `proc kmain(u: u64) -> u64 in boot` ist die
Ausgabe des Programms (Lektion 1); Schleifen und `if` behandelt Lektion 4.
Ein Programm kann nichts ausgeben, daher prüfen die Beispiele den Text selbst
und geben eine Zahl zurück.

## Zeichen sind Zahlen

Ein Zeichenliteral wie `'a'` ist ein Byte, als Zeichen geschrieben. Es ist
ein Ganzzahlliteral mit dem Wert dieses Bytes (97) und übernimmt seinen Typ
wie jedes Literal aus dem Kontext: Im Vergleich mit einem `u8` ist es ein
`u8`. Escape-Sequenzen funktionieren in Zeichen- und Stringliteralen
gleichermaßen:

| Escape | Byte |
| --- | --- |
| `\n`, `\r`, `\t` | Zeilenvorschub, Wagenrücklauf, Tabulator |
| `\0` | null |
| `\\`, `\'`, `\"` | Backslash, einfaches Anführungszeichen, doppeltes Anführungszeichen |
| `\xNN` | das Byte mit dem Hexadezimalwert `NN`, wie in `\x1b` |

Ein Zeichen, das in UTF-8 mehr als ein Byte braucht, wie `'ä'`, ergibt
`character literal must hold one byte`.

## str

Ein Stringliteral `"text"` hat den Typ `str`. Ein `str` ist ein Zeiger auf
eine Länge, gefolgt von den Bytes, abgelegt in schreibgeschützten Daten:

- `s.len` ist die Länge in Bytes, ein `u64`;
- `s.bytes[i]` ist das Byte an Position `i`, ein `u8` (`s[i]` ist der Fehler
  `index the bytes of a str with s.bytes[i]`);
- es gibt kein abschließendes Nullbyte und keine Bereichsprüfungen: Wer
  `s.bytes[s.len]` liest, liest, was gerade dahinter steht.

`str`-Werte können wie Ganzzahlen gebunden, übergeben und zurückgegeben
werden, und eine Konstante darf einen halten: `const TEXT: str = "..."`.
Zwei `str` mit `==` zu vergleichen, vergleicht die Zeiger, nicht den Text –
zwei Literale mit demselben Text sind zwei verschiedene Blöcke. Text zu
vergleichen heißt, Bytes in einer Schleife zu vergleichen.

```
-- Lesson 5: str literals, their length and bytes, and counting characters (result: 11).
const TEXT: str = "the quick brown fox jumps over the lazy dog"

proc count_byte(s: str, c: u8) -> u64 in any
    var n: u64 = 0
    for i in 0 .. s.len do
        if s.bytes[i] == c then n <- n + 1 end
    end
    return n
end

proc is_vowel(c: u8) -> bool in any
    return c == 'a' or c == 'e' or c == 'i' or c == 'o' or c == 'u'
end

proc count_vowels(s: str) -> u64 in any
    var n: u64 = 0
    for i in 0 .. s.len do
        if is_vowel(s.bytes[i]) then n <- n + 1 end
    end
    return n
end

proc kmain(u: u64) -> u64 in boot
    if TEXT.len != 43 then return 1000 end
    if count_byte(TEXT, ' ') != 8 then return 1001 end
    if "tab\there".len != 8 then return 1002 end
    return count_vowels(TEXT)
end
```

## Statische Puffer und Zeiger plus Länge

Zur Laufzeit aufgebauter Text kann kein `str` sein; er lebt in einem
Bytepuffer, den das Programm besitzt. In TamXOs ist das ein statisches Array
mit einer Länge daneben, wie `static buf : [u8; 64]` und
`static buf_len : u64` im folgenden Beispiel (Arrays behandelt Lektion 7).

Prozeduren, die auf solchen Bytes arbeiten, nehmen einen Zeiger und eine
Länge, `p: @u8, n: u64`. `@u8` ist ein Zeiger auf Bytes (Lektion 6 behandelt
Zeiger ausführlich); `p[i]` ist das Byte an Position `i`. Zwei Wege, einen zu
bekommen:

- `&buf[0]` – die Adresse des ersten Elements des Puffers;
- `&s.bytes[0]` – die Adresse des ersten Bytes eines `str`, der übliche Weg,
  `str`-Daten zusammen mit `s.len` an eine solche Prozedur zu übergeben.

Das eingebaute `mem.copy(dst, src, n)` kopiert `n` Bytes und
`mem.set(dst, value, n)` füllt sie; beide nehmen `@u8`-Zeiger.

```
-- Lesson 5: searching a str, building bytes in a static buffer and parsing decimal numbers (result: 9314).
const NOT_FOUND: u64 = 0xFFFFFFFFFFFFFFFF
const BUF_MAX: u64 = 64

static buf : [u8; 64]
static buf_len : u64

-- Position of the first occurrence of needle in hay, or NOT_FOUND.
proc find(hay: str, needle: str) -> u64 in any
    if needle.len > hay.len then return NOT_FOUND end
    for pos in 0 .. hay.len - needle.len + 1 do
        var same = true
        for i in 0 .. needle.len do
            if hay.bytes[pos + i] != needle.bytes[i] then
                same <- false
                break
            end
        end
        if same then return pos end
    end
    return NOT_FOUND
end

-- Appends the bytes of s to buf; false when they do not fit.
proc append(s: str) -> bool in any
    if buf_len + s.len > BUF_MAX then return false end
    if s.len != 0 then
        mem.copy(&buf[buf_len], &s.bytes[0], s.len)
    end
    buf_len <- buf_len + s.len
    return true
end

-- Value of the n decimal digits at p.
proc parse_dec(p: @u8, n: u64) -> u64 in any
    var v: u64 = 0
    for i in 0 .. n do
        v <- v * 10 + (p[i] - '0') as u64
    end
    return v
end

proc kmain(u: u64) -> u64 in boot
    line = "port=8080"
    at = find(line, "=")
    if at != 4 then return 1 end
    if find(line, "x") != NOT_FOUND then return 2 end
    port = parse_dec(&line.bytes[at + 1], line.len - at - 1)
    if not append("12") or not append("34") then return 3 end
    built = parse_dec(&buf[0], buf_len)
    return port + built
end
```

Das ist zu beachten:

- `append` weigert sich, über das Ende von `buf` hinauszuschreiben, und sagt
  das mit `false`. Fehlender Platz wird gemeldet, nie stillschweigend
  überschrieben – es gibt keine Bereichsprüfungen, die Sie retten.
- `parse_dec(&line.bytes[at + 1], ...)` beginnt mitten in einem `str`.
  Zeiger plus Länge kann jeden Teil beliebiger Bytedaten beschreiben.
- `(p[i] - '0') as u64` subtrahiert in `u8` (beide Operanden sind Bytes) und
  erweitert dann. `'0'` ist 48, also ist `'7' - '0'` gleich 7.
- `find` gibt einen benannten Sentinel, `NOT_FOUND`, für „keine Position“
  zurück, wie der Kernel es mit Konstanten wie `TCP_NONE` tut.

Das Ergebnis ist 8080 + 1234 = 9314.

## Zum Ausprobieren

- Zählen Sie in `05-strings.tmxl` den Buchstaben `o` mit `count_byte`.
- Rufen Sie `append` mit einem Literal von 70 Bytes auf und prüfen Sie, dass
  es `false` zurückgibt.
- Lassen Sie `parse_dec` am ersten Byte anhalten, das keine Ziffer ist.

## Übungen

**5.1** Schreiben Sie `count_occurrences(hay: str, needle: str) -> u64`, das
jede Position zählt, an der `needle` in `hay` beginnt, überlappende
eingeschlossen (`"aba"` kommt in `"abababa"` dreimal vor). Geben Sie die
Anzahl von `"the"` in `"the theory of the thermos"` zurück. Erwartetes
Ergebnis: 4.

**5.2** Schreiben Sie `is_palindrome(s: str) -> bool` mit zwei Positionen,
die aufeinander zulaufen. Geben Sie zurück, wie viele von `"level"`,
`"kayak"`, `"tamxos"`, `"noon"` und `"abca"` Palindrome sind. Erwartetes
Ergebnis: 3.

**5.3** Schreiben Sie `parse_hex(s: str) -> u64` für Hexadezimalziffern in
Groß- und Kleinschreibung, das für jedes andere Byte einen Sentinel
zurückgibt. Geben Sie `parse_hex("1F4") + parse_hex("ff")` zurück.
Erwartetes Ergebnis: 755.

Lösungen: [Anhang](appendix-solutions.md#lektion-5).

Siehe auch: [types.md](../language/types.md#str) ·
[lexical.md](../language/lexical.md#escape-sequenzen) ·
[intrinsics.md](../language/intrinsics.md#mem) ·
[style.md](../language/style.md#speicher-statische-puffer)
