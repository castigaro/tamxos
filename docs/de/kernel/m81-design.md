# M81 – Verknüpfungen wie auf anderen Desktops (1.1.0)

Die Verknüpfungen des Desktops werden, was andere Desktops haben: ein
Bild statt des ersten Buchstabens, angelegt, geändert und gelöscht mit
der rechten Maustaste, jedes Symbol in eine Zelle eines Rasters gezogen
und dort behalten, bis zu 32 Verknüpfungen. Die Entscheidung ist ADR
0113; das Handbuch ist [desktop.md](../guide/desktop.md#fenster) und
[shell.md](../guide/shell.md) für `shortcut`. Die Verknüpfungen von
M65b ([m65b-design.md](m65b-design.md)) bleiben die Grundlage.

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/ppm.tmxl` | `ppm_parse`: ein PPM, `P6` oder `P3`, Werte bis 255, Kommentare im Kopf, von höchstens einer gegebenen Größe in Pixel `0xRRGGBB` |
| `kernel/shortcuts.tmxl` | die Datei der Verknüpfungen für Shell und Desktop gleichermaßen: `sc_split`, `sc_rewrite`, `sc_icon_check`, `sc_store`, `sc_delete`, die Lagedatei `sc_layout_edit`; `SC_MAX` 32, `SC_FILE` 32 KiB |
| `kernel/deskshort.tmxl` | das Raster (`desk_layout_ensure`, Pins), das Ziehen eines Symbols, das Menü der rechten Taste, das Formular, die Frage vor dem Löschen, der Tastaturfokus des Desktops |
| `kernel/desktop.tmxl` | die Haken: `desk_icon_x`/`y` aus dem Raster, `desk_draw_icon_at`, die rechte Taste in `desk_buttons_update`, Tasten, Klicks und Zeichnen des Formulars, Entf in `desk_key_desktop`; die Statiken der Verknüpfungen für 32 |
| `kernel/deskcore.tmxl` | die Aufträge auf dem ersten Kern: `desk_shortcuts_load` liest `~/.shortcuts`, `~/.desktop` und die Bilder, `desk_sc_save`, `desk_sc_delete`, `desk_layout_save` |
| `kernel/shell.tmxl` | `shortcut icon <Name> [<Datei>]` |

## Bilder

- Eine Zeile von `~/.shortcuts` nimmt nach einem weiteren Tabulator einen
  dritten Teil, den Pfad des Bildes ab der Wurzel (`sc_split`).
  `shortcut icon` schreibt ihn an ihrer Stelle in die Zeile
  (`sc_rewrite` mit `keep`), nachdem `sc_icon_check` die Datei als Bild
  von bis zu 30 × 30 Pixeln und 16 KiB gelesen hat; ohne Datei fällt
  der Teil weg.
- `desk_shortcuts_set` hält den Pfad jeder Verknüpfung
  (`desk_shortcut_pic_path`). `desk_shortcuts_load` liest danach jedes
  Bild mit den Rechten des Nutzers (`desk_icon_buf` in `fs`), dekodiert
  es und reicht die Pixel an `desk_shortcut_icon_set`, das sie hält
  (`desk_shortcut_pic`, je 30 × 30) und das Symbol neu zeichnet;
  `desk_draw_shortcut` zeichnet sie in die Mitte des Kastens, sonst den
  Buchstaben. Ein Bild, das sich nicht lesen lässt, lässt den
  Buchstaben stehen.
- Die Upload-Skripte kopieren die `*.ppm` eines Programms mit seinen
  `*.tmxl`; `.gitattributes` hält sie binär.

## Das Raster

- Jedes Symbol steht in einer Zelle des Rasters, `Zeile << 16 | Spalte`,
  die Zellen `DESK_ICON_STEP` nebeneinander und `DESK_ICON_ROW`
  untereinander ab `DESK_ICON_X`, `DESK_ICON_Y`. Ein Pin ist die Zelle,
  in die der Nutzer ein Symbol gesetzt hat, plus eins, sodass 0 keiner
  ist: `desk_fixed_pin` für die festen Symbole (Shell bis Uhr und der
  Platz von Installer oder Gästen), `desk_short_pin` für die
  Verknüpfungen.
- `desk_layout_ensure` setzt die Symbole, wenn sich der Bildschirm, die
  Menge der Symbole oder ein Pin geändert hat: zuerst jedes gepinnte
  Symbol, dessen Zelle auf den Bildschirm passt und frei ist, dann den
  Rest Reihe für Reihe in die freien Zellen, wie die Symbole standen,
  bevor sie sich bewegen ließen. `desk_icon_x` und `desk_icon_y` lesen
  die Zelle, sodass Treffer, Zeichnen, Tab und Pfeile ihr folgen.
- `~/.desktop` hält die Plätze, eine Zeile je Symbol: seine Spalte,
  seine Zeile, `f` und das Wort des festen Symbols (`shell`, `files`,
  `edit`, `view`, `calc`, `clock`, `extra`) oder `s` und den Namen der
  Verknüpfung (`desk_layout_text`, `desk_layout_set`). Eine Zeile, die
  nichts Gezeigtes nennt, wird übergangen; ein Bildschirm, zu klein für
  eine Zelle, setzt das Symbol neu, ohne die Datei zu ändern.

## Ziehen

- Ein Druck auf ein Symbol macht ein Ziehen bereit
  (`desk_icon_drag_arm`, `DESKTOP_DRAG_ICON`); nach fünf Pixeln Weg
  folgt das Symbol dem Zeiger als Geist, auf dem Bildschirm gehalten
  (`desk_icon_drag_update`), und ein Doppelklick zählt nicht mehr.
- Das Loslassen legt es in die nächste Zelle des Geists
  (`desk_icon_drop`): Jedes Symbol wird dort gepinnt, wo es steht, eines,
  das schon in jener Zelle steht, nimmt die alte des gezogenen, und
  `DESK_DO_LAYOUT` lässt den ersten Kern `~/.desktop` schreiben
  (`desk_layout_save`).

## Menü, Formular und Frage

- Die rechte Taste (`DESKTOP_BUTTON_RIGHT`) auf dem Desktop, nicht auf
  einem Fenster, der Leiste oder einem Dialog, öffnet `DESK_DLG_MENU` am
  Zeiger (`desk_place`): `new shortcut...` auf freier Fläche, `open`
  auf einem Symbol und `edit...` und `delete` auf einer Verknüpfung. Ein
  Klick neben das Menü schließt es.
- Das Formular, `DESK_DLG_FORM`, ist ein Dialogfenster, das der Desktop
  selbst zeichnet (`desk_form_draw`), da die Felder des Dialogs 16 Bytes
  fassen und das Layout von `Window` nur an seinem Ende wachsen darf:
  drei Felder zu 36 Zellen, die das Ende ihres Textes zeigen, ein
  Hinweis, `OK` und `cancel`. Tab, Shift+Tab und die Pfeile bewegen den
  Fokus, Enter geht weiter und speichert im Bildfeld oder auf `OK`, die
  Rücktaste nimmt das letzte Zeichen, Esc schließt.
- `desk_form_save` prüft den Namen (`sc_name_ok`, kein Leerzeichen an
  einem Ende) und den Befehl und stellt dann `DESK_DO_SC_SAVE` ein; das
  Formular wartet (`desk_form_busy`). Der erste Kern nimmt die Felder
  (`desk_form_field`) und speichert sie mit den Rechten des Nutzers über
  `sc_store`: Ein neuer Name muss frei sein, das Bild wird ab dem Home
  aufgelöst und geprüft, eine neue Verknüpfung kommt zuletzt und ihre
  Zelle nach `~/.desktop`, eine geänderte behält ihre Zeile unter dem
  alten Namen und nimmt ihren Platz mit. `desk_form_done` schließt das
  Formular oder zeigt, warum nicht: Name vergeben, kein solches Bild,
  kein PPM bis 30 × 30, schon 32, nicht geschrieben.
- Die Frage, `DESK_DLG_DELETE`, nennt die Verknüpfung und hat `cancel`
  gewählt; `delete` stellt `DESK_DO_SC_DELETE` ein, und der erste Kern
  entfernt Zeile und Platz (`sc_delete`).

## Die Tastatur

- Ein Klick auf ein Symbol gibt dem Desktop die Tastatur
  (`desk_kbd_desktop`), während ein Fenster offen ist, und das oberste
  Fenster zeigt eine matte Titelleiste; ein Klick auf ein Fenster, ein
  neues Fenster oder ein einzelnes Esc gibt sie zurück. Enter öffnet das
  gewählte Symbol.
- `desk_key_desktop` behält die Zahl einer Escape-Folge (`desk_kparam`),
  sodass `ESC [ 3 ~`, Entf, fragt, bevor die gewählte Verknüpfung geht
  (`desk_delete_key`).

## Tests

- `kernel/tests/shell_test.tmxl` 263: `shortcut icon` gibt und nimmt ein
  Bild an der Stelle der Zeile und weist eine fehlende Datei, eine zu
  große und eine fehlende Verknüpfung ab; 32 Verknüpfungen und nicht
  mehr; `sc_store` legt eine Verknüpfung mit Bild und Zelle an, weist
  einen vergebenen Namen und ein fehlendes oder schlechtes Bild ab,
  benennt eine in ihrer Zeile und an ihrem Platz um, und `sc_delete`
  nimmt beides.
- `kernel/tests/desktop_test.tmxl` 63e: der Pfad aus dem dritten Teil,
  die Pixel statt des Buchstabens, `ppm_parse` auf guten und schlechten
  Dateien; 67: das Menü am Zeiger auf freier Fläche und auf Symbolen und
  sein Schließen, Tippen, Hinweise, Speichern und die Antwort des ersten
  Kerns im Formular, Bearbeiten, Entf mit seiner Frage, zwei Züge mit
  einem Tausch und die Plätze als Text und zurück, und der Fokus der
  Tastatur bei offenem Fenster.
- `scripts/desktop-test.ps1`: über einen Viewer die rechte Taste, das
  Formular, ein Zug und Entf, geprüft in `~/.shortcuts` und
  `~/.desktop` des Besitzers.
