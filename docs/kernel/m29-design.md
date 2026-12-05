# M29 – Hardening

Design of the hardening against hostile network input (ADR 0044): no
code from data, a review of every network parser with the fixes it
led to, and fuzz tests in the host harness.

## No code from data

`paging_harden(info, code_end, image_end)` in `kernel/paging.tmxl`
runs in `kmain` right after page 0 is unmapped:

1. It needs NX (bit 20 of EDX of CPUID `0x80000001`, read by the
   `asm proc` `paging_cpu_has_nx` (since M85c inside `arch_mmu_no_exec` of `kernel/arch/x86/mmu.tmxl`)) and sets `EFER.NXE` (MSR
   `0xC0000080`, bit 11). Without NX it changes nothing, and the boot
   says `kernel: no NX on this cpu`.
2. `paging_flags` sets `PAGE_NO_EXEC` on every page of usable RAM in the
   memory map and on the kernel's data from the code end to
   `kernel_end` (the UEFI loader reports the kernel's own region as
   reserved). Whole 2 MiB pages change in place, others are split into
   4 KiB pages.
3. It clears `PAGE_NO_EXEC` from `KERNEL_LOAD` up to the page after
   `code_end`, and `PAGE_WRITE` on the pages wholly below it.
4. It sets `CR0.WP` (`paging_set_wp` (since M85c `arch_mmu_write_protect`)) and reloads `cr3`.

`code_end` is the address of a string in `kmain`: the seed and the
compiler in TamXL write the code, then every string and embedded file,
then the initialized statics, then bss, so every page below a string
holds only code and constants. At most the page that holds the string
stays both writable and executable. After the run area is allocated,
`paging_allow_exec` makes it executable again; programs of `run` and
`test` are compiled into it and called there. Reserved memory, ACPI
tables, the UEFI runtime services and device memory keep their
mapping.

The selftest `nx` (in `kernel/main.tmxl`) writes a `ret` into a fresh
frame and calls it through `nx_call`. The page fault arrives at
`exception_report`, which sees `exception_probe_at` equal to `cr2`,
returns from the call as the `ret` would (`rip` from the stack, `rsp`
plus 8) and sets `exception_probe_hit`. It then checks with
`paging_flags_of` that the selftest's own code (`nx_here`) is
executable and read-only and a static is writable and not executable.

## The review and its fixes

Three reviews read every length a packet carries up to the copy or
index it decides: the IP stack with the drivers' receive paths, HTTP,
WebSocket, base64, the desktop protocol, TLS and X.509, and SSH with
scp and SFTP. None found an out-of-bounds access. They did find paths
that hold a slot or cost the server work, now closed:

- SSH: a session that has not logged in after `SSH_LOGIN_TICKS` (60 s)
  ends; more than `SSH_MAX_PROBES` key probes without a signature end
  the session; channel data beyond the window ends it instead of being
  cut off.
- Desktop: a raw message longer than the input buffer and a WebSocket
  frame that can never parse (`ws_frame_bad`: reserved bits, a 64-bit
  length, more than the buffer) close the connection; a new login name
  while a challenge is open counts as a failed try.
- TCP: a reset counts only at `rcv_nxt`, one elsewhere in the window
  gets an ACK (RFC 5961); the peer's MSS has the floor `TCP_MIN_MSS`
  (64).
- UDP: the echo answers only datagrams to this host.
- scp: an error line keeps its newline however long the name, and a
  control line beyond 128 bytes fails the session.
- SFTP: `FSETSTAT` with a size through a handle opened for reading is
  refused.

## Fuzz tests

Each test mutates valid inputs with a fixed xorshift64 seed: bit flips,
overwritten bytes, cut and grown inputs, and length fields at their
limits. Before every call 64 bytes of `0xA5` follow the input, and they
must be unchanged after it.

- `kernel/net/tests/fuzz_net_test.tmxl` – ARP, ICMP, UDP, DHCP and TCP
  frames through `eth_input`, with recomputed checksums for most of
  them, connections made by real handshakes, `dhcp_parse` and
  `tcp_parse_mss`. It checks sent frame lengths, TCP ring and
  out-of-order invariants, floors for how often each path was reached,
  and a correct echo at the end.
- `kernel/net/tests/fuzz_web_test.tmxl` – `http_parse_request`,
  `ws_parse_frame` and `ws_frame_bad`, `base64_decode`, the desktop's
  message, raw and WebSocket handlers in every login state, and TLS:
  ClientHellos in random chunks, the client's Finished, and records
  after a handshake, from saved snapshots of the server.
- `kernel/ssh/tests/fuzz_ssh_test.tmxl` – the packet layer plain and
  encrypted, the wire reader, KEXINIT and ECDH_INIT, the scp command
  line and a sink session, and every SFTP request. It found that
  `ssh_packet_recv` kept the length of a packet it refused; the
  reproducer stays in the test.

They run in about a second each on the developer machine and in two to
three seconds on TamXOs, within the 10 s of `test`.

## Notes from later rounds

- Nothing may write into code or string bytes; on the pages below
  `code_end` such a write faults under `CR0.WP`.
- Keep each fuzz test under about 3 s on TamXOs, so it stays well inside
  the 10 s of `test`.
- A change to paging or the early boot runs on `tamxos-next` once
  through SeaBIOS too (a file `/data/firmware` with `bios`): under UEFI
  the loader reports the kernel's region as reserved, under the BIOS it
  is usable RAM, and a fault there before the handlers work is a triple
  fault that takes the instance down.
