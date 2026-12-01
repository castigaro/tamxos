# Users and rights

Every login, every file and every shell command belongs to a user. This
page describes the users, their roles and passwords, the keys they log in
with, and the values in the `.env` that the server starts TamXOs with.

## Users

The users live in the text file `/etc/users`, one line per user:

```
tam:1:admin:/:pbkdf2-sha256$40000$<salt>$<hash>
bob:1000:user:/home/bob:*
```

| Field | Content |
| --- | --- |
| name | 1 to 16 bytes of `a`–`z`, `0`–`9`, `_` and `-`, starting with a letter |
| number | the user number that owns files, from 1 to 4294967294 |
| role | `admin` or `user` |
| home | the absolute path a session starts in |
| hash | the password as a PBKDF2 hash string, or `*` for no password |

- Number 0 is the system itself. It owns `/etc` and `/home` and never logs
  in; `ls -l` shows it as `system`.
- `tam` is user 1, an admin with the home `/`, so the paths of earlier
  rounds keep working. `tam` cannot be deleted.
- New users get the numbers from 1000 on and the home `/home/<name>`.
- `/etc/users` belongs to the system with the bits `60`: only the system
  and admins may read or write it. `/etc` belongs to the system with the
  bits `75`.
- TamXOs reads the file at every lookup, so a change counts at once. A line
  it cannot parse is skipped and kept; a line with a malformed hash counts
  as one without a password.

The shell commands `users`, `useradd`, `userdel` and `passwd` manage the
file ([shell.md](shell.md#users)). There is no command for the role: an
admin who wants a second admin edits the role in `/etc/users`, for example
by copying the file down with `scp`, changing `user` to `admin` and copying
it back. Keep the line of `tam` intact while doing so.

### The first boot

When TamXOs boots and finds no `/etc/users`, it creates the file with the
single line `tam:1:admin:/:<hash>`, the hash taken from `TAMXOS_PASSWORD`
in the `.env`, or `*` when that is unset. The serial console (`docker logs
tamxos`) reports it:

```
users: created /etc/users with tam, password from TAMXOS_PASSWORD
```

or `users: created /etc/users with tam, no password`. A system installed
from a stick (M52b) gets the owner named at the install instead: the
first admin, number 1 with the home `/`, has that name and its hash
(`users: created /etc/users with <name> from the install`;
[install.md](install.md#4-install)). Later boots report
the count, and every boot measures one password check:

```
users: 2 users in /etc/users
users: a password check takes 240 ms (40000 iterations)
```

## Roles

Admins pass every permission check of the file system: they read and write
every file, `/etc/users` and the host key included. In addition only
admins may

- `useradd`, `userdel` and `chown`;
- `passwd <name>` for another user;
- `install` a kernel into the boot area and `test` kernel code;
- `netloss`, the switch that drops network packets on purpose;
- join the desktop session of another user ([login.md](login.md#who-may-use-the-desktop)).

Every user may log in, work with the files the permissions allow, change
the own password, and use `parse`, `check`, `build` and `run`.

What the permissions do not cover: `run` executes a program inside the
kernel. Its checks protect against mistakes, not against a hostile program,
which can switch them off and then act with the rights of the kernel
([tooling.md](../language/tooling.md#the-compiler-on-tamxos)). Give logins
only to people you would trust with the whole system.

## Homes

`useradd` creates `/home/<name>` for the new user, owned by the user with
the bits `75`. `/home` itself belongs to the system, so users cannot create
anything beside their homes. `userdel` removes the line from `/etc/users`
but leaves the home and its files.

With the default bits, other users may read your files and list your
directories. To keep something to yourself:

```
tamxos:/# chmod 60 secret.txt
secret.txt: rw----
tamxos:/# chmod 70 /home/bob
/home/bob: rwx---
```

[files.md](files.md#permissions) explains the bits.

## Passwords

TamXOs stores a password as PBKDF2-HMAC-SHA256 with a random salt of 16
bytes, 40000 iterations and a hash of 32 bytes, written as

```
pbkdf2-sha256$<iterations>$<salt as 32 hex digits>$<hash as 64 hex digits>
```

with lowercase hex digits and an iteration count from 1 to 1000000. One
check takes about 0.2 s.

There are four ways to set a password:

- `passwd` sets your own, `passwd <name>` (admins) another user's; the
  shell asks twice without echo ([shell.md](shell.md#passwd-name)).
- `useradd <name> <hash>` creates a user with a hash computed elsewhere,
  as `scripts/users-test.ps1` does in PowerShell 7.
- `useradd <name>` without a hash creates a user without a password; an
  admin then runs `passwd <name>`.
- `TAMXOS_PASSWORD` in the `.env` gives `tam` a password, but only when
  TamXOs creates `/etc/users`. Changing it later has no effect; use
  `passwd`.

A user without a password logs in over SSH with a key only and cannot log
in to the desktop at all.

The hash is as good as the password for the desktop login, since the
browser proves knowledge of the hash, not of the password. It never leaves
`/etc/users`, which only the system and admins can read.

## Keys

A user logs in over SSH with an Ed25519 key when the key stands in
`~/.ssh/authorized_keys` of the user's home, one `ssh-ed25519` line per
key, as `ssh-keygen` writes public keys:

```
ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI… bob@laptop
```

- The file counts only when it belongs to the user, to the system or to an
  admin; a file written by another user is ignored.
- TamXOs reads the first 16 KiB of the file at every login, so a new key
  works at once and a removed one stops at once.
- For `tam` the keys in `TAMXOS_AUTHORIZED_KEY` of the `.env` work as well,
  so the first login needs no file on the disk.

[login.md](login.md#with-a-key) shows how to copy a key there.

## The host key

The SSH server proves its identity with an Ed25519 host key. TamXOs takes
its 32-byte seed from the first source that has one:

1. `TAMXOS_HOST_SEED` in the `.env`, when it is not all zeros;
2. the file `/etc/ssh/host_key` (32 bytes, owned by the system, bits `60`);
3. the random pool – TamXOs then writes the new seed to
   `/etc/ssh/host_key`, so the next boot presents the same key.

The serial console names the source in its `keys:` line:

```
keys: fw_cfg, host key from disk, 1 authorized keys, password on
```

The first part tells whether the container passed the `.env` (`fw_cfg`,
`no fw_cfg file`, `no fw_cfg device`), the second where the host key came
from (`host key from fw_cfg`, `host key from disk`, `new host key`), then
the number of keys in `TAMXOS_AUTHORIZED_KEY` and whether
`TAMXOS_PASSWORD` holds a hash (`password on`) or not (`password off`).

## The TLS certificate

The desktop over HTTPS ([login.md](login.md#https)) proves itself with a
self-signed certificate. TamXOs creates it at its first boot together with
a P-256 key and keeps both in `/etc/tls`, owned by the system:

| File | Bits | Content |
| --- | --- | --- |
| `/etc/tls/key` | `60` | the private key (32 bytes); only the system and admins can read it |
| `/etc/tls/cert.der` | `64` | the certificate in DER form, valid for ten years, served as `/tamxos.crt` |

Later boots load the pair, so the certificate stays the same. The serial
console reports where it came from and its fingerprint:

```
tls: certificate from disk
tls: sha256 fingerprint 3A:9F:…:C4
```

`tls: new certificate` stands for a pair just made. To get a new
certificate, delete both files as an admin (`rm /etc/tls/key`,
`rm /etc/tls/cert.der`) and reboot; browsers then warn again. A disk that
cannot be written gets a new certificate with every boot
(`tls: cannot write /etc/tls, the certificate changes with the next boot`).

## The `.env` values

The untracked file `.env` in the repository holds the secrets the server
starts TamXOs with. `scripts/deploy.ps1` copies it to the server, the
container hands it to the kernel at boot, and the disk image carries none
of it. It never enters the repository.

| Variable | Content |
| --- | --- |
| `TAMXOS_HOST_SEED` | the host key seed as 64 hex digits; all zeros = the key in `/etc/ssh/host_key` |
| `TAMXOS_AUTHORIZED_KEY` | the raw 32 bytes of each Ed25519 public key that may log in as `tam`, as hex, several separated by spaces; all zeros = none |
| `TAMXOS_PASSWORD` | the PBKDF2 hash string of `tam`'s password, or `*` for none; read only when `/etc/users` is created |
| `TAMXOS_DISK_PASSPHRASE` | optional: the passphrase of the encrypted disk, 8 to 128 printable ASCII characters; it unlocks the disk at boot and encrypts a blank one ([disk.md](disk.md#the-passphrase-in-the-env)) |

The earlier `TAMXOS_PASSWORD_SHA256` is no longer read; a `.env` that
still has it makes the kernel print `keys: TAMXOS_PASSWORD_SHA256 is no
longer used; set TAMXOS_PASSWORD`. A value that cannot be parsed is
reported as `keys: <variable> is malformed and ignored`.

### scripts/init-env.ps1

The script creates the `.env` or completes an existing one. It needs
PowerShell 7 (`pwsh`).

```
pwsh scripts/init-env.ps1 -Password <text>
```

| Option | Effect |
| --- | --- |
| none | a fresh `.env` gets a new host key seed, the public key found in `~/.ssh` and `TAMXOS_PASSWORD=*`; an existing one keeps its values and only gains what is missing |
| `-Password <text>` | sets `TAMXOS_PASSWORD` to the hash of the text, with a fresh salt and 40000 iterations |
| `-KeyOnly` | sets `TAMXOS_PASSWORD=*`: `tam` gets no password |
| `-PublicKey <file>` | takes `TAMXOS_AUTHORIZED_KEY` from that public key file instead of the `.pub` file next to `TAMXOS_SSH_KEY` of `scripts/site.env` (`~/.ssh/id_ed25519.pub` without it) |
| `-DiskPassphrase <text>` | sets `TAMXOS_DISK_PASSPHRASE` to the text; without it the script neither adds nor changes one |
| `-Force` | starts a new `.env` instead of completing the existing one |

It also removes an old `TAMXOS_PASSWORD_SHA256` line; that unsalted hash
cannot be turned into a PBKDF2 hash without the password itself.

Remember that `TAMXOS_PASSWORD` only seeds a new `/etc/users`. On an
installation that already has users, change `tam`'s password with
`passwd` on TamXOs.
