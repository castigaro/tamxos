*Deutsche Fassung von [docs/course/17-programs-and-windows.md](../../course/17-programs-and-windows.md); das englische Original ist maßgeblich.*

# Lektion 17 – Programme und Fenster

**Ziel:** ein Programm als Prozess starten, der neben der Shell läuft, ihm
Argumente mitgeben, es über die Bibliothek `lib/sys.tmxl` Dateien lesen und
schreiben lassen und mit dem Toolkit `lib/ui/` ein Fenster auf dem Desktop
öffnen – so, wie der Dateimanager und der Editor geschrieben sind.

Zur Erinnerung: `run` (Lektion 15) übersetzt ein Programm im eingeschränkten
Modus und wartet, bis es endet; seine Ausgabe geht in Ihre Sitzung, und sein
einziger Weg hinaus zum Kernel ist `sys.write`. Der Meilenstein M34 (ADR
0049) brachte Prozesse, M35 (ADR 0050) das Toolkit; auf TamXOs brauchen die
Programme einen Kernel aus M36-Quellen oder neuer.

## Von run zu start

`start <file> [<arguments>]` übersetzt eine Datei im selben eingeschränkten
Modus, wartet aber nicht: Das Programm bekommt einen eigenen Speicherbereich
und läuft in kurzen Zeitscheiben, während Shell, SSH und Desktop
weiterlaufen. Der Rest der Zeile erreicht das Programm als seine Argumente.

```
-- Lesson 17: a process that prints its arguments one to a line and ends with their number (start course/17-args.tmxl red green blue: 3; tamxlc run: 0).
use "/lib/sys.tmxl"

static args : [u8; 256]

proc kmain(u: u64) -> u64 in boot
    n = sys_args(&args[0], 256)
    var words: u64 = 0
    var i: u64 = 0
    loop
        while i < n and args[i] == ' ' do i <- i + 1 end
        if i == n then break end
        first = i
        while i < n and args[i] != ' ' do i <- i + 1 end
        words <- words + 1
        sys_print_dec(words)
        sys_print(": ")
        sys.write(&args[first], i - first)
        sys_print("\n")
    end
    return words
end
```

`use "/lib/sys.tmxl"` bindet die Programmbibliothek ein: Ein Pfad mit
führendem Schrägstrich beginnt auf TamXOs an der Wurzel der Platte, und der
Kernel liefert seine eigene Kopie von `/lib/`, wenn die Platte keine hat.
`sys_args` kopiert die Argumente in den Puffer und gibt ihre Länge zurück;
`sys_print` und `sys_print_dec` sind das `print` und `print_dec` aus Lektion
15, fertig mitgeliefert. Laden Sie die Datei wie im [README](README.md#die-beispiele-ausführen)
hoch und starten Sie sie:

```
tamxos:/# start course/17-args.tmxl red green blue
checked: 42 procedures, 8 statics, text 4173 bytes, 0 trust casts
started 9 17-args
```

Die Shell antwortet sofort mit der Nummer des Prozesses, hier 9. Drei Befehle
schauen auf Prozesse:

```
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   9 tam      done 3     0%  1030K 17-args
tamxos:/# log 9
1: red
2: green
3: blue
```

- `ps` listet jeden Prozess mit seinem Zustand: `running`, `ready`, `sleep`,
  `wait` auf ein Ereignis, `done` mit der Zahl, die `kmain` zurückgab,
  `fault`, `bounds` oder `killed`. Der Name ist der der Datei ohne `.tmxl`.
- `log <id>` gibt aus, was der Prozess mit `sys.write` schrieb – er hat keine
  Sitzung, in die er schreiben könnte –, und, wenn er schlecht endete, die
  Fault-Zeile aus Lektion 15.
- `kill <id>` beendet einen Prozess. Setzen Sie `loop end` vor `return
  words`, starten Sie es erneut, und `ps` zeigt es `ready` mit fast der
  ganzen CPU, während die Shell weiter antwortet; `kill` beendet es.

Auf dem Entwicklungsrechner beginnt der Pfad der Bibliothek im
Arbeitsverzeichnis; rufen Sie `tamxlc` daher im Wurzelverzeichnis des
Repositorys auf:

```
cargo run -q --release --manifest-path seed/Cargo.toml -- run --restricted docs/course/examples/17-args.tmxl
```

```
checked: 42 procedures, 8 statics, text 4173 bytes, 0 trust casts
result: 0
```

`tamxlc` kennt keine Argumente, Dateien oder Fenster: Jeder Dienst antwortet
dort mit 0, wie `sys.write` (Lektion 15). Deshalb nennt die erste Zeile jedes
Beispiels dieser Lektion beide Ergebnisse.

## Die Bibliothek und ihre Anfragen

Jeder Dienst ist ein Intrinsic, `sys.call(n, p, b, c)`: die Nummer des
Dienstes, ein Zeiger in den eigenen Speicher des Programms und zwei Wörter.
Der Kernel prüft den Zeiger gegen den Bereich des Programms, bevor er ihn
benutzt, wie bei `sys.write`. `lib/sys.tmxl` gibt jedem Dienst einen Namen:

```
-- Starts the program at path as a process of the same user; its id, or 0.
proc sys_spawn(path: @u8, len: u64) -> u64 in any
    return sys.call(SYS_SPAWN, path, len, 0)
end
```

Ein Dienst, der mehr als zwei Wörter braucht, nimmt einen Anfrage-Record, etwa
`FileReq` zum Lesen und Schreiben:

```
record FileReq
    path     : @u8
    path_len : u64
    offset   : u64
    buf      : @u8
    len      : u64
end
```

Das nächste Programm hängt eine Zeile an `notes.txt` in Ihrem
Arbeitsverzeichnis an und gibt die ganze Datei aus:

```
-- Lesson 17: appends a line to notes.txt and prints the file; the result is its number of lines (1 at the first start, 2 at the second; tamxlc run: 1).
use "/lib/sys.tmxl"

const NAME: str = "notes.txt"
const ROOM: u64 = 64                     -- room for the new line

static file : FileReq
static text : [u8; 4096]

-- Prints why the last file call failed; 0 for kmain.
proc failed(what: str) -> u64 in any
    sys_print(what)
    sys_print(": ")
    sys_print(sys_error_text(sys_errno()))
    sys_print("\n")
    return 0
end

proc kmain(u: u64) -> u64 in boot
    file.path <- &NAME.bytes[0]
    file.path_len <- NAME.len
    file.offset <- 0
    file.buf <- &text[0]
    file.len <- 4096 - ROOM
    var n = sys_read(&file)
    if n == SYS_FAIL then
        if sys_errno() != SYS_E_NOT_FOUND then
            return failed("read")
        end
        n <- 0                           -- no file yet: the first start
    end
    var lines: u64 = 0
    for i in 0 .. n do
        if text[i] == '\n' then lines <- lines + 1 end
    end
    note = "note "
    mem.copy(&text[n], &note.bytes[0], note.len)
    var total = n + note.len
    total <- put_dec(&text[0], total, lines + 1)
    text[total] <- '\n'
    total <- total + 1
    file.offset <- n
    file.buf <- &text[n]
    file.len <- total - n
    if not sys_write_file(&file, false) then
        return failed("write")
    end
    sys.write(&text[0], total)
    return lines + 1
end

-- Writes v in decimal into buf at pos and returns the position after it.
proc put_dec(buf: @u8, pos: u64, v: u64) -> u64 in any
    var digits: u64 = 1
    var rest = v / 10
    while rest != 0 do
        digits <- digits + 1
        rest <- rest / 10
    end
    var x = v
    var i = digits
    while i > 0 do
        i <- i - 1
        buf[pos + i] <- (x % 10) as u8 + '0'
        x <- x / 10
    end
    return pos + digits
end
```

`put_dec` zählt erst die Ziffern und schreibt sie dann von rechts, direkt in
den Text hinter den Bytes der Datei.

- `sys_read` gibt die Zahl der gelesenen Bytes zurück oder bei einem Fehler
  `SYS_FAIL`; `sys_errno` sagt dann, welcher, als Konstante `SYS_E_…`, und
  `sys_error_text` macht daraus die Wörter, die auch die Shell verwendet, etwa
  `not found` oder `permission denied`. Eine fehlende Datei ist hier kein
  Fehler: Der erste Start beginnt eine leere.
- `sys_write_file` schreibt `len` Bytes an `offset` und legt die Datei an,
  wenn sie fehlt; mit `true` als zweitem Argument endet die Datei hinter
  ihnen, mit `false` bleibt der Rest. Ein Programm hat die Rechte des
  Nutzers, der es gestartet hat, wie die Shell.
- Die Anfrage und der Puffer sind Statics. Eine Anfrage lebt über den Aufruf
  hinaus, der sie füllt, und der Checker lehnt `&` eines Locals im Feld eines
  Records ab – `a frame@ pointer to a local cannot be stored outside the
  frame` (Lektion 6) –, selbst in einem lokalen Record. Locals dürfen
  weiterhin als Argumente übergeben werden, wie `sys_print_dec` es mit seinen
  Ziffern tut.

Starten Sie es zweimal und lesen Sie das zweite Log:

```
tamxos:/# log 11
note 1
note 2
```

`ps` zeigt den ersten Start als `done 1` und den zweiten als `done 2`. Pfade
sind relativ zum Arbeitsverzeichnis, das ein Prozess von der Shell übernimmt,
die ihn gestartet hat; `rm notes.txt` fängt von vorn an.

## Ein Fenster

Ein Prozess einer Desktop-Sitzung darf ein Fenster öffnen. Das Fenster zeigt
die eigenen Pixel des Programms – ein Array von `u32`, jedes eine Farbe
`0xRRGGBB`, Zeile für Zeile –, und der Kernel kopiert sie auf den Bildschirm,
wenn das Programm `sys_flush` aufruft. Eingaben kommen als Ereignisse zurück:
`sys_event(&ev, true)` legt das Programm schlafen, bis eine Taste, eine
Mausbewegung, ein Klick, eine Raste des Mausrads oder der Schließknopf
eintrifft.

Das Toolkit unter `/lib/ui/` zeichnet in ein solches Array: `ui.tmxl` enthält
den Record `Ui` mit den Pixeln, der Schrift des Kernels und dem seit dem
letzten Flush geänderten Rechteck sowie das Zeichnen von Rechtecken und Text;
`widgets.tmxl` fügt Knöpfe, Listen, Felder, Menüs, Dialoge und Reiter hinzu,
und `keys.tmxl` macht aus den Bytes der Pfeil- und Funktionstasten Tastencodes.
Jedes Widget ist ein Record, der dem Programm gehört – kein Baum von Widgets,
keine Allokation:

```
-- Lesson 17: a window with a number and two buttons; a click or the keys + and - change it, q or the close button end the program with it (tamxlc run: 0, it has no desktop).
use "/lib/ui/widgets.tmxl"

const W: u64 = 200
const H: u64 = 80

static pixels : [u32; 16000]             -- W * H pixels
static req : WinReq
static ev : Event
static ui : Ui
static minus : UiButton
static plus : UiButton
static count : u64
static hot : u64                         -- 1: mouse over minus, 2: over plus

proc draw() in any
    ui_fill(&ui, 0, 0, W, H, UI_BG)
    ui_str(&ui, 16, 16, "count", UI_TEXT_DIM, UI_BG)
    ui_dec_right(&ui, 120, 16, count, 8, UI_ACCENT, UI_BG)
    ui_button_draw(&ui, &minus, hot == 1)
    ui_button_draw(&ui, &plus, hot == 2)
    ui_flush(&ui)
end

-- True when the mouse event in ev lies on the button.
proc over(b: @UiButton) -> bool in any
    return ui_button_hit(b, ev.a, ev.b)
end

-- Counts up, or down but never below 0.
proc change(up: bool) in any
    if up then
        count <- count + 1
    elif count > 0 then
        count <- count - 1
    end
end

proc kmain(u: u64) -> u64 in boot
    title = "counter"
    req.pixels <- &pixels[0]
    req.width <- W
    req.height <- H
    req.title <- &title.bytes[0]
    req.title_len <- title.len
    ok = ui_init(&ui, &pixels[0], W, H) and sys_window(&req)
    if not ok then
        sys_print("counter: no desktop session\n")
        return 0
    end
    ui_button_init(&minus, 16, 40, 72, 20, "-")
    ui_button_init(&plus, 112, 40, 72, 20, "+")
    draw()
    loop
        sys_event(&ev, true)                 -- sleeps until something happens
        if ev.kind == EV_CLOSE then return count end
        if ev.kind == EV_KEY then
            if ev.a == 'q' as u64 then return count end
            if ev.a == '+' as u64 then change(true) end
            if ev.a == '-' as u64 then change(false) end
        elif ev.kind == EV_MOVE then
            hot <- 0
            if over(&minus) then hot <- 1 end
            if over(&plus) then hot <- 2 end
        elif ev.kind == EV_DOWN then
            if over(&minus) then change(false) end
            if over(&plus) then change(true) end
        end
        draw()
    end
    return count
end
```

- `widgets.tmxl` bindet `ui.tmxl` und `keys.tmxl` ein, und `ui.tmxl` bindet
  `sys.tmxl` ein; ein `use` bringt also den ganzen Baukasten. `ui_init` holt
  die Schrift; auf dem Entwicklungsrechner scheitert es, weil der Dienst dort
  mit 0 antwortet.
- `WinReq` nennt die Pixel, ihre Breite und Höhe und den Titel. Die Antwort
  ist false ohne Desktop-Sitzung – über SSH sagt das Programm das in seinem
  Log und endet mit 0.
- Ein `Event` hat eine Art `kind` und drei Wörter. `EV_KEY` trägt das Byte in
  `a`; `EV_MOVE`, `EV_DOWN` und `EV_UP` die Position im Inneren des Fensters
  in `a` und `b`, sodass `ui_button_hit` sie mit dem Rechteck des Knopfes
  vergleichen kann; `EV_WHEEL` die Rasten, positiv zu Ihnen hin; `EV_CLOSE`
  kommt vom Schließknopf.
- `over` fragt `ui_button_hit`, ob die Position des Mausereignisses auf
  einem Knopf liegt, und `change` zählt hoch oder herunter, nie unter 0,
  für Tasten und Klicks gleichermaßen.
- Jeder Zeichenaufruf `ui_*` merkt sich das Rechteck, das er geändert hat,
  und `ui_flush` übergibt deren Vereinigung an `sys_flush`, sodass der Kernel
  nur kopiert, was sich geändert hat.
- Ein Programm, das innerhalb einer Sekunde auf `EV_CLOSE` antwortet, endet,
  wie es will; eines, das das nicht tut, wird beendet. `return count` ist hier
  die Antwort.

Melden Sie sich am Desktop an, drücken Sie Enter für ein Shell-Fenster und
tippen Sie `start course/17-counter.tmxl`. Das Fenster öffnet sich oben;
dreimal `+` und einmal `-` zeigen 2, und `q` schließt es. `ps` zeigt dann
`done 2`.

`programs/pixels.tmxl` kommt ohne das Toolkit aus: `sys_event(&ev, false)`
gibt false zurück, wenn kein Ereignis wartet, sodass das Programm zwischen
den Ereignissen animieren kann, mit `sys_sleep(20)` als Bildrate. Der
Dateimanager (`programs/files/`) und der Editor (`programs/edit/`) sind die
großen Beispiele: dieselben Records, ein Fenster, eine Ereignisschleife.

## Zum Ausprobieren

- Starten Sie `17-counter.tmxl` aus einem Shell-Fenster und beenden Sie es
  dann mit `kill` und seiner Nummer aus einem anderen Shell-Fenster: Das
  Fenster schließt sich, und `ps` zeigt `killed`.
- Ersetzen Sie in `17-counter.tmxl` `sys_event(&ev, true)` durch
  `sys_event(&ev, false)` ohne Pause, und `top` in einem zweiten
  Shell-Fenster zeigt, wie das Programm die CPU nimmt – während der Desktop
  weiter antwortet, weil jeder Prozess seine Zeitscheibe bekommt und nicht
  mehr.
- `start /programs/edit/main.tmxl course/17-counter.tmxl` öffnet die Datei im
  Editor; F6 prüft sie, F5 führt sie aus, mit ihrem Log in der Debug-Konsole.

## Übungen

**17.1** Schreiben Sie ein Programm, das seine Argumente in umgekehrter
Reihenfolge auf einer Zeile ausgibt, getrennt durch einzelne Leerzeichen, und
die Zahl ihrer Buchstaben zurückgibt. `start course/17-exercise-1.tmxl one
two three` schreibt `three two one` ins Log. Erwartetes Ergebnis: 11 (`tamxlc
run`: 0).

**17.2** Legen Sie mit `sys_mkdir` ein Verzeichnis `box` an, schreiben Sie
drei Dateien `a.txt`, `b.txt` und `c.txt` mit 10, 20 und 30 Bytes hinein,
listen Sie das Verzeichnis mit `sys_list` (sein `ListReq` nimmt einen Index ab
0 und antwortet mit 1 und gefülltem Eintrag, hinter dem letzten mit 0), geben
Sie jeden Namen und jede Größe aus, entfernen Sie die Dateien und das
Verzeichnis mit `sys_remove` und geben Sie die Summe der gelisteten Größen
zurück. Erwartetes Ergebnis: 60 (`tamxlc run`: 0).

**17.3** Geben Sie dem Zähler einen dritten Knopf unter den anderen, der ihn
auf 0 setzt, und lassen Sie das Mausrad ihn ändern: Eine Raste von Ihnen weg
zählt hoch, eine zu Ihnen hin herunter, nie unter 0. `EV_WHEEL` trägt die
Rasten als `i64` in `a`. Erwartetes Ergebnis: die Zahl, die beim Schließen
des Fensters angezeigt wird (`tamxlc run`: 0).

Lösungen: [Anhang](appendix-solutions.md#lektion-17).

Siehe auch: [shell.md](../guide/shell.md#programme) ·
[desktop.md](../guide/desktop.md) · `lib/sys.tmxl` · `lib/ui/` ·
`docs/decisions/0049-programs-as-processes.md` · `docs/decisions/0050-toolkit-and-file-manager.md` ·
`docs/kernel/m34-design.md` · `docs/kernel/m35-design.md`
