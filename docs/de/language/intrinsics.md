# Intrinsics

*Deutsche Fassung von [docs/language/intrinsics.md](../../language/intrinsics.md); das englische Original ist maßgeblich.*

Intrinsics sind eingebaute Operationen, die als Aufrufe in den Namensräumen
`cpu`, `mem`, `sys`, `atomic`, `float` und `arena` geschrieben werden. Sie
geben TamXL-Code Zugriff auf privilegierte Instruktionen, auf schnelle
Blockverschiebungen, auf den Ausgabekanal des Programms, auf Wörter, die
Threads teilen, und auf Arenen ohne `asm proc`. Der Compiler
expandiert jedes davon inline zu einer festen Instruktionsfolge (`intrinsic`
und `check_arena_call` in `seed/src/lang/sema.rs`, `gen_intrinsic` und
`gen_arena` in `seed/src/lang/codegen.rs`).

## Regeln

- Ein Intrinsic wird als `cpu.name(args)`, `mem.name(args)`,
  `sys.name(args)`, `atomic.name(args)` oder `arena.name(args)` aufgerufen.
  Die Namen `cpu`, `mem`, `sys` und `atomic` bedeuten die Namensräume, sofern
  kein Lokal, Parameter oder Static dieses Namens sie verdeckt; ein Lokal `sys` eines Record-Typs mit einem
  Prozedurfeld `write` macht `sys.write(p, n)` zu einem gewöhnlichen Aufruf
  über dieses Feld. `arena` ist ein Schlüsselwort, also verdeckt es nichts, und
  seine Intrinsics nehmen als erstes Argument den Namen einer Arena oder einer
  Lebensdauer ([arena](#arena)).
- Argumente werden wie die eines Prozeduraufrufs geprüft: Die Anzahl muss
  stimmen („cpu.wrmsr takes 2 arguments, 1 given“), und jedes Argument muss
  genau den aufgeführten Typ haben. Ein `frame@u8`-Argument wird für `@u8`
  akzeptiert und wie jede Frame-Übergabe gezählt.
- Die Intrinsics `cpu`, `mem` und `sys` haben keinen Kontext; sie dürfen aus
  `boot`-, `irq`-, `thread`-, `any`- und Lebensdauer-Code gleichermaßen
  aufgerufen werden. Die `arena`-Intrinsics sind an die Kontexte ihrer
  Lebensdauer gebunden.
- Intrinsics sind keine Werte: `cpu.hlt` ohne Klammern ist kein
  Prozedurwert. Ein unbekannter Name ergibt „unknown intrinsic cpu.frob“ oder
  „unknown intrinsic arena.free“.
- Im eingeschränkten Modus eines Run-Programms
  ([checker.md](checker.md#eingeschränkter-modus)) ist jedes `cpu`-Intrinsic
  außer `cpu.pause` „cpu intrinsics are not allowed in a run program“, in
  der Zeile des Aufrufs. Die Regel greift, bevor der Name nachgeschlagen
  wird, sodass auch ein unbekanntes `cpu.frob` die Einschränkung meldet.
  `mem.copy`, `mem.set`, `sys.write` und die `arena`-Intrinsics bleiben
  erlaubt.
- Für einen Build mit dem Ziel aarch64 (ADR 0119,
  [checker.md](checker.md#ziele)) sind `cpu.lgdt`, `cpu.lidt`,
  `cpu.invlpg`, `cpu.cr2`, `cpu.cr3`, `cpu.set_cr3`, `cpu.rdtsc`,
  `cpu.rdmsr` und `cpu.wrmsr` „cpu.rdmsr is x86-64 only; this build
  targets aarch64“ mit ihrem Namen; `cpu.hlt`, `cpu.cli`, `cpu.sti` und
  `cpu.pause` gibt es auf jedem Ziel, dort sind sie `wfi`, `msr daifset,
  #3`, `msr daifclr, #3` und `yield` (ADR 0130).

## cpu

| Aufruf | Signatur | Expansion |
| --- | --- | --- |
| `cpu.hlt()` | `()` | `hlt` |
| `cpu.cli()` | `()` | `cli` |
| `cpu.sti()` | `()` | `sti` |
| `cpu.pause()` | `()` | `pause` |
| `cpu.lgdt(addr)` | `(addr: u64)` | `lgdt [rax]`; `addr` ist die Adresse des 10-Byte-Operanden aus Limit und Basis |
| `cpu.lidt(addr)` | `(addr: u64)` | `lidt [rax]` |
| `cpu.invlpg(addr)` | `(addr: u64)` | `invlpg [rax]`; leert den TLB-Eintrag der Seite, die `addr` enthält |
| `cpu.cr2()` | `() -> u64` | `mov rax, cr2`; die fehlerhafte Adresse nach einem Seitenfehler |
| `cpu.cr3()` | `() -> u64` | `mov rax, cr3` |
| `cpu.set_cr3(v)` | `(v: u64)` | `mov cr3, rax` |
| `cpu.rdtsc()` | `() -> u64` | `rdtsc`, danach `edx:eax` zu `rax` zusammengesetzt |
| `cpu.rdmsr(id)` | `(id: u32) -> u64` | `mov ecx, eax`, `rdmsr`, danach `edx:eax` zu `rax` zusammengesetzt |
| `cpu.wrmsr(id, value)` | `(id: u32, value: u64)` | `ecx` = `id`, `edx:eax` = `value`, `wrmsr` |

`cpu.wrmsr` wertet `value` vor `id` aus; jedes andere Intrinsic wertet seine
Argumente von links nach rechts aus. Der Unterschied spielt nur eine Rolle,
wenn beide Argumente Nebenwirkungen haben.

Die Adressparameter sind `u64`, keine Zeiger, daher wird die Adresse eines
Statics mit `trust u64` übergeben:

```
proc gdt_init() in boot                       -- gdt.tmxl
    gdtr.limit <- (sizeof([u64; 3]) - 1) as u16
    gdtr.base <- trust u64 &gdt_table[0]
    cpu.lgdt(trust u64 &gdtr)
    gdt_reload_segments()
end
```

```
loop cpu.hlt() end                                             -- halt for good
while com1[5] & LSR_THR_EMPTY == 0 do cpu.pause() end           -- spin politely
if f.vector == EXCEPTION_PAGE_FAULT then
    exception_field("cr2", cpu.cr2())
end
cpu.set_cr3(root)                                              -- arch/x86/mmu.tmxl
return cpu.rdtsc()                                             -- arch/x86/entropy.tmxl
```

## mem

| Aufruf | Signatur | Expansion |
| --- | --- | --- |
| `mem.copy(dst, src, n)` | `(dst: @u8, src: @u8, n: u64)` | `rdi` = `dst`, `rsi` = `src`, `rcx` = `n`, `rep movsb` |
| `mem.set(dst, value, n)` | `(dst: @u8, value: u8, n: u64)` | `rdi` = `dst`, `al` = `value`, `rcx` = `n`, `rep stosb` |

- Beide kopieren vorwärts Byte für Byte (die Einstiegs-Stubs löschen das
  Direction-Flag), daher ist `mem.copy` nicht sicher, wenn sich die Bereiche
  überlappen und `dst` über `src` liegt. Auf aarch64 bewegen beide acht
  Bytes auf einmal und den Rest byteweise, vorwärts; nur überlappende
  Bereiche, bei denen `dst` weniger als acht Bytes über `src` liegt,
  enden anders (ADR 0130).
- Die Zeiger sind `@u8`. Arrays werden als `&a[0]` übergeben, andere
  Zeigertypen werden mit `trust @u8` umgewandelt, und `str`-Daten als
  `&s.bytes[0]`.

```
mem.copy(out, str_ptr(r), n)                                   -- tamxl/build.tmxl
mem.set(&install_buf[size], 0, sectors * BLK_SECTOR - size)    -- install.tmxl
mem.copy(&install_sector_buf[0], &INSTALL_MARKER.bytes[0], INSTALL_MARKER.len)
```

## sys

| Aufruf | Signatur | Expansion |
| --- | --- | --- |
| `sys.write(p, n)` | `(p: @u8, n: u64) -> u64` | ein indirekter Aufruf über das eingebaute Static `sys_services` mit `p` und `n` als Argumenten |
| `sys.call(n, p, b, c)` | `(n: u64, p: @T, b: u64, c: u64) -> u64` für jedes `@T` in den Speicher | ein indirekter Aufruf über das eingebaute Static `sys_call` mit den vier Argumenten |

`sys.write` übergibt die `n` Bytes bei `p` an die Umgebung, in der das
Programm läuft (ADR 0016). `sys.call` ist der allgemeine Eingang in die
Dienste des Kernels für einen Prozess (ADR 0049): `n` nennt den Dienst,
`p` zeigt auf einen Anfrage-Record oder einen Puffer im Speicher des
Programms, `b` und `c` sind zwei Wörter; die Nummern, Records und
typisierten Hüllen stehen in `lib/sys.tmxl` (`use "/lib/sys.tmxl"`), ein
neuer Dienst braucht also keine Änderung an den Compilern. `p` nimmt jeden
Zeiger in den Speicher (`@T`, `frame@T`, einen Arena-Zeiger oder `0`),
keinen `port@`-, `mmio@`- oder `phys@`-Zeiger. Die beiden sind die einzigen
Intrinsics, die Code aufrufen: Der Compiler erzeugt die gewöhnliche
Aufrufkonvention ([codegen.md](codegen.md#aufrufkonvention)), wobei das
Ziel dem Slot `sys_services` oder `sys_call` entnommen wird
([declarations.md](declarations.md#eingebaute-statics)):

```
...                            -- p into rax
push rax
...                            -- n into rax
push rax
lea rax, [rip + sys_services]  -- 48 8D 05 rel32
mov rax, [rax]                 -- 48 8B 00
call rax                       -- FF D0
add rsp, 16                    -- 48 83 C4 10
```

Das Ergebnis steht wie bei jedem Aufruf in `rax`, und wie nach jedem Aufruf
kann sich jedes Register außer `rbp` und `rsp` geändert haben. Der Compiler
erzeugt nur den Aufruf; worauf der Slot zeigt, liegt bei dem, der das
Programm lädt:

- Auf TamXOs füllen `run` und `test` den Slot mit der Adresse von
  `run_write` des Kernels. Es gibt Bytes, die im eigenen Speicher des
  Programms liegen (dem Laufpuffer), höchstens 65536 je Aufruf, an die
  Ausgabe der Sitzung weiter und liefert ihre Anzahl; ein Bereich außerhalb
  des Laufpuffers wird mit 0 abgelehnt. Die Ausgabe erscheint vor der
  Ergebniszeile ([tooling.md](tooling.md#der-compiler-auf-tamxos)).
- `tamxlc run` auf dem Entwicklungsrechner füllt ihn mit einem Thunk aus drei
  Bytes, `xor eax, eax; ret`: Die Ausgabe wird verworfen, und das Ergebnis
  ist 0.
- In einem Programm, für das niemand den Slot füllt, darunter der Kernel
  selbst, bleibt `sys_services` 0, und `sys.write` darf nicht aufgerufen
  werden.

```
-- hello.tmxl: prints a line on TamXOs, nothing with tamxlc run; result 7.
const HELLO: str = "hello from TamXOs\n"

proc kmain(u: u64) -> u64 in boot
    sys.write(&HELLO.bytes[0], HELLO.len)
    return 7
end
```

## atomic

Die atomaren Intrinsics (M51, ADR 0066) lesen und ändern ein 64-Bit-Wort
so, dass jeder Thread jede Änderung ganz und in einer Reihenfolge sieht.
Über sie benutzen Threads die Statics, die sie teilen
([types.md](types.md#der-kontext-worker)).

| Aufruf | Typ | Expansion |
| --- | --- | --- |
| `atomic.load(p)` | `T` | `mov rax, [rax]` |
| `atomic.store(p, v)` | kein Wert | `xchg [rax], rdx` |
| `atomic.swap(p, v)` | `T`, der alte Wert | `xchg [rax], rdx` |
| `atomic.add(p, v)` | `T`, der alte Wert | `lock xadd [rax], rdx` |
| `atomic.cas(p, old, new)` | `bool`, wahr, wenn das Wort `old` hielt und nun `new` hält | `lock cmpxchg [rcx], rdx` mit `old` in `rax`, dann `sete al` |

- `p` ist ein `@T`- oder `frame@T`-Zeiger und `T` ein 64-Bit-Ganzzahltyp:
  `u64`, `i64` oder ein benannter Typ über einem davon, nicht `secret`.
  Alles andere ist „atomic.add needs a pointer to a 64-bit integer, found
  @u32“. Die übrigen Argumente haben den Typ `T` („expected u64, found
  bool“).
- Die Anzahlen sind fest: „atomic.store takes 2 arguments, found 1“; ein
  unbekannter Name ist „unknown intrinsic atomic.inc“.
- Wie `cpu`, `mem` und `sys` haben die atomaren Intrinsics keinen Kontext.
- In einem Run-Programm prüft jedes, dass das Wort im Programm und auf
  einer 8-Byte-Grenze liegt; beides Fehlschlagen ist der Bounds-Fehler
  ([codegen.md](codegen.md#atomare-operationen)).
- Auf aarch64 ist ein Laden `ldar`, ein Speichern `stlr` mit `dmb ish`,
  und swap, add und cas sind Schleifen aus `ldxr`/`stlxr` mit `dmb ish`;
  sie brauchen das Wort auf einer 8-Byte-Grenze. Eine Prüfung für
  aarch64 weist `&place` neben seiner Grenze nach den Versätzen der
  Records ab, die sie sieht („atomic.add needs an 8-byte aligned word on
  aarch64; this one lies at byte 13 of its record“), und ein Wort hinter
  einem schief liegenden Zeiger löst den Fehler zur Laufzeit aus
  (ADR 0130).

```
static hits : u64 shared

proc count_hit() in any
    atomic.add(&hits, 1)
end
```

## arena

Die Arena-Intrinsics nehmen Elemente aus einer Arena, zählen sie und leeren
eine Lebensdauer (ADR 0020, [types.md](types.md#arenen-und-lebensdauern)). `A`
ist eine Arena `A : [T; N] in L` und `L` ihre Lebensdauer.

| Aufruf | Typ | Erlaubt in | Wirkung |
| --- | --- | --- | --- |
| `arena.new(A)` | `A@T` | Prozeduren `in L` | nimmt das nächste Element, genullt, und gibt seine Adresse zurück; 0, wenn die Arena voll ist |
| `arena.new(A, n)` | `A@T` | Prozeduren `in L` | nimmt `n` aufeinanderfolgende Elemente, genullt, und gibt die Adresse des ersten zurück; 0, wenn weniger als `n` übrig sind, und dann wird nichts genommen |
| `arena.used(A)` | `u64` | Prozeduren `in L` | die Zahl der seit dem letzten Reset genommenen Elemente |
| `arena.reset(L)` | kein Wert | `thread`- und `boot`-Prozeduren | nullt jede Wurzel von `L`, setzt dann den Zähler jeder Arena von `L` auf 0 |

- Das erste Argument ist ein Name, kein Ausdruck: `arena.new(1)` ist das
  „expected a name, found number 1“ des Parsers. Es muss für `new` und `used`
  eine Arena nennen („unknown arena 'x'“) und für `reset` eine Lebensdauer
  („unknown lifetime 'x'“).
- Die Anzahl `n` darf jeden Ganzzahltyp haben, auch einen benannten („the
  count of arena.new must be an integer“); eine Secret-Anzahl ist „secret
  values cannot steer control flow“, da der Vergleich mit dem freien Platz ein
  Sprung ist. Der Vergleich ist vorzeichenlos über das ganze Wort: Eine
  negative Anzahl ist eine riesige und ergibt 0, und `n` = 0 nimmt nichts und
  gibt die Adresse von Element `arena.used(A)` zurück.
- Die Argumentzahlen sind fest: „arena.new takes 1 or 2 arguments, 3 given“,
  „arena.used takes 1 arguments, 2 given“, „arena.reset takes 1 arguments, 2
  given“.
- `arena.new` und `arena.used` sind Ausdrücke und nehmen Postfix-Operatoren
  (`arena.new(nodes).value`); `arena.reset` steht allein als Anweisung, und
  als Wert ist es „a value is needed here, found unit“.
- Ein neues Element besteht nur aus Nullbytes: Ganzzahlen 0, Zeiger null, eine
  Union ihr erster Fall mit Payload null.
- Außerhalb ihrer Kontexte ist ein Intrinsic „arena nodes can only be used in
  context compile“ oder „arena.reset can only be used in context thread or
  boot“ ([checker.md](checker.md#arenen-und-lebensdauern)); Konstanten,
  Static-Initialisierer und Array-Längen können `new` oder `used` nicht
  verwenden.
- Kein Interrupt-Schutz: Kein Interrupt-Handler kann eine Lebensdauer
  erreichen, also liest und erhöht `arena.new` den Zähler ohne `cli`, und der
  Reset braucht kein Warten.

```
proc push(v: u64) -> bool in compile         -- types.md: Arenas and lifetimes
    n = arena.new(nodes)
    if n == 0 then return false end
    n.value <- v
    n.next <- first
    first <- n
    return true
end

proc command() -> u64 in thread
    arena.reset(compile)
    push(1)
    push(2)
    return sum_all()
end
```

Die Expansionen sind kurz und fest: `arena.new` vergleicht die Anzahl mit dem
freien Platz, erhöht den Zähler und löscht die neuen Elemente mit `rep stosb`,
`arena.used` lädt den Zähler, und `arena.reset` löscht jede Wurzel mit
`rep stosb` und speichert 0 in jeden Zähler. Die genauen Sequenzen stehen in
[codegen.md](codegen.md#arenen).

## float

Die Gleitkomma-Intrinsics (M80, ADR 0111). Sie sind in jedem Programm
erlaubt, auch im eingeschränkten Modus, und in einem Kernel-Build
zurückgewiesen („floating point is only for programs“).

| Aufruf | Signatur | Expansion |
| --- | --- | --- |
| `float.sqrt(x)` | `f64 -> f64`, `f32 -> f32`, ein benannter Gleitkommatyp behält seinen Namen | `sqrtsd`/`sqrtss`, korrekt gerundet |
| `float.bits(x)` | `f64 -> u64`, `f32 -> u32` | keine: Das Muster ist der Wert |
| `float.from_bits(b)` | `u64 -> f64` | keine |
| `float.from_bits32(b)` | `u32 -> f32` | keine |
| `float.flags()` | `-> u64` | die Ausnahme-Flags von MXCSR: 1 ungültig, 2 denormal, 4 Division durch null, 8 Überlauf, 16 Unterlauf, 32 ungenau |
| `float.clear_flags()` | | löscht sie |
| `float.rounding()` | `-> u64` | 0 zum nächsten Wert, 1 abwärts, 2 aufwärts, 3 zur Null hin |
| `float.set_rounding(m)` | `u64` | setzt den Modus (`m & 3`) |

- `float.sqrt` und `float.bits` nehmen beide Formate; ihr Argument wird
  ohne erwarteten Typ geprüft, also ist `float.sqrt(2.0)` ein `f64`.
  Andere Argumentzahlen sind „float.sqrt takes 1 arguments, 2 given“.
- Konstante Argumente werden gefaltet: `const S: f64 = float.sqrt(2.0)`,
  `const INF: f64 = float.from_bits(0x7FF0000000000000)`.
- Die Ausnahmen bleiben maskiert: Ein Programm kann nicht erreichen, dass
  eine ungenaue oder ungültige Operation einen Trap auslöst. Jeder
  Prozess und Thread hat sein eigenes MXCSR, sodass ein Rundungsmodus,
  der in einem gesetzt wird, keinen anderen erreicht; `run` und `test`
  beginnen mit Rundung zum nächsten Wert und ohne Flags. Die
  Konstantenfaltung rundet immer zum nächsten Wert, welchen Modus ein
  Programm auch setzt.
- Ein unbekannter Name ist „unknown intrinsic float.frob“.

## Zurückgestellt

`mul_wide` (das 128-Bit-Produkt) und `add_carry` waren mit der Kryptografie
von M3 geplant und existieren nicht; an ihre Stelle treten die
Ganzzahl-Intrinsics `int.*` von M109, darunter `int.mul_hi` und `int.carry`
([roadmap9.md](../roadmap9.md), ADR 0155).

Siehe auch: [codegen.md](codegen.md) · [expressions.md](expressions.md#aufrufe) ·
[asm.md](asm.md) · [checker.md](checker.md#eingeschränkter-modus) ·
`docs/decisions/0016-safe-run.md` · `docs/decisions/0020-arenas.md`
