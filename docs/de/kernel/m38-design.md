*Deutsche Fassung von [docs/kernel/m38-design.md](../../kernel/m38-design.md); das englische Original ist maßgeblich.*

# M38 – Lose Enden und Zeitzonen

ADR 0053 legt die Form fest; diese Seite enthält die Einzelheiten.
Version 0.15.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/clock.tmxl` | die Zonentabelle, `clock_dst_at`, `clock_offset_at`, `clock_local_at`, Namen in `/etc/timezone` |
| `kernel/smp.tmxl` | `smp_restart`, der behaltene Stack, `crash` und `core_fault_now` (seit M85c `arch_fault_now` in `kernel/arch/x86/cores.tmxl`) |
| `kernel/proc.tmxl` | der Neustart in `proc_cores`, `start -t` in den Run-Puffer (`proc_lent`) |
| `kernel/tamxl/run.tmxl` | `run_too_large`, `run_lent`, `run_buffer_base` |
| `kernel/shell.tmxl` | `cores`, `timezone -l` und Zonen, `date` mit dem Kürzel, `top` mit `off` und Neustarts |
| `kernel/tests/clock_test.tmxl` | Abschnitte 15 bis 18: Zonen, die Umstellungen der EU und der USA, `/etc/timezone` mit einem Namen |
| `scripts/smp-test.ps1` | `fuzz_web_test` aus dem Run-Puffer, ein erzwungener Fault und der Neustart |
| `scripts/tls-test.ps1` | Edge über das DevTools-Protokoll |

## Zeitzonen

Eine Zone ist ein Index in `clock_zone_name`, `clock_zone_std` (Minuten
östlich von UTC), `clock_zone_rule` und `clock_zone_abbr`; `clock_zone` ist
der Index plus eins, 0 für einen festen Versatz in `clock_tz_abs` und
`clock_tz_west`, die für feste Versätze ihre Bedeutung behalten und für
eine Zone deren Standardversatz halten. `clock_offset_at(t)` liefert den
Versatz in Minuten zum Zeitpunkt `t`: den festen oder den der Zone mit
einer Stunde mehr, solange `clock_dst_at` gilt. Die Regeln verwenden die
Tagesnummern von `civil_days` und den Wochentag `(d + 4) % 7` (Tag 0, der
1970-01-01, war ein Donnerstag):

- EU: von `sunday_before(31. März)` bis `sunday_before(31. Oktober)`,
  jeweils um 01:00 UTC;
- USA: von `sunday_before(14. März)` um 02:00 Normalzeit bis
  `sunday_before(7. November)` um 02:00 Sommerzeit, beides mit dem Versatz
  der Zone in UTC umgerechnet.

`clock_local`, die Statusleiste und `sys_time(TIME_LOCAL)` gehen über
`clock_local_at`, sodass jeder Leser der Ortszeit der Umstellung folgt.
`/etc/timezone` nimmt bis zu 39 Bytes; `clock_tz_read` versucht zuerst
einen Versatz, dann den Namen einer Zone.

## Ein Kern kommt zurück

`core_trap` markiert einen Kern nach einem Fault in seinem eigenen Code als
`CORE_DEAD` und zählt `done` hoch. `proc_cores` nimmt zuerst einen Prozess
zurück, den der Kern hielt, meldet dann den Fault und ruft `smp_restart`:
unter `SMP_RESTARTS` (2) Neustarts leert es das Postfach und führt
`smp_start_one` erneut aus, das `Core.stack` wiederverwendet; der Block in
der Seite des Trampolins enthält noch `cr3`, die GDT und den Einsprung.
`smp_start_one` und `smp_wait` sind jetzt `in thread`, sodass die
Hauptschleife sie aufrufen darf; ein Neustart hält die Schleife für ein
paar Ticks auf. `cores fault <n>` setzt `Core.crash`; die Leerlaufschleife
des Kerns ruft `core_fault_now`, das Adresse 0 liest.

## Der Run-Puffer für einen großen Test

`run_load_into` setzt `run_too_large`, wenn das Programm nicht passt.
`proc_start_as` mit `PROC_SPAWN_TEST` übersetzt dann noch einmal in
`run_buffer_base()` mit `run_buffer_cap()`, solange kein anderer Prozess
ihn hält, setzt `proc_lent` und `run_lent` und gibt dem Prozess diesen
Bereich als Region; `proc_end` gibt ihn zurück. `run_load` lehnt ab,
solange `run_lent` gesetzt ist.

## Offene Punkte

- Zonen der Südhalbkugel mit Sommerzeit und Regeln, die sich in der
  Vergangenheit änderten, sind nicht bekannt; TamXOs hat keine
  Zeitzonendatenbank.
- Ein großer Test auf einmal.

## Hinweise aus späteren Runden

- Die Zonentabelle hält 33 Zonen (`CLOCK_ZONES`, `clock_zone_*`);
  `timezone -l` listet sie.
- Edge 156 gibt `--dump-dom` nicht mehr aus, daher startet `tls-test`
  Edge ohne Fenster mit `--remote-debugging-port` und liest die Seite
  über `Runtime.evaluate` des DevTools-Protokolls.
- Seit M48 starten die Kerne auf einmal über `smp_start_cores` (mit
  `smp_wait`, beide `in thread`).
- M49 machte jedes Fenster so groß wie den RAM, daher leiht `start -t`
  den Run-Puffer nicht mehr; der Abschnitt oben beschreibt nur M38.
