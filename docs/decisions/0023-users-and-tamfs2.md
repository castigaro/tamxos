# ADR 0023 – Users, permissions and TamFS 2

Status: accepted (M16)

## Context

TamXOs has one login name, `tam`, a password stored as an unsalted SHA-256
and a flat file system with 256 fixed slots and no owners. A real PC has a
local screen and several ways in, and its disk is a thousand times larger
than the container's. The browser desktop has no login at all.

## Decision

- Users live in `/etc/users`, one line per user: name, number, role
  (`admin` or `user`), home directory and password hash. Number 0 is the
  system itself and never logs in; the first admin is `tam` with number 1
  and the home `/`, so existing paths and scripts keep working. New users
  get `/home/<name>`.
- Passwords are stored as PBKDF2-HMAC-SHA256 with a random 16-byte salt
  per user and an iteration count chosen so that a login takes about
  0.2 s on TamXOs: `pbkdf2-sha256$<iterations>$<salt>$<hash>` in hex. The
  `.env` carries such a string as `TAMXOS_PASSWORD`; it seeds `tam` when
  `/etc/users` does not exist yet.
- TamFS 2 replaces the flat table: real directories, an inode table that
  grows as a file, extents for large files, and an owner and permission
  bits per inode (read, write and search for the owner and for others).
  Admins and the system pass every check. A disk in the old format is
  upgraded in place when it is mounted: the data blocks stay where they
  are and the superblock switches last.
- The file system enforces the permissions itself, for the credential the
  caller sets before it acts on behalf of a session (`fs_as`). The shell,
  scp, SFTP and the compiler commands therefore need no checks of their
  own.
- The SSH host key comes from fw_cfg when the container passes one,
  otherwise from `/etc/ssh/host_key`, which the first boot writes from the
  random pool.
- The desktop asks for a user and a password. The browser and the native
  viewer compute the PBKDF2 hash themselves and prove it with an HMAC over
  a fresh challenge, so the password never crosses the network. The stored
  hash is therefore enough to log in to the desktop; it never leaves
  `/etc/users`, which only the system and admins can read.

## Consequences

- Every session runs with the rights of its user; a user sees and changes
  only what the permissions allow.
- The desktop session belongs to the first user who logs in; further
  viewers must log in as that user or as an admin.
- Without TLS (M17) the desktop's pictures and keys still cross the
  network in clear; only the password does not.
