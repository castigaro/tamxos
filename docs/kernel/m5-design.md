# M5 design – native client

The remote desktop protocol of M4 (`docs/kernel/m4-design.md`) over a raw
TCP connection, and a Windows client written in Rust with the standard
library only.

## Raw transport (kernel, port 5900)

The kernel listens on port 5900 (published by the container as 5900).
Every message in both directions is framed as `u32` big-endian length
followed by the payload; the payloads are exactly the M4 messages (INFO,
TILE, CURSOR from the server; KEY, MOUSE, REFRESH from the client). The
server sends INFO right after the connection is accepted, then every tile
(the whole screen), then changed tiles as they appear. One viewer at a
time across both transports: a second connection on either port waits
until the first one is gone. Messages longer than 65535 bytes are invalid.

## Client (`clients/native/`, binary `tamxos-view`)

- Rust, edition 2024, no crates. Windows API through hand-declared
  `extern "system"` functions in `user32` and `gdi32`; networking through
  `std::net::TcpStream`; one reader thread, the window on the main thread.
- `tamxos-view <host>[:port]` opens a window of the INFO size (resizable;
  the picture is stretched to the client area with `StretchDIBits`),
  draws the framebuffer kept as 32-bit pixels, sends KEY for printable
  characters (WM_CHAR), Enter (13), Backspace (8), Tab (9), Escape (27),
  Ctrl+letter (letter & 0x1f) and arrows (27, 91, 65..68 as three KEY
  messages), MOUSE for moves (throttled to 30 per second) and buttons, and
  REFRESH when the window is restored. The title shows `TamXOs – <host>`
  and `(disconnected)` when the connection drops; it reconnects every two
  seconds.
- `tamxos-view --probe <host>[:port]` connects, prints the INFO size, counts
  tiles for three seconds, prints the count and exits with 0 when at least
  ten arrived.
- `tamxos-view --snapshot <file.png> <host>[:port]` connects, receives until
  every tile of the screen arrived at least once or five seconds passed,
  writes the framebuffer as a PNG (stored deflate blocks, CRC-32, Adler-32,
  written by hand) and exits with 0.
- The protocol module (framing, RLE decoding, input encoding) has unit
  tests; `cargo test` runs them without a server.

## Tests

`scripts/native-test.ps1` builds the client in release mode, runs
`--probe` and `--snapshot` against the home server and checks that the
PNG exists and is larger than 1 KiB.
