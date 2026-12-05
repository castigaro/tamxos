*Deutsche Fassung von [docs/course/12-capstone-shell-command.md](../../course/12-capstone-shell-command.md); das englische Original ist maßgeblich.*

# Lektion 12 – Abschlussprojekt: ein Shell-Befehl

**Ziel:** den Befehl `calc` zur Kernel-Shell von TamXOs hinzufügen, auf dem
Entwicklungsrechner testen, den neuen Kernel auf TamXOs selbst bauen und
installieren, es mit `reboot` neu starten und über SSH
`calc 2 + 3 * (4 - 1)` eintippen.

Diese Lektion verwendet das Taschenrechner-Modul aus Lektion 11 unverändert,
das Hook-Muster aus Lektion 9 und den Teststil aus Lektion 10.

## Warum ein Shell-Befehl

Die Programme der Lektionen 1 bis 11 geben eine Zahl zurück und können nichts
ausgeben. Die Shell kann es, weil sie Teil des Kernels ist: Jeder
`Shell`-Record hat einen Ausgabe-Hook, `write : proc(@u8, u64)`, und bei einer
SSH-Sitzung übergibt dieser Hook die Bytes an die SSH-Verbindung, die sie
verschlüsselt und an Ihr Terminal sendet. Ein Shell-Befehl ist eine Prozedur,
die ihr Argument aus dem Zeilenpuffer der Shell liest und in den
Ausgabepuffer `obuf` der Shell schreibt; `shell_flush` übergibt diesen Puffer
dem Hook, sobald der Befehl fertig ist.

Die Teile von `kernel/shell.tmxl`, die ein Befehl braucht:

| Name | Zweck |
| --- | --- |
| `record Shell` | `line` hält die getippte Zeile; `shell_parse` setzt `cmd_start`/`cmd_len` auf das Befehlswort und `arg_start`/`arg_end` auf den Rest ohne äußere Leerzeichen |
| `shell_puts(s, text)`, `shell_putc(s, c)` | hängen einen `str` oder ein Byte an `obuf` an |
| `shell_emit(s, p, n)` | hängt `n` Bytes ab der Adresse `p` an `obuf` an |
| `shell_put_dec(s, v)`, `shell_newline(s)` | hängen ein `u64` dezimal an, hängen `\r\n` an |
| `shell_flush(s)` | schreibt `obuf` über `s.write` und leert ihn |
| `shell_need_name(s, usage)` | gibt `usage: ...` aus und liefert `true`, wenn das Argument leer ist |
| `shell_execute` | die Kette aus `elif shell_word_is(s, "...") then`, die den Befehl auswählt |
| `shell_cmd_help` | je Befehl ein `shell_help_line` |

## Was Sie brauchen

- Einen Klon des Repositorys auf einem eigenen Branch – Sie ändern
  Kernel-Dateien.
- Rust für den Seed, um den Test der Shell auszuführen, bevor Sie etwas
  hochladen.
- Ein TamXOs, das Sie über SSH als Admin erreichen können (Port 2222,
  Nutzer `tam`); Admins dürfen einen Kernel installieren und TamXOs mit
  `reboot` neu starten.
- Die Kernel-Quellen auf dem TamXOs-Datenträger. `scripts/dev-test.ps1`
  legt sie dort ab; es nimmt Server und Schlüssel aus `scripts/site.env`
  (Vorlage `scripts/site.env.example`; `-ServerHost` nennt einen anderen
  Host).

Die Codeblöcke in den Schritten 2 und 3 sind Auszüge aus Kernel-Dateien,
keine vollständigen Programme. Die Skripte unter `scripts/` brauchen
PowerShell (`pwsh` außerhalb von Windows).

## Schritt 1 – Das Modul in den Kernel legen

Kopieren Sie das Modul aus Lektion 11 neben die Shell:

```
cp docs/course/examples/11-calc.tmxl kernel/calc.tmxl
```

Daran muss nichts geändert werden. Seine erste Zeile sagt bereits, was das
Modul ist, jede Prozedur ist `in any` – die Befehle der Shell laufen
`in any` oder `in thread`, beide dürfen `in any`-Prozeduren aufrufen, und
`shell_cmd_calc` weiter unten ist selbst `in any` und darf deshalb nichts
anderes aufrufen –, und alle Namen beginnen mit `calc_`, `CALC_` oder
`Calc`, sodass sie nicht mit den mehr als 1800 Prozeduren des Kernels
kollidieren können.

## Schritt 2 – Den Befehl zu kernel/shell.tmxl hinzufügen

Vier Änderungen. Erstens, unterhalb der letzten `use`-Zeile am Anfang der
Datei:

```
use "keymap.tmxl"
use "calc.tmxl"
```

Zweitens der Befehl selbst, direkt oberhalb von `proc shell_execute`:

```
-- Evaluates the argument with the calculator and prints the value or the reason it failed.
proc shell_cmd_calc(s: @Shell) in any
    if shell_need_name(s, "calc <expression>") then return end
    var c: Calc
    if calc_eval(&c, &s.line[s.arg_start], s.arg_end - s.arg_start) then
        if c.value < 0 then
            shell_putc(s, '-')
            shell_put_dec(s, (-c.value) as u64)
        else
            shell_put_dec(s, c.value as u64)
        end
    else
        shell_puts(s, "calc: ")
        shell_puts(s, c.error)
    end
    shell_newline(s)
end
```

- `var c: Calc` liegt für die Dauer des Befehls auf dem Kernel-Stack und
  beginnt mit Nullen. `&c` ist ein `frame@Calc`, das an einen
  `@Calc`-Parameter übergeben wird; die `frame@`-Zählung des Builds wächst um
  eins.
- `&s.line[s.arg_start]` und `s.arg_end - s.arg_start` sind das Argument als
  Zeiger und Länge – genau die Schnittstelle, die Lektion 11 gewählt hat.
- `shell_put_dec` schreibt ein `u64`, ein negativer Wert erhält also sein
  Vorzeichen von `shell_putc` und seine Ziffern von `(-c.value) as u64`. Das
  funktioniert auch für den kleinsten `i64`, dessen Negation auf sich selbst
  umläuft und als 2^63 gelesen wird.

Drittens, in `shell_execute`, ein neuer Zweig vor dem für `hexdump`:

```
    elif shell_word_is(s, "calc") then
        shell_cmd_calc(s)
    elif shell_word_is(s, "hexdump") then
```

Viertens, in `shell_cmd_help`, eine Zeile nach der für `run <file>`:

```
    shell_help_line(s, "run <file>", "run a program from the disk: restricted, faults caught, 10 s limit")
    shell_help_line(s, "calc", "evaluate an integer expression such as 2 + 3 * (4 - 1)")
```

`shell_help_line` füllt Namen auf 24 Zeichen auf, sodass die Texte eine
Spalte bilden.

## Schritt 3 – Den Test der Shell erweitern

`kernel/tests/shell_test.tmxl` prüft die genaue Ausgabe jedes Befehls. Zwei
Änderungen. Schritt 6 zählt die Zeilen von `help`; jetzt gibt es eine mehr:

```
    if not cap_has("  exit ") or cap_count("\r\n") != 52 or not cap_ends("\r\ntamxos:/# ") then return 6 end
```

Und ein neuer Schritt 213, direkt vor dem Kommentar `-- 75-77: a logged-out
shell answers only exit, and an unknown user logs out.`:

```
    -- 213: calc prints the value, a negative value with its sign, the reason of an error and the usage.
    run_line("calc 2 + 3 * (4 - 1)\r")
    if not cap_is("calc 2 + 3 * (4 - 1)\r\n11\r\ntamxos:/# ") then return 213 end
    run_line("calc 1 - 5\r")
    if not cap_is("calc 1 - 5\r\n-4\r\ntamxos:/# ") then return 213 end
    run_line("calc 1 / 0\r")
    if not cap_is("calc 1 / 0\r\ncalc: division by zero\r\ntamxos:/# ") then return 213 end
    run_line("calc\r")
    if not cap_is("calc\r\nusage: calc <expression>\r\ntamxos:/# ") then return 213 end
```

`run_line` füttert die Shell Byte für Byte, wie es der SSH-Server tut. Die
mitgeschnittene Ausgabe beginnt mit dem Echo der getippten Zeile, dann folgt
die Antwort des Befehls, dann der nächste Prompt. Der Schritt steht dort,
weil die Shell an dieser Stelle noch als `tam` angemeldet ist; die Schritte
danach melden die Shell ab und lassen sie enden, und eine beendete Shell
ignoriert ihre Eingabe. Die Nummer 213 folgt auf den letzten Schritt des Tests,
212, sodass ein Fehlschlag allein diesen Schritt benennt.

## Schritt 4 – Auf dem Entwicklungsrechner testen

```
cd seed
cargo run -q --release -- run ../kernel/tests/shell_test.tmxl
```

```
checked: N procedures, N statics, text N bytes, N trust casts
result: 0
```

Der Test übersetzt die Shell und alles, was sie verwendet – den
Netzwerk-Stack, das Dateisystem, den Compiler –, daher sind die Zahlen groß.
Ein Ergebnis von 6 bedeutet, dass die Zählung von `help` noch bei 51 steht;
213 bedeutet, dass `calc` anders geantwortet hat, als Schritt 213 erwartet.
Beheben Sie es hier: Ein Fehler, der auf dem Entwicklungsrechner gefunden
wird, kostet Sekunden, einer, der nach dem Neustart gefunden wird, einen Boot.

## Schritt 5 – Die Quellen hochladen

```
./scripts/dev-test.ps1 -Only shell_test.tmxl
```

```
OK: sources uploaded
OK: kernel/tests/shell_test.tmxl (N s)
OK: 1 tests passed on TamXOs in N s
```

Das Skript kopiert `tamxos.toml`, `boot/stage1.asm`, `boot/stage2.asm` und
jede `.tmxl` unter `kernel/` auf den TamXOs-Datenträger und führt dort den Test
der Shell mit dem eigenen Compiler des Kernels aus. Liegt der Baum durch
einen früheren Upload bereits auf dem Datenträger, tut das Kopieren der drei
geänderten Dateien von Hand dasselbe:

```
scp -O -P 2222 kernel/calc.tmxl tam@<homeserver>:kernel/calc.tmxl
scp -O -P 2222 kernel/shell.tmxl tam@<homeserver>:kernel/shell.tmxl
scp -O -P 2222 kernel/tests/shell_test.tmxl tam@<homeserver>:kernel/tests/shell_test.tmxl
```

## Schritt 6 – Den Kernel auf TamXOs bauen

Melden Sie sich an und bauen Sie. Der Compiler, der hier läuft, ist der in
`kernel/tamxl/`, Teil des Kernels, den Sie ersetzen:

```
ssh -p 2222 tam@<homeserver>
```

```
TamXOs shell. Type help.
tamxos:/# build tamxos.toml
kernel: 1809 procedures, 708 statics, text 629514 bytes, blob 695040 bytes, bss 58532032 bytes, 80 trust casts
checker: 810 frame@ pointers handed to mem@ parameters
checker: 30 arena pointers handed to mem@ parameters
checker: 3 secret values declassified, 2 secret stores, 49 secret pointers handed to plain pointers
wrote tamxos.img (699904 bytes: stage1 512, stage2 8 sectors, kernel 1358 sectors)
```

Die Zahlen stammen aus einem Build des Baums mit hinzugefügtem `calc`; Ihre
weichen ab, wenn sich der Kernel ändert, und es können weitere
`checker:`-Zeilen erscheinen. Der Build dauert einige Sekunden. Er schreibt
nur `/tamxos.img` auf den TamFS-Datenträger, und dieses Image ist Byte für Byte
das, was `tamxlc build` aus denselben Quellen schreiben würde. Stage 2 lädt
Kernel bis zu 8182 Sektoren.

## Schritt 7 – Das Image installieren

```
tamxos:/# install tamxos.img
installed tamxos.img: 1367 sectors; the next boot runs it
```

`install` kopiert das Image in den Boot-Bereich am Anfang des Datenträgers
(699904 Bytes sind 1367 Sektoren) und markiert es als von TamXOs geschrieben.
Der laufende Kernel bleibt unberührt; der nächste Boot startet den neuen. Nur
Admins wie `tam` dürfen installieren; andere Nutzer bekommen `install:
permission denied: for admins only`.

## Schritt 8 – TamXOs neu starten

```
tamxos:/# reboot
rebooting
```

`reboot` schreibt das Dateisystem auf die Platte und setzt die Maschine
eine halbe Sekunde später zurück. Im Container endet dann QEMU, und Docker
startet ihn neu, was etwa zehn Sekunden dauert. Ihre SSH-Sitzung endet mit
dem Neustart; warten Sie also einen Moment, bevor Sie sich erneut anmelden.
Nur Admins dürfen neu starten; andere erhalten `reboot: permission denied:
for admins only`.

Um den Start zu verfolgen, sehen Sie sich das Protokoll des Containers auf
dem Rechner an, auf dem er läuft (in der Einrichtung des Projekts vom
Entwicklungsrechner aus mit `ssh <server> "docker logs tamxos 2>&1 | tail
-40"`):

```
run-qemu: boot area kept, installed by TamXOs
kernel: boot area installed by TamXOs
TamXOs 0.0.4 booted
```

Die erste Zeile stammt vom Startskript des Containers, das einen von TamXOs
installierten Boot-Bereich beibehält; die zweite vom neuen Kernel, der seine
eigene Markierung gefunden hat. `docker logs` behält die Zeilen früherer
Boots, achten Sie also auf die letzten.

## Schritt 9 – Den Befehl verwenden

```
ssh -p 2222 tam@<homeserver>
```

```
TamXOs shell. Type help.
tamxos:/# calc 2 + 3 * (4 - 1)
11
tamxos:/# calc 7 - 10
-3
tamxos:/# calc (1 + 2
calc: missing )
tamxos:/# calc 1 / 0
calc: division by zero
tamxos:/# calc
usage: calc <expression>
tamxos:/# exit
bye
```

Ein einzelner Befehl funktioniert auch ohne interaktive Sitzung:

```
ssh -p 2222 tam@<homeserver> "calc 6 * 7"
```

```
TamXOs shell. Type help.
tamxos:/# calc 6 * 7
42
```

Die Shell führt die eine Zeile aus und endet; `bye` erscheint nur nach
`exit`.

`help` listet auch `calc` auf. Sie haben das Betriebssystem mit seinen
eigenen Werkzeugen verändert: Der Kernel hat seinen Nachfolger aus Quellen
auf seinem eigenen Datenträger übersetzt, installiert und gebootet. Der
Rust-Seed war nur für den schnellen Test in Schritt 4 nötig.

## Schritt 10 – Zurück zum ursprünglichen Kernel

1. Stellen Sie die Dateien auf dem Entwicklungsrechner wieder her: Wechseln
   Sie zurück auf Ihren Hauptbranch, oder
   `git checkout kernel/shell.tmxl kernel/tests/shell_test.tmxl` und löschen Sie
   `kernel/calc.tmxl`.
2. Laden Sie erneut hoch (`./scripts/dev-test.ps1 -Only shell_test.tmxl`) und
   entfernen Sie das Modul mit `rm kernel/calc.tmxl` in der Shell vom
   Datenträger.
3. `build tamxos.toml`, `install tamxos.img`, `reboot`.

Wenn ein installierter Kernel überhaupt nicht bootet, gibt es keine Shell,
von der aus ein anderer installiert werden könnte. Lassen Sie dann das
Startskript das Image des Seeds zurückspielen: Vom Entwicklungsrechner aus
erzeugt `scripts/deploy.ps1 -Reinstall` den Container mit dem
Bootstrap-Image im Boot-Bereich neu. Von Hand erzeugen Sie den Container
auf dem Server mit
`TAMXOS_REINSTALL=1 docker compose -f docker/compose.yml up -d --force-recreate`
neu (`docker/compose.yml` reicht die Variable an den Container weiter, ohne
sie gilt `0`) und führen denselben Befehl nach dem Start von TamXOs noch
einmal ohne `TAMXOS_REINSTALL=1` aus; sonst ersetzt jeder weitere Start des
Containers den Kernel, den TamXOs installiert, wieder durch das Image des
Seeds. Ein Deploy, dessen Image
sich vom vorherigen unterscheidet (`scripts/deploy.ps1`), spielt das Image des
Seeds ebenfalls zurück.

## Wie es weitergeht

**asm proc.** Für die wenigen Dinge, die TamXL nicht ausdrücken kann, darf
ein Prozedurrumpf im Assembler-Dialekt des Projekts geschrieben werden. Er
folgt der Aufrufkonvention des Compilers: Argumente werden von links nach
rechts gepusht, sodass beim Eintritt `[rsp]` die Rücksprungadresse hält, das
letzte Argument bei `[rsp + 8]` liegt und das Ergebnis in `rax` steht. Der
Checker schaut nicht hinein; er prüft nur Aufrufe gegen den Kopf. Der Kernel
verwendet das für Segment-Neuladungen und andere privilegierte Sequenzen;
siehe [asm.md](../language/asm.md).

```
-- Lesson 12: an asm proc that follows the compiler's calling convention (result: 42).

-- Returns x + 1; the only argument sits above the return address.
asm proc add_one(x: u64) -> u64 in any
    mov rax, [rsp + 8]
    add rax, 1
    ret
end

proc kmain(u: u64) -> u64 in boot
    return add_one(41)
end
```

**Handler.** `handler name at 32 (f: @IrqFrame)` deklariert einen
Interrupt-Handler für einen Vektor; er läuft `in irq` und darf nur
`in irq`- und `in any`-Prozeduren aufrufen
([declarations.md](../language/declarations.md#handler)).

**trust.** Jedes `trust` wird vom Build gezählt. Verwenden Sie es dort, wo
eine Adresse in die typisierte Welt eintritt oder sie verlässt – eine
Geräteadresse, ein Paketpuffer – und sonst nirgends.

**secret.** Meilenstein M8 fügt das Label `secret` für Werte in
kryptografischem Code hinzu, dessen Laufzeit nicht von ihnen abhängen darf;
siehe [types.md](../language/types.md#secret-werte).

**Den Kernel lesen.** Gute Module, die man als Nächstes lesen kann:
`kernel/arch/x86/uart.tmxl` (Ports), `kernel/pci.tmxl` (eine Tabelle mit einem Zähler),
`kernel/net/checksum.tmxl` (Bytes und Big-Endian-Wörter) und
`kernel/shell.tmxl` selbst.

## Übungen

**12.1** Fügen Sie einen Befehl `hello` hinzu: Ohne Argument gibt er
`hello, world` aus, mit einem Argument begrüßt er das Argument (`hello Ada`
gibt `hello, Ada` aus). Schreiben Sie `shell_cmd_hello(s: @Shell)` zuerst in
einem eigenen Host-Test: einer Datei unter `docs/course/solutions/`, die
`"../../../kernel/shell.tmxl"` und den x86-Lieferanten
`"../../../kernel/arch/x86/kernel.tmxl"` einbindet, einen `Shell` mit einem
mitschneidenden Hook anlegt (wie es `shell_test.tmxl` tut), eine Zeile in
`line` schreibt, `shell_parse`, Ihre Prozedur und `shell_flush` aufruft und
die mitgeschnittenen Bytes vergleicht. Verschieben Sie die Prozedur dann nach
`kernel/shell.tmxl`, verdrahten Sie sie wie in Schritt 2 und probieren Sie sie
auf TamXOs aus. Erwartetes Ergebnis des Host-Tests: 0.

**12.2** Fügen Sie einen Befehl `hex` hinzu, der ein dezimales Argument
hexadezimal ohne führende Nullen ausgibt: `hex 255` gibt `0xff` aus, `hex 0`
gibt `0x0` aus, ein Byte, das keine Ziffer ist, gibt
`hex: not a decimal number` aus, und ein fehlendes Argument gibt
`usage: hex <number>` aus. Testen Sie ihn auf dem Host auf dieselbe Weise.
Erwartetes Ergebnis des Host-Tests: 0.

Lösungen: [Anhang](appendix-solutions.md#lektion-12).

Siehe auch: [tooling.md](../language/tooling.md#der-compiler-auf-tamxos) ·
[style.md](../language/style.md) · `docs/kernel/m7-design.md` ·
`docs/decisions/0012-boot-disk-and-install.md`
