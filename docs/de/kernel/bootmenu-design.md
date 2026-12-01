# Das Startmenü

ADR 0073 legt die Form fest und ADR 0075 die Zeit; diese Seite hält die
Einzelheiten. Version 0.34.0, die Zeit 0.36.0.

## Der Ablauf

```
efi_main
  SetWatchdogTimer(0)
  boot_menu
    menu_scan: LoadedImage -> DeviceHandle -> SimpleFileSystem -> OpenVolume
      menu_try für jeden bekannten Loader: Open(lesen) und Close; gefundene kommen in die Liste
    ein Eintrag (TamXOs allein): zurück
    menu_draw, dann alle 10 ms: ReadKeyStroke, sonst ein Schritt des Countdowns
      hoch, runter: die Auswahl bewegen; eine Ziffer: diesen Eintrag wählen; Enter: die Auswahl
      der Countdown endet (menu_secs mal 100 Schritte): TamXOs
    TamXOs gewählt: zurück, der Loader macht weiter wie bisher
    ein anderer Eintrag: menu_chain, dann wieder das Menü ohne Countdown
  setup_gop, find_rsdp, find_boot_part, …, ExitBootServices, der Kernel
```

| Eintrag | Datei auf der ESP |
| --- | --- |
| TamXOs | – (immer zuerst) |
| Windows | `\EFI\Microsoft\Boot\bootmgfw.efi` |
| Debian | `\EFI\debian\grubx64.efi` |
| Ubuntu | `\EFI\ubuntu\grubx64.efi` |
| Fedora | `\EFI\fedora\grubx64.efi` |

Die Pfade stehen mit Schrägstrichen im Loader und werden in
`utf16_path` zu UTF-16 mit Backslashes, für `Open` wie für den
Dateiknoten.

## Einen anderen Loader starten

`menu_chain` nimmt den Gerätepfad des ESP-Handles, kopiert seine Knoten
bis zum Endknoten in einen Pool von 1024 Bytes (die Knoten in höchstens
768), hängt einen Media-File-Path-Knoten an (Typ 4, Untertyp 4, der Pfad
in UTF-16 mit abschließender Null) und den Endknoten und ruft
`LoadImage` mit `BootPolicy` falsch und dem Loader als Elternteil auf,
dann `StartImage`. Ein Fehler gibt `TamXOs loader: that system did not
start` aus und wartet 2 s; in jedem Fall wird der Pool freigegeben, und
das Menü kommt ohne Countdown zurück.

## Der Bildschirm

```
TamXOs boot menu

 > 1  TamXOs
   2  Windows

TamXOs starts in 5 s; arrows, a digit or Enter choose
```

Das Menü löscht die Konsole und zeichnet bei jeder Taste und jeder
Sekunde neu. OVMF spiegelt die Konsole auf die serielle Schnittstelle;
so lesen die Tests sie.

## Die Zeit

Das Dword nach dem Tag `TXBM` (`menu_tag`, `menu_secs`, 5 beim Bauen)
hält die Sekunden; 0 oder mehr als 60 gelten als 5, und die Anzeige hat
eine oder zwei Ziffern. `bootmenu <seconds>` (`kernel/install.tmxl`:
`bootmenu_parse`, `bootmenu_store`, `bootmenu_apply`) schreibt
`/etc/bootmenu` und setzt das Feld im Loader auf der ESP
(`install_efi_target`, `\EFI\TamXOs\TAMXOS.EFI` auf einer geteilten
ESP); `install_copy_efi` setzt es in jedem neuen Loader aus
`/etc/bootmenu`, wie den Bildschirmmodus. `tag_find` sucht `J`, `X` und
die beiden Buchstaben einzeln, sodass die Bytes des Kernels das Tag nie
am Stück enthalten. `bootmenu` allein liest das Feld zurück
(`bootmenu_installed`).

## Der Eintrag von Windows als Weg hinein

Auf einer Firmware, die nur „Windows Boot Manager“ startet, führt eine
Administrator-Eingabeaufforderung in Windows `bcdedit /set {bootmgr}
path \EFI\TamXOs\TAMXOS.EFI` aus; `bcdedit /set {bootmgr} path
\EFI\Microsoft\Boot\bootmgfw.efi` macht es rückgängig. Der
Windows-Bootmanager selbst kann den Loader nicht starten
(`0xc000007b`), daher funktioniert ein Eintrag über `bcdedit /copy`
nicht.

## Tests

- `uefi_loader_offers_the_other_systems` (Seed): kein Menü auf einer ESP
  mit TamXOs allein; die Liste, der Countdown mit 499 Pausen und TamXOs;
  12 s ins Feld gesetzt mit zwei Ziffern, 1 s, und 0 und 61 als 5;
  Runter und Enter starten Windows mit dem erwarteten Gerätepfad, und
  das Menü wartet nach der Rückkehr ohne Countdown; eine Ziffer, eine
  Ziffer jenseits der Liste und Tasten ohne Bedeutung; ein Loader, der
  nicht lädt.
- `uefi_loader_assembles` erlaubt zwei Seiten (unter 8192 Bytes);
  `uefi_loader_matches_the_port` und
  `kernel/tamxl/tests/asm_test.tmxl` halten die neue Länge und FNV-1a,
  sodass beide Assembler dieselben Bytes liefern. Jede Änderung an
  `boot/uefi.asm` ändert darum `UEFI_LOADER_FNV` in
  `seed/src/asm/tests.rs` und Länge, FNV-1a und die Symbol-Offsets in
  `asm_test.tmxl`.
- `dualboot-test -Uefi`: der Start über BootNext zeigt das Menü mit
  Debian und zählt 5 s zu TamXOs herunter; ein Start über GRUB bekommt im
  Menü über QMP die Taste 2, Debians GRUB startet, und sein
  TamXOs-Eintrag kommt zurück ins Menü, das dann TamXOs startet.
- `uefi-test`: `bootmenu` liest die Sekunden des installierten Loaders,
  `bootmenu 7` erreicht den Loader, `bootmenu 0` wird abgelehnt,
  `bootmenu 5` stellt die Vorgabe wieder her; `screen_test` prüft
  `bootmenu_parse`.
