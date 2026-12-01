*Deutsche Fassung von [docs/course/14-secret-and-index-types.md](../../course/14-secret-and-index-types.md); das englische Original ist maßgeblich.*

# Lektion 14 – Secret-Werte und Indextypen

**Ziel:** die Schlüssel von kryptografischem Code mit `secret` kennzeichnen,
sodass der Checker Code ablehnt, dessen Laufzeit von ihnen abhängt, einen
geheimen Tag in konstanter Zeit vergleichen und jeder Tabelle einen eigenen
Indextyp geben.

Zur Erinnerung: Der Space eines Zeigers (`frame@T`, Lektion 6) sagt, wo seine
Bytes liegen, der Kontext einer Prozedur (`in irq`, Lektion 3), wann sie laufen
darf; beide existieren nur für den Checker und lassen den Code unverändert.
Diese Lektion fügt zwei weitere Labels dieser Art hinzu, `secret` (M8, ADR
0013) und benannte Ganzzahltypen (M10, ADR 0015; auf TamXOs ein Kernel aus
M10-Quellen).

## Secret-Werte

Eine Tag-Prüfung, die beim ersten falschen Byte stoppt, antwortet umso früher,
je früher sich die Bytes unterscheiden; wer diese Zeit misst, erfährt den Tag
Byte für Byte. Code, der Schlüssel behandelt, muss für jeden Schlüssel gleich
lang brauchen.

- `secret u8`, `secret u64` und `secret bool` kennzeichnen Ganzzahlen und
  `bool`; `secret@u8` (dasselbe wie `@secret u8`) zeigt auf geheime Bytes im
  RAM, und `[secret u8; 16]` oder ein Feld `k : secret u64` hält sie.
- Das Label folgt dem Wert: Ein Operator oder `as` mit einem geheimen Operanden
  ergibt ein geheimes Ergebnis, ein Vergleich ein `secret bool`, ein Load aus
  einem geheimen Element einen Secret-Wert, `&` darauf ein `secret@u8`.
- Literale sind nie geheim, und ein einfacher Wert geht ohne Markierung in
  einen geheimen Platz. Ein geheimes Argument für einen einfachen Parameter
  ist „expected u8, found secret u8“: Hilfsprozeduren legen fest, was sie
  behandeln.

```
-- Lesson 14: a received tag compared with a secret one in constant time, declassified once (result: 100).
const TAG_LEN: u64 = 16

static expected : [secret u8; 16]       -- the tag only the receiver can compute

-- 1 when d is 0 and 0 otherwise, without a branch.
proc ct_is_zero(d: secret u64) -> secret u64 in any
    return ((d | (0 - d)) >> 63) xor 1
end

-- True when the n bytes at a and b are equal; the time depends on n alone.
proc tag_equal(a: secret@u8, b: @u8, n: u64) -> bool in any
    var d: secret u8 = 0
    for i in 0 .. n do
        d <- d | (a[i] xor b[i])
    end
    return trust u64 ct_is_zero(d as u64) == 1
end

-- Copies the bytes of s into the secret buffer at dst.
proc fill(dst: secret@u8, s: str) in any
    for i in 0 .. s.len do dst[i] <- s.bytes[i] end
end

-- 1 when the received tag t is the expected one, else 0.
proc check(t: str) -> u64 in any
    if t.len != TAG_LEN then return 0 end
    if tag_equal(&expected[0], &t.bytes[0], TAG_LEN) then return 1 end
    return 0
end

proc kmain(u: u64) -> u64 in boot
    fill(&expected[0], "4a7f09c2e81d3b65")
    good = check("4a7f09c2e81d3b65")
    last = check("4a7f09c2e81d3b66")         -- differs in the last byte
    first = check("5a7f09c2e81d3b65")        -- differs in the first byte
    return good * 100 + last * 10 + first
end
```

`tag_equal` liest alle `n` Bytes: `a[i] xor b[i]` ist 0 für gleiche Bytes, und
`|` behält jedes einmal gesetzte Bit, sodass `d` genau für gleiche Tags 0 ist.
`ct_is_zero` macht daraus ohne Verzweigung 1 oder 0 (für ein `d` ungleich 0 hat
`d` oder `0 - d` das oberste Bit gesetzt), und das eine `trust` deklassifiziert
nur dieses Bit. Die Länge ist öffentlich, also darf `check` darauf verzweigen:
100.

### Was der Checker ablehnt

Ersetzen Sie den Rumpf von `tag_equal` durch den üblichen frühen Ausstieg:

```
    for i in 0 .. n do
        if a[i] != b[i] then return false end
    end
    return true
```

```
error: ../docs/course/examples/14-compare.tmxl:14: secret values cannot steer control flow
```

`a[i] != b[i]` ist ein `secret bool`. In vier Verwendungen folgt die Zeit dem
Wert:

| Verwendung eines Secret-Werts | Meldung |
| --- | --- |
| Bedingung von `if`, `elif`, `while`; Operand von `and`, `or` | `secret values cannot steer control flow` |
| Anfang oder Ende eines `for`-Bereichs | `secret values cannot bound a loop` |
| Index von `a[i]` oder `p[i]` | `secret values cannot index memory` |
| Operand von `/` oder `%` | `division by or of a secret value is not constant-time` |

`and` und `or` verzweigen ebenfalls; die übrigen Operatoren, Shifts
eingeschlossen, bleiben erlaubt.

### trust deklassifiziert, und der Build zählt es

`trust T k` mit einem geheimen `k` ergibt ein einfaches `T`: Der Programmierer
erklärt, dass der Wert jetzt bekannt sein darf. Ein `secret bool` geht über
eine Ganzzahl, `trust u8 (ok as u8) == 1`. `tamxlc run` zählt jedes `trust` (seine Zeile
`checked:` endet bei diesem Programm mit „1 trust casts“); `tamxlc build` und die TamXOs-Shell-Befehle `check` und
`build` fügen eine Zeile für das Label hinzu:

```
checker: 1 secret values declassified, 0 secret stores, 0 secret pointers handed to plain pointers
```

Der Checker kann ein `trust` nicht beurteilen (`t = trust u64 mac(k, msg)` lässt
einen frühen Ausstieg wieder übersetzen), aber der Zähler zeigt jedes einem
Reviewer.

### Was das Label nicht sehen kann

Das Label lebt in Typen, nicht im Speicher. Ein Sender schreibt seinen Tag in
einen einfachen Paketpuffer, daher sind zwei Übergaben erlaubt und werden
gezählt: ein Secret-Wert, der in einen einfachen Platz gespeichert wird
(`copy[0] <- expected[0]`), und ein `secret@T`, das für einen `@T`-Parameter
übergeben wird (`mem.copy(&copy[0], &expected[0], TAG_LEN)`). Was zurückgelesen
wird, ist einfach, und `if copy[0] == '4' then` übersetzt; nur die Zähler
weisen darauf hin.

## Indextypen

Eine Sitzungsnummer, die dort übergeben wird, wo eine Verbindungsnummer
hingehört, übersetzt, wenn beide `u64` sind. `type Name = u64` deklariert einen
eigenen Ganzzahltyp.

```
-- Lesson 14: two index types keep the session table and the connection table apart (result: 1700).
type SessionId = u64                    -- an SSH session slot
type ConnId = u64                       -- a TCP connection slot

const SESSIONS: SessionId = 4
const CONNS: ConnId = 8

static session_conn : [ConnId; SESSIONS]    -- the connection that carries each session
static conn_bytes : [u64; CONNS]            -- the bytes received on each connection

proc conn_of(s: SessionId) -> ConnId in any
    return session_conn[s]
end

proc conn_received(c: ConnId) -> u64 in any
    return conn_bytes[c]
end

proc session_open(s: SessionId, c: ConnId) in any
    session_conn[s] <- c
end

-- A session number from a packet: where a plain byte becomes a SessionId.
proc session_from_wire(b: u8) -> SessionId in any
    return b as SessionId
end

proc kmain(u: u64) -> u64 in boot
    for c in 0 as ConnId .. CONNS do conn_bytes[c] <- c as u64 * 100 end
    session_open(0, 3)                  -- the literals become a SessionId and a ConnId
    session_open(1, 7)
    session_open(2, 2)
    last = session_from_wire(3)
    session_open(last, conn_of(last - 2) - 2)
    var total: u64 = 0
    for s in 0 as SessionId .. SESSIONS do
        total <- total + conn_received(conn_of(s))
    end
    return total
end
```

Die Verbindung `c` hat `c * 100` Bytes empfangen, und die Sitzungen benutzen
die Verbindungen 3, 7, 2 und 7 - 2 = 5: 1700. Schreiben Sie nun
`conn_received(s)` in die letzte Schleife:

```
error: ../docs/course/examples/14-sessions.tmxl:37: expected ConnId, found SessionId
```

Mit überall `u64` ergibt das 600, die Bytes der Verbindungen 0 bis 3. Ein Array
hat aber keinen Indextyp: `conn_bytes[s]` übersetzt. Die Prüfung greift dort,
wo getypte Werte aufeinandertreffen – Parameter, Ergebnisse, Felder, Elemente,
Operanden –, also halten Sie jede Tabelle hinter Prozeduren, die ihren Indextyp
nehmen.

- Literale passen sich an: In `session_open(0, 3)` wird die 0 zu einer
  `SessionId`, die 3 zu einer `ConnId`. Operatoren behalten den benannten Typ
  (`last - 2` ist eine `SessionId`) und mischen ihn nicht: `total +
  conn_of(s)` ist „+ needs two integers of the same type, found u64 and
  ConnId“.
- Ein literaler `for`-Anfang ist ein `u64`: `for s in 0 .. SESSIONS` ist
  „expected u64, found SessionId“.
- `as` wandelt in beide Richtungen und gehört an die Grenzen: Ein Byte aus dem
  Netz wird zu einer Sitzung, eine Verbindungsnummer zu einer Anzahl.
- `SESSIONS` darf eine Array-Länge sein, und das Listing ist gleich dem mit
  überall `u64`.

Die Labels lassen sich kombinieren: Mit `type Limb = u64` für die Ziffern einer
großen Zahl und `static scalar : [secret Limb; 4]` ist `x = scalar[0] |
scalar[1]` ein `secret Limb`. Es kann nicht indizieren, ein einfacher
`Limb`-Platz nimmt es als gezählten Secret-Store, und ein `u64`-Platz nimmt es
nicht („expected u64, found secret Limb“).

## Zum Ausprobieren

- Lassen Sie in `14-compare.tmxl` die Klammern weg: `d <- d | a[i] xor b[i]` ist
  `(d | a[i]) xor b[i]`, das nächste Byte löscht den Unterschied des ersten, und
  das Ergebnis ist 101. Das Label prüft das Zeitverhalten, nicht die Logik.
- Fügen Sie `static copy : [u8; 16]` hinzu und nach dem `fill` die Zeilen
  `mem.copy(&copy[0], &expected[0], TAG_LEN)` und
  `if copy[0] == '4' then return 7 end`: Ergebnis 7.

## Übungen

**14.1** Schreiben Sie `ct_equal(a: secret@u8, b: secret@u8, n: u64) -> u64`,
eine einfache 1 für gleiche Bytes und sonst 0, ohne Verzweigung auf den Bytes
und mit einem `trust`. Füllen Sie 8-Byte-Secret-Schlüssel aus `"tamxos-1"`,
`"tamxos-1"` und `"tamxos-2"` und geben Sie die Antworten für `k1, k2`,
`k1, k3` und `k3, k3` als drei Ziffern zurück. Erwartetes Ergebnis: 101.

**14.2** Ein Dateisystem hat drei Tabellen: den ersten Block jeder von 4
Dateien, den nächsten Block jedes von 16 Blöcken und die belegten Bytes jedes
Blocks; Block 0 wird nie benutzt und beendet eine Kette. Schreiben Sie mit den
Indextypen `FileId` und `BlockId` `first_block`, `next_block`, `block_bytes`,
`append(f, prev, b, n)` und `file_size(f)`. Speichern Sie Datei 0 als die
Blöcke 1 (512 Bytes) und 4 (88), Datei 1 als 2 (512), 6 (512) und 3 (266),
Datei 2 als 5 (7), prüfen Sie die Größen 600, 7 und 0 (Datei 3) und geben Sie
die Größe von Datei 1 zurück. Schreiben Sie dann `block_bytes(f)` in
`file_size`: Was sagt der Checker, und was würden `u64`-Indizes ergeben?
Erwartetes Ergebnis: 1290.

**14.3** Ein Spielzeug-MAC, `mac(k: secret@u8, msg: str) -> secret u64`,
beginnt bei `0x6A09E667F3BCC908` und berechnet für jedes Byte
`t <- (t << 5 | t >> 59) xor (msg.bytes[i] xor k[i % 8]) as u64`, danach
`t <- t * 0x100000001B3`; `mac_write` speichert die Bytes des Tags, das
niedrigste zuerst, in einen einfachen Puffer. Schreiben Sie
`mac_check(k, msg, tg: @u8, n: u64) -> bool` mit einem Ausstieg am ersten
falschen Byte, lesen Sie die Antwort des Checkers, dann in konstanter Zeit mit
einem deklassifizierten `secret bool`. Geben Sie mit dem Schlüssel `"k3y-0f-8"`
und der Nachricht `"transfer 100 to tam"` als vier Ziffern die Antworten für
den echten Tag, den Tag für `"transfer 900 to tam"`, eine Tag-Länge von 7 und
den Tag mit umgedrehtem letztem Byte zurück. Erwartetes Ergebnis: 1000.

Lösungen: [Anhang](appendix-solutions.md#lektion-14).

Siehe auch: [types.md](../language/types.md#secret-werte) ·
[types.md](../language/types.md#benannte-ganzzahltypen) ·
[checker.md](../language/checker.md#secret-werte) ·
[expressions.md](../language/expressions.md#trust) ·
`docs/decisions/0013-secret-values.md` ·
`docs/decisions/0015-index-types-and-match-forms.md`
