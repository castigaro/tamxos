# M98 – The system volume (1.20.0)

A level and a mute for everything the speakers play, from the shell and
the desktop, kept across restarts (ADR 0148, castigaro/tamxos#3).

## Files

| File | Holds |
| --- | --- |
| `kernel/volume.tmxl` | `volume_level`, `volume_muted`, `volume_gain_of`, `volume_unity`, `volume_apply`, `volume_format`, `volume_parse`, `volume_set`, `volume_step`, `volume_read`, `volume_load` |
| `kernel/main.tmxl` | `kernel_audio_hook` scales the speakers' pieces; `volume_load` in both boot lists |
| `kernel/shellsnd.tmxl`, `kernel/shell.tmxl` | `shell_cmd_volume`, its help line |
| `kernel/desktop.tmxl` | `desk_vol_x`, the two glyphs, `DESK_DLG_VOLUME`, the dialog and its choices, the cut minimized buttons |
| `kernel/tests/volume_test.tmxl`, `shell_test` 267, `desktop_test` 84 | the tests |
| `scripts/snd-test.ps1` | the tones at volume 30, the volume after the restart |

## The way of a piece

```
proc_sys_audio ── PROC_AUDIO_PUT p, n ──► kernel_audio_hook
                                            remote_audio_hook(p, n)      the viewers, as sent
                                            volume at 100, not muted?
                                              yes: hda_audio_hook(p, n), usb_audio_hook(p, n)
                                              no:  per 2 KiB: volume_apply(p, piece) on the stack,
                                                   hda_audio_hook(piece), usb_audio_hook(piece)
```

Starts and stops pass unchanged. `volume_apply` reads each sample as
signed, multiplies it by the gain and divides by 65536, rounding toward
zero. An odd last byte is left out, as the devices take whole samples.

## The gain

| Level | Gain in 1/65536 | About |
| --- | --- | --- |
| 100 | 65536 | 0 dB |
| 70 | 32112 | −6 dB |
| 50 | 16384 | −12 dB |
| 30 | 5898 | −21 dB |
| 10 | 655 | −40 dB |
| 0 or muted | 0 | silence |

The level and the mute are `shared` statics read with `atomic.load`, so
a change from the shell or the desktop reaches the next piece on any
core.

## The file

`/etc/volume` holds `<level>` or `<level> muted` and a line end. A
carriage return or trailing spaces are ignored. A level above 100,
another word or an empty file count as no file. `volume_set` writes it
on every change. When the write fails (no disk), the level holds until
the next restart and the shell says so.

## The desktop

The speaker sits at `desk_tasks_x − 16`. `DESKTOP_POWER_W`, the room of
the right end, grows from 32 to 48, so the address and the minimized
buttons move 16 pixels to the left. A minimized button whose title
does not fit is cut to the room left, down to one character, so a
screen of 640 pixels still shows one.

The dialog's rows:

| Row | Kind | Does |
| --- | --- | --- |
| 0 | text | `80` or `80 muted` |
| 1 | button | louder: `volume_step(true)` |
| 2 | button | quieter: `volume_step(false)` |
| 3 | button | mute or unmute: `volume_set` with the mute turned |
| 4 | button | close |

After rows 1 to 3 the button is redrawn and the dialog opens again with
the new level, its first button chosen.

## Tests

- `volume_test`:
  - the gains;
  - the samples at 100, 50 and muted, with a sample's extremes and an
    odd byte;
  - the file's text both ways and the refused texts;
  - the steps without a disk;
  - `/etc/volume` on a RAM disk, a damaged file included.
- `shell_test` 267: a level, ten down and up, the mute, `cat
  /etc/volume`, a refused 101, and back to 100. Case 6 counts 91 help
  lines.
- `desktop_test` 84:
  - the speaker opens the dialog;
  - louder and quieter change the level by ten;
  - mute crosses the button out;
  - close ends the dialog.

  The check of the 640-pixel bar (44) still sees its cut minimized
  button.
- On `tamxos-next`: tier 1 and the scripts of sound and the desktop:
  `snd-test`, `usb-test`, `desktop-test`, `console-test`, `files-test`,
  `edit-test`, `apps-test`, `native-test`, `desk-load-test` and
  `pass-test`.
