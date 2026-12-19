# M103 – Netzwerk-Dienste für Programme (1.25.0)

Programme nutzen TCP über IPv4 durch neun Dienste, mit eigenen Handles,
und zwei Prozesse auf einer Maschine reden über eine Schleife zur
eigenen Adresse miteinander (ADR 0154).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/netsys.tmxl` | die Sockets der Programme: `NetsysSock`, `netsys_socks`, die Dienste `netsys_sys_*`, `netsys_end`, `netsys_text`, die Haken `netsys_listen` bis `netsys_ip` |
| `kernel/proc.tmxl` | `PROC_SYS_NET_*` 64–72, `PROC_E_NO_NET`, `PROC_E_PORT`, `PROC_E_LIMIT`, `ProcNetInfo`, die Zweige in `proc_serve`, `netsys_end` in `proc_end` |
| `kernel/net/sock.tmxl` | `sock_reserved`, `sock_listen_prog`, `sock_unlisten_prog`, `sock_connect_prog`, `sock_abort`, `sock_info`, `sock_addr`, `sock_loop_wake` |
| `kernel/net/tcp.tmxl` | `TCP_MAX_LISTEN` 16, `tcp_listen_prog`, `TcpConn.prog`, `tcp_listen_new`, `tcp_listen_is_prog`, `tcp_unlisten_drop`, `tcp_prog_count`, `tcp_pending`, `tcp_connect_prog`, `TcpInfo`, `tcp_info` |
| `kernel/net/ip.tmxl` | die Schleife: `ip_build`, `ip_loop_put`, `ip_loop_poll`, `ip_stat_loop`, `ip_stat_loop_drop` |
| `kernel/net/link.tmxl` | `net_loop_wait` |
| `kernel/net/net.tmxl` | `ip_loop_poll` in `net_poll`, die Zeile `loop` von `net` |
| `kernel/virt/vmfwd.tmxl` | `vmfwd_reserved` fragt `sock_reserved` |
| `lib/sys.tmxl` | `SYS_NET_*`, `NET_*`, `SYS_E_NO_NET`, `SYS_E_PORT`, `SYS_E_LIMIT`, `NetInfo`, `sys_net_*`, `sys_ip_parse`, `sys_ip_text` |
| `programs/pingpong.tmxl` | das Beispiel und das Testprogramm |
| `docker/run-qemu.sh`, `docker/compose.yml`, `docker/instance-*.env` | TCP 7300 weitergeleitet, veröffentlicht als 7300, 7301 und 7302 |

## Die Dienste

`sys.call(n, p, b, c)`; jeder antwortet sofort.

| n | Name | p | b | c | Antwort | Fehler |
| --- | --- | --- | --- | --- | --- | --- |
| 64 | `LISTEN` | – | Port | – | das Handle des Horchers | `PORT`, `LIMIT` |
| 65 | `ACCEPT` | – | Horcher | – | das Handle einer Verbindung, 0, wenn keine wartet | `ARG`, `LIMIT` |
| 66 | `CONNECT` | – | Adresse `a<<24 \| b<<16 \| c<<8 \| d` | Port | das Handle, `NET_CONNECTING`, bis die Gegenseite antwortet | `ARG`, `NO_NET`, `LIMIT` |
| 67 | `SEND` | Daten | Länge, höchstens 65536 | Handle | die genommenen Bytes, 0, solange der Ring voll ist | `ARG` |
| 68 | `RECV` | Puffer | Platz, höchstens 65536 | Handle | die kopierten Bytes, 0, wenn keine warten | `ARG` |
| 69 | `CLOSE` | – | Handle | 0 geordnet, 1 sofort | 0 | `ARG` |
| 70 | `STATE` | – | Handle | – | `NET_CONNECTING` 1, `NET_OPEN` 2, `NET_PEER_CLOSED` 3, `NET_CLOSED` 4, `NET_LISTENING` 5 | `ARG` |
| 71 | `INFO` | `@NetInfo` | Handle | – | 0, mit Zustand, Ports, Adresse der Gegenseite, `readable`, `queued` | `ARG` |
| 72 | `ADDR` | – | – | – | die Adresse der Maschine, 0 ohne Karte oder Adresse | – |

Ein gescheiterter Aufruf antwortet `SYS_FAIL`, und `sys_errno` nennt
den Code: 14 `NO_NET` (keine Karte oder keine Adresse), 15 `PORT` (unter
1024, einer von TamXOs oder dort horcht schon jemand), 16 `LIMIT`, 100
`ARG` (ein Handle, das nicht dem Programm gehört, ein Horcher, wo eine
Verbindung gebraucht wird, die Adresse 0, 255.255.255.255 oder
224.0.0.0/4, Port 0 oder über 65535, eine Länge über 65536, ein Puffer
außerhalb des Programms).

TCP-Zustände werden so abgebildet: `SYN_SENT`, `SYN_RECEIVED` →
`NET_CONNECTING`; `ESTABLISHED` → `NET_OPEN`; `CLOSE_WAIT` →
`NET_PEER_CLOSED` (was die Gegenseite schickte, lässt sich noch lesen);
jeder andere Zustand und eine Verbindung, die weg ist → `NET_CLOSED`.

`SEND` und `RECV` kopieren durch `netsys_piece`, 4 KiB auf einmal
außerhalb der Domäne `net`, und halten beim ersten Stück, das nicht
ganz genommen oder gefüllt wird. `proc_serve` prüft vorher den Bereich
des Programms (`proc_range_read` für `SEND`, `proc_range_ok` für `RECV`
und `INFO`).

## Handles, Besitzer, Grenzen, Ports

- `netsys_socks` hat 16 Einträge: Prozess-ID des Besitzers, TCP-Handle,
  Adresse und Port der Gegenseite (beim Horcher sein Port), Generation,
  `used`, `listener`. Das Handle eines Programms ist `(slot + 1) | gen
  << 8`, nie 0; das Freigeben erhöht die Generation des Eintrags.
  Besitzer ist der Haupteintrag des Programms, seine Threads teilen also
  die Sockets.
- Nur der erste Kern berührt die Tabelle: `proc_serve`, `proc_end` und
  `net` der Shell.
- Ein Programm hält 4 Verbindungen und 2 Horcher (`NETSYS_CONNS`,
  `NETSYS_LISTENS`), alle Programme 4 Horcher (`NETSYS_LISTENS_ALL`).
  `ACCEPT` über die 4 Verbindungen eines Programms hinaus antwortet
  `LIMIT` und lässt die wartende Verbindung warten.
- Ein Programm horcht von 1024 bis 65535, nie auf den Ports von
  `sock_reserved` (22, 80, 443, 5900, 7) und nie, wo TamXOs, eine
  Weiterleitung in einen Gast oder ein anderes Programm horcht
  (`tcp_listen_new` antwortet `TCP_LISTEN_TAKEN`). Verbinden darf es zu
  jedem Port; 127.0.0.0/8 ist die eigene Adresse.
- `sock_addr` gibt Programmen die Adresse nur, solange eine Karte den
  Stack betreibt; eine Maschine ohne Karte antwortet also `NO_NET` und
  bei `ADDR` 0.

## Die Änderungen an TCP

- `TCP_MAX_LISTEN` 8 → 16, mit `tcp_listen_prog` neben
  `tcp_listen_ports`. `tcp_listen` bleibt für das System idempotent und
  markiert seine Ports als keine eines Programms; `tcp_listen_new` lehnt
  einen Port ab, der horcht.
- `TcpConn.prog` markiert die Verbindung eines Programms: gesetzt von
  `tcp_connect_prog` und von einem SYN an den Port eines Programms.
  `tcp_prog_count` zählt die belegten Plätze damit, wartende,
  schließende und `TIME_WAIT` mitgezählt.
- Ein SYN an den Port eines Programms bekommt RST|ACK
  (`tcp_drop_total` + 1), wenn der Port schon `TCP_PROG_BACKLOG` = 1
  wartende Verbindung hat (`tcp_pending`: nicht angenommen,
  `SYN_RECEIVED`, `ESTABLISHED` oder `CLOSE_WAIT`) oder die Programme
  `TCP_PROG_MAX` = 6 Plätze halten. `tcp_connect_prog` antwortet bei
  diesem Anteil `TCP_NONE`.
- `tcp_unlisten_drop` beendet das Horchen eines Programms und setzt die
  Verbindungen auf seinem Port zurück, die niemand angenommen hat.
- `TcpInfo` und `tcp_info`: Zustand, Ports, Adresse der Gegenseite,
  `readable` (`rx_tail − rx_head`) und `queued` (`tx_tail − tx_head`);
  false mit `TCP_CLOSED` für ein veraltetes Handle.

## Die Schleife

```
ip_send(dst = net_ip)            (net_ip != 0)
  ip_loop_put                    ip_build in ip_tx_buffer, Kopie in Platz tail % 32
                                 net_loop_wait <- 1, net_kick <- 1; voll: dropped + 1, false
net_pump -> net_poll
  die Rahmen der Karte
  ip_loop_poll(64)               Platz head nach ip_loop_rx, head + 1, ip_input
                                 was die Auslieferung einreiht, geht in derselben Runde mit
                                 leer: net_loop_wait <- 0, sonst bleibt net_kick 1
  tcp_echo_poll
sock_send, sock_recv, sock_close, sock_abort, sock_connect_prog, sock_unlisten_prog
  nach dem Verlassen von net: net_loop_wait gesetzt -> net_send_wake, ein freier Kern pumpt
```

- Eine Auslieferung innerhalb von `ip_send` liefe wieder durch
  `tcp_input` → `tcp_emit` und überschriebe `tcp_out_buf` und
  `ip_tx_buffer` des äußeren Aufrufs; die Warteschlange hält jede
  Auslieferung in der Pumpe.
- 32 Plätze zu 1500 Bytes. Eine volle Schlange verwirft das Paket wie
  einen verlorenen Rahmen; TCP schickt es erneut.
- `net` zeigt `loop <ausgeliefert> dropped <verworfen>`; ein ICMP-Echo
  an die eigene Adresse wird über die Schleife ebenfalls beantwortet.

## Das Ende eines Programms

`proc_end` ruft `netsys_end(p.pid)` nach `virt_streams_close`: Jeder
Horcher des Programms endet sofort samt der Verbindungen, die an ihm
warten (`sock_unlisten_prog`), jede Verbindung schließt geordnet
(`sock_close`: FIN, sobald der Sendering leer ist). Ihre TCP-Plätze
zählen zum Anteil der Programme, bis TCP sie freigibt.

## Die Shell

`net` (Hilfe: „network stack counters and programs' sockets“) endet mit
einer Zeile je Socket eines Programms:

```
loop 4761 dropped 0
...
program 30 pingpong listen 7300
program 39 pingpong 127.0.0.1:7300 open
program 30 pingpong 10.0.2.15:49160 open
```

Ein Horcher zeigt seinen Port, eine Verbindung Adresse und Port der
Gegenseite und `connecting`, `open`, `peer-closed` oder `closed`.

## pingpong

`start /programs/pingpong.tmxl serve <port> [seconds]` schickt bis zu
vier Klienten alles zurück; `ask <ip> <port> <count>` schickt Sätze zu
16 Bytes (Nummer und Zeit) nacheinander und loggt `pingpong: ok <count>
total <ms> median <ms> max <ms> mean <microseconds> us`; `hold <ip>
<port> <seconds>` hält eine Verbindung offen und loggt `closed by peer`,
wenn die andere Seite endet; `bulk <ip> <port> <KiB>` schickt einen
Block durch das Echo und prüft ihn. Es gibt den Kern ab, solange sich in
den letzten 20 ms etwas bewegt hat, und schläft sonst einen Tick, denn
50 leere Runden vergehen in weit unter einer Millisekunde, und ein Tick
Schlaf hielt jeden Umlauf um 10 ms auf. Programme sehen die Zeit in
Schritten von 10 ms, darunter sind `median` und `max` also 0 oder 10;
`mean` ist die Gesamtzeit geteilt durch die Zahl.

## Tests

- `ip_icmp_udp_test` 46–48: Ein Datagramm und ein Ping an die eigene
  Adresse erzeugen keinen Rahmen und warten in der Schlange; die Abfrage
  liefert sie und die Antwort auf den Ping in einer Runde aus; das 33.
  Paket ohne Abfrage wird verworfen und gezählt, die Abfrage nimmt die
  32 je Schub.
- `loop_test` (neu): eine Verbindung zur eigenen Adresse über die echten
  Haken (`net_tcp_output`, `net_tcp_input`), kein Rahmen auf der Karte;
  100 KiB in jede Richtung; die Warteschlange von eins; der Anteil von
  sechs Plätzen und ein SYN an den Port eines Programms an der Grenze;
  `tcp_unlisten_drop`; 64 KiB in jede Richtung, während auf jeder Seite
  jedes zehnte Segment verloren geht; das Schließen und `TIME_WAIT`.
- `tcp_test` 31–33: `tcp_listen_new` (`OK`, `TAKEN`, `FULL` bei 16),
  `tcp_listen` idempotent, `tcp_info`, das RST am Anteil und an der
  Warteschlange, `tcp_unlisten_drop`.
- `netsys_test` (neu): die Dienste über einem Modell der Sockets: Ports,
  Grenzen, Handles anderer und alter Generation, die Prüfungen von
  `CONNECT`, 100 KiB in Stücken in beide Richtungen, die Zustände,
  Schließen geordnet und sofort, das Ende eines Programms, die Zeilen von
  `net`.
- `proc_test` 470: ein Programm über die echten Dienste in einem
  Host-Test ohne Karte: Horcher, abgelehnte Ports, `NO_NET`, die Helfer
  für Adressen, und sein Ende schließt den Horcher, den es offen ließ.
- `shell_test` 16: die Zeile `loop` von `net`; `front_test` zählt die
  Deklarationen von `tcp.tmxl`. Mit dieser Runde brauchte `shell_test`
  16399 Symbole, mehr als die 16384 des Compilers in TamXL, und scheiterte
  auf TamXOs mit `too many symbols`; er tippt seine häufigsten Zeilen
  jetzt über String-Konstanten und einen Helfer und braucht 16315.
- `scripts/sockets-test.ps1`: auf einer Maschine serve, die abgelehnten
  Ports 22, 80, 1023, 5900 und ein zweites 7300, `ask` über 127.0.0.1
  und die eigene Adresse, `bulk` über die Schleife, ein Klient vom
  Entwicklungs-PC auf dem Programm-Port, drei `hold` und ein viertes
  abgelehnt, das Ende nach `kill`; mit `-Peer arm` `tamxos-next` ↔
  `tamxos-arm` über den Docker-Host, mit `-Peer <Adresse>` zwei echte
  Rechner.

## Gemessen

| | |
| --- | --- |
| `tamxos-next`, `ask` über 127.0.0.1, 200 Umläufe | 20 ms, rund 0,1 ms je Umlauf |
| `tamxos-next`, `bulk 1024` über die Schleife | 130 ms, 7,7 MiB/s |
| Entwicklungs-PC → `tamxos-next` auf 7301, 100 Sätze | Median 1,17 ms |
| Entwicklungs-PC → `tamxos-next`, 1 MiB durch das Echo in Stücken zu 16 KiB | 609 ms |
| `tamxos-next` → `tamxos-arm` über die Adresse des Docker-Hosts, `ask` 200 / `bulk 1024` | 110 ms (0,55 ms je Umlauf) / 250 ms |
| `tamxos-arm` → `tamxos-next` über die Adresse des Docker-Hosts, `ask` 200 / `bulk 1024` | 100 ms (0,5 ms je Umlauf) / 460 ms |
| der Lenovo, `ask` über 127.0.0.1 / seine eigene Adresse, 200 Umläufe | 20 ms / 30 ms |
| der Lenovo, `bulk 1024` über die Schleife | 370 ms, 2,7 MiB/s |
| Entwicklungs-PC → der Lenovo auf 7300, 100 Sätze / 1 MiB durch das Echo | Median 1,80 ms / 549 ms |
| `tamxos-next` → der Lenovo, `ask` 200 / `bulk 1024` | 50 ms (0,25 ms je Umlauf) / 100 ms |
| der Lenovo → der Pi, `ask` 200 / `bulk 1024` | 20 ms (0,1 ms je Umlauf) / 30 ms |
| der Pi → der Lenovo, `ask` 200 / `bulk 1024` | 30 ms (0,15 ms je Umlauf) / 170 ms |

## Grenzen

- Kein UDP, kein DNS, kein IPv6, kein TLS für Programme, kein Warten
  auf mehrere Handles.
- Höchstens 6 TCP-Plätze für alle Programme; eine Verbindung zu einem
  verschwundenen Rechner hält ihren Platz, bis ihre Wiederholungen
  aufgeben (rund 4 Minuten), außer das Programm bricht sie ab.
- Die Dienste laufen auf dem ersten Kern; ein Programm, das in einer
  engen Schleife abfragt, kostet den ersten Kern einen Dienstaufruf je
  Runde.
- Den Programm-Port eines Containers erreicht man von außen nur als
  7300, 7301 und 7302 auf dem Docker-Host.
