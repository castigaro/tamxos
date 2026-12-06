# M16 design – users and login

M16 adds users, permissions and TamFS 2 (ADR 0023) and runs first on the
second instance `tamxos-next`. Three agents work in parallel: F (TamFS 2),
G (users and SSH) and H (desktop login). This page is their contract.

## TamFS 2 (agent F: `kernel/fs.tmxl`, `kernel/fsdir.tmxl`, their tests)

- Format: magic `TAMFS002`, 4 KiB blocks, a superblock, the block bitmap,
  an inode table that is itself stored as a file and grows by whole blocks
  (no fixed limit on the number of files), inodes of 128 bytes with the
  kind (free, file, directory), the permission bits, the owner (`u32`
  user number), the size, a modification count from `fs_clock`, and
  extents (start block and length) in the inode plus an indirect extent
  block, so a file may grow to at least 1 GiB. A directory is a file of
  64-byte entries: inode number (`u32`), kind, name length and a name of
  up to 58 bytes. The root directory belongs to user 1.
- Permission bits are six bits written as two octal digits, owner then
  others: 4 read, 2 write, 1 search (execute). Defaults: files `64`
  (`rw-r--`), directories `75` (`rwxr-x`).
- Paths: components separated by `/`, a leading `/` optional, `.` and `..`
  resolved, components of 1 to 58 bytes without NUL and `/`, at most 255
  bytes in all.
- Credential: `fs_as(uid: u32, admin: bool)` sets the identity used by
  every following call, `fs_as_system()` restores user 0. The system and
  admins pass every check. Otherwise the owner bits apply when `uid` is
  the inode's owner, else the other bits: reading a file needs read,
  writing or truncating it needs write, creating, deleting or renaming an
  entry needs write on its directory, listing a directory needs read, and
  every directory along a path needs search.
- Existing procedures keep their signatures and meaning, now on real
  directories: `fs_read`, `fs_write`, `fs_size`, `fs_exists`,
  `fs_truncate`, `fs_delete`, `fs_rename`, `fs_count` and `fs_name` (all
  files, depth first, as full paths), `fs_free_blocks`, `fs_total_blocks`,
  `fs_format`, `fs_mount`, `fs_mounted`, `fs_sync`, `fs_selftest`, and the
  `fsdir_*` procedures that the shell and SFTP use. `fs_write` creates
  missing parent directories (owned by the caller, default bits) when the
  caller may write the nearest existing one, so `write` and `scp -r` work
  as before.
- New procedures:
  - `fs_stat(path: @u8, len: u64, out: @FsStat) -> bool` with `FsStat`
    holding `kind`, `size`, `owner`, `mode`, `stamp`;
  - `fs_mkdir`, `fs_rmdir` (empty directories only);
  - `fs_chmod(path, len, mode: u64) -> bool` (owner or admin),
    `fs_chown(path, len, uid: u32) -> bool` (admin);
  - `fs_list(path: @u8, len: u64, index: u64, out: @FsEntry) -> bool`,
    the `index`-th entry of a directory with name, kind, size, owner and
    mode;
  - `fs_error() -> u64` after a failed call, one of `FS_E_NOT_FOUND`,
    `FS_E_DENIED`, `FS_E_EXISTS`, `FS_E_NOT_EMPTY`, `FS_E_NO_SPACE`,
    `FS_E_NOT_DIR`, `FS_E_IS_DIR`, `FS_E_NAME`, and
    `fs_error_text(code) -> str`: "no such file or directory",
    "permission denied", "already exists", "directory not empty", "no
    space left", "not a directory", "is a directory", "invalid name".
- Add these procedures first, working on the current format where
  possible, so agent G can build against them; then switch the format.
- Upgrade: mounting a `TAMFS001` disk converts it in place. Data blocks
  stay, the new metadata goes into free blocks, the superblock is written
  last, flat names with `/` become directories, every inode belongs to
  user 1 with the default bits. The serial console reports
  `fs: upgraded TamFS 1 to 2 (N files, M directories)`.
- Write-through as today; a journal follows in M17.
- Tests: the existing file-system host tests keep passing; new cases for
  directories, more than 256 files, a file larger than 4 MiB, every
  permission rule with `fs_as`, every error code, and the upgrade of a
  TamFS 1 disk built in the test.

## Users and SSH (agent G)

- `kernel/crypto/pbkdf2.tmxl`: `pbkdf2_sha256(pw: @u8, pw_len: u64,
  salt: @u8, salt_len: u64, iterations: u64, out: @u8, out_len: u64)`,
  tested with the vectors of RFC 7914 section 11.
- Hash strings `pbkdf2-sha256$<iterations>$<32 hex digits of salt>$<64 hex
  digits of hash>`; `*` means no password. The default iteration count is
  a constant chosen from a measurement so that a check takes about 0.2 s
  on TamXOs; report the measurement.
- `kernel/users.tmxl`: `/etc/users` with lines `name:uid:role:home:hash`;
  names of 1 to 16 bytes from `a-z`, `0-9`, `_` and `-`, starting with a
  letter; the file belongs to user 0 with bits `60`, `/etc` to user 0
  with `75`. `users_init()` (boot, after the file system and `keys_load`)
  creates the file with `tam:1:admin:/:<hash>` when it is missing, the
  hash from `TAMXOS_PASSWORD` or `*`. API: `users_find(name, len) -> u32`
  (`USERS_NONE` when unknown), `users_info(uid, out: @UserInfo) -> bool`
  (name, role, home), `users_is_admin(uid) -> bool`,
  `users_check_password(uid, pw, len) -> bool`,
  `users_hash(uid, iterations: @u64, salt: @u8, hash: @u8) -> bool` (for
  the desktop challenge), `users_add`, `users_delete`, `users_set_hash`.
- `kernel/keys.tmxl`: `TAMXOS_PASSWORD` replaces `TAMXOS_PASSWORD_SHA256`;
  the old name is ignored with the message
  `keys: TAMXOS_PASSWORD_SHA256 is no longer used; set TAMXOS_PASSWORD`.
  `scripts/init-env.ps1` writes `TAMXOS_PASSWORD` (PBKDF2 through .NET's
  `Rfc2898DeriveBytes.Pbkdf2`), `-KeyOnly` writes `*`.
- Host key: a non-zero `TAMXOS_HOST_SEED` from fw_cfg wins, else
  `/etc/ssh/host_key` (32 bytes, user 0, bits `60`), else 32 bytes from
  the random pool written to that file. The `keys:` serial line names the
  source: `host key from fw_cfg`, `host key from disk`, `new host key`.
- SSH: the user name of the request is looked up; public keys come from
  `<home>/.ssh/authorized_keys` (only when the file belongs to that user
  or to an admin) and, for user 1, from `TAMXOS_AUTHORIZED_KEY`; a
  password is checked with `users_check_password`. An unknown user fails
  exactly like a wrong password. A session holds the user number, the
  admin flag and a working directory that starts at the home.
- Every session sets `fs_as` before it acts (a shell line, an scp or SFTP
  request, a compiler command) and `fs_as_system()` afterwards.
- Shell (`kernel/shell.tmxl`): a working directory per shell, relative paths
  resolved against it, a line buffer of 256 bytes; new commands `whoami`,
  `users`, `useradd <name> [<hash>]`, `userdel <name>`, `passwd [<name>]`
  (reads the new password twice without echo, at least 8 bytes), `chmod
  <bits> <path>`, `chown <user> <path>`, `mkdir`, `rmdir`, `cd [<path>]`,
  `pwd`, and `ls -l` (kind, bits, owner, size, name). Admins only:
  `install`, `netloss`, `useradd`, `userdel`, `chown`, `passwd` for
  another user. File errors print `fs_error_text`. For agent H:
  `shell_set_user(s: @Shell, uid: u32)` (sets user, admin flag and working
  directory, clears the line) and `shell_logout(s: @Shell)`.
- scp and SFTP run as the session's user, relative paths start at the
  home, SFTP's `realpath(".")` is the home.
- Tests: `pbkdf2_test.tmxl`, `users_test.tmxl`, the SSH and shell host tests;
  `kernel/tamxl/tests/front_test.tmxl` hard-codes the declaration counts of
  `kernel/ssh/ssh.tmxl` and `kernel/net/tcp.tmxl` – update them when those
  files change. Scripts: `init-env.ps1`, `auth-test.ps1`, and a new
  `scripts/users-test.ps1` (as `tam`: create a user with a hash computed
  locally and an `authorized_keys` with a throwaway key; as that user:
  `whoami`, `pwd`, a file in the home, "permission denied" for
  `/etc/users` and for writing outside the home, `ls -l`; then `userdel`).
  Every script takes `-Instance next`.

## Desktop login (agent H: `kernel/net/remote.tmxl`, `kernel/desktop.tmxl`, `clients/`)

- Protocol, after the server's INFO: the client sends LOGIN_USER (the
  name), the server answers LOGIN_CHALLENGE (iterations as big-endian
  `u32`, the 16-byte salt, a fresh 16-byte nonce from the random pool), the
  client sends LOGIN_PROOF (32 bytes), the server answers LOGIN_OK (the
  name) or LOGIN_FAIL. Proof = HMAC-SHA256 with the 32-byte PBKDF2 hash as
  key over the nonce followed by `tamxos-desktop-login`. Choose message
  numbers that do not clash with the existing ones and document them.
- An unknown user or one without a password gets a challenge whose salt is
  the first 16 bytes of an HMAC over the name with a secret drawn at boot,
  and then LOGIN_FAIL, so names cannot be probed. Three failures close
  the connection. Before LOGIN_OK a viewer receives no tiles and its keys
  and mouse events are ignored.
- The first viewer that logs in owns the desktop session: the terminal's
  shell runs as that user (`shell_set_user`). Further viewers must log in
  as the same user or as an admin. When the last viewer leaves, the
  desktop logs out (`shell_logout`).
- Browser client (`clients/web/index.html`): a login form and SHA-256,
  HMAC and PBKDF2 in plain JavaScript, since the Web Crypto API is not
  available over plain HTTP. No comments in the served file.
- Native viewer (`clients/native`, Rust, standard library only): PBKDF2
  in Rust; the user from `--user`, the password from the environment
  variable `TAMXOS_VIEW_PASSWORD` or a prompt.
- Tests: a host test of the challenge check; `scripts/desktop-test.ps1`
  and `scripts/native-test.ps1` create a temporary user over SSH as `tam`
  with a locally computed hash, log in, check the tiles, a refused wrong
  password and the cleanup.

## Lead

Deploys to `tamxos-next`, runs the suite there, writes the documentation
(manual of the shell commands, README, CONTRIBUTING.md, roadmap) in both
languages, and deploys to `tamxos` only after the merge.
