*Deutsche Fassung von [docs/kernel/m17b-design.md](../../kernel/m17b-design.md); das englische Original ist maßgeblich.*

# M17b-Entwurf – TLS für den Desktop

M17b bringt den Browser-Desktop mit TLS 1.3 zu HTTPS und WSS, von Grund auf
geschrieben wie der SSH-Server (ADR 0027). Heute überqueren die Bilder und
Tasten des Desktops das Netz im Klartext; nur der Anmeldenachweis tut das
nicht.

Drei Agenten arbeiten parallel:
- A: P-256, ECDSA und das Zertifikat, in `kernel/crypto/p256.tmxl` und
  `kernel/net/x509.tmxl`;
- B: TLS 1.3, in `kernel/net/tls.tmxl`;
- C: die Integration, in `kernel/net/remote.tmxl`, `docker/`, der
  Client-Seite und `scripts/tls-test.ps1`.

Die Leitung verdrahtet `kernel/main.tmxl`, schreibt die Dokumente und
deployt. Diese Seite ist der Vertrag.

Gemeinsame Regeln: kein neues Sprachmerkmal, und der Seed bleibt, wie er
ist. Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
laufen auch im laufenden Kernel, berühren also nie einen Port oder die
echte Platte. Geheimnisse benutzen den Raum `secret` wie die vorhandene
Kryptografie und werden nach Gebrauch überschrieben. Code-Kommentare: ein
sachlicher Satz.

## Entscheidungen

- **Version und Chiffre.** Nur TLS 1.3, mit der Chiffre-Suite
  `TLS_CHACHA20_POLY1305_SHA256` (0x1303) und dem Schlüsselaustausch
  `x25519`.
  - Jeder aktuelle Browser bietet beides an.
  - Der eigene TLS-Stack von Windows (Schannel, benutzt von PowerShell und
    `curl.exe`) bietet nur AES-GCM an und kann sich nicht verbinden. Die
    Dokumente sagen das.
  - AES mit AES-NI könnte später folgen.
- **Signatur.** ECDSA mit P-256 und SHA-256 (`ecdsa_secp256r1_sha256`,
  0x0403), weil Browser Ed25519-Zertifikate nicht akzeptieren.
  - TamXOs erzeugt beim ersten Start ein selbst signiertes Zertifikat.
  - Der Schlüssel und das Zertifikat liegen in `/etc/tls/key` (Eigentümer 0,
    Bits `60`) und `/etc/tls/cert.der` (Eigentümer 0, Bits `64`); die
    Host-Schlüssel-Regeln aus ADR 0023 gelten entsprechend.
  - Der Browser warnt einmal, oder der Nutzer importiert das Zertifikat, das
    `http://<host>:8080/tamxos.crt` ausliefert.
- **Ports.** HTTPS/WSS auf Port 443 im Gast; der Host veröffentlicht ihn als
  8444 (`tamxos`) und 8445 (`tamxos-next`), weil 8443 auf dem Heimserver
  belegt ist.
  - Einfaches HTTP auf 80 liefert weiter die Seite und den WebSocket, sodass
    während der Umstellung nichts bricht, und beantwortet die Seitenanfrage
    mit einem Link auf HTTPS.
  - Der native Viewer bleibt in dieser Runde auf rohem TCP 5900 ohne TLS;
    die Dokumente sagen das.

## P-256, ECDSA und das Zertifikat (Agent A: `kernel/crypto/p256.tmxl`, `kernel/net/x509.tmxl`, Tests)

- **Arithmetik.** Körperarithmetik modulo p256 und Skalararithmetik modulo
  der Gruppenordnung n in konstanter Zeit: Glieder von 32 Bit in `u64`, oder
  64 Bit mit `cpu.mul_wide`; keine geheimnisabhängigen Verzweigungen oder
  Indizes.
  - Punktoperationen in Jacobi- oder projektiven Koordinaten.
  - Eine Skalarmultiplikation in konstanter Zeit mit festem Fenster oder
    einer Montgomery-Leiter.
- **API:**
  - `p256_keypair(seed: secret@u8, pub: @u8)`: der private Skalar aus 32
    Zufallsbytes, reduziert und ungleich null; der öffentliche Schlüssel
    unkomprimiert, 65 Bytes, `04 || x || y`.
  - `p256_sign(priv: secret@u8, hash: @u8, nonce_seed: secret@u8, sig:
    @u8)`: Das Nonce k ist deterministisch wie in RFC 6979 (HMAC-SHA256),
    sodass ein schwacher Zufallspool den Schlüssel nicht preisgeben kann.
  - `p256_verify(pub, hash, sig) -> bool`, für die Tests.
  - `ecdsa_der(sig: @u8, out: @u8) -> u64` kodiert (r, s) als ASN.1
    `SEQUENCE` aus zwei `INTEGER`.
- **Zertifikat.** `x509_self_signed(priv, pub, name, name_len, serial:
  @u8, not_before: u64, out: @u8, cap: u64) -> u64` baut ein
  DER-X.509-v3-Zertifikat:
  - Version 3, Seriennummer (16 Zufallsbytes, positiv);
  - `ecdsa-with-SHA256`;
  - Aussteller = Subjekt = CN `TamXOs <name>`;
  - Gültigkeit ab `not_before` (ein festes Datum, wenn die Uhr unbekannt ist)
    für 10 Jahre;
  - SubjectPublicKeyInfo für `id-ecPublicKey` mit `prime256v1`;
  - die Erweiterungen `subjectAltName` (DNS `tamxos`, `localhost`, IP
    `127.0.0.1`), `basicConstraints` CA false, `keyUsage`
    digitalSignature und `extKeyUsage` serverAuth (Browser erwarten es);
  - selbst signiert.
- **Tests** (`p256_test.tmxl`, `x509_test.tmxl`):
  - die Punktarithmetik gegen bekannte Vielfache von G;
  - die Vektoren aus RFC 6979 A.2.5 (P-256, SHA-256);
  - von `p256_verify` geprüfte Signaturen;
  - ein Durchlauf ungültiger Eingaben;
  - das DER eines Zertifikats aus einem festen Schlüssel, verglichen mit im
    Test notierten Bytes, und die Prüfung, dass seine Signatur stimmt. Diese
    Bytes einmal mit einem unabhängigen Werkzeug holen, wenn eines zur Hand
    ist (`openssl` auf dem Heimserver über `ssh <server>`, nur lesend),
    sonst von Hand aus der ASN.1-Struktur ableiten.

## TLS 1.3 (Agent B: `kernel/net/tls.tmxl`, `kernel/crypto/hkdf.tmxl`, Tests)

- **HKDF.** `kernel/crypto/hkdf.tmxl` liefert HKDF-SHA256 (Extract, Expand,
  `HKDF-Expand-Label`) auf dem vorhandenen HMAC, getestet mit RFC 5869
  Fall 1.
- **Serverseite von RFC 8446.**
  - Aus dem ClientHello liest sie `supported_versions` (muss 0x0304
    enthalten), `key_share` (x25519 verlangt) und `signature_algorithms`
    (muss 0x0403 enthalten). Die Chiffre-Suites müssen 0x1303 enthalten;
    `sni` wird akzeptiert und ignoriert.
  - Ein fehlender x25519-Share bei x25519 in `supported_groups` bekommt eine
    HelloRetryRequest.
  - Alles andere bekommt einen Alert `handshake_failure` (40) oder
    `protocol_version` (70), dann ein Schließen.
  - Server-Flug: ServerHello, dann verschlüsselt EncryptedExtensions,
    Certificate (das DER von A), CertificateVerify (ECDSA über das Transkript
    wie in 4.4.3), Finished.
  - Danach prüft sie das Finished des Clients.
  - Anwendungsdaten mit der Record-Schicht: AEAD ChaCha20-Poly1305 aus
    `kernel/crypto/aead.tmxl`, Nonce je Record = IV xor Folgenummer, innerer
    Inhaltstyp, Records mit höchstens 16384 Bytes Klartext.
  - Keine Session-Tickets (ein NewSessionTicket wird nicht gesendet), kein
    Early Data, keine Client-Zertifikate, keine Neuverhandlung; ein
    KeyUpdate des Clients wird behandelt; `close_notify` wird gesendet und
    akzeptiert.
  - Der ChangeCipherSpec-Kompatibilitätsrecord wird akzeptiert und
    ignoriert.
- **API** (ein Kontext je Verbindung, keine Allokation):
  - `record TlsConn` hält den Zustand, den Transkript-Hash, die Schlüssel
    und die Folgenummern.
  - `tls_init(c: @TlsConn, cert: @u8, cert_len: u64, key: secret@u8)`
  - `tls_input(c, data, len, plain_out, cap, plain_len: @u64) -> u64`
    nimmt Bytes von TCP entgegen. Es gibt zurück, wie viele es verbraucht
    hat, legt entschlüsselte Anwendungsdaten in `plain_out` und reiht
    Handshake-Ausgaben ein, die `tls_output(c, out, cap) -> u64` für TCP
    herausgibt.
  - `tls_send(c, plain, len, out, cap) -> u64` versiegelt Anwendungsdaten.
  - `tls_ready(c) -> bool`, `tls_failed(c) -> bool`, `tls_alert(c) ->
    u8`, `tls_close(c, out, cap) -> u64`.
- **Tests** (`tls_test.tmxl`):
  - der Schlüsselplan gegen die Mitschnitte aus RFC 8448, einfacher
    1-RTT-Handshake: die abgeleiteten Geheimnisse, Schlüssel und IVs aus dem
    gegebenen gemeinsamen Geheimnis und den Transkript-Hashes;
  - der Record-Schutz eines bekannten Records;
  - ein vollständiger Handshake gegen einen minimalen TLS-1.3-Client, der im
    Test selbst steht (x25519, ChaCha20-Poly1305, die Zertifikatssignatur
    mit `p256_verify` prüfend), gefolgt von Anwendungsdaten in beide
    Richtungen und `close_notify`;
  - fehlerhafte Hellos ergeben die richtigen Alerts, ein kaputter
    Record-Tag ergibt `bad_record_mac` (20).

## Integration (Agent C: `kernel/net/remote.tmxl`, `kernel/net/http.tmxl` falls nötig, `kernel/tlskeys.tmxl`, `clients/web/index.html`, `docker/`, `scripts/tls-test.ps1`)

- **Zertifikat beim Start.** `kernel/tlskeys.tmxl`:
  - `tls_keys_init() in boot` lädt nach `users_init` `/etc/tls/key` und
    `/etc/tls/cert.der` oder legt sie mit den Prozeduren von A aus dem
    Zufallspool an und schreibt sie.
  - Ohne Dateisystem behält es ein frisches Paar im Speicher.
  - Die Konsole meldet `tls: certificate from disk` oder `tls: new
    certificate`, gefolgt von seinem SHA-256-Fingerabdruck in Hex, damit der
    Nutzer ihn mit dem des Browsers vergleichen kann.
- **Desktop über TLS.** `remote.tmxl` lauscht auch auf 443. Ein Slot auf 443
  schickt jedes Byte durch eine `TlsConn` (eine je Betrachter-Slot, vier
  Slots) und verhält sich sonst genau wie heute: HTTP-Seite,
  WebSocket-Upgrade, Kacheln, Anmeldung.
  - TLS-Fehler schließen den Slot und zählen in einem neuen Zähler, den der
    Befehl `net` nicht zeigen muss.
  - Der einfache Port 80 bleibt, wie er ist, plus zwei Dinge: `GET
    /tamxos.crt` liefert das Zertifikat (`application/x-x509-ca-cert`), und
    die Seite zeigt einen kleinen Link auf `https://<host>:<port>/` (der
    Client leitet den Port aus seiner Adresse ab; auf 8080 bietet er 8444
    an, auf 8081 bietet er 8445 an).
- **Client-Seite.** Die Seite verbindet ihren WebSocket mit `wss:`, wenn sie
  über `https:` geladen wurde. Keine Kommentare in der ausgelieferten Datei.
- **Container.**
  - `run-qemu.sh` leitet 443 weiter.
  - `compose.yml` veröffentlicht `${TAMXOS_HTTPS_PORT:-8444}:443`, und
    `instance-next.env` setzt 8445.
- **Skript `scripts/tls-test.ps1`** (CRLF + BOM, `-Instance next`):
  1. Auf dem Server schließt `openssl s_client -tls1_3 -ciphersuites
     TLS_CHACHA20_POLY1305_SHA256 -connect 127.0.0.1:<port>` den Handshake
     ab und zeigt Subjekt und Fingerabdruck des Zertifikats, die mit dem
     Startprotokoll übereinstimmen müssen.
  2. `curl -k --tlsv1.3` holt die Seite per HTTPS vom Server.
  3. Eine WebSocket-Anmeldung über TLS funktioniert. Der Test führt sie mit
     Edge ohne Oberfläche auf dem Entwicklungsrechner aus (der vorhandene
     Desktop-Test spricht WebSocket über .NET, das Schannel benutzt und
     ChaCha20 nicht kann). Prüfen, ob `openssl` oder ein kleines
     Python-Skript auf dem Server die WSS-Anmeldung stattdessen
     übernehmen kann; den einfachsten robusten Weg wählen und sagen, warum.
  4. Ein falsches Chiffre-Angebot (nur AES) bekommt `handshake_failure`.
- **Tests:** ein Host-Test, der die Seite über ein `TlsConn`-Paar im Speicher
  ausliefert, mit dem Test-Client von B.

## Leitung

- **Verdrahtung.** `tls_keys_init` kommt in `kmain` nach `users_init`.
- **Dokumente.** ADR 0027, das Handbuch (`login.md`: HTTPS, die Warnung, der
  Fingerabdruck, der Zertifikats-Download, die Windows-Grenze), die Roadmap
  und `CONTRIBUTING.md` (Ports, Dateien, Skript), alles auch auf Deutsch.
- **Deploy und Test.** Zuerst `tamxos-next`, die ganze Suite plus
  `tls-test`, dann `tamxos` nach dem Merge.
