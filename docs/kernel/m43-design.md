# M43 – Unlocking the disk over SSH

ADR 0058 decides the shape; this page holds the details. Version 0.20.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/unlock.tmxl` | `UNLOCK_REMOTE` (9), the hook `unlock_ssh_keys` and `unlock_ssh_keys_present` (the `.env` came through fw_cfg and gave at least one key) |
| `kernel/shell.tmxl` | `shell_disk_locked`, `shell_unlock_done`, the hook `shell_crypt_unlock`, `SHELL_SECRET_UNLOCK`, `shell_cmd_unlock`, `shell_unlock_line`, the refusal in `shell_execute`, the line in `shell_start` |
| `kernel/main.tmxl` | `shell_disk_locked` set after `kernel: file system locked`, `kernel_after_unlock`, its call at the top of the main loop |
| `kernel/tests/unlock_test.tmxl` | 40 to 42: the remote branch, the `.env` passphrase first, a rejected one to the keyboard |
| `kernel/tests/shell_test.tmxl` | 220 to 224: the locked shell, a wrong and a right passphrase, the flags |
| `scripts/unlock-test.ps1` | one boot of `tamxos-next` without the passphrase, unlocked over SSH, and the `.env` back |

## The order of the decision

`unlock_locked` takes, in this order:

1. the `.env` passphrase: `disk: unlocked from fw_cfg`, or `disk:
   TAMXOS_DISK_PASSPHRASE rejected` and on;
2. no passphrase in the `.env`, but its keys: `disk: locked, unlock it
   over SSH with unlock`, `UNLOCK_REMOTE`, no prompt;
3. a screen and a keyboard: the prompt;
4. else `disk: locked, no passphrase`.

A rejected `.env` passphrase goes to the prompt, not to SSH: whoever put
it there expects the disk to open at boot.

## While locked

`kmain` sets `shell_disk_locked` whenever the disk is still locked after
`unlock_boot`, also after Esc at the prompt. `users_init` then finds no
file system (`users: no file system, tam is the only user`) and keeps tam
with the password and keys of the `.env`; `access_start` opens SSH, since
`/etc/access` cannot be read. `shell_execute` refuses every command but
`unlock`, `poweroff`, `help` and `version` (and `exit`, `logout`, which
come before it).

`unlock` sets `SHELL_INPUT_OLD` with `SHELL_SECRET_UNLOCK`; the next line
goes to `shell_unlock_line`, which calls `crypt_unlock` with at most 128
bytes, wipes the line and on success clears `shell_disk_locked` and sets
`shell_unlock_done`. In a one-shot session (`ssh host unlock`) the
passphrase is the next line of the input.

## After the unlock

The main loop checks `shell_unlock_done` first in every round and runs
`kernel_after_unlock` (`in boot`):

```
disk: unlocked over a shell
kernel: file system mounted with N files
(the shrink log, keys, users, TLS keys, keymap, time zone, mounts, access)
kernel: boot finished after the unlock
```

`keys_load`, `users_init`, `tls_keys_init` and `access_start` were made
for the boot but run a second time without harm: they read the disk and
replace what they kept.

## Tests

- `unlock_test` 40 to 42, `shell_test` 220 to 224.
- `scripts/unlock-test.ps1` (`tamxos-next`, its disk encrypted by
  `crypt-test`): the deployed `.env` loses `TAMXOS_DISK_PASSPHRASE` in
  place (it is a bind-mounted file), the container restarts and boots
  locked; `version` answers, `ls` is refused, a wrong passphrase leaves
  the disk locked, the right one finishes the boot (`users: N users in
  /etc/users`), `ls /etc` works, `unlock` says the disk is not locked;
  the `.env` is put back and the next boot unlocks from fw_cfg.

## Notes from later rounds

- Rule: everything `kernel_after_unlock` runs (`fs_mount`, the shrink
  log, keys, users, TLS keys, keymap, clock, mounts, access) must stay
  callable twice, once at the boot and once after the unlock.
- A PC without a `.env` keeps the local prompt; SSH keys kept outside
  the encrypted disk were left out by the user's choice.
- `unlock-test` rewrites the deployed `.env` in place, since a
  bind-mounted file keeps its inode only that way.
