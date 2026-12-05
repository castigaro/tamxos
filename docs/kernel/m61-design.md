# M61 – The connector

ADR 0088 decides the shape; this page holds the details. Version
0.48.0, the connector of roadmap 5: TamXOs talks to its Linux guest.
The guest's memory becomes a space of its own in TamXL, `guest@T`,
whose rules make the double fetch a compile error
([types.md](../language/types.md#guest-pointers),
[checker.md](../language/checker.md#guest-reads)); every device model
of M60 reads the guest through it. Messages go over a `virtio-vsock`
device on the bus of M60a (`docs/kernel/m60a-design.md`), bulk data
through a shared-memory device whose BAR2 is backed by a share of M56b
(`docs/kernel/m56b-design.md`). A daemon in the guest image answers
requests; `lib/guest.tmxl` gives programs `guest_ask` and `guest_shm`,
and `vm ask` gives the shell the same.

## The pieces

| File | What |
| --- | --- |
| `seed/src/lang/sema.rs`, `ast.rs`, `guest_tests.rs` | the space `Space::Guest` and its checks in the seed, with accepted and refused programs |
| `kernel/tamxl/check.tmxl`, `types.tmxl`, `ast.tmxl`, `parser.tmxl`, `tests/check_test.tmxl` | the same space (`SP_GUEST` 6) and checks in the self-hosted compiler |
| `kernel/virt/guest.tmxl` | `VM_PCI_DEVS` 6, the kinds `VM_VIRTIO_VSOCK` 4 and `VM_PCI_SHM` 5, `VM_SHM_BASE`, `VM_SHM_MAX`, the `VM_VSOCK_*` constants, the records `VmVsockConn`, `VmVsock`, `VmShm` as `Guest.vsock` and `Guest.shm`, `VmPciDev.bar2_written` |
| `kernel/virt/guestmem.tmxl` | the only readers and writers of guest memory (`gm_rd8/16/32/64`, `gm_wr8/16/32/64`, `gm_copy_in`, `gm_copy_out`, `gm_host`), the page walk under them (`gm_at`, `gm_in`, `gm_out`, `gm_value_in`, `gm_value_out`), and the guest-layout records `VirtqDescG`, `VirtqAvailG`, `VirtqUsedG`, `VirtqUsedElemG`, `VirtioBlkReqG`, `VirtioNetHdrG`, `VsockHdrG` |
| `kernel/virt/vmvirtq.tmxl` | `vmvq_next`, `vmvq_desc`, `vmvq_push`, `vmvq_no_interrupt` through `guest@` paths; `vmvq_chain`, a whole chain copied in one walk; the old `vmvq_rd*`, `vmvq_wr*`, `vmvq_read`, `vmvq_write`, `vmvq_copy_in`, `vmvq_copy_out` and `vmvq_host` removed |
| `kernel/virt/vmblk.tmxl` | one walk per request into `[VmvqDesc; 128]`, the copy checked (`vmblk_data_ok`), the header read once; `vmblk_read`, `vmblk_write`, `vmblk_data_ok` take the copy |
| `kernel/virt/vmnet.tmxl` | the receive chain copied once for the room and the scatter (`vmnet_room(chain, n)`, `vmnet_scatter(g, chain, n, buf, len)`); one `trust guest@u8` per transmit buffer |
| `kernel/virt/vmvcon.tmxl`, `kernel/virt/vmboot.tmxl` | buffers through `gm_copy_in`; the kernel and initrd loads through a page buffer (`vmboot_page`) and `gm_copy_out`, `vmboot_copy(g, gpa, path, len, at, size)` |
| `kernel/virt/ept.tmxl` | `EPT_SHARED` (bit 11), `ept_map_bits`, `ept_map_shared`, `ept_unmap`; `ept_free_pt` leaves shared leaves alone |
| `kernel/virt/vmvsock.tmxl` | the vsock device and the host side of the protocol (`vmvsock_config`, `vmvsock_kick`, `vmvsock_poll`, `vmvsock_connect`, `vmvsock_state`, `vmvsock_send`, `vmvsock_recv`, `vmvsock_waiting`, `vmvsock_close`, `vmvsock_open_count`, `vmvsock_dev`, the lock) |
| `kernel/virt/vmshm.tmxl` | `vmshm_make`, `vmshm_free`, `vmshm_id`, `vmshm_release`, `VM_SHM_MIB` 4 |
| `kernel/virt/vmpci.tmxl` | the vsock and the shm device in `vmpci_setup`, BAR2, no line for the shm device in `vmpci_intx_sync` |
| `kernel/virt/vmvirtio.tmxl` | the vsock's configuration and notify go to `vmvsock_config` and `vmvsock_kick`; `vmvirtio_dev` is false for the shm kind |
| `kernel/virt/vmint.tmxl` | `vmint_poll` calls `vmvsock_poll` right after `vmnet_poll` |
| `kernel/virt/vm.tmxl` | the CID and the share in `vm_start_linux`, `vmshm_free` in `vm_end`, `vm_linux_extra`; the request engine (`VmAsk`, `vm_ask_begin`, `vm_ask_step`, `vm_ask_end`, `vm_ask_frame`, `vm_ask_nudge`, `vm_guest_alive`, `vm_guest_of`, `VM_ASK_*`) |
| `kernel/proc.tmxl` | the services 52 `PROC_SYS_GUEST_ASK` and 53 `PROC_SYS_GUEST_SHM`, `ProcGuestAskReq`, `proc_sys_guest_ask` (since M85d `virt_sys_guest_ask` in `kernel/virt/vmsys.tmxl`), `proc_sys_guest_shm` (since M85d `virt_sys_guest_shm`), `proc_ask_msg`, `PROC_ASK_SPINS` |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl`, `kernel/ssh/ssh.tmxl` | `vm ask` as the shell job `SHELL_JOB_ASK` (`shell_vm_ask_step`, `shell_vm_ask_abort`), the listing's `vsock` and `shm` parts |
| `kernel/main.tmxl` | embeds `lib/guest.tmxl` |
| `lib/sys.tmxl`, `lib/guest.tmxl` | `SYS_GUEST_ASK` 52, `SYS_GUEST_SHM` 53; the codes, `GuestAskReq`, `guest_ask`, `guest_ask_str`, `guest_shm`, `guest_code_text` |
| `programs/ask.tmxl` | asks the daemon under load and checks the share |
| `docker/guest/tamxd.c`, `Dockerfile`, `make-guest.sh` | the daemon, built statically; the vsock modules; `/init` starts the daemon |
| `kernel/virt/tests/guestmem_test.tmxl`, `vmvsock_test.tmxl`, `vmshm_test.tmxl` | host tests of the new parts |
| `kernel/virt/tests/ept_test.tmxl`, `vmvirtq_test.tmxl`, `vmpci_test.tmxl`, `vmvirtio_test.tmxl`, `vmint_test.tmxl`, `vmblk_test.tmxl`, `vmnet_test.tmxl`, `vmvcon_test.tmxl`, `vmdev_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl` | the additions to the existing tests |
| `scripts/guest-test.ps1` | the connector on `tamxos-next` |

## The space guest@ in the device models

`guest@T` is a guest-physical address of a `T`. It is never
dereferenced; `&d.f`, `&t[i]` and `&r.ring[k]` give the address of a
field or an element as `guest@F`, which a reader of `guestmem` takes.
A binding is used once per place: a second read of the same field, or
a read inside a loop it was bound outside without the loop's `for`
counter in the path, is a compile error. A guest pointer lives only in
locals and parameters and is made only by `trust guest@T` from a
`u64`, counted like every `trust`. A bootstrap from before M61 does not
know `guest@` and cannot build this kernel: deploy with `-Bootstrap`
or after a new `bootstrap-` release.

The hypervisor's code follows one convention on top of the rules: one
`trust guest@` per guest object per handling – a descriptor, a request
header, a buffer – bound to a local, every field of it read once
through `&d.f` by a `guestmem` reader; a chain is walked with one `var
d: guest@VirtqDescG` bound anew per descriptor; the same address is
never `trust`ed twice; what the code needs twice it keeps in a copy (a
`VmvqDesc`, a `VmVsockHdr`, a local array). A buffer read in pieces
takes a fresh `trust guest@u8 (addr + off)` per piece, a new object
each time (`vmblk`'s read and write, `vmvcon`, `vmboot`, the vsock's
payload where the ring wraps).

The build's trust count is the measure:

| File | `trust guest@` | What each is |
| --- | --- | --- |
| `kernel/virt/vmvirtq.tmxl` | 4 | the available ring in `vmvq_next`, the descriptor in `vmvq_desc`, the used ring in `vmvq_push`, the available ring's flags in `vmvq_no_interrupt` |
| `kernel/virt/vmblk.tmxl` | 5 | the request header, the status byte, the answer of get id, the data pieces of a read and of a write |
| `kernel/virt/vmnet.tmxl` | 2 | a transmit buffer in the gather, a receive descriptor in the scatter |
| `kernel/virt/vmvcon.tmxl` | 1 | a transmit buffer |
| `kernel/virt/vmboot.tmxl` | 1 | a page of the kernel or the initrd |
| `kernel/virt/vmvsock.tmxl` | 3 | a transmit header (ten fields, each read once), a payload piece, a writable receive descriptor |
| `kernel/virt/guestmem.tmxl` | 0 | (11 `trust u64 p`, one per reader or writer, back to an address for the walk) |

`vmblk` shows what the rules bought: before M61 it walked a chain once
to check it and again to transfer it, and the guest could change a
descriptor in between. Now `vmvq_chain` copies the chain once, the copy
is checked whole, and the transfer uses the copy.

## The readers of guestmem

`kernel/virt/guestmem.tmxl` is the only code that reads or writes guest
physical memory. Every reader and writer is `in any` and converts its
one guest pointer with `trust u64`; the page walk goes through
`ept_host_frame(g.ept, ...)`, page by page, and answers false when a
page is not mapped.

| Procedure | What |
| --- | --- |
| `gm_rd8`, `gm_rd16`, `gm_rd32`, `gm_rd64(g, p, v: @u64) -> bool` | one value, little-endian, zero-extended into `v` |
| `gm_wr8`, `gm_wr16`, `gm_wr32`, `gm_wr64(g, p, v: u64) -> bool` | one value, little-endian |
| `gm_copy_in(g, p: guest@u8, dst, n) -> bool` | `n` bytes out of the guest |
| `gm_copy_out(g, p: guest@u8, src, n) -> bool` | `n` bytes into the guest; the pages before an unmapped one are written |
| `gm_host(g, p: guest@u8) -> u64` | the host address of the byte, 0 when unmapped, for the few places that must touch a page directly |

The helpers under them, `gm_at`, `gm_in`, `gm_out`, `gm_value_in` and
`gm_value_out`, take plain `u64` addresses and so bypass `guest@`;
outside `guestmem.tmxl` only host tests call them, to play the guest.

The guest-layout records are declared here so that every model reads
through the same paths: `VirtqDescG` (`addr`, `len`, `flags`, `next`),
`VirtqAvailG` (`flags`, `idx`, `ring : [u16; 0]`), `VirtqUsedG`
(`flags`, `idx`, `ring : [VirtqUsedElemG; 0]`), `VirtqUsedElemG`
(`id`, `len`), `VirtioBlkReqG` (`kind`, `reserved`, `sector`),
`VirtioNetHdrG` (10 bytes) and `VsockHdrG` (44 bytes). An array of
length 0 in a record has no bound, like the bytes of a `str`, so
`&a.ring[k]` takes any `k`.

## The vsock device

### On the bus

`vmpci_setup` puts the vsock after the network card and the shm
device after the vsock: with a disk the bus holds the disk in slot 1,
the console in 2, the card in 3, the vsock in 4 and the shm device in
5; without a disk the console in 1, the card in 2, the vsock in 3 and
the shm device in 4. The vsock is a transitional virtio-pci device on
the legacy transport of M60a: device id `0x1012`, subsystem id 19,
class `0x078000`, three queues of 128 entries (0 receive, 1 transmit, 2
event), no features, an MSI-X page and an INTx line like the other
devices. Linux's legacy probe takes any id from `0x1000` to `0x103F`
and reads the device type from the subsystem id, so its `vsock` driver
binds although QEMU never made such a device. The configuration is
`guest_cid` as a u64 at offset 0 (`vmvsock_config`), zeros after it.

TamXOs is CID 2 (`VM_VSOCK_HOST_CID`); `vm_start_linux` gives the guest
in slot `k` the CID `3 + k` before `vmpci_setup`.

### The packet header

44 bytes, little-endian, `VsockHdrG`: `src_cid` u64, `dst_cid` u64,
`src_port` u32, `dst_port` u32, `len` u32, `kind` u16 (1 stream), `op`
u16, `flags` u32, `buf_alloc` u32, `fwd_cnt` u32.

| `op` | Name | From the guest | To the guest |
| --- | --- | --- | --- |
| 1 | REQUEST | answered with RST, nothing listens on TamXOs | opens a connection |
| 2 | RESPONSE | opens the connection whose local port is `dst_port` | – |
| 3 | RST | closes; while connecting the state is `REFUSED` | refuses or ends |
| 4 | SHUTDOWN | bits accumulate in `peer_shut`; both bits close | after the data, flags 3 |
| 5 | RW | the payload into `in_buf` | the waiting message |
| 6 | CREDIT_UPDATE | refreshes the peer's credit | when the room grew |
| 7 | CREDIT_REQUEST | owes a CREDIT_UPDATE | – |

### From the guest: the transmit queue

A notify of queue 1 runs `vmvsock_kick` on the guest's core inside the
exit; `vmvsock_tx` takes each chain. The chain is copied once with
`vmvq_chain`, at most `VMVSOCK_CHAIN` (20) descriptors, and checked
whole: broken or longer, a writable descriptor, a first descriptor
under 44 bytes, or a payload shorter than the header's `len` drop it.
The header is read once through `h = trust guest@VsockHdrG` and its ten
fields through `&h.*` into the copy `VmVsockHdr` (`vmvsock_hdr_in`);
the header may share its descriptor with the payload. A packet whose
source is not the guest's CID, whose destination is not CID 2 or whose
type is not stream is dropped and counted. Every header refreshes the
connection's `peer_buf_alloc` and `peer_fwd_cnt`. A RW's payload is
copied into `in_buf` at `in_tail` (`vmvsock_payload_in`, a fresh guest
object per piece where the ring wraps); a payload beyond the room is
dropped and counted, which the guest's credit accounting prevents.
REQUESTs from the guest and packets for unknown connections get an RST
from a queue of 8 on the device (`VmVsock.rst`, overflow counted); an
RST is never answered. The guest's SHUTDOWN with both bits closes the
connection and is answered with an RST, since Linux would otherwise
hold the socket for 8 s; one bit only is recorded, and `send` refuses
once the guest shut its receive side. Each chain goes back with length
0 and an interrupt, and what the chain made the guest owed is sent at
once.

### To the guest: the receive queue

`vmvsock_poll(g)` runs first in every `vmint_poll` after `vmnet_poll`,
so a halted guest wakes for a packet, and on a receive kick. It does
nothing without a vsock or before DRIVER_OK. While something is owed
and a chain is available, `vmvsock_pick` names the next packet in a
fixed order: waiting RSTs first, then per connection the REQUEST, the
RW while the credit allows, a CREDIT_UPDATE, and the SHUTDOWN after the
RW went out. Header and payload are built as one buffer
(`vmvsock_hdr_out`: source CID 2, destination the guest's CID, the
ports, `len`, kind 1, the op, flags, `buf_alloc` = `VM_VSOCK_IN`,
`fwd_cnt` the bytes the reader consumed) and scattered over the chain's
writable descriptors (`vmvsock_scatter`, a fresh guest object per
descriptor), so Linux's single buffer of 4 KiB plus 44 and a split one
both work. `vmvsock_commit` then marks it sent; every packet carries
`fwd_cnt` and clears an owed CREDIT_UPDATE. A RW goes out only while
`peer_buf_alloc - (tx_cnt - peer_fwd_cnt) >= len`, the in-flight count
taken modulo 2^32; else it waits. A chain too short is handed back
empty and counted, and the packet waits for the next chain. The event
queue takes the guest's buffers and sends nothing.

### The host side

All `in any`, `k` the guest's slot:

| Procedure | What |
| --- | --- |
| `vmvsock_connect(k, port)` | a free entry (`FREE`, `CLOSED` or `REFUSED`), local port `1024 + next_port % 60000`, `CONNECTING` with a REQUEST owed; the index or `VM_VSOCK_CONNS` |
| `vmvsock_state(k, c)` | the `VM_VSOCK_*` state; `CLOSED` once the guest is gone or `c` is out of range |
| `vmvsock_send(k, c, src, n)` | up to `VM_VSOCK_OUT` (4096) bytes as one RW while open, nothing else waits and no shutdown was asked; the bytes taken, 0 when busy |
| `vmvsock_recv(k, c, dst, max)` | the bytes waiting in `in_buf`, also after the close; advances `in_head` and `fwd_cnt`, owes a CREDIT_UPDATE once the room grew by half the buffer |
| `vmvsock_waiting(k, c)` | the bytes waiting |
| `vmvsock_close(k, c)` | graceful: the waiting RW, then a SHUTDOWN with flags 3, `CLOSED` once sent; a connection still connecting closes at once, with an RST only if its REQUEST went out; at once when the guest is gone |
| `vmvsock_open_count(g)` | connections connecting or open |

A guest has `VM_VSOCK_CONNS` (4) connections; each keeps `in_buf` of
`VM_VSOCK_IN` (16 KiB) by position (`in_tail` counts bytes ever
received, the reader follows `in_head`) and `out_buf` of 4 KiB with its
operation.

### The lock

The device model runs on the guest's core inside its exits, while
`vmint_poll` for a halted guest and the services run on the first core.
Every access to `g.vsock` takes `g.vsock.lock` with `atomic.cas`,
spinning with `cpu.pause` (`vmvsock_lock`, `vmvsock_try_lock`,
`vmvsock_unlock`). The lock is held while guest memory is copied but
never around `fs` or `net`. The queue state stays unlocked, since only
the guest's core or the halt poll touches it.

### The counts

`VmVsock.rx_packets` counts packets from the guest, `tx_packets`
packets to it, `dropped` malformed chains, foreign packets, payloads
beyond the room, receive chains too short and RSTs beyond the queue.
`vm` shows the open connections, `rx_packets` and `tx_packets`.

## The shared memory

### The device

The shm device is a plain PCI device with the ids of QEMU's ivshmem:
vendor `0x1AF4`, device `0x1110`, revision 1, class `0x050000`,
subsystem `0x1AF4:0x1110`, no capabilities, no interrupt pin, no MSI-X
page and no queues. BAR0 and BAR1 read 0; BAR2 reads `VM_SHM_BASE |
0x8` (`0xE0000000`, 32-bit, prefetchable), and its all-ones probe gives
the size of the share rounded up to a power of two, at least 1 MiB
(`VmPciDev.bar2_written`). `vmpci_intx_sync` skips a device whose line
is `VM_PCI_NONE`, so the device never drives IRQ 0; `vmvirtio_dev` is
false for it, so no port reaches it. The guest has no driver for it and
reads only its configuration; an access to BAR2 goes through the EPT
straight to the share's frames.

### The share

`vm_start_linux` calls `vmshm_make(g, VM_SHM_MIB)` after `vmpci_setup`;
a failure is `VM_START_MEM`. `vmshm_make` makes a share of `mib` MiB
(at most `VM_SHM_MAX`, 64 MiB) for the guest's user with
`SHARE_WRITE`, holds one reference on it like a window that maps it
(`refs + 1`), and maps every frame at `VM_SHM_BASE + 4096 × k` with
`ept_map_shared`, which sets `EPT_SHARED` (bit 11, ignored by the
hardware) in the leaf. The EPT tables it takes count in `g.frames`; on
a failure partway the pages already mapped are cleared with
`ept_unmap` and the share is released. `g.shm.share` is the share's
index plus one, `g.shm.pages` its pages. `vm_linux_extra` adds the
share's pages and their tables to what a start needs.

`vm_end` calls `vmshm_free(g)` before the VMCS and `ept_free`: it
releases the guest's reference (`vmshm_release`, `share_free` at zero)
and clears `g.shm`; the EPT entries stay for `ept_free`, whose
`ept_free_pt` skips leaves with `EPT_SHARED`, since the share's frames
are not the guest's. A program that still maps the share keeps the
frames after the guest ends; the last reference frees them.
`vmshm_id(g)` is the share's id or 0. `vmshm_make` and `vmshm_free`
touch `share_table`, a plain static, so they run on the first core.

A program of the same user maps the share with `sys_share_map` and the
id that `guest_shm` gives; the daemon maps the device's `resource2`
through sysfs. Messages over vsock name offsets in it.

## The request engine and the services 52 and 53

`kernel/virt/vm.tmxl` holds one request engine that the service and the
shell share. A `VmAsk` keeps the guest's slot and process id, the
connection, the phase, the deadline, the answer's length, the bytes
taken, the length's bytes so far, the cap, whether the last step moved,
and the code.

| Procedure | What |
| --- | --- |
| `vm_guest_alive(k, pid)` | slot `k` holds the live guest `pid` |
| `vm_guest_of(pid, uid, admin)` | the slot of a live guest the user may reach (its owner or an admin), `VM_NONE` else |
| `vm_ask_begin(a, pid, uid, admin, cap)` | `NO_GUEST` without such a guest, `NO_DAEMON` without a vsock, `BUSY` without a free connection; else connects to port `VM_ASK_PORT` (5000) with a deadline of `VM_ASK_MS` (2000) |
| `vm_ask_step(a, msg, n, buf, max)` | one step of the phases `CONNECT`, `SEND`, `LEN`, `BODY`, `DONE`; the answer's bytes moved into `buf` |
| `vm_ask_end(a, code)` | closes the connection and sets the code |
| `vm_ask_frame(out, req, n)` | the message: a 4-byte little-endian length, then the bytes |
| `vm_ask_nudge(k)` | wakes and queues a halted guest for an asker that waits on the first core |

A request is at most `VM_ASK_MAX` (4092) bytes, so its frame fits one
RW; an answer is at most `VM_ASK_ANSWER_MAX` (64 KiB) and the asker's
cap. The wait for the connection lasts at most 2 s, the wait for the
answer another 2 s. The codes are `VM_ASK_OK` 0, `NO_GUEST` 1,
`NO_DAEMON` 2 (refused, or closed before the answer), `TIMEOUT` 3,
`TOO_BIG` 4, `BUSY` 5, `ARG` 6. On every exit the connection is closed.

Service 52 (`PROC_SYS_GUEST_ASK`, `SYS_GUEST_ASK`) takes a
`ProcGuestAskReq` from the program (`guest`, `req`, `n`, `out`, `cap`,
and `got` and `code` written back), copied in with `proc_req_in` and
back with `proc_req_done`. Both buffers are checked with
`proc_range_ok` before the start. The static `proc_ask_msg` holds the
framed request, filled from program memory right before each send
attempt with no yield between. Each round runs one `vm_ask_step`
through a buffer of 512 bytes on the stack, and every write into the
program's memory is checked again. A round without progress yields: the
first `PROC_ASK_SPINS` (8) as `PROC_READY`, then as `PROC_SLEEP` with
`wake_at` one tick ahead, each through `proc_block_now`. A buffer
outside the program is `PROC_SYS_FAIL`, which `guest_ask` maps to
`GUEST_E_ARG`.

Service 53 (`PROC_SYS_GUEST_SHM`, `SYS_GUEST_SHM`) takes the guest's
process id in `b` and returns `vmshm_id` of a guest the program's user
may reach, else 0. Both services run in `proc_serve` on the first core
and reach the `Guest` through `vm_guests`.

## lib/guest.tmxl and programs/ask.tmxl

`lib/guest.tmxl` is embedded by `kernel/main.tmxl` like
`lib/thread.tmxl`, so `use "/lib/guest.tmxl"` works on TamXOs and under
`tamxlc` from the repository root. It holds the codes `GUEST_OK` 0,
`GUEST_E_NO_GUEST` 1, `GUEST_E_NO_DAEMON` 2, `GUEST_E_TIMEOUT` 3,
`GUEST_E_TOO_BIG` 4, `GUEST_E_BUSY` 5, `GUEST_E_ARG` 6,
`GUEST_REQ_MAX` 4092, the record `GuestAskReq`, and:

| Procedure | What |
| --- | --- |
| `guest_ask(id, req, n, out, cap, got) -> u64` | the daemon's answer in `out`, its length in `got`; the code |
| `guest_ask_str(id, s, out, cap, got) -> u64` | the same with a string as the request |
| `guest_shm(id) -> u64` | the share's id for `sys_share_map`, 0 without one |
| `guest_code_text(code) -> str` | the words of a code for a log line |

`code` starts as `GUEST_E_NO_GUEST`, so under `tamxlc run`, where every
service answers 0, a program reports no guest.

`programs/ask.tmxl` takes the guest's id as its argument. It asks
`uname` once, then `date` and `run echo hi` a hundred times each, maps
the share, fills its first 64 KiB with `k & 0xFF`, asks `sum 0 65536`
and `fill 65536 4096 170`, and checks the bytes. Its log lines are
`ask: uname …`, `ask: date N/100 run N/100 in X ms`, `ask: share <id>
mapped 4096 KiB`, `ask: sum A own B equal`, `ask: fill seen`, `ask:
done`, and `ask: <req> refused: <text> (<code>)` for every refusal.

## The daemon and the guest image

`docker/guest/tamxd.c` is built statically in the helper's Dockerfile
(`gcc -static -Os -s`, with `gcc` and `libc6-dev`) and copied by
`make-guest.sh` to `/sbin/tamxd`, which prints `tamxd <n> bytes`.
`make-guest.sh` unpacks the modules `vsock`,
`vmw_vsock_virtio_transport_common` and `vmw_vsock_virtio_transport`
after the network's, and `/init` loads them and starts the daemon in
the background before the shell.

The daemon opens `socket(AF_VSOCK, SOCK_STREAM)`, binds to
`VMADDR_CID_ANY` port 5000, listens and prints `tamxd: listening on
vsock port 5000`. It accepts one connection at a time with
`SO_RCVTIMEO` of 10 s, so an asker that went away cannot block it.
Every message is a 4-byte little-endian length and at most 4092 bytes,
the answer framed the same way:

| Request | Answer |
| --- | --- |
| `uname` | the line `uname -a` prints, from `uname(2)` |
| `date` | the current time as `date` prints it |
| `run <command>` | the output of `popen`, at most 60000 bytes |
| `sum <offset> <len>` | the decimal sum of those bytes of the shared memory |
| `fill <offset> <len> <byte>` | `ok` after writing the byte there |
| anything else | `error: unknown command` |

The shared memory is BAR2 of the PCI device `1af4:1110` under
`/sys/bus/pci/devices/*/`, opened as `resource2` and mapped with `mmap`
on the first `sum` or `fill`; without it the answer is `error: no
shared memory`. Errors go to stderr; a bad message never ends the
daemon.

## The shell

`vm ask <id> <text>` sends the rest of the line to the daemon and
prints the answer, or `vm: no guest`, `vm: no daemon`, `vm: timeout`,
`vm: answer too big`, `vm: busy`. It runs as the shell job
`SHELL_JOB_ASK` (5), stepped from `shell_pump` (`shell_vm_ask_step`)
over SSH; a shell that is not pumped, the desktop's, loops
synchronously with `vm_ask_nudge` and `cpu.pause`, which holds the
desktop up to about 4 s at worst. `shell_vm_ask_abort` closes an
unfinished request from `shell_reset` and `ssh_end_session`.
`SHELL_VM_USAGE` and the help line include `ask`.

The `vm` listing adds ` vsock <open> rx <n> tx <n>` for a guest with a
vsock and ` shm <MiB>M id <id>` for one with a share, after the `net`
part: `guest 0 pid 7 running  linux exits 4183 irq 912 disk 64M blk
310/42 net 02:54:58:12:34:57 rx 812 tx 455 vsock 0 rx 24 tx 18 shm 4M
id 513 262668K con 21345`.

## Tests

- `kernel/virt/tests/guestmem_test.tmxl`: every reader and writer on a guest
  from the test pmm, page crossings, unmapped pages refused, `gm_host`,
  records read field by field through paths, a table read with a `for`
  counter.
- `kernel/virt/tests/vmvsock_test.tmxl`: a connect puts a REQUEST with the
  right header into the receive queue; a RESPONSE from the guest opens
  it; a send becomes a RW with the credit fields; a RW from the guest
  lands in `in_buf`, `recv` gives it and raises `fwd_cnt`; a
  CREDIT_REQUEST gets a CREDIT_UPDATE; exhausted credit holds a RW back
  until a CREDIT_UPDATE; SHUTDOWN and RST close; a REQUEST from the
  guest gets an RST; two connections at once; a chain too short
  counted; the lock taken and given; a guest gone; `pmm_free_frames`
  back at the end.
- `kernel/virt/tests/vmshm_test.tmxl`: the refusals, the share mapped at the
  BAR's addresses through `ept_host_frame`, a byte written with
  `gm_wr8` seen in the share's frame, the share kept past the guest
  while a program maps it and freed with the last reference,
  `pmm_free_frames` back at the end.
- `kernel/virt/tests/ept_test.tmxl` (19): `ept_map_shared`, `ept_unmap`,
  `ept_free` leaving a share's frames alone.
  `kernel/virt/tests/vmvirtq_test.tmxl` (12): `vmvq_chain`.
  `kernel/virt/tests/vmpci_test.tmxl` (2, 13a, 13b, 14): the layout with and
  without a disk, the vsock's header (BAR0 `0xC100`, BAR1
  `0xFEB04000`, line 13, three queues), the shm device's header and its
  BAR2 size mask. `kernel/virt/tests/vmvirtio_test.tmxl` (12): the vsock's
  configuration and a transmit notify reaching `vmvsock_kick`.
  `kernel/virt/tests/vmint_test.tmxl` (16): a REQUEST owed to the guest is
  pending as the vsock queue's MSI-X vector. `vmblk_test`, `vmnet_test`
  and `vmvcon_test` moved to `gm_*`; `vmdev_test` (22) reads all ones
  past the six slots of the bus.
- `kernel/tests/proc_test.tmxl` (452): the services 52 and 53 on a
  guest in slot 2: too big, no guest, another user's guest, no vsock,
  every connection taken, a buffer outside the program, the share's id.
  `kernel/tests/shell_test.tmxl` (245): the usage and help strings, `vm:
  no guest`, the `vm ask` usage, the listing's `vsock` and `shm` parts.
- The compilers: `seed/src/lang/guest_tests.rs` and
  `kernel/tamxl/tests/check_test.tmxl` hold the accepted and refused
  programs of the space with the same messages; `selfhost-test` keeps
  the kernel's bytes equal, since the code generator did not change.
- `scripts/guest-test.ps1` (`tamxos-next`, nested): builds the helper
  with `tamxd`, uploads the guest's files, `ask.tmxl`, `par.tmxl`,
  `sys.tmxl` and `guest.tmxl`; `vm ask` names a missing guest; after
  `vm start linux` the console shows `tamxd: listening on vsock port
  5000` and no failed `insmod`; `vm ask <id> uname` prints a `Linux …
  x86_64 GNU/Linux` line, `run echo hi` prints `hi`, `date` a time, an
  unknown command `error: unknown command`; `vm` lists `vsock … rx …
  tx … shm 4M id`; `mem` counts the share; `ask.tmxl` under `par spin
  16` logs 100 answers to `date` and 100 to `run echo hi`, the share
  mapped, the sums equal, the fill seen, nothing refused, and ends
  `done 0`; after `vm stop`: no guests, `vm ask` names the guest
  missing, the shares line as before, the free memory within 2 MiB, no
  `guests:` line in `mem`, `promisc off` in `net`.

## Known limits of M61

One connection per request and four per guest; requests up to 4 KiB,
answers up to the caller's buffer and 64 KiB; a 2 s wait for the
connection and 2 s for the answer. No connection from the guest to
TamXOs: nothing listens, so the guest's REQUESTs get an RST. The event
queue takes buffers and never sends anything. A connection whose RW
never gets credit keeps its slot until the guest ends, with no timeout.
A program killed while it waits in service 52 leaves its connection
open until the daemon's 10 s idle timeout closes it. The desktop's
shell holds the desktop while `vm ask` waits, up to about 4 s. The
share's size is fixed at the guest's start (4 MiB). The daemon answers
one connection at a time. The zero page, GDT, command line and MP
table in `vmboot` are still written through host pointers
(`vmboot_host`): they are the hypervisor's writes, not reads of guest
data. The failure of `ept_map_shared` partway through `vmshm_make` is
not tested on the host. The vsock modules' names, the `mmap` of
`resource2` and `SO_RCVTIMEO` on vsock are checked only by the live
run. The rule of the space refuses some correct programs: two reads of
one field in two branches, a dynamic index outside a `for`, a helper
that takes the same pointer twice; the fixes are a copy, a counter or a
fresh `trust`.

## What comes next

M62, handing devices over: the IOMMU of M57 set up with page tables
per guest and interrupt remapping, so that a real device leaves TamXOs
for the guest and comes back when the guest ends – first a network
card behind QEMU's emulated IOMMU on `tamxos-next`, then on the Lenovo.
