*Deutsche Fassung von [docs/course/09-procedure-values-and-hooks.md](../../course/09-procedure-values-and-hooks.md); das englische Original ist maßgeblich.*

# Lektion 9 – Prozedurwerte und Hooks

**Ziel:** Prozeduren als Werte weitergeben, in Variablen, Statics und
Tabellen halten und das *Hook*-Muster des Kernels verwenden, mit dem ein Test
Hardware gegen RAM austauschen kann, ohne den getesteten Code zu ändern.

Zur Erinnerung: Das Ergebnis eines Programms ist der Rückgabewert von
`proc kmain(u: u64) -> u64 in boot` (Lektion 1). Kontexte sind Thema von
Lektion 3, Zeiger von Lektion 6.

## Prozedurtypen

`proc(T1, T2) -> R in ctx` ist der Typ der Adresse einer Prozedur. `-> R`
und `in ctx` sind optional; der Kontext ist standardmäßig `any`. Wer eine
Prozedur nennt, ohne sie aufzurufen, erhält ihren Wert, und ein Wert vom
Prozedurtyp wird wie eine Prozedur aufgerufen:

```
-- Lesson 9: procedures as values in parameters, locals and statics (result: 30).
static values : [u64; 4] = [1, 2, 3, 4]
static step : proc(u64) -> u64 = double

proc double(x: u64) -> u64 in any
    return x * 2
end

proc square(x: u64) -> u64 in any
    return x * x
end

proc apply_twice(f: proc(u64) -> u64, x: u64) -> u64 in any
    return f(f(x))
end

-- Replaces each of the n values at a by f of the value.
proc map(a: @u64, n: u64, f: proc(u64) -> u64) in any
    for i in 0 .. n do
        a[i] <- f(a[i])
    end
end

proc kmain(u: u64) -> u64 in boot
    if apply_twice(double, 5) != 20 then return 100 end
    if apply_twice(square, 3) != 81 then return 101 end
    if step(7) != 14 then return 102 end
    step <- square
    if step(7) != 49 then return 103 end
    var f = double                -- a local of type proc(u64) -> u64
    f <- square
    map(&values[0], 4, f)
    return values[0] + values[1] + values[2] + values[3]
end
```

- Parameter (`f` in `apply_twice`), lokale Variablen (`var f = double`),
  Statics (`step`), Record-Felder und Array-Elemente können Prozedurwerte
  halten.
- Ein Static vom Prozedurtyp darf mit einem Prozedurnamen initialisiert
  werden; alles Weitere wird zur Laufzeit mit `<-` gesetzt.
- Eine Prozedur passt zu einem Prozedurtyp, wenn die Parameter- und
  Ergebnistypen gleich sind und ihr Kontext `any` oder der Kontext des Typs
  ist. Eine `in any`-Prozedur passt daher zu jedem Typ mit der richtigen
  Signatur.
- Ein Prozedurwert ist nur eine Adresse. Er erfasst nichts – es gibt keine
  Closures –, sodass jeder Zustand, den er braucht, in Statics liegt oder
  über seine Parameter hereinkommt.

## Hooks

Code, den ein Test ersetzen können muss, wird über ein Static vom
Prozedurtyp erreicht, einen *Hook*, mit einem harmlosen Standardwert namens
`<name>_unset`. Aus dem TCP-Modul des Kernels:

```
proc tcp_random_unset() -> u32 in any
    return 0
end

-- Source of initial sequence numbers; net_init points it at the random pool.
static tcp_random : proc() -> u32 = tcp_random_unset
```

Beim Start lenkt der Kernel den Hook auf die echte Implementierung
(`tcp_random <- net_random_u32`). Ein Test lenkt ihn stattdessen auf einen
Ersatz. So führen die Host-Tests des Kernels Code aus, der normalerweise
Hardware braucht:

- `kernel/tests/shell_test.tmxl` gibt einer Shell-Instanz eine
  mitschneidende Ausgabeprozedur, `cap_write`, und prüft jedes Byte, das die
  Shell schreibt;
- derselbe Test setzt `blk_read <- ram_read` und `blk_write <- ram_write`,
  sodass das Dateisystem auf einem 2 MiB großen statischen Array statt auf
  einer virtio-Platte läuft.

Objekte mit mehreren Instanzen tragen ihre Hooks als Record-Felder: Jede
`Shell` hat ein Feld `write : proc(@u8, u64)`, und `s.write(p, n)` ruft es
auf. Über SSH zeigt dieses Feld auf den Code, der Bytes an Ihr Terminal
sendet.

Das folgende Beispiel hat beide Seiten in einer Datei: ein kleines Modul, das
eine Temperatur über einen Ausgabe-Hook meldet, und einen Test, der einen
Mitschnittpuffer einsetzt und den Text prüft.

```
-- Lesson 9: an output hook with a harmless default, pointed at a capturing stand-in as the kernel tests do (result: 0).

-- Module side: all output goes through this hook; the default throws it away.
static report_write : proc(@u8, u64) = report_write_unset

proc report_write_unset(p: @u8, n: u64) in any
end

proc report_str(s: str) in any
    if s.len != 0 then report_write(&s.bytes[0], s.len) end
end

proc report_dec(v: u64) in any
    var digits: [u8; 20]
    var n = v
    var i: u64 = 20
    loop
        i <- i - 1
        digits[i] <- (n % 10) as u8 + '0'
        n <- n / 10
        if n == 0 then break end
    end
    report_write(&digits[i], 20 - i)
end

-- The code under test writes one line such as "temp 21 C".
proc report_temp(t: u64) in any
    report_str("temp ")
    report_dec(t)
    report_str(" C\n")
end

-- Test side: a capture buffer that the hook fills.
const CAP_MAX: u64 = 64

static cap : [u8; 64]
static cap_len : u64

proc cap_write(p: @u8, n: u64) in any
    for i in 0 .. n do
        if cap_len < CAP_MAX then
            cap[cap_len] <- p[i]
            cap_len <- cap_len + 1
        end
    end
end

-- True when the capture holds exactly the bytes of s.
proc cap_is(s: str) -> bool in any
    if cap_len != s.len then return false end
    for i in 0 .. s.len do
        if cap[i] != s.bytes[i] then return false end
    end
    return true
end

proc kmain(u: u64) -> u64 in boot
    report_temp(5)
    if cap_len != 0 then return 1 end
    report_write <- cap_write
    report_temp(21)
    if not cap_is("temp 21 C\n") then return 2 end
    cap_len <- 0
    report_temp(0)
    if not cap_is("temp 0 C\n") then return 3 end
    cap_len <- 0
    report_dec(18446744073709551615)
    if not cap_is("18446744073709551615") then return 4 end
    return 0
end
```

Das erste `report_temp(5)` geht an den Standard-Hook und verschwindet; nach
`report_write <- cap_write` landet jedes Byte in `cap`. `report_dec` baut die
Ziffern rückwärts in einem lokalen Array auf und reicht den gefüllten Teil an
den Hook weiter – `&digits[i]` ist ein `frame@u8`, das an einen
`@u8`-Parameter übergeben wird, was erlaubt ist, weil der Hook die Bytes
verwendet, bevor `report_dec` zurückkehrt.

Das Ergebnis ist 0, weil das Programm als Test geschrieben ist: Jede Prüfung
gibt bei einem Fehlschlag ihre eigene Nummer zurück. Lektion 10 macht diesen
Stil ausdrücklich.

## Zum Ausprobieren

- Weisen Sie in `09-hooks.tmxl` `report_write <- report_str` zu. Die Meldung
  lautet `expected proc(@u8, u64), found proc(str)`.
- Deklarieren Sie in `09-procvalues.tmxl` `proc triple(x: u64) -> u64 in boot`
  und schreiben Sie `step <- triple`. Die Meldung lautet
  `expected proc(u64) -> u64, found proc(u64) -> u64 in boot`: Der Typ von
  `step` bedeutet `in any`.
- Fügen Sie eine Prüfung hinzu, dass `report_temp(100)` den Text
  `"temp 100 C\n"` erzeugt.

## Übungen

**9.1** Schreiben Sie `count_if(a: @u64, n: u64, pred: proc(u64) -> bool) -> u64`
und zwei Prädikate, `is_even` und `is_big` (größer als 10). Geben Sie für das
statische Array `[3, 12, 7, 20, 8, 15]`
`count_if(..., is_even) * 10 + count_if(..., is_big)` zurück. Erwartetes
Ergebnis: 33.

**9.2** Füllen Sie eine statische Tabelle `[proc(u64, u64) -> u64; 4]` zur
Laufzeit mit Prozeduren für Addition, Subtraktion, Multiplikation und
Division. Lassen Sie dann ein kleines Programm laufen: Es beginnt mit 7 und
wendet in dieser Reihenfolge an: 5 addieren, mit 3 multiplizieren, 4
subtrahieren und durch 2 teilen, jeden Schritt aus der Tabelle über einen
Opcode genommen, der in einem statischen Array steht. Erwartetes Ergebnis: 16.

**9.3** Schreiben Sie eine Modulseite mit einem Hook
`clock_now : proc() -> u64`, dessen Standardwert 0 liefert, und
`timeout_expired(start: u64, limit: u64) -> bool`. Schreiben Sie dann eine
Testseite mit einer falschen Uhr, die ein vom Test gesetztes Static
zurückgibt, und prüfen Sie vier Situationen mit unterschiedlichen
Fehlernummern. Erwartetes Ergebnis: 0.

Lösungen: [Anhang](appendix-solutions.md#lektion-9).

Siehe auch: [types.md](../language/types.md#prozedurtypen) ·
[style.md](../language/style.md#hooks-für-tests) ·
[tooling.md](../language/tooling.md#host-tests)
