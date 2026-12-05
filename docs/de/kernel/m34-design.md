# M34 – Programme als Prozesse

Entwurf der Prozessschicht von Roadmap 2 (ADR 0049): Regionen, der
Scheduler, die Dienste hinter `sys.call`, Programmfenster, die
Shell-Befehle und die Bibliothek.

## Die Teile

| Datei | Enthält |
| --- | --- |
| `kernel/proc.tmxl` | die Prozesstabelle, die Regionen, den Kontextwechsel, den Scheduler, die Dienste, die Ereignisringe, die Logs und die Zwischenablage |
| `kernel/tamxl/run.tmxl` | `run_load_into`: übersetzt ein Programm in einen beliebigen Puffer und füllt seine Slots; `run` und `test` behalten ihren Puffer |
| `kernel/desktop.tmxl` | `DESK_KIND_PROGRAM`: Fenster, die die Pixel eines Prozesses kopieren und Eingaben in Ereignisse verwandeln |
| `kernel/shell.tmxl` | `start`, `ps`, `kill`, `top`, `log`, das Einfügen der Zwischenablage |
| `kernel/main.tmxl` | teilt den Run-Bereich, verkettet die Hooks, bettet die Bibliothek ein, treibt den Scheduler in der Schleife |
| `lib/sys.tmxl` | die typisierten Hüllen der Dienste und ihre Records |
| `programs/` | Beispielprogramme: `hello.tmxl`, `pixels.tmxl` |

## Regionen

`proc_init(base, cap, region)` nimmt den ganzen Run-Bereich und behält
die oberen `PROC_MAX` = 8 Regionen von `region` Bytes (6 MiB im Kernel,
256 KiB mit Stacks von 64 KiB im Host-Test, der `proc_stack_size` setzt) für die Prozesse; der Rest darunter geht an
`run_set_buffer` für `run` und `test`. Eine Region enthält von unten:
Blob und bss des Programms, einen Schutzbereich von 4 KiB Nullen,
freien Platz für die eigenen Puffer des Programms (der Pixelpuffer ist
ein Static des Programms und damit Teil des bss) und oben den Stack von
1 MiB. `sys_low` und `sys_high` sind die Grenzen der Region, sodass die
Sandbox-Prüfungen des eingeschränkten Modus jeden Datenzugriff drinnen
halten.

`run_load_into(root, len, restricted, base, cap, write, call, trap)`
übersetzt das Programm nach `[base, base + cap)` und füllt die Slots:
`sys_services` mit `write`, `sys_call` mit `call`, `sys_trap` mit
`trap`, `sys_low` und `sys_high` mit den Grenzen. `run_load` ruft es mit
dem Run-Puffer und den eigenen Zielen des Run-Moduls, `proc_start` mit
der Region und `proc_write`, `proc_service`, `proc_trap`.

## Prozesse

`Process`: `used`, `state` (`PROC_READY`, `PROC_RUN`, `PROC_SLEEP`,
`PROC_WAIT`, `PROC_DONE`), `pid` (zählt ab 1 hoch und wiederholt sich
nicht, solange der Kernel läuft), `uid`, `admin`, `base` und `cap` der
Region, `blob`, `bss`, der Name (der Stamm der Datei, höchstens 24
Bytes), das Arbeitsverzeichnis, in dem er gestartet wurde, der gesicherte
Kontext `ctx` (`ProcCtx` (seit M85c in `kernel/arch/x86/ctx.tmxl`): jedes allgemeine Register, `rip`, `rflags`,
`rsp`, `cs`, `ss`), die Zeitscheiben-Buchführung (`ticks` insgesamt,
`window_ticks` und `cpu_pct` für die letzte Sekunde), die Weckzeit, der
Exit-Code und das Ende (`PROC_END_EXIT`, `PROC_END_FAULT`,
`PROC_END_BOUNDS`, `PROC_END_KILLED`), der Ereignisring (32 Einträge
von vier Wörtern), der Fensterindex oder `PROC_NONE`, der Logring von
4 KiB, der letzte Dateifehler und die Argumente von `start`.

Acht Einträge; `proc_start` nimmt einen freien, sonst den ältesten
beendeten, sonst antwortet es `too many processes`.

## Der Wechsel

Alle Wege zurück in den Kernel enden an `proc_ctx.recover_rip` auf
`proc_ctx.kernel_rsp`, mit `proc_why` als Grund:

- `proc_enter(c)` (seit M85c `arch_enter` in `kernel/arch/x86/switch.tmxl`) sichert die callee-saved Register und den Kernel-Stack
  wie `run_call` (seit M85c `arch_run_call` in `kernel/arch/x86/switch.tmxl`), legt `rsp`, `rip`, `rflags`, `cs` und `ss` des
  Kontexts als `iretq`-Frame auf den Kernel-Stack, lädt die allgemeinen
  Register aus dem Kontext und führt `iretq` aus. Ein frischer Kontext
  hat `rip` am Einstieg des Programms, `rsp` an der Stackspitze mit der
  Adresse von `proc_returned` als Rücksprungadresse und `rflags` = 0x202.
- `proc_returned` (asm) behält `rax` als Exit-Code, setzt `proc_why`
  auf `PROC_WHY_RETURNED` und springt zurück.
- `proc_trap` (asm) behält `rax` als die abgewiesene Adresse, setzt
  `PROC_WHY_BOUNDS` und springt zurück.
- `proc_recover(f)` im Exception-Hook: Mit einem aktuellen Prozess und
  `f.rip` in dessen Region merkt es sich Vektor, Fehlercode, `rip` und
  `cr2`, setzt `PROC_WHY_FAULT` und schreibt den Frame auf den
  Kernel-Stack um (`run_unwind` tut dasselbe für `run`); sonst gibt es
  den Frame an `run_recover` weiter.
- `proc_watchdog(f)` im Timer-Hook: zählt den Tick für den aktuellen
  Prozess und kopiert, sobald `arch_ticks() >= proc_slice_end` und `f.rip`
  in der Region liegt, den Frame in den Kontext, setzt
  `PROC_WHY_PREEMPTED` und schreibt den Frame um; ohne aktuellen Prozess
  ruft es `run_watchdog`.
- `proc_yield_now()` (seit M85c `arch_yield`) (asm) ruft ein blockierender Dienst auf dem Stack
  des Prozesses: Es legt `rbx`, `rbp`, `r12` bis `r15`, den Stackzeiger
  und die Adresse seines eigenen Rücksprungs in den Kontext, mit
  `rflags` 0x202 und den Selektoren des Kernels (`proc_cs`, `proc_ss`,
  bei `proc_init` gelesen), setzt `PROC_WHY_BLOCKED` und springt zurück.
  Durch `proc_enter` fortgesetzt, kehrt es in den Dienst zurück.

`proc_poll()` läuft einmal je Runde der Hauptschleife: Es weckt
Schläfer, deren Zeit um ist, rollt das CPU-Fenster alle 100 Ticks, wählt
den nächsten `READY`-Prozess nach dem zuletzt gelaufenen (Round Robin),
setzt `proc_current`, `proc_slice_end = arch_ticks() + PROC_SLICE`
(2 Ticks), betritt ihn und handelt danach in `proc_after` nach
`proc_why`: `RETURNED` und `EXIT` beenden ihn mit dem Exit-Code, `FAULT`
und `BOUNDS` schreiben eine Zeile ins Log und beenden ihn, `PREEMPTED`
und `BLOCKED` behalten ihn (`READY` oder `SLEEP`/`WAIT`, wie der Dienst
es sagte). `proc_ready()` sagt der Schleife, ob sie `hlt` auslässt.

Das Beenden (`proc_end`) schließt das Fenster über den Desktop-Hook,
behält den Eintrag als `DONE` mit seinem Log und lässt `ps` das Ende
zeigen.

## Dienste

`proc_service(n, p, b, c) -> u64` ist das Ziel des Slots `sys_call` und
läuft auf dem Stack des Prozesses. `proc_range_ok` prüft jeden Zeiger;
ein schlechter lässt den Aufruf mit `SYS_FAIL` (alle Bits gesetzt) und
dem Fehler `SYS_E_ARG` scheitern, nie den Prozess. Die Nummern sind die
Konstanten `SYS_*` in `lib/sys.tmxl` und `PROC_SYS_*` im Kernel:

| n | Aufruf | Argumente | Ergebnis |
| --- | --- | --- | --- |
| 1 | `exit` | `b` Exit-Code | kehrt nicht zurück |
| 2 | `yield` | | 0 |
| 3 | `sleep` | `b` Millisekunden | 0 |
| 4 | `time` | `b` 0 Laufzeit in ms, 1 UTC-Sekunden, 2 lokale Sekunden | die Zeit |
| 5 | `window` | `p` `@WinReq` | 1, oder 0 ohne Sitzung oder Puffer |
| 6 | `flush` | `b` x<<32 \| y, `c` w<<32 \| h | 0 |
| 7 | `event` | `p` `@Event`, `b` 1 wartet | 1 mit Ereignis, 0 ohne |
| 8 | `read` | `p` `@FileReq` | gelesene Bytes oder `SYS_FAIL` |
| 9 | `write` | `p` `@FileReq`, `b` 1 kürzt die Datei danach | 0 oder `SYS_FAIL` |
| 10 | `stat` | `p` `@StatReq` | 0 oder `SYS_FAIL` |
| 11 | `list` | `p` `@ListReq` | 1 mit Eintrag, 0 am Ende, `SYS_FAIL` |
| 12 | `mkdir` | `p` Pfad, `b` Länge | 0 oder `SYS_FAIL` |
| 13 | `remove` | `p` Pfad, `b` Länge | 0 oder `SYS_FAIL` |
| 14 | `rename` | `p` `@RenameReq` | 0 oder `SYS_FAIL` |
| 15 | `errno` | | der letzte Dateifehler dieses Prozesses |
| 16 | `clip_put` | `p` Bytes, `b` Länge | behaltene Bytes |
| 17 | `clip_get` | `p` Puffer, `b` Kapazität | kopierte Bytes |
| 18 | `spawn` | `p` Pfad, `b` Länge | die neue Id oder 0 |
| 19 | `kill` | `b` Id | 0 oder `SYS_FAIL` |
| 20 | `args` | `p` Puffer, `b` Kapazität | die Argumente von `start` als Bytes |

Dateipfade werden mit `path_resolve` gegen das Arbeitsverzeichnis des
Prozesses aufgelöst und gehen nach `users_enter(uid, admin)` über `fs_*`
an TamFS; `users_leave` folgt jedem Aufruf. `WinReq` trägt den
Pixelzeiger, Breite, Höhe, Titel und seine Länge; die Pixel müssen in
der Region liegen und das Fenster unter der Statusleiste auf den
Bildschirm passen. `Event` hat `kind`, `a`, `b`, `c`: `EV_KEY` (das
Byte), `EV_MOVE`, `EV_DOWN`, `EV_UP` (x, y im Inhalt des Fensters, die
Tasten), `EV_WHEEL` (die Rasten), `EV_CLOSE` und `EV_FOCUS` (1 oder 0).
Ein voller Ring wirft das älteste Ereignis weg.

## Fenster

Ein `Window` der Art `DESK_KIND_PROGRAM` hält `pid`, `pixels`, `pw` und
`ph`; seine Außengröße sind die Pixel plus Rand und Titelleiste.
`desk_draw_frame` kopiert nach Rand und Titel mit seinen zwei Knöpfen
die Zeilen im Clip über `fb_pixel` (`desk_blit`); `desk_hit` kennt
Minimieren und Schließen und die Titelleiste, der Inhalt gehört dem
Programm. `desktop_program_open(pid, pixels, w, h, title, len, uid,
admin)`, `desktop_program_flush(i, x, y, w, h)` (das vordere Fenster
kopiert sofort, eines darunter wird über `desk_paint_rect` neu gemalt)
und `desktop_program_close(i)` sind die Eingänge, die die Prozessschicht
über die Hooks `proc_win_open`, `proc_win_flush`, `proc_win_close`
ruft; `proc_event(pid, kind, a, b, c)` ist der Weg zurück. Ein Druck in
den Inhalt schickt `EV_DOWN`, Bewegung mit gehaltener Taste oder ohne
`EV_MOVE`, das Loslassen `EV_UP`; die Tasten des vorderen Fensters sind
`EV_KEY`-Bytes (Sequenzen werden Byte für Byte freigegeben); der
Schließknopf schickt `EV_CLOSE` und merkt sich den Tick, und
`desktop_tick` beendet den Prozess, wenn er eine Sekunde später noch
lebt. Alt+F4 tut dasselbe. Ein Programmfenster wird wie ein
Shell-Fenster platziert und an der Titelleiste gezogen;
`desk_session_stop` beendet jeden Prozess mit Fenster.

## Die Shell

- `start <pfad> [<argumente>]`: Der Pfad nennt eine `.tmxl`-Datei oder
  ein Verzeichnis mit `main.tmxl`; der Rest der Zeile ist die
  Argumentkette, die `args` liefert. Die Shell übersetzt im
  eingeschränkten Modus mit der Zeile `checked: …` des Prüfers und
  meldet `started 3 hello`.
- `ps`: `  ID USER     STATE    CPU    MEM  NAME` mit dem Zustand
  `running`, `ready`, `sleep`, `wait`, `done <code>`, `fault`, `bounds`
  oder `killed`, dem CPU-Anteil der letzten Sekunde in Prozent und dem
  Speicher als Blob plus bss plus Stack in KiB.
- `kill <id>`: eigene Prozesse, Admins jeden; `killed 3`.
- `log <id>`: das Log, `fault: #PF at 0x… (address 0x…)` nach einem
  Fehler.
- `top`: löscht den Bildschirm und zeigt `load`, den Speicher aus `pmm`
  und Heap und die Tabelle von `ps`, jede Sekunde neu bis `q` oder
  Strg+C; der Eingabemodus `SHELL_INPUT_TOP` der Shell nimmt die Tasten,
  und `shell_pump` zeichnet neu, gerufen aus dem Schritt von SSH und für
  Shell-Fenster aus `desktop_tick`. Eine Einmal-Shell (`ssh host top`)
  gibt ein Bild aus.
- Umschalt+Einfg in einem Shell-Fenster tippt die Zwischenablage als
  Bytes in die Shell.

## Die Bibliothek

`lib/sys.tmxl` deklariert die Records `WinReq`, `Event`, `FileReq`,
`StatReq`, `ListReq` und `RenameReq`, die Konstanten `SYS_*`, `EV_*` und
`SYS_FAIL` und je Dienst eine Prozedur, alle `in any`: `sys_exit(code)`,
`sys_yield()`, `sys_sleep(ms)`, `sys_uptime_ms()`, `sys_window(req)`,
`sys_flush(x, y, w, h)`, `sys_event(e, wait)`, `sys_read(req)`, … Der
Kernel bettet die Datei ein, und `shell_src_read` liefert sie unter
`lib/sys.tmxl`, wenn die Platte keine solche Datei hat, sodass
`use "/lib/sys.tmxl"` immer aufgeht; der Seed nimmt einen Pfad mit
führendem `/` ab dem Arbeitsverzeichnis.

## Tests

`kernel/tests/proc_test.tmxl` hält einen Pool aus acht Regionen von
2 MiB und ein RAM-Volume, übersetzt Programme über einen Lese-Hook wie
`run_test` und prüft: ein Programm, das schreibt und endet, zwei
Programme, die einander mit `yield` abwechseln und ihre Reihenfolge in
der Zwischenablage hinterlassen, einen Schlaf, der zu seinem Tick
aufwacht, `kill` eines schleifenden Programms, einen simulierten
Fehler-Frame und einen simulierten Unterbrechungs-Frame (der Kontext
gleicht dem Frame, der Frame zeigt auf den Kernel), die Fenster-Hooks
und die Ereignisse, die Dateiaufrufe mit den Rechten des Nutzers, die
Zwischenablage, `spawn`, die volle Tabelle und `start`, `ps`, `kill`,
`log` und `top` der Shell. `scripts/proc-test.ps1` lädt Programme hoch,
startet eine Schleife ohne Dienstaufrufe, sieht `version` antworten und
`ps` und `top` sie zeigen, beendet sie, liest ihr Log, startet ein
Programm mit Fehler und eines mit Bereichsverletzung und liest beide aus
ihren Logs.

## Offene Punkte

- Ein TSS mit einem Interrupt-Stack für `#DF` würde einen Stacküberlauf
  eines Programms zu einem gefangenen Fehler machen.
- Mehrere Fenster je Prozess, ein Ereignis für die Größenänderung mit
  einem Puffer, den das Programm neu übergibt.
- `/boot` und `/mnt` in den Dateidiensten, für den Dateimanager.

## Hinweise aus späteren Runden

- Regel: Die asm-Prozeduren nutzen die Feldoffsets von `ProcCtx`, daher
  bleibt die Reihenfolge des Records.
- `proc_leave(why)` (seit M85c `arch_leave`) (asm) ist der Rückweg eines Dienstes, der nicht zum
  Programm zurückkehrt, neben `proc_returned`, `proc_trap` und
  `proc_yield_now`.
- Ein neuer Dienst ändert `PROC_SYS_*` im Kernel und `SYS_*` in
  `lib/sys.tmxl`, nie die Compiler.
- Ein Schließ-Ereignis, das `DESK_CLOSE_GRACE` Ticks unbeantwortet
  bleibt, beendet den Prozess, und `desk_session_stop` beendet am Ende
  der Sitzung jeden Prozess mit einem Fenster. `top` wird auch aus
  `ssh_step` gepumpt. Umschalt+Einfg kommt als `ESC[2;2~` an; die
  Zwischenablage ist `proc_clip_*`.
- Der Host-Test setzt über ein echtes `iretq` mit den Selektoren des
  Hosts fort (`proc_selectors` (seit M85c `ctx_selectors` in `kernel/arch/x86/ctx.tmxl`, read by `arch_ctx_init`)); `users_init` stürzt auf dem Host ab,
  daher rufen Tests es nicht auf.
- Seit M49 sind die Regionen Fenster, Zeiger prüft `proc_range_ok`, und
  jeder Kern hat ein TSS mit Interrupt-Stacks (siehe den M49-Entwurf).
