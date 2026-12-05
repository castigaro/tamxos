# M72 – Longer requests (0.63.0)

A request to the guest's daemon held 4092 bytes; the chat cut its
conversation to fit. The decision is ADR 0100; this page is how it is
built.

## Where the limit came from

`vm_ask_step` sent the framed request with one `vmvsock_send`, which
copies into the connection's `out_buf` of `VM_VSOCK_OUT` 4 KiB only
while that buffer is empty and takes at most its size, and the step
counted the request as sent only when the whole of it went. So a
request could never exceed 4096 bytes with its 4-byte length, and
`VM_ASK_MAX` said 4092; `tamxd` refused more with `error: request too
big`, and `lib/guest.tmxl` built HTTP requests in a buffer of that
size.

## The pieces

`VmAsk` gains `sent` (appended), zeroed in `vm_ask_begin`. In the
`VM_ASK_SEND` phase the step sends from `msg[sent]` for `n - sent`
bytes, adds what the buffer took, renews the deadline (`VM_ASK_MS`,
2 s) and sets `moved`; once `sent` reaches `n` the phase is
`VM_ASK_LEN`. The guest's virtio-vsock driver drains `out_buf` as the
guest runs, so each piece after the first waits for the guest, and
`vm_stream_sent` and the shell's pump step the request as before:
`VM_STREAM_WAIT` while pieces remain, `VM_ASK_OK` once the last is
out. A connection that closes or a buffer that does not empty in 2 s
ends the request as before (`VM_ASK_NO_DAEMON`, `VM_ASK_TIMEOUT`).

## The sizes

| Where | Before | Now |
| --- | --- | --- |
| `VM_ASK_MAX` (`kernel/virt/vm.tmxl`) | 4092 | 65532 |
| `VmStream.msg` | 4096 | 65536 |
| `proc_ask_msg` (`kernel/proc.tmxl`, the framed request of the service `guest_ask`) | 4096 | 65536 |
| `TAMXD_REQ_MAX` (`docker/guest/tamxd.c`) | 4092 | 65532 |
| `GUEST_REQ_MAX`, `guest_http_buf` (`lib/guest.tmxl`) | 4092 | 65532 |
| `BODY_CAP`, `chat_body` (`programs/chat/main.tmxl`) | 4000 | 32000 |
| `CH_CAP` (`programs/chat/settings.tmxl`) | 8192 | 32768 |
| `CH_Q_MAX`, `CH_A_MAX` | 512, 2048 | 2048, 8192 |

The shell's `vm ask` and `vm stream` keep their short buffers
(`Shell.vm_msg` 264 bytes, the stream's 520), since a shell line is
short; `programs/llm.tmxl` sends one prompt and keeps its 4000. The
daemon's `http` command carries the body after the first line end as
before, so a chat body of 32 KB reaches Ollama whole. The daemon in a
guest image built before 0.63.0 still refuses more than 4092 bytes
with `error: request too big`, which the chat shows as the answer.

## The guest's receive buffers

Building the pieces found an older fault: a request of more than about
3700 bytes never reached the guest, while every host test passed. `vm
vsock <id>` (new, `shell_vm_vsock` in `kernel/virt/shellvm.tmxl`: per connection the state, the
ports, the bytes waiting to go out, the packets owed, the bytes sent
and acknowledged, the guest's buffer and its count, the bytes waiting
to be read, then the packets both ways and the ones dropped) showed
the connection open with its 3913 bytes waiting, the guest's credit at
262144 and two million dropped packets: `vmvsock_poll` built the whole
packet, found the guest's receive buffer too small for it, counted a
drop and tried again with the next buffer, for ever. Linux 6.12 offers
vsock receive buffers below 4 KiB (the 4 KiB less its socket buffer's
bookkeeping), while `VM_VSOCK_OUT` is 4096 and the model assumed a
packet of header and 4096 bytes fits. Now the poll takes the receive
chain first, works out its room (`vmvsock_room`), and `vmvsock_pick`
cuts a data packet to that room past the header while the credit
covers the piece; `vmvsock_commit` counts the bytes sent and moves the
rest to the buffer's start for the next chain; `vmvsock_owed` tells
the poll whether anything is owed before it takes a buffer, so an idle
poll still takes none. The chat's longest bodies, near 4000 bytes,
never worked live before this.

## Tests

- `kernel/virt/tests/vmvsock_test.tmxl` 16: 3913 bytes into four
  page-crossing receive buffers, and into a buffer of 2000 bytes, which
  takes 1956 and leaves 1957 for the next.

- `kernel/tests/shell_test.tmxl` 264: a request of 10000 bytes goes
  out in pieces of 4096, 4096 and 1812 as the played daemon empties
  the buffer, each with the next bytes, and the stream waits for
  frames after the last; 254 still refuses `VM_ASK_MAX + 1`.
- `kernel/tests/apps_test.tmxl` 10: a 9000-byte prompt and answer are
  cut to 2048 and 8192, and a history of 32 KiB keeps four pairs of
  8104 bytes.
- `scripts/guest-test.ps1` on `tamxos-next`: `vm ask`, `vm stream` and
  the programs as before; a rebuilt guest image and the chat with a
  long conversation run on the Lenovo. In section 6 `programs/ask.tmxl`
  sends `run echo` with 16000 letters, a request of 16009 bytes that
  goes out in four pieces, and logs `ask: long request 16009 bytes, echo
  16000 bytes whole`.
