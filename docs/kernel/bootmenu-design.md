# The boot menu

ADR 0073 decides the shape and ADR 0075 the time; this page holds the details. Version 0.34.0, the time 0.36.0.

## The flow

```
efi_main
  SetWatchdogTimer(0)
  boot_menu
    menu_scan: LoadedImage -> DeviceHandle -> SimpleFileSystem -> OpenVolume
      menu_try for each known loader: Open(read) and Close; found ones join the list
    one entry (TamXOs alone): return
    menu_draw, then every 10 ms: ReadKeyStroke, else one step of the countdown
      up, down: move the selection; a digit: choose that entry; Enter: the selection
      the countdown ends (menu_secs times 100 steps): TamXOs
    TamXOs chosen: return, the loader goes on as before
    another entry: menu_chain, then the menu again without a countdown
  setup_gop, find_rsdp, find_boot_part, …, ExitBootServices, the kernel
```

| Entry | File on the ESP |
| --- | --- |
| TamXOs | – (always first) |
| Windows | `\EFI\Microsoft\Boot\bootmgfw.efi` |
| Debian | `\EFI\debian\grubx64.efi` |
| Ubuntu | `\EFI\ubuntu\grubx64.efi` |
| Fedora | `\EFI\fedora\grubx64.efi` |

The paths are kept with slashes and become UTF-16 with backslashes in
`utf16_path`, for `Open` and for the file node alike.

## Starting another loader

`menu_chain` takes the device path of the ESP's handle, copies its nodes
up to the end node into a pool of 1024 bytes (the nodes in at most 768),
appends a media file path node (type 4, subtype 4, the path in UTF-16
with its closing zero) and the end node, and calls `LoadImage` with
`BootPolicy` false and the loader as parent, then `StartImage`. A
failure prints `TamXOs loader: that system did not start` and waits 2 s;
either way the pool is freed and the menu comes back without a
countdown.

## The screen

```
TamXOs boot menu

 > 1  TamXOs
   2  Windows

TamXOs starts in 5 s; arrows, a digit or Enter choose
```

The menu clears the console and draws again on each key and each
second. OVMF mirrors the console on the serial port, which is how the
tests read it.

## The time

The dword after the tag `TXBM` (`menu_tag`, `menu_secs`, 5 when built)
holds the seconds; 0 or more than 60 count as 5, and the count shows
one or two digits. `bootmenu <seconds>` (`kernel/install.tmxl`:
`bootmenu_parse`, `bootmenu_store`, `bootmenu_apply`) writes
`/etc/bootmenu` and patches the field in the loader on the ESP
(`install_efi_target`, `\EFI\TamXOs\TAMXOS.EFI` on a shared ESP);
`install_copy_efi` patches every new loader from `/etc/bootmenu`, like
the screen mode. `tag_find` looks for `J`, `X` and the two letters one
by one, so the kernel's own bytes never hold the tag in one piece.
`bootmenu` alone reads the field back (`bootmenu_installed`).

## Windows' entry as the way in

On firmware that starts only "Windows Boot Manager", an administrator
prompt in Windows runs `bcdedit /set {bootmgr} path
\EFI\TamXOs\TAMXOS.EFI`; `bcdedit /set {bootmgr} path
\EFI\Microsoft\Boot\bootmgfw.efi` undoes it. Windows' boot manager
itself cannot start the loader (`0xc000007b`), so a `bcdedit /copy`
entry does not work.

## Tests

- `uefi_loader_offers_the_other_systems` (seed): no menu on an ESP of
  TamXOs alone; the list, the countdown of 499 stalls and TamXOs;
  12 s patched into the field with two digits, 1 s, and 0 and 61 as 5;
  Down and Enter start Windows with the expected device path, and the
  menu waits without a countdown after it returns; a digit, a digit
  past the list and keys without meaning; a loader that fails to load.
- `uefi_loader_assembles` allows two pages (below 8192 bytes);
  `uefi_loader_matches_the_port` and `kernel/tamxl/tests/asm_test.tmxl`
  hold the new length and FNV-1a, so both assemblers give the same
  bytes. Every change to `boot/uefi.asm` therefore changes
  `UEFI_LOADER_FNV` in `seed/src/asm/tests.rs` and the length, the
  FNV-1a and the symbol offsets in `asm_test.tmxl`.
- `dualboot-test -Uefi`: the start through BootNext shows the menu with
  Debian and counts down 5 s to TamXOs; a start through GRUB gets key 2
  through QMP in the menu, Debian's GRUB starts and its TamXOs entry
  comes back to the menu, which then starts TamXOs.
- `uefi-test`: `bootmenu` reads the installed loader's seconds, `bootmenu
  7` reaches the loader, `bootmenu 0` is refused, `bootmenu 5` puts the
  default back; `screen_test` checks `bootmenu_parse`.
