# Code-Generierung

*Deutsche Fassung von [docs/language/codegen.md](../../language/codegen.md); das englische Original ist maßgeblich.*

Der Code-Generator (`seed/src/lang/codegen/`, portiert als
`kernel/tamxl/gen.tmxl` und `gen_x86.tmxl`) übersetzt das geprüfte
Programm mit dem projekteigenen Encoder in x86-64-Maschinencode: Eine
Absenkung durchläuft das Programm und steuert einen Emitter von
Operationen einer Stapelmaschine (ADR 0129,
[m87-design.md](../kernel/m87-design.md)). Er ist bewusst einfach
(ADR 0002): Jeder Ausdruck läuft über einen Akkumulator, es gibt keine
Registerzuteilung und keinen Optimierer, und das ganze Programm wird ein
einziger Byte-Vektor. Das Label `secret` erreicht ihn nicht: Ein `secret T`
wird genau wie `T` erzeugt, sodass ein markiertes Programm zu denselben Bytes
übersetzt wie das unmarkierte (ADR 0013).
Benannte Ganzzahltypen erreichen ihn ebenfalls nicht: Jede Entscheidung über
einen Typ verwendet den Basistyp, sodass `type BlobIndex = u64` kein Byte
ändert (ADR 0015). Diese Seite beschreibt die
Aufrufkonvention, Stack-Frames, Laden und Speichern je Space, Unions mit
`match` und `is`, Arenen, den Aufruf `sys.write`, die Einstiegs-Stubs, das
Image-Layout und die bekannten Probleme.

## Ausdrücke: Akkumulator plus Stack

- Jeder Ausdruck hinterlässt seinen Wert in `rax`.
- Ein binärer Operator wertet den linken Operanden aus, legt ihn auf den
  Stack, wertet den rechten Operanden aus, verschiebt ihn nach `rcx`, holt
  den linken Operanden nach `rax` und wendet die Instruktion an (`add`,
  `sub`, `imul`, `div`/`idiv`, `shl`, `shr`/`sar`, `and`, `or`, `xor`).
- Das Ergebnis wird danach auf seinen Typ normalisiert: `movzx eax, al` für
  `u8`, `movzx eax, ax` für `u16`, `mov eax, eax` für `u32`, `movsx rax, al`
  für `i8`, `movsx rax, ax` für `i16`, `movsxd rax, eax` für `i32`; `u64`,
  `i64`, Zeiger und `bool` brauchen nichts.
- Vergleiche erzeugen `cmp rax, rcx`, `setcc al` und `movzx eax, al`, mit den
  vorzeichenbehafteten Bedingungscodes für `i8` bis `i64` und sonst den
  vorzeichenlosen.
- `and`/`or` testen jeden Operanden mit `test eax, eax` und springen; das
  Ergebnis wird als 0 oder 1 materialisiert.
- Vorzeichenloses `/` und `%` löschen `rdx` und benutzen `div`;
  vorzeichenbehaftete benutzen `cqo` und `idiv`. `%` nimmt den Rest aus
  `rdx`.
- Konstante Ausdrücke werden als ein einziges `mov rax, imm` ausgegeben
  (`xor eax, eax` für 0).

Übersetzter Code benutzt `rax`, `rcx` und `rdx` als Arbeitsregister, `rbp`
als Frame-Zeiger und `rsp` als Stack-Zeiger; Blockoperationen (ein lokales
Record oder Array nullen, `mem.copy`, `mem.set`) benutzen zusätzlich `rdi`
und `rsi`. Gleitkomma (ADR 0111) benutzt nur `xmm0` und `xmm1`, und nur
innerhalb einer Operation: Werte leben wie jeder andere Wert in `rax` und
auf dem Stack ([Gleitkommazahlen](#gleitkommazahlen)). Kein x87- oder
MMX-Register wird berührt, und das Direction-Flag gilt als gelöscht (die
Einstiegs-Stubs führen `cld` aus).

## Gleitkommazahlen

`f64`- und `f32`-Werte sind Bitmuster in `rax`; eine Operation verschiebt
sie nach `xmm0` und `xmm1`, rechnet und verschiebt das Ergebnis zurück.
`movq` verschiebt ein `f64` zwischen `rax` und einem XMM-Register, `movd`
ein `f32` (seine obere Hälfte bleibt null). Nach `push rax; <right>; mov
rcx, rax; pop rax` steht der linke Operand in `rax`, der rechte in `rcx`:

| Operation | Code (`f64`; `f32` nimmt die `ss`-Formen und `movd`) |
| --- | --- |
| `a + b`, `-`, `*`, `/` | `movq xmm0, rax; movq xmm1, rcx; addsd xmm0, xmm1; movq rax, xmm0` (`subsd`, `mulsd`, `divsd`) |
| `a < b`, `a <= b` | `ucomisd xmm1, xmm0; seta al` (`setae`), dann `movzx eax, al` |
| `a > b`, `a >= b` | `ucomisd xmm0, xmm1; seta al` (`setae`) |
| `a == b` | `ucomisd xmm0, xmm1; sete al; setnp cl; and al, cl` |
| `a != b` | `ucomisd xmm0, xmm1; setne al; setp cl; or al, cl` |
| `-a` | `mov rcx, 0x8000…; xor rax, rcx`; `xor eax, 0x80000000` für `f32` |
| Ganzzahl `as` Gleitkomma | `cvtsi2sd xmm0, rax`; ein `u64` ab 2^63 wird mit erhaltenem niedrigstem Bit halbiert, konvertiert und mit `addsd` verdoppelt |
| Gleitkomma `as` Ganzzahl | NaN (`ucomisd xmm0, xmm0; jp`) ergibt 0, Werte an oder jenseits der Grenzen des Typs (`mov rcx, imm64; movq xmm1, rcx; ucomisd`) dessen kleinsten oder größten Wert, der Rest `cvttsd2si rax, xmm0`; ein `u64` ab 2^63 wird um 2^63 vermindert konvertiert, und sein oberstes Bit wird wieder gesetzt |
| `f32` ↔ `f64` | `cvtss2sd` und `cvtsd2ss` |
| `float.sqrt(x)` | `sqrtsd xmm0, xmm0` |
| `float.flags()`, `float.rounding()` | `push rax; stmxcsr [rsp]; pop rax`, dann die Flag-Bits oder `shr eax, 13; and eax, 3` |
| `float.set_rounding(m)` | der Modus in den Bits 13 und 14 von MXCSR über `stmxcsr`, `and`, `or` und `ldmxcsr` auf einem Stack-Platz |

Ein Kleiner-als vergleicht den rechten Operanden mit dem linken, sodass
ein ungeordnetes Paar (ein NaN) die Bedingung falsch lässt; `==` und `!=`
prüfen aus demselben Grund das Paritäts-Flag. Gleitkomma-Konstanten
werden gefaltet und als `mov rax, imm64` ihres Musters ausgegeben. Nur
`xmm0` und `xmm1` ändern sich, und die darf ein Aufgerufener nach der
Windows-ABI von `tamxlc run` ändern; der Host-Thunk sichert den
FPU-Zustand des Hosts rund um ein Programm, da ein Programm MXCSR ändern
darf.

## Aufrufkonvention

| Punkt | Regel |
| --- | --- |
| Argumente | von links nach rechts ausgewertet, jedes als 64-Bit-Wort auf den Stack gelegt |
| Aufruf | `call rel32` für eine benannte Prozedur, `call rax` für einen Prozedurwert und für `sys.write` und `sys.call` |
| Aufräumen | der Aufrufer entfernt die Argumente mit `add rsp, 8 * n` |
| Ergebnis | in `rax`, auf den Ergebnistyp normalisiert |
| Erhalten | nur `rbp` und `rsp`; jedes andere Register darf sich ändern |
| Stack-Ausrichtung | 8 Byte; keine 16-Byte-Ausrichtung, da keine SSE-Instruktion einen Speicheroperanden nimmt |

Im Aufgerufenen, nach dessen Prolog:

| Adresse | Inhalt |
| --- | --- |
| `[rbp + 16 + 8 * (n - 1 - i)]` | Parameter `i` von `n` (der letzte bei `[rbp + 16]`) |
| `[rbp + 8]` | Rücksprungadresse |
| `[rbp]` | das `rbp` des Aufrufers |
| `[rbp - 8]` und darunter | Lokale |

Ein `asm proc` hat keinen Prolog, daher liegt beim Einsprung das letzte
Argument bei `[rsp + 8]` und das erste bei `[rsp + 8 * n]`
([declarations.md](declarations.md#asm-proc)).

```
-- add3(1, 2, 3) compiles to:
mov rax, 1
push rax
mov rax, 2
push rax
mov rax, 3
push rax
call add3
add rsp, 0x18
```

## Stack-Frames

```
push rbp
mov rbp, rsp
sub rsp, frame        -- omitted when there are no locals
...                   -- every return jumps to the one epilogue
mov rsp, rbp
pop rbp
ret
```

- Jedes Lokal, einschließlich des versteckten Limits jeder `for`-Schleife,
  der versteckten Adresse jedes `match`, jeder `case`-Bindung und jeder
  `is`-Bindung, erhält einen eigenen Slot: seine auf ein Vielfaches von 8
  aufgerundete Größe, mindestens 8 Byte. Die Slots werden in der Reihenfolge
  der Deklaration der Lokale von `rbp` abwärts angelegt und nie
  wiederverwendet. Die Frame-Größe ist die Summe, aufgerundet auf 16.
- `name = expr` und `var name = expr` speichern das 64-Bit-`rax` in den
  Slot.
- `var name: T` ohne Wert speichert für Werttypen eine 64-Bit-Null und leert
  für Records, Unions und Arrays den ganzen Slot mit `rep stosb`.
- Das Lesen eines Parameters ist ein 64-Bit-Laden (`mov rax, [rbp + d]`); der
  Aufrufer hat ihn normalisiert gepusht. Das Lesen eines Lokals lädt mit dem
  Typ des Lokals, in den Formen eines Ladens aus dem Speicher:
  `movzx eax, byte [rbp + d]` für `u8` und `bool`,
  `movzx eax, word [rbp + d]` für `u16`, `mov eax, dword [rbp + d]` für
  `u32`, `movsx rax, byte [rbp + d]` für `i8`, `movsx rax, word [rbp + d]`
  für `i16`, `movsxd rax, dword [rbp + d]` für `i32` und
  `mov rax, [rbp + d]` für alles Übrige.
- Ein Speichern mit `<-` in ein Lokal schreibt alle 64 Bit (`lea rax,
  [rbp + d]`, der Wert, `mov [rcx], rax`), gleich welchen Typ das Lokal hat,
  sodass der Slot den auf seinen Typ normalisierten Wert enthält. Ein
  Speichern über einen `frame@`-Zeiger schreibt nur die Breite des Typs, was
  das typisierte Lesen unschädlich macht.

## Places, Laden und Speichern

Die Adresse eines Places wird in `rax` berechnet: `lea rax, [rbp + d]` für
Lokale und Parameter, `lea rax, [rip + static]` für Statics, der
Zeigerwert für `p^`, dazu für Felder ein Feldoffset (`add rax, offset`). Ein
Index mit konstantem Wert addiert `index * sizeof(T)` direkt; andernfalls
wird die Basis auf den Stack gelegt, der Index ausgewertet und multipliziert
(`imul rax, rax, size`) und die Basis addiert.

Laden nimmt die Adresse in `rax` und hinterlässt den Wert in `rax`; Speichern
nimmt die Adresse in `rcx` und den Wert in `rax`. Die Tabelle gilt für
Statics, Felder, Elemente und Speichern über Zeiger; `<-` in ein Lokal
benutzt immer das 8-Byte-Speichern (siehe [Stack-Frames](#stack-frames)).

| Space | Typ | Laden | Speichern |
| --- | --- | --- | --- |
| `mem`, `mmio`, `frame`, Arenen | `u8`, `bool` | `movzx eax, byte [rax]` | `mov [rcx], al` |
| | `u16` | `movzx eax, word [rax]` | `mov [rcx], ax` |
| | `i8` | `movsx rax, byte [rax]` | `mov [rcx], al` |
| | `i16` | `movsx rax, word [rax]` | `mov [rcx], ax` |
| | `u16be` | `movzx eax, word [rax]`, `xchg al, ah` | `xchg al, ah`, `mov [rcx], ax` |
| | `u32` | `mov eax, [rax]` | `mov [rcx], eax` |
| | `u32be` | `mov eax, [rax]`, `bswap eax` | `bswap eax`, `mov [rcx], eax` |
| | `i32` | `movsxd rax, dword [rax]` | `mov [rcx], eax` |
| | 8-Byte-Typen | `mov rax, [rax]` | `mov [rcx], rax` |
| `port` | `u8` | `mov dx, ax`, `in al, dx`, `movzx eax, al` | `mov dx, cx`, `out dx, al` |
| | `u16` | `mov dx, ax`, `in ax, dx`, `movzx eax, ax` | `mov dx, cx`, `out dx, ax` |
| | `u32` | `mov dx, ax`, `in eax, dx` | `mov dx, cx`, `out dx, eax` |
| `phys` | | vom Checker zurückgewiesen | vom Checker zurückgewiesen |

Eine zusammengesetzte Zuweisung `t op= e` (M105) braucht keine eigene
Operation: die Adresse von `t`, ihre Adressprüfung (nicht für eine direkt
genannte lokale Variable oder einen Static), `push rax`, das Laden von
`t` (eine lokale Variable über ihren Rahmenplatz), `push rax`, der Wert
von `e`, das Holen des linken Operanden, der Operator (`binary` oder
`float_binary`), das Kürzen auf den Typ des Ziels, `pop rcx` und der
Store; ein Store auf eine lokale Variable schreibt alle 64 Bit, wie bei
`<-`. Für `x += n` mit `x` als lokaler `u8`-Variable und `n` als
`u8`-Parameter:

```
lea rax, [rbp - 8]         -- die Adresse
push rax
movzx eax, byte [rbp - 8]  -- der Wert von x
push rax
mov rax, [rbp + 16]        -- n
mov rcx, rax
pop rax
add rax, rcx
movzx eax, al              -- auf u8 gekürzt
pop rcx
mov [rcx], rax             -- der ganze Platz
```

So wird ein `mmio@`-Place je einmal geladen und gespeichert, ein
`port@`-Place nimmt ein `in` und ein `out`, und ein Big-Endian-Feld
tauscht bei beidem. Auf AArch64 laufen dieselben Operationen des
Emitters.

Ohne Optimierer wird jedes Laden und Speichern im Quelltext genau einmal und
in Reihenfolge ausgegeben, was `mmio@` verlangt; der Space behält diese
Garantie bei, sollte ein Optimierer erscheinen. Eine Union wird nie als Wert
geladen oder gespeichert; ein solches Laden zu erreichen ist ein interner
Fehler.

## Unions

Eine Union belegt 8 oder 16 Byte: das Tag (`u64`, der Fall-Index in
Deklarationsreihenfolge) bei Offset 0 und das Payload-Wort bei Offset 8
([types.md](types.md#unions)). Der Seed und der Compiler in TamXL geben
genau diese Sequenzen aus, sodass beide dieselben Bytes erzeugen.

`place <- U.Case(e)`:

```
...                       -- address of the place into rax
push rax
...                       -- the payload e into rax (only with a payload)
pop rcx
mov [rcx+8], rax          -- only with a payload: 48 89 41 08
mov qword [rcx], tag      -- 48 C7 01 imm32
```

`match` mit dem versteckten Slot `S` und einem Bindungs-Slot `B` je gebundenem Zweig:

```
...                       -- a place: its address; a pointer: its value
mov [rbp-S], rax
-- for each arm in source order:
mov rax, [rbp-S]
cmp qword [rax], tag      -- always the imm32 form: 48 81 38 imm32
jne next                  -- 0F 85 rel32
mov rax, [rax+8]          -- only with a binding: 48 8B 40 08
mov [rbp-B], rax          -- only with a binding
...                       -- the arm's block
jmp end
next:
-- after the arms:
...                       -- the else block, if any
end:
```

Jeder Zweig endet mit `jmp end`, auch der letzte, sodass ohne `else` der
letzte Sprung die Verschiebung null hat und ein Tag, den kein Zweig nennt, zu
`end` durchfällt. Eine Bindung wird wie jedes Lokal gelesen, erweitert vom
Typ des Payloads.

Ein Arm mit einem einzigen Fall behält die obige Sequenz Byte für Byte. Ein
Arm mit zwei oder mehr Fällen (`case A, B then`) vergleicht jeden aufgeführten
Fall und betritt seinen Block beim ersten Treffer:

```
mov rax, [rbp-S]
cmp qword [rax], tagA     -- for each listed case in arm order: 48 81 38 imm32
je body                   -- 0F 84 rel32
cmp qword [rax], tagB
je body
jmp next                  -- E9 rel32
body:
...                       -- the arm's block
jmp end
next:
```

`expr is Case`:

```
...                       -- a place: its address; a pointer: its value
cmp qword [rax], tag      -- 48 81 38 imm32
sete al
movzx eax, al
```

`if u is Case(x) then` (auch als `elif`) mit dem Bindungs-Slot `B` erzeugt kein
`test eax, eax; je`:

```
...                       -- a place: its address; a pointer: its value
cmp qword [rax], tag      -- 48 81 38 imm32
jne next                  -- 0F 85 rel32
mov rax, [rax+8]          -- 48 8B 40 08
mov [rbp-B], rax
...                       -- the branch's block
jmp end
next:
```

## Arenen

Eine Arena `A : [T; N] in L` wird an ihrer Stelle in der Liste der Statics zu
zwei Statics: dem Zähler `A.used`, einem `u64`, und den Elementen `A`, einem
`[T; N]` (ADR 0020). Beide sind nullgefüllt und liegen daher im bss, jedes auf
einem Vielfachen von 8 wie jedes Static, und die Map führt sie als
`kernel.A.used` und `kernel.A`. Sie sind nie Wurzeln einer Lebensdauer. Ein
Zeiger in eine Arena wird genau wie ein `@T` erzeugt: Loads, Stores, `match`
und `is` durch ihn, und `A[i]` und `&A[i]` wie die Elemente eines statischen
Arrays. Die drei Intrinsics werden inline expandiert; der Seed und der
Compiler in TamXL erzeugen genau diese Sequenzen.

`arena.new(A, n)` wertet zuerst `n` nach `rax` aus; `arena.new(A)` beginnt
stattdessen mit `mov rax, 1` (`48 C7 C0 01 00 00 00`). `N` ist die Elementzahl,
`S` die Elementgröße `sizeof(T)`:

```
lea rcx, [rip + A.used]   -- 48 8D 0D rel32
mov rdx, N                -- 48 C7 C2 imm32
sub rdx, [rcx]            -- 48 2B 11: the free elements
cmp rax, rdx              -- 48 39 D0
ja full                   -- 0F 87 rel32: unsigned, more than are free
mov rdx, [rcx]            -- 48 8B 11: the index of the first new element
add [rcx], rax            -- 48 01 01
imul rcx, rax, S          -- 48 6B C8 ib, or 48 69 C8 id for S above 127: the bytes to clear
imul rax, rdx, S          -- 48 6B C2 ib, or 48 69 C2 id: the offset of the first new element
lea rdi, [rip + A]        -- 48 8D 3D rel32
add rdi, rax              -- 48 01 C7
mov rdx, rdi              -- 48 89 FA
xor eax, eax              -- 31 C0
rep stosb                 -- F3 AA: zeroes n * S bytes
mov rax, rdx              -- 48 89 D0: the result
jmp done                  -- E9 02 00 00 00
full:
xor eax, eax              -- 31 C0: the result 0, nothing taken
done:
```

`arena.used(A)` lädt den Zähler:

```
lea rax, [rip + A.used]   -- 48 8D 05 rel32
mov rax, [rax]            -- 48 8B 00
```

`arena.reset(L)` nullt zuerst jede Wurzel von `L` vollständig, in der
Reihenfolge der Statics:

```
lea rdi, [rip + root]     -- 48 8D 3D rel32
mov rcx, size             -- 48 C7 C1 imm32: the root's size in bytes
xor eax, eax              -- 31 C0
rep stosb                 -- F3 AA
```

und setzt dann den Zähler jeder Arena von `L` auf 0, in Deklarationsreihenfolge:

```
lea rax, [rip + A.used]   -- 48 8D 05 rel32
mov qword [rax], 0        -- 48 C7 00 00 00 00 00
```

- Der Reset lässt die Elemente, wie sie sind; `arena.new` löscht sie, wenn es
  sie ausgibt. Ein Reset kostet daher einen Store je Arena plus die Bytes der
  Wurzeln, und eine Allokation die Bytes, die sie nimmt.
- Keine der beiden Sequenzen ist gegen Interrupts geschützt (kein `cli`): Kein
  Interrupt-Handler kann eine Lebensdauer erreichen.
- Der Sandbox-Modus von Run-Programmen ändert keine der drei Sequenzen, die die
  Arena-Statics wie die eigenen Worte des Programms mit Namen ansprechen.
  Zugriffe über Arena-Zeiger und auf `A[i]` bekommen genau den Code und die
  Prüfungen von `@T`-Zugriffen und Elementen statischer Arrays
  ([Sandbox-Prüfungen](#sandbox-prüfungen)).

## Kontrollfluss

Alle Sprünge sind `jmp rel32` oder `jcc rel32`; es gibt keine kurzen
Sprünge.

- `if` und `while` werten die Bedingung aus, `test eax, eax` und `je` hinter
  den Zweig oder die Schleife; eine Bedingung `u is Case(x)` eines `if` oder
  `elif` vergleicht das Tag direkt ([Unions](#unions)).
- `for` speichert den Anfang in den Zähler-Slot und das Ende in den
  versteckten Limit-Slot, dann läuft die Schleife über `cmp rax, [limit]` mit
  `jae` (vorzeichenlos) oder `jge` (vorzeichenbehaftet) zum Ausgang und
  `inc qword [counter]` vor dem nächsten Test. `continue` springt zum
  Inkrement.
- Ein `for` mit `..=`, `by` oder `reverse` (M106) prüft den Bereich einmal
  und schreitet ohne Überlauf fort ([unten](#for-mit-schritt-und-rückwärts)).
- `match` vergleicht das Tag Zweig für Zweig mit `cmp` und `jne`, ein
  Mehrfach-Fall-Arm mit je einem `cmp` und `je` pro Fall ([Unions](#unions));
  ein Wert-`match` vergleicht den Wert ([unten](#wert-match)).
- `break` springt zum Schleifenausgang, `return` zum Epilog. Ein `break
  name` oder `continue name` mit Label springt zum Ausgang oder zum
  continue-Ziel der umgebenden Schleife dieses Namens; die Abbildung
  merkt sich zu jeder Schleife, die sie betritt, ihr Label (M105).

Die Intrinsics werden inline expandiert ([intrinsics.md](intrinsics.md)).

### for mit Schritt und rückwärts

Aufwärts bekommt der Zähler-Slot `C` den Anfang und der Limit-Slot `L`
das Ende, rückwärts bekommt `L` den Anfang und `C` das Ende. Dann, mit
`low` und `high` als den Slots von Anfang und Ende:

```
mov rax, [rbp-low]
cmp rax, [rbp-high]
jge end                   -- vorzeichenlos jae; mit ..= jg oder ja
dec qword [rbp-high]      -- nur bei ..: high wird zur Spitze des Bereichs
top:
...                       -- der Rumpf
next:                     -- hierhin springt continue
mov rax, [rbp-L]          -- aufwärts: die Spitze minus den Zähler
sub rax, [rbp-C]          -- rückwärts: mov rax, [rbp-C]; sub rax, [rbp-L]
cmp rax, step             -- imm32, oder mov rcx, imm64 und cmp rax, rcx
jb end                    -- weniger als step Werte übrig: fertig
add qword [rbp-C], step   -- rückwärts: sub
jmp top
end:
```

Der Abstand ist vorzeichenlos in 64 Bit, also läuft der Zähler nie über
das Ende des Bereichs hinaus, auch beim größten Wert seines Typs.
AArch64 macht dasselbe mit x0 und x1 (`b.ge`, `b.hs`, `b.gt`, `b.hi`,
`b.lo`).

### Wert-match

Ein `match` auf einer Ganzzahl oder einem `bool` speichert den Wert in
seinen verborgenen Slot `S` und vergleicht ihn je Zweig; jeder Eintrag
springt in den Block des Zweigs:

```
...                       -- der Wert des Subjekts nach rax
mov [rbp-S], rax
-- für jeden Zweig in Quelltextreihenfolge:
mov rax, [rbp-S]
cmp rax, v                -- ein Wert: imm32 vorzeichenerweitert, sonst mov rcx, imm64; cmp rax, rcx
je body
mov rcx, rax              -- ein Bereich lo .. hi oder lo ..= hi der Breite w
sub rcx, lo               -- entfällt bei lo = 0; rdx hält ein lo mit 64 Bit
cmp rcx, w                -- rdx hält ein w über 31 Bit
jb body
jmp next
body:
...                       -- der Block des Zweigs
jmp end
next:
-- nach den Zweigen: der else-Block, falls vorhanden
end:
```

Ein Bereich über jeden Wert des Typs ist ein einfaches `jmp body`.
AArch64 vergleicht x0 mit `#imm12` oder über x17 und hält die Differenz
eines Bereichs in x16.

## Atomare Operationen

Die atomaren Intrinsics (M51) werten zuerst den Zeiger aus und halten den
Wert in `rdx`; im Sandbox-Modus wird das Wort mit der Adressprüfung für 8
Bytes geprüft, dann `test al, 7` (`F6 C0 07`) und `jnz trap` (`0F 85
rel32`):

```
atomic.load(p):      p; [Prüfung]; mov rax, [rax]
atomic.store(p, v):  p; push rax; v; mov rdx, rax; pop rax; [Prüfung]; xchg [rax], rdx
atomic.swap(p, v):   wie store, dann mov rax, rdx
atomic.add(p, v):    wie store mit lock xadd [rax], rdx, dann mov rax, rdx
atomic.cas(p, o, n): p; push rax; o; push rax; n; mov rdx, rax; mov rax, [rsp + 8];
                     [Prüfung]; mov rcx, rax; pop rax; add rsp, 8;
                     lock cmpxchg [rcx], rdx; sete al; movzx eax, al
```

`xchg` mit Speicher sperrt der Prozessor selbst, und x86 hält Laden und
Speichern ausgerichteter Wörter ganz, also braucht es keinen weiteren
Zaun. `locked m do ... end` ist der Aufruf `lock_take(&m)`, der Rumpf und
der Aufruf `lock_give(&m)`, erzeugt wie alle Aufrufe; der Parser macht die
beiden Aufrufe, der Checker prüft sie wie andere.

## Sandbox-Prüfungen

Im Sandbox-Modus prüft der Generator jeden Speicherzugriff des Programms
gegen `[sys_low, sys_high)`, zwei eingebaute Statics, die die Umgebung mit
den Grenzen des Run-Puffers füllt (ADR 0017). Der Modus ist ein Flag des
Generators, nicht des Checkers: `generate(..., sandbox: bool)` im Seed,
gesetzt von `tamxlc check` und `tamxlc run` mit `--restricted` und false für
`tamxlc build`; das Static `gen_sandbox` im Compiler in TamXL, gesetzt vom
`run` der Shell. Ohne das Flag werden weder Prüfungen noch ein Trap-Block
erzeugt, sodass der Kernel und jedes uneingeschränkte Programm vom Modus
nichts tragen als die drei Null-Slots. Der Seed und der Compiler in TamXL
erzeugen genau diese Sequenzen.

Adressprüfung, mit der Adresse in `rax`, für einen Zugriff von `width`
Byte:

```
lea rcx, [rip + sys_low]   -- 48 8D 0D rel32
cmp rax, [rcx]             -- 48 3B 01
jb trap                    -- 0F 82 rel32
lea rcx, [rip + sys_high]  -- 48 8D 0D rel32
mov rcx, [rcx]             -- 48 8B 09
sub rcx, width             -- 48 83 E9 ib: 1, 2, 4, 8, or 16 for a union
cmp rax, rcx               -- 48 39 C8
ja trap                    -- 0F 87 rel32
```

| Zugriff | Wo die Prüfung steht | Breite |
| --- | --- | --- |
| Laden eines Feldes, eines Elements oder von `p^` | nach der Adresse, vor dem Laden | die Breite des geladenen Typs (1, 2, 4 oder 8) |
| `<-` auf ein Feld, ein Element oder `p^` | nach der Adresse, vor `push rax` | die Breite des gespeicherten Typs |
| zusammengesetzte Zuweisung auf ein Feld, ein Element oder `p^` | nach der Adresse, vor `push rax`, einmal für Laden und Store | die Breite des Place |
| Union-Literal auf ein Feld, ein Element oder `p^` | nach der Adresse, vor `push rax` | die Größe der Union: 16, oder 8 ohne Payloads |
| `match` oder `is` auf ein Feld, ein Element, `p^` oder einen Zeiger auf eine Union | nach der Adresse oder dem Zeiger, vor dem ersten `cmp` | die Größe der Union |
| `mem.copy(dst, src, n)` | nach `n`, auf `[src, src + n)` und `[dst, dst + n)` | `n` |
| `mem.set(dst, v, n)` | nach `n`, auf `[dst, dst + n)` | `n` |

Nicht geprüft werden: direkt benannte Lokale, Parameter und Statics, gelesen
oder geschrieben, auch als Union-Subjekt oder Ziel eines Union-Literals –
sie sind die eigenen Worte des Programms; `&place`, das eine Adresse ohne
Zugriff berechnet; die Tag-Vergleiche und Payload-Lesezugriffe von `match`
und `is`, die die Prüfung des Subjekts abdeckt; `sys.write`, dessen
Bereich der Kernel prüft; und die Sequenzen von `arena.new`, `arena.used` und
`arena.reset`, die nur die Arena-Statics erreichen, die sie nennen
([Arenen](#arenen)).

`mem.copy` und `mem.set` prüfen einen Bereich mit der Anzahl in `rdx`,
nachdem beide Zeiger abgelegt sind und die Anzahl in `rax` steht:

```
mov rdx, rax               -- 48 89 C2: n
mov rax, [rsp]             -- 48 8B 04 24: src, mem.copy only
check_range
mov rax, [rsp + 8]         -- 48 8B 44 24 08: dst
check_range
mov rax, rdx               -- 48 89 D0, then the expansion as without checks
```

`check_range` ist die Adressprüfung mit `sub rcx, rdx` (`48 29 D1`) anstelle
von `sub rcx, width`, gefolgt von einem weiteren `jb trap` (`0F 82 rel32`)
für eine Anzahl größer als `sys_high`.

Jede Prüfung einer Prozedur springt zu einem Trap-Block, der hinter dem
`ret` des Epilogs gebunden und nur erzeugt wird, wenn die Prozedur eine
Prüfung enthält:

```
trap:
lea rcx, [rip + sys_trap]  -- 48 8D 0D rel32
call [rcx]                 -- FF 11
```

Die fehlerhafte Adresse steht in `rax`. Der Aufruf kehrt nie zurück; er
lässt den Frame der fehlerhaften Prozedur für das `run_trap` des Kernels
unversehrt, das die Adresse festhält und wie bei einem Fault zurückspult
(`fault: bounds at 0x...`,
[tooling.md](tooling.md#der-compiler-auf-tamxos)).

## Indexprüfungen

Jedes Programm, eingeschränkt oder nicht, prüft einen Index in ein Array,
den der Checker nicht als im Bereich beweisen konnte (ADR 0057,
[checker.md](checker.md#konstanten-layouts-und-initialisierer)). Nachdem der Index in `rax` steht:

```
cmp rax, n                 -- 48 83 F8 ib unter 128, 48 3D id unter 2^31,
                           -- sonst mov rcx, imm64 (48 B9 iq); cmp rax, rcx (48 39 C8)
jae check                  -- 0F 83 rel32; ja (0F 87) für einen Index unter &
```

Jede Prüfung springt zu einem eigenen Block hinter dem Epilog und dem
Sandbox-Trap-Block, und alle Blöcke einer Prozedur enden in einem Schluss:

```
check:
mov ecx, line              -- B9 id: die Zeile des Index
mov rdx, n                 -- 48 C7 C2 id
jmp tail                   -- E9 rel32
tail:
push rax                   -- 50: der Index
push rdx                   -- 52: die Länge
push rcx                   -- 51: die Zeile
lea rax, [rip + file]      -- 48 8D 05 rel32: der Grundname der Datei, ein str
push rax                   -- 50
lea rcx, [rip + sys_index] -- 48 8D 0D rel32
call [rcx]                 -- FF 11
```

Der Aufruf kehrt nie zurück. Sein Ziel sieht die vier Werte als Argumente
einer Prozedur `(i: u64, n: u64, line: u64, file: str)`. Der Name einer
Datei ist ein Blob, angelegt bei der ersten Prüfung der Datei. Ein Index
über einen Zeiger und in ein Array der Länge 0 wird nicht geprüft.

## sys.write

`sys.write(p, n)` ist das eine Intrinsic, das Code aufruft: ein indirekter
Aufruf über das eingebaute Static `sys_services`, mit der gewöhnlichen
Aufrufkonvention. Der Seed und der Compiler in TamXL erzeugen genau:

```
...                            -- p into rax
push rax                       -- 50
...                            -- n into rax
push rax                       -- 50
lea rax, [rip + sys_services]  -- 48 8D 05 rel32, a RIP fixup to the static
mov rax, [rax]                 -- 48 8B 00
call rax                       -- FF D0
add rsp, 16                    -- 48 83 C4 10
```

Das Ergebnis bleibt in `rax`. `sys_services` wird wie jedes andere Static
aufgelöst; der Code-Generator weiß nichts darüber, was der Slot enthält.
Der Loader füllt ihn nach dem Laden: der Host-Runner und das `run`, `test`
und `start` der Shell ([Programm-Image](#programm-image)).

`sys.call(n, p, b, c)` ist dieselbe Folge mit vier Argumenten und dem Slot
`sys_call`: vier Pushes, `lea rax, [rip + sys_call]`, `mov rax, [rax]`,
`call rax`, `add rsp, 32`. Der Generator kennt die Dienstnummern nicht;
sie sind Sache des Kernels (ADR 0049).

## Einstiegs-Stubs

Das Image beginnt mit einem Einstiegs-Stub bei Offset 0. `tamxlc build` und das
`build` der Shell erzeugen den Boot-Stub; `tamxlc run`, die Host-Tests und das
`run` und `test` der Shell benutzen den Host-Stub.

Boot-Stub (der Kernel, von Stage 2 mit `rdi` = Boot-Info-Adresse betreten,
siehe `docs/boot/protocol.md`):

```
mov rbx, rdi              -- keep the boot-info pointer
cld
lea rdi, [rip + bss_start]
mov rcx, qwords           -- patched: size of bss plus stack in 8-byte words
xor eax, eax
rep stosq                 -- zero bss and the boot stack
lea rsp, [rip + stack_top]
push rbx                  -- kmain's single argument
call kmain
halt: hlt
jmp halt
```

Host-Stub (In-Process-Tests): legt `rbx`, `rbp`, `rdi`, `rsi` und
`r12`–`r15` auf den Stack, löscht das Direction-Flag, legt 0 als Argument
ab, ruft `kmain` auf (oder gibt ohne `kmain` 0 zurück), holt die Register
zurück und kehrt mit dem Ergebnis von `kmain` in `rax` zurück, gemäß der
C-Aufrufkonvention des Hosts. Der Stub fasst die eingebauten Slots
`sys_services`, `sys_low`, `sys_high` und `sys_trap` nicht an; der Loader
füllt sie vor dem Aufruf.

## Interrupt-Einstiegs-Stubs

Für jeden `handler` erzeugt der Compiler unmittelbar vor dem Rumpf des
Handlers einen Stub; er erscheint in der Map als `name.stub`, und seine
absolute Adresse kommt in `handler_stubs[vector]`.

```
push 0                    -- only for vectors without a CPU error code
push vector
push rax, rcx, rdx, rbx, rbp, rsi, rdi, r8 ... r15   -- one push each
mov rax, rsp
push rax                  -- argument: pointer to the frame
cld
call body
add rsp, 8
pop r15 ... rax           -- in reverse order
add rsp, 16               -- drop vector and error code
iretq
```

- Die CPU legt für die Vektoren 8, 10, 11, 12, 13, 14, 17, 21, 29 und 30
  einen Fehlercode ab; für jeden anderen Vektor legt der Stub eine Null ab,
  sodass der Frame ein einheitliches Layout hat (ADR 0005).
- Der Frame, von der niedrigsten Adresse: `r15` ... `r8`, `rdi`, `rsi`,
  `rbp`, `rbx`, `rdx`, `rcx`, `rax`, `vector`, `error`, danach `rip`, `cs`,
  `rflags`, `rsp`, `ss` der CPU. `IrqFrame` in `kernel/arch/x86/ctx.tmxl` bildet ihn
  nach.
- Die Register werden aus dem Frame wiederhergestellt, daher ändert ein
  Handler, der `f.rax` schreibt, das `rax` des unterbrochenen Codes.
- Der Stub richtet den Stack nicht neu aus und sichert keinen
  Gleitkomma-Zustand: Ein Kernel-Build weist Gleitkomma zurück, also
  fasst kein Handler ihn an, und der Kernel sichert den Zustand eines
  Programms, wenn er wechselt (ADR 0111).

## Programm-Image

Der Generator schreibt einen Blob: Text, Nur-Lese-Daten und Daten. Das bss
folgt im Speicher, ist aber nicht Teil des Blobs.

| Region | Inhalt | Ausrichtung |
| --- | --- | --- |
| text | Einstiegs-Stub bei Offset 0, dann Prozeduren in Deklarationsreihenfolge, jedem Handler geht sein Stub voraus | dicht gepackt |
| Nur-Lese-Daten | jedes String-Literal und `embed`: eine `u64`-Länge, die Bytes, Null-Auffüllung (`blob.N` in der Map) | 8 |
| data | initialisierte Statics in Deklarationsreihenfolge, einschließlich `handler_stubs` (2048 Byte) und `kernel_end` | je 8; Region endet auf 16 |
| bss | Statics ohne Initialisierer, in Deklarationsreihenfolge – eine Arena als ihr Zähler und ihre Elemente an ihrer Stelle –, danach `sys_services`, `sys_low`, `sys_high` und `sys_trap` | je 8, endet auf 16 |
| Stack | `stack_size` Byte (`tamxos.toml`, Standard 65536); `stack_top` ist sein Ende | |

- Code ist positionsunabhängig: Statics, Strings und Prozeduren werden mit
  RIP-relativen Adressen erreicht und Aufrufe mit `rel32`.
- Daten, die Adressen enthalten, sind absolut: `str`- und Prozedur-Statics,
  `handler_stubs`, `kernel_end` und `dq symbol` oder `mov rax, symbol` in
  asm procs werden aus `load_address` berechnet (`tamxos.toml`, Standard
  `0x100000`). Der Host-Runner und das `run` und `test` der Shell setzen
  diese 64-Bit-Felder auf die Adresse des Puffers, bevor sie den Stub
  aufrufen.
- `kernel_end` ist `load_address` plus der Offset von `stack_top`: das erste
  Byte nach bss und Boot-Stack.
- `sys_services`, `sys_low`, `sys_high` und `sys_trap` sind die letzten
  bss-Statics und daher im Image null. Der Host-Runner
  (`seed/src/host.rs`) bildet den Blob, das bss, 4096 freie Bytes und einen
  Stack von 8 MiB ab, schreibt den Thunk `31 C0 C3` (`xor eax, eax; ret`) an
  den Anfang der freien Bytes und den Thunk `0F 0B` (`ud2`) direkt dahinter
  und füllt die Slots über die Symboltabelle: `sys_services` mit dem ersten
  Thunk, `sys_low` und `sys_high` mit Anfang und Ende der Abbildung,
  `sys_trap` mit dem `ud2`-Thunk. Er ruft den Stub über einen dritten Thunk
  auf, der `rsp` an das Ende der Abbildung setzt, sodass der Stack des
  Programms im geprüften Bereich liegt, wie auf TamXOs. Das `run` und `test`
  der Shell tragen stattdessen die Adresse von `run_write` des Kernels ein
  ([intrinsics.md](intrinsics.md#sys)), und `run` die Grenzen des Run-Puffers
  und die Adresse von `run_trap`. Das Kernel-Image lässt die Slots bei 0.

`tamxlc build` schreibt außerdem `build/tamxos.map`, eine Zeile je Symbol mit
seiner absoluten Adresse (`kernel.kmain`, `kernel.pit_tick.stub`,
`kernel.blob.3`, `kernel.bss_start`, `kernel.stack_top`, dazu die Labels von
Stage 1 und Stage 2), und `build/tamxos.lst`, das Listing aller drei Teile.
Das Listing entsteht, bevor Adressen aufgelöst sind, daher zeigen Aufruf- und
Sprungziele und RIP-Verschiebungen Platzhalter wie `$+5` und `[rip]`.

Das Disk-Image legt Stage 1 in Sektor 0, Stage 2 in die nächsten
`stage2_sectors` Sektoren und den Kernel-Blob dahinter, aufgefüllt auf ganze
Sektoren; die Sektoranzahlen von Kernel und Stage 2 werden in Stage 1 an den
Offsets `0x1F8` (`u32`) und `0x1FC` (`u16`) eingetragen. Siehe
`docs/boot/protocol.md`.

## AArch64

Der AArch64-Emitter des Seeds (M87b, ADR 0130,
`seed/src/lang/codegen/a64.rs`) steuert dieselbe Absenkung mit x0 als
Akkumulator und x1 als zweitem Register; der Compiler in TamXL hat seinen
Port in `kernel/tamxl/gen_a64.tmxl` (M87c, ADR 0131). Seine Maschine, der Rahmen von `tamxlc run --target aarch64` und
seine Tests stehen auf der Designseite
[m87-design.md](../kernel/m87-design.md#m87b--der-aarch64-emitter-des-seeds-181).

- Jeder Push nimmt 16 Bytes; Argumente kommen von links nach rechts,
  Parameter `i` von `n` liegt bei `x29 + 16 + 16 × (n - 1 - i)`, der
  Aufrufer räumt sie ab, das Ergebnis kommt in x0 zurück, und eine
  Prozedur erhält sp und x29.
- Die Adresse eines Symbols ist `adrp` und `add`, daher lädt ein
  AArch64-Image an einer 4-KiB-Grenze.
- Auf ein Laden über `mmio@` folgt `dmb oshld`, einem Speichern über
  `mmio@` geht `dmb oshst` voraus; eine Division durch null erreicht
  `brk #0xD1`.
- Gleitkomma läuft über d0 und d1 (s0 und s1); Umwandlungen in ganze
  Zahlen sättigen und geben für NaN 0 wie auf x86, und `float.flags`
  und `float.rounding` geben die Zahlen von MXCSR.
- Ladebefehle erweitern `i8`, `i16` und `i32` mit `ldrsb`, `ldrsh` und
  `ldrsw` vorzeichenrichtig, und das Normalisieren ist `sxtb`, `sxth` und
  `sxtw` (M107).
- Zwischen Operationen geradlinigen Codes hält der Emitter die Spitze
  der Maschine in Registern (M96b, ADR 0145): Ein Push wird
  zurückgehalten, solange sein Wert in x0 oder x1 liegt, ein linker
  Operand bleibt auf dem Stack, bis sein Operator ihn holt, und ein
  `f64` bleibt in d0 oder d1. Jede Marke, jeder Sprung und jeder Aufruf
  renkt zuerst nach x0 und x1 ein, sodass kein Wert über sie hinweg in
  einem Register liegt.
- Atomics sind `ldar`, `stlr` und Schleifen aus `ldxr`/`stlxr` mit
  `dmb ish` und brauchen ihr Wort auf einer 8-Byte-Grenze.
- Das `for` mit Schritt und das Wert-`match` (M106) beginnen in der
  einfachen Form; ihre Rahmen-Slots jenseits von ±256 Bytes gehen über
  x16.
- Der Rumpf eines `asm proc` wird an seinem Versatz im Code assembliert,
  also zählt `align` vom Anfang des Codes (M88c, ADR 0134).

## Bekannte Probleme

Dies sind bekannte Probleme des Seeds, hier festgehalten, damit Code sie
umgeht, bis sie behoben sind:

- **`0_x1F` wird als Hex-Literal gelesen**, weil Trennzeichen entfernt werden,
  bevor das Präfix untersucht wird
  ([lexical.md](lexical.md#ganzzahl-literale)).
- **Fehlende Returns** werden nicht erkannt; eine Prozedur, die über ihr Ende
  hinausläuft, gibt zurück, was `rax` gerade hält
  ([checker.md](checker.md#was-der-checker-nicht-prüft)).

In M9 geschlossen: Ein `i32`-Lokal, dessen Vorzeichen sich über einen
`frame@`-Zeiger änderte (`var x: i32 = 5`, `p = &x`, `p^ <- -1`), las sich
falsch zurück, weil ein Lesen eines Lokals alle 64 Bit des Slots lud. Das
Lesen von Lokalen erweitert jetzt vom Typ des Lokals aus
([Stack-Frames](#stack-frames)), sodass `x == -1` gilt.

Ebenfalls geschlossen: Zeilennummern nach einem asm proc waren für den Rest
der Datei um eins zu niedrig, weil der Lexer den Zeilenumbruch der
abschließenden `end`-Zeile nicht zählte ([lexical.md](lexical.md#asm-proc-rümpfe)).

Siehe auch: [intrinsics.md](intrinsics.md) · [asm.md](asm.md) ·
[declarations.md](declarations.md) · [tooling.md](tooling.md) ·
`docs/decisions/0002-codegen-strategy.md` · `docs/decisions/0005-interrupt-model.md`
