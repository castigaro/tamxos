# ADR 0055 – Remote access by choice

Status: accepted (M40)

## Context

Every TamXOs listened on SSH (22), the web desktop (80 and 443), the
native viewer (5900) and the echo (7) from its first boot. The web
desktop and the echo were early helpers, from before SSH worked; on a PC
installed from the stick they are ways in that its user never asked
for. The user wants a fresh installation to open none of them until its
user chooses, SSH to stay the recommendation, since it still works
when the screen, the graphics or a keyboard fail, and each way to be
switched from the shell and to stay as chosen across reboots. In the
same step the container `tamxos` was taken down: `tamxos-next` is the
development machine, and every finished round goes to the Lenovo.

## Decision

- **One file, four ways.** `/etc/access` names the ways that listen –
  `ssh`, `web` (HTTP and HTTPS together), `viewer`, `echo` – or `none`;
  the system owns it with the bits 64. `access_apply` opens and closes
  the listeners to match (`tcp_listen`, the new `tcp_unlisten`, and a
  switch for the UDP echo); connections already open stay until they
  end. `ssh_init` and `remote_init` no longer listen on their own.
- **Without the file.** A system that was set up from a `.env` (the
  keys came through fw_cfg: the container) or whose `tam` already has a
  password (installed before M40, like the Lenovo) opens SSH alone; any
  other – a fresh stick or a fresh install from it – opens nothing and
  writes `none` at once, so a restart in the middle of the first start
  opens nothing either. An unreadable file falls back to the same rule.
- **The first start asks.** After tam's password the console's first
  start shows `remote access s w v`: `s` for SSH (recommended), `w` for
  the web desktop, `v` for the viewer, nothing for none. The echo is not
  offered; it is for tests.
- **The shell switches.** `access` shows the ways, `access <way> on|off`
  switches one at once and stores it (admins). An SSH session that closes
  SSH must add `force`, since no new session could come in afterwards.
- **Tests open what they need.** The development container keeps SSH;
  the tests of the web desktop, TLS, the viewer and the echo open their
  way with `scripts/access.ps1` and close it again, and every script now
  targets `tamxos-next` without `-Instance`.

## Consequences

- A PC from the stick is reachable from the network only as its user
  chose; the Lenovo keeps SSH after the update and loses the web desktop
  and the viewer until `access web on` or `access viewer on`.
- The selftest of TCP listens on a port of its own (65000) for a moment
  instead of opening the echo.
- Turning a way off does not end its open connections; a later round may
  add that.
