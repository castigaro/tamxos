# ADR 0092 – Video from the card

Status: accepted (0.52.0)

## Context

M64a (ADR 0091) brought the first use of roadmap 5: a TamXOs program
talks to a language model on the Lenovo's GTX 1650 in a Linux guest
through streams of the connector. The second use of M64 is video: the
guest decodes with the card's video unit, the frames come back through
shared memory into a TamXOs window, and with that the course videos
play inside TamXOs. The course videos are H.264 at 1920x1080 and
30 fps with an AAC track, about ten minutes each. A stream frame holds
up to 64 KiB, a picture of 1280x720 in 32-bit pixels 3686400 bytes, so
the pictures cannot go through the stream; the guest's share of M61
(`VM_SHM_MIB` 4) holds one such picture and nothing beside it.

## Decision

- **A ring in the guest's share.** The share's first page is a header,
  the frames follow in slots: magic `TXVR`, version 1, width, height,
  stride, format 1 (BGRA, the bytes of a TamXOs pixel), the frame rate
  as a fraction, slots (2 to 64), the bytes of a slot (rounded to a
  page), the offset of slot 0 (4096), `head` and `tail` as 64-bit frame
  counts, the frames in total when known, a state and a message of 128
  bytes. The guest writes everything but `tail`, TamXOs only `tail`;
  frame k lies in slot `k % slots`, and the guest waits while the ring
  is full. Each side reads the other's words once per use and checks
  every size against the share's real size, so the kernel never reads
  the ring at all and the program refuses a header that does not fit.
- **The share's size is a word of `vm start`.** `shm <MiB>` takes 1, 2,
  4, 8, 16, 32 or 64, 4 by default. Only powers of two, since BAR2
  decodes a power of two: the share then fills the BAR exactly and the
  guest never writes past the pages it was given. 1280x720 needs `shm 8`
  (two slots) and plays smoothly from `shm 16` (four).
- **ffmpeg decodes in the guest.** `ffmpeg` and `ffprobe` from Debian
  (7.1.5) go onto the gpu disk image under `/ffmpeg/`, with the 205
  libraries they need beyond those already there (213 MB); the guest's
  `/init` is unchanged. `libnvcuvid.so.1`, the decode library ffmpeg's
  cuda path opens, must match the kernel module, so it goes into the
  initramfs beside `libcuda.so.1`. ffmpeg runs with `-hwaccel cuda`
  when `/dev/nvidiactl` exists, else in software, scales to the size
  TamXOs asks for and writes raw BGRA into a pipe that the daemon copies
  slot by slot.
- **The daemon's `video` request is a stream.** `video <w> <h>
  <source>` lays out the ring, sends a text frame `video <w>x<h>
  <fps_num>/<fps_den> <total> <slots> <how>`, fills the ring, sends `at
  <head>` whenever 5 s passed without a text frame, so the kernel's idle
  limit of 30 s never cuts a paused or slow reader, and ends with `end
  <frames>` and the end frame, or `error: <text>`. The share is mapped
  write-combining through `resource2_wc`, so `head` is stored after an
  `sfence`. When TamXOs closes the stream the daemon kills ffmpeg.
- **A test source without ffmpeg.** `test:<n>[:<fps>]` makes n
  synthetic frames (a gradient, a moving bar, the frame number as
  blocks), so the whole path runs on `tamxos-next` with the `linux`
  image, which has no card and no ffmpeg.
- **The program maps both shares twice.** `programs/video/` reads the
  header and `head` through a `@u64` mapping and copies frames through a
  `@u8` mapping of the same share, and its window's pixels are a share of
  its own mapped as `@u32` for the window and as `@u8` for the copy:
  `mem.copy` takes only `@u8`, and a program in the restricted mode has
  no `trust` to convert one pointer into another. One `mem.copy` per
  frame then moves a whole picture, since the frame's stride is the
  window's.
- **No sound.** The video track only (`-an`); the course videos play
  silent. Sound stays the roadmap's open question.

## Consequences

- On the Lenovo the first course video plays from the card: the daemon
  answers `video 1280x720 30/1 17797 9 cuda`, a 60 s clip to its end
  gives `1801 shown, 0 dropped of 1801 in 60180 ms` at 1280x720 and
  `60040 ms` at 960x540, the guest's core at 22% and 16%, the program
  asleep between frames; the keep-alive frames hold a stream past the
  30 s idle limit.
- TamXOs plays video decoded by NVIDIA's driver without knowing CUDA,
  H.264 or HTTP: the daemon decodes, the ring carries pixels, the
  program paces them; the kernel only grew the `shm` word.
- `tamxos-next` checks the ring, the pacing and the end with 60 test
  frames over SSH (`guest-test` section 6d); ffmpeg's software path was
  checked in the helper container, the cuda path and `resource2_wc`
  only on the Lenovo.
- Limits of M64b: the program's window is at most 1280x720 (the daemon
  takes up to 4096x4096), 1280x720 needs `shm 8` or more, one video at
  a time per guest and no `vm ask` or chat meanwhile (the daemon serves
  one connection at a time and answers `vm: timeout` to the rest), no
  seeking, no sound, and no keep-alive while ffmpeg starts, so a source
  that takes more than 30 s to its first frame ends the stream. While
  the guest holds the card the monitor is the guest's, so the window is
  watched through the web desktop or the native viewer.
