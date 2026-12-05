*Deutsche Fassung von [docs/kernel/m2-design.md](../../kernel/m2-design.md); das englische Original ist maßgeblich.*

# M2-Entwurf – Netzwerk

Der Vertrag zwischen den M2-Netzwerkmodulen. Alles liegt unter `kernel/net/`
und ist in TamXL v0 geschrieben (siehe `docs/language/overview.md`,
einschließlich der Speichertypen `u16be`/`u32be`). Es gelten die Grundregeln
aus `docs/de/kernel/m1-design.md`: keine serielle Ausgabe
außerhalb von `_print`-Prozeduren, Host-Tests unter `kernel/net/tests/`,
Selbsttests ohne Ausgabe.

## Umgebung

Das User-Netzwerk von QEMU: Der Kernel hat die statische Adresse
`10.0.2.15/24`, das Gateway `10.0.2.2` (das auch ICMP-Echo beantwortet), DNS
`10.0.2.3`. Portweiterleitungen: Host 22 → Gast 22, 80 → 80, 7 → 7 (TCP-Echo).
Der Container veröffentlicht sie als 2222, 8080 und 7007. Tests von außen
erreichen den Echo-Server mit `scripts/echo-test.ps1`.

## Gemeinsame Basis (bereits im Baum)

- `config.tmxl`: `NET_IP`, `NET_GATEWAY`, `NET_NETMASK` (`u32` in
  Host-Byte-Reihenfolge), `ETH_MTU`, `ETH_HEADER_LEN`, `ETH_FRAME_MAX`,
  `static net_mac: [u8; 6]` (vom Treiber gefüllt), `ip_in_subnet(ip) -> bool`.
- `link.tmxl`: `link_send_frame(frame: @u8, len: u64)` sendet einen vollständigen
  Ethernet-Frame über den Hook `static link_send: proc(@u8, u64)`. Tests
  richten den Hook auf eine Mitschnitt-Prozedur; `net_init` richtet ihn auf den
  Treiber.
- `checksum.tmxl`: `checksum_sum(start, data, len) -> u64`,
  `checksum_pseudo(start, src, dst, proto, len) -> u64`,
  `checksum_finish(sum) -> u16`, `checksum(data, len) -> u16`.

## Konventionen

- IP-Adressen sind in Prozedursignaturen und Statics `u32` in
  Host-Byte-Reihenfolge; Header speichern sie in `u32be`-Feldern. Ports sind
  `u16`, in Headern `u16be`.
- Header sind Records mit Big-Endian-Feldern, die über Zeiger in den
  Paketpuffer erreicht werden: `h = trust @IpHeader pkt`, dann
  `h.total_len <- 40`.
- Schichten rufen direkt nach unten (`ip_send` ruft `eth_send`, `eth_send`
  ruft `link_send_frame`). Aufrufe, die zwischen den beiden Agenten verlaufen,
  gehen über Hook-Statics, damit jeder Teil allein kompiliert und getestet
  werden kann; `net_init` (lead) verbindet sie:
  - `tcp.tmxl` sendet mit `static tcp_output: proc(u32, @u8, u64) -> bool`
    (Ziel-IP, Segment, Länge), initialisiert mit einem lokalen Dummy, der
    false liefert; `net_init` setzt es auf `ip_send_tcp`.
  - `ip.tmxl` übergibt TCP-Segmente an `static ip_tcp_input: proc(u32, u32, @u8,
    u64)` (Quell-IP, Ziel-IP, Segment, Länge), initialisiert mit einem lokalen
    Dummy; `net_init` setzt es auf `tcp_input`.
- Die Zeit wird hereingereicht: `tcp_tick(now: u64)` erhält `arch_ticks()`
  (100 Hz) vom `net_tick` des lead; die Module rufen `pit_*` nie selbst auf.
- Jedes Modul führt Zähler (`*_rx_count`, `*_tx_count`, `*_dropped`) mit
  Abfrageprozeduren, damit `net_selftest` und `net_print` des lead berichten
  können, ohne dass die Module ausgeben.
- Die Sequenzarithmetik für TCP nutzt `u32` mit Überlauf und den Vergleich
  `(a - b) as i32 < 0`.
- Alle Puffer sind Statics; der Stack nutzt keinen Heap.

## Module

### eth.tmxl (agent B)

- `record EthHeader dst: [u8; 6] src: [u8; 6] ethertype: u16be end`
- `const ETHERTYPE_IPV4: u16 = 0x0800`, `const ETHERTYPE_ARP: u16 = 0x0806`
- `static mac_broadcast: [u8; 6]` (alles 0xFF), `mac_equal(a: @u8, b: @u8) ->
  bool`, `mac_copy(dst: @u8, src: @u8)`
- `proc eth_input(frame: @u8, len: u64) in any` – parst den Header und ruft mit
  der Nutzlast `arp_input` oder `ip_input` auf; zählt unbekannte Typen.
- `proc eth_send(dst: @u8, ethertype: u16, payload: @u8, len: u64) -> bool
  in any` – baut den Frame in einem statischen Puffer mit `net_mac` als Quelle
  und ruft `link_send_frame`.

### arp.tmxl (agent B)

- `record ArpPacket` (28 Bytes: htype, ptype, hlen, plen, oper, sha, spa,
  tha, tpa, mit Big-Endian-Feldern, wo breiter als ein Byte).
- Eine Tabelle mit 8 Einträgen; `arp_lookup(ip: u32, mac_out: @u8) -> bool`,
  `arp_request(ip: u32) -> bool` (sendet eine Broadcast-Anfrage),
  `arp_resolve(ip: u32, mac_out: @u8) -> bool` (Nachschlagen, sonst anfragen
  und false liefern), `arp_input(pkt: @u8, len: u64)` (beantwortet Anfragen
  für `NET_IP`, lernt aus Antworten und Anfragen), `arp_learn(ip, mac)`.

### ip.tmxl (agent B)

- `record IpHeader ver_ihl: u8 tos: u8 total_len: u16be id: u16be
  flags_frag: u16be ttl: u8 proto: u8 checksum: u16be src: u32be dst: u32be
  end` (20 Bytes). `IP_PROTO_ICMP = 1`, `IP_PROTO_TCP = 6`, `IP_PROTO_UDP =
  17`.
- `proc ip_input(pkt: @u8, len: u64) in any` – prüft Version, Header-Länge,
  Prüfsumme und Ziel (`NET_IP` oder Broadcast) und verteilt an
  `icmp_input(src, dst, payload, len)`, `udp_input(...)` oder den TCP-Hook.
- `proc ip_send(dst: u32, proto: u8, payload: @u8, len: u64) -> bool in
  any` – füllt den Header in einem statischen Puffer, wählt den nächsten Hop
  (`dst` im Subnetz, sonst `NET_GATEWAY`), löst ihn mit `arp_resolve` auf
  (liefert false, wenn unaufgelöst; der Aufrufer versucht es später erneut)
  und ruft `eth_send`.
- `proc ip_send_tcp(dst: u32, seg: @u8, len: u64) -> bool in any` – das Ziel
  des TCP-Hooks.

### icmp.tmxl (agent B)

- Echo-Anfragen an `NET_IP` erhalten eine Antwort. `icmp_ping(dst: u32, seq:
  u16) -> bool` sendet eine Echo-Anfrage mit 32 Byte Nutzlast;
  `icmp_reply_count() -> u64` und `icmp_last_reply_seq() -> u16` erlauben dem
  Selbsttest des lead, eine Antwort des Gateways zu prüfen.

### udp.tmxl (agent B)

- `record UdpHeader src_port: u16be dst_port: u16be len: u16be checksum:
  u16be end`
- `proc udp_send(dst: u32, src_port: u16, dst_port: u16, payload: @u8, len:
  u64) -> bool` mit Pseudo-Header-Prüfsumme; `proc udp_input(src: u32,
  dst: u32, pkt: @u8, len: u64)` – Datagramme an Port 7 werden zurückgespiegelt,
  alles andere wird gezählt und verworfen.

### tcp.tmxl (agent A)

- `record TcpHeader src_port: u16be dst_port: u16be seq: u32be ack: u32be
  data_off: u8 flags: u8 window: u16be checksum: u16be urgent: u16be end`
  (20 Bytes), Flags `TCP_FIN 1`, `TCP_SYN 2`, `TCP_RST 4`, `TCP_PSH 8`,
  `TCP_ACK 16`.
- Zustände als Konstanten (`TCP_CLOSED`, `TCP_LISTEN`, `TCP_SYN_SENT`,
  `TCP_SYN_RECEIVED`, `TCP_ESTABLISHED`, `TCP_FIN_WAIT_1`, `TCP_FIN_WAIT_2`,
  `TCP_CLOSE_WAIT`, `TCP_CLOSING`, `TCP_LAST_ACK`, `TCP_TIME_WAIT`).
- Eine Tabelle mit 8 Verbindungen (`TcpConn`-Records) mit lokalen/entfernten
  Ports und IPs, Sende- und Empfangs-Sequenzzustand, einem 4-KiB-Empfangsring,
  einem 16-KiB-Sendering, einem Go-Back-N-Sendefenster von bis zu 8 Segmenten
  (seit M5; davor Stop-and-Wait), einem Neuübertragungs-Timer (RTO 50 Ticks, 6
  Versuche, dann Abbruch mit RST), Fast Retransmit bei drei doppelten ACKs und
  einem TIME_WAIT von 200 Ticks.
- API: `tcp_listen(port: u16) -> bool`, `tcp_connect(ip: u32, port: u16) ->
  u64` (Verbindungs-ID oder `TCP_NONE`), `tcp_send(conn: u64, data: @u8, len:
  u64) -> u64` (in den Sendering aufgenommene Bytes), `tcp_recv(conn: u64,
  buf: @u8, max: u64) -> u64`, `tcp_close(conn: u64)`, `tcp_state(conn: u64)
  -> u64`, `tcp_input(src: u32, dst: u32, seg: @u8, len: u64) in any`,
  `tcp_tick(now: u64) in any`, `tcp_accept(port: u16) -> u64` (eine
  aufgebaute Verbindung für den Port, die noch nicht an die Anwendung
  übergeben wurde, oder `TCP_NONE`).
- Die Echo-Anwendung: `tcp_echo_poll()` schiebt empfangene Bytes jeder
  angenommenen Verbindung auf Port 7 zurück in deren Sendering und schließt,
  wenn die Gegenseite geschlossen hat. Der lead ruft sie aus `net_poll` auf.
- Außer der Reihe empfangene Segmente werden verworfen (die Gegenseite
  überträgt neu); das Empfangsfenster ist der freie Platz des Empfangsrings;
  die Prüfsumme jedes empfangenen Segments wird verifiziert.

### virtio_net.tmxl und net.tmxl (lead)

- `virtio_net_init() -> bool in boot`, `virtio_send(frame: @u8, len: u64)`,
  `virtio_recv(buf: @u8, max: u64) -> u64`, der IRQ-Handler bei Vektor 43.
- `net_init() in boot` verbindet die Hooks und den Treiber, `net_poll() in
  any` leert empfangene Frames in `eth_input` und führt `tcp_echo_poll` aus,
  `net_tick() in any` führt `tcp_tick(arch_ticks())` aus, `net_selftest()` und
  `net_print()`.

## Host-Tests

- `tests/eth_arp_test.tmxl`, `tests/ip_icmp_udp_test.tmxl` (agent B): schneiden
  Frames über `link_send` mit, speisen präparierte Frames in `eth_input`
  ein und prüfen ARP-Antworten und -Lernen, ICMP-Echo-Antworten, UDP-Echo,
  IP-Prüfsummen und das Routing zur Gateway-MAC.
- `tests/tcp_test.tmxl` (agent A): ein geskripteter Peer: SYN → SYN-ACK-Felder,
  ACK → ESTABLISHED, Daten → ACK und zurückgespiegelte Daten,
  Neuübertragung, nachdem `tcp_tick` voranschreitet, FIN-Handshake, RST auf
  einem geschlossenen Port, aktives Öffnen über `tcp_connect`.
