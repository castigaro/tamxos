*Deutsche Fassung von [docs/kernel/m3-design.md](../../kernel/m3-design.md); das englische Original ist maßgeblich.*

# M3-Entwurf – SSH-Server

Der Vertrag zwischen den M3-Modulen. Die Kryptografie liegt unter
`kernel/crypto/`, das Protokoll unter `kernel/ssh/`, die Shell in
`kernel/shell.tmxl`. Es gelten die Grundregeln aus `docs/de/kernel/m1-design.md`
(keine Ausgabe außerhalb von `_print`-Prozeduren, Host-Tests, Englisch,
statische Puffer). Host-Tests nutzen `cargo run --release -- run <test.tmxl>`
aus `seed/`.

## Ziel

`ssh -p 2222 tam@<homeserver>` mit dem Passwort `tamxos` erreicht die
TamXOs-Shell. Vom Server angebotene Algorithmen:

| Zweck | Name |
| --- | --- |
| Schlüsselaustausch | `curve25519-sha256`, `curve25519-sha256@libssh.org` |
| Host-Schlüssel | `ssh-ed25519` |
| Cipher | `chacha20-poly1305@openssh.com` |
| MAC | `hmac-sha2-256` (ausgehandelt, bei der AEAD-Cipher ungenutzt) |
| Kompression | `none` |

Der Host-Schlüssel wird aus einem 32-Byte-Seed abgeleitet, der im Image
eingebettet ist (`kernel/keys/host_seed.bin`); er ist konstruktionsbedingt
öffentlich, was für ein Forschungssystem in einem LAN akzeptabel und in
ADR 0007 dokumentiert ist.

## Konventionen

- Byte-Puffer sind `@u8` plus eine `u64`-Länge; Ausgaben werden in vom
  Aufrufer bereitgestellte Puffer fester Größe geschrieben (32-Byte-Digests,
  64-Byte-Signaturen, 16-Byte-Tags).
- Hash-Zustände sind Records, die der Aufrufer anlegt (als lokales
  `var s: Sha256` oder als Static); `_init`, `_update`, `_final` arbeiten auf
  `@Sha256`.
- Feldelemente und Limbs sind `i64` in lokalen Arrays, wie in TweetNaCl:
  nirgends wird 128-Bit-Arithmetik gebraucht.
- Jedes Modul hält seinen Arbeitsspeicher in Statics oder Lokalen; nichts
  nutzt den Heap.
- Konstante Laufzeit ist ein späteres Ziel (`secret@`); für M3 ist einfacher
  Code akzeptabel, aber keine geheimnisabhängigen Tabellenzugriffe oder
  Verzweigungen, wo der Referenzcode sie vermeidet.

## crypto/sha2.tmxl (agent A)

```
record Sha256  state: [u32; 8]  buf: [u8; 64]   buf_len: u64  total: u64 end
record Sha512  state: [u64; 8]  buf: [u8; 128]  buf_len: u64  total: u64 end

proc sha256_init(s: @Sha256) in any
proc sha256_update(s: @Sha256, data: @u8, len: u64) in any
proc sha256_final(s: @Sha256, out: @u8) in any          -- 32 bytes
proc sha256(data: @u8, len: u64, out: @u8) in any
proc sha512_init(s: @Sha512) in any
proc sha512_update(s: @Sha512, data: @u8, len: u64) in any
proc sha512_final(s: @Sha512, out: @u8) in any          -- 64 bytes
proc sha512(data: @u8, len: u64, out: @u8) in any
proc hmac_sha256(key: @u8, key_len: u64, data: @u8, len: u64, out: @u8) in any
```

Testvektoren: FIPS 180 („abc“, „“, die Nachrichten mit 56 und 112 Byte; eine
Million „a“ darf auf 100 000 verkürzt werden, mit dem bekannten Digest, den der
Agent aus einer vertrauenswürdigen Quelle berechnet), RFC-4231-HMAC-Fälle 1–4.

## crypto/x25519.tmxl und crypto/ed25519.tmxl (agent B)

```
proc x25519(out: @u8, scalar: @u8, point: @u8) in any   -- 32 bytes each
proc x25519_base(out: @u8, scalar: @u8) in any          -- scalar times the base point 9
proc ed25519_public_key(pk: @u8, seed: @u8) in any      -- 32-byte seed to 32-byte key
proc ed25519_sign(sig: @u8, msg: @u8, len: u64, seed: @u8, pk: @u8) in any   -- 64-byte signature
proc ed25519_verify(sig: @u8, msg: @u8, len: u64, pk: @u8) -> bool in any
```

Eine Portierung der Feld- und Gruppenarithmetik von TweetNaCl (`gf` = 16 Limbs
aus `i64`, `car25519`, `sel25519`, `pack25519`, `unpack25519`, `A`, `Z`, `M`,
`S`, `inv25519`, `pow2523`, `add`, `cswap`, `pack`, `scalarmult`,
`scalarbase`, `modL`, `reduce`, `unpackneg`). Ed25519 nutzt `sha512` aus
`sha2.tmxl`. Testvektoren: RFC 7748 Abschnitt 5.2 und Abschnitt 6.1
(Alice/Bob), RFC 8032 Abschnitt 7.1 Tests 1 bis 3, dazu ein
Signieren-dann-Verifizieren-Rundlauf und eine abgelehnte manipulierte
Signatur.

## crypto/chacha20.tmxl und crypto/poly1305.tmxl (agent C)

```
proc chacha20_block(key: @u8, w12: u32, w13: u32, w14: u32, w15: u32, out: @u8) in any  -- 64 bytes
proc chacha20_xor(key: @u8, counter: u64, nonce: @u8, data: @u8, len: u64) in any
proc chacha20_xor_ietf(key: @u8, counter: u32, nonce: @u8, data: @u8, len: u64) in any
proc poly1305_mac(key: @u8, data: @u8, len: u64, tag: @u8) in any   -- 32-byte key, 16-byte tag
```

`chacha20_xor` ist die ursprüngliche Cipher mit einem 64-Bit-Blockzähler
(Wörter 12 und 13, Little-Endian) und einer 8-Byte-Nonce (Wörter 14 und 15,
Little-Endian aus den Bytes gelesen); `chacha20_xor_ietf` ist RFC 8439
(32-Bit-Zähler in Wort 12, 12-Byte-Nonce in den Wörtern 13 bis 15).
Testvektoren: RFC 8439 Abschnitte 2.3.2, 2.4.2 (Verschlüsselung), 2.5.2
(Poly1305), 2.8.2 (AEAD-Konstruktion, im Test aus den Primitiven
zusammengesetzt) und der ursprüngliche ChaCha20-Test (Schlüssel und Nonce nur
aus Nullen, Zähler 0, die ersten 64 Bytes des Schlüsselstroms).

## shell.tmxl (agent D)

```
record Shell ... end                                       -- one instance per owner
proc shell_new(s: @Shell, write: proc(@u8, u64)) in any   -- clears the state, sets the output hook
proc shell_start(s: @Shell) in any                         -- prints the banner and the prompt
proc shell_feed(s: @Shell, c: u8) in any                   -- one input byte from the terminal
proc shell_exited(s: @Shell) -> bool in any
proc shell_reset(s: @Shell) in any
```

Zeilenorientiert, spiegelt getippte Zeichen zurück, behandelt Backspace (8 und
127) und CR (13) als Zeilenende und schreibt Zeilenenden als `\r\n`. Befehle:
`help`, `version`, `uptime` (Ticks und Sekunden aus `arch_ticks()`), `mem`
(`pmm_free_frames`, `pmm_total_frames`, `heap_used`, `heap_free`), `net` (die
Zähler der Schichten von `net.tmxl`), `pci` (`pci_count` und die Gerätetabelle
über `pci_device`), `echo <text>`, `ticks`, `clear` (ANSI `\x1b[2J\x1b[H`),
`exit`. Unbekannte Befehle werden mit `unknown command: <x>` beantwortet. Die
Ausgabe läuft nur über den Hook der Instanz. Host-Test mit einem mitschneidenden
Hook: Zeilen einspeisen, den zurückgespiegelten Text und die Antworten prüfen.
Seit dem Aufräumen nach M5 ist die Shell instanzbasiert (SSH-Sitzungen und
Desktop besitzen je eine); davor teilten sich alle eine einzige statische
Shell.

## kernel/ssh (lead)

- `wire.tmxl`: Leser und Schreiber für die SSH-Wire-Typen auf einem Byte-Puffer
  (byte, boolean, uint32, string, mpint, name-list).
- `random.tmxl`: ein SHA-256-Pool, gespeist aus `rdtsc` und Paket-Timing;
  `random_bytes(out: @u8, len: u64)`.
- `packet.tmxl`: binäres Paketprotokoll, im Klartext und mit
  `chacha20-poly1305@openssh.com` (K_2 = key[0..32] für die Nutzlast, K_1 =
  key[32..64] für die Länge, Nonce = Paket-Sequenznummer als 8 Bytes
  Big-Endian, Poly1305-Schlüssel = die ersten 32 Bytes des K_2-Blocks mit
  Zähler 0, Nutzlast-Schlüsselstrom ab Zähler 1, Tag über verschlüsselte Länge
  und Nutzlast).
- `transport.tmxl`: Versionsaustausch, KEXINIT, `KEX_ECDH_INIT/REPLY`,
  Austauschhash, NEWKEYS, Schlüsselableitung (RFC 4253 Abschnitt 7.2 mit
  SHA-256).
- `userauth.tmxl`: Dienst `ssh-userauth`, Methode `password` für den Benutzer
  `tam`, alles andere wird mit der Methodenliste abgelehnt.
- `connection.tmxl`: ein Sitzungskanal, `pty-req`, `shell`, `window-change`,
  Daten in beide Richtungen mit Fensterbuchführung, `eof`, `close`,
  `exit-status`.
- `ssh.tmxl`: Server-Zustandsautomat, aus `net_poll` über die TCP-API auf
  Port 22 getrieben; jeweils eine Sitzung.
