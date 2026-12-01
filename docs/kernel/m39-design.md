# M39 – The screen from the firmware

ADR 0054 decides the shape; this page holds the details. Version 0.16.0.

## The pieces

| File | What |
| --- | --- |
| `boot/stage2.asm` | `vbe_check` without a preference for 1024×768, `vbe_note` lists the mode and keeps the best, `screen_tag`/`screen_pref_h`/`screen_pref_w` |
| `boot/uefi.asm` | `setup_gop` walks every mode once, lists, keeps the best in `r14d` and `[rsp + 32]`, sets it; `screen_tag`/`screen_pref` |
| `kernel/boot_info.tmxl` | `mode_count`, `mode_pad`, `modes` |
| `kernel/fb.tmxl` | `fb_modes`, `fb_mode_count`, copied in `fb_init` |
| `kernel/install.tmxl` | `screen_parse`, `screen_pref_read`, `screen_pref_store`, `screen_patch`, `screen_apply`, the patch in `install_image` and `install_copy_efi` |
| `kernel/shell.tmxl` | `screen`, `screen <W>x<H>`, `screen auto` |
| `seed/src/asm/tests.rs` | the loader's choice against fake GOP modes, with and without a preference |
| `kernel/tests/screen_test.tmxl` | `/etc/screen`'s text and the patch |

## The choice

A mode qualifies with 32 bits per pixel (VBE: attributes 0x91, a linear
framebuffer; GOP: BGRX) and a size from 640×480 to 1920×1200. Its value
is width << 16 | height, so one unsigned comparison orders by width,
then height. When the value equals the preferred one, that mode is taken
and the best value set to all ones, so nothing replaces it; otherwise a
larger value replaces the best. Under UEFI `SetMode` runs only for a
mode other than the current one; when it fails or nothing qualifies, the
current mode stays if it qualifies itself.

## The preferred mode

The field is a dword after the four bytes `TXSM`: in stage 2 at
`screen_tag + 4` (height, then width, as words), in the loader at
`screen_pref`. `screen_patch` finds the first tag in a buffer and writes
the dword. The kernel holds the tag as a string too, so the searches
stay within the image's first 42 sectors (stage 1 and stage 2) and the
loader file's first 64 KiB. `screen_apply` patches sectors 34 to 41 of
the root's window (stage 2 on a GPT disk and in a TamXOs partition; not
on a shared disk) and the loader `install_efi_target` on the ESP.

## Tests

The seed runs the loader's `setup_gop` against fake GOP modes: the
current mode stays when it is the largest, the widest wins, then the
tallest, modes above 1920×1200 or not BGRX are left out, the preferred
mode wins over larger ones, and an unoffered one leaves the largest; the
list in the BootInfo is checked too. On `tamxos-next`: 1920×1200 under
OVMF and SeaBIOS, `screen 1280x720` and `1600x900` after a reboot, the
choice across a new install and under SeaBIOS, `screen auto` back.

## Open points

- The 8×8 glyphs are small at 1920×1200; M41 draws them larger.
- Modes above 1920×1200 are not used, since the screen's shadow is that
  large.

## Notes from later rounds

- In the BootInfo `mode_count` lies at offset 848 and `modes` (32
  entries, each width << 16 | height) at 856; both loaders write them.
- `screen <W>x<H>` and `screen auto` are for admins.
- Since 0.34.0 the loader holds two pages ([bootmenu-design.md](bootmenu-design.md)).
  Since 0.39.0 both loaders take modes up to 4096×2400
  ([m56b-design.md](m56b-design.md)).
- A change to `boot/stage2.asm` or `boot/uefi.asm` changes
  `kernel/tamxl/tests/asm_test.tmxl` (bytes, length, FNV-1a, symbols)
  and `UEFI_LOADER_FNV` in `seed/src/asm/tests.rs`.
