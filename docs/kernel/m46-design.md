# M46 – Polish before the limits

ADR 0061 decides the shape; this page holds the details. Version 0.22.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/proc.tmxl` | `PROC_SYS_RESIZABLE` (37), `PROC_SYS_RESIZE` (38), `PROC_EV_RESIZE` (10), `Process.win_pixels`, the hooks `proc_win_resizable` and `proc_win_resize` |
| `lib/sys.tmxl` | `SYS_RESIZABLE`, `SYS_RESIZE`, `EV_RESIZE`, `sys_resizable`, `sys_resize` |
| `kernel/desktop.tmxl` | `Window.max_pw`, `max_ph`, `goal_x`, `goal_y`; `desk_program_maximize`, `desktop_program_resizable`, `desktop_program_resize`; the login button and `desktop_login_click`; `desk_focus`, `desk_key_desktop`, `desk_key_final`, `desk_focus_set`, `desk_icon_open`; the host name beside the address |
| `kernel/dialog.tmxl` | `dialog_row_at`: the row under the point, fields included |
| `kernel/console.tmxl` | Tab between the name and the password, `console_login_click` |
| `kernel/net/config.tmxl` | `host_name`, `host_name_valid`, `host_name_take`, `host_name_bytes`, `host_name_size` |
| `kernel/hostname.tmxl` | `/etc/hostname`: `hostname_read`, `hostname_load`, `hostname_set` |
| `kernel/net/dhcp.tmxl` | option 12 from the host name |
| `kernel/shell.tmxl` | the prompt from the host name; `hostname`, `edit`, `view` |
| `kernel/usb/usb.tmxl` | `UsbFunc.rest_until`, `rest`, `rests`; `usb_failed_transfer` rests an input interface |
| `programs/files/` | `fm_layout`, `fm_resize`, `fm_pane_place`, `fm_redraw` |
| `programs/edit/` | `edit_size`, `edit_resize`, `ep_place` |

## Resizing a program window

```
program                     kernel and desktop
sys_window(760 x 500)   ->  window, pixels checked for 760 x 500
sys_resizable(1024, 768) -> pixels checked for 1024 x 768, max_pw/max_ph, maximize button
                        <-  click on maximize: EV_RESIZE a = width, b = height
layout, draw rows of a  
sys_resize(a, b)        ->  pw, ph = a, b; the window at goal_x, goal_y; damage repainted
```

Maximize asks for the screen below the bar, `fb_width - 2` by
`fb_height - DESKTOP_STATUS_H - DESKTOP_TITLE_H - 2`, cut to `max_pw` and
`max_ph`, with the goal 0, `DESKTOP_STATUS_H`; it keeps the old place and
size in `norm_x`, `norm_y`, `norm_cols`, `norm_rows`. The second click
asks for those back. `desktop_program_resize` refuses a size beyond the
pixels or the screen; a size that would leave the screen moves the
window in.

Files lays out from its size: the panes `(w − 12) / 2` wide and
`h − 66` high, the key bar at `h − 46`, the status at `h − 28`, the
hints at `h − 14`; `fm_pane_place` moves a pane and its list without
reading the directory again. Edit keeps the pane area of 148 pixels at
the bottom and the status line below it and gives the text the rest;
`ep_place` moves the problem list and the console, the terminal pane
draws into the new width.

## The login and the desktop keys

| Key on the login | Does |
| --- | --- |
| Tab | from the name to the password once a name is typed, from the password back to the name; on an idle login it starts it like Enter |
| Enter | from the name to the password, from the password the login |
| click on the name or the password | moves there |
| click on `log in` | as Enter |

| Key on the empty desktop | Does |
| --- | --- |
| Tab, Shift+Tab | power button, icons 0 to 5, power button again; backwards |
| Left, Up, Right, Down | the icon before or after; from nothing or the power button to the first icon |
| Enter, Space | opens the power menu or the icon's program; Enter with nothing chosen opens a shell window |
| Esc | nothing chosen, after `DESK_KEY_HOLD_TICKS` without a following byte |

A chosen icon has the orange border of a clicked one, the power button
shows inverted. A click anywhere lets go first.

0.22.1 fixes three things the user found on the Lenovo:
`console_mice` hands the mouse to the desktop at the start screen's
login too (not while a remote session shows), which the host test had
missed by calling `desktop_mouse` directly; `desk_dialog_act` repaints a
dialog after a key that only moved its selection, so Tab and the arrows
show in the power menu; and the login's button is as wide as its label
below the fields (`Dialog.narrow`), without the idle hint beside it.

## The mouse that stops

`usb_failed_transfer` counts failures in a row. Up to `USB_RETRIES` (3)
it resubmits at once. Then a keyboard, mouse, tablet or hub interface
rests: `rest_until` is `USB_REST_FIRST` (100 ticks, a second) from now,
doubling with every further rest up to `USB_REST_MAX` (800 ticks);
`usb_poll` resubmits once the rest is over. The first rest logs
`usb: <kind> … resting after errors`, the first report afterwards
`running again`; `usb` adds `<kind> rested N` and `resting` while it
rests. A storage interface still stops.

## The host name

`host_name_valid` takes 1 to 63 letters, digits and hyphens, not
starting or ending with a hyphen. `hostname_read` takes `/etc/hostname`
up to its first blank; `hostname_load` runs in `kmain` and in
`kernel_after_unlock` beside `keymap_load` and logs `hostname: <name>`.
`hostname <name>` writes the file as the system with the bits 64 and
takes the name at once; the status bar redraws when
`host_name_changes` moves, DHCP sends it with the next request.

## Tests

- `desktop_test` 50 to 52: the login's button row and the clicks on the
  fields and the button; 59: the desktop keys; 60: a resizable program
  window through maximize, a refused size, the answer and back.
- `console_test` 48: Tab between the name and the password with the
  layout unchanged, `console_login_click`.
- `shell_test` 6: 76 help lines; 225: `hostname`.
- `usb_test` 44 to 47: a tablet rests after four failures, is tried
  again after the rest and runs again; 100: a mouse interface rests.
- On `tamxos-next`: the whole suite.

## Notes from later rounds

- Rule: programs redraw only on events that change something, never on
  a plain `EV_MOVE`. Files and Edit hold pixels for 1024 × 768.
- The desktop's focus is `desk_focus` (`DESK_FOCUS_POWER` or an icon);
  a lone Esc is told apart from a sequence through `desk_key_timeout`.
- The host name (default `tamxos`) starts the prompt, so scripts that
  match `^tamxos:` need the default name.
- Host code must not call `serial_*`, since port I/O faults on the host:
  `hostname_read` is the testable part of `hostname_load`.
- Since M66 `desktop_program_resize` checks the area `pw * ph` against
  `max_pw * max_ph`, not each side (see the M66 design).
