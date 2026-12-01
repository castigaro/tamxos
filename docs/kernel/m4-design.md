# M4 design – browser desktop

The contract between the M4 modules. The ground rules of
`docs/kernel/m1-design.md` apply (English, no printing outside `_print`
procedures, host tests under `tests/`, static buffers). Host tests run with
`cargo run --release -- run <test.tmxl>` from `seed/`.

## Target

`http://<homeserver>:8080/` shows the TamXOs desktop: the framebuffer the
kernel draws (background, status bar, a terminal window with the shell)
is mirrored into a browser canvas over a WebSocket, and keyboard and mouse
events go back. One viewer at a time. `scripts/desktop-test.ps1` fetches
the page, opens the WebSocket, receives tiles, types a command and sees
the terminal change.

## Remote desktop protocol (binary WebSocket frames)

Multi-byte numbers are big-endian. Server to client:

| Byte 0 | Payload | Meaning |
| --- | --- | --- |
| `0x01` INFO | u16 width, u16 height | screen size, first frame after the upgrade |
| `0x02` TILE | u16 x, u16 y, u16 w, u16 h, runs | a rectangle as RLE runs: u16 count, u8 r, u8 g, u8 b, repeated until w·h pixels are covered |
| `0x03` CURSOR | u16 x, u16 y | pointer position |

Client to server:

| Byte 0 | Payload | Meaning |
| --- | --- | --- |
| `0x10` KEY | u8 byte | one terminal input byte (printable ASCII, 13 for Enter, 8 for Backspace, 27 `[` `A`.. for arrows as three KEY messages, 3 for Ctrl-C) |
| `0x11` MOUSE | u16 x, u16 y, u8 buttons | pointer position in screen pixels, bit 0 left, bit 1 right, bit 2 middle |
| `0x12` REFRESH | – | the client wants every tile again |

## Modules

### crypto/sha1.tmxl, net/base64.tmxl, net/websocket.tmxl (agent A)

```
proc sha1(data: @u8, len: u64, out: @u8) in any                     -- 20 bytes
proc base64_encode(data: @u8, len: u64, out: @u8) -> u64 in any     -- returns the output length
proc ws_accept_key(key: @u8, len: u64, out: @u8) -> u64 in any      -- Sec-WebSocket-Accept, 28 bytes

record WsFrame
    fin     : bool
    opcode  : u8
    payload : u64      -- offset of the (unmasked) payload inside the input buffer
    len     : u64
end
proc ws_parse_frame(buf: @u8, len: u64, frame: @WsFrame) -> u64 in any   -- bytes consumed, 0 when incomplete or invalid
proc ws_build_frame(out: @u8, cap: u64, opcode: u8, payload: @u8, len: u64) -> u64 in any  -- 0 when it does not fit
```

Opcodes: 1 text, 2 binary, 8 close, 9 ping, 10 pong. Client frames are
masked and get unmasked in place; frames longer than 65535 bytes are
rejected. Server frames are never masked.

### net/http.tmxl (agent B)

```
record HttpRequest
    method_start : u64   method_len : u64
    path_start   : u64   path_len   : u64
    header_start : u64   header_len : u64     -- the raw header block
    total_len    : u64                          -- bytes of the whole request including the empty line
end
proc http_parse_request(buf: @u8, len: u64, req: @HttpRequest) -> bool in any   -- false until the empty line arrived
proc http_header(buf: @u8, req: @HttpRequest, name: str, start: @u64) -> u64 in any  -- value length, 0 when absent; names compare case-insensitively
proc http_header_contains(buf: @u8, req: @HttpRequest, name: str, token: str) -> bool in any  -- comma-separated token list, case-insensitive
proc http_response(out: @u8, cap: u64, status: str, content_type: str, body: @u8, len: u64) -> u64 in any
proc http_response_switching(out: @u8, cap: u64, accept: @u8, accept_len: u64) -> u64 in any
```

`status` is the full status line text such as `"200 OK"` or `"404 Not
Found"`. Responses carry `Content-Length`, `Connection: close` for normal
responses and `Cache-Control: no-store`.

### fb.tmxl and desktop.tmxl (agent C)

`fb.tmxl` gains dirty tracking in 32×32 tiles: `fb_pixel` marks the tile of
every pixel it writes; `fb_tiles_x() -> u64`, `fb_tiles_y() -> u64`,
`fb_tile_dirty(tx: u64, ty: u64) -> bool`, `fb_tile_clear(tx, ty)`,
`fb_mark_all_dirty()`, `fb_init_raw(base: mmio@u32, pitch: u32, width:
u32, height: u32)` for tests, and `fb_read(x: u32, y: u32) -> u32`.

`desktop.tmxl` draws into the framebuffer: a background, a status bar at the
top (version, uptime in seconds, the kernel's ip), one terminal window
(title bar, 80×24 character grid rendered with the 8×8 font, a visible
cursor, scrolling) fed by the desktop's own `Shell` instance, and a pointer
sprite with save-under. API: `desktop_init() in boot` (creates and starts
its shell with `shell_new`/`shell_start`), `desktop_key(c: u8) in any` (to
`shell_feed`),
`desktop_mouse(x: u32, y: u32, buttons: u8) in any`, `desktop_tick(now:
u64) in any` (status bar once a second), `desktop_pointer_x()`,
`desktop_pointer_y()`. The terminal interprets `\r`, `\n`, backspace (8),
`\x1b[2J`, `\x1b[H` and ignores other escape sequences.

### clients/web/index.html (agent D)

A single HTML file, embedded into the kernel by `remote.tmxl`, without
comments (it is served publicly): a canvas of the INFO size scaled to the
window, a WebSocket to `/ws` on the same host, decoding of INFO, TILE
(RLE into an ImageData), CURSOR, and encoding of KEY (printable keys,
Enter, Backspace, arrows, Ctrl-C), MOUSE (move and buttons) and REFRESH
on reconnect. Reconnect after close.

### net/remote.tmxl (lead)

Listens on port 80: serves the page for `GET /`, upgrades `GET /ws`,
sends INFO, then dirty tiles as the TCP window allows, routes KEY, MOUSE
and REFRESH into `desktop.tmxl`, answers ping with pong and closes cleanly.
`remote_poll()` runs from `net_poll`.
