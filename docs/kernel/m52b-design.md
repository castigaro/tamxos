# M52b – The live stick

ADR 0068 decides the shape; this page holds the details. Version 0.29.0.

## The pieces

| File | What |
| --- | --- |
| `seed/src/stick.rs` | `MODE_LBA` 8190, `MODE_LIVE`, `MODE_PERSISTENT`, `Stick::set_persistent`, the option `--persistent` |
| `kernel/live.tmxl` | `live_read_mode`, `live_write_mode`, the RAM disk (`live_attach`, `live_use`, `live_read`, `live_write`, `live_raw_read`, `live_raw_write`), `live_persist`, the wipe (`live_wipe_start`, `live_wipe_poll`) |
| `kernel/setupblock.tmxl` | the setup block: `setupblock_set`, `setupblock_build`, `setupblock_take`, `setupblock_parse`, `setupblock_apply` |
| `kernel/shrinklog.tmxl` | the raw undo log of a live stick: `shrinklog_use_raw`, `shrinklog_raw_put`, `_get`, `_reset`, `_busy`, `shrinklog_found` |
| `kernel/users.tmxl` | `users_first` (the first admin of an install), `users_rename_admin` |
| `kernel/unlock.tmxl` | `unlock_choice`: `UNLOCK_CHOICE_ASK`, `NEVER`, `WANTED` |
| `kernel/console.tmxl` | `console_free`, `console_start_free`, `CONSOLE_FREE_HINT` |
| `kernel/shellstick.tmxl` | `install-user`, `stick`, the dialog (`shell_owner_*`), `shell_owner_needed` |
| `kernel/parts.tmxl`, `kernel/setup.tmxl` | `partinst_setup`; `setup_fresh`, `setup_fresh_area` |
| `kernel/main.tmxl` | `kernel_stick_mode`, the setup block before `unlock_boot`, `setupblock_apply` after `fs_format`, `live_wipe_poll` in the main loop |
| `kernel/tests/live_test.tmxl` | the host test |
| `scripts/stick-test.ps1` | the test on `tamxos-next` |

## The mode sector

Sector 8190, the one before the install marker `TAMXOS-SELF`, holds one
of the tags `TAMXOS-STICK live`, `TAMXOS-STICK persistent` or
`TAMXOS-STICK live wipe`, padded with zeros. `kernel_stick_mode` reads it
right after `gpt_window` when the root is a USB disk, not a partition,
with a GPT. `install-part` on an MBR disk copies the stick's boot area
and then writes zeros over the tag; `install-disk` from a stick writes
zeros over it in `setup_fresh_area`.

## The RAM disk

```
blk_read / blk_write ──► live_read / live_write
                           sector in [lo, hi): frame of block (s - lo) / 8,
                                               0 reads as zeros, a write takes one
                           else:              live_dev_read / live_dev_write
                                               (the root's hooks below)
```

`[lo, hi)` is the TamFS window (`fs_base_sector()` to `blk_sectors`).
The block table has one word per 4 KiB block, from frames in a row; the
blocks come from `live_frame`, which takes a frame only while
`pmm_nfree` stays above the admins' reserve. Frames belong to
`PMM_OWN_PROGRAM`, so the kernel's peak is not raised. `live_raw_*` pass
the RAM disk for the undo log and `stick persist`.

`live_persist` writes every block that has a frame to the stick, then
puts the root's hooks back, frees the frames and clears `live_on`; the
file system goes on without noticing.

`live_wipe_poll` writes `LIVE_WIPE_STEP` (512) sectors of zeros per
round of the main loop, which does not sleep meanwhile, and tags the
stick live at the end.

## The raw undo log

```
lo         header: "TAMXOS-SHRINKLOG", name length at 16, name at 24, length at 40
lo + 8 ... the bytes of the log
```

`shrinklog_use` points the hooks of `shrink.tmxl` at the raw functions
while `shrinklog_raw` is set; `shrinklog_boot` reads the header instead
of listing `/var/shrink`. Each put flushes the stick.

## The setup block

At sector 8 of the new TamFS area, 4 KiB of text:

```
TAMXOS-SETUP 1
user testuser
hash pbkdf2-sha256$40000$<salt>$<hash>
encrypt no
access 1
file /etc/keymap 3
de
file /etc/timezone 14
Europe/Berlin
```

`install-part` writes it after zeroing the partition's first 4 KiB
(`partinst_setup`), `install-disk` from a stick in `setup_fresh_area`
after the table. At boot `setupblock_take` reads it raw before
`unlock_boot`, writes zeros over it and sets `unlock_choice`; after
`fs_format` the boot calls `setupblock_apply` (the files and
`users_first`) and `access_store`; `users_init` then creates
`/etc/users` with the name.

## The console and the dialog

`console_free` is `kernel_stick_free`: a stick whose admin has no
password. At the idle line Enter goes to the layout and then to
`console_start_free`, which joins the desktop as `USERS_TAM`.

The shell's dialog uses `SHELL_ASK_OWNER`, `SHELL_ASK_ENCRYPT`,
`SHELL_ASK_ACCESS` and the secret entry `SHELL_SECRET_OWNER`. An install
that needs its owner keeps its command line in `Shell.owner_cmd` and
runs it again at the end; a one-shot shell refuses and names
`install-user`.

## Tests

- `kernel/tests/live_test.tmxl`: the mode sector; the RAM disk with
  writes in and outside the window, a transfer across its end and the
  raw way; no frame left; the raw undo log; `live_persist`; the wipe in
  four rounds; the setup block built, taken back and wiped.
- `kernel/tests/parts_test.tmxl`: the copied boot area without the mode
  sector. `kernel/tests/shell_test.tmxl`: the help lines.
- `scripts/stick-test.ps1` on `tamxos-next`, with a stick of 200 MiB so
  that `install-disk` fits the NVMe test disk: the live start without a
  password at the console, a file gone after a restart, `stick persist`
  keeping a file and the console's login with its password, `stick live
  erase` and the wipe, and `install-user` with `install-disk nvme0
  erase`, after which nvme0 boots with testuser as admin number 1, no stick
  mode and no question about encryption, and testuser logs in over SSH.

## Notes from later rounds

- No stick asks for a password or offers encryption:
  `kernel_stick_console` sets `unlock_choice` to `UNLOCK_CHOICE_NEVER`
  and `console_needs_password` to `console_never`, so M23's first start
  (`set a password for tam`) no longer appears on a stick; in the
  container the `.env` keys still open SSH. Encryption chosen for an
  install is only recorded in the setup block; its passphrase is asked
  at the installed system's first start.
- The raw undo log holds one log at a time.
- `stick` knows `persist`, `user` (only a persistent stick keeps a
  user) and `live erase` (the next live start wipes).
- The first admin of an install has number 1 (`USERS_TAM`) whatever its
  name.
- Since 0.53.0 (ADR 0093) `install-disk` from a stick leaves out the
  stick's TamFS partition (`setup_fresh`) and lays the target out for
  its whole size: the TamFS partition keeps its start and ends 1 MiB
  aligned below the ESP, which moves to the disk's end
  (`setup_grown_esp`, `setup_esp_shift`, `setup_fs_new_hi` in
  `kernel/setup.tmxl`). A target of the stick's size keeps the stick's
  layout; the copy of a running system is unchanged.
