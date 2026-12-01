*Deutsche Fassung von [docs/kernel/m13-design.md](../../kernel/m13-design.md); das englische Original ist maßgeblich.*

# M13-Entwurf – Netzwerk-Robustheit

M13 gibt TCP gemessene Timeouts, Staukontrolle und Fensterproben, ergänzt einen
Verlust-Schalter, vergrößert die Puffer, die den Durchsatz begrenzen, und lässt
vier Desktop-Betrachter gleichzeitig zusehen (ADR 0019). Ausgangspunkt,
gemessen mit 2 MiB auf dem Heimserver: SFTP hinauf 832 KB/s, herunter
1317 KB/s; `scp -O` hinauf 589 KB/s, herunter 1428 KB/s.

## TCP (Agent A, `kernel/net/tcp.tmxl`, `kernel/net/net.tmxl`, Shell)

- Verbindungen und Ringe: `TCP_MAX_CONNS` 16, Empfangsring 16384 Bytes,
  Sendering 65536 Bytes; die feste Obergrenze `TCP_SEND_WINDOW` entfällt.
- Neue `TcpConn`-Felder: `srtt`, `rttvar`, `rto` (Ticks), `rtt_seq`,
  `rtt_start`, `rtt_on` (ein zeitgemessenes Segment), `cwnd`, `ssthresh`
  (Bytes), `recovering` (Fast Recovery), `recover` (das `snd_max` beim
  Eintritt), `persist_on`, `persist_deadline`, `backoff`.
- Timer (RFC 6298, Ticks zu 10 ms): anfänglicher RTO 100; erste Messung R:
  SRTT = R, RTTVAR = R/2; danach RTTVAR = 3/4 RTTVAR + 1/4 |SRTT − R|,
  SRTT = 7/8 SRTT + 1/8 R (beide mit 8 skaliert halten, um bei ganzen Zahlen
  zu bleiben); RTO = SRTT + max(1, 4·RTTVAR), begrenzt auf 20 … 6000. Ein
  Segment wird zeitgemessen, wenn es neu gesendet wird und nichts anderes
  gemessen wird; die Messung erfolgt, wenn ein ACK `rtt_seq` abdeckt; eine
  Sendewiederholung bricht die Zeitmessung ab (Karn). Jeder
  Neuübertragungs-Timeout verdoppelt den RTO (bis 6000) und zählt auf
  `TCP_MAX_RETRIES` an, jetzt 8; ein neuer ACK stellt den berechneten RTO
  wieder her.
- Staukontrolle (RFC 5681): `cwnd` beginnt bei 10·MSS, `ssthresh` bei 65535.
  Bei einem ACK neuer Daten: im Slow Start (`cwnd < ssthresh`)
  `cwnd += min(acked, MSS)`, sonst `cwnd += max(1, MSS·MSS / cwnd)`. Drei
  doppelte ACKs: `ssthresh = max(flight / 2, 2·MSS)`, das erste Segment
  erneut senden, `cwnd = ssthresh + 3·MSS`, Fast Recovery beginnen; jeder
  weitere doppelte ACK addiert MSS; ein ACK jenseits von `recover` beendet
  Fast Recovery mit `cwnd = ssthresh` (ein Teil-ACK sendet das nächste erste
  Segment erneut und bleibt in Fast Recovery). Ein Timeout:
  `ssthresh = max(flight / 2, 2·MSS)`, `cwnd = MSS`, Fast Recovery verlassen,
  Go-Back-N ab `snd_una` wie bisher. Das Sendefenster ist
  `min(cwnd, snd_wnd, ring)`.
- Persist: Wartet Daten, ist nichts unterwegs und das Fenster der Gegenseite
  null, startet der Persist-Timer beim aktuellen RTO; beim Ablauf wird ein
  Byte bei `snd_una` jenseits des Fensters gesendet (eine Fensterprobe), das
  Intervall bis 6000 verdoppelt, und es wird weiter geprobt, bis das Fenster
  sich öffnet; eine Fensteraktualisierung stoppt ihn, und das Senden wird
  fortgesetzt.
- Verlust-Schalter in `net.tmxl`: `net_loss_set(per_mille: u64)`,
  `net_loss_get()`, Verwerfen nach einem xorshift64-Generator, der aus dem
  Time-Stamp-Zähler gesät wird, angewandt auf TCP-Segmente beim Empfang (vor
  `tcp_input`) und beim Senden (im Pfad von `tcp_output`), Zähler
  `net_loss_in`, `net_loss_out`. Shell: `netloss` gibt die Einstellung und die
  Zähler aus, `netloss <n>` setzt sie (0..1000). Der Befehl `net` ergänzt
  TCP-Zähler: Timeouts, Fast Retransmits, Proben, der größte beobachtete RTO.
- Tests (`kernel/net/tests/tcp_test.tmxl`, neue Schritte): der RTO aus Messungen
  und seine Begrenzung, Karns Regel, Backoff, Wachstum in Slow Start und
  Überlastvermeidung, Fast Retransmit und Fast Recovery einschließlich eines
  Teil-ACKs, der Zusammenbruch beim Timeout, ein Nullfenster mit Proben, bis es
  sich öffnet, und eine simulierte Übertragung von 200 KB über eine
  verlustbehaftete Strecke (jedes 10. Segment in beide Richtungen verworfen),
  die mit den richtigen Bytes abschließt.

## SSH-Durchsatz (Agent C, `kernel/ssh/packet.tmxl`, `kernel/ssh/ssh.tmxl`)

- `packet.tmxl`: Empfangspuffer 36864 Bytes, Nutzlast 34816 Bytes, Sendepuffer
  65536 Bytes.
- `ssh.tmxl`: Kanaldaten in Stücken von bis zu 16384 Bytes (und nie mehr als das
  maximale Paket der Gegenseite), der Nachrichtenpuffer dafür bemessen
  (`SshSession.msg` wächst auf die Nutzlastkapazität; jedes
  `wire_writer_init(&w, &s.msg[0], 4096)` verwendet die neue Größe), lokales
  maximales Paket 32768, lokales Fenster und Eingabewarteschlange 65536.
- `scripts/net-load-test.ps1`: 2 MiB hinauf und herunter mit `scp` (SFTP) und
  `scp -O`, mit Ausgabe von KB/s und Prüfung der Hashes; dann `netloss 20`
  (2 %), dieselben Übertragungen noch einmal mit Hash-Prüfungen und den Zahlen
  der verworfenen und erneut gesendeten Segmente aus `netloss` und `net`; dann
  `netloss 0` und `version`, um zu zeigen, dass das System gesund ist. Jede
  Prüfung gibt `OK:` oder `FAIL:` aus wie die anderen Skripte.

## Mehrere Desktop-Betrachter (Agent B, `kernel/fb.tmxl`, `kernel/net/remote.tmxl`)

- `fb.tmxl`: ein Generationszähler je Kachel (`u32`), der erhöht wird, sobald ein
  Pixel der Kachel geschrieben wird; `fb_tile_gen(tx, ty) -> u32`. Die
  Dirty-Bitmap und ihre Prozeduren dürfen für andere Nutzer bleiben oder
  entfallen.
- `remote.tmxl`: `record RemoteViewer` mit der Verbindung, dem Zustand (idle,
  HTTP, WebSocket, raw, closing), Eingabe- und Ausgabepuffern, der nächsten
  Kachelposition und der je Kachel gesendeten Generation; vier Betrachter in
  einem statischen Array; `remote_poll` nimmt auf beiden Ports an, solange ein
  Slot frei ist (eine fünfte Verbindung wird sofort geschlossen), bedient jeden
  Betrachter, sendet jedem Betrachter die Kacheln, deren Generation von der
  gesendeten abweicht, und sendet den Cursor an alle; REFRESH leert die Tabelle
  dieses Betrachters; KEY und MOUSE von jedem Betrachter gehen an den Desktop.
  HTTP-Seitenanfragen belegen einen Slot, bis die Antwort gesendet ist.
- Tests: `kernel/tests/desktop_test.tmxl` besteht weiterhin; ein Host-Test für die
  Kachelgenerationen; `scripts/desktop-test.ps1` öffnet zwei WebSockets
  gleichzeitig, sieht INFO und Kacheln auf beiden, tippt eine Taste auf einem
  und sieht das Terminal auf dem anderen sich ändern und prüft, dass ein
  fünfter Betrachter abgewiesen wird, während vier offen sind;
  `scripts/native-test.ps1` funktioniert weiterhin.

## Leitung

Stellt bereit, führt die Suite sowie `net-load-test.ps1` aus, vergleicht den
Durchsatz mit dem Ausgangspunkt, schreibt den Roadmap-Eintrag und die deutschen
Seiten.
