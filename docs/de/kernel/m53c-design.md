# M53c – Das Netz

ADR 0071 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.32.0. M53c ist die dritte von vier Runden von „der Kernel auf allen
Kernen“: Nach dem Compiler (M53) und dem Dateisystem (M53b) werden der
Netzwerkstack, seine Karten und TLS die Domain `net`, die jeder Kern
pumpt. Der Desktop und seine Eingabe (M53d) folgen.

## Die Domain

```
domain net after mem, rand          die Karten, der Stack, TLS
```

| Datei | In `net` |
| --- | --- |
| `kernel/net/virtio_net.tmxl`, `e1000.tmxl`, `igb.tmxl`, `rtl8169.tmxl`, `nic.tmxl` | die Treiber nach ihrem PCI-Teil; `nic_take`, `nic_announce`, `nic_ack` |
| `kernel/net/link.tmxl`, `eth.tmxl`, `arp.tmxl`, `ip.tmxl`, `icmp.tmxl`, `udp.tmxl`, `tcp.tmxl`, `dhcp.tmxl`, `config.tmxl` | der Stack; `net_klog`, `net_ticks`, `net_map_none` |
| `kernel/net/tls.tmxl`, `tlssock.tmxl` | TLS 1.3 und die TLS-Sockets |
| `kernel/net/net.tmxl` | `net_start`, `net_pump`, die Selbsttests, `NetText` und der Text von `net`, `netloss` und den Bootzeilen |

Außerhalb der Domain: `kernel/net/sock.tmxl` (die Socket-Aufrufe),
`kernel/netcore.tmxl` (wer pumpt), `kernel/net/remote.tmxl` (der
Web-Desktop), `kernel/ssh/` (SSH), `kernel/access.tmxl`. Der Hostname in
`config.tmxl` bleibt unter seiner eigenen Sperre.

## Der Boot

```
kmain (boot)                         in net
  Proben: PCI-Befehl (und ASPM)       e1000_start, igb_start, rtl_start, virtio_net_start
  e1000_map, igb_map, rtl_map <- pci_map_uncached (trust)
  nic_init                            nic_take(kind) -> Gerät
  nic_msi(Gerät) auf dem ersten Kern  nic_announce(kind, msi)
  net_init                            net_start: Hooks, Port 7, DHCP beim Boot
  tls_keys_init, kernel_tls_to_net    tlssock_keys(cert, key)
  smp_init: net_irq_wake, net_send_wake
  Selbsttests                         nic_selftest, net_link_test, net_icmp_test, tcp_selftest, net_print
```

## Wer pumpt

```
erster Kern, Hauptschleife          ein Kern
  net_pump_first: jede Runde          core_loop: bevor er einen Eintrag nimmt, und
    (übersprungen, solange eine         statt zu schlafen, solange net_kick gesetzt ist
    Pumpe läuft)                      core_run: nach jedem Slice
                                      core_trap: ein Wecken bei gesetztem net_kick
                                        beendet den Slice
Interrupt einer Karte (Vektor 48/49/43, erster Kern): net_irq
  net_kick <- 1, irq_wake
  net_wake_core: nur, während der erste Kern ein Programm ausführt:
    ein schlafender Kern  -> IPI 52, er pumpt
    sonst ein beschäftigter -> IPI 52, sein Slice endet, er pumpt, der Slice geht weiter
  (die Suche beginnt jedes Mal einen Kern weiter)
proc_poll, vor einem Slice des ersten Kerns: net_kick gesetzt -> net_wake_core
die Pumpe eines Kerns, die etwas bewegt hat  -> IPI 51 an den ersten Kern
```

- `net_due()`: `net_kick` ist gesetzt, oder `arch_ticks` weicht von
  `net_pump_tick` ab, dem Tick, an dem die Timer zuletzt liefen.
- `net_pumping` lässt eine Pumpe laufen; die anderen kehren sofort zurück.
- `cores` zählt die Pumpvorgänge, die Frames oder Records bewegt haben:
  `net N` auf jedem Prozessor.
- `sock_send` mit TLS-Daten weckt einen schlafenden Kern (`net_wake_idle`),
  der sie versiegelt.

## Die Pumpe

```
net_pump (in net):
  net_kick <- 0
  nic_ack()                  die Ursachen der Karte, damit ihr nächster Frame wieder unterbricht
  net_poll()                 jeder Frame im Ring durch eth_input; tcp_echo_poll
  einmal pro Tick            tcp_tick, dhcp_poll
  tlssock_pump()             jede TLS-Sitzung: TCP herein, Records zu Klartext,
                             Klartext zu Records, TCP hinaus, das Schließen
```

## Die Sockets

Ein Handle gehört einer TCP-Verbindung (`slot | gen << 8`) oder, mit
`TLSSOCK_FLAG`, einem TLS-Socket. `sock_accept`, `sock_accept_tls`,
`sock_recv`, `sock_send`, `sock_close`, `sock_state`, `sock_peer_closed`,
`sock_listen`, `sock_unlisten`, `sock_listening`, `sock_udp_echo`,
`sock_udp_echo_on`, `sock_tls_keys`, `sock_ip`, `sock_nic_name`,
`sock_status_text` und `sock_loss_text` betreten `net` je einmal.

## TLS-Sockets

| Feld | Was |
| --- | --- |
| `tin`, `tin_len` | Chiffretext von TCP, ein Record der größten Länge und der Anfang des nächsten |
| `plain`, `plain_pos`, `plain_len` | entschlüsselte Bytes, die der Besitzer noch nicht gelesen hat |
| `send`, `send_len` | Klartext, den der Besitzer gesendet hat und den die Pumpe versiegelt |
| `tout`, `tout_len` | Records für TCP |
| `closing`, `failed`, `done` | der Besitzer hat geschlossen; der Handshake oder ein Record ist gescheitert; close_notify oder der Alert steht an |

- `tlssock_close`: Der Rest von `send` wird versiegelt, close_notify folgt,
  dann schließt TCP; eine Sitzung, die ihren Handshake nie beendet hat,
  schließt sofort.
- `tlssock_state` ist `TCP_CLOSED`, sobald die Sitzung gescheitert ist,
  sodass der Web-Desktop seinen Betrachter gehen lässt, während der Alert
  noch hinausgeht.
- Eine Verbindung, die weg ist, gibt ihren Platz frei; das Handle des
  Besitzers ist von da an veraltet (`gen`).
- Sechs Plätze für vier Betrachter, da eine schließende Sitzung auf ihre
  letzten Records wartet.
- `tlssock_tcp_*` sind die TCP-Aufrufe der Sitzungen, die Host-Tests
  ersetzen.

## Gemessen auf tamxos-next

| | Leerlauf | jeder Kern führt `par spin 16` aus |
| --- | --- | --- |
| TCP-Echo, Median von 40 | 2,21 ms | 1,88 ms |
| 2 MiB durch das TCP-Echo | 21,1 MiB/s | 17,0 MiB/s |
| die Betrachterseite über HTTPS mit dem curl des Servers, Mittel von 10 | 21,8 ms | 31,0 ms |
| scp-Hin-und-Zurück von 4 MiB | 18,4 s | 17,8 s |
| Pumpvorgänge der Kerne, die etwas bewegt haben | – | 1499, auf allen dreien |

Vor M53c unter derselben Last: Das Echo antwortete in 3,1 ms gegen 2,6 ms
im Leerlauf, 1 MiB kam mit 3,0 MiB/s gegen 8,3 MiB/s im Leerlauf durch
es.

## Zwei Befunde

- Die alte Hauptschleife rief die Timer in jeder Runde auf, und die
  Abfrage von DHCP las dabei jedes Mal das Link-Register von virtio. Dieses
  Lesen verlässt den Gast zu QEMU und hielt ihn im Takt mit QEMUs
  Sendearbeit; mit den Timern einmal pro Tick liefen die Stöße des Echos
  über die 32 Sendepuffer, und jeder verworfene Frame kostete einen
  Retransmit-Timeout (1 MiB/s). virtio-net sendet jetzt aus 256 Puffern,
  so vielen, wie es empfängt.
- Eine Karte, die nach der Pumpe des ersten Kerns und vor seinem nächsten
  Programm-Slice unterbrach, fand `proc_current` noch ungesetzt, weckte
  keinen Kern und wartete den ganzen Slice; `proc_poll` weckt jetzt vor
  einem Slice einen Kern, solange `net_kick` gesetzt ist.

## Grenzen

- Die Verschlüsselung von SSH läuft auf dem ersten Kern, in seinen
  Sitzungen; nur ihr TCP gehört der Domain.
- Eine Pumpe hält `net`, während sie arbeitet: ein TLS-Handshake für seine
  Signatur, ein voller Ring für seine Frames; die Socket-Aufrufe des ersten
  Kerns warten auf sie.
- Die Karten unterbrechen den ersten Kern; ein Kern pumpt, wenn er geweckt
  wird oder zwischen Slices.

## Tests

- Die Host-Tests des Stacks (`tcp_test`, `ip_icmp_udp_test`,
  `eth_arp_test`, `dhcp_test`, `tls_test`, `fuzz_net_test`) laufen in
  `enter net`; `fuzz_tls_test` hält den TLS-Teil des alten
  `fuzz_web_test`.
- `e1000_test`, `igb_test` und `rtl_test` prüfen den PCI-Teil der Probe
  einmal auf dem ersten Kern und den Rest auf einem Modellgerät in der
  Domain.
- `remote_tls_test` treibt einen TLS-Socket über eine Verbindung im
  Speicher (`tlssock_tcp_*`) mit dem Web-Desktop darauf.
- `scripts/net-cores-test.ps1` auf `tamxos-next`: `par spin 16` hält jeden
  Kern beschäftigt, während das TCP-Echo, eine Übertragung durch es,
  HTTPS-Seiten und ein scp-Hin-und-Zurück von 4 MiB gegen den Leerlauf
  gemessen werden, und `cores` zeigt die Pumpvorgänge auf mindestens zwei
  Kernen.

## Hinweise aus späteren Runden

- Regel: Code außerhalb von `net` nutzt nur `kernel/net/sock.tmxl`
  (`sock_*`); die Hooks der Domain sind `in net` typisiert, sie
  protokolliert über `net_klog` und liest die Uhr über `net_ticks`.
- SSH und der Web-Desktop bleiben auf dem ersten Kern und nutzen die
  Sockets; `kernel/net/remote.tmxl` hält keinen TLS-Zustand.
- Konstantentabellen, die mehrere Domains per Adresse weitergeben, sind
  `shared` (die Konstanten von X25519 und P-256, die X.509-OIDs);
  Tabellen, die nur `net` nutzt, sind `in net`.
- Namen: `virtio_net_start` und `virtio_net_finish` sind die Teile der
  virtio-net-Sonde in der Domain; `core_net_pump` in
  `kernel/netcore.tmxl` ist die Pumpe eines Kerns. `net` zeigt eine
  Zeile `tls sessions`.
- Host-Tests: Die Tests des Stacks führen ihren Rumpf in `enter net` aus
  (`t_main`); die Tests der Treiber prüfen den PCI-Teil einmal aus
  `kmain` und den Rest an einem Modellgerät `dev0` in der Domain
  (`t_probe`, `e1000_start`, `igb_forget`, `rtl_forget`).
- M103 (ADR 0154, [m103-design.md](m103-design.md)): `sock_listen_prog`,
  `sock_unlisten_prog`, `sock_connect_prog`, `sock_abort`, `sock_info`
  und `sock_addr` bedienen die Sockets der Programme aus
  `kernel/netsys.tmxl`; `sock_reserved` nennt die eigenen Ports von
  TamXOs. `net_poll` liefert nach den Rahmen der Karte die Pakete an die
  eigene Adresse aus der Warteschlange der Schleife im IP-Teil aus
  (`ip_loop_poll`), und die Socket-Aufrufe wecken einen freien Kern,
  solange welche warten (`net_loop_wait`, `sock_loop_wake`).
