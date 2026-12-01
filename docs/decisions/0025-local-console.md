# ADR 0025 – The local console and one shared desktop session

Status: accepted (M16b)

## Context

Until M16 the desktop was reached only over the network: the browser and
the native viewer log in, the first one owns the session, and the
framebuffer shows what they see. A PC has its own screen, keyboard and
mouse, and the plan puts PS/2 into M18 and USB into M22. M17 wants to
unlock the encrypted disk from the keyboard, so local input is needed
earlier. The terminal window had a fixed size and place.

## Decision

- PS/2 keyboard and mouse come in M16b, on the current machine with the
  8259 PIC; USB stays in M22.
- There is one desktop session. Remote viewers and the local console
  join it, and each must authenticate on its own. The first join owns
  the session; later joins must be the owner or an admin. The session
  ends when the last one leaves, or at once for everybody on `logout`.
- The local console logs in on a line in the status bar. Until then
  local keys only drive that line and the local mouse does nothing. The
  framebuffer is shared, so the local screen shows a session that was
  opened remotely, as with VNC on other systems.
- Key maps `us` and `de` turn scan codes into ASCII, because the font
  has nothing else. The layout lives in `/etc/keymap`.
- QEMU's own VNC display stands in for the PC's monitor and is published
  only on the server's loopback, so it is reached through an SSH tunnel.
  The tests drive the emulated keyboard and mouse through QMP inside the
  container.
- `reboot` resets the machine; in the container QEMU then ends and Docker
  starts it again.

## Consequences

- Whoever stands at the machine sees an open session but cannot act in
  it without a login.
- A forgotten browser tab does not lock the local user out, since an
  admin or the owner can join from the keyboard.
- Characters outside ASCII cannot be typed until the font grows.
