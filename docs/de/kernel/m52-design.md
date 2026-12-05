# M52 – Ein Scheduler auf jedem Kern

ADR 0067 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.28.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/sched.tmxl` | `RunQueue`, `sched_setup`, `sched_lock`, `sched_push`, `sched_pop`, `sched_pop_first`, `sched_remove`, `sched_take`, `sched_waiting`, `sched_charge`, `sched_floor`; die Statics `sched_q`, `sched_nq`, `sched_procs`, `sched_first_runs` und `sched_vmin` sind `in core` |
| `kernel/proc.tmxl` | `Process.own`, `rq`, `run_us`, `window_us`, `vtime`, `weight`, `back_why`, `back_ret`, `back_trap`; `proc_place`, `proc_queue`, `proc_back`, `proc_roll_window`, `proc_note_latency`, `proc_sched_cores`; `proc_poll`, `proc_kill_index` und `proc_watchdog` überarbeitet |
| `kernel/smp.tmxl` | `core_loop`, `core_run`, `core_arm`, `core_probe`, `core_trap`; `Core.busy_us`, `probe`; `go`, `done`, `slice`, `ticks` und `busy` des Briefkastens sind weg |
| `kernel/arch/x86/pit.tmxl` | `TIMER_STEPS`, `timer_tsc_ms` (seit M85d gelesen über `arch_cycles_per_ms`), `timer_us` (seit M85d `arch_us`), `timer_since` (seit M85d `arch_since`) (0, wenn der Zähler zurückging, wie es zwischen virtuellen Prozessoren vorkommt, höchstens eine Sekunde), `timer_tsc_pit` |
| `kernel/irq.tmxl` | `irq_wake`, `irq_wake_key`, `irq_take_wait`, `irq_take_key` |
| `kernel/net/*.tmxl` | Empfangsringe mit 256 Einträgen |
| `programs/par.tmxl` | `spin [threads]` |
| `scripts/sched-test.ps1` | der Test |

## Wer einen Eintrag hält

| `own` | Gehalten von | Sein Zustand |
| --- | --- | --- |
| `SCHED_OWN_KERNEL` | dem ersten Kern | alles außer wartend: läuft dort, blockiert, schläft, fertig, zwischen Zuständen |
| `SCHED_OWN_QUEUED` | der Warteschlange `rq - 1` | `PROC_READY` |
| `SCHED_OWN_CORE` | dem Prozessor `core` (0 der erste) | `PROC_RUN` |
| `SCHED_OWN_BACK` | dem Rückweg | wie er den Kern verließ |

Nur der erste Kern holt einen Eintrag aus `SCHED_OWN_KERNEL` heraus, und
nur unter der Sperre einer Warteschlange kommt ein Eintrag hinein oder
heraus. `proc_poll` reiht jeden bereiten Eintrag ein, den er hält.
`proc_kill_index` setzt zuerst `kill_pending` und nimmt dann einen
wartenden Eintrag mit `sched_remove` heraus. Scheitert das, weil ein Kern
den Eintrag inzwischen nahm, setzt es `Core.stop` und weckt den Kern. Ein
Kern prüft `kill_pending` vor jeder Zeitscheibe und wenn er einen Eintrag
nimmt.

## Die Schleife eines Kerns

```
loop
    i = sched_take(me)            eigene Warteschlange, sonst die längste andere
    keiner: cli; schlafen, außer jetzt wartet etwas
    einer:  ctx hinein kopieren; cr3 leeren
            wiederholen: den One-Shot-Timer stellen, 4 ms, wenn andere
                    warten, sonst 50 ms nur zum Anrechnen; betreten; die
                    Mikrosekunden anrechnen
            unterbrochen, und andere warten: ctx heraus, in die eigene Warteschlange
            unterbrochen, allein: wieder betreten
            alles andere: ctx heraus, why, ret, trap und Fehler in den
                    Eintrag, in die Rückweg-Warteschlange, IPI an den ersten Kern
```

`core_trap` beendet eine Zeitscheibe beim Timer und beim Weck-IPI, wenn ein
anderer Eintrag wartet oder ein Kill ansteht. Ein Kern, dessen Warteschlange
es noch nicht gibt – zwischen `smp_init` und `proc_sched_cores` –, findet
keine Arbeit. Die Probe des Selbsttests geht über `Core.probe` statt über
eine Warteschlange.

## Die Runde des ersten Kerns

`proc_poll` rollt die Sekunde (`proc_roll_window`: die CPU-Anteile aus
`window_us`, die Last der Kerne aus `busy_us`, die Latenz), nimmt zurück,
was die Kerne schickten (`proc_back` → `proc_after`), reiht jeden bereiten
Eintrag ein, den er hält (`proc_queue`: `sched_floor`, `proc_place`,
`sched_push`, ein Wecken), hebt `sched_vmin` auf die kleinste virtuelle
Zeit der bereiten oder laufenden Einträge, räumt auf und führt dann den
besten Eintrag der Warteschlange 0 aus. Ohne eigene Einträge, und nur
solange `sched_first_runs` gesetzt ist, nimmt er einen aus der längsten
Warteschlange eines Kerns. Die Zeitscheibe endet beim zweiten Schritt des
Timers nach ihrem Beginn.

## Gerechter Anteil

```
charge(i, us):  run_us += us, window_us += us
                program.vtime += us * 1024 / program.weight
key(i):         program.vtime
pick:           kleinster Schlüssel der Warteschlange, der älteste unter gleichen
floor(i):       program.vtime = max(program.vtime, sched_vmin - 4000)
neues Programm: vtime = sched_vmin, weight 1024; Fokus 2048
```

## Gemessen auf tamxos-next

| | 1 Kern | 4 Kerne | 16 Kerne |
| --- | --- | --- | --- |
| `par spin 1` neben `par spin 16` | 49 % gegen 42 % | 99 % gegen 296 % | 100 % gegen 1401 % |
| TCP-Echo, Median aus 40, frei und unter Last | 2,32 und 2,99 ms | 2,62 und 2,99 ms | 1,89 und 1,53 ms |
| Tastendrücke, längste Wartezeit, frei und unter Last | 119 und 1984 µs | 284 und 1849 µs | 285 und 61 µs |
| scp von 4 MiB hin und zurück, Wiederholungen frei und unter Last | 0 und 0 | 0 und 0 | 1 und 0 |

Die sechzehn Kerne sind sechzehn virtuelle Prozessoren auf den vier des
Servers; ihre Zahlen zeigen, dass der Scheduler dort arbeitet, nicht wie
schnell.

## Tests

- `kernel/tests/proc_test.tmxl` 43 (`test_cores`, 433 bis 440): die
  Platzierung in der Warteschlange eines freien Kerns, das Nehmen und
  Zurücklegen durch einen Kern, ein Dienst, der zurückkommt und auf dem
  ersten Kern eingereiht wird und den der Kern nicht nimmt, Kills eines
  wartenden Eintrags und eines, den ein Kern ausführt, ein Fehler, der
  zurückkommt, die Reihenfolge nach virtueller Zeit, das Gewicht des Fokus
  und die Untergrenze. Abschnitt 11 prüft, dass die Zeitscheibe des ersten
  Kerns beim zweiten Schritt endet.
- `kernel/tests/e1000_test.tmxl`, `igb_test.tmxl` und `rtl_test.tmxl`
  prüfen die Ringe mit 256 Einträgen, ihren Umlauf und einen vollen Ring.
- `scripts/sched-test.ps1` auf `tamxos-next`, in der eigenen Größe der
  Instanz und mit einem und sechzehn Kernen (`/data/machine`): der
  gerechte Anteil eines Threads gegen sechzehn; das TCP-Echo, Tastendrücke
  über QMP und ein scp von 4 MiB hin und zurück, frei und unter voller
  Last.

## Hinweise aus späteren Runden

- Regel: Jede Warteschlange und die Rückweg-Warteschlange
  `sched_q[sched_nq]` ist eine Sperre über `atomic.cas`, die kein
  Interrupt-Handler nimmt.
- Die Zeitscheiben eines Kerns sind `SCHED_CORE_SLICE` (4 ms), solange
  etwas wartet, und `SCHED_CORE_ALONE` (50 ms), solange nichts wartet;
  die lange dient nur dem Abrechnen der Zeit, sonst zählt `ps` einen
  Thread zu niedrig, der seinen Kern nie verlässt. Das Fokus-Gewicht
  2048 kommt mit `PROC_EV_FOCUS`.
- Der Timer feuert jede 1 ms (`TIMER_STEPS` 10); `arch_ticks` zählt
  weiterhin 10 ms. Ab acht Kernen ist `sched_first_runs` false.
- `cores` zeigt die Längen der Warteschlangen, `latency` und `keys` (beim Lesen
  zurückgesetzt).
- Host-Tests, die einen Kern spielen, setzen `lapic_write` und
  `lapic_read` auf Stubs und legen die Warteschlangen mit `sched_setup` an.
- `scripts/sched-test.ps1` mit `-Machines` aus PowerShell aufrufen,
  nicht über `pwsh -File`.
