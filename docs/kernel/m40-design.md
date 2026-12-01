# M40 – Remote access by choice

ADR 0055 decides the shape; this page holds the details. Version 0.17.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/access.tmxl` | the ways and their bits, `access_parse`, `access_format`, `access_apply`, `access_store`, `access_read`, `access_set`, `access_start`, the hook `access_out` |
| `kernel/net/tcp.tmxl` | `tcp_unlisten`; the selftest on `TCP_SELFTEST_PORT` (65000) |
| `kernel/net/udp.tmxl` | `udp_echo_on` |
| `kernel/ssh/ssh.tmxl`, `kernel/net/remote.tmxl` | no listening of their own; `Shell.over_ssh` set for SSH shells |
| `kernel/main.tmxl` | `access_start` after `remote_init` |
| `kernel/console.tmxl` | the step `CONSOLE_LINE_ACCESS` after tam's password, the hook `console_access_set` |
| `kernel/desktop.tmxl` | `DESK_LOGIN_ACCESS` (7; `DESK_LOGIN_OFF` became 8) and its dialog |
| `kernel/shell.tmxl` | `access` |
| `kernel/tests/access_test.tmxl` | names, text, listeners, the file on a RAM disk and the rule without it |
| `kernel/tests/console_test.tmxl` | the access step: the letters, Enter alone, a failed store |
| `scripts/access.ps1` | opens or closes one way over SSH and writes its state before |

## The ways

| Way | Bit | Listens on |
| --- | --- | --- |
| `ssh` | 1 | TCP 22 |
| `web` | 2 | TCP 80, and TCP 443 once the TLS keys are ready |
| `viewer` | 4 | TCP 5900 |
| `echo` | 8 | TCP 7 and the UDP echo on 7 |

`/etc/access` holds the names separated by spaces, or `none`, and a line
end. `access_parse` takes spaces, commas, tabs and line ends between
words and refuses an unknown word (`ACCESS_BAD`), which `access_start`
treats like a missing file.

## The boot

`access_start` runs after `ssh_init` and `remote_init`: it reads the
file; without one (or with a word it does not know) it takes SSH alone
when `keys_from_fwcfg()` or `users_has_password(USERS_TAM)` holds and
nothing otherwise, and writes that at once. Then `access_apply` opens
the listeners and the log says `access: ssh`.

## The first start

The console's steps were layout, new password, retype; a set password
now leads to `CONSOLE_LINE_ACCESS` instead of the message. The field
takes only `s`, `w`, `v` (either case) and spaces; Enter turns them into
a mask (`console_access_mask`) and calls `access_set`, then shows
`remote access ssh` (or the ways chosen, or `none`) for two seconds and
the login follows; `remote access not set` when the file cannot be
written. Esc leaves the step with the file as it is.

## Run area

The run area grows from 192 to 224 MiB (`RUN_FRAMES`), since `proc_test`
no longer fit into the 144 MiB of the run buffer; the buffer now holds
176 MiB beside the eight process regions.

## Open points

- Closing a way leaves its open connections running.
- The echo is not offered at the first start.

## Notes from later rounds

- The shell command is `access [<way> on|off]`; an SSH session that
  closes SSH needs the word `force` (`Shell.over_ssh`).
- `tamxos-next` keeps SSH only: a test that needs the web desktop, the
  viewer or the echo opens its way with `scripts/access.ps1` (which
  writes the state before, for restoring) and closes it again. Host
  tests that need the UDP echo call `udp_echo_on`.
- The TCP selftest listens on 65000 for a moment.
