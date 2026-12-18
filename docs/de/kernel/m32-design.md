*Deutsche Fassung von [docs/kernel/m32-design.md](../../kernel/m32-design.md); das englische Original ist maßgeblich.*

# M32 – Fenster

Design der Fensterschicht von Roadmap 2 (ADR 0047): Fenster mit den
üblichen Knöpfen in Tiefenreihenfolge, das Terminal als Komponente,
Dialoge, der Desktop mit seinem Symbol und dem Ausschaltmenü, und die
Tastenkombinationen, die die Konsole unterhalb der Byte-Ebene erkennt.

## Die Teile

- `kernel/draw.tmxl`: `Rect` mit `rect_clip`, `rect_union`,
  `rect_contains` und `rect_overlaps` sowie `draw_fill`, `draw_glyph`,
  `draw_bytes`, `draw_text`, die auf ein Rechteck beschnitten zeichnen.
  Eine Glyphe ganz innerhalb des Ausschnitts nimmt `fb_char`; eine an
  seinem Rand geht Pixel für Pixel durch die Schrifttabelle.
- `kernel/term.tmxl`: der Record `Term` (Raster, Schatten, Cursor,
  Escape-Parser, Verlaufsring und Ansicht) und die `term_*`-Prozeduren
  aus M4 und M31 mit dem Terminal als erstem Argument. `term_flush(t,
  clip, force)` zeichnet die geänderten Zellen, oder mit `force` jede
  Zelle, die den Ausschnitt berührt; `term_changed_rect` sagt, wo der
  nächste Flush zeichnen würde; `term_invalidate` vergisst den Bildschirm
  nach einem Verschieben.
- `kernel/dialog.tmxl`: der Record `Dialog` mit bis zu acht Zeilen aus
  Text oder Knöpfen, die Auswahl, die Pfeile und Tab bewegen,
  `dialog_draw` für die Zeilen, `dialog_key`, `dialog_seq` und
  `dialog_hit`.
- `kernel/desktop.tmxl`: die Fenster, die Statusleiste, der Zeiger, die
  Sitzung und die Eingabe.

## Fenster

`Window` hält `used`, `kind` (`DESK_KIND_SHELL` oder `DESK_KIND_DIALOG`),
`min`, `max`, das äußere Rechteck `x`, `y`, `w`, `h`, das Raster `cols`
und `rows`, die gewünschte Geometrie des nächsten Neuzeichnens, die
Geometrie vor einem Maximieren, den Titel und für ein Shell-Fenster
`term`, `shell` und die von der Shell zurückgehaltene Escape-Sequenz
(`key_seq`, `key_n`, `key_at`); ein Dialogfenster hält `dialog`.
`desk_wins` hat acht davon, `desk_order` die gezeigten von unten nach
oben, `desk_count` ihre Zahl. `desk_top()` ist das Fenster mit dem Fokus
und der Tastatur; minimierte Fenster stehen nicht in der Reihenfolge.

Der Ausgabe-Hook eines Shell-Fensters ist eine von `desk_write_0` bis
`desk_write_7`, da eine Shell nur eine Prozedur ohne eigene Argumente
kennt; `desk_write(i, …)` füttert das Terminal und zeichnet.

Geometrie: Das erste Shell-Fenster öffnet sich bei (16, 32) mit dem
Standardraster des Bildschirms (höchstens 80×24), jedes weitere 24 Pixel
weiter rechts und unten, solange das passt, sonst wieder an der
Standardecke; seit M101 öffnet das erste in der Bildschirmmitte
([m101-design.md](m101-design.md)). Der Rahmen ist wie in M4 (Rand, 12 px Titelleiste, 6 px
untere Leiste mit dem orangen Griff), die Titelleiste endet jetzt mit
drei 10 px breiten Knöpfen: minimieren, maximieren und schließen. Die
Titelleiste des fokussierten Fensters ist `0x2A3A55` mit orangem Text,
die der anderen `0x1F2A3F` mit grauem Text.

## Zeichnen

Zwei Wege halten die Tiefenreihenfolge ohne einen Overlay-Puffer ein:

- Das oberste Fenster zeichnet seine geänderten Zellen direkt auf den
  Bildschirm (`desk_flush_win` mit `term_flush(t, screen, false)`), wie
  bisher.
- Alles andere ist ein Schadensrechteck: `desk_paint_rect(r)` beschneidet
  r auf den Bildschirm, hebt den Zeiger an, wenn er darin liegt, füllt
  den Hintergrund unter der Leiste, zeichnet das Symbol, dann jedes
  Fenster, das in r hineinreicht, in Tiefenreihenfolge (Rahmen, dann
  `term_flush` mit `force`, oder die Zeilen des Dialogs), alles auf r
  beschnitten, und die Statusleiste, wenn r sie berührt. Ein Fenster
  unter dem obersten mit neuer Ausgabe zeichnet `term_changed_rect`
  seines Terminals neu; ein Verschieben oder eine Größenänderung die
  Vereinigung des alten und des neuen Rechtecks; ein Nach-vorn-Holen das
  Rechteck des geholten Fensters und die Titelleiste des alten obersten;
  ein Schließen oder Minimieren das frei gewordene Rechteck und die
  Titelleiste des neuen obersten.

Der Zeiger bleibt wie in M4: verborgen, solange unter ihm gezeichnet
wird, danach mit seinem gesicherten Untergrund wieder gezeigt. Das
Boot-Log-Overlay verbirgt den Desktop wie bisher; `desktop_repaint`
zeichnet die Leiste und dann die ganze Fläche darunter über
`desk_paint_rect`.

## Klicks und Ziehen

`desk_press` läuft beim Drücken der linken Taste. Ein Dialog oben nimmt
jeden Klick allein: Seine Titelleiste beginnt ein Verschieben, ein Klick
auf eine aktive Knopfzeile wählt sie, alles andere bewirkt nichts.
Sonst kommt das oberste Fenster unter dem Zeiger (`desk_win_at`) nach
vorn (`desk_raise`), und der Treffer entscheidet: Ein Titelknopf
minimiert, maximiert oder schließt, der Rest der Titelleiste beginnt
ein Verschieben, die untere Leiste eines Terminalfensters eine
Größenänderung, der Körper nichts weiter. Ein Klick auf die Leiste
trifft den Ausschaltknopf oder einen der Knöpfe minimierter Fenster;
ein Klick auf den Desktop wählt das Symbol, ein zweiter binnen 40 Ticks
öffnet ein Shell-Fenster.

Ziehen funktioniert wie in M4 mit dem gezogenen Fenster in
`desk_drag_win`: Die gewünschte Geometrie folgt dem Zeiger mit den
Grenzen, `desk_apply` zeichnet höchstens alle vier Ticks, das Loslassen
zeichnet und loggt `desktop: window at X,Y size CxR`. Maximieren füllt
den Bildschirm unter der Leiste und merkt sich die Geometrie davor; eine
Größenänderung von Hand beendet den maximierten Zustand.

## Die Statusleiste

Von links nach rechts: Version, das Feld der Konsole, Uptime und Uhr in
der Mitte, die Knöpfe der minimierten Fenster (bis zu vier, je mit dem
Titel des Fensters, zwischen Uhr und Adresse), die Adresse und der
Ausschaltknopf am rechten Ende. Ein Klick auf den Knopf eines
minimierten Fensters holt es nach oben zurück; der Ausschaltknopf öffnet
das Ausschaltmenü.

## Dialoge

`desk_open_dialog(purpose)` füllt einen `Dialog`, macht dafür ein Fenster
der Art `DESK_KIND_DIALOG`, mittig unter der Leiste, und legt es nach
oben. Das Ausschaltmenü (`DESK_DLG_POWER`) hat die Knöpfe abmelden, neu
starten, herunterfahren und abbrechen; neu starten und herunterfahren
sind nur für Admins aktiv (`desktop_user_admin`). Neu starten und
Herunterfahren öffnen einen zweiten Dialog, der noch einmal fragt; sein
Neustart oder Herunterfahren loggt `kernel: reboot requested by <user>`
oder `kernel: power off requested by <user>` und ruft
`power_request_reboot` oder `power_request_off` mit einer halben
Sekunde, wie die Befehle der Shell. Abmelden ruft
`desktop_end_session`.

Tasten für einen Dialog: Hoch, Runter, Links, Rechts und Tab wechseln
zwischen den aktiven Knöpfen, Enter wählt, Esc bricht ab; die Maus wählt
mit einem Klick auf einen Knopf.

## Tasten und Kombinationen

`desktop_key` nimmt Bytes für das oberste Fenster. Ein einfaches Byte
geht sofort an den Dialog oder die Shell; eine Escape-Sequenz wird in
`key_seq` des Fensters bis zu ihrem letzten Byte gehalten: `ESC[20;7~`
öffnet die Notshell, ein Dialog nimmt die Pfeile, ein Shell-Fenster die
Blättertasten aus M31, und der Rest geht in Reihenfolge an die Shell.
Eine länger als 20 Ticks gehaltene Sequenz gibt `desktop_tick` frei,
sodass ein einzelnes Esc einen Dialog oder die Shell erreicht. Ohne
Fenster öffnet Enter eine Shell. `exit` in einer Shell schließt ihr
Fenster; `logout` beendet die Sitzung.

Die Konsole erkennt die Kombinationen an den Scan-Codes: `console_scan`
fragt `console_chord_of` für eine gedrückte einfache Taste, solange Alt
(nicht AltGr) gehalten ist: Tab ergibt `DESK_CHORD_NEXT`, F4
`DESK_CHORD_CLOSE`, und mit Strg dazu F9 `DESK_CHORD_EMERGENCY`; die
Belegung liefert für diese Tasten mit gehaltenem Alt keine Bytes, und
die Kombination geht über `console_chord_out` an `desktop_chord`,
solange die Konsole angemeldet und das Boot-Log nicht zu sehen ist.
`desktop_chord`: NEXT holt das unterste Fenster nach vorn (ein Umlauf
durch die Fenster, nicht solange ein Dialog oben liegt), CLOSE schließt
das oberste Fenster, EMERGENCY öffnet eine Shell über allem. Der Browser
schickt Strg+Alt+F9 als die Bytes oben aus seinem `keydown`; der native
Viewer aus `WM_SYSKEYDOWN` mit `GetKeyState` für Strg und Alt.

## Die Sitzung

`desk_session_start` merkt sich den Nutzer und zeichnet das Symbol; kein
Fenster öffnet sich. `desk_session_stop` schließt jedes Fenster (die
Shells abgemeldet), leert die Reihenfolge und zeichnet den Desktop neu.
`desktop_join`, `desktop_leave` und `desktop_end_session` arbeiten wie
bisher.

## Tests

- `kernel/tests/desktop_test.tmxl`: die Gruppen aus M4 und M31 am ersten
  Fenster (Enter nach dem Beitritt) und die neuen: das zweite Fenster
  versetzt und gedimmt, ein Klick und Alt+Tab, die den Fokus bewegen,
  Ausgabe des unteren Fensters nur dort gezeichnet, wo es zu sehen ist,
  Alt+F4 und der Schließen-Knopf, minimierte Knöpfe in der Leiste und
  Maximieren auf dem 640-px-Bildschirm, ein modaler Dialog mit Esc über
  den Timeout, das Ausschaltmenü für einen Nutzer und für einen Admin
  mit der Bestätigung, und die Notshell über einem Dialog.
- `kernel/tests/console_test.tmxl`: die drei Kombinationen als Scan-Codes
  mit gehaltenen Modifikatoren, ein einfaches Tab als Byte und keine
  Kombinationen, solange gesperrt.
- `scripts/console-test.ps1` und `scripts/desktop-test.ps1` drücken nach
  der Anmeldung Enter und ziehen das erste Fenster wie bisher;
  `scripts/native-test.ps1` sieht die Kacheln des leeren Desktops.

## Offene Punkte

- Programme (M34) brauchen ein Fenster eigener Art mit einem
  Pixelpuffer; das Schadens-Neuzeichnen zeichnet es wie ein Terminal.
- Alt+Tab und Alt+F4 sind aus Browser und nativem Viewer nicht
  erreichbar, da der Host sie nimmt; dort dient die Maus.
- Fenster lassen sich nicht an ihrem linken oder oberen Rand in der
  Größe ändern.

## Hinweise aus späteren Runden

- Regel: Nie ein Fenster über eines zeichnen, das darüber liegt. Nur das
  oberste Fenster zeichnet seine Zellen direkt; alles andere geht in der
  Tiefenordnung durch `desk_paint_rect`.
- Seit M53d laufen `desktop_mouse` und `desktop_tick` in der Domain
  `desk` (siehe den M53d-Entwurf).
