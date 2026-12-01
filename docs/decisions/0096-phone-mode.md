# ADR 0096 – Phone mode

Status: accepted (0.58.0)

## Context

Since 0.55.0 the desktop page works on a phone, but it shows the
monitor's desktop, 1024 pixels and more wide, shrunk to the phone's
width; the user has to zoom in and pan, and the programs open in
windows of a PC's size. The user asked for the desktop to be usable on
the phone like the phone's own apps: text and symbols at the size of
other apps, programs full screen, easy switching between them and a
way to end them. Two ways were weighed: a second desktop of its own
for the phone beside the monitor's (three rounds, the screen and the
desktop turned from statics into records first), and a phone mode that
turns the one desktop into a phone's shape while the phone uses it
(one round). The user chose the phone mode.

## Decision

- **The screen goes into memory in the phone's shape.** `fb_phone_on(w,
  h)` takes frames for a screen of w × h logical pixels (200 × 240 to
  2048 × 1536), points `fb_base` at them with a stride of w and no 2×2
  scaling, and keeps the device's base, pitch and size; the device
  keeps its last picture. `fb_phone_off` puts the screen back on the
  device and repaints. Every change of size counts up `fb_geom_gen`.
  The rule that only `fb_pixel` and `fb_read` touch `fb_base` is what
  makes this a change of a few statics.
- **The page asks for it.** After the login a page on a coarse pointer
  sends the new message `VIEW` (0x18) with its viewport in logical
  pixels, the CSS size divided by a scale of 1.5 (`zoom` in the key bar
  switches to 2 and 1, kept in the browser), and again when the
  viewport changes: turned sideways, or the phone's keyboard shrinks
  it, since the page asks for `interactive-widget=resizes-content` on a
  phone. A page with a mouse sends `VIEW 0 0`, which gives the screen
  back to the device, so the last login decides the shape. Every
  logged-in viewer whose last `INFO` showed another `fb_geom_gen` gets
  a new `INFO` and every tile again. `screen phone [<W>x<H>|off]`
  (admins) does the same from a shell, 270 × 560 by default.
- **On a phone every window fills the screen.** Shell windows open
  maximized and stay so; a resizable program window gets `EV_RESIZE`
  with the room right after `sys_resizable`, and again after every
  change of the screen; a window that a phone maximized goes back to
  its old geometry when the screen returns to the device. The desktop
  checks a resize against the area of the pixels the program declared
  (w × h at most the declared width times height), not each dimension,
  so a program can turn with the phone in the same pixels.
- **Switching and ending.** The bar has a task list button left of
  power, on the monitor too. It lists the windows; picking one offers
  `switch to` (also out of the minimized ones) and `end` (a program is
  killed at once, a shell window closes), and `desktop` minimizes every
  window so the icons show. On a phone the bar holds only the clock
  and the two buttons, an icon opens with one tap, the icons wrap into
  rows, and no pointer is drawn.
- **The programs lay themselves out for small windows.** The toolkit
  gained `UiPixels`, `ui_win_fit` (the start size cut to the room),
  `ui_win_area` (the pixels to reserve: the start size, the room and on
  a screen up to 1024 wide the room's longer side both ways) and
  `ui_take_pixels`. Chat, Video, View, Calc, Clock, Files and Edit
  reserve their pixels that way, open at the fitted size, are
  resizable down to about 200 × 150 and lay out from the size: the chat
  wraps its conversation anew, the video picks a 16:9 frame for the
  room and scales or centres it, the calculator's buttons grow, Files
  shows one pane and Edit one view on a narrow window.

## Consequences

- One desktop and one session stay: while the phone has the shape, a
  browser on a PC sees the phone's desktop, and the monitor a still
  picture, until a page with a mouse logs in or `screen phone off`.
  The second desktop remains possible later on the same groundwork.
- The phone's screen costs its frames only while it is on (about
  600 KiB at 270 × 560), and the RAM copy of the screen is not needed
  then, since reads come from RAM anyway.
- Programs that are not resizable still open at their size and fail
  when it does not fit the phone; every program of the repository is
  resizable now.
- The native viewer does not send `VIEW` and keeps whatever shape the
  screen has.
