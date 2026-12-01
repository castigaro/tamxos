# M51 – Threads

ADR 0066 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.27.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `seed/src/lang/ast.rs`, `parser.rs` | `Ctx::Worker`, `StaticDecl.shared` und `guard`, `StmtKind::Locked` mit seinen zwei Aufrufen (`lock_call`) |
| `seed/src/lang/sema.rs` | `check_atomic`, `shared_statics`, `guard_of`, `held`, `addr_roots`, `worker_reason`, `worker_pending`, `check_worker_calls` |
| `seed/src/lang/codegen.rs` | `gen_atomic`, `check_word`, `Locked` als zwei Aufrufe um den Rumpf |
| `seed/src/lang/thread_tests.rs` | die Tests des Seeds |
| `kernel/tamxl/ast.tmxl`, `parser.tmxl` | `N_LOCKED`, `CTX_WORKER` (und `CTX_LIFE` 6), `STATIC_CORE`, `STATIC_SHARED`, `FLAG_ADDR_ROOT`, `ps_stmt_locked`, `ps_lock_call` |
| `kernel/tamxl/check.tmxl` | `INTR_ATOMIC_*`, `StaticOut.shared` und `guard`, `ck_resolve_guards`, `ck_stmt_locked`, `ck_holds`, `ck_check_atomic`, `ck_worker_note`, `ck_worker_check` |
| `kernel/tamxl/gen.tmxl` | `gen_atomic`, `gen_check_word`, `N_LOCKED` |
| `kernel/proc.tmxl` | `Process.owner`, `tslot`, `threads`, `tmask`, `text`, `wait_addr`, `join_tid`, `req`; `WinUse.stacks`; `PROC_BLOCK`; `PROC_SYS_THREAD` bis `PROC_SYS_CORES` (43 bis 47); `proc_sys_thread`, `proc_sys_join`, `proc_req_in`, `proc_req_done`, `proc_stack_top`, `proc_in_stacks`, `proc_main_of`, `proc_group_busy`, `proc_mem_of` |
| `kernel/shell.tmxl` | `ps` je Programm |
| `lib/sys.tmxl` | `ThreadReq`, `sys_thread`, `sys_join`, `sys_wait`, `sys_wake`, `sys_cores` |
| `lib/thread.tmxl` | `lock_take`, `lock_give`, `thread_start`, `thread_join`, `Chan`, `chan_send`, `chan_recv`, `par_for` |
| `programs/par.tmxl` | das Testprogramm: `sum`, `count`, `spin` |

## Ein Fenster mit Threads

```
[base, base + low)                       Abbild und Heap
...                                      frei
[top - high - k*(G+S), ... + S)          Thread-Platz k: sein Stack, S = 256 KiB
[top - high - (k-1)*(G+S) - G, ... + G)  die Schutzseite über dem Stack von Platz k
[top - high, top)                        der eigene Stack des Programms
```

`G` ist 4 KiB, es gibt 64 Plätze, und der Heap bleibt unter allen
(`proc_sys_reserve` lässt 64 × (G + S) für sie frei). `proc_range_ok`
nimmt Abbild und Heap, den Stack des Programms und den Stack jedes
eingeblendeten Platzes an, nie eine Schutzseite; die eingeblendeten Plätze
sind Bits in `WinUse.stacks`. Der Stack eines neuen Threads hält die
Rücksprungadresse zu `proc_return_gate` bei `top - 16` und das Argument
bei `top - 8`, wie ein Aufruf sie hinterlässt, und sein `rsp` ist `top -
16`.

## Die Dienste

| Dienst | Argumente | Antwort |
| --- | --- | --- |
| 43 thread | `p` ein `ThreadReq` (Einsprung, Argument) | die Id des Threads; `SYS_FAIL`, wenn der Einsprung außerhalb des Codes liegt, keiner der 64 Plätze frei ist, kein Prozesseintrag frei ist oder der Stack keinen Speicher bekommt |
| 44 join | `b` die Id eines Threads | was sein Einsprung zurückgab, nach dem Warten; `SYS_FAIL` für eine Id, die kein Thread des Programms ist, oder den Aufrufer |
| 45 wait | `p` ein ausgerichtetes Wort, `b` ein Wert | sofort 1, wenn das Wort einen anderen Wert hält, sonst 0 nach einem Wecken |
| 46 wake | `p` das Wort, `b` wie viele | die geweckten Threads |
| 47 cores | – | `smp_online()` |

Die Dienste eines Threads benutzen `pr`, den Eintrag seines Programms
(`proc_main_of`), für alles außer `me.state`, `me.wake_at`,
`me.wait_addr`, `me.join_tid` und `me.req`. Jeder Dienst, der einen
Record liest, kopiert dessen `sizeof` mit `proc_req_in` nach `me.req`
(256 Bytes, geprüft in `proc_test`) und mit `proc_req_done` zurück,
solange das Programm ihn einblendet. `EV_*`-Ereignisse gehen an den
Eintrag des Programms; ein wartendes `sys_event` aus einem anderen Thread
ist `PROC_E_STATE`.

## Das Ende

- `proc_after`: Ein Thread, der zurückkehrte, endet allein (`proc_end` des
  Threads: `threads` und `tmask` des Programms sinken, Wartende in
  `PROC_BLOCK` mit seiner Id wachen auf). Ein Exit, ein Fehler, ein
  Bounds- oder ein Indexfehler eines Threads kopiert den Fehler in den
  Eintrag des Programms und beendet das Programm.
- `proc_end` eines Programms beendet jeden lebenden Thread davon, auf
  einem Kern über `kill_pending`.
- `proc_reap` gibt das Fenster eines Programms erst frei, wenn kein Thread
  davon lebt oder auf einem Kern sitzt (`proc_group_busy`), und
  `proc_take_slot` nimmt nie einen solchen Eintrag oder einen, den ein
  Kern hält.
- `proc_win_free` blendet die Thread-Stacks mit dem Rest aus.

## Tests

- `cargo test`: `thread_tests` (atomare Operationen laufen auf dem Host in
  beiden Modi, `locked`, die Fälle des Checkers).
- `kernel/tamxl/tests/check_test.tmxl` `test_threads`: dieselben 33 Fälle
  im Compiler in TamXL; `gen_test.tmxl` `test_thread_bytes`: die Bytes des
  Seeds für die atomaren Operationen in beiden Modi und für `locked`, und
  die Programme laufen.
- `kernel/tests/proc_test.tmxl` 46: drei Threads, die mit Yields unter
  einer Sperre zählen, ein Kanal, Joins und ihre Ergebnisse, `par_for`
  über zehn Indizes, ein abgelehnter Join eines Fremden und ein
  abstürzender Thread, der sein Programm mit jedem Thread beendet.
- `scripts/threads-test.ps1` auf `tamxos-next`: eine Summe über die Kerne,
  gegen einen Thread geprüft und schneller, 64 Threads, die unter einer
  Sperre bis 128000 zählen, ein Programm, das auf jedem Kern dreht, in
  `top` und `ps`, während die Shell antwortet, `kill` und der Speicher
  zurück.

## Hinweise aus späteren Runden

- Die Sprache in Kürze: `atomic.load`, `store`, `swap`, `add` und `cas`
  arbeiten auf 64-Bit-Wörtern. Der Kontext `worker` erreicht nur
  Statics, die `shared` sind (nur unter `&`, in jedem Kontext) oder
  `guarded by` einem geteilten `u64` (nur in `locked` davon, in jedem
  Kontext); die Worker-Sicherheit wird wie die Core-Sicherheit über
  dieselben Aufrufkanten ermittelt. `locked m do ... end` wird zu
  `lock_take(&m)`, dem Rumpf, `lock_give(&m)`, daher schreiben Programme,
  die es nutzen, `use "/lib/thread.tmxl"`. `shared`, `guarded`, `by` und
  `locked` sind nur an ihren Stellen Wörter, nie Schlüsselwörter.
  `CTX_LIFE` ist 6, da `CTX_WORKER` 5 ist.
- Ein Thread ist ein `Process`-Eintrag, dessen `owner` der Index seines
  Programms ist; der `owner` eines Programms ist `PROC_NONE`. `ps` zeigt
  ein Programm einmal mit `+N` für seine Threads.
- Host-Tests, die eine Prozesstabelle bauen, setzen `owner` auf
  `PROC_NONE` und machen `proc_thread_stack` und `proc_threads_max`
  klein.
