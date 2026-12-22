# Werkzeuge

*Deutsche Fassung von [docs/language/tooling.md](../../language/tooling.md); das englische Original ist maßgeblich.*

TamXL hat zwei Compiler, die dieselbe Sprache akzeptieren und dieselben
Fehler melden: den Seed-Compiler `tamxlc`, in Rust geschrieben, der auf dem
Entwicklungsrechner und im Docker-Build läuft, und den Compiler in TamXL,
der Teil des Kernels ist und von der TamXOs-Shell aus bedient wird. Beide
erzeugen dasselbe Image Byte für Byte. Diese Seite beschreibt ihre Befehle,
das Build-Manifest `tamxos.toml`, die Host-Tests und die
Editor-Unterstützung.

## tamxlc auf dem Entwicklungsrechner

Jedes Release seit 1.19.0 führt `tamxlc` fertig: `tamxlc-windows.zip` und
`tamxlc-linux.zip` enthalten das Programm, `lib/` und die Beispiele des
Kurses. Man startet es aus diesem Ordner, weil ein `use`-Pfad mit
führendem Schrägstrich im Arbeitsverzeichnis beginnt: `tamxlc run
examples/01-first-program.tmxl`.

`tamxlc` liegt in `seed/` und braucht nur Rust (Standardbibliothek, keine
Crates). Aus `seed/` über cargo oder als `seed/target/release/tamxlc`
aufrufen:

```
cd seed
cargo test                                          # all seed tests, no QEMU
cargo run --release -- build ../tamxos.toml         # boot code + kernel -> build/
cargo run -q --release -- check ../kernel/tests/pci_test.tmxl
cargo run -q --release -- run ../kernel/tests/pci_test.tmxl
```

| Befehl | Wirkung |
| --- | --- |
| `tamxlc build <manifest.toml> [--out <dir>] [--no-kernel]` | assembliert Stage 1 und Stage 2, schreibt die `[generated]`-Dateien, übersetzt den Kernel mit dem Boot-Einstiegs-Stub und schreibt Disk-Image, Map und Listing nach `<dir>` (Standard `build`); mit einem Abschnitt `[efi]` auch den UEFI-Loader |
| `tamxlc check [--restricted] [--target <name>] <file.tmxl>...` | parst, prüft und erzeugt Code mit dem Host-Einstiegs-Stub für die angegebenen Wurzeldateien und alles, was sie benutzen; führt nichts aus; `kmain` ist optional |
| `tamxlc run [--restricted] [--target <name>] <file.tmxl>...` | wie `check`, lädt den Code danach in ausführbaren Speicher des `tamxlc`-Prozesses, füllt die eingebauten Slots, ruft `kmain(0)` auf einem eigenen Stack auf und gibt `result: N` aus; für aarch64 lässt es den Code in QEMU laufen |
| `tamxlc build --target wasm32 <file.tmxl>... [-o <file.wasm>] [--unrestricted] [--stack <KiB>]` | prüft ein Programm für WebAssembly im eingeschränkten Modus von `start` und schreibt sein Modul mit den Sandbox-Prüfungen, standardmäßig `build/<file>.wasm` mit einem Stack von 1024 KiB; `--unrestricted` prüft und erzeugt wie `test` (ADR 0158, vorgeschlagen, [wasm-design.md](../kernel/wasm-design.md)) |

- `--no-kernel` baut ein Image nur mit dem Boot-Code („note: building
  without a kernel“). Der Docker-Build reicht zusätzliche Flags über das
  Build-Argument `MYC_FLAGS` durch.
- `check` und `run` akzeptieren `--listing`, das den erzeugten Code auf die
  Standardfehlerausgabe schreibt.
- `--target x86_64` (der Standard) oder `--target aarch64` nennt die
  Maschine, für die das Programm geprüft wird
  ([checker.md](checker.md#ziele), ADR 0119); für aarch64 erzeugt `check`
  AArch64-Code und gibt `checked for aarch64: …, image H` mit einem Hash
  des Images aus, wie `check --target aarch64` der Shell auf TamXOs
  (ADR 0131), und `run` lässt ihn
  in QEMUs Maschine `virt` laufen (ADR 0130): `TAMXLC_QEMU` nennt
  `qemu-system-aarch64`, sonst wird der Pfad und unter Windows
  `C:\Program Files\qemu` durchsucht. Eine gescheiterte Indexprüfung,
  eine gescheiterte Prüfung der Sandbox, eine Division durch null und
  jede andere Ausnahme beenden den Lauf mit einer Fehlermeldung.
- `--target wasm32` gibt es nur im Seed (ADR 0158, vorgeschlagen): `check`
  erzeugt das Modul und gibt `checked for wasm32: …, module N bytes`
  aus, `build` schreibt es, und `run` wird abgelehnt, denn ein Modul läuft
  in einem Browser oder in Node: `node scripts/wasm/run.mjs <file.tmxl>`
  baut es uneingeschränkt aus der Wurzel des Repositorys, beantwortet
  jeden Dienst mit 0 wie `run` und gibt `result: N` aus. Der Checker
  lehnt dafür ab, was ein Modul nicht haben kann, etwa `asm proc`,
  `mmio@` und jedes `cpu`-Intrinsic außer `cpu.pause`; die Designseite
  [wasm-design.md](../kernel/wasm-design.md) hat die Liste und die
  Schnittstelle zur Laufzeit.
- `--restricted` prüft im eingeschränkten Modus, den `run` auf TamXOs
  benutzt: kein `trust`, keine Typen `port@`, `mmio@` oder `phys@`, kein
  `asm proc`, kein `handler`, kein `cpu`-Intrinsic außer `cpu.pause`, keine
  Verwendung der eingebauten Statics `handler_stubs`, `kernel_end`,
  `sys_services`, `sys_low`, `sys_high` und `sys_trap` und kein anderes
  Ganzzahl-Literal als 0 als Zeiger, auch nicht in Initialisierern
  ([checker.md](checker.md#eingeschränkter-modus)) – und erzeugt den Code
  mit den Sandbox-Prüfungen von `run`
  ([codegen.md](codegen.md#sandbox-prüfungen)). Ein Programm, das für `run`
  gedacht ist, lässt sich hier zuerst ausprobieren. Ohne das Flag sind
  `check` und `run` uneingeschränkt und ungeprüft, wie `test` auf TamXOs.
- `run` bildet den Blob, das bss, 4096 freie Bytes und einen Stack von 8 MiB
  ab, schreibt die Thunks `xor eax, eax; ret` und `ud2` in die freien Bytes,
  trägt den ersten in `sys_services` ein, sodass `sys.write` auf dem
  Entwicklungsrechner nichts ausgibt und 0 zurückgibt
  ([intrinsics.md](intrinsics.md#sys)), Anfang und Ende der Abbildung in
  `sys_low` und `sys_high` und den `ud2`-Thunk in `sys_trap` und ruft
  `kmain(0)` auf dem Stack am Ende der Abbildung auf, sodass die Lokalen des
  Programms wie auf TamXOs im geprüften Bereich liegen. Der Harness kann
  nicht zurückspulen: Eine fehlgeschlagene Sandbox-Prüfung beendet den
  `tamxlc`-Prozess mit einem Fault wegen ungültiger Instruktion, ebenso jeder
  andere Fault im Programm; es gibt kein Zeitlimit.
- Fehler werden als `error: file:N: message` ausgegeben und beenden `tamxlc`
  mit Exit-Code 1; eine falsche Kommandozeile gibt die Verwendung aus und
  endet mit 2. `run` endet mit dem Ergebnis, auf 100 begrenzt, sodass 0 Erfolg
  bedeutet.

Ausgabe eines erfolgreichen Builds:

```
kernel: N procedures, N statics, text N bytes, blob N bytes, bss N bytes, N trust casts
checker: N frame@ pointers handed to mem@ parameters
checker: N arena pointers handed to mem@ parameters
wrote build/tamxos.img (N bytes: stage1 512, stage2 8 sectors, kernel N sectors)
```

Jede `checker:`-Zeile erscheint nur, wenn ihre Zahl nicht null ist: die
`frame@`-Zeiger und die Arena-Zeiger, die an `@T`-Parameter übergeben werden,
und eine dritte Zeile für die Übergaben von Secret-Werten
([checker.md](checker.md#wie-berichtet-wird)).

`check` und `run` geben `checked: N procedures, N statics, text N bytes,
N trust casts` aus. Die Statics schließen die acht eingebauten ein.
`build` gibt zusätzlich `checker: N index checks, N indexes proven in
range` aus. Unter `tamxlc run` beendet eine fehlgeschlagene Indexprüfung
den Befehl mit `error: fault: index <i> out of range <n> at
<file>:<line>` und Exit-Code 1.

`cargo test` führt die Tests von Encoder, Assembler, Parser, Checker,
Code-Generator und Host-Ausführung des Seeds unter Windows und Linux aus.

## tamxos.toml

Das Manifest ist eine kleine TOML-Teilmenge: `[section]`-Köpfe,
`key = value`-Zeilen, Werte, die Strings in doppelten Anführungszeichen,
Ganzzahlen (dezimal oder `0x`, mit `_`) oder Listen von Strings sind, und
`#`-Kommentare. Pfade sind relativ zum Verzeichnis des Manifests.

```
[image]
out = "tamxos.img"
stage1 = "boot/stage1.asm"
stage2 = "boot/stage2.asm"
stage2_sectors = 8

[kernel]
load_address = 0x100000
entry = "kmain"
stack_size = 65536
sources = ["kernel/arch/x86/root.tmxl"]

[efi]
out = "tamxos.efi"
loader = "boot/uefi.asm"
```

| Schlüssel | Typ | Standard | Bedeutung |
| --- | --- | --- | --- |
| `image.out` | String | erforderlich | Name der Image-Datei; ihr Stamm benennt die Dateien `.map` und `.lst` |
| `image.stage1`, `image.stage2` | String | erforderlich | Boot-Code, assembliert bei `0x7C00` und `0x7E00` |
| `image.stage2_sectors` | Ganzzahl | 8 | für Stage 2 reservierte Sektoren |
| `kernel.load_address` | Ganzzahl | `0x100000` | Adresse, an der der Kernel läuft; absolute Datenadressen werden daraus berechnet |
| `kernel.stack_size` | Ganzzahl | 65536 | Größe des Boot-Stacks hinter dem bss |
| `kernel.target` | Zeichenkette | `"x86_64"` | die Maschine, `x86_64` oder `aarch64` (ADR 0119); ein Build für aarch64 liest `image.out`, `image.loader` und `image.base` statt der Stufen und `[efi]` (ADR 0132) |
| `image.loader` | Zeichenkette | Pflicht für aarch64 | der aarch64-Lader, assembliert bei `image.base`; sein Label `kernel` muss `kernel.load_address` sein, sein Label `image_size` nimmt die Größe des Image mit bss und Stack des Kernels auf |
| `image.base` | Ganzzahl | Pflicht für aarch64 | die Adresse, an der das Image läuft, `0x40200000` in der Maschine `virt` von QEMU |
| `kernel.sources` | Liste von Strings | erforderlich | Wurzeldateien; der Compiler auf TamXOs nimmt genau eine |
| `kernel.entry` | String | – | wird nicht gelesen; der Einstieg ist immer `kmain` |
| `[generated]` | `"path" = "VAR"` | – | schreibt vor dem Übersetzen den hexdekodierten Wert von `VAR` nach `path` |
| `efi.out` | String | erforderlich in `[efi]` | Dateiname des UEFI-Loaders, einer PE32+-Anwendung mit dem Kernel darin, neben das Image geschrieben |
| `efi.loader` | String | erforderlich in `[efi]` | Quelle des Loaders, assembliert bei `0x1000` im 64-Bit-Modus; sie muss `efi_main`, `kernel_offset`, `kernel_size` und `kernel_memory` definieren |

Eine `[generated]`-Variable wird der Prozessumgebung entnommen, sonst der
unversionierten `.env` neben dem Manifest. Das Manifest von TamXOs selbst hat
den Abschnitt nicht mehr: Seit M15 liest der Kernel seine Schlüssel beim
Booten, und das Image enthält keine (ADR 0021).

Der Abschnitt `[efi]` ist optional (M19, ADR 0029). Mit ihm schreibt
`build` auch den Loader unter `efi.out`, nimmt seine Symbole als
`efi.<name>` in die Map und sein Listing ins Listing auf, und die
Abschlusszeile endet mit `and tamxos.efi (N bytes)`. Eine fehlende
Loader-Datei meldet `[efi] loader <path> does not exist`. Ohne den
Abschnitt gibt es keine zweite Ausgabe.

## Der Compiler auf TamXOs

Der Compiler in TamXL (`kernel/tamxl/`) ist ein Port des Seeds mit
denselben Prozeduren, derselben Entscheidungsreihenfolge und denselben
Fehlertexten (ADR 0011). Die Shell führt ihn auf Dateien der TamFS-Platte
mit den Rechten des angemeldeten Nutzers aus
([files.md](../guide/files.md#rechte) des Benutzerhandbuchs), eine Quelle,
die der Nutzer nicht lesen darf, wird also als `cannot read <file>` gemeldet.
Dateinamen sind Pfade relativ zum Arbeitsverzeichnis der Shell oder absolut
mit führendem `/`, etwa `kernel/tests/pci_test.tmxl` für `tam`, dessen Home `/`
ist; `use` und `embed` lösen relativ zur benutzenden Datei auf. Dateien
gelangen mit `scp`, `sftp` oder `write` auf die Platte.

| Befehl | Wirkung | Gibt aus |
| --- | --- | --- |
| `parse <file>` | lext und parst die Datei und alles, was sie benutzt | `parsed F files: T tokens, N nodes, R records, C consts, S statics, P procs` |
| `check <file>` | parst und prüft; `kmain` ist erforderlich | `checked: P procedures, S statics, T trust casts` und die `checker:`-Zeilen von `tamxlc build` |
| `build <manifest>` | der gesamte Build von `tamxlc build`: Boot-Code, Kernel, Image und, mit `[efi]`, der UEFI-Loader | `kernel: ...`, die `checker:`-Zeilen und `wrote tamxos.img (...) and tamxos.efi (N bytes)` |
| `install <image>` | kopiert ein Image in den Boot-Bereich der Platte; nur Admins | `installed tamxos.img: N sectors; the next boot runs it` |
| `run <file>` | prüft ein Programm im Host-Stil im eingeschränkten Modus, übersetzt es und führt es im Kernel auf einem eigenen Stack aus | `checked: ...`, die Ausgabe des Programms, dann `result: N`, `fault: ...` oder `timeout after 10 s` |
| `test <file>` | wie `run`, aber uneingeschränkt geprüft; für die Host-Tests des Kernels; nur Admins | wie `run` |

- Jeder Befehl braucht ein eingehängtes Dateisystem („no file system“) und
  ein Argument („usage: check <file>“). Ein Übersetzungsfehler wird als
  `file:N: message` ausgegeben.
- `install` und `test` antworten anderen Nutzern mit `install: permission
  denied: for admins only` und `test: permission denied: for admins only`;
  `parse`, `check`, `build` und `run` funktionieren für jeden Nutzer.
- `build` schreibt nur das Image, unter dem Namen in `image.out` relativ zum
  Arbeitsverzeichnis: `/tamxos.img` für `tam`, dessen Home `/` ist, und
  mit einem Abschnitt `[efi]` den Loader unter `efi.out` daneben,
  `/tamxos.efi`, Byte für Byte derselbe wie der des Seeds. Ein
  Nutzer, der dort nicht schreiben darf, bekommt `cannot write tamxos.img`.
  `build` schreibt weder Map noch Listing und ignoriert `[generated]`. Eine Datei, die der Kernel
  einbettet (`clients/web/index.html`), wird von der Platte gelesen oder,
  wenn sie dort fehlt, aus der eigenen Kopie des laufenden Kernels.
- `install` akzeptiert Images von 512 Byte bis 4 MiB, deren erster Sektor mit
  `55 AA` endet, schreibt sie ab Sektor 0 und markiert den Boot-Bereich als
  von TamXOs geschrieben; der nächste Boot führt den installierten Kernel
  aus.
- `run` prüft das Programm im eingeschränkten Modus
  ([checker.md](checker.md#eingeschränkter-modus)): kein `trust`, keine
  Typen `port@`, `mmio@` oder `phys@`, kein `asm proc`, kein `handler`, kein
  `cpu`-Intrinsic außer `cpu.pause`, keine Verwendung der eingebauten
  Statics und kein anderes Ganzzahl-Literal als 0 als Zeiger. Eine
  Verletzung wird wie jeder Übersetzungsfehler als `file:N: message`
  gemeldet, und nichts läuft. `run` erzeugt das Programm außerdem mit den
  Sandbox-Prüfungen ([codegen.md](codegen.md#sandbox-prüfungen)). `test`
  überspringt die Einschränkung und die Prüfungen und ist sonst dasselbe:
  Viele Host-Tests des Kernels benutzen `trust`, Hardware-Spaces oder
  `cpu`-Intrinsics, weil sie Kernel-Module testen.
  `check` und `build` bleiben uneingeschränkt.
- Beide erzeugen das Programm mit dem Host-Einstieg in ein eigenes
  Fenster (M49), so groß wie der RAM auf eine Zweierpotenz aufgerundet, von
  dem der Kernel nur abbildet, was das Programm nutzt: der Blob am Anfang
  mit dem Code auf nur lesbaren, ausführbaren Seiten, dahinter das bss des
  Programms, ein Guard von 4096 Byte und am oberen Ende des Fensters der
  eigene Stack des Programms von 1 MiB, darunter nichts abgebildet. Ein
  Programm, dessen Blob, bss, Guard und Stack das Fenster übersteigen,
  ergibt „the program needs N bytes, the run buffer holds M“; eines, dessen
  Speicher der RAM nicht hergibt, „not enough memory for the program's N
  bytes“. Der Kernel setzt die
  absoluten Adressen, nullt das bss, trägt die Adresse seiner
  Ausgabeprozedur in `sys_services` ein, Anfang und Ende des Fensters in
  `sys_low` und `sys_high` und die Adresse seiner Trap-Prozedur `run_trap`
  in `sys_trap`, sichert einen Rückkehrkontext und ruft `kmain(0)` auf dem
  Stack des Programms mit eingeschalteten Interrupts auf. Das Programm hat eigene Statics und keine Möglichkeit,
  die des Kernels zu benennen.
- Ausgabe: `sys.write(p, n)` hängt die Bytes an die Sitzung an, höchstens
  65536 je Aufruf, wenn `[p, p + n)` im Laufpuffer liegt; jeder andere
  Bereich wird mit 0 abgelehnt ([intrinsics.md](intrinsics.md#sys)). Die
  Shell zeigt die Ausgabe an, sobald sie eintrifft, schreibt einen
  Zeilenvorschub als CR LF, hört nach 64 KiB je Lauf mit `[output
  truncated]` auf und gibt die Ergebniszeile nach einem Zeilenumbruch aus,
  wenn die Ausgabe nicht mit einem endete.
- Faults: Eine Exception, deren fehlerhafte Instruktion im Laufpuffer liegt,
  läuft zum gesicherten Kontext zurück, statt anzuhalten. Die Shell gibt
  `fault: #PF at 0x... (address 0x...)` aus – den Vektor als `#DE` (0),
  `#UD` (6), `#GP` (13), `#PF` (14) oder `#<n>`, die Adresse der
  fehlerhaften Instruktion und bei einem Seitenfehler die zugegriffene
  Adresse – und der Kernel läuft weiter. Eine Exception anderswo, im Kernel
  oder in einem Kernel-Dienst, den das Programm aufgerufen hat, meldet und
  hält weiterhin den ganzen Kernel an.
- Grenzen: Eine fehlgeschlagene Sandbox-Prüfung ruft `run_trap` auf, das auf
  dieselbe Weise zurückspult; die Shell gibt `fault: bounds at 0x...` mit
  der Adresse aus, die die Prüfung nicht bestanden hat, und der Kernel läuft
  weiter.
- Index: Eine fehlgeschlagene Indexprüfung (M42) ruft `run_index_trap`
  auf, das auf dieselbe Weise zurückspult; die Shell gibt `fault: index
  <i> out of range <n> at <file>:<line>` aus, in eingeschränkten und
  uneingeschränkten Programmen gleich, und der Kernel läuft weiter. Ein
  mit `start` gestarteter Prozess endet mit dieser Zeile in seinem Log,
  und `ps` zeigt `index`.
- Zeitlimit: Ein Programm läuft höchstens 10 Sekunden (1000 Timer-Ticks).
  Ein Timer-Tick, der das Programm nach Ablauf des Limits in seinem eigenen
  Code antrifft, bricht es auf dieselbe Weise ab, und die Shell gibt
  `timeout after 10 s` aus; ein Programm, das in einem Aufruf eines
  Kernel-Dienstes steckt, wird beim nächsten Tick gestoppt, der es in
  seinem eigenen Code antrifft.
- Die Sandbox: Die Einschränkung nimmt Privilegien weg (ADR 0016), und die
  Prüfungen halten jeden Zugriff über einen Place, `mem.copy` und `mem.set`
  innerhalb des Laufpuffers (ADR 0017), sodass ein Index außerhalb des
  Bereichs das Programm mit `fault: bounds` beendet, statt über den Kernel
  zu schreiben. Ihre Grenze: Die Prüfungen begrenzen Speicher, nicht
  Objekte. Ein Index, der innerhalb des Laufpuffers auf ein anderes Objekt
  des Programms trifft – ein anderes Array, seinen Stack, seinen Code oder
  die Slots `sys_services`, `sys_low`, `sys_high` und `sys_trap` selbst –,
  wird nicht erkannt; Objektgrenzen brauchen Slices, eine spätere Runde der
  Sprache. Ein Programm, das mit einem solchen Index seine eigenen
  Steuerdaten überschreibt – die Slots `sys_high` oder `sys_trap`, eine
  Rücksprungadresse auf seinem Stack, einen Prozedurwert oder seinen Code –,
  kann die Prüfungen abschalten und dann jede Adresse erreichen. Die
  Prüfungen schützen daher den Entwicklungskreislauf vor Fehlern, nicht vor
  einem feindlichen Programm. Seit M16 darf jeder Nutzer Programme mit `run`
  ausführen, während nur Admins einen Kernel mit `install` einspielen oder
  uneingeschränkten Code mit `test` ausführen dürfen; ein solches Programm
  ist daher für jeden Nutzer ein Weg zu den Rechten des Kernels, und
  Anmeldungen gehören nur an Menschen, denen das ganze System anvertraut
  wird.
- Eine Datei ohne `kmain` wird übersetzt und gibt `result: 0` aus, auf
  beiden Maschinen. Über SSH läuft der Befehl als Exec-Anfrage, zum Beispiel
  `ssh -p 2222 tam@host "run t.tmxl"`: Die Shell führt diese eine Zeile aus und
  endet. Das Banner und der Prompt mit der als Echo ausgegebenen Zeile
  kommen vor der `checked:`-Zeile, der Ausgabe und der Ergebniszeile, und
  kein `bye` folgt.

Die Tabellen des Compilers haben feste Kapazitäten, deren Überschreitung als
Fehler gemeldet wird: unter anderem 512 Quelldateien, 512 KiB Quelltext je
Datei, 131072 Tokens je Datei, 786432 Syntaxknoten, 32768 verschiedene
Namen, 2 MiB String-Daten, 4 MiB für den Kernel-Blob und 4 MiB und
128 KiB für das Image. Die Designseite des Compilers führt jede Tabelle
mit ihrer Spitzenlast ([m6b-design.md](../kernel/m6b-design.md)).

## Host-Tests

Ein Host-Test ist ein TamXL-Programm, das Kernel-Module ohne Hardware
ausübt und über sein Ergebnis berichtet.

- Es liegt in einem Verzeichnis `tests/` unter `kernel/` und heißt
  `*_test.tmxl`.
- Es benutzt die zu testenden Module mit relativen Pfaden und deklariert
  `proc kmain(u: u64) -> u64 in boot`.
- Es gibt 0 zurück, wenn jede Prüfung besteht, und eine eigene von null
  verschiedene Zahl für die erste fehlgeschlagene Prüfung, sodass die Zahl
  den Fehler identifiziert.
- Es darf keine Ports oder Gerätespeicher berühren. Tests ersetzen Hardware
  durch statische Arrays (`desktop_test.tmxl` zeichnet in `trust mmio@u32
  &pixels[0]`) und Ersatzmodule (`pmm_stub.tmxl`) und richten die Hook-Statics
  des Kernels auf mitschneidende Prozeduren (`shell_test.tmxl`).

```
-- Host test of the address that pcicfg.tmxl writes to port 0xCF8.
use "../pcicfg.tmxl"

proc kmain(u: u64) -> u64 in boot
    if pci_address(0, 0, 0, 0) != 0x80000000 then return 1 end
    if pci_address(1, 2, 3, 0x3C) != 0x80011300 | 0x3C then return 2 end
    if pci_address(0, 31, 7, 0xFF) != 0x8000FFFC then return 3 end
    return 0
end
```

Tests ausführen:

| Wo | Wie |
| --- | --- |
| Entwicklungsrechner | `cd seed` und `cargo run -q --release -- run ../kernel/tests/pci_test.tmxl`; `result: 0` und Exit-Code 0 bedeuten Erfolg |
| TamXOs, ein Test | `test kernel/tests/pci_test.tmxl` in der Shell, als Admin wie `tam` |
| TamXOs, alle Tests | `scripts/dev-test.ps1` lädt `tamxos.toml`, die Boot-Dateien und jede `.tmxl` unter `kernel/` per `scp` hoch und führt dann über SSH als `tam` für jeden Test `test` aus (`-Only <pattern>` wählt Tests aus, `-SkipUpload` verwendet den hochgeladenen Baum weiter, `-Instance next` zielt auf `tamxos-next`) |

Host-Tests laufen mit `test`, nicht mit `run`, weil sie Kernel-Code sind:
Viele von ihnen benutzen `trust`, Hardware-Spaces oder `cpu`-Intrinsics, die
der eingeschränkte Modus von `run` abweist. Auf dem Entwicklungsrechner ist
`tamxlc run` ohne `--restricted` das Gegenstück zu `test`.

## Editor-Unterstützung

`editors/vscode/` enthält eine VS-Code-Erweiterung für TamXL, schlichtes
JavaScript ohne npm-Abhängigkeiten und ohne Build-Schritt. Ein Release
seit 1.19.0 führt sie als `tamxl-vscode.vsix` für `code
--install-extension tamxl-vscode.vsix`:

- Hervorhebung von TamXL und von `asm proc`-Rümpfen sowie das Farbschema
  „TamXOs Dark“ in den Farben der Kursvideos;
- Snippets für ein Programm (`kmain`), einen Host-Test (`test`) und die
  üblichen Blöcke;
- IntelliSense aus einem Index der Deklarationen der offenen Datei, der
  Dateien, die sie über `use` erreicht, und der anderen offenen Dateien:
  Gliederung, Arbeitsbereichssymbole, Vervollständigung (Record-Felder nach
  `x.`, Intrinsics nach `cpu.`, Kontexte nach `in`), Hover mit der Signatur
  und dem Kommentar über einer Deklaration, Gehe zu Definition (auch auf
  `use`-Pfaden) und Signaturhilfe;
- Diagnosen von `tamxlc check` beim Öffnen und Speichern. Die Erweiterung
  sucht `seed/target/release/tamxlc` im Arbeitsbereich, sofern
  `tamxl.compilerPath` keinen anderen nennt; ein Fehler in einer benutzten
  Datei erscheint an dieser Datei.

`editors/vscode/install.ps1` kopiert die Erweiterung in den
VS-Code-Erweiterungsordner des angemeldeten Benutzers (`-Uninstall` entfernt
sie), und `node --test editors/vscode/test` führt ihre Tests aus. Die
Einzelheiten und die Grenzen des Index stehen in `editors/vscode/README.md`.

Siehe auch: [declarations.md](declarations.md#kmain) · [codegen.md](codegen.md) ·
[style.md](style.md) · `docs/decisions/0011-compiler-in-TamXL.md` ·
`docs/decisions/0016-safe-run.md` · `docs/kernel/m7-design.md` ·
`docs/kernel/m11-design.md`
