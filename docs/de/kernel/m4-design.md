*Deutsche Fassung von [docs/kernel/m4-design.md](../../kernel/m4-design.md); das englische Original ist maßgeblich.*

# M4-Entwurf – Browser-Desktop

Der Vertrag zwischen den M4-Modulen. Es gelten die Grundregeln aus
`docs/de/kernel/m1-design.md` (Englisch, keine Ausgabe außerhalb von
`_print`-Prozeduren, Host-Tests unter `tests/`, statische Puffer). Host-Tests
laufen mit `cargo run --release -- run <test.tmxl>` aus `seed/`.

## Ziel

`http://<homeserver>:8080/` zeigt den TamXOs-Desktop: Der Framebuffer, den der
Kernel zeichnet (Hintergrund, Statusleiste, ein Terminalfenster mit der Shell),
wird über einen WebSocket in ein Browser-Canvas gespiegelt, und Tastatur- und
Mausereignisse gehen zurück. Jeweils ein Viewer. `scripts/desktop-test.ps1`
holt die Seite, öffnet den WebSocket, empfängt Kacheln, tippt einen Befehl und
sieht, wie sich das Terminal ändert.

## Remote-Desktop-Protokoll (binäre WebSocket-Frames)

Mehrbytezahlen sind Big-Endian. Server zu Client:

| Byte 0 | Nutzlast | Bedeutung |
| --- | --- | --- |
| `0x01` INFO | u16 Breite, u16 Höhe | Bildschirmgröße, erster Frame nach dem Upgrade |
| `0x02` TILE | u16 x, u16 y, u16 w, u16 h, Läufe | ein Rechteck als RLE-Läufe: u16 Anzahl, u8 r, u8 g, u8 b, wiederholt, bis w·h Pixel abgedeckt sind |
| `0x03` CURSOR | u16 x, u16 y | Zeigerposition |

Client zu Server:

| Byte 0 | Nutzlast | Bedeutung |
| --- | --- | --- |
| `0x10` KEY | u8 Byte | ein Terminal-Eingabebyte (druckbares ASCII, 13 für Enter, 8 für Backspace, 27 `[` `A`.. für Pfeile als drei KEY-Nachrichten, 3 für Strg-C) |
| `0x11` MOUSE | u16 x, u16 y, u8 Tasten | Zeigerposition in Bildschirmpixeln, Bit 0 links, Bit 1 rechts, Bit 2 Mitte |
| `0x12` REFRESH | – | der Client möchte alle Kacheln erneut |

## Module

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

Opcodes: 1 Text, 2 binär, 8 Close, 9 Ping, 10 Pong. Client-Frames sind
maskiert und werden an Ort und Stelle entmaskiert; Frames länger als 65535
Bytes werden abgelehnt. Server-Frames sind nie maskiert.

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

`status` ist der vollständige Text der Statuszeile, etwa `"200 OK"` oder `"404
Not Found"`. Antworten tragen `Content-Length`, bei normalen Antworten
`Connection: close` sowie `Cache-Control: no-store`.

### fb.tmxl und desktop.tmxl (agent C)

`fb.tmxl` erhält Dirty-Tracking in 32×32-Kacheln: `fb_pixel` markiert die Kachel
jedes Pixels, das es schreibt; `fb_tiles_x() -> u64`, `fb_tiles_y() -> u64`,
`fb_tile_dirty(tx: u64, ty: u64) -> bool`, `fb_tile_clear(tx, ty)`,
`fb_mark_all_dirty()`, `fb_init_raw(base: mmio@u32, pitch: u32, width:
u32, height: u32)` für Tests und `fb_read(x: u32, y: u32) -> u32`.

`desktop.tmxl` zeichnet in den Framebuffer: einen Hintergrund, eine Statusleiste
oben (Version, Laufzeit in Sekunden, die IP des Kernels), ein Terminalfenster
(Titelleiste, Zeichenraster von 80×24, gerendert mit der 8×8-Schrift, ein
sichtbarer Cursor, Scrollen), gespeist von der eigenen `Shell`-Instanz des
Desktops, und einen Zeiger-Sprite mit Save-under. API: `desktop_init() in boot`
(erzeugt und startet seine Shell mit `shell_new`/`shell_start`),
`desktop_key(c: u8) in any` (an `shell_feed`),
`desktop_mouse(x: u32, y: u32, buttons: u8) in any`, `desktop_tick(now:
u64) in any` (Statusleiste einmal pro Sekunde), `desktop_pointer_x()`,
`desktop_pointer_y()`. Das Terminal interpretiert `\r`, `\n`, Backspace (8),
`\x1b[2J`, `\x1b[H` und ignoriert andere Escape-Sequenzen.

### clients/web/index.html (agent D)

Eine einzelne HTML-Datei, vom Kernel durch `remote.tmxl` eingebettet, ohne
Kommentare (sie wird öffentlich ausgeliefert): ein Canvas in der INFO-Größe,
skaliert auf das Fenster, ein WebSocket zu `/ws` auf demselben Host,
Dekodierung von INFO, TILE (RLE in ein ImageData) und CURSOR sowie Kodierung
von KEY (druckbare Tasten, Enter, Backspace, Pfeile, Strg-C), MOUSE (Bewegung
und Tasten) und REFRESH beim Wiederverbinden. Wiederverbinden nach dem
Schließen.

### net/remote.tmxl (lead)

Lauscht auf Port 80: liefert die Seite für `GET /` aus, stuft `GET /ws` hoch,
sendet INFO, dann veränderte Kacheln, soweit das TCP-Fenster es erlaubt,
leitet KEY, MOUSE und REFRESH in `desktop.tmxl` und beantwortet Ping mit Pong
und schließt sauber. `remote_poll()` läuft aus `net_poll`.
