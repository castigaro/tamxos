# ADR 0103 – The desktop on the monitor through the guest

Status: accepted (0.66.0)

## Context

Since 0.50.0 TamXOs gives its screen to the guest that takes the
graphics card and goes on in memory for the web desktop and the native
viewer; the monitor shows the guest's console (M68) and nothing of
TamXOs until a reboot. M63 named the third way: the guest showing
TamXOs' frames from shared memory. The card's framebuffer is reachable
only through the vendor's driver, which runs in the guest.

## Decision

- **The kernel publishes, the guest shows.** When the display goes to
  a guest, the kernel asks the guest's daemon, over a stream of the
  connector, for a region of the shared memory (`desktop <w> <h>
  region <bytes>`), and from then on copies the tiles of the drawn
  picture that changed into that region, writes the rectangle they
  span and counts a generation up. A viewer in the daemon copies each
  generation's rectangle onto the guest's framebuffer and writes the
  generation it has shown back. Only changes travel, so a quiet desktop
  costs nothing and a window playing a video costs its rectangle.
- **The drawn picture, not the device's pixels.** TamXOs draws cells
  and, from 1600 pixels of width, every cell as 2×2 device pixels; the
  region holds the cells (`fb_width × fb_height`, read through
  `fb_read`, so the rule that only `fb_pixel` and `fb_read` touch
  `fb_base` stands), and the viewer draws every cell as a square of the
  whole factor that fits its framebuffer: 2 on the Lenovo, where
  960×540 cells fill 1920×1080 exactly as TamXOs drew them. The region
  is a quarter of the device's picture, and the default share of 4 MiB
  holds it.
- **`/dev/fb0`, not DRM.** The viewer maps the guest's framebuffer
  device (NVIDIA's with `nvidia_drm.fbdev=1` on the Lenovo, QEMU's VGA
  through `bochs` in the container), puts the console into graphics
  mode meanwhile and centres a smaller picture; a framebuffer that is
  not 32 bits deep is refused. No DRM mode setting, no libraries.
- **The stream keeps it alive.** The viewer sends `at <frames>` every
  5 s against the stream's idle limit, and TamXOs closing the stream
  (the guest ends, or the job stops) ends the viewer, which gives the
  console back. While the daemon is not up yet (the guest boots), the
  kernel retries every 3 s for three minutes.
- **The input stays TamXOs'.** Keyboard and mouse go on through PS/2
  and USB as before; the guest only shows.

## Consequences

- `screen` says `shown by guest <id> (<n> frames)` while it works,
  `waiting for guest <id>'s daemon` before and `not shown by guest
  <id>: <why>` after a refusal.
- The region needs a header page and `width × height × 4` bytes of the
  guest's share: 2 MiB for the Lenovo's 960×540 cells, 4 MB for
  `tamxos-next`'s 1280×800; the Lenovo's gpu set with `shm 32` holds it
  beside a video.
- The guest reads the region through a write-combining or uncached
  mapping, so a whole picture is a few MB of slow reads; the dirty
  rectangle keeps the usual case small.
- Left out: the card's own display coming back without a reboot, a
  picture larger than the guest's framebuffer (it is clipped), and
  more than one guest showing.
