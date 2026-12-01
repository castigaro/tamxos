# ADR 0058 – Unlocking the disk over SSH

Status: accepted (M43)

## Context

An encrypted disk opens at boot with `TAMXOS_DISK_PASSPHRASE` from the
`.env`, or at the prompt on the local screen (ADR 0026). A container
reaches its local screen only through the server, so its `.env` had to
hold the passphrase, next to the disk it protects. Roadmap 3 asks for a
way to keep the passphrase off the server and type it over SSH instead.
The user chose to build it for the container alone: the Lenovo's disk is
plain, and a PC without a `.env` would need keys of its own outside the
encrypted disk, which nobody needs now.

## Decision

- **The boot does not wait.** A locked disk without a passphrase in the
  `.env`, on a system whose `.env` gave tam a key, is left locked
  (`UNLOCK_REMOTE`): the boot goes on as it already did after Esc at the
  prompt, without a file system, with `tam` as the only user and SSH
  from the `.env`'s host key seed and keys. The prompt on the local
  screen stays for a system without those keys.
- **A locked shell.** While the disk is locked (`shell_disk_locked`),
  every shell – over SSH or at the console – knows only `unlock`,
  `poweroff`, `help` and `version`, and says so for anything else.
- **`unlock`** (admins) reads the passphrase without echo, like
  `diskpass`, and opens the volume with `crypt_unlock`. A wrong one
  leaves the disk locked.
- **The main loop finishes the boot.** The procedures that need the file
  system run `in boot`, which a shell cannot call; a good passphrase sets
  `shell_unlock_done`, and `kmain`'s loop runs `kernel_after_unlock`:
  `fs_mount`, the shrink log, the keys, the users, the TLS keys, the
  keymap, the time zone, the mounts and `/etc/access`, the same steps as
  after the local prompt.

## Consequences

- A container can keep its passphrase out of the `.env`; after every
  start somebody types it over SSH.
- The sessions opened before the unlock keep their working directory
  `/`; a new login sees the home.
- A PC without a `.env` keeps the local prompt. Unlocking such a PC over
  SSH would need a host key and tam's keys outside the encrypted disk;
  that part was left out by choice.
