# ADR 0027 – TLS for the desktop

Status: accepted (M17b)

## Context

The browser desktop proves the login without sending the password
(ADR 0023), but its pictures, its keystrokes and everything typed in the
terminal still cross the network in clear over HTTP and WebSocket. On a
network that is not trusted that is not enough, and browsers treat
`ws:` from an `https:` page as mixed content. The SSH server already
brings its own encryption; the desktop needs the same, written from
scratch like the rest.

## Decision

- **TLS 1.3 only**, as a server in `kernel/net/tls.tmxl` after RFC 8446,
  with HKDF in `kernel/crypto/hkdf.tmxl`. TLS 1.2 and older get the alert
  `protocol_version`.
- **One cipher suite and one group:** `TLS_CHACHA20_POLY1305_SHA256`
  (0x1303) and `x25519`. Both primitives exist since the SSH server
  (ADR 0007), and every current browser offers them. AES-GCM could follow
  with AES-NI. A hello without them gets `handshake_failure`.
- **ECDSA with P-256 and SHA-256** (`ecdsa_secp256r1_sha256`, 0x0403)
  for the certificate, in `kernel/crypto/p256.tmxl`, with deterministic
  nonces after RFC 6979. Browsers refuse Ed25519 certificates, so the SSH
  key type cannot be reused. The arithmetic is constant time, like the
  other secret-handling code.
- **A self-signed certificate on the disk.** The first boot creates a
  P-256 key and a certificate valid for ten years (CN `TamXOs tamxos`;
  `subjectAltName` `tamxos`, `localhost`, `127.0.0.1`; extKeyUsage
  `serverAuth`) and keeps them in `/etc/tls/key` (system, bits `60`) and
  `/etc/tls/cert.der` (system, bits `64`). Later boots load them, so the
  certificate stays the same. A disk that cannot be written gets a new
  certificate with every boot.
- **The fingerprint is in the boot log:** `tls: new certificate` or `tls:
  certificate from disk`, then `tls: sha256 fingerprint <AB:CD:…>`. The
  user compares it with the one the browser shows at the first warning.
  `GET /tamxos.crt` serves the certificate on HTTP and HTTPS for an
  import.
- **HTTPS and WSS on guest port 443** with one TLS context per viewer slot
  (four). The host publishes it as 8444 (`tamxos`) and 8445
  (`tamxos-next`), since 8443 is taken on the home server.
- **Plain HTTP on 80 stays**, so nothing breaks during the switch. The
  page offers a link to HTTPS, and a page loaded over `https:` connects
  with `wss:`.
- No session tickets and no resumption, no early data, no client
  certificates, no renegotiation; a `KeyUpdate` from the client is
  handled.

## Consequences

- With HTTPS the pictures and keys of the desktop are encrypted and
  authenticated against a man in the middle, provided the user checked the
  fingerprint or imported the certificate.
- Limits:
  - The certificate is not signed by a known authority, so the browser
    warns at the first visit until the certificate is imported.
  - Windows' own TLS stack (Schannel, used by PowerShell, .NET and
    `curl.exe`) offers no ChaCha20 and cannot connect; the tests use
    OpenSSL, Python and Edge instead.
  - The native viewer still uses plain TCP on port 5900 and is not
    encrypted.
  - Plain HTTP on port 80 stays open and can be attacked on the way.
  - There is no session resumption, so every connection pays a full
    handshake (an ECDSA signature and an x25519 key exchange).
  - A certificate valid for ten years may be refused where a shorter
    limit applies, for example Apple's 825 days; such a client needs a
    certificate with a shorter validity.
  - The private key lies on the disk beside everything else; with the
    encrypted volume of ADR 0026 it is protected like the other files.
