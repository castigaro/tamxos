*Deutsche Fassung von [docs/advanced/01-threads.md](../../advanced/01-threads.md); das englische Original ist maßgeblich.*

# Lektion 1 – Threads

**Ziel:** ein Programm alle Kerne nutzen lassen: Threads starten und auf
sie warten, Daten zwischen ihnen so teilen, wie es der Checker annimmt,
Daten mit einer Sperre schützen, eine Schleife mit `par_for` verteilen
und Werte durch einen Kanal reichen – und die Meldungen des Checkers
lesen, wenn ein Thread in ein Wettrennen gerät.

Was Sie aus dem Kurs brauchen: Prozeduren und ihre Kontexte (Lektion 3),
Zeiger und `&` (Lektion 6), Arrays (Lektion 7), Prozedurwerte (Lektion
9) und Programme, die mit `start` laufen (Lektion 17). Threads kamen mit
dem Meilenstein M51 (ADR 0066): Der Seed `tamxlc` kennt die Sprache, und
auf TamXOs brauchen die Programme einen Kernel aus den Quellen von M51.

## Ein Programm, viele Kerne

Ein mit `start` gestartetes Programm läuft immer nur auf einem Kern,
auch auf einer Maschine mit vier. Ein Thread ist ein zweiter
Ausführungsstrang im selben Programm: Er teilt Code, Statics und Heap
des Programms, hat aber einen eigenen Stack. Der Kernel führt die
Threads eines Programms auf allen Kernen gleichzeitig aus. Ein Programm
kann bis zu 64 Threads haben.

Threads kommen aus `lib/thread.tmxl`, das selbst `lib/sys.tmxl` benutzt:

```
-- Advanced 1: a sum of squares in two halves, the upper one on a thread of its own and the lower one on the first thread (result: 332833500).
use "/lib/thread.tmxl"

const N: u64 = 1000

-- The squares from lo up to hi, without hi.
proc squares(lo: u64, hi: u64) -> u64 in any
    var s: u64 = 0
    for i in lo .. hi do s <- s + i * i end
    return s
end

-- The entry of the second thread: the upper half.
proc upper(half: u64) -> u64 in worker
    return squares(half, N)
end

proc kmain(u: u64) -> u64 in boot
    half = N / 2
    id = thread_start(upper, half)
    low = squares(0, half)
    var high: u64 = 0
    if id != 0 then
        high <- thread_join(id)
        sys_print("halves: on two threads\n")
    else
        high <- squares(half, N)     -- no thread: the first one does both
    end
    return low + high
end
```

- Ein Thread beginnt in einer Prozedur des Kontexts `worker`, die ein
  `u64` nimmt und eines zurückgibt. `thread_start(upper, half)` führt
  `upper(half)` auf einem eigenen Thread aus und gibt sofort dessen Id,
  während der erste Thread mit der unteren Hälfte weitermacht.
- `thread_join(id)` wartet, bis der Thread geendet hat, und gibt, was
  sein Einsprung zurückgab.
- `thread_start` gibt 0, wenn kein Thread starten konnte. Unter `tamxlc
  run` auf dem Entwicklungsrechner antwortet jeder Dienst mit 0, dort
  nimmt das Programm also den `else`-Zweig und rechnet beide Hälften
  selbst. Das Ergebnis ist überall dasselbe, wie es sein soll: Threads
  ändern, wie schnell, nie was.

Laden Sie die Datei hoch wie im [README des Kurses](../course/README.md#die-beispiele-ausführen)
und starten Sie sie:

```
tamxos:/# start adv/01-halves.tmxl
checked: 66 procedures, 16 statics, text 8764 bytes, 0 trust casts
started 1 01-halves
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   1 tam      done 332833500  0%     0K 01-halves  cpu1
tamxos:/# log 1
halves: on two threads
```

`ps` zeigt ein Programm einmal, wie viele Threads es auch hat. Solange
Threads laufen, sagt der Name, wie viele es neben dem ersten sind:
`01-halves +1`.

## Der Kontext worker

`worker` ist ein Kontext wie `boot`, `thread` oder `any`, und der
Checker hält eine Worker-Prozedur an eigene Regeln:

- Nur ein Thread startet sie, und nur Worker rufen sie: `kmain` kann
  `upper` nicht rufen.

  ```
  error: 01-halves.tmxl:21: cannot call 'upper' (context worker) from context boot
  ```

- Sie darf `any`-Prozeduren nur rufen, wenn sie *worker-sicher* sind:
  Sie berühren kein Static, um das Threads wetteifern könnten, und rufen
  selbst nur worker-sichere Prozeduren. Der Checker ermittelt das für
  jede `any`-Prozedur. Geben Sie `squares` einen statischen Zähler
  `calls <- calls + 1`, und der Aufruf aus `upper` scheitert mit dem
  Grund:

  ```
  error: 01-halves.tmxl:17: cannot call 'squares' (context any) from context worker: it uses the static 'calls'
  ```

Darum steckt die Arbeit in `squares`, einer `any`-Prozedur, und der
Worker ist nur ein dünner Einsprung darum: Der erste Thread ruft dieselbe
Prozedur ohne Thread, wenn keiner starten konnte. Dienste wie
`sys_print` und `sys_sleep` sind worker-sicher; ein Worker darf ausgeben
und schlafen.

## Geteilte Statics und atomare Operationen

Threads, die gleichzeitig dasselbe Wort schreiben, verlieren
Änderungen: Beide lesen 5, beide schreiben 6. TamXL lässt das nicht
übersetzen. Ein Static, das Threads teilen, wird als `shared`
gekennzeichnet und dann nur über seine Adresse benutzt, mit den atomaren
Operationen:

| Operation | Tut |
| --- | --- |
| `atomic.load(&x)` | liest `x` |
| `atomic.store(&x, v)` | schreibt `v` |
| `atomic.swap(&x, v)` | schreibt `v`, gibt den alten Wert |
| `atomic.add(&x, v)` | addiert `v`, gibt den alten Wert |
| `atomic.cas(&x, old, new)` | schreibt `new` nur, wenn `x` `old` hält; `true`, wenn ja |

Jede geschieht als ein Schritt auf allen Kernen: Kein Thread sieht die
Hälfte davon. Sie arbeiten auf 64-Bit-Ganzzahlen hinter einem `@T` oder
`frame@T`.

```
-- Advanced 1: eight chunks of a sum spread over the cores by par_for, each added to a shared total with atomic.add (result: 170346800).
use "/lib/thread.tmxl"

const CHUNKS: u64 = 8
const SIZE: u64 = 100

static total : u64 shared

-- Adds the squares of chunk i to the total.
proc add_chunk(i: u64) in any
    var s: u64 = 0
    for k in i * SIZE .. i * SIZE + SIZE do s <- s + k * k end
    atomic.add(&total, s)
end

proc chunk(i: u64) in worker
    add_chunk(i)
end

proc kmain(u: u64) -> u64 in boot
    atomic.store(&total, 0)
    if par_for(CHUNKS, chunk) then
        sys_print("total: on ")
        sys_print_dec(sys_cores())
        sys_print(" cores\n")
    else
        for i in 0 .. CHUNKS do add_chunk(i) end
    end
    return atomic.load(&total)
end
```

`par_for(n, f)` führt `f(i)` für jedes `i` von 0 bis `n - 1` aus, auf so
vielen Threads, wie die Maschine Kerne hat (`sys_cores()`), und kehrt
zurück, wenn alle fertig sind; `false`, wenn kein Thread startete. Jeder
Thread nimmt sich den nächsten Index, bis keiner mehr übrig ist. Das `f`
von `par_for` nimmt einen Index und gibt nichts zurück.

Der Checker hält die Kennzeichen in jedem Kontext ein, nicht nur in
Workern – auch der erste Thread läuft neben seinen Threads:

- `total <- total + s` statt `atomic.add`:

  ```
  error: 01-total.tmxl:13: shared static 'total' is used only through its address, as in atomic.add(&total, 1)
  ```

- `static total : u64` ohne `shared`: `add_chunk` ist nicht mehr
  worker-sicher, und der Aufruf aus `chunk` scheitert mit `it uses the
  static 'total'`.

Ein geteiltes Static kann kein Zeiger sein; teilen Sie stattdessen, worauf
er zeigt. `atomic.add` auf einem Wort ist der schnellste Weg, einen Zähler
zu teilen; alles, was größer als ein Wort ist, braucht eine Sperre.

## Sperren

Eine Sperre ist ein geteiltes `u64`. Ein Static, das `guarded by` die
Sperre gekennzeichnet ist, darf nur innerhalb von `locked` dieser Sperre
benutzt werden, wo immer nur ein Thread die Sperre hält:

```
-- Advanced 1: four threads count to 1000 each under one lock; the first thread counts for those that did not start (result: 4000).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const TIMES: u64 = 1000

static lock : u64 shared
static count : u64 guarded by lock
static ids : [u64; THREADS]

proc count_up(n: u64) -> u64 in any
    for k in 0 .. n do
        locked lock do
            count <- count + 1
        end
    end
    return n
end

proc counter(n: u64) -> u64 in worker
    return count_up(n)
end

proc kmain(u: u64) -> u64 in boot
    for t in 0 .. THREADS do
        ids[t] <- thread_start(counter, TIMES)
    end
    for t in 0 .. THREADS do
        if ids[t] != 0 then
            thread_join(ids[t])
        else
            count_up(TIMES)
        end
    end
    var got: u64 = 0
    locked lock do got <- count end
    return got
end
```

- `locked lock do … end` nimmt die Sperre, führt den Rumpf aus und gibt
  die Sperre zurück. Innen ist `count` ein gewöhnliches Static: lesen,
  schreiben, so oft Sie wollen. Ein anderer Thread, der `locked lock`
  erreicht, wartet.
- `ids` ist weder geteilt noch geschützt. Nur `kmain` benutzt es, und der
  Checker sieht, dass kein Worker es erreicht.
- `locked` besteht aus zwei Aufrufen, `lock_take(&lock)` und
  `lock_give(&lock)` aus `lib/thread.tmxl`, also muss ein Programm, das es
  benutzt, diese Datei mit `use` einbinden. Eine freie Sperre kostet eine
  atomare Operation; nur ein Thread, der warten muss, ruft den Kernel,
  der ihn schlafen lässt.

Der Checker hält die Sperre ehrlich:

| Code | Meldung |
| --- | --- |
| `got <- count` außerhalb von `locked` | `static 'count' is guarded by 'lock' and can only be used inside locked lock` |
| `return n` innerhalb von `locked` | `return cannot leave locked lock; the lock would stay taken` |
| `locked lock` innerhalb von `locked lock` | `lock 'lock' is already held here` |

Auch `break` und `continue` können `locked` nicht verlassen. `shared`,
`guarded`, `by` und `locked` sind nur an diesen Stellen Wörter der
Sprache; als Namen bleiben sie nutzbar.

## Kanäle

Ein Kanal reicht Wörter in ihrer Reihenfolge von einem Thread zum
anderen. `Chan` hält bis zu 64 Wörter hinter einer eigenen Sperre;
`chan_send` wartet, solange er voll ist, `chan_recv`, solange er leer
ist:

```
-- Advanced 1: a thread sends the numbers 1 to 100 through a channel and a 0 at the end, the first thread adds up what arrives (result: 5050).
use "/lib/thread.tmxl"

const LAST: u64 = 100

static pipe : Chan shared

proc producer(last: u64) -> u64 in worker
    for v in 1 .. last + 1 do chan_send(&pipe, v) end
    chan_send(&pipe, 0)
    return last
end

proc kmain(u: u64) -> u64 in boot
    id = thread_start(producer, LAST)
    var sum: u64 = 0
    if id == 0 then
        for v in 1 .. LAST + 1 do sum <- sum + v end     -- no thread, no channel
        return sum
    end
    loop
        v = chan_recv(&pipe)
        if v == 0 then break end
        sum <- sum + v
    end
    thread_join(id)
    return sum
end
```

Der Kanal ist ein geteilter Record, benutzt über `&pipe`. Die 0 am Ende
sagt dem Empfänger, dass nichts mehr kommt. Ohne Thread kann das Programm
den Kanal nicht benutzen: Ein Senden in einen vollen Kanal würde auf
einen Empfänger warten, der nie kommt, also addiert es die Zahlen
selbst.

## Wenn ein Thread scheitert

- Ein Thread, der zurückkehrt, endet allein; sein Ergebnis wartet auf
  `thread_join`.
- Ein Thread mit einem Fehler – eine Division durch null, ein
  Seitenfehler, ein Index außerhalb des Bereichs – beendet das ganze
  Programm mit jedem Thread. `ps` zeigt den Zustand des Programms,
  `fault`, und `log` die Fehlerzeile aus Lektion 15 des Kurses.
- `kill <id>` beendet ein Programm mit all seinen Threads; die Id eines
  seiner Threads geht auch.
- Ein Programm, das aus `kmain` zurückkehrt, beendet seine Threads mit.
  Warten Sie mit `thread_join` auf Ihre Threads, bevor Sie zurückkehren.

## Was der Checker nicht sieht

Die Kennzeichen erfassen Statics über ihren Namen. Zwei Dinge bleiben
Ihre Aufgabe:

- **Daten hinter einem Zeiger.** Ein Worker, der durch ein ihm gereichtes
  `@u64` schreibt, wird nicht geprüft; zwei Threads, die so dasselbe Wort
  schreiben, geraten weiter ins Wettrennen. Geben Sie jedem Thread seinen
  eigenen Teil, oder schützen Sie die Daten mit einer Sperre, die Sie
  immer nehmen.
- **Die Reihenfolge der Sperren.** Ein Thread, der Sperre `a` hält und auf
  `b` wartet, während ein anderer `b` hält und auf `a` wartet, wartet für
  immer. Nehmen Sie Sperren immer in derselben Reihenfolge, oder immer nur
  eine.

## Zum Ausprobieren

- Setzen Sie `sys_sleep(3000)` in `upper` und starten Sie
  `01-halves.tmxl`; `ps` zeigt `01-halves +1` im Zustand `wait`, während
  der erste Thread wartet.
- Teilen Sie in `upper` durch eine Variable, die 0 ist: `ps` zeigt
  `fault` und `log` die Zeile `fault: #DE at …`. Der erste Thread endete
  mit.
- Setzen Sie `CHUNKS` in `01-total.tmxl` auf 64: mehr Stücke als Kerne,
  trotzdem dieselbe Summe – `par_for` verteilt Indizes, bis keiner mehr
  übrig ist.
- Führen Sie die Beispiele mit `tamxlc run --restricted` auf dem
  Entwicklungsrechner aus: dieselben Ergebnisse, auf einem Thread.

## Übungen

1. Dieses Programm lässt sich nicht übersetzen. Bringen Sie es mit
   `shared` und einer atomaren Operation zum Übersetzen, ohne zu ändern,
   was es zählt. Erwartetes Ergebnis: 400.

   ```
   use "/lib/thread.tmxl"

   const THREADS: u64 = 4
   const HITS: u64 = 100

   static hits : u64
   static ids : [u64; THREADS]

   proc hit(n: u64) -> u64 in any
       for k in 0 .. n do hits <- hits + 1 end
       return n
   end

   proc hitter(n: u64) -> u64 in worker
       return hit(n)
   end

   proc kmain(u: u64) -> u64 in boot
       for t in 0 .. THREADS do ids[t] <- thread_start(hitter, HITS) end
       for t in 0 .. THREADS do
           if ids[t] != 0 then thread_join(ids[t]) else hit(HITS) end
       end
       return hits
   end
   ```

2. Zählen Sie die Primzahlen unter 10000 mit `par_for`, in 20 Stücken zu
   500 Zahlen, wobei jedes Stück seine Anzahl zu einer geteilten Summe
   addiert. Ohne Threads zählt der erste Thread die Stücke selbst.
   Erwartetes Ergebnis: 1229.
3. Starten Sie zwei Threads, die die ungeraden und die geraden Zahlen
   von 1 bis 100 durch einen Kanal senden, jeder gefolgt von einer 0. Der
   erste Thread addiert, was ankommt, bis er beide Nullen gesehen hat.
   Erwartetes Ergebnis: 5050.

Lösungen: [Anhang](appendix-solutions.md#lektion-1).

Siehe auch: [declarations.md](../language/declarations.md) ·
[statements.md](../language/statements.md) ·
[intrinsics.md](../language/intrinsics.md) · `lib/thread.tmxl` ·
`docs/decisions/0066-threads.md` · `docs/kernel/m51-design.md`
