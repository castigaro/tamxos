# ADR 0018 – SFTP, a directory view over TamFS, and the login configuration

Status: accepted (M12)

## Context

Since OpenSSH 9 the stock `scp` speaks SFTP; TamXOs only understood the
legacy scp protocol, so every copy needed `scp -O`. TamFS is flat (names
with `/`), the shell lists all files at once, and there is no rename.
The login accepts one Ed25519 key from the `.env` and a password that is
written in the public source. The SSH random pool is stirred only from
the time-stamp counter.

## Decision

- An SFTP version 3 server (draft-ietf-secsh-filexfer-02, the version
  OpenSSH speaks) runs on a session channel after a `subsystem sftp`
  request. It implements the operations the stock `sftp` and `scp`
  clients use: open, close, read, write, stat, lstat, fstat, setstat,
  fsetstat, opendir, readdir, remove, mkdir, rmdir, realpath, rename.
  Symbolic links and extensions answer "operation unsupported".
- Directories are a view, not a structure: a path is a directory when it
  is the root or a prefix of some file name followed by `/`. `mkdir`
  records a directory in memory until `rmdir` removes it or the system
  restarts. Renaming or removing a directory renames or removes
  every file under it. The shell gains `ls <prefix>`, `rm -r <dir>` and
  `mv <old> <new>`; `ls` without an argument stays the flat list.
- The file system caches 256 blocks (1 MiB) of device reads, direct
  mapped and written through, which serves the compiler's repeated
  reads of the same sources.
- Login keys come from the `.env` (one or more whitespace-separated
  keys in `TAMXOS_AUTHORIZED_KEY`) and from the file
  `.ssh/authorized_keys` on the disk in OpenSSH format (`ssh-ed25519`
  lines), so a key can be added without rebuilding the kernel. The
  password is no longer in the source: the `.env` holds
  `TAMXOS_PASSWORD_SHA256`, the SHA-256 of the password, and all zeros
  switch password login off.
- The random pool is seeded at boot from `rdrand` when the processor
  has it and from timing jitter of the time-stamp counter otherwise, and
  is reseeded before every key exchange.

## Consequences

- `scp`, `scp -r` and `sftp` work with their defaults; the legacy scp
  path stays for `scp -O`.
- Empty directories created over SFTP are not persistent; TamFS stays a
  flat file system with no directory records.
- Everyone who can write `.ssh/authorized_keys` can add a login; that is
  everyone who can log in already, which matches the trust model of a
  single-user research system.
- The image built on TamXOs embeds the same key and password files as
  the seed's build, through the kernel's own copies.
