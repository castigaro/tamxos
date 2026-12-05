# M74 – Ports into the guest (0.68.0)

A service in the guest reachable under TamXOs' own address: the
decision is ADR 0105; this page is how it is built.

## The words

`forward <port>` is a word of `vm start` and of `/vm/<name>/start` like
`pci` and `shm` (`kernel/virt/vmargs.tmxl`): several of them name several
ports, at most `VM_FWD_MAX` (4), `forward none` names none and, on the
command line, takes a file's ports away (`VmStartArgs.fwd_set`, like
`pci_set`); a port outside 1 to 65535, a missing one or a fifth is
`VMARGS_FORWARD` (`vm: forward 1 to 65535, at most four`).
`vmargs_format` writes them last, `forward <port>` each. `VmStartDevs`
carries them to `vm_start_linux` in the appended `fwd` and `fwd_n`.
The shell refuses forward words to a plain user (`vm: forward needs an
admin`), since they open a port of TamXOs.

## The bridge

`kernel/virt/vmfwd.tmxl` has no domain: the first core steps it from the
main loop (`vmfwd_poll`, after `screenshare_poll`). `vm_start_linux`
refuses a start whose port is TamXOs' own (`vmfwd_reserved`: 22, 80,
443, 5900 and 7, whose services take their connections from the stack
whatever `access` says) or that another forward listens on, before any
change (`vmfwd_free`, `VM_START_PORT_TAKEN`, `vm: port <n> is taken`), opens the ports after the devices went over and before the
process starts (`vmfwd_open`: `sock_listen`, a `VmFwdPort` with the
slot), notes the process id once it is known (`vmfwd_note_pid`), and
`vm_end` closes the ports with their bridges (`vmfwd_close_guest`).

`vmfwd_poll` accepts up to four connections per port per round
(`sock_accept`) and takes each into a free `VmFwdConn` with a vsock
connection to the daemon's port on its way (`vmvsock_connect` to
`VM_ASK_PORT`); without a free bridge or vsock connection the socket is
closed and counted (`refused`). A bridge's phases: `VMFWD_CONNECT`
until the vsock connection is open (2 s, or the bridge goes),
`VMFWD_HELLO` while the framed request `tcp <port>` (a 4-byte
little-endian length, then the text) goes out, `VMFWD_RELAY`, and
`VMFWD_DRAIN` once a side ended. In `RELAY` the bridge sends what waits
in `in_buf` to the vsock (`vmvsock_send` takes up to 4 KiB when the
connection's `out_buf` is empty, else 0) and reads from the socket
only while `in_buf` is empty, so TCP's window holds the client while
the guest is slow; it takes what the guest sent (`vmvsock_recv`) into
`out_buf` and sends it on (`sock_send` takes what the connection's
queue holds). A vsock connection no longer open puts the bridge into
`DRAIN`; a client that closed (`sock_peer_closed`) with its bytes
through has the vsock told (`vmvsock_close`, a SHUTDOWN both ways) and
puts the bridge into `DRAIN` too. In `DRAIN` the bridge sends what the
guest still has and goes once nothing is left and the vsock connection
is closed, or after `VMFWD_DRAIN_TICKS` (5 s). A guest gone or a
socket closed ends a bridge at once. The socket and vsock calls sit
behind hooks (`vmfwd_recv`, `vmfwd_vs_send`, …), so the host test plays
both ends.

`VM_VSOCK_CONNS` is 8 (`VmVsock.conns`), since the desktop's viewer,
the chat and a video hold connections while clients come and go.

The tables are static: `VMFWD_PORTS` 16 listening ports and
`VMFWD_CONNS` 16 bridges for all guests together, each bridge with
`VMFWD_BUF` 4 KiB each way (`in_buf` towards the guest, `out_buf`
towards the client). `VM_START_PORT_TAKEN` is 16.

## The daemon

`tamxd`'s `handle_request` knows `tcp <port>`: `do_tcp` connects to
`127.0.0.1:<port>` in the guest, clears the connection's idle limit and
relays with `poll` between the vsock and the TCP socket, bytes both
ways untouched, until either side ends; a port that does not answer
sends nothing, so TamXOs sees the connection close and closes the
client. The relay runs in the connection's child like a stream.

## The shell

`vm` adds ` fwd <port> conns <n>` per forwarded port after the shared
memory; the usage names `[forward <port>|none]`.

## The watch on guests (0.68.1)

On the Lenovo the gpu guest once stood `running` for minutes with its
exit count frozen and its core at `busy 0%`, while the forwarded
connections waited; `vm stop` freed the core at once, so the wake IPI
(vector 52) still made the guest exit where the slice timer (vector 32)
no longer did. The cause was not found, so `vm_watch_poll` (in
`vm.tmxl`, from the main loop after `vmfwd_poll`) watches every Linux
guest on a core: when its exit count stays the same for
`VM_STALL_TICKS` (1 s, while a slice ends after 50 ms at the latest;
the pure rule is `vmx_stalled`), it sends that IPI (`smp_wake`), counts
it in the appended `Guest.kicks` and logs `vm: guest <id> made no exit
for 1 s on cpu<n>, woken`. The core notes, at the exit the wake causes
(`vmx_kick_note` in `vmx_slice`, asked for through the appended
`Guest.kick_ask`, which `vm_watch_poll` sets and the core clears), the
timer's current count and entry,
the in-service and requested bits of vectors 32 to 63 and the processor
priority, and ends a timer interrupt left in service, which would hold
back every later one; the first core logs them as `vm: its core had
timer count … lvt … isr … irr … ppr …`, so the next stall names its
cause. `vm` adds ` woken <n>` once it happened.

## Tests

- `kernel/virt/tests/vmfwd_test.tmxl`: fakes of both sides: a port opened
  and refused while taken, a connection taken into a bridge, the request
  `tcp 11434` framed to the daemon, bytes relayed both ways also in
  pieces, no read from the client while the guest's side takes nothing,
  the end of either side closing the other after its bytes, a guest
  without a free vsock connection or gone, the guest's end closing
  everything, and a second guest's port.
- `kernel/virt/tests/vmargs_test.tmxl` 8: the forward words, their faults,
  the merge and the form written back; `shell_test` 261: `vm default`
  with forward words and the fault text.
- `kernel/virt/tests/vmx_test.tmxl` 15 (0.68.1): `vmx_stalled` holds only on
  a core, with the exits unchanged, after the limit.
- `scripts/guest-test.ps1` 5c: the linux set forwards port 6000 to the
  daemon's TCP test mode started in the guest; QEMU maps the
  container's port 6000 to TamXOs' for the test through QMP
  (`hostfwd_add net0 tcp:127.0.0.1:6000-:6000`), a framed `uname` and
  a `date` on two connections at once from inside the container come
  back answered, the mapping goes again, and `vm` counts the forward.

## Notes from later rounds

- 0.68.2: clients through the forward send no `num_gpu`, and Ollama's
  own estimate keeps part of a 4b model in the guest's one CPU. The
  Dockerfile of `docker/guest/` therefore makes every pulled model again
  under its own name with `PARAMETER num_gpu 99` (a step of its own, so
  the pull's layer stays cached). Ollama then keeps its manifests in
  `models/manifests-v2/ollama.com/library`, which the models line of
  `make-guest.sh` reads (the old layout still as a fallback).
