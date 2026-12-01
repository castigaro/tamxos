# ADR 0100 – Longer requests to the guest's daemon

Status: accepted (0.63.0)

## Context

A request to `tamxd` held 4092 bytes since M61: the kernel sent the
framed request in one piece, so it had to fit the vsock connection's
4 KiB send buffer, and the daemon's buffer had the same size. Answers
and frames grew to 64 KiB in M64a, requests did not. The chat therefore
cut its conversation to 4000 bytes, and a model saw only the last few
exchanges (the open question of M64a and roadmap 6's M72).

## Decision

- **The request goes out in pieces.** `vm_ask_step` sends what the
  connection's buffer takes and remembers how far it got
  (`VmAsk.sent`); every piece that went out renews the 2 s deadline,
  and the request waits for frames once the last piece is out. The
  framing is unchanged: a 4-byte length, then the bytes.
- **64 KiB on both sides.** `VM_ASK_MAX` is 65532, a stream keeps the
  framed request in 64 KiB, the daemon takes requests up to
  `TAMXD_REQ_MAX` 65532 into its buffer, and `lib/guest.tmxl` builds
  HTTP requests up to `GUEST_REQ_MAX` 65532. Requests and answers now
  share one size.
- **The chat keeps more.** Its history holds 32 KiB (a prompt kept to
  2 KiB, an answer to 8 KiB) and the body it sends 32000 bytes, so a
  conversation of a dozen exchanges reaches the model whole; the
  oldest pairs still go when the body would not fit.
- **The history stays on TamXOs' side.** A conversation kept in the
  guest under an id was the alternative; the pieces carry enough, and
  the daemon stays without state between requests.

## Consequences

- A long request takes as many round trips through the guest as it
  has 4 KiB pieces, each waited for by the asker; a 64 KiB request
  needs 16, well inside the 2 s per piece.
- Statics grow: the eight streams hold 512 KiB in all (bss, not image
  bytes), a program with `lib/guest.tmxl` 64 KiB more, the chat 64 KiB.
- `shell_test` 264 sends 10000 bytes in three pieces through the
  played daemon; `apps_test` 10 follows the chat's new limits. The
  guest image needs a rebuild for the daemon's new limit; an old
  daemon still answers `error: request too big` beyond 4092 bytes.
- Building it found an older fault: a packet of more than about 3700
  bytes never reached the guest, since Linux offers vsock receive
  buffers below 4 KiB and the model dropped a packet that did not fit
  one whole. The model now cuts a data packet to the room of the
  receive chain it goes into and sends the rest in the next
  (`vmvsock_pick` with the chain's room, `vmvsock_commit` with the
  bytes sent); `vm vsock <id>` shows a guest's connections with their
  credit and the dropped count. The chat's longest bodies never worked
  live before this.
