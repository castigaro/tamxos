# M12 design – storage and transfer

M12 adds an SFTP server, a directory view over TamFS with the shell
commands that use it, a block cache, more login keys with a configurable
password, and a better random source (ADR 0018). The ground rules of
`docs/kernel/m1-design.md` apply.

## Directory view and file operations (agent B)

`kernel/fs.tmxl`:

```
proc fs_rename(old: @u8, old_len: u64, new: @u8, new_len: u64) -> bool in any   -- file only; fails when old is absent, new exists or is not a valid name
proc fs_cache_hits() -> u64 in any
proc fs_cache_misses() -> u64 in any
```

Block cache in `fs_dev_read`/`fs_dev_write`: 256 entries of 4096 bytes,
direct mapped by the block's absolute first sector (`fs_base + block *
8`): the index is that sector divided by 8, modulo 256, the tag the full
sector, with a valid flag; a read hits or fills;
a write writes the device first and then updates the entry; `fs_format`
and `fs_mount` invalidate everything; a failed device write invalidates
the entry. The counters count `fs_dev_read` calls.

`kernel/fsdir.tmxl` (new), on top of `fs.tmxl`; a "path" is a byte string,
normalized first (empty and `.` segments dropped, `..` resolved, leading
`/` removed, trailing `/` removed; the root is the empty path):

```
const FSDIR_ENTRY_CAP: u64 = 256
record FsDirEntry name_start: u32 name_len: u32 is_dir: bool size: u64 end    -- name relative to the listed directory
record FsDirList count: u64 entries: [FsDirEntry; 256] names: [u8; 16384] end
proc fsdir_normalize(path: @u8, len: u64, out: @u8, cap: u64) -> u64 in any   -- returns the length, FSDIR_BAD when invalid (more than 55 bytes, `..` above the root)
proc fsdir_is_dir(p: @u8, len: u64) -> bool in any          -- root, an in-memory directory, or a prefix of a file name followed by `/`
proc fsdir_is_file(p: @u8, len: u64) -> bool in any
proc fsdir_list(p: @u8, len: u64, out: @FsDirList) -> bool in any   -- immediate children, directories first in first-seen order, then files in inode order; false when p is not a directory
proc fsdir_mkdir(p: @u8, len: u64) -> bool in any           -- false when a file or directory of that name exists or the table (64) is full
proc fsdir_rmdir(p: @u8, len: u64) -> bool in any           -- only an empty directory (in-memory entry with no files under it)
proc fsdir_rename(old: @u8, old_len: u64, new: @u8, new_len: u64) -> bool in any   -- a file, or every file under a directory; checks all new names (length, collisions) before renaming anything
proc fsdir_remove_tree(p: @u8, len: u64) -> u64 in any      -- removes every file under the directory, returns the count
```

Shell (`kernel/shell.tmxl`): `ls` unchanged (all files, full names);
`ls <prefix>` lists the files whose names start with the prefix, same
format and summary line; `rm -r <dir>` answers `removed <n> files`; `mv
<old> <new>` renames a file or a directory (`moved <old> to <new>`, or
`mv failed`); `df` prints a second line `cache: <hits> hits, <misses>
misses`. Help lines for the new forms.

Tests: `kernel/tests/fs_test.tmxl` (rename, the cache counters and
coherence after writes, format and remount), new
`kernel/tests/fsdir_test.tmxl` (normalization, the directory view, mkdir,
rmdir, rename of files and trees with the collision check, remove_tree,
listing order and the entry cap), `shell_test.tmxl` (the new commands).

## SFTP server (agent A)

`kernel/ssh/sftp.tmxl` (new): `record SftpSession` with a packet buffer of
65536 bytes, the assembled length, a handle table of 8 entries (kind:
none, file or directory; the normalized path; for files the open flags;
for directories a `FsDirList` snapshot – two directory handles at most,
share the snapshots between them) and an output hook like the scp
session:

```
proc sftp_begin(s: @SftpSession, write: proc(@u8, u64)) in any
proc sftp_feed(s: @SftpSession, c: u8) in any       -- assembles packets and answers each complete one through the hook
proc sftp_failed(s: @SftpSession) -> bool in any    -- a malformed packet or a packet longer than the buffer
```

Protocol: uint32 length, byte type, uint32 request id (except INIT and
VERSION), fields as in the draft. INIT → VERSION 3 without extensions.
Status codes OK 0, EOF 1, NO_SUCH_FILE 2, PERMISSION_DENIED 3, FAILURE 4,
BAD_MESSAGE 5, OP_UNSUPPORTED 8, with an English message and an empty
language tag. Attributes: flags SIZE | PERMISSIONS | ACMODTIME; files
`0100644` with their size, directories `040755` with size 0, times 0.
OPEN: READ, WRITE, APPEND, CREAT, TRUNC, EXCL as in the draft (CREAT
with TRUNC truncates or creates through `fs_truncate`; EXCL fails when
the file exists; WRITE without CREAT fails on a missing file); handles
are 4-byte strings. READ answers DATA with at most 32768 bytes or EOF.
WRITE stores at the offset with `fs_write` (FAILURE when the file system
refuses, for example beyond the maximum size). READDIR answers NAME
with all remaining entries of the snapshot that fit 32768 bytes, then
EOF; the long name is `drwxr-xr-x    1 tam      tam             0 Jan  1  1970 name` or
`-rw-r--r--    1 tam      tam      <size right-aligned in 8> Jan  1  1970 name`.
REALPATH answers one name: `/` plus the normalized path (`/` for the
root), attributes of a directory or file when it exists, else empty
attributes. STAT and LSTAT answer ATTRS or NO_SUCH_FILE; SETSTAT and
FSETSTAT succeed without changes when the target exists (truncation by
SIZE is applied for files). MKDIR, RMDIR, REMOVE (files only) and
RENAME map to the directory view.

`kernel/ssh/ssh.tmxl`: the channel request `subsystem` with the name `sftp`
starts an `SftpSession` on the session (a flag next to `scp_active`,
mutually exclusive with shell, exec and scp); channel data feeds
`sftp_feed` the way scp input is fed (input queue, window credit); the
channel ends when the client sends EOF. Other subsystem names answer
failure.

Tests: `kernel/ssh/tests/sftp_test.tmxl` on a RAM disk: INIT/VERSION, a
full upload (OPEN CREAT|TRUNC|WRITE, WRITE in pieces, CLOSE) and
download (OPEN READ, READ to EOF), STAT of files and directories,
REALPATH of `.`, `/`, `a/../b`, OPENDIR/READDIR with directories and
files and the long names, MKDIR/RMDIR, RENAME of a file and a directory,
REMOVE, errors (missing file, bad handle, unsupported operation,
truncated packet), and packets fed byte by byte and in one piece.
`scripts/sftp-test.ps1`: with the stock client, `scp` without `-O` up and
down with a hash comparison, `scp -r` of a small tree without `-O`, and
an `sftp -b` batch (mkdir, put, ls, rename, get, rm, rmdir) checking the
output.

## Login and entropy (agent C)

- `.env`: `TAMXOS_AUTHORIZED_KEY` may hold several 64-digit keys
  separated by whitespace (the generated file holds them back to back);
  new `TAMXOS_PASSWORD_SHA256` (64 hex digits, all zeros disables
  password login), mapped in `tamxos.toml` `[generated]` to
  `kernel/keys/password_sha256.bin`, passed as a Docker build argument
  (`docker/Dockerfile`, `docker/compose.yml`), added by
  `scripts/init-env.ps1` when missing (default: the SHA-256 of `tamxos`,
  so nothing changes for existing setups; `-Password <text>` sets
  another, `-KeyOnly` writes zeros), `.env.example` updated.
  `kernel/main.tmxl`'s `kernel_embed_fallback` serves the new file to the
  compiler on TamXOs.
- `kernel/net/base64.tmxl`: `base64_decode(src: @u8, len: u64, out: @u8,
  cap: u64) -> u64` (returns the length, `BASE64_BAD` on invalid input,
  padding accepted).
- `kernel/ssh/kex.tmxl`, new procedures (the old ones stay as thin
  wrappers until the lead rewires `ssh.tmxl`):

  ```
  proc kex_key_allowed(pk: @u8, len: u64) -> bool in any          -- an embedded key, or an ssh-ed25519 line of .ssh/authorized_keys
  proc kex_verify_signature_for(pk: @u8, sig: @u8, data: @u8, len: u64) -> bool in any
  proc kex_password_enabled() -> bool in any
  proc kex_password_ok(p: @u8, len: u64) -> bool in any            -- SHA-256 of the offered password equals the embedded hash
  proc kex_auth_methods() -> str in any                            -- "publickey,password" or "publickey"
  ```

  `.ssh/authorized_keys` is read through `fs_read` (at most 16 KiB) on
  every check; lines that are empty, start with `#`, or are not
  `ssh-ed25519 <base64>` are skipped; the decoded blob must be string
  `ssh-ed25519` plus a 32-byte string.
- `kernel/ssh/random.tmxl`: `random_init` mixes 64 `rdrand` values when
  CPUID leaf 1 reports it (ECX bit 30), otherwise 256 jitter samples
  (the low byte of the difference of two time-stamp counter reads around
  a short loop); `random_reseed()` mixes 4 `rdrand` values (or 16 jitter
  samples) and is called by the key exchange before generating its
  ephemeral key; `random_source() -> u64` (1 rdrand, 0 jitter);
  `random_selftest()`; the instructions come from an `asm proc` with
  `cpuid` and `rdrand` (encoded with `db` if the encoder lacks it), retrying
  `rdrand` until the carry flag is set, at most 10 times. `main.tmxl` logs
  `kernel: random pool seeded from the hardware source` (or `from timing
  jitter`; since 1.19.0, when the Pi's RNG200 came as a second source,
  the line no longer names `rdrand`) and
  adds the self-test `random`.
- Tests: `kernel/net/tests/base64_test.tmxl` (new or extended: RFC 4648
  vectors, padding, invalid input), a kex host test for the
  `authorized_keys` parser on a RAM disk (valid line, comment, wrong
  type, bad base64, several keys) and the password hash;
  `scripts/auth-test.ps1`: generates a temporary Ed25519 key with
  `ssh-keygen`, shows that it cannot log in, uploads its public key to
  `.ssh/authorized_keys` with `scp`, logs in with it, removes the file,
  and shows that it is refused again.

## Lead

Rewires `ssh.tmxl`'s user authentication to the new `kex_*` procedures
(the method list, the key check per offered key, the signature with the
offered key, the password hash) and removes `SSH_PASSWORD`; measures
`build tamxos.toml` on TamXOs before and after the cache; runs the
server suite plus `sftp-test.ps1` and `auth-test.ps1`; docs (README,
CONTRIBUTING.md, roadmap, German pages).
