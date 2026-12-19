# Stil

*Deutsche Fassung von [docs/language/style.md](../../language/style.md); das englische Original ist maßgeblich.*

Diese Seite sammelt die Konventionen, denen die TamXOs-Quellen folgen. Der
Compiler erzwingt keine davon; sie halten den Kernel lesbar und testbar und
entsprechen dem, was die vorhandenen Module tun. Die projektweiten Regeln in
[CONTRIBUTING.md](../CONTRIBUTING.md) gelten ebenfalls: überall Englisch, LF-Zeilenenden, ein
sachlicher Satz je Kommentar.

## Dateien

- Ein Modul je Datei, nach seinem Gegenstand benannt: `serial.tmxl`, `pci.tmxl`,
  `net/tcp.tmxl`. Tests heißen `tests/<module>_test.tmxl` und liegen neben dem
  Code, den sie testen.
- Jede Datei beginnt mit einem einzeiligen Kommentar, der sagt, was das Modul
  ist:

  ```
  -- PCI configuration space through ports 0xCF8/0xCFC and a bus scan into a fixed device table.
  ```

- Danach, in dieser Reihenfolge: die `use`-Zeilen, Konstanten, Records,
  Statics, Prozeduren. Ein Modul `use`t, was es aufruft; da jede Datei nur
  einmal gelesen wird, kosten wiederholte Verwendungen nichts.

## Kommentare

- Ein Kommentar ist ein sachlicher Satz. Er sagt, warum oder was ein Leser
  dem Code nicht ansehen kann, nicht, was die nächste Zeile tut.
- Prozeduren, die eine Erklärung brauchen, erhalten einen Kommentar direkt
  darüber; ebenso Statics und Record-Felder mit nicht offensichtlicher
  Bedeutung:

  ```
  -- Records one present function in the table; returns false when no function answers.
  proc pci_scan_function(bus: u8, dev: u8, func: u8) -> bool in boot
  ```

## Namen

| Art | Konvention | Beispiele |
| --- | --- | --- |
| Prozeduren, Statics, Lokale, Felder | `snake_case`, Prozeduren und Statics mit dem Modul als Präfix | `serial_putc`, `pci_devices`, `tcp_now` |
| Konstanten | `UPPER_SNAKE_CASE` mit dem Modulpräfix | `PCI_MAX_DEVICES`, `TCP_MSS`, `LSR_THR_EMPTY` |
| Records | `PascalCase` | `PciDevice`, `TcpConn`, `IrqFrame` |
| Handler | der Zweck des Vektors | `pit_tick`, `exc_page_fault` |

Da alle globalen Namen einen Namensraum teilen, hält das Modulpräfix sie
auseinander.

## Layout

- Eingerückt wird mit vier Leerzeichen; Blöcke schließen mit `end` auf der
  Einrückung der Anweisung, die sie geöffnet hat.
- Statics und Record-Felder setzen Leerzeichen um den Doppelpunkt, und die
  Felder eines Records richten ihre Doppelpunkte aus; Parameter und Lokale
  nicht:

  ```
  static pci_device_count : u64

  record GdtPointer
      limit : u16
      base  : u64
  end

  proc pci_read16(bus: u8, dev: u8, func: u8, offset: u8) -> u16 in any
  ```

- Kurze Wächter bleiben in einer Zeile: `if n == 0 then break end`,
  `if shell_need_fs(s) then return end`.
- Lange Ausdrücke werden innerhalb von Klammern umbrochen, dem einzigen Ort,
  an dem ein Zeilenumbruch die Anweisung nicht beendet.
- Neuer Code ändert einen Wert an Ort und Stelle mit einer
  zusammengesetzten Zuweisung, `n += 1` und `flags |= BIT`, statt mit
  `n <- n + 1`; vorhandener Code behält seine Form, denn eine Runde
  schreibt keinen Code auf ein neues Merkmal um (ADR 0155).
- Ein Label benennt eine Schleife nur, wo `break` oder `continue` es
  braucht, klein geschrieben wie eine lokale Variable:
  `outer: for i in 0 .. n do`.

## Typen und Werte

- `u64` ist der Standard für Anzahlen, Größen, Indizes und
  Schleifenzähler: Literale und `for`-Bereiche mit Literal als Anfang sind
  `u64`, andere Typen brauchen daher Umwandlungen.
- Schmale Typen (`u8`, `u16`, `u32`, `u16be`, `u32be`) beschreiben Speicher:
  Record-Felder, Puffer, Hardware-Register. An der Grenze mit `as`
  umwandeln, wie in `d.device <- (id >> 16) as u16`.
- Über einen `frame@`-Zeiger nicht in ein schmales vorzeichenbehaftetes
  Lokal schreiben und das Lokal dann lesen (das verbleibende bekannte
  Problem der Code-Generierung,
  [codegen.md](codegen.md#bekannte-probleme)); ein einfaches `<-` ist
  unbedenklich.
- Magische Zahlen werden Konstanten: `const PCI_REG_BAR0: u8 = 0x10`.
- „Kein Wert“ ist eine benannte Sentinel-Konstante (`TCP_NONE`, `SRC_NONE`,
  beide `0xFFFFFFFFFFFFFFFF`) oder der Null-Zeiger `0`.
- `trust` gehört an die Grenze, an der eine Adresse in die typisierte Welt
  eintritt oder sie verlässt (`fb_init_raw(trust mmio@u32 info.fb_addr,
  ...)`), nicht verstreut durch den Code. Jedes `trust` wird vom Build
  gezählt.

## Speicher: statische Puffer

Die Sprache alloziert nie implizit. Module besitzen ihren Speicher als
Statics, deren Größe Konstanten festlegen, und kleine Scratch-Arrays sind
Lokale:

```
const PCI_MAX_DEVICES: u64 = 32
static pci_devices : [PciDevice; 32]
static pci_device_count : u64

proc serial_put_dec(v: u64) in any
    var digits: [u8; 20]            -- scratch on the stack, zeroed when declared
    ...
end
```

- Eine Tabelle ist ein statisches Array mit einem Zähler-Static; fehlender
  Platz wird gemeldet, nie stillschweigend überschrieben (`if
  pci_device_count >= PCI_MAX_DEVICES then return true end`).
- Zur Laufzeit gebaute Strings sind ein Zeiger und eine Länge (`p: @u8,
  n: u64`); `str` ist für Literale und eingebettete Dateien und wird als
  `&s.bytes[0], s.len` weitergereicht.
- Ergebnisse, die nicht in den Rückgabewert passen, laufen über
  Ausgabeparameter: `out_len^ <- n` mit `out_len: @u64`.
- Erfolg ist ein `bool`-Ergebnis; der Aufrufer reicht `false` weiter.

## Kontexte

- Start-up-Code ist `in boot` und heißt meist `<module>_init`; `kmain`
  ruft ihn auf.
- Alles, was ein Handler erreichen könnte, und aller Bibliothekscode ist
  `in any`. Da `in any`-Code nur `in any`-Code aufrufen kann, sind
  Hilfsfunktionen wie die serielle Ausgabe von Anfang an `in any`.
- Handler bleiben kurz: zählen, quittieren, die Arbeit an
  `in any`-Prozeduren übergeben (`irq_default`, `exception_report`).

## Diagnose: _print und _selftest

- `<module>_print()` schreibt den Zustand eines Moduls in einem festen,
  mit grep auffindbaren Format auf die serielle Konsole (`pci_print`,
  `net_print`); `main.tmxl` ruft sie beim Start auf.
- `<module>_selftest() -> bool` prüft das Modul auf dem laufenden System;
  `selftest_run` in `main.tmxl` meldet jedes Ergebnis, und `scripts/smoke.ps1`
  liest die Marker aus dem Container-Log.

## Hooks für Tests

Abhängigkeiten, die ein Test ersetzen muss, werden über prozedurtypisierte
Statics mit einem harmlosen Standard namens `<name>_unset` erreicht:

```
proc tcp_output_unset(dst: u32, seg: @u8, len: u64) -> bool in any
    return false
end

-- Source of initial sequence numbers; net_init points it at the random pool.
static tcp_random : proc() -> u32 = tcp_random_unset
```

Der Kernel richtet die Hooks bei der Initialisierung auf die echten
Implementierungen (`tcp_random <- net_random_u32`); ein Host-Test richtet sie
auf mitschneidende oder im Speicher liegende Ersatzimplementierungen
(`shell_test.tmxl` installiert `cap_write` als Ausgabe der Shell und eine
RAM-Disk als Blockgerät). Objekte mit mehreren Instanzen tragen ihre Hooks
als Record-Felder (`Shell.write`).

## Host-Tests

- `kmain(u: u64) -> u64 in boot` gibt bei Erfolg 0 zurück und je
  fehlgeschlagener Prüfung eine eigene Zahl: `if pci_address(0, 0, 0, 0) !=
  0x80000000 then return 1 end`.
- Tests berühren nie Hardware; sie zeichnen in statische Arenen, lesen von
  RAM-Disks und ersetzen Allokatoren durch Stubs (`tests/pmm_stub.tmxl`).
- Jeder Test prüft ein Modul und läuft unverändert auf dem Entwicklungsrechner
  (`tamxlc run`) und auf TamXOs (`run`) ([tooling.md](tooling.md#host-tests)).

Siehe auch: [tooling.md](tooling.md) · [declarations.md](declarations.md) ·
[types.md](types.md) · [CONTRIBUTING.md](../CONTRIBUTING.md)
