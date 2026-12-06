# M17b design – TLS for the desktop

M17b brings the browser desktop to HTTPS and WSS with TLS 1.3, written
from scratch like the SSH server (ADR 0027). Today the pictures and keys
of the desktop cross the network in clear; only the login proof does
not.

Three agents work in parallel:
- A: P-256, ECDSA and the certificate, in `kernel/crypto/p256.tmxl` and
  `kernel/net/x509.tmxl`;
- B: TLS 1.3, in `kernel/net/tls.tmxl`;
- C: the integration, in `kernel/net/remote.tmxl`, `docker/`, the client
  page and `scripts/tls-test.ps1`.

The lead wires `kernel/main.tmxl`, writes the docs and deploys. This
page is the contract.

Common rules: no new language feature, and the seed stays as it is.
Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also run
inside the live kernel, so they never touch a port or the real disk.
Secrets use the `secret` space as the existing crypto does and are wiped
after use. Code comments: one factual sentence.

## Choices

- **Version and cipher.** TLS 1.3 only, with the cipher suite
  `TLS_CHACHA20_POLY1305_SHA256` (0x1303) and the key exchange
  `x25519`.
  - Every current browser offers both.
  - Windows' own TLS stack (Schannel, used by PowerShell and `curl.exe`)
    offers only AES-GCM and cannot connect. The docs say so.
  - AES with AES-NI could follow later.
- **Signature.** ECDSA with P-256 and SHA-256 (`ecdsa_secp256r1_sha256`,
  0x0403), because browsers do not accept Ed25519 certificates.
  - TamXOs creates a self-signed certificate at its first boot.
  - The key and the certificate live in `/etc/tls/key` (owner 0, bits
    `60`) and `/etc/tls/cert.der` (owner 0, bits `64`); the host-key
    rules of ADR 0023 apply in the same way.
  - The browser warns once, or the user imports the certificate, which
    `http://<host>:8080/tamxos.crt` serves.
- **Ports.** HTTPS/WSS on port 443 in the guest; the host publishes it as
  8444 (`tamxos`) and 8445 (`tamxos-next`), because 8443 is taken on the
  home server.
  - Plain HTTP on 80 still serves the page and the WebSocket, so nothing
    breaks during the switch, and it answers the page request with a
    link to HTTPS.
  - The native viewer stays on raw TCP 5900 without TLS in this round;
    the docs say so.

## P-256, ECDSA and the certificate (agent A: `kernel/crypto/p256.tmxl`, `kernel/net/x509.tmxl`, tests)

- **Arithmetic.** Field arithmetic mod p256 and scalar arithmetic mod the
  group order n in constant time: limbs of 32 bits in `u64`, or 64 bits
  with `cpu.mul_wide`; no secret-dependent branches or indexes.
  - Point operations in Jacobian or projective coordinates.
  - A constant-time scalar multiplication with a fixed window or a
    Montgomery ladder.
- **API:**
  - `p256_keypair(seed: secret@u8, pub: @u8)`: the private scalar from 32
    random bytes, reduced and non-zero; the public key uncompressed, 65
    bytes, `04 || x || y`.
  - `p256_sign(priv: secret@u8, hash: @u8, nonce_seed: secret@u8, sig:
    @u8)`: the nonce k is deterministic as in RFC 6979 (HMAC-SHA256), so
    a weak random pool cannot leak the key.
  - `p256_verify(pub, hash, sig) -> bool`, for the tests.
  - `ecdsa_der(sig: @u8, out: @u8) -> u64` encodes (r, s) as an ASN.1
    `SEQUENCE` of two `INTEGER`s.
- **Certificate.** `x509_self_signed(priv, pub, name, name_len, serial:
  @u8, not_before: u64, out: @u8, cap: u64) -> u64` builds a DER X.509 v3
  certificate:
  - version 3, serial (16 random bytes, positive);
  - `ecdsa-with-SHA256`;
  - issuer = subject = CN `TamXOs <name>`;
  - validity from `not_before` (a fixed date if the clock is unknown)
    for 10 years;
  - SubjectPublicKeyInfo for `id-ecPublicKey` with `prime256v1`;
  - the extensions `subjectAltName` (DNS `tamxos`, `localhost`, IP
    `127.0.0.1`), `basicConstraints` CA false, `keyUsage`
    digitalSignature and `extKeyUsage` serverAuth (browsers expect it);
  - self-signed.
- **Tests** (`p256_test.tmxl`, `x509_test.tmxl`):
  - the point arithmetic against known multiples of G;
  - the RFC 6979 A.2.5 vectors (P-256, SHA-256);
  - signatures checked by `p256_verify`;
  - a round trip of invalid inputs;
  - the DER of a certificate built from a fixed key compared with
    bytes written down in the test, and the check that its signature
    verifies. Get those bytes once from an independent tool if one is at
    hand (`openssl` on the home server through `ssh <server>`, read
    only), otherwise derive them by hand from the ASN.1 structure.

## TLS 1.3 (agent B: `kernel/net/tls.tmxl`, `kernel/crypto/hkdf.tmxl`, tests)

- **HKDF.** `kernel/crypto/hkdf.tmxl` provides HKDF-SHA256 (extract,
  expand, `HKDF-Expand-Label`) on top of the existing HMAC, tested with
  RFC 5869 case 1.
- **Server side of RFC 8446.**
  - From the ClientHello it reads `supported_versions` (must contain
    0x0304), `key_share` (x25519 required) and `signature_algorithms`
    (must contain 0x0403). The cipher suites must contain 0x1303; `sni`
    is accepted and ignored.
  - A missing x25519 share with x25519 in `supported_groups` gets a
    HelloRetryRequest.
  - Anything else gets an alert `handshake_failure` (40) or
    `protocol_version` (70), then a close.
  - Server flight: ServerHello, then encrypted EncryptedExtensions,
    Certificate (the DER from A), CertificateVerify (ECDSA over the
    transcript as in 4.4.3), Finished.
  - Then it checks the client's Finished.
  - Application data with the record layer: AEAD ChaCha20-Poly1305 from
    `kernel/crypto/aead.tmxl`, per-record nonce = IV xor sequence number,
    inner content type, records of at most 16384 bytes of plaintext.
  - No session tickets (a NewSessionTicket is not sent), no early data,
    no client certificates, no renegotiation; KeyUpdate from the client
    is handled; `close_notify` is sent and accepted.
  - The ChangeCipherSpec compatibility record is accepted and ignored.
- **API** (one context per connection, no allocation):
  - `record TlsConn` holds the state, the transcript hash, the keys and
    the sequence numbers.
  - `tls_init(c: @TlsConn, cert: @u8, cert_len: u64, key: secret@u8)`
  - `tls_input(c, data, len, plain_out, cap, plain_len: @u64) -> u64`
    feeds bytes from TCP. It returns how many it consumed, puts
    decrypted application data into `plain_out`, and queues handshake
    output that `tls_output(c, out, cap) -> u64` hands over for TCP.
  - `tls_send(c, plain, len, out, cap) -> u64` seals application data.
  - `tls_ready(c) -> bool`, `tls_failed(c) -> bool`, `tls_alert(c) ->
    u8`, `tls_close(c, out, cap) -> u64`.
- **Tests** (`tls_test.tmxl`):
  - the key schedule against the traces of RFC 8448, simple 1-RTT
    handshake: the derived secrets, keys and IVs from the given shared
    secret and transcript hashes;
  - record protection of a known record;
  - a full handshake against a minimal TLS 1.3 client written in the
    test itself (x25519, ChaCha20-Poly1305, verifying the certificate
    signature with `p256_verify`), followed by application data both
    ways and `close_notify`;
  - malformed hellos give the right alerts, a broken record tag gives
    `bad_record_mac` (20).

## Integration (agent C: `kernel/net/remote.tmxl`, `kernel/net/http.tmxl` if needed, `kernel/tlskeys.tmxl`, `clients/web/index.html`, `docker/`, `scripts/tls-test.ps1`)

- **Certificate at boot.** `kernel/tlskeys.tmxl`:
  - `tls_keys_init() in boot`, after `users_init`, loads `/etc/tls/key`
    and `/etc/tls/cert.der`, or creates them with A's procedures from
    the random pool and writes them.
  - Without a file system it keeps a fresh pair in memory.
  - The console reports `tls: certificate from disk` or `tls: new
    certificate`, followed by its SHA-256 fingerprint in hex, so the user
    can compare it with the browser's.
- **Desktop over TLS.** `remote.tmxl` listens on 443 as well. A slot on
  443 runs every byte through a `TlsConn` (one per viewer slot, four
  slots) and otherwise behaves exactly as today: HTTP page, WebSocket
  upgrade, tiles, login.
  - TLS failures close the slot and count in a new counter that the
    `net` command does not need to show.
  - Plain port 80 stays as it is, plus two things: `GET /tamxos.crt`
    serves the certificate (`application/x-x509-ca-cert`), and the page
    shows a small link to `https://<host>:<port>/` (the client derives
    the port from its location; on 8080 it offers 8444, on 8081 it
    offers 8445).
- **Client page.** The page connects its WebSocket with `wss:` when it
  was loaded over `https:`. No comments in the served file.
- **Container.**
  - `run-qemu.sh` forwards 443.
  - `compose.yml` publishes `${TAMXOS_HTTPS_PORT:-8444}:443`, and
    `instance-next.env` sets 8445.
- **Script `scripts/tls-test.ps1`** (CRLF + BOM, `-Instance next`):
  1. On the server, `openssl s_client -tls1_3 -ciphersuites
     TLS_CHACHA20_POLY1305_SHA256 -connect 127.0.0.1:<port>` completes
     the handshake and shows the certificate's subject and fingerprint,
     which must match the boot log.
  2. `curl -k --tlsv1.3` fetches the page over HTTPS from the server.
  3. A WebSocket login over TLS works. The test performs it with Edge
     headless on the developer machine (the existing desktop test speaks
     WebSocket through .NET, which uses Schannel and cannot do
     ChaCha20). Check whether `openssl` or a tiny Python script on the
     server can do the WSS login instead; choose the simplest robust
     way and say why.
  4. A wrong cipher offer (AES only) gets `handshake_failure`.
- **Tests:** a host test that serves the page over a `TlsConn` pair in
  memory, using B's test client.

## Lead

- **Wiring.** `tls_keys_init` goes into `kmain` after `users_init`.
- **Docs.** ADR 0027, the guide (`login.md`: HTTPS, the warning, the
  fingerprint, the certificate download, the Windows limit), the roadmap
  and `CONTRIBUTING.md` (ports, files, script), all also in German.
- **Deploy and test.** `tamxos-next` first, the whole suite plus
  `tls-test`, then `tamxos` after the merge.
