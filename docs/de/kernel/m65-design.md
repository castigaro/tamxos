# M65 – Komfort: Gast-Vorgaben, ein bleibender Verlauf, die Zwischenablage

ADR 0094 legt die Form fest; diese Seite hält die Einzelheiten der
ersten Hälfte von M65, Version 0.54.0: die Worte von `vm start` als
Vorgaben eines Satzes, ein Befehlsverlauf, der die Sitzung überdauert,
und Kopieren und Einfügen zwischen Browser und Desktop. Die zweite
Hälfte, 0.55.0, bringt die Tastatur des Handys und die eigenen
Verknüpfungen des Nutzers.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/vmargs.tmxl` | `VmStartArgs`, `vmargs_parse`, `vmargs_merge`, `vmargs_format`, `vmargs_text`, die Codes `VMARGS_*` |
| `kernel/virt/shellvm.tmxl` | `shell_vm_defaults` liest `/vm/<name>/start`; `shell_vm_start` legt die Zeile darüber; `shell_vm_default`; die Usage-Zeile |
| `kernel/shell.tmxl` | `SHELL_HIST_MAX` 200, `shell_hist_load`, `shell_hist_save`, `shell_hist_push`, `shell_hist_path`, `shell_cmd_history`, `shell_hist_persist`, `shell_hist_buf` |
| `kernel/term.tmxl` | die Auswahl: `sel_a`, `sel_b`, `sel_drawn_a`, `sel_drawn_b`; `term_select`, `term_select_none`, `term_cell_at`, `term_sel_text`; `term_flush` zeichnet gewählte Zellen invertiert |
| `kernel/desktop.tmxl` | `DESKTOP_DRAG_SELECT`, `desk_select_begin`/`update`/`end`, `desk_sel_take`, `DESK_DO_COPY`, `desktop_paste` |
| `kernel/deskcore.tmxl` | `desk_copy`, `desk_remote_paste` |
| `kernel/proc.tmxl` | `proc_clip_hook`, `proc_clip_set`; `proc_clip_put` ruft den Haken |
| `kernel/net/remote.tmxl` | `REMOTE_MSG_PASTE` 0x16, `REMOTE_MSG_CLIP` 0x17, `remote_clip_set`, `remote_send_clip`, `RemoteViewer.clip_sent` |
| `clients/web/index.html` | der `paste`-Lauscher, `MSG_PASTE`, `MSG_CLIP`, `navigator.clipboard`, der Knopf `copy` und die Notiz in der Leiste |
| `kernel/main.tmxl`, `kernel/shell.tmxl`, `kernel/desktop.tmxl` | Version 0.54.0 |

## Gast-Vorgaben

`/vm/<name>/start` hält eine Zeile mit den Worten, die in `vm start`
auf den Namen folgen dürfen: `[<MiB>] [pci <bdf>|none]... [shm <MiB>]`,
höchstens 256 Bytes. `vmargs_parse(p, n, a)` liest solche Worte aus
jedem Puffer in ein `VmStartArgs`: `mib` (0 für nicht genannt), `devs`
(ein `VmStartDevs` mit den Funktionen und der Größe des Shares, 0 für
nicht genannt) und `pci_set`, wahr, sobald ein `pci`-Wort kam. `pci
none` leert die Liste und gilt als genannt. Die Größe darf nur zuerst
stehen; ein zweites `shm`, eine Größe, die der Share nicht nimmt, eine
fehlende oder falsche Funktion, eine dritte oder jedes andere Wort sind
die Fehler `VMARGS_MIB`, `VMARGS_SHM`, `VMARGS_PCI` und `VMARGS_WORD`,
die `vmargs_text` benennt.

`shell_vm_start` liest die Datei mit den Rechten der Shell
(`shell_vm_defaults`, `enter fs` mit `users_enter`), parst sie, parst
dann den Rest der Zeile in ein zweites Record und legt dieses über das
erste (`vmargs_merge`: Größe, Geräteliste und Share ersetzen die der
Datei je nur, wenn genannt). Eine Datei, die nicht parst oder länger
als 256 Bytes ist, hält den Start an: `vm: /vm/<name>/start: <Fehler>`.
Ein Fehler auf der Zeile gibt wie bisher die Usage oder die
`shm`-Größen. Der Name wird zuerst mit `vmboot_name_ok` geprüft, da er
Teil des Pfads wird.

`vm default <name>` zeigt die Datei (`/vm/<name>/start: <Worte>` oder
`vm: no defaults for <name>`), `vm default <name> <Worte>` parst sie wie
eine Kommandozeile und schreibt sie in einer Form zurück
(`vmargs_format`: die Größe, dann `pci bb:dd.f` in kleinem Hex, dann
`shm`), `vm default <name> none` entfernt die Datei. Die Datei gehört
dem Nutzer und wird mit seinen Rechten geschrieben; TamFS legt das
Verzeichnis des Satzes unterwegs an, wenn es fehlt, also geht `vm
default` schon vor dem Hochladen der Dateien des Satzes.

## Der Verlauf

Das Record `Shell` hält einen Ring von `SHELL_HIST_MAX` 200 Zeilen zu
`SHELL_LINE_MAX` Bytes (`hist`, `hist_len`, `hist_n`, `hist_head`),
51 KiB statt der 4 KiB für 16 Zeilen, und zwei am Ende angehängte
Felder: `hist_file`, ob diese Shell eine Datei führt, und
`hist_lines`, die Zeilen, die die Datei nach Wissen der Shell hält.

`shell_set_user` endet mit `shell_hist_load`: Mit gesetztem
`shell_hist_persist`, einem Nutzer und einem eingehängten Dateisystem
liest die Shell die letzten `SHELL_HIST_FILE_CAP` (64 KiB) Bytes von
`~/.history` (`shell_hist_path`: das Home, ein Schrägstrich, außer das
Home ist die Wurzel, `.history`) in die `in fs`-Statik
`shell_hist_buf`, überspringt eine vorn abgeschnittene Zeile und
schiebt jede Zeile (`shell_hist_push`: nicht leer, nicht über 256
Bytes, nicht gleich der neuesten) in den Ring, die älteste zuerst.
Alles geschieht in einem `enter fs` mit `users_enter(s.uid, s.admin)`,
da die Datei dem Nutzer gehört und einfache Nutzer fremde Homes nicht
lesen dürfen.

`shell_hist_add` schiebt die fertige Zeile und ruft, wenn sie neu war,
`shell_hist_save`: Eine Einmal-Shell (`s.once`, die Exec-Anfrage von
SSH) schreibt nichts; sonst werden die Zeile und ein Zeilenvorschub an
die Größe der Datei angehängt (`fs_write` am Ende legt die Datei an;
eine neue bekommt den Modus `SHELL_HIST_MODE` 0o60), und sobald
`hist_lines` das Doppelte von `SHELL_HIST_MAX` erreicht hat, wird die
Datei aus dem Ring neu geschrieben, sodass sie mindestens die letzten
200 Zeilen hält, ohne je Befehl neu geschrieben zu werden. Sitzungen
eines Nutzers teilen die Datei, nicht den Ring; die Zeilen einer
anderen Sitzung erscheinen bei der nächsten Anmeldung.

`history` listet den Ring, von 1 an nummeriert, die älteste zuerst,
rechtsbündig auf drei Stellen; `history clear` leert den Ring und kürzt
die Datei auf 0; alles andere ist `usage: history [clear]`.
`shell_logout` leert den Ring und beide Felder, wie es den Ring schon
vorher leerte.

## Die Zwischenablage

### Auswählen in einem Shell-Fenster

Ein Druck im Körper eines Shell-Fensters (`desk_hit` gibt
`DESK_HIT_BODY`, die Art `DESK_KIND_SHELL`) hebt das Fenster wie bisher
und beginnt nun `DESKTOP_DRAG_SELECT` (`desk_select_begin`): Eine alte
Auswahl endet und wird neu gezeichnet, die Ankerzelle kommt von
`term_cell_at(t, ptr_x, ptr_y)`, der Zeiger auf das Raster begrenzt.
Solange die Taste unten ist, ruft `desk_buttons_update`
`desk_select_update`: Die Zelle unter dem Zeiger und der Anker werden
die Auswahl (`term_select`, in beliebiger Reihenfolge), und das Fenster
wird geflusht, wenn sie sich änderte. Das Loslassen (`desk_select_end`)
beendet den Zug und stellt mit einer Auswahl `DESK_DO_COPY` mit dem
Fenster und seiner Generation ein. Drücken und Loslassen auf einer
Zelle wählt nichts und kopiert nichts.

Das Terminal hält die Auswahl als zwei Zellenindizes der Ansicht,
`sel_a <= sel_b`, `TERM_NO_CELL` für keine, und was der Bildschirm
davon zeigt in `sel_drawn_a`/`sel_drawn_b`. `term_flush` und
`term_changed_rect` behandeln eine Zelle als invertiert, wenn sie der
Cursor oder gewählt ist, und als vorher invertiert, wenn sie der Cursor
war oder in der gezeichneten Auswahl lag, sodass nur Zellen gezeichnet
werden, deren Zustand sich änderte; ein Flush ohne `force` oder ein
erzwungener, dessen Clip das ganze Raster deckt, merkt die Auswahl als
gezeichnet. Gewählte Zellen werden wie der Cursor gezeichnet, der
Hintergrund in der Textfarbe und die Glyphe in der Hintergrundfarbe.
Neue Ausgabe (`term_write` mit Bytes), ein Wechsel der Ansicht
(`term_scroll_view`), eine Größenänderung und `term_invalidate` beenden
oder vergessen die Auswahl; eine Taste für die Shell (`desk_key_shell`)
beendet sie und holt die Ansicht zurück, wie bisher die Ansicht allein.

`term_sel_text` schreibt die Auswahl als UTF-8 in einen Puffer: die
Zeilen von der Zeile der ersten bis zur Zeile der letzten Zelle, die
erste ab ihrer Spalte und die letzte bis zu ihrer Spalte, die anderen
ganz, jede ohne ihre Leerzeichen am Ende und mit einem Zeilenvorschub
zwischen den Zeilen; das Latin-1-Byte einer Zelle wird ein oder zwei
UTF-8-Bytes (`utf8_put`), und der Text endet, wo der Puffer überliefe.

### Der erste Kern

`desk_act` führt `DESK_DO_COPY` mit `desk_copy(i, gen)` aus: In der
Domäne prüft `desk_sel_take` Fenster, Generation und Art und schreibt
den Text nach `desk_clip` (4 KiB), außerhalb macht ihn `proc_clip_put`
zur Zwischenablage des Kernels. `proc_clip_put` ruft nun nach jeder
Änderung `proc_clip_hook`, einen Haken `in any`, den `remote_init` auf
`remote_clip_set` zeigen lässt; `proc_clip_set` ist dasselbe ohne den
Haken, für ein Einfügen, das von einem Viewer kam und nicht
zurückgeschickt werden soll. Das `sys_clip_put` der Programme geht
ebenfalls durch `proc_clip_put`, also erreicht, was der Editor kopiert,
den Browser.

`desk_remote_paste(p, n)` ist das Einfügen des Viewers: `proc_clip_set`,
dann in der Domäne `desktop_paste`: Ein Shell-Fenster oben bekommt
`desk_paste`, das die Zwischenablage über `DESK_DO_PASTE` tippt, wie es
Umschalt+Einfg tat; ein Programmfenster oben bekommt die sechs Bytes
von Umschalt+Einfg, `ESC [ 2 ; 2 ~`, als Tastenereignisse und liest die
Zwischenablage selbst, wie Editor, Files und Rechner es tun; ein Dialog
bekommt nichts.

### Das Viewer-Protokoll

`REMOTE_MSG_PASTE` 0x16 trägt UTF-8-Text vom Client, bis zu
`REMOTE_CLIP_CAP` 4096 Bytes (längerer wird gekürzt), nur nach der
Anmeldung behandelt wie Tasten. `REMOTE_MSG_CLIP` 0x17 trägt die
Zwischenablage zum Client: `remote_clip_set` hält den Text hinter dem
Nachrichtenbyte in `remote_clip_msg` und zählt die Änderung in
`remote_clip_gen`; jeder Viewer trägt `clip_sent`, die Änderung, die er
hat, beim Anhängen auf die aktuelle gesetzt, sodass eine Anmeldung die
Zwischenablage des Browsers nicht mit früher Kopiertem überschreibt;
`remote_serve` schickt die Nachricht nach den Kacheln, wann immer der
Viewer zurückliegt und sie passt. Der native Viewer parst sie als
`Message::Other` und ignoriert sie.

### Die Seite

Die Seite lauscht angemeldet auf das `paste`-Ereignis des Dokuments,
nimmt den Text, macht aus `\r\n` und `\r` ein `\n`, kodiert ihn als
UTF-8, kürzt ihn an einer Zeichengrenze auf 4096 Bytes und schickt eine
`PASTE`-Nachricht; Strg+V erreicht den Kernel nicht mehr als Taste,
damit der Browser dieses Ereignis auslöst. Eine `CLIP`-Nachricht wird
zu `clipText`; `navigator.clipboard.writeText` schreibt ihn, wo die
Seite ein sicherer Kontext ist (HTTPS) und der Browser es erlaubt, und
die Leiste zeigt kurz `copied`; sonst zeigt die Leiste einen Knopf
`copy`, der beim Klick (eine Geste, die der Browser annimmt) über
`execCommand("copy")` oder die Clipboard-API kopiert und dann
verschwindet.

## Tests

- `kernel/virt/tests/vmargs_test.tmxl`: der Parser, seine Fehler, das
  Mischen und die zurückgeschriebenen Worte.
- `kernel/tests/shell_test.tmxl`: 260 und 261 (die Vorgaben aus der
  Datei, `vm default`), 262 (die Verlaufsdatei: Laden, Anhängen, Leere
  und Wiederholungen, der Modus, `history`, `history clear`, das
  Neuschreiben bei 400 Zeilen, die Einmal-Shell); der Test schaltet
  `shell_hist_persist` sonst aus, da seine Listen Dateien zählen.
- `kernel/tests/desktop_test.tmxl` 62: die Auswahl, ihre Pixel, die
  Kopieranfrage, Tasten und Ausgabe, die sie beenden, `desktop_paste`
  für ein Shell- und ein Programmfenster.
- `kernel/tests/deskcore_test.tmxl` 9: Ein Zug über die Einträge des
  Viewers kopiert in Zwischenablage und Haken, ein Einfügen tippt ohne
  den Haken ins Shell-Fenster.
- `kernel/net/tests/remote_test.tmxl` 3 und 4b: `PASTE` vor und nach
  der Anmeldung, `CLIP` einmal je Änderung, eine Änderung über
  `proc_clip_put`.
- `scripts/desktop-test.ps1`: Ein Zug über den Prompt kommt als
  `CLIP`-Nachricht `tamxos` zurück, eine `PASTE`-Nachricht tippt einen
  Befehl.
- `scripts/guest-test.ps1`: `vm default linux 512` vor dem Start, der
  Speicher des Gasts aus der Datei, `vm default linux none` am Ende.
