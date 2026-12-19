*Deutsche Fassung von [docs/language/overview.md](../../language/overview.md); das englische Original ist maßgeblich.*

# TamXL – Überblick

TamXL, die TamX Language, ist die Systemsprache, in der TamXOs geschrieben
ist; das X steht für cross, wie bei Cross-Compiler (Dateien `.tmxl`,
Compiler `tamxlc`; bis M16 hieß sie mylang mit Dateien `.ml`). Version 0 ist das, was der
Seed-Compiler implementiert: ein kleiner imperativer Kern aus Ganzzahlen,
eigenen benannten Ganzzahltypen, Records, getaggten Unions, Zeigern, Arenen
und Prozeduren, der direkt zu x86-64-Maschinencode
übersetzt wird, ohne Assembler, Linker oder Laufzeitsystem von außen. Zwei
Ideen tragen den Entwurf: **Spaces** legen fest, wo Bytes liegen, **Kontexte**
legen fest, wann Code läuft; eine Arena ist beides, ein Space, dessen
**Lebensdauer** ein Kontext ist. Ein drittes Label, **secret**, markiert Werte,
deren Laufzeit nichts verraten darf. Diese Seite ist das Inhaltsverzeichnis der
Referenz und eine einseitige Tour. Wo eine Seite und der Compiler
voneinander abweichen, hat der Compiler (`seed/src/lang/`, `kernel/tamxl/`)
recht.

## Seiten

| Seite | Inhalt |
| --- | --- |
| [lexical.md](lexical.md) | Zeichen, Kommentare, Zeilenumbrüche und Klammern, Bezeichner, Schlüsselwörter, Literale, Escapes, Satzzeichen |
| [grammar.md](grammar.md) | die gesamte Grammatik in EBNF, Operatorrangfolge, Parserfehler |
| [types.md](types.md) | Ganzzahlen, benannte Ganzzahltypen, `bool`, Zeiger und Spaces, `frame@`, `str`, Records, getaggte Unions, Arrays, Prozedurtypen, Kontexte, Arenen und Lebensdauern, Big-Endian-Ablage, `secret`-Werte |
| [declarations.md](declarations.md) | `use`, `type`, `record`, `union`, `const`, `static` und Initialisierer, Wurzeln, `arena`, `proc`, `kmain`, `asm proc`, `handler`, `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`, `sys_high`, `sys_trap` |
| [statements.md](statements.md) | `=` und `var`, Mutation mit `<-`, Aufrufe, `if` mit der is-Bindung, `match` mit Mehrfach-Fall-Armen und auf Ganzzahlen und Bools mit Bereichen, `while`, `loop`, `for` mit `..=`, `by` und `reverse`, `locked`, `enter`, `break`, `continue`, `return` |
| [expressions.md](expressions.md) | Typisierung von Literalen, Operatoren, Places und `&`, Aufrufe, Union-Literale, `is`, `as`, `trust`, Fortpflanzung von Secret-Werten, `sizeof`, `embed`, Konstantenfaltung |
| [checker.md](checker.md) | was der Checker erzwingt und was nicht, einschließlich des vollständigen `match`, der benannten Ganzzahltypen, der Arenen und Lebensdauern, der konstanten Indizes und des eingeschränkten Modus von Run-Programmen, mit jeder Fehlermeldung |
| [codegen.md](codegen.md) | Aufrufkonvention, Stack-Frames, Loads und Stores je Space, Union-Layout, `match`, `is` und die is-Bindung, Arenen, der Aufruf `sys.write`, die Sandbox-Prüfungen von Run-Programmen, Einstiegs-Stubs, Image-Layout, bekannte Probleme |
| [intrinsics.md](intrinsics.md) | die Built-ins `cpu.*`, `mem.*`, `sys.*`, `atomic.*` und `arena.*` mit Signaturen und Expansionen |
| [asm.md](asm.md) | der Assembler-Dialekt des Boot-Codes und der `asm proc`-Rümpfe |
| [asm-a64.md](asm-a64.md) | der AArch64-Dialekt desselben Assemblers, für `asm proc`-Rümpfe auf aarch64 |
| [tooling.md](tooling.md) | `tamxlc build/check/run` und `--restricted`, `tamxos.toml`, die Shell-Befehle `parse`, `check`, `build`, `install`, `run`, `test`, Faults und das Zeitlimit von `run`, Host-Tests |
| [style.md](style.md) | die Konventionen des Projekts: Namen, Kommentare, statische Puffer, Hooks, `_print` und `_selftest`, Tests |

## Spaces

Jeder Zeigertyp benennt den Space, in dem sein Ziel liegt, und der Space
bestimmt den Maschinencode:

| Typ | Space | Zugriff |
| --- | --- | --- |
| `@T` = `mem@T` | RAM | gewöhnliche Loads und Stores |
| `port@T` | x86-I/O-Ports | `in` und `out` mit der Breite von `T` |
| `mmio@T` | Geräteregister | jeder Zugriff wird genau einmal und in Reihenfolge erzeugt |
| `phys@T` | physische Adressen | überhaupt kein Zugriff, bis konvertiert wird |
| `frame@T` | lokale Variablen und Parameter | wie `mem@`, darf aber den Aufruf nicht überleben |
| `guest@T` | der Speicher eines Gastes des Hypervisors | kein Zugriff; eine Prozedur kopiert den Wert einmal heraus (ADR 0088) |
| `A@T` | die Arena `A` | wie `mem@`, aber nur in Code der Lebensdauer der Arena |

Spaces vermischen sich nie: ein `mmio@u32` ist kein `@u32`, und kein Zeiger
ist eine Ganzzahl. `trust T expr` ist der einzige Weg hinüber, und der
Compiler zählt jede Verwendung; die Zahl erscheint in jedem Build. Siehe
[types.md](types.md#zeiger-und-spaces).

## Kontexte

Jede Prozedur läuft in einem Kontext: `boot` (Systemstart), `irq`
(Interrupt-Handler), `thread`, `any` (der Standard), `core` (Code auf den
anderen Kernen der Maschine, der nur `in core` deklarierte Statics erreicht),
`worker` (die Threads eines Programms, die nur `shared` deklarierte Statics
über `atomic.*` und von einer Sperre bewachte Statics innerhalb von `locked`
erreichen), die Lebensdauer einer Arena oder eine Domain (ein Teil, den immer
nur ein Kern zugleich ausführt und dessen Statics und Prozeduren nur ihr Code
und `enter`-Blöcke erreichen). Eine Prozedur darf Prozeduren ihres eigenen Kontexts und
`in any`-Prozeduren aufrufen; zusätzlich darf `boot` `thread` aufrufen, und
beide dürfen in eine Lebensdauer aufrufen. Ein Handler kann also keinen Code
erreichen, der nur beim Boot laufen darf, und aus `irq`- oder `any`-Code
erreicht nichts eine Lebensdauer. `kmain` läuft `in boot`, jeder `handler`
`in irq`. Siehe [types.md](types.md#kontexte).

## Secret-Werte

`secret u8`, `secret u64` und `secret bool` markieren Werte, die weder eine
Verzweigung steuern noch Speicher indizieren noch in eine Division eingehen
dürfen, weil die Laufzeit solchen Codes von ihnen abhinge – Schlüssel und
abgeleitete Werte in kryptografischem Code. `secret@T` zeigt auf
Secret-Elemente im RAM. Das Label folgt den Werten durch Operatoren, Loads
und typisierte Parameter und Ergebnisse; `trust T k` deklassifiziert, das
Speichern an einen einfachen Ort oder das Übergeben eines `secret@T` für
einen `@T`-Parameter ist erlaubt, und der Build zählt alle drei. Der
erzeugte Code ist mit und ohne Label derselbe. Siehe
[types.md](types.md#secret-werte).

## Benannte Ganzzahltypen

`type BlobIndex = u64` deklariert einen Ganzzahltyp, der Layout und Code von
`u64` hat, sich aber weder mit `u64` noch mit einem anderen über `u64`
deklarierten Typ mischt: Einen `ProcIndex` zu übergeben, wo ein `BlobIndex`
erwartet wird, ist ein Übersetzungsfehler an der Stelle der Vermischung, und
`as` ist die gewollte Konversion. Siehe
[types.md](types.md#benannte-ganzzahltypen).

## Arenen

`arena nodes : [Node; 4096] in compile` deklariert statischen Speicher für 4096
`Node` mit einem Füllzähler, im Besitz der Lebensdauer `compile` (ADR 0020).
`arena.new(nodes)` nimmt das nächste Element, genullt, als `nodes@Node` oder 0,
wenn die Arena voll ist, und `arena.reset(compile)` leert alle Arenen der
Lebensdauer auf einmal – Bump-Allokation ohne Heap. Der Checker hält jeden
Zeiger in `compile` in Prozeduren `in compile` und `in any`, erlaubt die
Allokation nur `in compile` und den Reset nur in `thread`- und
`boot`-Prozeduren, und der Reset nullt die Statics, die solche Zeiger halten.
So überlebt kein Zeiger einen Reset, kein Interrupt-Handler erreicht eine
Arena, und der erzeugte Code braucht weder ein Lock noch eine Prüfung zur
Laufzeit. Einen Arena-Zeiger an einen `@T`-Parameter zu übergeben ist erlaubt
und wird gezählt. Siehe [types.md](types.md#arenen-und-lebensdauern).

Alles Übrige ist ein herkömmlicher Kern: `=` bindet einen Namen, `<-` ist
die einzige Mutation, Records, Arrays und Unions liegen im Speicher und werden über
Places und Zeiger erreicht, `match` liest eine Union, eine Ganzzahl oder ein
Bool und deckt jeden Fall oder Wert ab,
und die Sprache allokiert nie von selbst – eine Arena gibt Speicher nur über
`arena.new` aus.

## Run-Programme

`run` auf TamXOs übersetzt ein Programm und führt es im Kernel aus, auf
einem eigenen Stack, mit einem Zeitlimit und mit Wiederherstellung nach
Faults. Seine Sandbox hat zwei Teile. Der Checker nimmt Privilegien weg: Im
eingeschränkten Modus darf ein Programm weder `trust` noch die Typen `port@`, `mmio@` oder `phys@`, weder
`asm proc` noch `handler`, keine anderen `cpu`-Intrinsics als `cpu.pause`,
nicht die eingebauten Statics und keine Ganzzahl-Literale als Zeiger
verwenden, und es gibt mit `sys.write(p, n)` aus, einem Aufruf über das
eingebaute Static `sys_services`. Der Code-Generator begrenzt den Speicher:
Jeder Zugriff über einen Place, `mem.copy` und `mem.set` wird gegen den
Run-Puffer geprüft, und ein Zugriff außerhalb beendet das Programm mit
`fault: bounds at 0x...`. Die Prüfungen begrenzen Speicher, nicht Objekte;
Objekte begrenzen die Indexprüfungen, die jedes Programm seit M42 hat: Ein
Index in ein Array, den der Checker nicht als im Bereich beweisen kann,
wird geprüft, und einer hinter dem Array beendet das Programm mit
`fault: index <i> out of range <n> at <file>:<line>`.
Siehe [checker.md](checker.md#eingeschränkter-modus),
[codegen.md](codegen.md#sandbox-prüfungen) und
[tooling.md](tooling.md#der-compiler-auf-tamxos).

## Tour

```
-- A tour of TamXL: `tamxlc run tour.tmxl` prints result: 0.
const LSR_THR_EMPTY: u8 = 0x20

record Point
    x : u32
    y : u32
end

static com1 : port@u8 = 0x3F8            -- I/O port base of COM1
static points : [Point; 4]               -- zero-filled bss
static greeting : str = "hello"

proc serial_putc(c: u8) in any           -- port@ accesses become in and out
    while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end
    com1[0] <- c
end

proc sum(p: @Point, n: u64) -> u64 in any
    var total: u64 = 0
    for i in 0 .. n do
        total <- total + p[i].x as u64 + p[i].y as u64
    end
    return total
end

proc kmain(u: u64) -> u64 in boot        -- boot code may call boot and any
    for i in 0 .. 4 do
        points[i].x <- i as u32
        points[i].y <- 10
    end
    var buf: [u8; 8]                     -- a zeroed local array
    buf[0] <- greeting.bytes[0]
    first = &buf[0]                      -- frame@u8: cannot leave kmain
    addr = trust u64 &points[0]          -- the only way from pointer to number
    if sum(&points[0], 4) != 46 or first^ != 'h' or addr % 8 != 0 then return 1 end
    return 0
end
```

Was die Tour zeigt:

- Deklarationen in beliebiger Reihenfolge; `--`-Kommentare; Zeilenumbrüche
  beenden Anweisungen.
- Ein `port@u8`-Static: `com1[5]` liest Port `0x3FD` mit `in`, `com1[0] <- c`
  schreibt `0x3F8` mit `out`. Host-Programme dürfen solchen Code nicht
  aufrufen; `serial_putc` ist deklariert, wird hier aber nie aufgerufen.
- Records ohne Padding, ein statisches Array von Records, Feldzugriff über
  einen Zeiger (`p[i].x`) und auf einem Static (`points[i].x`).
- Ganzzahltypen vermischen sich nicht: `p[i].x as u64` erweitert vor der
  Addition, und `i as u32` verengt den Schleifenzähler.
- `str` ist ein Zeiger auf eine Länge und Bytes: `greeting.bytes[0]`.
- `&buf[0]` einer lokalen Variable ist ein `frame@u8`; es darf dereferenziert
  und nach unten weitergereicht, aber nie global gespeichert oder
  zurückgegeben werden.
- `trust u64` macht aus einer Adresse eine Zahl und wird vom Build gezählt.
- `kmain(u: u64) -> u64 in boot` macht dies zu einem Programm im Host-Stil:
  `tamxlc run` und der Shell-Befehl `run` rufen es auf und geben sein Ergebnis
  aus.

## Zurückgestellt

Seit der ersten Version erledigt: Interrupt-Handler (M1), Big-Endian-Typen
für die Ablage (M2), `frame@`-Zeiger (M5), `secret`-Werte (M8), getaggte Unions
mit `match` und `is` (M9, ADR 0014), benannte Ganzzahltypen, Mehrfach-Fall-Arme
und die is-Bindung (M10, ADR 0015), der eingeschränkte Modus und `sys.write`
(M11, ADR 0016), Arenen mit Lebensdauern (M14, ADR 0020),
zusammengesetzte Zuweisung und benannte Schleifen (M105, ADR 0155),
`match` auf Ganzzahlen und Bools mit Bereichen, `..=` und `for` mit `by`
und `reverse` (M106, ADR 0156), die vorzeichenbehafteten `i8` und `i16`
(M107, ADR 0157). Weiterhin zurückgestellt, jeweils mit
seiner Runde von
[Roadmap 9](../roadmap9.md) (ADR 0155):

- verschachtelte Lebensdauern und Arenen mit Speicher zur Laufzeit
  (M122); eine Tabelle, die innerhalb einer Lebensdauer geleert wird,
  bleibt ein einfaches Array mit Zähler (ADR 0020);
- die Ganzzahl-Intrinsics `int.*`, die an die Stelle der geplanten
  `mul_wide` und `add_carry` treten (M109);
- Module mit eigenen Namensräumen (M115), Slices (M113), `defer` (M116),
  Generics (M117, M118) und Methoden (M114);
- Closures nur als verschachtelte Prozeduren, die nicht entweichen
  (M120), und Operatoren nur für Records und Unions (M121).

Was die Sprache auf Dauer auslässt, steht mit Gründen in ADR 0155.

Siehe auch: `docs/decisions/0001-language-direction.md` ·
`docs/decisions/0002-codegen-strategy.md` ·
`docs/decisions/0005-interrupt-model.md` ·
`docs/decisions/0011-compiler-in-TamXL.md` ·
`docs/decisions/0014-tagged-unions.md` ·
`docs/decisions/0015-index-types-and-match-forms.md` ·
`docs/decisions/0016-safe-run.md` · `docs/decisions/0020-arenas.md` ·
`docs/decisions/0155-the-language-grows-complete.md` ·
`docs/decisions/0156-ranges-and-case-analysis.md` ·
`docs/de/roadmap.md` · `docs/de/roadmap9.md`
