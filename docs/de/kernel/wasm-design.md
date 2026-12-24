# Ein WebAssembly-Ziel im Seed

Der Seed-Compiler `tamxlc` schreibt ein Programm als WebAssembly-Modul,
sodass ein Programm von TamXOs unverändert in einem Browser läuft, neben
einer Laufzeit, die seine Dienste beantwortet (ADR 0158).
Das Ziel gibt es nur im Seed; der Compiler in TamXL weiß nichts davon,
und kein Byte der Ausgabe für x86 oder AArch64 ändert sich. Die ersten
Programme sind die Spiele des Repositorys `tamxos-apps`; die Laufzeit
ist die des Portals.

Diese Seite enthält den Entwurf des Ziels und in
[Die Schnittstelle](#die-schnittstelle), was eine Laufzeit wissen muss:
die Importe und Exporte, den Speicher, die Records, die sie liest,
Prozedurwerte, die Fehler und die Dienste, die die Spiele rufen.

## Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/target.rs` | `Target::Wasm32`, `parse_cli` für das `--target` der Befehle; ein Manifest nimmt weiter nur x86_64 und aarch64 |
| `seed/src/lang/sema.rs` | was der Checker für wasm32 ablehnt, und das ausgerichtete Wort eines Atomics wie auf aarch64 |
| `seed/src/lang/codegen/wasm.rs` | der Emitter: die aufgezeichneten Operationen jeder Prozedur, ihre Gliederung in Blöcke und Schleifen und die Funktionsrümpfe |
| `seed/src/lang/codegen/mod.rs` | `generate_wasm`; `Output` nennt die Offsets der Statics und Blobs |
| `seed/src/wasm/mod.rs`, `code.rs` | der Modulschreiber: Sektionen, LEB128, die Befehle, die der Emitter nutzt |
| `seed/src/build.rs`, `main.rs` | `build --target wasm32` und `check --target wasm32` |
| `seed/src/lang/wasm_tests.rs` | die Schnittstelle des Moduls, die Aufteilung des Speichers, die Ablehnungen des Checkers |
| `scripts/wasm/run.mjs` | der Testläufer: baut ein Programm, führt `kmain(0)` aus, wobei jeder Dienst 0 antwortet, und gibt `result: N` aus |
| `scripts/wasm/run.test.mjs` | kleine Programme unter `tamxlc run` und als Module, die dieselben Ergebnisse liefern müssen |

## Befehle

```
tamxlc build --target wasm32 <datei.tmxl>... [-o <datei.wasm>] [--unrestricted] [--stack <KiB>]
tamxlc check --target wasm32 [--restricted] [--listing] <datei.tmxl>...
node scripts/wasm/run.mjs [--restricted] [--stack <KiB>] [--print] <datei.tmxl>... | <datei.wasm>
node --test scripts/wasm/run.test.mjs
```

- `build` läuft im Wurzelverzeichnis des Checkouts, sodass `use
  "/lib/..."` die Bibliothek des Checkouts liest wie unter `tamxlc run`.
  Es prüft das Programm im eingeschränkten Modus von `start`
  ([checker.md](../language/checker.md#eingeschränkter-modus)) und
  erzeugt es mit den Sandbox-Prüfungen, so wie TamXOs ein Programm
  startet; `--unrestricted` prüft und erzeugt wie `test` und `tamxlc
  run`. Das Modul geht nach `-o`, sonst nach `build/<datei>.wasm`, mit
  einem Stack von 1024 KiB, dem Stack eines Programms auf TamXOs;
  `--stack` nimmt 64 bis 262144 KiB. Es gibt `wrote <datei> (N bytes: P
  procedures, S statics, memory M bytes with a stack of K KiB, heap from
  0x…)` aus.
- `check --target wasm32` prüft und erzeugt, ohne zu schreiben, und gibt
  `checked for wasm32: P procedures, S statics, module N bytes, T trust
  casts` aus; mit `--listing` die aufgezeichneten Operationen jeder
  Prozedur. `run --target wasm32` wird abgelehnt, denn ein Modul läuft in
  Node oder einem Browser.
- Der Läufer baut mit `--unrestricted` und einem Stack von 8192 KiB, wie
  `tamxlc run` 8 MiB abbildet, und führt das Modul in einem Worker-Thread
  mit 256 MiB Stack für tiefe Rekursion aus. Ausgabe und Exit-Code sind
  die von `tamxlc run`: `result: N` und das Ergebnis, gekappt bei 100,
  oder `error: fault: …` und 1. `--print` zeigt auf der
  Standardfehlerausgabe, was das Programm mit `sys.write` schreibt.
- Die Tests des Läufers brauchen den Release-Build des Seeds.

## Was das Ziel ablehnt

Der Checker lehnt für wasm32 ab, in der Zeile des Konstrukts, nach den
Regeln des eingeschränkten Modus:

| Konstrukt | Meldung |
| --- | --- |
| Typen `port@` und `guest@` | `port@ is x86-64 only; this build targets wasm32`, ebenso für `guest@` |
| Typen `mmio@` und `phys@` | `mmio@ is not available on wasm32` |
| `asm proc` | `asm procedures are not available on wasm32` |
| `handler` | `handlers are x86-64 only; this build targets wasm32` |
| jedes `cpu`-Intrinsic außer `cpu.pause`, das nichts tut | `cpu.hlt is not available on wasm32`, oder `x86-64 only` für die von x86 |
| `float.flags`, `float.clear_flags` | `float.flags is not available on wasm32`: WebAssembly führt keine Flags |
| ein Atomic auf einem Feld neben seiner 8-Byte-Grenze | `atomic.add needs an 8-byte aligned word on wasm32; this one lies at byte 4 of its record` |

`float.rounding()` liefert 0, den einzigen Modus; `float.set_rounding(m)`
tut für den Modus 0 nichts und meldet für jeden anderen einen Fehler.
Ein Atomic über einen Zeiger auf ein Wort neben seiner Grenze bricht zur
Laufzeit ab, wie auf aarch64.

## Die Maschine

Die Absenkung (ADR 0129) treibt den Emitter wie die anderen. Der Emitter
zeichnet die Operationen jeder Prozedur auf und schreibt sie, nachdem
`finish` die Daten angeordnet hat, denn erst dann sind die Adressen der
Statics und Strings bekannt. Keine Emitter-Operation ist neu.

- Jede Prozedur ist eine Funktion vom Typ `() -> i64` mit den Locals
  `acc` und `sec` (Akkumulator und zweites Register), zwei Hilfswörtern,
  der Rahmenbasis `fb`, dem Stack-Zeiger `sp` und einem `i64` je Tiefe des
  Operanden-Stacks. Ein Push, den ein Aufruf nimmt, ist ein Argument: er
  geht auf den Stack im linearen Speicher; jeder andere Push geht in das
  Operanden-Local seiner Tiefe, und sein Pop liest es zurück. Das
  Ergebnis ist `acc`.
- Der Stack-Zeiger liegt nur bei einem Aufruf im Global `sp`: der Aufrufer
  legt sein `sp` dort ab, der Aufgerufene liest es beim Eintritt. Der
  Rahmen liegt darunter: `fb = sp - frame`, Locals bei `fb + frame + d`
  für die Verschiebung `d` der Absenkung, Parameter `i` von `n` bei
  `fb + frame + 8 × (n - 1 - i)`, das letzte Argument zuunterst. Der
  Aufrufer räumt die Argumente ab. Jeder Zugriff auf den Rahmen ist ein
  Laden oder Speichern mit konstantem Offset zu `fb`.
- Der Prolog prüft, dass der Rahmen, die Argumente, die die Prozedur
  pusht, und 32 Bytes für den Record eines Fehlers über den Boden des
  Stacks passen, sonst meldet er einen Fehler der Art 3.
- Werte sind `i64` und werden normalisiert wie auf x86: dieselben
  Kürzungen und Erweiterungen nach Arithmetik, Ladebefehle, die nach dem
  Typ erweitern (`i64.load8_s` für `i8`, `i64.load32_u` für `u32` und so
  weiter), und die Big-Endian-Sichten nach dem Laden und vor dem
  Speichern getauscht. `branch_zero` prüft die unteren 32 Bits, wie
  `test eax, eax`.
- Ein Zeiger ist ein `i64`, dessen untere 32 Bits den Speicher adressieren
  (`i32.wrap_i64` vor jedem Zugriff); der Speicher ist 32-bittig, nicht
  memory64.
- Werte von `f64` und `f32` sind Bitmuster in `acc`, ein `f32` mit
  leerer oberer Hälfte; eine Operation deutet sie um. Ganzzahlen zu
  Gleitkomma runden zum Nächsten, `u64` vorzeichenlos; Gleitkomma zu
  Ganzzahlen schneidet ab und sättigt, NaN als 0, über
  `i64.trunc_sat_f64_s` (`_u` für `u64`) und eine Klemme auf die Grenzen
  des Typs, wie die Folge von x86.
- `mem.copy` ruft eine Hilfsfunktion, die Byte für Byte vorwärts kopiert,
  wenn das Ziel in der Quelle oberhalb ihres Anfangs liegt, wie `rep
  movsb`, und sonst `memory.copy` nimmt; `mem.set` ist `memory.fill`;
  beide berühren für 0 Bytes keinen Speicher. Atomics sind die
  64-Bit-Atomics von WebAssembly, die auch auf einem nicht geteilten
  Speicher arbeiten.
- `sys.call` ruft den Import `tamx.call`, `sys.write` den Import
  `tamx.write` und liefert die Anzahl der Bytes, wie TamXOs für einen
  Bereich im Speicher des Programms.
- Eine fehlgeschlagene Indexprüfung ruft eine Hilfsfunktion, die den
  Record des Fehlers unter den Stack-Zeiger schreibt und `tamx.fault`
  ruft; im Sandbox-Modus prüft jeder Zugriff über einen Ort, `mem.copy`
  und `mem.set` seinen Bereich gegen den Schutzbereich unten und das Ende
  des Speichers oben ([codegen.md](../language/codegen.md#sandbox-prüfungen)).
  Die Grenzen werden nicht aus `sys_low` und `sys_high` gelesen, die wie
  die anderen eingebauten Slots 0 bleiben.

### Kontrollfluss

Die Sprünge der Absenkung werden zu Blöcken und Schleifen von
WebAssembly, ohne Verteiler. Ein Label, das ein Sprung rückwärts
erreicht, öffnet an seiner Stelle eine `loop`, die nach dem letzten
solchen Sprung endet; ein vorwärts erreichtes Label beendet einen
`block`, der vor dem ersten solchen Sprung beginnt. Wo sich zwei
Bereiche überlappen, beginnt der Block früher oder endet die Schleife
später, bis sie geschachtelt sind; ein Block, der vor einer Schleife
beginnt und in ihr endet, wäre ein Sprung in die Schleife und wird
abgelehnt, doch die Absenkung erzeugt keinen: jede Schleife von TamXL
wird an ihrem Anfang betreten. Ein Sprung ist dann `br` oder `br_if` zu
seinem Bereich. Die Engine sieht die Schleifen des Programms als
Schleifen, die ein Verteiler mit `br_table` in einer Schleife um die
ganze Prozedur verbergen würde.

### Das Modul

| Teil | Inhalt |
| --- | --- |
| Typen | `() -> i64` für Prozeduren, die Typen der Importe und Hilfsfunktionen, `(i64) -> i64` für den Einstieg |
| Importe | `tamx.call`, `tamx.write`, `tamx.fault` |
| Funktionen | die Kopier-Hilfe, die Index-Hilfe, jede Prozedur in der Reihenfolge der Deklaration, der Einstieg |
| Tabelle | ein `funcref`-Platz je Prozedur und der leere Platz 0 |
| Speicher | die Anfangsseiten bis `heap_base`, höchstens 16384 Seiten (1 GiB), nicht geteilt |
| Globals | `sp` (veränderliches `i32`), `heap_base` (konstantes `i32`) |
| Exporte | `memory`, `kmain`, `heap_base` |
| Elemente | die Prozeduren ab Platz 1 |
| Daten | das Abbild des Speichers ab dem Schutzbereich, geteilt an Läufen von 64 Nullbytes |
| eigene Sektion `name` | die Namen der Prozeduren, für die Stack-Traces eines Browsers |

## Die Schnittstelle

Was die Laufzeit wissen muss. Zahlen sind Little-Endian, jedes `u64`,
jeder Zeiger und jeder Prozedurwert ist ein 8-Byte-Wort, und Records
haben keine Auffüllung ([types.md](../language/types.md#records)).

### Importe und Exporte

| Name | Typ (JavaScript sieht `i64` als `BigInt`) | Bedeutung |
| --- | --- | --- |
| Import `tamx.call` | `(n, a, b, c: i64) -> i64` | jedes `sys.call(n, a, b, c)`; `a` ist ein Zeiger oder ein Wort, das Ergebnis geht an das Programm, `SYS_FAIL` ist `0xFFFFFFFFFFFFFFFF` |
| Import `tamx.write` | `(p, len: i64)` | jedes `sys.write(p, len)`, das Protokoll des Programms; das Programm sieht `len` |
| Import `tamx.fault` | `(kind, at: i64)` | ein Fehler, siehe unten; das Modul führt gleich danach `unreachable` aus, der Aufruf kehrt also nie ins Programm zurück |
| Export `memory` | Speicher | der Speicher des Programms, nicht geteilt |
| Export `kmain` | `(u: i64) -> i64` | setzt den Stack-Zeiger an die Spitze des Stacks, ruft `kmain(u)` des Programms und liefert sein Ergebnis; 0 für ein Programm ohne `kmain` |
| Export `heap_base` | Global `i32` | das erste Byte über dem Stack, das Ende des statischen Teils |

Ein Dienst, der blockiert, etwa `sys_sleep` oder `sys_event` mit Warten,
blockiert in `tamx.call`: die Laufzeit führt das Modul in einem Worker
aus und wartet dort, etwa mit `Atomics.wait` auf einem eigenen Puffer.

### Speicher

| Bereich | Inhalt |
| --- | --- |
| `0` bis `0x10000` | der Schutzbereich: dort liegt nichts; im Sandbox-Modus meldet ein Zugriff unter `0x10000` einen Fehler der Art 2, so werden ein Nullzeiger und seine Felder erkannt |
| ab `0x10000` | die Strings und eingebetteten Dateien, jeweils eine Länge als `u64` und die Bytes auf einer 8-Byte-Grenze, dann die Statics mit Initialisierer |
| danach | die Statics ohne Initialisierer (zu Beginn null), jedes auf einer 8-Byte-Grenze, endend auf 16 |
| unter `heap_base` | der Stack, 1024 KiB, wenn `--stack` nichts anderes sagt, nach unten wachsend von `heap_base` |
| ab `heap_base` | frei: die Laufzeit bedient hier `SYS_RESERVE`, `SYS_GROW` und `SYS_SHRINK` und vergrößert den Speicher mit `memory.grow` bis 16384 Seiten |

Der Anfangsspeicher des Moduls endet bei `heap_base`, aufgerundet auf
eine Seite von 64 KiB. Bereiche, die die Laufzeit gewährt, müssen bei
oder über `heap_base` liegen; die Sandbox-Prüfungen nehmen jede Adresse
vom Schutzbereich bis zum aktuellen Ende des Speichers an.

### Fehler

| Art | `at` | Text des Läufers |
| --- | --- | --- |
| 1, Index | die Adresse von vier Wörtern: die Adresse des Dateinamens als `str` (eine Länge als `u64`, dann die Bytes), die Zeile, die Länge des Arrays, der Index | `fault: index <i> out of range <n> at <datei>:<zeile>`, wie `tamxlc run` |
| 2, Grenzen | die Adresse, die die Sandbox-Prüfung nicht bestand | `fault: bounds at 0x…` |
| 3, Stack | der Stack-Zeiger des Aufrufs, der keinen Platz fand | `fault: stack overflow at 0x…` |
| 4, Rundung | der Modus, den `float.set_rounding` verlangte | `fault: rounding mode <m> is not available on wasm32` |

Andere Fehler brechen in der Engine ab, ohne `tamx.fault`, und erreichen
die Laufzeit als `WebAssembly.RuntimeError`: eine Division durch null,
ein Atomic auf einem Wort neben seiner Grenze, ein Zugriff hinter das Ende
des Speichers, der Aufruf eines Prozedurwerts, der 0 oder keine Prozedur
ist. `i64.rem_s` liefert 0 für das kleinste `i64` modulo -1, wo x86
einen Fehler meldet.

### Records, die die Laufzeit liest

| Record | Felder an ihren Offsets | Dienst |
| --- | --- | --- |
| `WinReq`, 40 Bytes | `pixels` @u32 +0, `width` +8, `height` +16, `title` @u8 +24, `title_len` +32 | `SYS_WINDOW` (`a`) |
| `Event`, 32 Bytes | `kind` +0, `a` +8, `b` +16, `c` +24 | `SYS_EVENT` (`a`, Warten in `b`) |
| `FileReq`, 40 Bytes | `path` @u8 +0, `path_len` +8, `offset` +16, `buf` @u8 +24, `len` +32 | `SYS_READ`, `SYS_WRITE` (Kürzen in `b`) |
| `RenameReq`, 32 Bytes | `old` @u8 +0, `old_len` +8, `new` @u8 +16, `new_len` +24 | `SYS_RENAME` (Ersetzen in `b`) |
| `Grant`, `UiPixels`, 16 Bytes | das Tag +0: 0 `granted`, 1 `refused`; die Nutzlast +8: die Adresse des Bereichs oder was jetzt genommen werden darf | `SYS_RESERVE`, `SYS_GROW` (`a`, die Bytes in `b`) |
| `ThreadReq`, 16 Bytes | `entry` +0, ein Prozedurwert; `arg` +8 | `SYS_THREAD` (`a`) |
| `str` | `len` +0, die Bytes ab +8 | der Dateiname eines Indexfehlers |

Eine Union ist ihr Tag, der Index des Falls in der Reihenfolge der
Deklaration, als `u64` bei +0 und die Nutzlast bei +8, 16 Bytes, wenn ein
Fall eine Nutzlast hat ([types.md](../language/types.md#unions)).
`lib/sys.tmxl` enthält jeden Record, jede Hülle und jede Konstante;
`sys_flush(x, y, w, h)` packt `x << 32 | y` in `b` und `w << 32 | h` in
`c`.

### Prozedurwerte

Ein Prozedurwert ist der Index seines Platzes in der Tabelle: Platz 0
bleibt leer, sodass ein Wert 0 beim Aufruf abbricht, und die Prozedur,
die die `k`-te des Programms in der Reihenfolge der Deklaration ist (ab
0 gezählt), hat Platz `k + 1`. Jeder Platz hält eine Funktion vom Typ
`() -> i64`, die ihre Argumente vom Stack im linearen Speicher liest, die
Laufzeit ruft einen Platz also nicht selbst; der Einstieg eines Threads
geht über einen eigenen Export (unten). Ein Prozedurwert in einem Static
oder einem Record, etwa `ThreadReq.entry`, ist dieser Index als Wort.

### Dienste der Spiele

Die Dienste, die `kmain` jedes Spiels erreichen kann (über
`lib/sys.tmxl`, `lib/thread.tmxl` und `lib/ui/`), neben `tamx.write` für
das Protokoll:

| Nummer | Name | TamX Invaders | TamX Puck | TamX Mars |
| --- | --- | --- | --- | --- |
| 2 | `SYS_YIELD` | ja | ja | ja |
| 3 | `SYS_SLEEP` | ja | ja | ja |
| 4 | `SYS_TIME` | ja | ja | ja |
| 5 | `SYS_WINDOW` | ja | ja | ja |
| 6 | `SYS_FLUSH` | ja | ja | ja |
| 7 | `SYS_EVENT` | ja | ja | ja |
| 8 | `SYS_READ` | ja | ja | ja |
| 9 | `SYS_WRITE` | ja | ja | ja |
| 13 | `SYS_REMOVE` | ja | ja | ja |
| 14 | `SYS_RENAME` | ja | ja | ja |
| 15 | `SYS_ERRNO` | – | ja | ja |
| 20 | `SYS_ARGS` | – | ja | ja |
| 21 | `SYS_FONT` | ja | ja | ja |
| 30 | `SYS_CWD` | – | – | ja |
| 37 | `SYS_RESIZABLE` | ja | ja | ja |
| 38 | `SYS_RESIZE` | ja | ja | ja |
| 39 | `SYS_RESERVE` | ja | ja | ja |
| 43 | `SYS_THREAD` | ja | ja | ja |
| 44 | `SYS_JOIN` | ja | ja | ja |
| 45 | `SYS_WAIT` | ja | ja | ja |
| 46 | `SYS_WAKE` | ja | ja | ja |
| 47 | `SYS_CORES` | ja | ja | ja |
| 51 | `SYS_WIN_ROOM` | ja | ja | ja |
| 58 | `SYS_AUDIO` | ja | ja | ja |
| 59 | `SYS_KEYS_RAW` | ja | ja | ja |
| 60 | `SYS_MOUSE_RAW` | ja | ja | ja |
| 61 | `SYS_FULLSCREEN` | ja | ja | ja |
| 62 | `SYS_PLACE` | ja | ja | ja |
| 63 | `SYS_TOUCH_RAW` | ja | ja | ja |
| 64 bis 72 | `SYS_NET_LISTEN`, `SYS_NET_ACCEPT`, `SYS_NET_CONNECT`, `SYS_NET_SEND`, `SYS_NET_RECV`, `SYS_NET_CLOSE`, `SYS_NET_STATE`, `SYS_NET_INFO`, `SYS_NET_ADDR` | – | ja | – |

Die Tabelle zählt jedes `sys.call` mit konstanter Dienstnummer in einer
Prozedur, die `kmain` über Aufrufe und Prozedurwerte erreicht; kein Spiel
ruft einen Dienst mit einer zur Laufzeit berechneten Nummer. `SYS_WRITE`,
`SYS_REMOVE` und `SYS_RENAME` kommen aus `sys_save`, die Dienste 43 bis
47 aus `par_for` und den Threads von `lib/thread.tmxl`.

### Das Gamepad

Noch fragt kein Spiel nach dem Gamepad; tut es eines, ruft es nach
`SYS_WINDOW` `SYS_PAD` 73 mit `b` 1 (an) oder 0 (aus) auf, und die
Laufzeit antwortet 0, ohne Fenster `SYS_FAIL`, und liefert `EV_PAD` 15
über `SYS_EVENT`, wie TamXOs es tut (ADR 0162,
[m125-design.md](m125-design.md#für-programme)). Sie bildet die Wörter
des Ereignisses aus `navigator.getGamepads()`, für jedes Pad `g` mit der
Standardbelegung (`g.mapping == "standard"`), dessen Index n unter 4
liegt:

| Wort | Bits | Aus |
| --- | --- | --- |
| `a` | 0 bis 17 | Bit k gesetzt, wenn `g.buttons[k].pressed`, k von 0 bis 17 |
| `a` | 32 bis 35 | der Hat aus den Knöpfen 12 bis 15 des Steuerkreuzes: 0 keiner, 1 hoch, 2 hoch und rechts, 3 rechts, 4 runter und rechts, 5 runter, 6 runter und links, 7 links, 8 hoch und links; hoch und runter zusammen oder links und rechts zählen als keins |
| `a` | 40 bis 47 | n |
| `a` | 48 bis 55 | 1, solange das Pad verbunden ist; 2 einmal bei `gamepaddisconnected`, jedes andere Bit von `a`, `b` und `c` 0 |
| `b` | 0 bis 15, 16 bis 31, 32 bis 47, 48 bis 63 | `g.axes[0]` bis `g.axes[3]` (links x, links y, rechts x, rechts y), je `round(v * 32767)`, auf -32767 bis 32767 begrenzt, als 16-Bit-Zweierkomplement |
| `c` | 0 bis 15, 16 bis 31 | `g.buttons[6].value` und `g.buttons[7].value` (L2, R2), je `round(v * 32767)`, auf 0 bis 32767 begrenzt |

Die Laufzeit sendet ein Ereignis nur, wenn sich die Wörter eines Pads
seit dem letzten gesendeten änderten, höchstens einmal je
Animationsbild, und bei `SYS_PAD` 73 mit `b` 1 die Wörter jedes
verbundenen Pads, wie TamXOs sie sendet, wenn ein Programm fragt. Ein
Pad ohne Standardbelegung bleibt außen vor. `pad_axis` aus
`lib/sys.tmxl` liest die Hälften; `scripts/wasm/run.mjs` beantwortet
`SYS_PAD` wie jeden Dienst mit 0.

### Threads, ein späterer Schritt

Der erste Lauf hat keine Threads: die Laufzeit beantwortet `SYS_CORES`
mit 1 und `SYS_THREAD` mit `SYS_FAIL`, und `par_for` liefert false,
woraufhin TamX Invaders und TamX Puck auf dem eigenen Thread des
Programms zeichnen. Threads brauchen diese Änderungen, alle im Modul, das
der Seed schreibt, und in der Laufzeit:

1. Der Speicher ist geteilt (Limits-Flag 3, das Maximum Pflicht) und wird
   als `tamx.memory` importiert, sodass die Instanz jedes Workers denselben
   Speicher nutzt; der Haupt-Thread legt ihn an.
2. Die Datensegmente sind passiv, und ein Export `init` kopiert sie
   einmal, gerufen nur von der ersten Instanz, denn ein aktives Segment
   würde von jeder Instanz neu geschrieben.
3. Ein Export `thread(entry: i64, arg: i64, stack_top: i32) -> i64` legt
   `arg` unter `stack_top` ab, setzt `sp` der Instanz dorthin und ruft
   den Platz `entry` mit `call_indirect`; sein Ergebnis ist das von
   `SYS_JOIN`. Die Laufzeit nimmt für jeden Thread einen Stack über
   `heap_base` (TamXOs gibt einem Thread 256 KiB) und startet den Thread
   in einem Worker mit einer neuen Instanz auf dem geteilten Speicher.
4. Der Boden des Stacks wird ein Global jeder Instanz, das die Prüfung im
   Prolog statt einer Konstanten liest.
5. `SYS_WAIT` und `SYS_WAKE` werden `Atomics.wait` und `Atomics.notify`
   auf dem 64-Bit-Wort, `SYS_CORES` das `navigator.hardwareConcurrency`
   des Browsers, höchstens 64.

Die Globals `sp` und der Boden des Stacks gehören je einer Instanz; die
Statics liegen im geteilten Speicher, und die Atomics, die das Modul
schon nutzt, sind dann echte. Die Seite braucht für einen geteilten
Speicher Cross-Origin-Isolation.

## Unterschiede zu x86

- Das Programm liegt tief im Speicher: ein Host-Test, dessen Ergebnis von
  seinen Adressen abhängt, etwa `pmm_test` mit seinem unteren MiB und der
  Ladeadresse des Kernels, liefert ein anderes Ergebnis.
- Bitmuster von NaN folgen der Engine; V8 auf x86-64 liefert die von x86.
- Die Sandbox-Prüfungen begrenzen den Speicher zwischen Schutzbereich und
  Ende, nicht Objekte, wie auf TamXOs.

## Tests

- `cargo test`: `wasm_tests` (die Schnittstelle des Moduls, die
  Aufteilung, die Ablehnungen), die Tests in `codegen/wasm.rs` (Blöcke
  und Schleifen, die Argumente im Speicher), `seed/src/wasm/` (LEB128,
  Sektionen, Datensegmente) und der Build-Test von `build.rs`.
- `node --test scripts/wasm/run.test.mjs`: Ganzzahlen jeder Breite,
  Division und Verschiebung mit und ohne Vorzeichen, Gleitkomma mit NaN,
  Sättigung und `f32`, Unions mit Big-Endian-Feldern, Bereiche, benannte
  Schleifen, Prozedurwerte, Atomics, überlappendes `mem.copy`, Arenen,
  Strings und die Fehler, jeweils gegen `tamxlc run`.
- `node scripts/wasm/run.mjs` über die Host-Tests: alle 11 Tests von
  `tamxos-apps` liefern das Ergebnis von `tamxlc run`, darunter
  `game_test` von TamX Invaders, `puck_test` von TamX Puck und die sechs
  Tests von TamX Mars, auch mit `--restricted`. Von den 175 Host-Tests
  dieses Repositorys liefern 82 dasselbe Ergebnis; die übrigen nutzen
  `asm proc`, Hardware-Räume, Handler oder die `cpu`-Intrinsics von x86,
  die das Ziel ablehnt, oder führen x86-Code aus (`gen_test`), setzen
  einen anderen Rundungsmodus (`math_test`), machen ein Atomic neben
  seiner Grenze (`vmserial_test`) oder hängen von ihren Adressen ab
  (`pmm_test`, `winmap_test`, `ept_test`).
- Die Ausgabe für x86 und AArch64 bleibt gleich: die Listings jedes
  Programms, Tests und jeder Lektion, eingeschränkt und nicht, für beide
  Maschinen, und die Abbilder der drei Manifeste sind Byte für Byte die
  des Seeds vor dem Ziel.
