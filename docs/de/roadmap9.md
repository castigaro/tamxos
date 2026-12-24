# Roadmap 9 – TamXL vollständig

TamXL wuchs nach Bedarf: Ein Merkmal kam in den Seed, wenn drei
Aufrufstellen es verlangten. Diese Roadmap gibt der Sprache, was die
üblichen Systemsprachen (C, Rust, Go, Zig) Programmen bieten, jedes
Merkmal vollständig, in beiden Compilern Byte für Byte gleich, ohne
aufzugeben, was TamXL eigen ist: Spaces, Kontexte, `secret` und keine
versteckte Speicheranforderung (ADR 0155). An ihrem Ende nennt
„Zurückgestellt“ im Handbuch nur noch, was mit Absicht fehlt, mit Grund.
Die Runden folgen auf M103; ab M108 ruhen sie vorerst, zusammen mit
der Treiberrunde M104 (siehe „Ruhend“).

## M105 – Zusammengesetzte Zuweisung und benannte Schleifen (erreicht)

`+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `xor=`, `<<=` und `>>=` ändern
einen Place in einer Anweisung, die den Place einmal auswertet, mit den
Regeln von `<-` für das Ziel und des Operators für die Operanden. Ein
Label vor `while`, `loop` oder `for` lässt `break name` und
`continue name` eine äußere Schleife verlassen oder fortsetzen. Die Regel
der drei Aufrufstellen weicht der Regel, dass Merkmale vollständig kommen
(`CONTRIBUTING.md`, ADR 0155), und diese Roadmap beginnt.

Erreicht am 18.12.2026 (ADR 0155, [m105-design.md](kernel/m105-design.md)).

## M106 – Bereiche und `match` auf Ganzzahlen (erreicht)

`match` auf Ganzzahlen und `bool` mit Werten und Bereichen, `lo .. hi` und
dem neuen `lo ..= hi`, wobei der Prüfer zeigt, dass jeder Wert genau
einmal gedeckt ist; `for` mit `..=`, einem konstanten Schritt `by s` und
`reverse`, sicher gegen Überlauf, sodass `for i in 0 as u8 ..= 255`
256-mal läuft. Neue Emitter-Operationen vergleichen und springen bei
einem Wert oder einem Bereich. Die Symboltabelle des Compilers in TamXL
wächst auf 32768 Einträge und sein Quellpuffer auf 512 KiB je Datei.

Erreicht am 18.12.2026 (ADR 0156, [m106-design.md](kernel/m106-design.md)).

## M107 – `i8` und `i16` (erreicht)

Zwei vorzeichenbehaftete Typen mit allem, was `i32` hat: Literale,
Division, Rest und Schieben mit Vorzeichen, Umlauf, Umwandlungen in alle
Richtungen, benannte Typen, Felder, Arrays, Statics, Nutzlasten,
Zeigerziele und Schleifenzähler. Die Encoder können die Ladebefehle
schon; kein neuer Befehl.

Erreicht am 19.12.2026 (ADR 0157, [m107-design.md](kernel/m107-design.md)).

1.28.1: Der Compiler in TamXL bekommt Luft, bevor seine Tabellen voll
laufen: 786432 Syntaxbaumknoten (`desktop_test` belegte 98,8 % von
524288) und doppelt so viele Prozeduren, Statics, Blobs, Parameter und
Quelldateien je Programm, rund 17 MiB mehr bss. Die Designseite führt
jede Tabelle mit ihrer Spitzenlast ([m6b-design.md](kernel/m6b-design.md)).

1.29.0: Der Seed bekommt das Ziel `wasm32`. `tamxlc build --target
wasm32` schreibt ein Programm als WebAssembly-Modul für eine Laufzeit im
Browser, mit derselben TamXL und denselben Tests wie auf TamXOs; das Ziel
gibt es nur im Seed, und Node führt seine Tests aus (ADR 0158,
[wasm-design.md](kernel/wasm-design.md)).

## Ruhend

Die Meilensteine ab M108 ruhen vorerst, ebenso die Treiberrunde M104,
mit der sich Treiber als Programme nachinstallieren lassen. Gestrichen
sind sie nicht: Werden sie gebraucht, kommen sie in fünf Päckchen, von
oben nach unten abgearbeitet, und jedes Päckchen braucht nur die darüber:

1. Sicher und strukturiert: M108, M116, M115 und M122.
2. Daten als Werte: M111, M112, M113, M114 und M119.
3. Weniger doppelter Code: M117, M118, M120 und M121.
4. Neue Hardware ohne neuen Kernel: M104.
5. Tempo: M109, M110, M124 und M123.

Die Abschnitte darunter beschreiben jeden Meilenstein, wie er geplant ist.

## M108 – Die Rückgabeprüfung

Eine Prozedur mit Ergebnis darf ihr Ende nicht erreichen („procedure 'f'
can reach its end without a return“). Jede Datei des Repositorys bekommt
das fehlende `return`; Programme in `tamxos-apps`, die brechen würden,
halten die Runde vor ihrem Merge an.

## M109 – Ganzzahl-Intrinsics `int.*`

`int.mul_hi`, `int.carry`, `int.borrow`, `int.clz`, `int.ctz`,
`int.popcount`, `int.rotl`, `int.rotr`, `int.bswap` und die
Überlaufprüfungen `int.add_overflows`, `int.sub_overflows` und
`int.mul_overflows`, für jeden Ganzzahltyp, in konstanter Zeit für
`secret`-Operanden. Die Encoder und Assembler für x86 und AArch64
bekommen die Befehle, die sie brauchen (`bsr`, `bsf`, `rol`, `ror`,
`cmovcc`, `adc`, `sbc`).

## M110 – Der Optimierer, erste Stufe

x86 hält die Spitze der Maschine in Registern wie AArch64, konstante
rechte Operanden werden Direktwerte, Bedingungen springen direkt ohne 0
oder 1 im Akkumulator, und `match` auf Ganzzahlen nutzt Sprungtabellen.
Jeder Zugriff auf `mmio@` und `port@` bleibt genau einmal und in
Reihenfolge. Ein Programm `programs/bench.tmxl` misst vorher und
nachher.

## M111 – Records, Unions und Arrays als Werte

Aggregate werden Parameter, Ergebnisse, Bindungen und ganze Zuweisungen;
ein Aufruf gibt ein Aggregat über einen Ergebnisplatz zurück, den der
Aufrufer stellt. Geräteregister werden weiter Feld für Feld kopiert.

## M112 – Literale für Aggregate, Konstanten und Vorbelegung

Record-Literale mit benannten Feldern, Array-Literale und
Wiederholungen, Union-Literale mit Aggregat-Nutzlast, Konstanten von
Aggregattyp in den Nur-Lese-Daten und Static-Vorbelegung mit
verschachtelten Literalen.

## M113 – Slices

`space@[T]`: ein Zeiger und eine Länge, indiziert mit Prüfung zur
Laufzeit, geschnitten aus Arrays, Slices, Zeigern und Strings mit
`x[lo .. hi]` und durchlaufen mit `for x in s` und `for i, x in s`.

## M114 – Methoden

`proc T.name(recv: R, …)` für Records, Unions und benannte Typen,
aufgerufen als `x.name(args)` mit dem Empfänger als Wert oder über seine
Adresse, und `T.name` als Prozedurwert. Kein neuer Code im Generator.

## M115 – Module und `private`

`module name` stellt die Deklarationen einer Datei in einen Namensraum,
`m.x` erreicht sie von anderswo, und `private` hält eine Deklaration in
ihrem Modul.

## M116 – `defer` und frühes Verlassen von `locked` und `enter`

`defer` führt Code aus, wenn sein Block verlassen wird, in umgekehrter
Reihenfolge, auch bei `return`, `break` und `continue`; `return`, `break`
und `continue` dürfen dann `locked` und `enter` verlassen, die ihre
Sperre wie ein `defer` zurückgeben.

## M117 – Generics für Prozeduren

`proc max[T: int](a: T, b: T) -> T`: Typ- und Konstantenparameter,
abgeleitet aus den Argumenten oder ausgeschrieben, eine Kopie der
Prozedur je Argumentliste, in einer Reihenfolge, die beide Compiler
teilen.

## M118 – Generics für Records, Unions und Methoden

`record Pair[A, B]`, `union Option[T]`, ihre Methoden und Literale; ein
Layout je Instanz.

## M119 – Variadische Parameter und `lib/fmt.tmxl`

Ein letzter Parameter `args: ..T` nimmt beliebig viele Argumente als
Slice, Union-Argumente werden in den einen passenden Fall verpackt, und
`lib/fmt.tmxl` formatiert Text wie `format!` in Rust.

## M120 – Verschachtelte Prozeduren

Ein `proc` in einer Prozedur sieht die lokalen Variablen und Parameter um
sich herum; sein Wert ist ein `frame proc`, der nach unten
weitergereicht, aber nie gespeichert oder zurückgegeben wird. Keine
Lambdas in Ausdrücken und keine Closures, die entweichen.

## M121 – Operatoren für Records und Unions

Methoden mit festen Namen (`op_add`, `op_sub`, `op_mul`, `op_div`,
`op_rem`, `op_neg`, `op_eq`, `op_cmp`) geben Records und Unions die
arithmetischen und vergleichenden Operatoren; die eingebauten Typen
behalten ihre.

## M122 – Arenen: verschachtelte Lebensdauern und Speicher zur Laufzeit

`lifetime pass in compile` verschachtelt eine Lebensdauer in eine andere,
und eine Arena ohne Länge bekommt ihren Speicher zur Laufzeit mit
`arena.give`.

## M123 – Der Optimierer, zweite Stufe: Register für lokale Variablen

Skalare lokale Variablen und Parameter, deren Adresse nie genommen wird,
leben in Registern, gesichert um Aufrufe herum; die Aufrufkonvention und
jeder Zugriff auf `mmio@` und `port@` bleiben, wie sie sind.

## M124 – Vektoren mit 128 Bit

Die Typen `f32x4`, `f64x2`, `i8x16`, `u8x16`, `i16x8`, `u16x8`, `i32x4`,
`u32x4`, `i64x2` und `u64x2` mit ihren Operatoren und den Intrinsics
`vec.*`, über SSE2 auf x86 und NEON auf AArch64, nur für Programme; der
Kernel bleibt ohne Gleitkomma und Vektoren.

## Wie die Runden laufen

Wie in Roadmap 8: ein Meilenstein ist eine Runde, ein Branch und ein Pull
Request, zuerst ADR und Designseite, dann der Seed, die Bytes der neuen
Schnipsel, der Compiler in TamXL, ein Host-Test unter `kernel/tests/lang/`,
die Editoren und die Doku in beiden Sprachen. Jede Runde setzt mit einem
Bootstrap ein, lässt die Stufen 1 und 2 und die ganze Suite laufen,
veröffentlicht nach ihrem Merge ein neues Bootstrap-Release und geht auf
den Lenovo und den Pi. Die Runden laufen nacheinander, weil alle dieselben
Dateien beider Compiler ändern. Ein Päckchen der ruhenden Meilensteine
arbeitet seine Meilensteine nacheinander auf einem Branch ab und kommt
als eine Runde mit einer Version, die ganze Suite einmal an seinem Ende.

Bluetooth und Gamepads folgen in [roadmap10.md](roadmap10.md), ab M125.
