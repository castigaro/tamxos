# M64a – Language models in the guest

ADR 0091 decides the shape; this page holds the details. Version
0.51.0, the first half of M64 "First uses" of roadmap 5: a TamXOs
program sends a prompt through the connector of M61
(`docs/kernel/m61-design.md`) to the model server Ollama in a Linux
guest and shows the answer as it comes. The second half, video decoded
by the card into a TamXOs window, is M64b (0.52.0). The connector
answered one framed request with one framed answer within two seconds;
a model loads for many seconds and then writes its answer token by
token. This round therefore adds streams to the connector, a daemon
command that relays HTTP as a stream, a disk image with Ollama and a
model, guests up to 16 GiB, and two programs. TamXOs itself knows
neither HTTP nor JSON nor CUDA: the kernel moves frames, the daemon
relays, the program parses.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/vm.tmxl` | `VmStream`, `vm_streams` (`VM_STREAMS` 8), `VM_STREAM_FIRST_MS`, `VM_STREAM_IDLE_MS`, `VM_ASK_NO_STREAM` 7, `VM_STREAM_WAIT`, `VM_STREAM_SHELL`; `vm_stream_open`, `vm_stream_step`, `vm_stream_sent`, `vm_stream_read`, `vm_stream_fail`, `vm_stream_close`, `vm_stream_close_pid`, `vm_stream_owned`, `vm_stream_at`, `vm_guest_find`; `VM_LINUX_MIB_MAX` 16384; the guest's name noted in `vm_start_linux` |
| `kernel/virt/guest.tmxl` | `VM_RAM_LOW_TOP` `0xC0000000`, `VM_RAM_HIGH_BASE` `0x100000000`; the appended `Guest` fields `name` and `name_len` |
| `kernel/virt/ept.tmxl` | `EPT_MAX_BYTES` 16 GiB, `ept_ram_gpa`, `ept_build_split`; `ept_build` maps the RAM below 3 GiB and from 4 GiB on |
| `kernel/virt/vmboot.tmxl` | `vmboot_low`; `vmboot_layout` keeps the initrd in the low RAM, `vmboot_e820` writes a fifth entry for RAM above 4 GiB |
| `kernel/proc.tmxl` | the services 54 to 57 (`PROC_SYS_GUEST_OPEN`, `_READ`, `_CLOSE`, `_FIND`), the records `ProcGuestOpenReq`, `ProcGuestReadReq`, `ProcGuestFindReq`, `proc_guest_wait` (since M85d `vmsys_wait` in `kernel/virt/vmsys.tmxl`), `proc_sys_guest_open` (since M85d `virt_sys_guest_open`), `proc_sys_guest_read` (since M85d `virt_sys_guest_read`), `proc_sys_guest_find` (since M85d `virt_sys_guest_find`); `proc_end` closes a program's streams |
| `lib/sys.tmxl` | `SYS_GUEST_OPEN` 54, `SYS_GUEST_READ` 55, `SYS_GUEST_CLOSE` 56, `SYS_GUEST_FIND` 57 |
| `lib/guest.tmxl` | `GUEST_E_NO_STREAM` 7, `GuestOpenReq`, `GuestReadReq`, `GuestFindReq`, `guest_open`, `guest_open_str`, `guest_read`, `guest_close`, `guest_find`, `guest_http` |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm stream <id> <request>` (`SHELL_JOB_STREAM` 6, `Shell.vm_stream`, `shell_vm_stream`, `shell_vm_stream_step`, `shell_vm_stream_text`), `vm: no free stream`, `SHELL_VM_DISK_MAX` 65536, the usage and help lines |
| `docker/guest/tamxd.c` | the commands `stream <n> <ms>` and `http <METHOD> <port> <path>`, the test mode `tamxd -t <port>` |
| `docker/guest/Dockerfile`, `docker/guest/make-guest.sh` | `libcuda1` and `libnvidia-ptxjitcompiler1` in the gpu initramfs; Ollama and `qwen2.5:0.5b` fetched in the image, the disk image `/out/gpu/disk` with `/ollama/start.sh`; `/init` of the gpu set mounts it and starts Ollama |
| `programs/stream.tmxl` | reads a stream of the daemon's test command for `guest-test` |
| `programs/llm.tmxl` | a prompt to the model, the answer into the log |
| `programs/chat/main.tmxl`, `programs/chat/json.tmxl` | the chat window, and the JSON helpers both programs share |
| `kernel/tests/shell_test.tmxl`, `ept_test.tmxl`, `vmboot_test.tmxl`, `apps_test.tmxl` | the host tests of the streams, the bigger guests and the JSON |
| `scripts/guest-test.ps1` | the sections 3 (a stream to a missing guest), 5b, 6b and 6c |

## Streams

### The engine

A stream is one vsock connection to the daemon `tamxd` on port 5000
that stays open: the request goes out as one frame, as for `vm ask`, and
the daemon answers with frames as it has them. A frame is still a
4-byte little-endian length and its bytes; a frame of length 0 ends the
stream, and the daemon then closes the connection. Since the end is a
frame of length 0, a frame of length 0 is never data, and the daemon
never sends an empty line as a frame.

`kernel/virt/vm.tmxl` holds `VM_STREAMS` 8 streams in `vm_streams`, for all
programs and shells together. A `VmStream` holds whether it is taken,
its owner (the program's process id, or `VM_STREAM_SHELL` 0 for a
shell), a `VmAsk` with slot, guest, connection, phase, deadline and the
frame's length, the framed request (`msg`, 4096 bytes, `msg_n`), the
frames taken, the bytes of the current frame in the reader's buffer
(`fgot`), whether that frame is too big for the reader (`big`), whether
the last step ended a frame (`frame_end`) and whether the last read
moved (`moved`). The engine reuses the request engine of M61:
`vm_ask_begin` connects, `vm_ask_frame` frames the request,
`vm_ask_step` connects and sends, `vm_ask_end` closes.

- `vm_stream_open(owner, pid, uid, admin, req, n, out)` takes a free
  stream, frames the request (up to `VM_ASK_MAX` 4092 bytes, else
  `VM_ASK_TOO_BIG`) and begins the connection to the guest with that
  process id that the user may reach; the index goes to `out`. No free
  stream is `VM_ASK_NO_STREAM`.
- `vm_stream_step(st, buf, max)` is the low-level step: in the
  connect and send phases it steps `vm_ask_step`; then it reads a
  frame's length and up to `max` of its bytes into `buf`, partial
  frames included, and sets `frame_end` when a frame is complete. The
  shell uses it to print bytes as they come.
- `vm_stream_sent(s)` steps until the request went out:
  `VM_STREAM_WAIT` while it connects or sends, `VM_ASK_OK` once it
  waits for frames, else the code it ended with.
- `vm_stream_read(s, buf, cap, got)` hands over whole frames only: the
  caller keeps the same buffer until a frame is complete, since the
  frame is gathered there across calls. It answers `VM_ASK_OK` with the
  length in `got`, `VM_ASK_OK` with `got` 0 at the end,
  `VM_ASK_TOO_BIG` for a frame larger than `cap` (drained through a
  512-byte sink, the stream goes on), `VM_STREAM_WAIT` (0xFF, never
  given to a program) while no frame is complete, or the code the
  stream ended with.
- `vm_stream_fail(s, code)` ends a stream with a code while it stays
  taken, so its reader learns why; `vm_stream_close(s)` closes the
  connection and frees the entry; `vm_stream_close_pid(pid)` closes
  every stream of a program and never one of `VM_STREAM_SHELL`.
- `vm_stream_owned(s, owner)` and `vm_stream_at(s)` check and reach an
  entry; `vm_guest_find` is below under the services.

### The end

- A frame of length 0 ends the stream with `VM_ASK_OK`.
- The daemon closing the connection between frames, after at least one
  frame, ends it with `VM_ASK_OK` too; that is how a plain command of
  M61 (`uname`) ends as a stream of one frame.
- A close before the first frame or inside a frame is
  `VM_ASK_NO_DAEMON`, and so is a guest that ended meanwhile
  (`vm_guest_alive`).
- A frame beyond `VM_ASK_ANSWER_MAX` (64 KiB) ends the stream with
  `VM_ASK_TOO_BIG`.

### The timeouts

The connection and the sending have 2 s (`VM_ASK_MS`) as in M61. Once
the request is out the deadline is `VM_STREAM_FIRST_MS` (120000 ms),
since a model server may load its model first; every step that moves
sets it to `VM_STREAM_IDLE_MS` (30000 ms) from then on. A deadline
passed ends the stream with `VM_ASK_TIMEOUT`.

### How a stream is pumped

A stream is stepped by its reader only: by the service loop of
`guest_read` on the first core, or by the shell's pump for `vm stream`,
as `vm ask` is; there is no poll of its own in the main loop. What the
daemon sends meanwhile waits in the connection's `in_buf` (16 KiB), and
the vsock's credit holds the daemon back once it is full, so a slow
reader slows the daemon instead of losing data.

### proc_end

`proc_end` calls `vm_stream_close_pid(p.pid)` in the branch of a
program, beside ending its threads, so an ended or killed program
leaves no stream and no connection holding the daemon. A shell's
stream is closed by `shell_vm_ask_abort`, which a shell's reset and the
end of an SSH session run.

## The services 54 to 57

The numbers are `PROC_SYS_*` in `kernel/proc.tmxl` and `SYS_*` in
`lib/sys.tmxl`; the compilers did not change. Every pointer goes through
`proc_range_ok`, every request record is copied into `me.req` first
(`proc_req_in`, `proc_req_done`) as for the other services. The codes
are those of `vm ask` and `lib/guest.tmxl`: 0 OK, 1 no guest, 2 no
daemon, 3 timeout, 4 too big, 5 busy, 6 bad argument, 7 no stream.

| Number | Service | Request | Answer |
| --- | --- | --- | --- |
| 54 | `guest_open` | `ProcGuestOpenReq { id, req, n, handle }` | the code; the handle in `handle` |
| 55 | `guest_read` | `ProcGuestReadReq { handle, out, cap, got }` | the code; the frame's length in `got` |
| 56 | `guest_close` | the handle in `b` | `VM_ASK_OK` or `VM_ASK_NO_STREAM` |
| 57 | `guest_find` | `ProcGuestFindReq { name, n }` | the guest's process id, 0 for none |

- **54** (`proc_sys_guest_open`) refuses a request beyond 4092 bytes,
  opens the stream for the program's pid and yields until the request
  went out (`vm_stream_sent`), so it reports `no daemon` or a timeout
  itself; on success the handle is the stream's index plus one.
- **55** (`proc_sys_guest_read`) yields like `guest_ask` until a whole
  frame or the end is there: `proc_guest_wait` makes the thread ready
  again for the first `PROC_ASK_SPINS` empty rounds, then lets it sleep
  a tick per round. It writes the frame straight into `r.out`, checked
  with `proc_range_ok` on every round; a buffer that went bad ends the
  stream with `VM_ASK_ARG` and answers `SYS_FAIL`.
- **56** closes the stream, also before its end, so the daemon stops
  sending.
- **57** (`proc_sys_guest_find`, `vm_guest_find`) answers the process id
  of the newest live Linux guest started from `/vm/<name>/` (names of 1
  to `VMBOOT_NAME_MAX` 32 bytes) that the program's user may reach, its
  owner or an admin. `vm_start_linux` notes the name in the appended
  `Guest` fields `name` and `name_len`.

Handles belong to the program's pid, so its threads share them; a handle
of another program, or one already closed, gives `VM_ASK_NO_STREAM`.

## lib/guest.tmxl

Embedded as before, every procedure `in any`:

- `guest_open(id, req: @u8, n, handle: @u64) -> u64` and
  `guest_open_str(id, s: str, handle) -> u64` open a stream and wait
  until the request went out.
- `guest_read(handle, out: @u8, cap, got: @u64) -> u64` waits for the
  next frame; `GUEST_OK` with `got` 0 is the end, `GUEST_E_TOO_BIG` a
  frame larger than `cap` (skipped, the stream goes on).
- `guest_close(handle)` returns nothing.
- `guest_find(name: str) -> u64`, 0 for none.
- `guest_http(id, method: str, port, path: str, body: @u8, n, handle)
  -> u64` builds the request `http <METHOD> <port> <path>`, a line end
  and the body in `static guest_http_buf [4092]` and opens the stream;
  a request that does not fit is `GUEST_E_TOO_BIG`. The daemon answers
  with the status code as the first frame, then each line of the
  response's body.
- `GUEST_E_NO_STREAM` 7; `guest_code_text` answers `no stream`.
- The records `GuestOpenReq`, `GuestReadReq`, `GuestFindReq` have the
  layouts of the kernel's.

## vm stream and the quotes

`vm stream <id> <request>` (any user who may `vm ask` that guest) sends
the rest of the line as the request and runs as the shell's job
`SHELL_JOB_STREAM` 6 with the stream's index plus one in the appended
`Shell.vm_stream`. `shell_vm_stream_step` prints a frame's bytes as they
come, a line end after each frame unless it ends in one, and finishes
with `vm: stream ended, <n> frames` or the code's text (`vm: no guest`,
`vm: no daemon`, `vm: timeout`, `vm: answer too big`, `vm: busy`, new
`vm: no free stream`). A shell that steps itself, the desktop's, waits
synchronously and nudges the guest (`vm_ask_nudge`) as `vm ask` does.

The shell takes the double quotes out of a line and marks the bytes that
stood inside them (`Shell.quoted`). A JSON body would lose its quotes,
so `shell_vm_stream_text` puts them back: a quote at every change of
that mark and one at the end when the line ends inside. Two quoted words
in a row or an empty pair are not told apart. The request is gathered in
a buffer of 520 bytes, more than the shell's line of 256. So `vm stream
1 http POST 11434 /api/generate {"model":"qwen2.5:0.5b","prompt":"Say
hello","stream":true}` reaches the daemon as typed. A shell line cannot
hold a line end, so the daemon takes the body of `http` after the path
on the same line when the request has no line end.

## Bigger guests

`VM_LINUX_MIB_MAX` is 16384 and `EPT_MAX_BYTES` 16 GiB; `vm disk`
makes images up to `SHELL_VM_DISK_MAX` 65536 MiB, the largest TamFS
file. Below 4 GiB a guest's physical address space holds, from
`VM_RAM_LOW_TOP` `0xC0000000` on, the window of handed-over devices
(`VM_PASS_MMIO_BASE`, the same address), the shared memory at
`VM_SHM_BASE` `0xE0000000`, the virtio MSI-X pages at `0xFEB00000` and
the APIC at `0xFEE00000`. RAM beyond 3 GiB therefore continues at
`VM_RAM_HIGH_BASE` 4 GiB, and none of those addresses moves.

### The e820 map

| Range | Kind |
| --- | --- |
| 0 to `0x9FC00` | RAM |
| `0x9FC00` to the EBDA's end | reserved |
| `0xF0000` to 1 MiB | reserved (the MP table) |
| 1 MiB to the RAM's end, at most 3 GiB (`vmboot_low`) | RAM |
| 4 GiB, the RAM less 3 GiB | RAM, only for a guest above 3 GiB |

A guest of up to 3 GiB has the four entries of M59a, a larger one five.

### The EPT

`ept_build(bytes, frames)` is `ept_build_split(bytes, VM_RAM_LOW_TOP,
frames)`: byte `off` of the RAM lies at `ept_ram_gpa(off, low_top)`,
`off` below the low top, `VM_RAM_HIGH_BASE + (off - low_top)` above it.
The split form takes another low top (a page multiple, at most 4 GiB) so
that host tests reach the high range with little memory. `ept_host_frame`
and the `gm_*` readers of M61 walk any guest address and needed no
change; the IOMMU's copy of M62 walks the tables generically.

### The initrd

The Linux 32-bit boot protocol wants the initrd below 4 GiB unless the
kernel's `xloadflags` allow more. `vmboot_layout` places it at the top
of the low RAM, capped by the header's `initrd_max`, so it always lies
below 3 GiB. The zero page at 0x10000, the command line at 0x20000 and
the MP table at 0xF0000 stay where they were.

### The figures

For an 8 GiB guest `vm_linux_extra(8192)` is 5129 pages, which
`proc_mem_avail` adds to the bytes; `mem` prints `guests: N MiB` and
`vm` the frames in KiB (about 8.4 million K); every figure is a `u64`
and nothing overflows. Building the EPT of a 16 GiB guest zeroes about
4 million frames on the first core inside `vm start`, which takes
seconds. The IOMMU's copy for a large guest (about 0.5 % of its RAM, in
kernel frames) is not counted in `vm_linux_extra`, as before.

## The daemon

`docker/guest/tamxd.c` takes the request's first line as the command;
the bytes after the first line end are the body of `http`. Both new
commands answer with frames up to the end frame and close the
connection. The idle limit of 10 s applies between requests, not inside
a stream; a send to TamXOs may stall 30 s (`TAMXD_SEND_SECONDS`, the
socket's send timeout). Anything TamXOs sends during a stream, or its
close, ends the stream. Errors are a frame `error: <text>` and the end
frame.

### stream

`stream <n> <ms>` sends n frames `line 1` to `line <n>`, ms milliseconds
apart, then the end frame; n up to 1000000, ms up to 60000, otherwise
`error: usage: stream <n> <ms>`. It is the test of the stream path
without a model.

### http

`http <METHOD> <port> <path>` (the method in capitals, the path starting
with `/`, the port 1 to 65535, otherwise `error: usage: http <METHOD>
<port> <path>`) connects to `127.0.0.1:<port>` in the guest and sends
the request with `Host`, `Content-Type: application/json`,
`Content-Length`, `Accept: */*` and `Connection: close`. The body is
everything after the request's first line end, or, without one, after
the path on the same line, as the shell's `vm stream` sends it.

- **Status frame**: the response's status code in decimal (`200`) is
  the first frame.
- **Body**: every line of the body is one frame as it arrives, without
  its CR LF; an empty line is not sent, since a frame of length 0 ends
  the stream, and a line longer than 64 KiB goes in pieces of 64 KiB.
  So Ollama's NDJSON lines arrive whole, one per frame.
- **Chunked transfer encoding** is decoded; otherwise the body runs for
  `Content-Length` bytes or until the server closes. The header block
  may hold 16 KiB (`TAMXD_HEAD_MAX`).
- **Timeouts**: the first byte from the server may take 120 s
  (`TAMXD_FIRST_MS`), later ones 30 s (`TAMXD_NEXT_MS`).
- **Errors**: `error: cannot connect`, `error: cannot send the request`,
  `error: no HTTP status line`, `error: response ends in its header`,
  `error: header too long`, `error: timeout before the first byte`,
  `error: timeout between bytes`, `error: bad chunk size`, `error: bad
  chunk end`, `error: response ends inside a chunk`, `error: response
  shorter than its length`, each followed by the end frame.

### The test mode

`tamxd -t <port>` listens on that TCP port of `127.0.0.1` instead of
vsock port 5000, so the daemon can be tried outside a guest (B checked
the `http` command in a container against Ollama this way).

## The gpu image and the disk image

### The initramfs

Ollama's CUDA runner opens `libcuda.so.1`, which opens
`libnvidia-ptxjitcompiler.so.1`; both must match the kernel module's
version, so they come from Debian's `libcuda1` and
`libnvidia-ptxjitcompiler1` (550.163.01) into the gpu initramfs at
`/lib/x86_64-linux-gnu/`, with the libraries `ldd` names for them. The
initramfs is 33208004 bytes (xz). The `linux` set is unchanged.

### The disk image

`make-guest.sh gpu` writes `/out/gpu/disk`, an ext4 image (label
`ollama`, made with `mkfs.ext4 -d` from a tree, the tree's size and a
quarter more, sparse) that the session puts at `/vm/gpu/disk`:

- `/ollama/`: Ollama v0.40.15, the newest release on 2026-11-07,
  pinned as `ARG OLLAMA_VERSION` in the Dockerfile so the download
  layer stays cached and written into the image as `/ollama/VERSION`;
  the release's `ollama-linux-amd64.tar.zst`, its `cuda_v12` runner
  kept, `cuda_v13` and `vulkan` removed (the guest has no
  `libvulkan.so.1`).
- `/models/`: the models of `ARG OLLAMA_MODELS_PULL` (0.51.0:
  `qwen2.5:0.5b`, a GGUF of 397807936 bytes; since 0.53.0 also
  `qwen3.5:4b` and `nemotron-3-nano:4b`, 3.3 and 2.8 GB), pulled
  during the image's build through an `ollama serve` in the background
  with `OLLAMA_MODELS` pointing at the tree; the disk line names them
  as `models <name:tag> …`.
- `/videos/` (0.53.0): the regular files of a directory mounted at
  `/videos` into the helper's container, so the course videos lie in
  the guest at `/mnt/disk/videos/`; the disk line says `videos <n>
  <MiB>M` or `videos none`. The image's headroom is a quarter of the
  tree capped at 1024 MiB, plus 64 MiB, since a quarter of several GB
  of videos would be wasted room.
- `/lib/`: every shared library `ldd` names for Ollama's binary and
  its runners beyond the loader, the C library and the driver's
  libraries (`libstdc++` and the like).
- `/ollama/start.sh`: exports `OLLAMA_MODELS=/mnt/disk/models`,
  `OLLAMA_HOST=127.0.0.1:11434`, `OLLAMA_KEEP_ALIVE=30m`,
  `LD_LIBRARY_PATH=/mnt/disk/lib:/mnt/disk/ollama/lib/ollama:/mnt/disk/ollama/lib/ollama/cuda_v12`
  and `HOME=/root`, and runs `ollama serve` with its log in
  `/var/log/ollama.log`.

The image's apparent size is 2318401536 bytes, about 1.74 GiB of it
allocated; `e2fsck -fn` finds it clean. Offline, in a chroot of the
image, `/api/tags` lists the model and `/api/generate` streamed six
tokens on the processor in 1.4 s. The output line is `make-guest: gpu
disk <bytes> bytes, <bytes> allocated, ollama <version>, models …
libraries …`.

### /init

After the NVIDIA modules the gpu `/init` mounts `/dev/vda` at
`/mnt/disk` when it holds ext4; when `/mnt/disk/ollama/start.sh`
exists it brings `lo` up, runs the script in the background and prints
`init: ollama started`. Without a disk or without the script it prints
nothing new. The guest needs no network for the model, and 2 GiB or
more of memory.

## The programs

Both are started from the disk, not embedded and without an icon; the
user's guide describes them in `docs/guide/programs.md`.

### json.tmxl

`programs/chat/json.tmxl` holds what both programs parse, without
statics, so threads may share it:

- `json_str_field(line, n, key, out, cap) -> u64`: the string value of
  `key` in one JSON line, strings skipped whole while looking for the
  key; it unescapes `\n`, `\t`, `\r`, `\b`, `\f`, `\"`, `\\`, `\/` and
  `\uXXXX` with surrogate pairs to UTF-8 (a lone surrogate becomes
  U+FFFD), writes only whole characters, and answers 0 for a missing
  key, a value that is no string or a cut-off line.
- `json_bool_field(line, n, key) -> u64`: 1 for `true`.
- `json_put_escaped(out, cap, at, p, n) -> u64`: the bytes as the
  inside of a JSON string, control characters as `\u00XX`; `cap + 1`
  when they do not fit.

### llm.tmxl

`start /programs/llm.tmxl <guest> <model> <prompt…>` (the guest `gpu`
by default) finds the guest by its name through `SYS_GUEST_FIND`, sends
`{"model":…,"prompt":…,"stream":true,"think":false,"options":{"num_gpu":99}}`
(the chat since 0.56.0 adds `system`, `temperature` and `num_predict`
from its settings and takes `think` from them, `programs/chat/settings.tmxl`,
and since 0.57.0 asks `/api/chat` with the conversation, see below;
`think` false since 0.53.0, so a hybrid model answers at once;
`num_gpu` 99 since 0.53.1, since Ollama's own estimate left 1.4 GB of
`qwen3.5:4b` in RAM on the GTX 1650 and answered at 2.6 tokens a second
instead of 30 with every layer on the card) with `guest_http` to port
11434, path `/api/generate`, and reads frames: the status first (a
status other than 200 is logged as `llm: status <code>`), then each
NDJSON line, whose `"response"` it writes to its log through
`sys.write` until `"done":true`. An `error:` frame of the daemon is
logged as `llm: <frame>`, Ollama's `"error"` field too. The last line is
`llm: <frames> frames, <bytes> bytes in <ms> ms`. It exits with 0 when
done, 1 without a guest or with bad arguments, 2 when the open was
refused, 3 when a read was refused or an error came.

### chat

`start /programs/chat/main.tmxl [<guest> [<model>]]` (the guest `gpu`
and the model `qwen3.5:4b` by default, `qwen2.5:0.5b` before 0.53.1)
opens a window of 640 × 480: a
conversation view (64 KiB, wrapped at 78 columns, the older half dropped
when full, following the end unless scrolled up), a prompt field, a
`send` button (Enter sends too) and a status line (guest and model,
`thinking...`, then the last answer's bytes and time, or why it
failed). The main thread opens the stream with `guest_http` and starts
a reader thread (`thread_start(chat_reader, h)`, in `worker`), which
reads frames into `rx_frame`, extracts the text and hands it over in
`rx_buf` under the lock `rx_lock` (`rx_push`, `rx_finish`); the main
loop takes it between events (`chat_take`), draws, and sleeps 25 ms, so
the window keeps drawing while the answer streams. Up, Down, PageUp,
PageDown and the wheel scroll, Esc clears the field, F10 or Ctrl+Q
quits. It logs `chat: prompt …` and `chat: answer N bytes in M ms`.

Since 0.56.0 the chat has settings in `programs/chat/settings.tmxl`,
pure and without statics: `ChatSettings` holds the model, the system
prompt, the temperature, the answer's limit and whether the model
thinks; `cs_init` sets the defaults (a short system prompt asking for
brief answers in the question's language, temperature 0.4, 600 tokens,
think off). `cs_command` takes a line that starts with a slash:
`/model <name>`, `/models` (the guest's models, which `cs_names` reads
out of the one-line answer of `GET /api/tags`), `/system <text>|off`,
`/temp <0..2>`, `/max <n>|off`, `/think on|off`, `/settings` and
`/help`; any other line is a prompt. `cs_body` puts `system`,
`temperature` and `num_predict` into the request. `apps_test.tmxl` 9
checks the commands, their refusals and the exact bodies.

Since 0.57.0 the chat sends the conversation along. `ChatHistory`
(`programs/chat/settings.tmxl`) is a buffer of `CH_CAP` 8 KiB of pairs,
each a 16-bit length, the prompt, a length and the answer, a prompt
cut to `CH_Q_MAX` 512 bytes and an answer to `CH_A_MAX` 2048
(`ch_add`, dropping the oldest pairs until the new one fits; `ch_pair`
walks to pair i, `ch_drop_oldest`, `ch_init`). `cs_body(s, h, prompt,
n, out, cap)` builds the body for `/api/chat`: `messages` with the
system prompt, the pairs as `user` and `assistant` and the prompt as
the last `user` message, then `stream`, `think` and the options as
before; `cs_body_fit` drops the oldest pairs until the body fits
`BODY_CAP` 4000, so the request stays below the daemon's 4092 bytes,
and only a prompt alone past it is `prompt too long`. The reader takes
`"content"` from each NDJSON line instead of `"response"`;
`chat_take` gathers the answer in `chat_answer` (2048 bytes) and, when
the stream ended without a note, adds the pair with the prompt kept in
`chat_q`; the status line shows `ctx N` with the pairs. `/clear`
(`CS_CLEAR`) is the one command the caller carries out, with
`ch_init`; `/model` keeps the history. `apps_test.tmxl` 10 checks the
pairs, the body, the dropping and the limits.

## Tests

- `kernel/tests/shell_test.tmxl` (250 to 259, `test_vm_stream`; the
  daemon played directly on the connection's buffers): a frame gathered
  across reads in the same buffer, a frame too big skipped, the end
  frame; the first-frame and the idle timeout exact to the tick; the
  daemon's close as the end, before any frame or inside one as
  `NO_DAEMON`; a guest that ended, an unknown guest, no free stream, a
  request too big; `vm_guest_find`, and `proc_sys_guest_find` and
  `proc_sys_guest_read` with a faked program, handles of others
  included; `proc_end` closes the program's streams and not the
  shell's; the output and refusals of `vm stream`, a timeout, and a
  shell reset in the middle of a stream; 259 the quotes put back. The
  expectations of the usage and help line, the size limits (32768 and
  65537 refused) and the version strings of 0.51.0 changed.
- `kernel/virt/tests/ept_test.tmxl` (20, 21): the high range with a low top
  of 64 KiB, 26 frames, PDPT entry 4, nothing in the hole, the
  refusals, the 16 GiB limit.
- `kernel/virt/tests/vmboot_test.tmxl` (18, 19): 3136 MiB gives five e820
  entries, exactly 3 GiB four; the initrd stays below 3 GiB in a
  16 GiB guest with `initrd_max` `0xFFFFFFFF`.
- `kernel/tests/apps_test.tmxl` (7): the JSON helpers – a plain value,
  the escapes, `ä` and a surrogate pair to UTF-8, a lone
  surrogate, a key inside a value, a missing key, a value that is no
  string, a cut line, whole characters at the limit, the booleans, the
  escaped prompt and its overflow.
- `scripts/guest-test.ps1` (`tamxos-next`) adds to the sections of M61:
  it uploads `stream.tmxl`, `llm.tmxl` and `chat/json.tmxl` too; 3: `vm
  stream 99999 stream 5 100` names a missing guest; 5b: `vm stream <id>
  stream 5 100` prints five `line` frames and `vm: stream ended, 5
  frames`, `vm stream <id> uname` one frame ended by the daemon's
  close; 6b: `programs/stream.tmxl` reads 20 frames 20 ms apart until
  the end, a closed handle reads `no stream`, and the program ends as
  `done 0`; 6c: `llm.tmxl` finds the guest by the name `linux` and logs
  `llm: error: cannot connect`, since that guest runs no model server.
  48 checks pass.

`vm-test`, `vm-linux-test` and `pass-test` pass unchanged. A guest of
2048 MiB boots on `tamxos-next` (MemTotal 2021372 kB); one of 4096 MiB
answers `vm: not enough memory` on its 3 GiB, so RAM above 4 GiB is
covered only by the host tests until a guest of more than 3 GiB runs on
the Lenovo.

## Known limits of M64a

- One request of up to 4092 bytes (65532 since M72, 0.63.0): since 0.57.0 the chat sends the
  conversation along and leaves the oldest exchanges out when the
  request would not fit, so a model sees only the last few kilobytes
  of a long conversation; before that every prompt went alone.
- Frames up to 64 KiB, eight streams at a time for every program and
  shell together, one connection at a time per daemon.
- A stream cannot be cancelled from the chat; only the end of the
  program closes it.
- The chat shows only the status code of a response other than 200, and
  characters beyond U+00FF as `?` (the font of M41).
- The cuda_v12 runner of Ollama is built for CUDA 12.8 against the
  driver 550 (CUDA 12.4) and needs the card's sm_75 code; whether it
  runs on the card or falls back to the processor shows only on the
  Lenovo. Ollama tries to reach ollama.com at its start, which in a
  guest without a network gives a warning only.
- No authentication beyond the guest's owner; the guest's console on
  the monitor is still dark (ACPI, M63).
- RAM above 4 GiB has not run live yet.

## What comes next

M64b (0.52.0): video decoded by the card's video unit in the guest, the
frames brought back through shared memory into a TamXOs window, so that
the course videos play inside TamXOs.

## On the Lenovo

2026-11-07, the branch built on the Lenovo (0.50.0's kernel with the
round's code, 0.51.0 after the version bump). `vm start gpu 4096 pci
01:00.0 pci 01:00.1` starts in 2 s; the guest's e820 shows RAM to
3 GiB and from 4 GiB to 5 GiB; `/init` mounts the disk and prints
`init: ollama started`; Ollama 0.40.15 discovers the card as a CUDA
device (`library=CUDA compute=7.5 driver=12.4 total="3.6 GiB"`, so the
`cuda_v12` runner built for CUDA 12.8 runs on the 550 driver), and
`nvidia-smi` shows 527 MiB of VRAM in use while the model is loaded.
`vm stream <id> http GET 11434 /api/tags` lists the model in two
frames; `vm stream <id> http POST 11434 /api/generate {"model":
"qwen2.5:0.5b","prompt":"Say hello to TamXOs in one sentence.",
"stream":true}` prints 29 frames in 9 s with the model's load, the
tokens about 6 ms apart ("Hello, TamXOs! Welcome to our community…").
`start /programs/llm.tmxl gpu qwen2.5:0.5b Name three colours, one
word each, separated by commas.` logs `Red, Yellow, Blue` and `llm: 6
frames, 17 bytes in 8810 ms`; a second prompt with the model warm
logs two sentences on hypervisors, `llm: 66 frames, 366 bytes in 440
ms`; `stream.tmxl` reads 20 frames in 410 ms. After `vm stop` both
functions are free and the memory is as before. Two things were found
on the way: the shell takes double quotes out of every line, so the
JSON body typed into `vm stream` reached Ollama without them
(`invalid character 'm'`), which `shell_vm_stream_text` now undoes;
and a shell line carries no newline, so the daemon takes the body
after the path too. The chat window has not run live yet; the user
tries it through the web desktop.
