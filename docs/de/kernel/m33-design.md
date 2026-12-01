*Deutsche Fassung von [docs/kernel/m33-design.md](../../kernel/m33-design.md); das englische Original ist maßgeblich.*

# M33 – Startbildschirm, Logo und Login

Design des Startbildschirms von Roadmap 2 (ADR 0048): das Logo, der
Bildschirm, der steht, solange niemand angemeldet ist, und die Dialoge
für Login und ersten Start darauf.

## Das Logo

`DESK_LOGO` ist der String `TamXOs`; `desk_draw_big_glyph` zeichnet jede
Glyphe der 8×8-Schrift des Kernels mit `DESK_LOGO_SCALE` = 4, jedes
Schriftpixel als 4×4-Block, über das beschnittene `draw_fill`. Die
Glyphe an `DESK_LOGO_ACCENT_AT` = 3, das X, nimmt die Akzentfarbe, die
anderen das Weiß des Terminals. Das Logo ist 192×32 Pixel groß, waagerecht
zentriert bei `desk_logo_x()`, seine Oberkante bei `desk_logo_y()` auf
einem Drittel der Fläche unter der Leiste.

`docs/assets/logo.svg` hält dieselben Pixel als SVG-Pfade (weiß und
orange), aus den Glyphen-Bytes der Schrift erzeugt; die README zeigt es,
und `clients/web/index.html` trägt es inline über dem Anmeldeformular.

## Der Startbildschirm

`desk_draw_start(clip)` zeichnet in einen Ausschnitt das Logo, den
Versionstext (den Teil von `DESKTOP_VERSION` nach dem Namen) 12 Pixel
darunter zentriert, die Adresse 24 Pixel über dem unteren Rand
zentriert, und den Login-Dialog, wenn `desk_login_step` nicht
`DESK_LOGIN_OFF` ist. `desk_paint_rect` ruft es nach dem Hintergrund,
solange `desktop_user` `USERS_NONE` ist, sodass der Startbildschirm an
jedem Neuzeichnen teilnimmt wie das Symbol mit einer Sitzung;
`desktop_init` malt die ganze Fläche einmal, und `desk_session_start`
und `desk_session_stop` zeichnen sie neu, wenn der Startbildschirm dem
Desktop weicht oder zurückkommt.

## Der Login-Dialog

Die Konsole behält ihren Zustandsautomaten (`console_line`: idle, name,
password, message, new, retype, layout) und ihre Puffer. `console_show`
setzt die Zeile der Statusleiste wie bisher zusammen und reicht sie an
`console_field`, dann ruft es `console_login_show(console_line, name,
name_len, password_len, layout, message)` mit dem Hinweis oder der
Zwei-Sekunden-Meldung als `message`; ist die Konsole nicht gesperrt,
ruft es stattdessen `console_login_off`.

`desktop_login` füllt `desk_login`, einen `Dialog`, aus dem Schritt:

- idle, name, password und message: die Felder `user` und `password`
  (das Geheimnis als Sternchen, höchstens 16), das aktive nach dem
  Schritt, die Zeile `keyboard us  (Tab switches)` und der Hinweis oder
  die Meldung als Textzeile.
- layout (der erste Start): der Titel `first start`, ein Text, das Feld
  `keyboard` mit dem Getippten und ein Text, dass Enter die aktuelle
  Belegung behält.
- new und retype: der Titel `first start`, das Feld `password` und beim
  Wiederholen ein zweites Feld `retype`, mit Sternchen.

Der Dialog sitzt zentriert unter dem Logo; `desktop_login` zeichnet die
Vereinigung seines alten und neuen Rechtecks neu, und nur, solange keine
Sitzung läuft. `desktop_status_field` zeichnet ein leeres Feld, solange
keine Sitzung läuft, damit die Leiste den Dialog nicht wiederholt; mit
einer Sitzung arbeitet das Feld wie bisher, und `desktop_login`
zeichnet nichts, da ein Dialog über dem laufenden Desktop von den
Fenstern übermalt würde und die Klicks der Betrachter blockierte.

`dialog.tmxl` bekam die Zeilenart `DLG_ROW_FIELD` (`dialog_add_field`
mit Beschriftung, Wert, ob er verborgen ist und ob er das aktive Feld
ist): gezeichnet als Beschriftung, ein Kasten mit dem Wert und ein
oranger Cursorblock dahinter im aktiven Feld; `dialog_hit` überspringt
Feldzeilen.

## Die Tastaturbelegung

Die Zeile `keyboard` nennt `keymap_current()`. Tab im Namens- oder
Passwortfeld ruft `console_toggle_layout`, das `keymap_layout` zwischen
`us` und `de` umschaltet, ohne es zu speichern, und den Dialog neu
zeigt; ein Klick auf die Zeile erreicht dieselbe Prozedur über den
Desktop-Hook `desktop_layout_toggle`, den `console_init` setzt. Die
gespeicherte Vorgabe von `keymap` bleibt unberührt; das Layout-Feld des
ersten Starts speichert seine Wahl wie bisher.

## Tests

- `kernel/tests/desktop_test.tmxl`: die Pixel des Logos nach dem Start,
  der Dialog für jeden Schritt mit Feldern, Cursor und Sternchen, der
  Layout-Hook aus einem Klick, der Startbildschirm, der mit einem
  Beitritt geht und mit dem Verlassen zurückkommt, und nichts von
  `desktop_login` gezeichnet, solange eine Sitzung läuft.
- `kernel/tests/console_test.tmxl`: Der Login-Hook sieht jeden Schritt
  mit Namen, Länge des Geheimnisses und Hinweis, und Tab wechselt die
  Belegung, ohne sie zu speichern.
- `scripts/console-test.ps1` und `scripts/stick-test.ps1` melden sich an
  und setzen das erste Passwort über den Dialog mit den Tasten, die sie
  bisher tippten.

## Offene Punkte

- Browser und nativer Viewer melden sich über ihre eigenen Formulare an;
  ein lokaler Login-Dialog über einer laufenden fernen Sitzung wird nicht
  gezeigt.
- Der Startbildschirm ist 1024×768 wie der Desktop; ein größerer
  Bildschirm behält das Logo bei 192×32.

## Hinweise aus späteren Runden

- Ein neuer Name ändert den String `DESK_LOGO` und die Pixel von
  `docs/assets/logo.svg` (und die eingebettete Kopie in
  `clients/web/index.html`) zusammen.
- Seit M46 wechselt Tab zwischen Name und Passwort und schaltet das
  Layout nicht mehr um; ein Klick auf die Zeile `keyboard` ruft weiterhin
  `console_toggle_layout`.
