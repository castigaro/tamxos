# ADR 0105 – Ports into the guest

Status: accepted (0.68.0)

## Context

The gpu guest runs Ollama for the chat and the videos; the home
server's Open WebUI and its cluster gateway expect that server at the
Lenovo's address on port 11434, as the native Linux node
offered it before TamXOs. The guest has TamXOs' network card through a
tap (M60b) and could take an address of its own by DHCP, but then the
Lenovo would have two addresses, the cluster's configuration would
change, and the guest's service would stand open to the LAN. TamXOs
reaches the guest only over the vsock, to the daemon's request and
answer; Ollama listens on TCP at the guest's localhost.

## Decision

- **TamXOs forwards, the guest stays closed.** `vm start <name> …
  forward <port>` (also in `/vm/<name>/start`) opens that TCP port on
  TamXOs' address. Every connection accepted becomes a vsock connection
  to the guest's daemon with the framed request `tcp <port>`, after
  which the daemon connects to `127.0.0.1:<port>` in the guest and
  relays bytes both ways untouched, and the kernel's bridge
  (`kernel/vmfwd.tmxl`) relays the other half. Any protocol passes:
  HTTP with keep-alive, chunked and streamed answers included.
- **Not one port.** Any port of any guest, up to four per guest
  (`VM_FWD_MAX`); TamXOs' own ports (22, 80, 443, 5900 and 7) are
  refused whatever `access` says, since its services take the
  connections on them, and so is a port another guest listens on (`vm:
  port <n> is taken`); `forward none` clears a set's ports.
  Only admins forward, since a port of TamXOs is opened.
- **Flow control from the ends.** A bridge reads from the client only
  while its buffer towards the guest is empty, so TCP's window holds the
  client when the guest is slow, and the vsock's credit holds the
  daemon; a client that closed is told to the daemon (a SHUTDOWN) and
  the guest's last bytes still go through; a guest's side that closed
  closes the client after its bytes.
- **More vsock connections.** Eight per guest instead of four, since
  the desktop's viewer, the chat and a video hold theirs while clients
  come and go.

## Consequences

- The cluster's node keeps its address: Open WebUI talks to the Lenovo
  as before while the gpu guest runs, and the gateway's health check
  sees it come and go with the guest.
- `vm` shows `fwd <port> conns <n>` per forwarded port; `/etc/access`
  does not gate the forwards, the start word is the admin's consent.
- A forward costs the first core a few copies per 4 KiB, and the
  daemon a process per connection in the guest.
- Left out: UDP, a port range, a forward to another address than the
  guest's localhost, and an `access` way for forwards.
