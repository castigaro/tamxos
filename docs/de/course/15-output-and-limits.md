*Deutsche Fassung von [docs/course/15-output-and-limits.md](../../course/15-output-and-limits.md); das englische Original ist maßgeblich.*

# Lektion 15 – Ausgabe und Grenzen

**Ziel:** mit `sys.write` Text und Zahlen aus einem Programm ausgeben, lesen,
was die TamXOs-Shell meldet, wenn ein Programm einen Fault auslöst oder nie
endet, und Programme schreiben, die der eingeschränkte Checker von `run`
akzeptiert.

Zur Erinnerung: Bisher war die einzige Ausgabe eines Programms die Zahl, die
`kmain` zurückgibt (Lektion 1). Die Kanäle des Kernels – COM1, der Ausgabe-Hook
der Shell aus Lektion 12 – sind Hardware oder Kernel-Code, außer Reichweite für
ein mit `run` gestartetes Programm, und ein Nullzeiger in einem solchen Programm
hielt TamXOs an. Der Meilenstein M11 (ADR 0016) ändert beides; auf TamXOs
brauchen die Programme einen Kernel aus M11-Quellen.

## sys.write

`sys.write(p, n)` ist ein Intrinsic in einem dritten Namensraum neben `cpu` und
`mem`, mit der Signatur `(p: @u8, n: u64) -> u64`. Es übergibt die `n` Bytes ab
`p` an den, der das Programm ausführt.

```
-- Lesson 15: one line of output through sys.write; TamXOs shows it, tamxlc run discards it (result: 7).
const HELLO: str = "hello from TamXOs\n"

proc kmain(u: u64) -> u64 in boot
    sys.write(&HELLO.bytes[0], HELLO.len)
    return 7
end
```

- Auf TamXOs hängt `run` die Bytes an Ihre Sitzung an, und `sys.write` gibt
  zurück, wie viele es genommen hat, höchstens 65536 je Aufruf. Es nimmt Bytes
  nur aus dem eigenen Speicher des Programms – String-Literale, Statics und
  lokale Variablen – und lehnt jeden anderen Bereich mit 0 ab. Die Shell zeigt
  höchstens 64 KiB der Ausgabe eines Laufs und danach die Zeile
  `[output truncated]`.
- `tamxlc run` auf dem Entwicklungsrechner verwirft sie und gibt 0 zurück: Der
  Aufruf geht über einen Slot, das eingebaute Static `sys_services`, das TamXOs
  mit seiner Ausgabeprozedur und `tamxlc` mit einem Stub füllt.

Auf dem Entwicklungsrechner sehen Sie nur `result: 7`. Laden Sie die Datei wie in
der [README](README.md#die-beispiele-ausführen) hoch und führen Sie sie auf
TamXOs aus:

```
tamxos:/# run course/15-hello.tmxl
checked: 1 procedures, 6 statics, text 145 bytes, 0 trust casts
hello from TamXOs
result: 7
```

Die Ausgabe steht vor der Ergebniszeile. `sys.write` gibt hier 18 zurück und auf
dem Entwicklungsrechner 0, daher zählt das nächste Programm seine Ausgabe selbst.

## Eine Tabelle ausgeben

Eine Zahl muss zuerst zu Ziffern werden. Drei Hilfsprozeduren decken Text, Zahlen
und Zeilenenden ab, und eine vierte füllt eine Zahl auf eine Tabellenzelle auf:

```
-- Lesson 15: a multiplication table printed with three helpers; the result is the number of bytes printed (result: 363).
const N: u64 = 9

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

-- Writes v right-aligned in a cell of three characters.
proc print_cell(v: u64) in any
    if v < 10 then print("  ") else print(" ") end
    print_dec(v)
end

proc kmain(u: u64) -> u64 in boot
    print("    |")
    for c in 1 .. N + 1 do print_cell(c) end
    print_line("")
    print("----+")
    for c in 1 .. N + 1 do print("---") end
    print_line("")
    for r in 1 .. N + 1 do
        print_cell(r)
        print(" |")
        for c in 1 .. N + 1 do print_cell(r * c) end
        print_line("")
    end
    return printed
end
```

`print_dec` ist die Ziffernschleife von `report_dec` aus Lektion 9: `n % 10` ist
die letzte Ziffer, `+ '0'` macht sie zu einem Zeichen, `n / 10` ist der Rest. Die
Schleife läuft mindestens einmal, sodass 0 als `0` ausgegeben wird, und 20 Stellen
fassen das größte `u64`. `digits` liegt auf dem Stack des Programms – dessen
eigener Speicher, daher akzeptiert `sys.write` es. Auf TamXOs:

```
    |  1  2  3  4  5  6  7  8  9
----+---------------------------
  1 |  1  2  3  4  5  6  7  8  9
  2 |  2  4  6  8 10 12 14 16 18
  ...
  9 |  9 18 27 36 45 54 63 72 81
```

Jede der 11 Zeilen besteht aus 5 + 9 × 3 Zeichen und einem Zeilenvorschub: 11 × 33
= 363, auf beiden Rechnern. Die Zahl prüft das Layout, nicht die Ziffern; für
diese siehe Zum Ausprobieren.

## Wenn ein Programm schiefgeht

Fügen Sie in `15-hello.tmxl` nach der Zeile mit `sys.write` `var p: @u64 = 0` ein
und ersetzen Sie `return 7` durch `return p^`. Auf dem Entwicklungsrechner gibt
`tamxlc` die `checked:`-Zeile aus und endet ohne Ergebnis: Der Fault beendet den
Prozess. Auf TamXOs prüft `run` jeden Zugriff gegen den Laufpuffer, sodass der
Nullzeiger abgefangen wird, bevor er benutzt wird:

```
tamxos:/# run course/15-hello.tmxl
checked: 1 procedures, 6 statics, text 194 bytes, 0 trust casts
hello from TamXOs
fault: bounds at 0x0
```

`test`, das nur Admins wie `tam` benutzen dürfen, übersetzt dieselbe Datei ohne
die Prüfungen, und dann löst der Prozessor den Seitenfehler aus:

```
tamxos:/# test course/15-hello.tmxl
checked: 1 procedures, 6 statics, text 107 bytes, 0 trust casts
hello from TamXOs
fault: #PF at 0x... (address 0x0)
```

Die Meldung zu einem Prozessor-Fault nennt die Exception – `#DE` Division durch null (Vektor 0), `#UD`
ungültige Instruktion (6), `#GP` allgemeine Schutzverletzung (13), `#PF`
Seitenfehler (14), andere als `#` und die Nummer – und die Adresse der
fehlerhaften Instruktion, die davon abhängt, wohin der Kernel das Programm gelegt
hat; ein Seitenfehler fügt die zugegriffene Adresse hinzu. Die Ausgabe bleibt, und
der Kernel läuft weiter.

Setzen Sie stattdessen `loop end` vor `return 7`, und die Sitzung zeigt `hello
from TamXOs` und zehn Sekunden später `timeout after 10 s`. `tamxlc run` hat kein
Zeitlimit; beenden Sie es auf dem Entwicklungsrechner mit Strg+C.

`run` ruft das Programm auf einem eigenen Stack auf, am oberen Ende des
Laufpuffers, in dem das Programm liegt, und sichert, wohin es zurückkehren soll;
ein Fault im Code des Programms oder ein Timer-Tick, der es dort nach dem Limit
antrifft, kehrt dorthin zurück. Ein Fault im Kernel, auch in einem Dienst, den das
Programm aufgerufen hat, hält TamXOs weiterhin an.

## Der eingeschränkte Modus

`run` führt das Programm in Ring 0 im Adressraum des Kernels aus; TamXOs hat keine
Prozesse und absichtlich keinen Speicherschutz zwischen einem Programm und dem
Kernel. Die einzige Mauer ist der Checker: `run` prüft in einem eingeschränkten
Modus, und `tamxlc check --restricted` und `tamxlc run --restricted` tun auf dem
Entwicklungsrechner dasselbe. Sieben Konstrukte sind dort Fehler:

| Konstrukt | Meldung | Was es erlauben würde |
| --- | --- | --- |
| `trust T e` | `trust is not allowed in a run program` | jede Zahl als Zeiger, in den Kernel oder auf ein Gerät |
| ein Typ `port@T`, `mmio@T` oder `phys@T` | `port@, mmio@ and phys@ are not allowed in a run program` | I/O-Ports, Geräte- und physischer Speicher |
| `asm proc` | `asm procedures are not allowed in a run program` | jede Instruktion |
| `handler` | `handlers are not allowed in a run program` | einen Interrupt-Eintritt, der dem Kernel gehört |
| ein `cpu`-Intrinsic außer `cpu.pause` | `cpu intrinsics are not allowed in a run program` | `cli`, `hlt`, eine neue IDT, Seitentabelle oder MSR |
| die Namen `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap` | `the built-in statics are not available in a run program` | den Slot umzuschreiben, über den `sys.write` aufruft, um jede Adresse aufzurufen, oder die Grenzen und den Trap der Prüfungen weiter unten |
| ein anderes Ganzzahl-Literal als 0 als Zeiger, auch in Initialisierern | `integer literals cannot become pointers in a run program` | `static p : @u8 = 0xB8000`, ein ohne `trust` gefälschter Zeiger |

Setzen Sie `cpu.cli()` an den Anfang von `kmain` in `15-table.tmxl` und führen Sie
die Datei mit `tamxlc run --restricted` aus:

```
error: ../docs/course/examples/15-table.tmxl:41: cpu intrinsics are not allowed in a run program
```

`cli` schaltet Interrupts aus und damit den Timer-Tick, der das Zeitlimit
durchsetzt: `cpu.cli()` und eine Endlosschleife würden TamXOs für immer anhalten.
Eine Verletzung ist ein Compile-Fehler, und nichts läuft; der Checker meldet die
erste, auf die er trifft, beheben Sie sie also und prüfen Sie erneut. Erlaubt
sind die Zeiger `@T`, `frame@T` und `secret@T`, 0 als Nullzeiger, Arenen mit
ihren Zeigern `A@T`, `arena.new`, `arena.used`, `arena.reset` und `A[i]` (M14,
Lektion 16), `mem.copy`, `mem.set`, `sys.write`, `cpu.pause` (ein Hinweis für
Warteschleifen), `embed` und `secret`.

Die Host-Tests aus Lektion 10 sind Kernel-Code und benutzen `trust`,
Hardware-Spaces und `cpu`-Intrinsics, daher weist `run` sie ab. `test <file>` (wie
in `test kernel/tests/pci_test.tmxl`) ist derselbe Befehl, uneingeschränkt geprüft,
mit denselben Fault-Meldungen und demselben Zeitlimit; `scripts/dev-test.ps1`
benutzt ihn, und `tamxlc run` ohne `--restricted` ist sein Gegenstück.
Uneingeschränkter Code kann alles, was der Kernel kann, daher dürfen nur
Admins `test` benutzen; andere Nutzer bekommen `test: permission denied: for
admins only`. `run` dagegen steht seit M16 jedem Nutzer offen, und der nächste
Abschnitt zeigt, dass ein Programm, das darauf angelegt ist, aus seinen Prüfungen
auszubrechen, es kann; Logins gehören daher nur Personen, denen Sie das ganze
System anvertrauen.

### Was der Checker nicht aufhalten kann

Bis M42 hatte TamXL in der Sprache keine Grenzprüfungen: `a[i]` auf einem Array
mit vier Elementen mit `i` gleich einer Million ließ sich übersetzen und lief.
Seit M42 wird ein solcher Index in jedem Programm geprüft und hält es mit
`fault: index` an (Lektion 18), aber `p[i]` auf einem ehrlichen Zeiger oder
`mem.copy` mit einer zu großen Anzahl lassen sich weiterhin übersetzen. Seit
M11b (ADR 0017) fügt `run` dem erzeugten Code dafür eine zweite Prüfung hinzu: Jeder
Speicherzugriff des Programms – ein Laden oder Speichern über ein Feld, ein
Element oder `^`, beide Bereiche von `mem.copy` und `mem.set` – muss im Laufpuffer
liegen, der Code, Daten und Stack des Programms enthält. Ein Zugriff außerhalb
findet nie statt; das Programm endet mit `fault: bounds at 0x...` und der Adresse,
die es versucht hat, und der Kernel läuft weiter. Auch der Nullzeiger in
`15-hello.tmxl` oben endet so, als `fault: bounds at 0x0`; `test` übersetzt ohne
die Prüfungen und zeigt weiterhin den Seitenfehler, und `tamxlc run --restricted`
beendet den Prozess bei der ersten Verletzung, wie bei einem Fault. Ungeprüft
bleibt ein Index über einen Zeiger, der innerhalb des Laufpuffers in einem anderen
eigenen Array des Programms landet: Diese Prüfung begrenzt Speicher, nicht
Objekte. Dieselbe Lücke bedeutet, dass ein Programm, das darauf angelegt ist
auszubrechen – indem es die Grenz-Slots oder eine Rücksprungadresse über einen
Zeiger überschreibt –, es kann; die Prüfungen fangen Fehler ab, keine Angriffe.

## Zum Ausprobieren

- Ersetzen Sie in `15-hello.tmxl` den Rumpf von `kmain` durch
  `return 7 + sys.write(&HELLO.bytes[0], HELLO.len)`: `result: 7` mit `tamxlc run`,
  `result: 25` auf TamXOs.
- Ein Static `sys` eines Record-Typs mit einem Feld
  `write : proc(@u8, u64) -> u64` verdeckt den Namensraum, wie es eine lokale
  Variable namens `cpu` tut, und `sys.write(p, n)` ruft dann dieses Feld auf.
  Richten Sie es wie in Lektion 9 auf einen Aufnahmepuffer, und der
  Entwicklungsrechner prüft auch die Ziffern.

## Übungen

**15.1** Schreiben Sie `print_hex(v: u64, digits: u64)`, das die niedrigsten
`digits` Hex-Ziffern von `v` (1 bis 16) mit führenden Nullen und Kleinbuchstaben
schreibt, und damit `dump(p: @u8, n: u64)`, das `n` Bytes im Format des
`hexdump`-Befehls der Shell ausgibt: 16 Bytes pro Zeile, jede Zeile mit dem
Offset ihres ersten Bytes als vier Hex-Ziffern und einem Doppelpunkt, dann jedes
Byte als Leerzeichen und zwei Hex-Ziffern. Geben Sie `"hello from TamXOs\n"` aus
und liefern Sie die Anzahl der ausgegebenen Bytes zurück. Erwartetes Ergebnis: 66.

**15.2** Dieses Programm gibt wie `kernel/arch/x86/uart.tmxl` über COM1 aus:

```
-- Exercise 15.2: prints a line through COM1 as the kernel does and sums its bytes; run rejects it.
static com1 : port@u8 = 0x3F8

proc kmain(u: u64) -> u64 in boot
    bda = trust @u16 0x400                  -- the BIOS data area: its first word is the COM1 port
    if bda^ != 0x3F8 then return 0 end
    t0 = cpu.rdtsc()
    s = "restricted\n"
    var sum: u64 = 0
    for i in 0 .. s.len do
        while com1[5] & 0x20 == 0 do cpu.pause() end
        com1[0] <- s.bytes[i]
        sum <- sum + s.bytes[i] as u64
    end
    if cpu.rdtsc() - t0 > 1000000000 then return 1 end    -- slower than about a second
    return sum
end
```

Prüfen Sie es mit `--restricted` (führen Sie es nie ohne aus: Es berührt
Hardware), notieren Sie jede Meldung und ihre Regel und schreiben Sie es um, bis
der Checker es akzeptiert, wobei die Zeile über `sys.write` ausgegeben wird.
Erwartetes Ergebnis: 1091.

**15.3** Eine Collatz-Folge geht von `n` zu `n / 2` für gerades `n` und zu
`3 * n + 1` für ungerades `n`. Sie hat für jeden Startwert, den jemand
ausprobiert hat, 1 erreicht, aber niemand hat bewiesen, dass sie es immer tut,
sodass `while n != 1` womöglich nie endet. Schreiben Sie
`collatz_steps(n: u64, limit: u64) -> u64` mit einer `for`-Schleife über höchstens
`limit` Schritte, das `limit` zurückgibt, wenn 1 nicht erreicht wurde. Geben Sie
für die Startwerte 1 bis 100000 und ein Limit von 1000 alle 10000 Startwerte eine
Fortschrittszeile mit dem Startwert der bisher meisten Schritte aus,
`10000: best 6171 with 261 steps`, und am Ende `capped: K`, die Anzahl der
Startwerte, die das Limit erreichten. Liefern Sie die Summe aller Schrittzahlen
zurück. Erwartetes Ergebnis: 10753840.

Lösungen: [Anhang](appendix-solutions.md#lektion-15).

Siehe auch: [intrinsics.md](../language/intrinsics.md#sys) ·
[tooling.md](../language/tooling.md#der-compiler-auf-tamxos) ·
[checker.md](../language/checker.md#eingeschränkter-modus) ·
`docs/decisions/0016-safe-run.md` · `docs/kernel/m11-design.md`
