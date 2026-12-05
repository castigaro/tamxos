# M3 design – SSH server

The contract between the M3 modules. Crypto lives under `kernel/crypto/`,
the protocol under `kernel/ssh/`, the shell in `kernel/shell.tmxl`. The
ground rules of `docs/kernel/m1-design.md` apply (no printing outside
`_print` procedures, host tests, English, static buffers). Host tests use
`cargo run --release -- run <test.tmxl>` from `seed/`.

## Target

`ssh -p 2222 tam@<homeserver>` with the password `tamxos` reaches the
TamXOs shell. Algorithms offered by the server:

| Purpose | Name |
| --- | --- |
| key exchange | `curve25519-sha256`, `curve25519-sha256@libssh.org` |
| host key | `ssh-ed25519` |
| cipher | `chacha20-poly1305@openssh.com` |
| MAC | `hmac-sha2-256` (negotiated, unused with the AEAD cipher) |
| compression | `none` |

The host key is derived from a 32-byte seed embedded in the image
(`kernel/keys/host_seed.bin`); it is public by construction, which is
acceptable for a research system on a LAN and documented in ADR 0007.

## Conventions

- Byte buffers are `@u8` plus a `u64` length; outputs are written into
  caller-provided buffers of fixed size (32-byte digests, 64-byte
  signatures, 16-byte tags).
- Hash states are records the caller allocates (as a local `var s: Sha256`
  or a static); `_init`, `_update`, `_final` work on `@Sha256`.
- Field elements and limbs are `i64` in local arrays, as in TweetNaCl: no
  128-bit arithmetic is needed anywhere.
- Every module keeps its scratch space in statics or locals; nothing uses
  the heap.
- Constant time is a goal for later (`secret@`); for M3 plain code is
  acceptable, but no secret-dependent table lookups or branches where the
  reference code avoids them.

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

Test vectors: FIPS 180 ("abc", "", the 56-byte and 112-byte messages, one
million "a" may be shortened to 100 000 with the known digest computed by
the agent from a trusted source), RFC 4231 HMAC cases 1–4.

## crypto/x25519.tmxl and crypto/ed25519.tmxl (agent B)

```
proc x25519(out: @u8, scalar: @u8, point: @u8) in any   -- 32 bytes each
proc x25519_base(out: @u8, scalar: @u8) in any          -- scalar times the base point 9
proc ed25519_public_key(pk: @u8, seed: @u8) in any      -- 32-byte seed to 32-byte key
proc ed25519_sign(sig: @u8, msg: @u8, len: u64, seed: @u8, pk: @u8) in any   -- 64-byte signature
proc ed25519_verify(sig: @u8, msg: @u8, len: u64, pk: @u8) -> bool in any
```

A port of the TweetNaCl field and group arithmetic (`gf` = 16 limbs of
`i64`, `car25519`, `sel25519`, `pack25519`, `unpack25519`, `A`, `Z`, `M`,
`S`, `inv25519`, `pow2523`, `add`, `cswap`, `pack`, `scalarmult`,
`scalarbase`, `modL`, `reduce`, `unpackneg`). Ed25519 uses `sha512` from
`sha2.tmxl`. Test vectors: RFC 7748 section 5.2 and section 6.1 (Alice/Bob),
RFC 8032 section 7.1 tests 1 to 3, plus a sign-then-verify round trip and a
rejected tampered signature.

## crypto/chacha20.tmxl and crypto/poly1305.tmxl (agent C)

```
proc chacha20_block(key: @u8, w12: u32, w13: u32, w14: u32, w15: u32, out: @u8) in any  -- 64 bytes
proc chacha20_xor(key: @u8, counter: u64, nonce: @u8, data: @u8, len: u64) in any
proc chacha20_xor_ietf(key: @u8, counter: u32, nonce: @u8, data: @u8, len: u64) in any
proc poly1305_mac(key: @u8, data: @u8, len: u64, tag: @u8) in any   -- 32-byte key, 16-byte tag
```

`chacha20_xor` is the original cipher with a 64-bit block counter (words 12
and 13, little-endian) and an 8-byte nonce (words 14 and 15 read
little-endian from the bytes); `chacha20_xor_ietf` is RFC 8439 (32-bit
counter in word 12, 12-byte nonce in words 13 to 15). Test vectors: RFC
8439 sections 2.3.2, 2.4.2 (encryption), 2.5.2 (Poly1305), 2.8.2 (AEAD
construction assembled in the test from the primitives), and the original
ChaCha20 test (all-zero key and nonce, counter 0, first 64 bytes of
keystream).

## shell.tmxl (agent D)

```
record Shell ... end                                       -- one instance per owner
proc shell_new(s: @Shell, write: proc(@u8, u64)) in any   -- clears the state, sets the output hook
proc shell_start(s: @Shell) in any                         -- prints the banner and the prompt
proc shell_feed(s: @Shell, c: u8) in any                   -- one input byte from the terminal
proc shell_exited(s: @Shell) -> bool in any
proc shell_reset(s: @Shell) in any
```

Line-oriented, echoes typed characters, handles backspace (8 and 127) and
CR (13) as end of line, writes `\r\n` line endings. Commands: `help`,
`version`, `uptime` (ticks and seconds from `arch_ticks()`), `mem`
(`pmm_free_frames`, `pmm_total_frames`, `heap_used`, `heap_free`), `net`
(the counters of `net.tmxl`'s layers), `pci` (`pci_count` and the device
table through `pci_device`), `echo <text>`, `ticks`, `clear` (ANSI
`\x1b[2J\x1b[H`), `exit`. Unknown commands answer `unknown command: <x>`.
Output goes only through the instance's hook. Host test with a capturing
hook: feed lines, check the echoed text and the answers. Since the M5
cleanup the shell is instance-based (SSH sessions and the desktop each
own one); before, a single static shell was shared.

## kernel/ssh (lead)

- `wire.tmxl`: readers and writers for the SSH wire types on a byte buffer
  (byte, boolean, uint32, string, mpint, name-list).
- `random.tmxl`: a SHA-256 pool fed from `rdtsc` and packet timing;
  `random_bytes(out: @u8, len: u64)`.
- `packet.tmxl`: binary packet protocol, plain and with
  `chacha20-poly1305@openssh.com` (K_2 = key[0..32] for the payload, K_1 =
  key[32..64] for the length, nonce = packet sequence number as 8 bytes
  big-endian, Poly1305 key = first 32 bytes of the K_2 block with counter 0,
  payload keystream from counter 1, tag over encrypted length and payload).
- `transport.tmxl`: version exchange, KEXINIT, `KEX_ECDH_INIT/REPLY`,
  exchange hash, NEWKEYS, key derivation (RFC 4253 section 7.2 with
  SHA-256).
- `userauth.tmxl`: `ssh-userauth` service, methods `password` for user `tam`,
  everything else rejected with the method list.
- `connection.tmxl`: one session channel, `pty-req`, `shell`, `window-change`,
  data in both directions with window accounting, `eof`, `close`,
  `exit-status`.
- `ssh.tmxl`: server state machine driven from `net_poll` through the TCP
  API on port 22; one session at a time.
