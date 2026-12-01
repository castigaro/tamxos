# ADR 0007 – SSH server: algorithms, host key and the research login

Status: accepted (M3)

## Context

The roadmap asks for an SSH-compatible server so that a stock `ssh` client
reaches the kernel shell. Everything has to be written in TamXL: the
hashes, the curve arithmetic, the stream cipher, the MAC and the protocol.

## Decision

- One algorithm per purpose: `curve25519-sha256` for the key exchange,
  `ssh-ed25519` for the host key, `chacha20-poly1305@openssh.com` for the
  cipher (the MAC name list carries `hmac-sha2-256`, unused with the AEAD
  cipher), `none` for compression.
- The curve arithmetic follows TweetNaCl (16 limbs of `i64`), which needs
  no 128-bit multiplication and therefore no new intrinsics; SHA-2,
  ChaCha20 and Poly1305 use 32- and 64-bit words with 26-bit limbs for the
  MAC. Speed is irrelevant at login frequency.
- The host key is derived from a 32-byte seed that the build embeds into
  the image. The seed lives in the untracked `.env` (`TAMXOS_HOST_SEED`,
  created by `scripts/init-env.ps1`) and is written to the gitignored
  `kernel/keys/host_seed.bin` by `tamxlc build`; the deploy script copies the
  `.env` to the server. No key material is committed. The first seed was
  committed by mistake in PR #5 and replaced; treat it as burned.
- Authentication (since the M5 cleanup): `publickey` with `ssh-ed25519`
  against the one authorized key from the untracked `.env`
  (`TAMXOS_AUTHORIZED_KEY`, filled by `scripts/init-env.ps1` from the
  developer's public key file), and `password` with the fixed password
  `tamxos` as the fallback. The research-mode method `none` is switched
  off (`SSH_ALLOW_NONE_AUTH`). Rekeying initiated by the client is handled:
  the session keeps its id and channel while the keys are renegotiated.
- Randomness comes from a SHA-256 pool stirred with the time-stamp counter
  at boot and on packet arrival. It is not a cryptographic generator; the
  ephemeral keys it produces are good enough for a system whose host key is
  public anyway.
- One session at a time, one channel per session. Client-initiated
  rekeying (OpenSSH asks after an hour or a gigabyte) runs the key exchange
  again on the live session; the server never initiates one.

## Consequences

- `ssh -p 2222 tam@<host>` works with an unmodified OpenSSH client, both
  for `exec` commands and interactive pseudo-terminal sessions.
- Only the holder of the authorized key or the fixed password can log in;
  the password fallback is still a switch in `ssh.tmxl` for a later key-only
  mode.
- Several sessions, more than one authorized key and a real entropy source
  are follow-up work, as is constant-time arithmetic through the planned
  `secret@` space.
- Since M6c a second client is closed at once while a session is active
  (the client sees "connection closed" and can retry), and TCP connections
  are generation-counted handles, so a server never mistakes a reused slot
  for its own connection.
