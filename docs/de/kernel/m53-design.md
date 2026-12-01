# M53 – Domains und der Compiler auf eigenem Kern

ADR 0069 legt die Form fest; diese Seite enthält die Einzelheiten. Version
0.30.0. M53 ist die erste von vier Runden „der Kernel auf allen Kernen“:
die Domains in beiden Compilern und der Compiler als erste Domain.
Dateisystem, Netz und Desktop folgen als M53b, M53c und M53d.

## Die Teile

| Datei | Was |
| --- | --- |
| `seed/src/lang/ast.rs`, `parser.rs` | `DomainDecl`, `StaticDecl.domain`, `Ctx::Domain`; `domain d after a, b`, `static x : T in d`, `enter d do ... end` als `Locked` mit gesetztem `domain` |
| `seed/src/lang/sema.rs` | `collect_domains`, `dom_of`, `callable`, `note_reach`, `check_enter`, `check_domain_calls`, `reach_reason`; `trust` von Prozedurwerten |
| `kernel/tamxl/parser.tmxl`, `ast.tmxl`, `check.tmxl` | dasselbe über der Knoten-Arena: `N_DOMAIN`, `FLAG_DOMAIN`, `ck_collect_domains`, `ck_stmt_enter`, `ck_domain_check` |
| `kernel/domain.tmxl` | `domain_enter`, `domain_leave`, `domain_try`, `domain_owner`, `domain_free_owner`, `domain_boot` |
| `kernel/tamxl/strings.tmxl` | `domain compile`; jedes Static von `kernel/tamxl` außerhalb von `run.tmxl` ist `in compile` |
| `kernel/compiler.tmxl` | `CompileStats`, `compile_last`, `compile_note`, `compile_open`, `compile_parse`, `compile_check`, `compile_build`; der Build auswärts: `BuildJob`, `FirstCall`, `compile_build_away`, `compile_build_job`, `compile_far_*`, `compile_away_poll`, `compile_busy` |
| `kernel/smp.tmxl` | `CoreJob`, `core_job`, `smp_job_start`; `Core.job`, `jobbing`, `job_at` |
| `kernel/sched.tmxl`, `kernel/proc.tmxl` | ein Kern in einer Aufgabe gilt beim Stehlen als beschäftigt und nimmt keine neuen Einträge; `proc_cores` lässt die Aufgabe eines angehaltenen Kerns scheitern und gibt seine Domains frei; `ProcDbg` |
| `kernel/shell.tmxl` | die Compiler-Befehle über `compiler.tmxl`, `SHELL_JOB_BUILD`, `cores` zeigt `job` |
| `lib/thread.tmxl` | `domain_enter` und `domain_leave` für Programme |
| `kernel/tests/domain_test.tmxl`, `kernel/tamxl/tests/reset.tmxl`, `scripts/build-load-test.ps1` | die Tests |

## Die Sprache

```
domain fs
domain net after fs                -- net darf fs betreten, fs nie net
static files : u64 in fs
proc add_file() in fs
    files <- files + 1
end
proc send() in net
    enter fs do                    -- net kommt nach fs
        add_file()
    end
end
proc kmain(u: u64) in boot
    enter net do
        send()
    end
end
```

- `domain` deklariert ein Static namens `domain <name>`, ein `u64`, das
  festhält, wer drin ist; das Leerzeichen hält den Namen von jedem Namen
  fern, den ein Programm schreiben kann. `enter d do ... end` macht der
  Parser zu `domain_enter(&domain d)`, dem Rumpf, `domain_leave(&domain
  d)`. Der Codegenerator trifft nichts Neues.
- Eine Domain ohne Arenen ist der Kontext `Ctx::Domain(d)`; eine
  Lebensdauer gleichen Namens bleibt `Ctx::Life(l)` und ist zugleich die
  Domain. Der selbstgehostete Compiler schreibt beide als `CTX_LIFE` plus
  die Namens-Id.

## Die Regeln des Prüfers

| Wo | Darf erreichen |
| --- | --- |
| in Domain `d` | Statics `in d`, `shared`-Statics über `&`, `guarded`-Statics in `locked`; Prozeduren in `d`; `any`-Prozeduren, die nur `d` erreichen; Aufrufe über Werte vom Typ `in d`; `enter e` für `e` vor `d` |
| `boot`, `thread`, `core`, `worker` | keine Statics oder Prozeduren einer Domain außerhalb von `enter`; jedes `enter` |
| `irq` | kein `enter`, auch nicht über eine `any`-Prozedur |
| `any` | merkt sich, was sie erreicht und betritt; ihre Aufrufer werden geprüft |

- **Reichweite.** Jede Prozedur trägt zwei Masken: die Domains, deren
  Statics sie erreicht, mit Bit 63 für die eigenen Statics des ersten
  Kerns (ein unmarkiertes Static, eine `asm`-Prozedur, ein Aufruf über
  einen Wert), und die Domains, die sie betritt. Die Masken einer
  `any`-Prozedur gehen über ihre Aufrufe außerhalb von `enter` auf ihre
  Aufrufer über, bis sich nichts mehr ändert. Dann wird jeder Aufruf einer
  `any`-Prozedur aus einem anderen Kontext gegen diesen Kontext geprüft.
  Die Meldungen nennen den Grund: `cannot call 'mid' (context any) from
  domain net: it calls 'peek', which is not safe in net`.
- **Reihenfolge.** `after` wird transitiv geschlossen; eine Domain in ihrem
  eigenen Abschluss ist ein Kreis. `enter e` in `d` braucht `e` im
  Abschluss von `d`; `d` in `d` zu betreten wird abgelehnt, da die Sperre
  nicht zählt.
- **Prozedurwerte.** Eine `any`-Prozedur passt nicht mehr in einen
  Prozedurtyp einer Domain; nur eine der Domain passt, oder `trust`, das
  jetzt auch einen Prozedurwert in dieselbe Signatur mit einem anderen
  Kontext konvertiert.
- **Geteilte Statics in Kerncode.** Da nur Atomics sie erreichen, darf
  Kerncode sie jetzt benutzen; das eigene Static der Domain ist eines.
- **`sys` in einer Domain** bleibt erlaubt: Die Dienste sind aus jedem
  Thread sicher, und die Threads eines Programms halten ihren gemeinsamen
  Zustand über `domain_enter` und `domain_leave` aus `lib/thread.tmxl` in
  einer Domain, dieselbe Sperre wie bei `locked`.
- **arena.reset** einer Lebensdauer, die eine Domain ist, steht direkt in
  einem `enter` von ihr aus `thread`, `boot` oder `core`, wo noch kein
  Zeiger in die Lebensdauer lebt.

## Die Sperre

`domain_enter` dreht sich mit `pause`, bis `atomic.cas(d, 0, owner)`
gelingt; der Besitzer ist die GS-Basis des Kerns, sein Postfach, oder 1 auf
dem ersten Kern, dessen GS-Basis `domain_boot` löscht. Jedes betretene Wort
wird einmal in `domain_known` gehalten, sodass `domain_free_owner` freigibt,
was ein angehaltener Kern hielt. Auf dem Host bleibt `domain_msr` 0, und der
Besitzer ist 1.

## Der Compiler als Domain compile

- Jedes Static des Compilers ist `in compile`, ebenso seine Leser und sein
  Schreiber (`src_read`, `embed_read`, `build_write`, `asm_is_extern`) und
  die Hooks des Ladens `run_ensure` und `run_after_load` in `run.tmxl`. Der
  Rest von `run.tmxl` – der Run-Puffer, die Traps, der Watchdog – bleibt
  beim ersten Kern; `run_load` betritt die Domain um `run_load_into`.
- Der Kernel erreicht ihn nur über `kernel/compiler.tmxl`: `compile_open`
  leert die Lebensdauer und setzt die Leser, wobei es die des Kernels mit
  `trust` konvertiert, da der erste Kern sie ausführt; `compile_parse`,
  `compile_check` und `compile_build` betreten die Domain, arbeiten und
  kopieren die Zahlen und die Diagnose über einen außerhalb genommenen
  Zeiger in `compile_last` des ersten Kerns. Die Ausgabe der Shell, die
  Diagnosen von `ps` und die Dienste lesen `compile_last`.
- Die Debug-Zeilentabelle eines Starts (`proc_dbg`, ein `ProcDbg`-Record)
  gehört dem ersten Kern; `proc_dbg_take` füllt sie aus der Domain heraus.
- Die Host-Tests des Compilers laufen in der Domain: Ihr kmain betritt
  `compile` und ruft `t_main` auf; zwischen den Fällen leeren sie die
  Lebensdauer über `t_reset_hook`, eine `thread`-Prozedur, die `trust`
  konvertiert.

## Kernel-Aufgaben auf einem Kern

```
erster Kern                        Kern k
smp_job_start(jb):                 core_loop:
  ein laufender Kern ohne Aufgabe,   jb = swap(job, 0)
  zuerst einer ohne Prozess          core_job: jobbing, RUNNING,
  cas job 0 -> jb, wecken              jb.run(jb), DONE, IPI 51
```

Ein Kern in einer Aufgabe nimmt keine neuen Einträge (`proc_place`), und
seine Warteschlange gilt als beschäftigt, sodass die anderen Kerne von ihr
stehlen (`sched_longest`, `sched_waiting`). Seine Zeit zählt in `cores` als
seine Last, das ihn als `job` zeigt. Hält er in der Aufgabe an, markiert
`proc_cores` die Aufgabe als `CORE_JOB_FAILED` und gibt die Domains frei,
die er hielt.

## Ein Build auswärts

```
Shell build ──► compile_build_away: Manifest, Nutzer und Leser kopieren;
                compile_away; smp_job_start
Kern k:         enter compile; Leser = compile_far_*; build_run;
                compile_note(&job.stats)
compile_far_ask: FirstCall füllen, Zustand ASKED, drehen bis DONE;
                eine Ausgabe geht in Stücken von 64 KiB, das erste ersetzt
                die Datei, die anderen an ihrem Versatz
erster Kern:    Hauptschleife: compile_away_poll antwortet mit den Rechten
                des Nutzers, nimmt DONE oder FAILED, kopiert die Zahlen
Shell:          SHELL_JOB_BUILD wartet; gibt den Build oder die Diagnose aus
```

- Der erste Kern antwortet einmal je Runde seiner Hauptschleife und schläft
  nicht, solange eine Anfrage wartet; eine Shell, die ihre Aufgabe selbst
  schrittweise ausführt, antwortet auch, da die Hauptschleife derweil auf
  sie wartet. Ein Quellen-Lesen oder ein geschriebenes Stück hält ihn auf
  `tamxos-next` höchstens etwa 60 ms auf; Image und Loader in je einem
  Schreiben hielten ihn eine Sekunde auf.
- Solange ein Build auswärts läuft, lehnt `compile_busy` jedes andere
  Übersetzen des ersten Kerns mit „the compiler is busy with a build on
  another core“ ab: Der erste Kern wartet nie auf `compile`, während dessen
  Halter auf den ersten Kern wartet.
- Die Ausgaben eines Builds werden gegen das zu seinem Beginn kopierte
  Arbeitsverzeichnis aufgelöst, sodass eine Sitzung, die sich derweil
  schließt, nichts ändert.
- Ohne freien Kern läuft der Build wie bisher auf dem ersten Kern.

## Gemessen auf tamxos-next

| | im Leerlauf | während Builds |
| --- | --- | --- |
| ein Build des Kernels auf einem Kern | – | 4,8 s, das Image Byte für Byte das des Seeds |
| TCP-Echo, Median von 20 | 2,61 ms | 1,88 ms |
| scp-Hin-und-Zurück von 4 MiB | 17,7 s | 23,4 s, während vier Builds |
| das längste Warten der Hauptschleife des ersten Kerns | – | etwa 66 ms |

## Tests

- `seed/src/lang/domain_tests.rs` und `test_domains` in
  `kernel/tamxl/tests/check_test.tmxl` (4901 bis 4937): Ein Programm mit
  zwei Domains läuft auf dem Host; jede Regel oben mit ihrer Meldung.
- `kernel/tests/domain_test.tmxl`: die Sperre, das Freigeben der Wörter
  eines angehaltenen Kerns, eine Kernel-Aufgabe, die Ablehnung während eines
  Builds auswärts, die Anfragen an den ersten Kern und das Ende eines Builds
  auswärts.
- `scripts/build-load-test.ps1` auf `tamxos-next`, nach `selfhost-test`,
  mit einer offen gehaltenen SSH-Sitzung, da ein Build nur Sekunden dauert:
  `cores` mit der Aufgabe, das TCP-Echo, ein abgelehntes anderes Übersetzen
  und eine antwortende andere Shell während eines Builds, das geschriebene
  Image und ein scp-Hin-und-Zurück von 4 MiB im Leerlauf und während Builds,
  die einander folgen.

## Hinweise aus späteren Runden

- Der selbst gehostete Parser macht `enter d do ... end` zu einem
  `N_LOCKED`-Knoten mit `FLAG_DOMAIN`.
- Host-Tests, die den Compiler von außerhalb der Domain fragen, setzen
  die Aufrufe in `enter compile`.
- Ein Bootstrap von vor M53 kennt `domain` nicht: mit `-Bootstrap`
  deployen oder nach einem neuen `bootstrap-`-Release.
- M53b, M53c und M53d machten das Dateisystem, das Netz und den Desktop
  zu Domains; `kernel/domain.tmxl` hält seit M53b jede Domain und ihre
  Reihenfolge.
