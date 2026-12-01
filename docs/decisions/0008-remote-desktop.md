# ADR 0008 – Remote desktop: mirror the framebuffer over a WebSocket

Status: accepted (M4)

## Context

M4 needs a way to see and use the kernel's desktop from the developer
machine without a native client. The project rules allow the browser as the
only client runtime until the native client of M5 exists.

## Decision

- The remote desktop mirrors the kernel's framebuffer, what a monitor would
  show, instead of exporting widgets or drawing commands. The kernel keeps
  one rendering path and the client stays trivial.
- The protocol is binary: an INFO message with the screen size, then TILE
  messages for 32x32 pixel tiles, each encoded as run-length runs (u16
  count, r, g, b), and CURSOR messages. Only tiles marked dirty since the
  last transmission are sent.
- The messages travel over a WebSocket (RFC 6455) that the kernel's own HTTP
  server upgrades on `/ws`. The same server answers `GET /` with the
  embedded client page. It listens on port 80 in the kernel, published as
  8080 by the container.
- Input goes back as raw terminal bytes (KEY) and pointer events (MOUSE:
  position and button mask), plus REFRESH to request every tile again.
- One viewer at a time; a new connection replaces the previous one.
- The browser is the only client runtime allowed by the project rules for
  now. The native client of M5 reuses the same messages over raw TCP, so
  the framing layer is the only difference.

## Consequences

- Bandwidth is proportional to the number of changed tiles. The desktop is
  flat colours and text, which run-length coding compresses well; photos or
  video would not.
- There is no clipboard and no audio.
- The page is served without comments and without external resources, and
  every response carries `Cache-Control: no-store`, so a rebuilt kernel is
  never shadowed by a cached page.
- Anyone on the LAN can view and control the desktop, as with the research
  login of ADR 0007.
