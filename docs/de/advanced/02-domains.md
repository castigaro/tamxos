*Deutsche Fassung von [docs/advanced/02-domains.md](../../advanced/02-domains.md); das englische Original ist maßgeblich.*

# Lektion 2 – Domains

**Ziel:** die Daten, die Threads teilen, in einer Domain halten, einem
Teil des Programms, den immer nur ein Thread zugleich ausführt; sie aus
Threads betreten, eine Domain eine andere in einer Ordnung betreten
lassen, die der Checker einhält, und die Meldungen des Checkers lesen,
wenn Code von außen in eine Domain greift.

Was Sie brauchen: [Lektion 1](01-threads.md) dieser Reihe – Threads,
Worker, `shared` und `locked`. Domains kamen mit dem Meilenstein M53 (ADR
0069): Der Seed `tamxlc` kennt sie, und auf TamXOs brauchen die Programme
einen Kernel aus den Quellen von M53.

## Von Sperren zu Domains

Lektion 1 schützte jedes Static mit einer eigenen Sperre: `count` war
`guarded by lock`, und jede Benutzung stand in `locked lock`. Für einen
Zähler geht das. Eine Bank mit vier Konten und einer Regel – kein Konto
unter null – braucht die Konten und die Prozeduren, die sie ändern,
beisammen, und Lektion 1 endete mit dem, was der Checker nicht sieht:
zwei Sperren, die in verschiedener Reihenfolge genommen werden.

Eine **Domain** fasst Statics *und* Prozeduren zusammen. Immer nur ein
Thread ist in ihr, ihr Code braucht also weder Sperre noch atomare
Operationen: Er liest und schreibt seine Statics wie ein Programm mit
einem Thread. Der Checker macht jeden Weg hinein ausdrücklich und hält
die Ordnung zwischen Domains ein.

```
-- Advanced 2: four threads move money between four accounts inside the domain bank; no account goes below zero and the money stays the same (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const MOVES: u64 = 1000

domain bank
static balance : [u64; 4] in bank

-- Moves n from account a to the next one, when a has enough.
proc transfer(a: u64, n: u64) in bank
    from = a % 4
    to = (a + 1) % 4
    if balance[from] >= n then
        balance[from] <- balance[from] - n
        balance[to] <- balance[to] + n
    end
end

proc money() -> u64 in bank
    return balance[0] + balance[1] + balance[2] + balance[3]
end

-- One mover's work; every move enters the bank on its own.
proc moves_of(t: u64) -> u64 in any
    for k in 0 .. MOVES do
        enter bank do
            transfer(t + k, 1 + k % 7)
        end
    end
    return t
end

proc mover(t: u64) -> u64 in worker
    return moves_of(t)
end

static ids : [u64; THREADS]

proc kmain(u: u64) -> u64 in boot
    enter bank do
        for i in 0 .. 4 do balance[i] <- 100 end
    end
    for t in 0 .. THREADS do ids[t] <- thread_start(mover, t) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else moves_of(t) end
    end
    var total: u64 = 0
    enter bank do
        total <- money()
    end
    return total
end
```

- `domain bank` deklariert die Domain. `static balance : [u64; 4] in
  bank` legt die Konten hinein, `proc transfer(...) in bank` die
  Prozedur, die sie ändert.
- `enter bank do … end` führt seinen Rumpf in der Bank aus. Innen
  behandelt der Checker den Code als den der Bank: `transfer` und `money`
  dürfen aufgerufen, `balance` gelesen und geschrieben werden. Ein anderer
  Thread, der `enter bank` erreicht, wartet, bis der erste draußen ist.
- Werte kommen über Lokale des umgebenden Codes heraus: `total` ist vor
  dem `enter` deklariert und wird darin gesetzt.
- Jede Überweisung betritt die Bank für sich, sodass sich die vier
  Threads Zug um Zug abwechseln. In welcher Reihenfolge auch immer, kein
  Konto fällt unter null, und die 400, die da waren, bleiben da.
- `enter` besteht aus zwei Aufrufen, `domain_enter` und `domain_leave`
  aus `lib/thread.tmxl`, derselben Sperre, die `locked` benutzt; ein
  Programm mit Domains `use`t diese Datei.

Starten Sie es auf TamXOs wie in Lektion 1:

```
tamxos:/# start adv/02-bank.tmxl
checked: 70 procedures, 19 statics, text 10102 bytes, 0 trust casts
started 1 02-bank
tamxos:/# ps
  ID USER     STATE    CPU    MEM  NAME
   1 tam      done 400   0%     0K 02-bank  cpu1
```

## Was draußen bleibt

Der Checker lehnt jeden Weg in die Domain außer `enter` ab:

| Änderung an `02-bank.tmxl` | Meldung |
| --- | --- |
| `return total + balance[0]` am Ende von `kmain` | `02-bank.tmxl:52: static 'balance' is in domain bank and can only be used there; enter bank first` |
| `transfer(t, 1)` als erste Zeile von `mover` | `02-bank.tmxl:35: cannot call 'transfer' (context bank) from context worker` |
| `return t` im `enter` von `moves_of` | `return cannot leave enter bank; the domain would stay taken` |
| `enter bank` in `transfer` | `domain bank is entered already here` |

Auch `break` und `continue` können ein `enter` nicht verlassen. Umgekehrt
gilt es ebenso: Der Code der Bank erreicht kein gewöhnliches Static des
Programms. `ids` gehört `kmain`; in `transfer` hieße es „static 'ids' is
not in domain bank and cannot be used there“. Nur ein Static, das nichts
verändert – eine Tabelle oder ein Name, bei der Deklaration festgelegt –,
wird überall gelesen: Es ist eingefroren, und kein Thread kann es sich
ändern sehen.

## Helfer

Eine `any`-Prozedur kann einer Domain dienen, wenn sie nichts anderes
erreicht. Der Checker rechnet für jede `any`-Prozedur aus, was sie
erreicht – die Domains, deren Statics sie benutzt, und die gewöhnlichen
Statics des Programms –, und prüft jeden Aufruf gegen die Stelle, von
der er kommt:

```
proc fee(n: u64) -> u64 in any       -- reaches nothing: fine in bank
    return n / 10
end

static fees : u64
proc counted_fee(n: u64) -> u64 in any
    fees <- fees + 1                 -- reaches a plain static
    return n / 10
end
```

`transfer` darf `fee` aufrufen. Ein Aufruf von `counted_fee` aus
`transfer` ergibt „cannot call 'counted_fee' (context any) from domain
bank: it uses the static 'fees'“; legen Sie `fees` stattdessen in die
Bank (`static fees : u64 in bank`), dann gehört `counted_fee` zu den
Helfern der Bank. Eine `any`-Prozedur, die die Statics der Bank benutzt,
darf ihrerseits nur in der Bank aufgerufen werden.

Auch `moves_of` ist eine `any`-Prozedur, und sie *betritt* die Bank. Code
in einem `enter` gehört der Domain, die ihre Sperre auf einen Thread
zugleich beschränkt; `moves_of` bleibt also worker-sicher, und der Worker
darf sie aufrufen.

## Zwei Domains in Ordnung

Ein Programm kann mehrere Domains haben, bis zu 63. Wenn der Code der
einen eine andere betritt, kommt es auf die Reihenfolge an: Ein Thread in
`bank`, der auf `ledger` wartet, während ein anderer in `ledger` auf
`bank` wartet, würde ewig warten. Also sagt jede Domain mit `after`,
welche Domains ihr Code betreten darf, und der Checker lehnt den Rest ab:

```
-- Advanced 2: the bank notes every move in the domain ledger, which it may enter since it comes after it; the ledger counts as many moves as the bank made (result: 400).
use "/lib/thread.tmxl"

const THREADS: u64 = 4
const MOVES: u64 = 500

domain ledger
domain bank after ledger
static balance : [u64; 4] in bank
static made : u64 in bank
static noted : u64 in ledger

proc note(from: u64, n: u64) in ledger
    noted <- noted + 1
end

proc transfer(a: u64, n: u64) in bank
    from = a % 4
    to = (a + 1) % 4
    if balance[from] >= n then
        balance[from] <- balance[from] - n
        balance[to] <- balance[to] + n
        made <- made + 1
        enter ledger do
            note(from, n)
        end
    end
end

proc money() -> u64 in bank
    return balance[0] + balance[1] + balance[2] + balance[3]
end

proc moves_of(t: u64) -> u64 in any
    for k in 0 .. MOVES do
        enter bank do
            transfer(t * 3 + k, 1 + k % 9)
        end
    end
    return t
end

proc mover(t: u64) -> u64 in worker
    return moves_of(t)
end

static ids : [u64; THREADS]

proc kmain(u: u64) -> u64 in boot
    enter bank do
        for i in 0 .. 4 do balance[i] <- 100 end
    end
    for t in 0 .. THREADS do ids[t] <- thread_start(mover, t) end
    for t in 0 .. THREADS do
        if ids[t] != 0 then thread_join(ids[t]) else moves_of(t) end
    end
    var total: u64 = 0
    var bank_made: u64 = 0
    enter bank do
        total <- money()
        bank_made <- made
    end
    var ledger_noted: u64 = 0
    enter ledger do
        ledger_noted <- noted
    end
    if bank_made != ledger_noted then return 0 end
    return total
end
```

- `domain bank after ledger` lässt den Code der Bank das Kassenbuch
  betreten, nie umgekehrt. In `transfer` hält der Thread die Bank und
  betritt das Kassenbuch für einen Eintrag.
- In `kmain` steht jedes `enter` für sich: Es betritt die Bank, kommt
  heraus und betritt dann das Kassenbuch.
- Wie viele Überweisungen gelingen, hängt von der Reihenfolge der Threads
  ab; dass das Kassenbuch jede davon festhielt, nicht. Das Programm gibt
  das Geld zurück, wenn die Zählungen übereinstimmen, und 0, wenn nicht.

Die Ordnung wird dort geprüft, wo sie schiefginge:

| Änderung an `02-ledger.tmxl` | Meldung |
| --- | --- |
| `domain ledger after bank` und `domain bank` | `02-ledger.tmxl:24: domain bank cannot enter ledger, which does not come before it (domain bank after ledger)` |
| `domain ledger after bank`, `bank after ledger` bleibt | `02-ledger.tmxl:7: the order of the domains has a cycle through 'ledger'` |
| `domain bank after vault` | `unknown domain 'vault' after after` |

`after` schließt sich über sich selbst: `domain c after b` mit `domain b
after a` lässt `c` auch `a` betreten. Eine `any`-Prozedur, die eine
Domain betritt, trägt das an ihre Aufrufer weiter, sodass die Ordnung
auch über Helfer gilt.

## Domains, Sperren und atomare Operationen

| | atomare Operationen | `locked` | Domain |
| --- | --- | --- | --- |
| schützt | ein Wort | die Statics, die `guarded by` eine Sperre sind | die Statics *und* Prozeduren `in` ihr |
| der Checker sieht | jede Benutzung über `&` | jede Benutzung außerhalb von `locked` | jede Benutzung und jeden Aufruf außerhalb von `enter`, die Ordnung zwischen Domains |
| kostet | einen Befehl | eine Sperre je `locked` | eine Sperre je `enter` |
| am besten für | Zähler | wenige Statics | einen Teil des Programms mit seinen Regeln |

Alle drei lassen sich mischen: Der Code einer Domain darf geteilte
Statics über atomare Operationen und bewachte in `locked` benutzen.

## Im Kernel

Mit Domains zieht TamXOs selbst auf alle Kerne. Seit M53 ist der Compiler
des Kernels die Domain `compile`: Seine Tabellen, seine Arenen und seine
Prozeduren sind in ihr, und die Shell erreicht ihn nur über `enter
compile`. Deshalb kann ein `build` auf einem eigenen Kern laufen, während
der erste Kern weiter Netz und Desktop bedient – `cores` zeigt diesen
Kern dann als `job`. Dateisystem, Netz und Desktop folgten als `fs`
(M53b), `net` (M53c) und `desk` (M53d): Die Dateiaufrufe eines Programms
laufen auf seinem eigenen Kern in `fs`, jeder Kern pumpt das Netz, und
ein Programm auf einem Kern zeichnet sein Fenster dort.

## Was der Checker nicht sieht

- **Daten hinter einem Zeiger.** Ein Zeiger, der in eine Domain gereicht
  wird, erreicht ungeprüft, worauf er zeigt, wie in Lektion 1.
- **Zeit darin.** Immer nur ein Thread ist in einer Domain; die anderen
  warten. Halten Sie `enter`-Blöcke kurz – eine Überweisung, nicht eine
  ganze Schleife –, sonst laufen die Threads nacheinander.
- **Fehler** beenden das Programm wie in Lektion 1, mit jedem Thread;
  eine Domain braucht kein Aufräumen.

## Zum Ausprobieren

- Ziehen Sie die `for`-Schleife von `moves_of` in das `enter`: Das
  Ergebnis bleibt 400, aber die Threads warten jetzt tausend
  Überweisungen lang aufeinander.
- Setzen Sie `sys_print("bank\n")` in `transfer`: Dienste bleiben in
  einer Domain benutzbar.
- Deklarieren Sie in `02-ledger.tmxl` `domain audit after bank` und lassen
  Sie `kmain` `audit` betreten und darin `bank`: `audit` darf die Bank
  betreten und über `after` auch das Kassenbuch.
- Führen Sie die Beispiele auf der Entwicklermaschine mit `tamxlc run
  --restricted` aus: dieselben Ergebnisse, auf einem Thread.

## Übungen

1. Dieses Programm übersetzt nicht. Bringen Sie es mit einem `enter` zum
   Übersetzen, ohne zu ändern, was es zählt. Erwartetes Ergebnis: 400.

   ```
   use "/lib/thread.tmxl"

   const THREADS: u64 = 4
   const TIMES: u64 = 100

   domain scores
   static points : u64 in scores
   static ids : [u64; THREADS]

   proc add(n: u64) -> u64 in any
       for k in 0 .. n do
           points <- points + 1
       end
       return n
   end

   proc player(n: u64) -> u64 in worker
       return add(n)
   end

   proc kmain(u: u64) -> u64 in boot
       for t in 0 .. THREADS do ids[t] <- thread_start(player, TIMES) end
       for t in 0 .. THREADS do
           if ids[t] != 0 then thread_join(ids[t]) else add(TIMES) end
       end
       var got: u64 = 0
       enter scores do
           got <- points
       end
       return got
   end
   ```

2. Legen Sie acht Regale mit je 50 Teilen in eine Domain `stock`. Vier
   Threads versuchen je 150-mal, ein Teil aus Regal `(t + 3k) % 8` zu
   nehmen, wenn es eines hat, und die Domain zählt, was genommen wurde.
   Geben Sie zurück, was genommen wurde plus was übrig ist. Erwartetes
   Ergebnis: 400.
3. Ein Laden hat die Domains `stock` (1000 Teile) und `orders`. Eine
   Bestellung von zwei Teilen betritt `orders` und von dort `stock`, um
   die Teile zu nehmen; drei Threads geben je 20 Bestellungen auf.
   Deklarieren Sie die Domains so, dass das übersetzt, und geben Sie die
   bestellten Teile zurück. Erwartetes Ergebnis: 120.

Lösungen: [Anhang](appendix-solutions.md#lektion-2).

Siehe auch: [declarations.md](../language/declarations.md#domain) ·
[statements.md](../language/statements.md#enter) ·
[types.md](../language/types.md#domains) · `lib/thread.tmxl` ·
`docs/decisions/0069-domains.md` · `docs/kernel/m53-design.md`
