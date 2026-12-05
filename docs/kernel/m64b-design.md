# M64b – Video from the card

ADR 0092 decides the shape; this page holds the details. Version
0.52.0, the second half of M64 "First uses" and the last milestone of
roadmap 5: the guest decodes a video with the card's video unit, the
frames come back through the guest's shared memory of M61
(`docs/kernel/m61-design.md`) into a TamXOs window, and with that the
course videos play inside TamXOs. A stream of M64a
(`docs/kernel/m64a-design.md`) carries frames of up to 64 KiB, a
picture of 1280x720 is 3686400 bytes, so the pictures go through a ring
in the share and the stream carries only short text frames beside it.
This round therefore adds the share's size as a word of `vm start`, a
daemon request `video` that fills the ring from ffmpeg or a test
source, ffmpeg on the gpu disk image, and the program
`programs/video/`. TamXOs knows neither H.264 nor CUDA: the daemon
decodes, the ring carries pixels, the program paces them, and the
kernel never reads the ring.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/vmshm.tmxl` | `vmshm_mib_ok`: a power of two from 1 to `VM_SHM_MAX` (64 MiB) |
| `kernel/virt/vm.tmxl` | the appended `VmStartDevs` fields `shm_mib` (0 for `VM_SHM_MIB` 4) and `shm_bad`; `vm_linux_extra(mib, shm_mib)`; `vm_start_linux` checks the size and makes the share with it |
| `kernel/virt/shellvm.tmxl` | `vm start <name> [<MiB>] [pci <bdf>]... [shm <MiB>]` (`shell_vm_start_devs`), `SHELL_VM_SHM_SIZES`, the usage line |
| `kernel/main.tmxl`, `kernel/shell.tmxl`, `kernel/desktop.tmxl` | version 0.52.0 |
| `docker/guest/tamxd.c` | the request `video <w> <h> <source>` (`do_video`, the `video_*` and `ring_*` functions), `resource2_wc`, the test mode `TAMXD_SHM=<file>` |
| `docker/guest/Dockerfile`, `docker/guest/make-guest.sh` | `ffmpeg` and `libnvcuvid1` in the image; `libnvcuvid.so.1` in the gpu initramfs, `/ffmpeg/` on the gpu disk image |
| `programs/video/main.tmxl` | the program: arguments, the stream and its reader thread, the window, the pacing |
| `programs/video/ring.tmxl` | the header's reads and checks, pure procedures without statics: `vr_read`, `vr_why`, `vr_slot`, `vr_head`, `vr_set_tail`, `vr_due`, `vr_newest` |
| `kernel/tests/shell_test.tmxl`, `vmshm_test.tmxl`, `vmpci_test.tmxl`, `proc_test.tmxl`, `apps_test.tmxl` | the host tests of the `shm` word, the 64 MiB share and the ring |
| `scripts/guest-test.ps1` | section 2 uploads `programs/video/`, section 6d plays 60 test frames |

## The share's size

`vm start <name> [<MiB>] [pci <bdf>]... [shm <MiB>]` takes one `shm`
word anywhere among the `pci` words, also right after the name. The
size is 1, 2, 4, 8, 16, 32 or 64 MiB (`vmshm_mib_ok`), 4 when the word
is missing. BAR2 of the share's device decodes a power of two at or
above the share's pages (`kernel/virt/vmpci.tmxl`); with a power of two the
BAR and the share are the same size, so the guest never reaches a guest
physical address in the BAR that no page backs. A missing number, a
number that is not one of the seven, or a second `shm` answers `vm: shm
1, 2, 4, 8, 16, 32 or 64 MiB` (`SHELL_VM_SHM_SIZES`, `shm_bad` set by
the parse) and starts nothing; any other stray word gets the usage line.
`vm_start_linux` checks the size again and answers `VM_START_MEM` for
one it does not take, which the shell never sends.

`vm_linux_extra(mib, shm_mib)` counts `shm_mib * 256` pages for the
share and `shm_mib / 2 + 2` for the tables that map it, so `proc_mem_avail`
sees the whole guest before anything is taken. `vm` shows the size as
before (`shm 32M id <id>`). The share stays at `VM_SHM_BASE`
`0xE0000000`; 64 MiB end at `0xE4000000`, far below the virtio pages.

## The ring

The share's first page is the header, the frames follow in slots. All
numbers are little endian. The guest writes everything but `tail`,
TamXOs writes only `tail`; each side treats the other's words as
untrusted, reads each once per use and checks every size against the
share's real size.

| Offset | Size | Field | Written by |
| --- | --- | --- | --- |
| 0 | 4 | `magic`: the bytes `J` `X` `V` `R`, 0x52565854 | guest |
| 4 | 4 | `version`: 1 | guest |
| 8 | 4 | `width` in pixels | guest |
| 12 | 4 | `height` in pixels | guest |
| 16 | 4 | `stride`: bytes per row, `width * 4` | guest |
| 20 | 4 | `format`: 1, BGRA, B at the lowest address (the bytes of a TamXOs pixel `0x00RRGGBB`) | guest |
| 24 | 4 | `fps_num` | guest |
| 28 | 4 | `fps_den`; frame k is due at `t0 + k * 1000 * fps_den / fps_num` ms | guest |
| 32 | 4 | `slots`: `min(64, (size - 4096) / slot_bytes)`, at least 2 | guest |
| 36 | 4 | `slot_bytes`: `stride * height` rounded up to 4096 | guest |
| 40 | 8 | `slot0`: offset of slot 0, 4096 | guest |
| 48 | 8 | `head`: frames produced; stored after the frame's bytes, behind an `sfence` | guest |
| 56 | 8 | `tail`: frames consumed; stored after the frame was copied out | TamXOs |
| 64 | 8 | `total`: frames of the source when known, else 0; `head` at the end | guest |
| 72 | 4 | `state`: 0 not started, 1 running, 2 ended, 3 error | guest |
| 76 | 4 | reserved, 0 | – |
| 80 | 128 | `message`: UTF-8, NUL padded: `test`, `software h264 128x96`, `cuda h264 1920x1080`, the error text or `stopped` | guest |
| 208 | to 4096 | reserved | – |

Frame k lies in slot `k % slots` at `slot0 + (k % slots) * slot_bytes`,
`height` rows of `stride` bytes. The producer waits while `head - tail
== slots`. A ring with fewer than two slots is an error: `share too
small, N MiB needed`.

| Share | Slots at 1280x720 (3686400 bytes each) |
| --- | --- |
| 4 MiB | none (`share too small, 8 MiB needed`) |
| 8 MiB | 2 |
| 16 MiB | 4 |
| 32 MiB | 9 |
| 64 MiB | 18 |

## The daemon

### The request

`video <w> <h> <source>` is a stream request (M64a): `<w>` and `<h>`
from 16 to 4096 each, the size the daemon scales to, `<source>` the rest
of the line. The daemon maps the share through sysfs `resource2_wc`
when Linux offers it (the BAR is prefetchable), else `resource2`; `sum`
and `fill` of M61 use the same mapping. It writes the header as state
0, then the fields, then state 1 (`tail` goes back to 0 while the state
is 0), and copies every frame into its slot with plain `memcpy`; `head`
is stored after an `sfence` with a release store, since the mapping is
write-combining, and `tail` is read with an acquire load. While the
ring is full it polls `tail` every 1 ms.

### The text frames

| Frame | When |
| --- | --- |
| `video <w>x<h> <fps_num>/<fps_den> <total> <slots> <how>` | first, after the header; `<how>` is `test`, `software` or `cuda` |
| `at <head>` | whenever 5 s passed since the last text frame: after each frame and in each poll of a full ring |
| `end <frames>` | at the end, after `state` 2 and `total` = `head`; then the end frame |
| `error: <text>` | instead, after `state` 3 with the text in `message`; then the end frame |

The `at` frames keep the stream inside the kernel's idle limit of 30 s
(`VM_STREAM_IDLE_MS`) while the reader is paused or slow. They are not
sent while the daemon waits for ffmpeg's first bytes.

When TamXOs closes the stream (`peer_gone` or a failed send) the daemon
kills ffmpeg and sets `state` 3 with `stopped`; the next request is
answered as usual.

### The errors

`usage: video <w> <h> <source>, 16 to 4096 pixels each`, `usage: video
<w> <h> test:<n>[:<fps>]`, `no shared memory`, `share too small`, `share
too small, N MiB needed`, `no ffmpeg`, `no ffprobe`, `cannot start
ffmpeg`, the last line ffprobe or ffmpeg wrote (or `ffmpeg failed`),
`tail beyond head` (TamXOs wrote a `tail` above `head`) and `no
frames`.

### The sources

- **`test:<n>[:<fps>]`**: n synthetic frames (up to 100000000) at fps
  (1 to 1000, 30 by default), written as fast as the ring takes them;
  `total` is n. Each frame is a gradient with a white bar that moves
  4 pixels per frame and the frame number as 8x8 blocks along the top
  edge, bit 0 at the left, so a frame is deterministic. No ffmpeg is
  involved, so the `linux` image plays it.
- **Anything else** is ffmpeg's input: a path in the guest
  (`/mnt/disk/…`) or an `http://` URL, which ffmpeg reads itself.
  `ffprobe -v error -select_streams v:0 -show_entries
  stream=r_frame_rate,nb_frames,codec_name,width,height -of
  default=noprint_wrappers=1` gives the frame rate (a missing or zero
  rate falls back to 30/1; `30000/1001` stays a fraction), the frames
  (`N/A` gives `total` 0) and the description for `message`. Then
  `ffmpeg -nostdin -loglevel error [-hwaccel cuda] -i <source> -an -sn
  -fps_mode cfr -vf scale=<w>:<h> -pix_fmt bgra -f rawvideo pipe:1`,
  with `-hwaccel cuda` when `/dev/nvidiactl` exists; the daemon reads
  `stride * height` bytes per frame from the pipe into the next slot. A
  comment in `tamxd.c` notes the chain that also scales on the card
  (`-hwaccel_output_format cuda -vf scale_cuda=…,hwdownload`), should
  the guest's one processor be the limit. ffmpeg and ffprobe are looked
  for in `/mnt/disk/ffmpeg/bin/` with
  `LD_LIBRARY_PATH=/mnt/disk/lib:/mnt/disk/ffmpeg/lib`, then in `PATH`.

### The test mode

`TAMXD_SHM=<file>` makes the daemon map that regular file instead of
the BAR, its size the share's; with `tamxd -t <port>` of M64a the ring
can be checked in a container without a guest.

## The program

`start /programs/video/main.tmxl <source> [<guest> [<w>x<h>]]`, the
guest `gpu` and the size 1280x720 by default, from 16x16 to 1280x720. It
is started from the disk like the chat.

### The flow

1. `guest_find(name)`; none is `video: no guest <name>`, exit 1.
2. `guest_shm(id)` and `SYS_SHARE_MAP` of that share twice, writable:
   as `@u64` for the header, `head` (`atomic.load`) and `tail`
   (`atomic.store`), and as `@u8` as the copy's source; refused is
   `video: no shared memory`, exit 2. The size the map answers is the
   share's real size.
3. The window `Video` of `w` × (`h` + `VIDEO_BAR` 20): its pixels are a
   share of the program's own (`SYS_SHARE_MAKE` with `SHARE_WRITE`)
   mapped as `@u32` for the window and once more as `@u8` for the copy.
   `mem.copy` takes only `@u8`, a program in the restricted mode has no
   `trust`, and `share_allowed` lets even the maker map a share writable
   a second time only when it is `SHARE_WRITE`. So the program holds 4
   of its 8 share slots. Without a desktop session the window is refused
   and the program plays blind: `video: no window, playing blind`.
4. `guest_open` with `video <w> <h> <source>`; refused is `video: open
   refused: <code>`, exit 4. A reader thread (`vid_reader`, in
   `worker`) reads the text frames and hands them over under `rx_lock`:
   the first `video …` frame starts the playback, `end` or the stream's
   end ends it, `error: …` ends it with the error, `at` frames are
   skipped.
5. On the first text frame the program logs it as `video: <frame>` and
   reads the header once (`vr_read`): every word once, refused in this
   order: a share below 4096 bytes, the magic, the version, the format,
   width or height not the size asked (or 0, or above 4096), the stride,
   a frame rate of 0 or above 1000000, fewer than 2 slots, `slot_bytes`
   below `stride * height`, `slot0` below 4096 or beyond the share,
   `slots * slot_bytes` beyond the share less `slot0`. A refusal logs
   `video: bad ring: <why>` and exits 3.

### The pacing

`t0` is the time of the first frame shown. Each round reads `head` once;
a `head` below `tail` or more than `slots` ahead is `video: bad ring:
head N against tail M`, exit 3. When frame `tail` is due, the program
takes the newest due frame `k` below `head` (`vr_newest`), counts the
frames skipped as dropped, copies frame `k` with one `mem.copy` of
`stride * h` bytes below the status line (the frame's stride is the
window's), flushes the window and stores `tail` = `k + 1`. Otherwise it
sleeps until the next frame is due, at most 5 ms (`VIDEO_WAIT_MAX`);
`sys_sleep` works in steps of 10 ms. Space pauses: the status line says
`paused`, and the resume shifts `t0` by the paused time. Blind, the
pacing is the same without the copy into a window.

When the reader saw the end and `tail` reached `head`, the last frame
stays for one more interval, the status line says `ended`, and the
program logs the end line and exits 0; the window closes with it.

### Window, status line and keys

The status line on top reads `<guest> <w>x<h> <fps> fps · <how> ·
frame <k>/<total> · <mm:ss> · dropped <n>`, the frame rate with two
decimals when it is a fraction (`29.97`), followed by `· paused`, `·
ended` or `· <error>`. The picture fills the rest; the window is not
resizable.

| Key | Does |
| --- | --- |
| Space | pauses and resumes |
| F10, Esc, `q`, closing the window | quit |

A quit closes the stream (`guest_close`), so the daemon kills ffmpeg,
and logs the end line; the exit code is 0.

### The log and the exit codes

- `video: <first text frame>`, such as `video: video 320x180 30/1 60 17
  test`.
- `video: <w>x<h> <fps_num>/<fps_den> fps <how>, <shown> shown,
  <dropped> dropped of <head> in <ms> ms`, the time from the first frame
  shown to the end of the last frame's interval (0 when nothing was
  shown).
- Errors: `video: no guest <name>`, `video: no shared memory`, `video:
  bad ring: <why>`, `video: open refused: <code>`, `video: error: …`,
  `video: the stream ended before its first frame`, `video: no thread`,
  `video: usage: <source> [<guest> [<w>x<h>]]`, `video: the size is
  <w>x<h>`, `video: sizes from 16x16 to 1280x720`, `video: source too
  long`.

| Code | Meaning |
| --- | --- |
| 0 | the end, or a quit key |
| 1 | no guest |
| 2 | no shared memory |
| 3 | a bad ring |
| 4 | the stream refused or ended by an error |
| 5 | bad arguments |

## The guest image

- **Dockerfile**: a layer after Ollama's installs `ffmpeg`
  7:7.1.5-0+deb13u1 and `libnvcuvid1` 550.163.01-2 from Debian.
- **The initramfs** (gpu set): `libnvcuvid.so.1` beside `libcuda.so.1`
  and the PTX compiler, in the same loop with the same version check,
  since ffmpeg's cuda path opens it and it must match the kernel module.
  The initramfs is 34685608 bytes.
- **The disk image** (`/out/gpu/disk`, for `/vm/gpu/disk`): `/ffmpeg/bin/`
  with `ffmpeg` and `ffprobe` and `/ffmpeg/lib/` with 205 libraries
  (213 MB) that `ldd` names beyond those already in the disk's `/lib`,
  the C library, the loader, `libcuda*`, `libnvidia-*` and
  `libnvcuvid*`. ffmpeg's libraries are about 450 MB with their
  dependencies, too large for an initramfs. The image's apparent size
  is 2596274176 bytes, 2086907904 allocated; its output line names
  `ffmpeg 7.1.5-0+deb13u1`.
- `/init` is unchanged: the daemon starts ffmpeg when a request comes.
  The daemon's binary is the same static `tamxd` in both sets, and the
  `linux` set is unchanged.

## Tests

- `kernel/tests/shell_test.tmxl`: `vm start linux shm 3`, `shm 0`, `256
  shm 65`, `shm 128`, `shm` alone, `shm x` and `shm 4 shm 4` answer the
  sizes line; `shm 32`, `512 shm 64` and `pci 00:05.0 shm 8` pass the
  parse and fail on the host as `vm start linux` does; `shm 16 x` gets
  the usage line; the usage line with `[shm <MiB>]` and the version
  strings of 0.52.0.
- `kernel/virt/tests/vmshm_test.tmxl` 8 (`vmshm_mib_ok`) and 9 (a 64 MiB
  share: 16384 pages, 33 table frames, all given back).
- `kernel/virt/tests/vmpci_test.tmxl` 13c: BAR2 reads the size mask
  `0xFC000008` for 16384 pages.
- `kernel/tests/proc_test.tmxl` 451: `vm_linux_extra(256, 64)`.
- `kernel/tests/apps_test.tmxl` 8: a ring laid out in a static buffer;
  a good header, the slots of frames 0 to 3, `head` and `tail`, the due
  times, the newest due frame, and every refusal of `vr_read`.
- `tamxlc check --restricted programs/video/main.tmxl`: 206 procedures,
  no `trust`.
- The daemon in the helper container (`TAMXD_SHM` with a 4 MiB file,
  `tamxd -t` and a small client): `video 64 48 test:5` answers `video
  64x48 30/1 5 64 test` and `end 5` with the header as above; `test:200`
  holds `head` at 64 while the client pauses; `test:200:10` read at
  10 frames a second sends `at 110` after 5006 ms and `at 159` after
  10015 ms; a client killed during `test:100000` leaves state 3
  `stopped`; `video 1920 1080 test:5` on 4 MiB answers `error: share
  too small, 16 MiB needed`; software ffmpeg on a 128x96 clip at 25 fps,
  from a file and over `http://`, answers `video 64x48 25/1 50 64
  software` and `end 50`; a 30000/1001 clip keeps its fraction; `sum`
  and `fill` still answer.
- `scripts/guest-test.ps1` (`tamxos-next`): section 2 uploads
  `programs/video/main.tmxl` and `ring.tmxl`; section 6d runs `start
  /programs/video/main.tmxl test:60 linux 320x180` blind and expects
  `video: video 320x180 30/1 60 \d+ test`, the end line with shown and
  dropped adding up to 60 in 1900 to 2600 ms, and `done 0` in `ps`.

## Known limits of M64b

- The program's window is at most 1280x720 (the daemon takes up to
  4096x4096); 1280x720 needs `shm 8` or more, `shm 16` for four slots.
- One video at a time per guest, since the daemon serves one connection
  at a time; no seeking, no sound.
- No keep-alive while ffmpeg starts: a source that takes more than 30 s
  to its first frame ends the stream.
- The cuda path and `resource2_wc` were not tried without the card.
- While the guest holds the card the monitor is the guest's (M63), so
  the window is watched through the web desktop or the native viewer.

## On the Lenovo

2026-11-08, the branch built on the Lenovo (0.52.0) and the new gpu set
uploaded (the 2.6 GB disk in 999 s). `vm start gpu 4096 pci 01:00.0 pci
01:00.1 shm 32` starts in 1 s and `vm` shows `shm 32M`; Ollama starts
from the disk as before. The first course video (H.264 1920x1080 at
30 fps, 592 s; served over HTTP from a container on the home server
with busybox httpd, the file remuxed with `-movflags +faststart`) plays
blind over SSH through `start /programs/video/main.tmxl
http://<server>:8090/kurs-01-fast.mp4 gpu 1280x720`: the daemon answers
`video 1280x720 30/1 17797 9 cuda`, so ffmpeg decodes on the card, the
guest's core shows 22% and the program sleeps between frames; the
stream stayed open past the 30 s idle limit on the keep-alive frames. A
60 s clip played to its end logs `video: 1280x720 30/1 fps cuda, 1801
shown, 0 dropped of 1801 in 60180 ms`, and at 960x540 (16 slots)
`video: 960x540 30/1 fps cuda, 1801 shown, 0 dropped of 1801 in 60040
ms` with the guest at 16%. After `vm stop` both functions are free and
the memory is as before. Found on the way: the daemon serves one
connection at a time, so `vm ask` answers `vm: timeout` while a video
plays; a `python3 -m http.server` started over ssh died with its
session, so a container serves the file; the window itself was not
watched, since the test runs blind, which the user does through the
web desktop.
