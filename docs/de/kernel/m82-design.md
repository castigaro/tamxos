# M82 – Vollbild, eine Zeilenkopie und wo die Sitzung gezeigt wird (1.3.0)

Ein Programmfenster kann den ganzen Bildschirm bedecken, der Desktop
kopiert die Pixel eines Fensters zeilenweise, und ein Programm kann
fragen, wo die Sitzung gezeigt wird, sodass ein Spiel mit F11 im
Vollbild läuft und seinen Ton an das Gerät schickt, auf das der Nutzer
schaut. Die Entscheidung ist ADR 0116; das Benutzerhandbuch sind
[programs.md](../guide/programs.md) und
[desktop.md](../guide/desktop.md#fenster).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/fb.tmxl` | `fb_row`: n Pixel einer Zeile, wie n Aufrufe von `fb_pixel` sie schreiben würden |
| `kernel/desktop.tmxl` | `desk_blit` Zeile für Zeile; `full`, `full_x`, `full_y`, `full_pw`, `full_ph` des Fensters (angehängt); `desk_program_full`, `desk_full_on`, `desktop_program_full`, `desktop_where`; die Maler der Statusleiste setzen unter einem Vollbild aus |
| `kernel/deskcore.tmxl` | `desk_prog_full` und `desk_where` in die Domain `desk` |
| `kernel/proc.tmxl` | `PROC_SYS_FULLSCREEN` 61, `PROC_SYS_PLACE` 62, `PROC_PLACE_LOCAL`, `_VIEWERS`, `_PHONE` |
| `lib/sys.tmxl` | `sys_fullscreen`, `sys_fullscreen_toggle`, `sys_screen_size`, `sys_place`, `SYS_PLACE_*` |

## Die Zeilenkopie

- `fb_row(x, y, px, n)` ist neben `fb_pixel` und `fb_read` die dritte
  Stelle, die `fb_base` berührt (CONTRIBUTING). Sie schneidet den Lauf
  am rechten Rand des Bildschirms ab und schreibt jedes Pixel bei
  Faktor 1 einmal, bei Faktor 2 als Block von vier. Auf der
  Gerätefläche (M69) vergrößert sie das Rechteck des Teilauftrags
  einmal; sonst kopiert sie den Lauf in die RAM-Kopie (M56a) und
  markiert jede Kachel, die er kreuzt, als geändert und erhöht deren
  Generation einmal.
- Die Viewer vergleichen nur Generationen, deshalb ändert ein Schritt je
  Lauf statt je Pixel nichts an dem, was sie sehen.
- `desk_blit` ruft sie für jede Zeile des zugeschnittenen Inhalts eines
  Fensters auf; es ist das einzige Kopieren von Programmpixeln, auch in
  `desk_draw_frame`.
- `fb_rect` füllt ganze Zeilen über sie mit einem Lauf seiner Farbe
  (`fb_run`, neu gefüllt nur, wenn die Farbe wechselt oder die Breite
  wächst), sodass auch der Hintergrund des Desktops, die Leiste und die
  schwarzen Ränder eines Vollbilds zeilenweise gefüllt werden.
- Auf `tamxos-next` überträgt das Fenster von TamX Invaders mit
  1024 × 640 jetzt in 8 bis 9 ms statt 19, das Vollbild mit 1280 × 800
  in 9 ms.

## Vollbild

- `sys_fullscreen(true)` bittet darum, `sys_fullscreen_toggle()` schaltet
  in die andere Richtung, `sys_fullscreen(false)` beendet es; die Antwort
  ist der Zustand des Fensters nach dem Aufruf. Nur ein Fenster mit
  veränderbarer Größe (`sys_resizable`) kann es.
- **An** (`desk_program_full`): Das Fenster kommt nach vorn, vorher aus
  dem Minimieren zurück; seine Ecke und Größe gehen nach `full_x`,
  `full_y`, `full_pw` und `full_ph`, und es bedeckt den Bildschirm ab
  (0, 0) mit dessen Rechteck. Das Programm bekommt `EV_RESIZE` mit der
  Größe des Bildschirms, auf die Fläche seiner Pixel gekürzt, wie beim
  Maximieren, und nimmt sie mit `sys_resize` an
  (`desktop_program_resize` erlaubt dann bis zum ganzen Bildschirm).
  Kleinere Pixel liegen in der Mitte; `desk_draw_frame` füllt den Rest
  schwarz.
- **Aus**: Das Fenster geht mit Rahmen an seine Ecke zurück und bittet
  um seine alte Größe.
- Es endet von selbst, wenn ein anderes Fenster nach vorn kommt
  (`desk_order_push`: Alt+Tab, ein neues Fenster, ein Dialog), wenn das
  Fenster minimiert wird und wenn sich der Bildschirm ändert
  (`desktop_screen_changed`, auch der Handy-Modus).
- Es endet auch, wenn das Fenster schließt, etwa wenn sein Programm im
  Vollbild endet: `desk_close` löscht `full` und zeichnet den Desktop mit
  der Leiste neu. Auch jedes Öffnen eines Fensterplatzes löscht `full`
  (1.19.1). Vorher öffnete das nächste Fenster auf diesem Platz ohne
  Rahmen auf Schwarz, ohne Leiste.
- Solange das vordere Fenster im Vollbild ist (`desk_full_on`), zeichnen
  `desk_draw_status` und die Maler der Teile der Leiste (Adresse,
  Laufzeit, Uhr, Feld, Ein/Aus-Knopf, minimierte Fenster) nichts, und
  `desktop_repaint` malt ab Zeile 0. Beim Verlassen werden die letzten
  Texte von Laufzeit und Uhr geleert, sodass die Leiste ganz
  zurückkommt.
- Die Tasten des Kernels (F12, Strg+Alt+Entf, Alt+Tab, Alt+F4,
  Strg+Alt+F9) werden vor den Rohtasten eines Fensters abgenommen, sodass
  das Vollbild den Nutzer nie einsperrt. F11 gehört dem Programm.
- `sys_screen_size` (der Dienst mit 3) nennt die Größe des Bildschirms,
  auch bevor das Programm ein Fenster hat, sodass ein Programm Pixel für
  ein Bild ohne Balken reservieren kann.

## Wo die Sitzung gezeigt wird

- `sys_place` antwortet `SYS_PLACE_VIEWERS`, solange Viewer die Sitzung
  halten (der Monitor zeigt dann den Anmeldebildschirm, M69), sonst
  `SYS_PLACE_LOCAL`, im Handy-Modus mit `SYS_PLACE_PHONE` dazu (M66);
  0 ohne Sitzung (`desktop_where`).
- Ein Programm schickt seinen Ton danach: an `SYS_AUDIO_VIEWERS`, solange
  die Sitzung den Viewern gehört, an die Lautsprecher, solange sie auf
  dem eigenen Bildschirm der Maschine ist. Die Antwort ändert sich, wenn
  ein Viewer den Desktop übernimmt oder eine Anmeldung am Gerät ihn
  zurückholt, deshalb fragt ein Programm ab und zu neu.

## Tests

- `fb_row_test`: Eine Zeile über `fb_row` hinterlässt dieselben Pixel,
  dieselbe RAM-Kopie, dasselbe Rechteck der Gerätefläche und dieselben
  geänderten Kacheln wie über `fb_pixel`: innen, am Rand gekürzt,
  außerhalb, leer, mit RAM-Kopie, bei Faktor 2 und auf der Gerätefläche;
  ein Rechteck über `fb_rect` dasselbe wie Pixel für Pixel, auch gekürzt
  und in zwei Farben nacheinander.
- `desktop_test` 82: Vollbild an, die erbetene Größe, das Bild in der
  Mitte auf Schwarz, keine Leiste, zurück mit Leiste, und das Ende, wenn
  ein Shell-Fenster nach vorn kommt; seit 1.19.1 auch ein Fenster, das im
  Vollbild schließt, wonach die Leiste zurück ist, und ein im Vollbild
  hinterlassener Platz, der mit Rahmen öffnet; 64 und 65 der Ort im
  Handy-Modus und für Viewer.
- Auf `tamxos-next`: Stufe 1 mit `desktop-test`, `console-test`,
  `files-test`, `edit-test`, `apps-test`, `native-test`, `usb-test`,
  `desk-load-test` und `pass-test`.
