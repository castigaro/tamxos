*Deutsche Fassung von [docs/language/declarations.md](../../language/declarations.md); das englische Original ist maßgeblich.*

# Deklarationen

Ein TamXL-Programm ist eine Menge von Dateien, deren oberste Ebene nur
Deklarationen enthält: `use`, `type`, `record`, `union`, `const`, `static`,
`arena`, `proc`, `asm proc` und `handler`. Diese Seite beschreibt jede davon,
die Einstiegsprozedur `kmain` und die Statics, die der Compiler bereitstellt.
Die Prüfungen hinter den Regeln sind in [checker.md](checker.md) aufgeführt.

## Programmstruktur

- Der Compiler liest eine oder mehrere Wurzeldateien und jede Datei, die sie
  per `use` einbinden. Eine Datei wird nur einmal gelesen, egal wie oft sie
  eingebunden wird; Zyklen sind harmlos.
- Dateien werden tiefenorientiert gelesen: eine Datei, dann die Dateien, die
  sie einbindet, in der Reihenfolge ihrer `use`-Zeilen, jede mit ihren
  eigenen Einbindungen vor der nächsten. Diese Reihenfolge entscheidet, wo
  Prozeduren und initialisierte Statics im Image landen
  ([codegen.md](codegen.md#programm-image)); für Namen spielt sie keine Rolle.
- Alle Deklarationen sind global. Konstanten, Statics, Arenen,
  Lebensdauern, Prozeduren und die eingebauten Statics teilen sich über alle
  Dateien einen Namensraum; eine zweite Deklaration eines Namens ist „'X' is
  already defined at file:line“. Records, Unions und benannte Typen teilen
  sich einen getrennten Namensraum von Typnamen.
- Deklarationen dürfen sich in beliebiger Reihenfolge aufeinander beziehen:
  eine Prozedur darf eine später oder in einer später gelesenen Datei
  deklarierte Prozedur aufrufen, eine Konstante eine weiter unten deklarierte
  Konstante verwenden.
- Innerhalb einer Prozedur verdecken lokale Variablen und Parameter globale
  Namen. Ein Name wird der Reihe nach als lokale Variable (innerster Block
  zuerst), Parameter, Konstante, Static und schließlich Prozedur gesucht. Ein
  Arena-Name ist kein Wert („arena nodes cannot be used as a value“), und ein
  Lebensdauer-Name ist in Ausdrücken überhaupt kein Name („unknown name
  'compile'“).

## use

```
use "serial.tmxl"
use "../boot_info.tmxl"
use "net/net.tmxl"
```

`use` nimmt einen String mit einem Pfad relativ zum Verzeichnis der Datei, die
das `use` enthält. Unter TamXOs sind die Pfade TamFS-Namen: `/` trennt
Verzeichnisse und `..` steigt eine Ebene auf. Ein `use` darf an beliebiger
Stelle der obersten Ebene stehen; üblicherweise stehen die Einbindungen am
Anfang.

## type

```
type BlobIndex = u64
type ProcIndex = u64
type Offset = i32
```

- `type Name = Base` deklariert einen eigenen Ganzzahl- oder
  Gleitkommatyp ([types.md](types.md#benannte-ganzzahltypen)). Die Basis
  muss ein Ganzzahl-Typname sein, `u8`, `u16`, `u32`, `u64`, `i8`, `i16`,
  `i32` oder `i64`, oder `f32` oder `f64` (`type Meter = f64`). `bool`, `str`,
  `u16be`, `u32be`, Zeiger, Arrays, Prozedurtypen, `secret`-Typen,
  Records, Unions und andere benannte Typen sind „a named type needs an
  integer or floating-point base type“; ein `secret`-Label steht an den
  Verwendungen eines benannten Ganzzahltyps (`secret BlobIndex`).
- Der Name teilt sich den Namensraum der Typnamen mit Records, Unions und den
  eingebauten Typen („type 'BlobIndex' is already defined“). Benannte Typen
  werden vor Records und Unions gesammelt; ein Record oder eine Union mit dem
  Namen eines benannten Typs wird daher am Record bzw. an der Union gemeldet.
- Wie jeder Typname darf ein benannter Typ vor seiner Deklaration und in
  jeder Datei verwendet werden.
- Ein benannter Typ belegt keinen Speicher und erzeugt keinen Code.

## record

```
record PciDevice           -- pci.tmxl
    bus      : u8
    dev      : u8
    func     : u8
    vendor   : u16
    device   : u16
    class    : u8
    subclass : u8
    prog_if  : u8
    header   : u8
    bar      : [u32; 6]
    irq_line : u8
end
```

- Jedes Feld ist `name : type`. Ein Feld darf sich eine Zeile mit dem
  nächsten Feld oder mit `end` teilen (`irq.tmxl` setzt vier Register in eine
  Zeile).
- `align N` in einer eigenen Zeile schiebt das nächste Feld auf ein
  Vielfaches von `N`, einer Zweierpotenz, angegeben als konstanter Ausdruck.
- Feldnamen müssen innerhalb eines Records verschieden sein. Record-Namen
  dürfen kein eingebauter Typname sein (`u8` ... `u64`, `i8` ... `i64`,
  `u16be`, `u32be`, `bool`, `str`) und nicht der Name eines anderen Records,
  einer Union oder eines benannten Typs.

Die Layout-Regeln (kein implizites Padding, kein Padding am Ende) stehen in
[types.md](types.md#records).

## union

```
union Shape
    Circle : u64
    Rect   : @Pair
    Empty
end
```

- Jeder Fall ist ein Name, optional gefolgt von `: type` für seinen Payload.
  Ein Fall darf sich eine Zeile mit dem nächsten Fall oder mit `end`
  teilen, wie Felder.
- Fallnamen müssen innerhalb einer Union verschieden sein („duplicate case
  'Circle' in union 'Shape'“); verschiedene Unions dürfen einen Fallnamen
  wiederverwenden.
- Der Name der Union teilt sich den Namensraum der Typnamen mit Records,
  benannten Typen und den eingebauten Typen („type 'Shape' is already
  defined“).
- Payload-Typen müssen Werttypen sein („union payloads must be value types;
  use a pointer“); sie dürfen Records und Unions benennen, die irgendwo
  deklariert sind, hinter einem Zeiger.
- Die Tags sind die Fall-Indizes in Deklarationsreihenfolge: `Circle` ist 0,
  `Rect` 1, `Empty` 2. Ein zusätzlicher Fall ändert die Tags der Fälle nach
  ihm und macht jedes `match` ohne `else`, das ihn auslässt, zu einem
  Fehler.

Das Layout steht in [types.md](types.md#unions); Literale, `match` und `is`
stehen in [expressions.md](expressions.md#union-literale) und
[statements.md](statements.md#match).

## const

```
const LSR_THR_EMPTY: u8 = 0x20
const TCP_SEND_WINDOW: u64 = 8 * 1460
const TCP_NONE: u64 = 0xFFFFFFFFFFFFFFFF
const SHELL_PROMPT: str = "tamxos:/# "
```

- Der Typ muss ein Werttyp sein. Ganzzahl-, `bool`- und Zeigerkonstanten
  brauchen einen Wert, den der Compiler berechnen kann: Literale, andere
  Konstanten, `sizeof`, Operatoren, `as` und `trust` darüber.
- Eine Zeigerkonstante darf ein Ganzzahl-Literal sein, eine feste Adresse.
- Eine `str`-Konstante braucht ein String-Literal oder ein `embed`.
- Eine Konstante darf Konstanten verwenden, die irgendwo deklariert sind; ein
  Zyklus ist „constant 'A' depends on itself“. Statics lassen sich nicht
  verwenden („static 'x' cannot be used in a constant“), und Prozedurnamen
  sind keine konstanten Werte.
- Konstanten belegen keinen Speicher; ihr Wert wird dort eingesetzt, wo sie
  verwendet werden, und nimmt an der Konstantenfaltung teil
  ([expressions.md](expressions.md#konstantenfaltung)).

## static

```
static com1 : port@u8 = 0x3F8
static gdt_table : [u64; 3] = [0, 0x00209A0000000000, 0x0000920000000000]
static tcp_iss_next : u32 = 0x00010000
static tcp_random : proc() -> u32 = tcp_random_unset
static pci_devices : [PciDevice; 32]
static shell_file_buf : [u8; 4096]
```

Ein Static ist eine globale Variable. Ohne Initialisierer wird es mit Nullen
gefüllt (es landet in bss); mit einem wird es im Image abgelegt (data). Was
ein Initialisierer sein darf, hängt vom Typ ab:

| Typ des Statics | Initialisierer |
| --- | --- |
| Ganzzahl (benannte Typen eingeschlossen), `bool` | ein konstanter Ausdruck; `u16be`/`u32be` werden in Netzwerkreihenfolge abgelegt |
| Zeiger | ein konstanter Ausdruck; jedes Ganzzahl-Literal wird als feste Adresse akzeptiert |
| `[T; N]` mit ganzzahligem `T` | `[a, b, c]` mit höchstens `N` konstanten Einträgen; fehlende Einträge sind 0 |
| `str` | ein String-Literal oder `embed "file"` |
| Prozedurtyp | der Name einer Prozedur mit kompatiblem Typ |
| Record | keiner („records cannot have initializers“) |
| Union | keiner; ein Union-Literal dort ist „a union value can only be assigned to a place of its type“ |
| Array aus nicht ganzzahligen Elementen | keiner („only integer arrays can have initializers“) |

Ein Initialisierer kann weder ein anderes Static nennen noch eine Adresse
nehmen; Statics, die aufeinander zeigen müssen, werden zur Laufzeit von einer
Init-Prozedur eingerichtet.

Ein Static, dessen Typ einen Zeiger in die Lebensdauer einer Arena hält –
`static first : nodes@Node`, ein Record mit einem solchen Feld, ein Array
solcher Zeiger –, ist eine **Wurzel** dieser Lebensdauer
([types.md](types.md#einen-zeiger-in-eine-lebensdauer-halten)). Eine Wurzel
bekommt keinen Initialisierer („a root of lifetime compile takes no
initializer“), darf nur in Prozeduren ihrer Lebensdauer genannt werden, und
`arena.reset` nullt sie.

Ein Static, das nach seinem Typ `in core` deklariert ist – `static
core_slots : [Core; 8] in core`, ein Initialisierer folgt wie üblich danach –,
darf auch von Prozeduren `in core` benutzt werden, dem Code auf den anderen
Kernen der Maschine (ADR 0052, [types.md](types.md#der-kontext-core)). Nach
dem `in` eines Statics darf nur `core` oder eine Domain stehen („only core or
a domain may follow the in of a static“).

Ein Static, das `in` einer Domain deklariert ist – `static files : u64 in
fs` –, gehört der Domain und wird nur von ihrem Code benutzt
([unten](#domain), [types.md](types.md#domains)). Nach einem Prozedurtyp ist
das erste `in` der Kontext des Typs, ein Hook einer Domain sagt es also
zweimal: `static read : proc(@u8, u64) -> u64 in fs in fs`.

Ein Static, das nach seinem Typ `shared` deklariert ist – `static total :
u64 shared` –, benutzen Threads; jeder Kontext erreicht es nur über seine
Adresse, mit den `atomic`-Intrinsics. Ein Static, das `guarded by` eine
Sperre deklariert ist – `static count : u64 guarded by m` –, wird nur
innerhalb von `locked m do ... end` benutzt; die Sperre `m` muss ein
geteiltes Static vom Typ `u64` sein („static 'count' is guarded by 'm',
which must be a shared static of type u64“). Beide Kennzeichen stehen nach
dem Typ und vor einem Initialisierer, keines zusammen mit `in core`;
außerhalb dieser Stelle sind `shared`, `guarded` und `by` gewöhnliche Namen
([types.md](types.md#der-kontext-worker)).

Statics sind aus jeder Prozedur in jedem Kontext veränderbar, Wurzeln aus den
Prozeduren ihrer Lebensdauer und die geteilten und bewachten nach den Regeln
oben; anderen nebenläufigen Zugriff sichert die Sprache nicht ab.

Ein Static, das nichts verändert, ist **eingefroren** (M53b, ADR 0070):
Sein Typ ist eine Ganzzahl, `bool`, `str` oder ein Array davon, keine
Zuweisung nennt es oder eines seiner Elemente, seine Adresse wird nur als
`&s.bytes[...]` eines Strings genommen, und keine `asm`-Prozedur nennt es.
Ein eingefrorenes Static wird in jedem Kontext gelesen – in jeder Domain,
in `core` und in `worker` –, da kein Kern es sich ändern sehen kann. Ein
Prozedurtyp oder ein Zeiger friert nie ein. Eine Tabelle, deren Adresse an
Prozeduren geht, friert nicht ein; benutzt Code mehrerer Domains sie, wird
sie `shared` deklariert, und ihre Adresse darf jeder Kontext nehmen (M53c,
ADR 0071): So dienen die X25519- und P-256-Konstanten des Kernels SSH auf
dem ersten Kern und TLS in der Domain `net`.

## domain

```
domain compile
domain fs
domain net after fs, compile
```

`domain d` (M53, ADR 0069) deklariert einen Teil des Programms, den immer
nur ein Kern zugleich ausführt; `after` nennt die Domains, die sein Code
betreten darf. Die Reihenfolge wird über `after` geschlossen und hat keinen
Zyklus („the order of the domains has a cycle through 'a'“); jeder Name nach
`after` ist eine Domain („unknown domain 'zz' after after“), und jede wird
einmal deklariert („domain 'fs' is already declared“). Eine Domain, deren
Name der einer Lebensdauer ist, macht diese Lebensdauer zur Domain: Ihre
Arenen, ihre Wurzeln und ihre Prozeduren gehören ihr. Ein Programm hat
höchstens 63 Domains.

Die Deklaration legt auch das Static an, das festhält, wer drin ist, ein
geteiltes `u64`, dessen Name `domain d` kein Programm schreiben kann; `enter
d` gibt seine Adresse an `domain_enter` und `domain_leave`
([statements.md](statements.md#enter)). Die des Kernels stehen in
`kernel/domain.tmxl`, die eines Programms in `lib/thread.tmxl`. `domain`
und `after` bleiben anderswo als Namen frei.

## arena

```
arena nodes : [AstNode; 262144] in compile
arena words : [Word; 16] in command
arena text : [u8; 64] in command
```

`arena NAME : [T; N] in L` deklariert eine Arena: statischen Speicher für `N`
Elemente vom Typ `T` und einen Füllzähler, beide anfangs null, die zur
Lebensdauer `L` gehört (ADR 0020). Wie Arenen, ihre Zeiger `NAME@T` und ihre
Lebensdauern verwendet werden, steht in
[types.md](types.md#arenen-und-lebensdauern), die Intrinsics, die sie nehmen,
zählen und leeren, in [intrinsics.md](intrinsics.md#arena).

- Der Typ ist ein Array-Typ: Alles andere nach dem `:` ist „an arena is
  declared as: arena name : [T; N] in lifetime“. `N` ist ein konstanter
  Ausdruck von mindestens 1 („arena z needs at least one element“). `T` ist
  jeder Typ mit einer Größe außer einem `secret`-Typ („arena z cannot hold
  secret elements“); ein Record mit `secret`-Feldern oder ein Array aus
  `secret`-Elementen ist erlaubt.
- Die Elemente dürfen nur Zeiger in die eigene Lebensdauer der Arena halten
  („arena bad of lifetime scratch cannot hold pointers into lifetime
  compile“).
- `L` ist ein Bezeichner außer `boot`, `irq`, `thread`, `any` und `core` („'boot' is a
  built-in context, not a lifetime“). Die erste Arena, die `L` nennt,
  deklariert die Lebensdauer, und jede weitere Arena, die sie nennt, tritt ihr
  bei, in jeder Datei. Eine Lebensdauer hat keine eigene Deklaration;
  Prozeduren und Prozedurtypen dürfen sie als ihren Kontext nennen, bevor die
  Arena sie deklariert.
- Der Name der Arena darf kein eingebauter Space sein („'mem' is a built-in
  space, not an arena“). Arena-Namen und Lebensdauer-Namen teilen sich den
  Namensraum von Konstanten, Statics und Prozeduren, also darf keiner zweimal
  deklariert werden oder mit einem anderen globalen Namen kollidieren („'text'
  is already defined at file:line“, gemeldet beim zweiten Vorkommen); ein
  Record oder eine Union darf denselben Namen haben.
- Eine Arena hat keinen Initialisierer. Ihr Name ist kein Wert: Er erscheint in
  `arena.new(A)`, `arena.used(A)`, `A[i]`, `&A[i]` und als Space von `A@T`,
  und die ersten drei nur in Prozeduren `in L`.
- Eine Arena belegt zwei nullgefüllte Statics an ihrer Stelle unter den
  Statics: ihren Zähler `A.used` (`u64`) und ihre Elemente `A` (`[T; N]`),
  angelegt wie jedes Static ohne Initialisierer
  ([codegen.md](codegen.md#arenen)). Beide zählen zu den Statics, die `tamxlc`
  meldet, und die Map führt sie als `kernel.A.used` und `kernel.A`.

## proc

```
proc pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 in any
    pci_config_address[0] <- pci_address(bus, dev, func, offset)
    return pci_config_data[0]
end
```

- Parameter sind `name: type` mit verschiedenen Namen und Werttypen; ein
  Record wird als Zeiger übergeben („parameter 'r' must have a value type;
  pass records by pointer“). Parameter sind im Rumpf unveränderlich.
- `-> T` deklariert ein Ergebnis mit Werttyp; ohne gibt die Prozedur nichts
  zurück.
- `in ctx` setzt den Kontext (`boot`, `irq`, `thread`, `any`, `core` oder der Name
  einer Lebensdauer); Standard ist `any`. Die Aufrufregel steht in
  [types.md](types.md#kontexte); ein anderer Name ist „unknown context 'x'“.
- Prozeduren dürfen rekursiv sein. Es gibt kein Überladen, keine
  Standardargumente und keine variable Argumentliste.
- Der Checker prüft nicht, dass eine Prozedur mit Ergebnis auf jedem Pfad
  zurückkehrt. Wer am Ende herausfällt, gibt zurück, was der Akkumulator
  gerade hält; solche Prozeduren mit einem `return` beenden.

## kmain

`kmain` ist der Programmeinstieg. Es muss `in boot` sein und genau einen
Parameter nehmen („kmain must take one parameter and run in boot“).

- Im Kernel erhält es den Boot-Info-Zeiger von Stage 2:
  `proc kmain(info: @BootInfo) in boot` (`kernel/main.tmxl`). Der Einstiegs-Stub
  hält an, wenn `kmain` zurückkehrt.
- Ein Host-Test deklariert `proc kmain(u: u64) -> u64 in boot`; es wird mit 0
  aufgerufen, und sein Ergebnis ist das Testergebnis, wobei 0 Erfolg heißt
  ([tooling.md](tooling.md#host-tests)).
- `tamxlc build` und die Shell-Befehle `check` und `build` verlangen ein `kmain`
  („no kmain procedure“); `tamxlc check`, `tamxlc run` und die Shell-Befehle
  `run` und `test` akzeptieren Programme ohne eines. Der Schlüssel `entry`
  in `tamxos.toml` wird nicht gelesen; der Einstieg ist immer `kmain`.

## asm proc

```
asm proc gdt_reload_segments()       -- gdt.tmxl
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax
    push 0x08
    lea rax, [rip + .next]
    push rax
    retf
.next:
    ret
end
```

Ein `asm proc` hat den Kopf einer `proc` (Parameter, Ergebnis, Kontext) und
einen Rumpf im Assembler-Dialekt des Projekts ([asm.md](asm.md); für
aarch64 [asm-a64.md](asm-a64.md), dessen Aufrufkonvention in
[codegen.md](codegen.md#aarch64) steht). Auf x86-64 folgt es derselben
Aufrufkonvention wie eine kompilierte Prozedur:

- beim Eintritt enthält `[rsp]` die Rücksprungadresse, das letzte Argument
  liegt bei `[rsp + 8]` und das erste von `n` Argumenten bei `[rsp + 8 * n]`;
- das Ergebnis steht in `rax`;
- es muss `rsp` und `rbp` erhalten und das Direction-Flag gelöscht lassen; es
  darf jedes andere Register und die anderen Flags verändern;
- es kehrt mit `ret` zurück und lässt die Argumente auf dem Stack; der
  Aufrufer entfernt sie.

Der Rumpf darf Prozeduren und Statics des Programms mit Namen ansprechen
(`call double`, `add rax, [rip + counter]`). Der Checker schaut nicht in den
Rumpf; er prüft nur Aufrufe der Prozedur gegen ihren Kopf. Der Kopf muss in
eine Zeile passen, und keine Zeile des Rumpfes darf allein aus `end` bestehen
([lexical.md](lexical.md#asm-proc-rümpfe)).

Ein von `run` auf TamXOs gestartetes Programm darf keines deklarieren: Im
eingeschränkten Modus ist ein `asm proc` „asm procedures are not allowed in
a run program“ ([checker.md](checker.md#eingeschränkter-modus)).

## handler

```
handler pit_tick at 32 (f: @IrqFrame)        -- pit.tmxl
    pit_tick_count <- pit_tick_count + 1
    pic_eoi(PIT_IRQ)
end
```

Ein Handler ist ein Interrupt- oder Exception-Einstieg für einen Vektor:

- Der Vektor nach `at` ist ein Ganzzahl-Literal, ein Konstantenname oder ein
  eingeklammerter konstanter Ausdruck von 0 bis 255. Jeder Vektor darf einen
  Handler haben.
- Der Handler nimmt genau einen Parameter, einen Zeiger auf einen Record
  („a handler takes exactly one parameter: a pointer to the frame record“).
  Der Record muss zu dem Frame passen, den der Einstiegs-Stub aufbaut; der
  Kernel deklariert ihn als `IrqFrame` in `kernel/arch/x86/ctx.tmxl`:

```
record IrqFrame
    r15 : u64   r14 : u64   r13 : u64   r12 : u64
    r11 : u64   r10 : u64   r9 : u64    r8 : u64
    rdi : u64   rsi : u64   rbp : u64   rbx : u64
    rdx : u64   rcx : u64   rax : u64
    vector : u64
    error : u64
    rip : u64   cs : u64   rflags : u64   rsp : u64   ss : u64
end
```

- Ein Handler hat kein Ergebnis und läuft `in irq`, darf also nur
  `in irq`- und `in any`-Prozeduren aufrufen.
- Der Compiler erzeugt je Handler einen Einstiegs-Stub, der alle allgemeinen
  Register sichert, einen Fehlercode 0 liefert, wo die CPU keinen ablegt,
  den Rumpf aufruft und mit `iretq` zurückkehrt
  ([codegen.md](codegen.md#interrupt-einstiegs-stubs)). Schreibzugriffe auf
  die Registerfelder des Frames werden bei der Rückkehr in die Register
  zurückgeschrieben.
- Handler werden nicht automatisch installiert: Der Kernel kopiert
  `handler_stubs` in seine IDT (`idt.tmxl`).
- Ein von `run` auf TamXOs gestartetes Programm darf keinen deklarieren: Im
  eingeschränkten Modus ist ein `handler` „handlers are not allowed in a run
  program“ ([checker.md](checker.md#eingeschränkter-modus)).

## Eingebaute Statics

Der Compiler deklariert in jedem Programm acht Statics, nach den eigenen
des Programms und den Statics seiner Arenen; ihre Namen sind im globalen
Namensraum reserviert
(„'sys_services' is already defined at <builtin>:0“).

| Name | Typ | Wert |
| --- | --- | --- |
| `handler_stubs` | `[u64; 256]` | absolute Adresse des Einstiegs-Stubs je Vektor, 0 wo kein Handler existiert |
| `kernel_end` | `u64` | absolute Adresse unmittelbar hinter bss des Programms und dem dahinterliegenden Boot-Stack |
| `sys_services` | `u64` | die Adresse, die `sys.write` aufruft; 0 im Image (bss), gefüllt von dem, der das Programm lädt |
| `sys_low` | `u64` | die niedrigste Adresse, die die Sandbox-Prüfungen zulassen; 0 im Image (bss) |
| `sys_high` | `u64` | die erste Adresse hinter dem Bereich, den die Sandbox-Prüfungen zulassen; 0 im Image (bss) |
| `sys_trap` | `u64` | die Adresse, die eine fehlgeschlagene Sandbox-Prüfung aufruft; 0 im Image (bss) |
| `sys_call` | `u64` | die Adresse, die `sys.call` aufruft; 0 im Image (bss), gefüllt von dem, der das Programm lädt |
| `sys_index` | `u64` | die Adresse, die eine fehlgeschlagene Indexprüfung aufruft (ADR 0057); 0 im Image (bss), vom Kernel in `kmain` gesetzt und von dem, der ein Programm lädt |

`handler_stubs` und `kernel_end` sind Daten mit einem vom Compiler
berechneten Wert. `sys_services`, `sys_low`, `sys_high`, `sys_trap`,
`sys_call` und `sys_index` sind gewöhnliche, mit Nullen gefüllte Statics,
die letzten sechs im bss, in dieser Reihenfolge; die Umgebung schreibt sie nach dem Laden.
`sys_call` erhält für einen mit `start` gestarteten Prozess den
Dienstverteiler des Kernels (ADR 0049), für `run` und `test`
`run_service_call` und unter `tamxlc run` denselben Thunk wie
`sys_services`. `run` und
`test` der Shell auf TamXOs tragen die Adresse der Ausgabeprozedur des
Kernels in `sys_services` ein, `tamxlc run` auf dem Entwicklungsrechner einen
Thunk, der 0 zurückgibt ([intrinsics.md](intrinsics.md#sys)). Die anderen
drei dienen den Sandbox-Prüfungen eingeschränkter Programme
([codegen.md](codegen.md#sandbox-prüfungen)): `run` trägt die Grenzen des
Run-Puffers und die Adresse von `run_trap` des Kernels ein, `tamxlc run` die
Grenzen seiner Abbildung und einen `ud2`-Thunk. Der Kernel selbst lässt diese
vier bei 0. `sys_index` erhält im eigenen `kmain` des Kernels
`kernel_index_fault`, für `run` und `test` `run_index_trap`, für `start`
`proc_index_gate` und unter `tamxlc run` einen Thunk, der den Befehl mit
der Zeile des Fehlers beendet ([codegen.md](codegen.md#indexprüfungen)).

Ein im eingeschränkten Modus geprüftes Programm, wie `run` auf TamXOs es
prüft, darf keines der acht benennen („the built-in statics are not
available in a run program“,
[checker.md](checker.md#eingeschränkter-modus)); `sys.write` und die
Sandbox-Prüfungen erreichen ihre Slots dennoch über den Code, den der
Compiler dafür erzeugt.

```
for v in 0 .. VECTOR_COUNT do                -- idt.tmxl, simplified
    if handler_stubs[v] != 0 then
        idt_set(v, handler_stubs[v])
    end
end
pmm_init(info, kernel_end)                   -- main.tmxl: free memory starts here
```

Siehe auch: [types.md](types.md) · [statements.md](statements.md) ·
[asm.md](asm.md) · [codegen.md](codegen.md) · [checker.md](checker.md)
