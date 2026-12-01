# M65b – Die Tastatur des Handys und die Verknüpfungen des Nutzers

ADR 0095 legt die Form fest; diese Seite hält die Einzelheiten der
zweiten Hälfte von M65, Version 0.55.0. Die erste Hälfte, 0.54.0, steht
auf `docs/kernel/m65-design.md`.

## Die Teile

| Datei | Was |
| --- | --- |
| `clients/web/index.html` | das verborgene Feld `#keys`, `focusKeys`, `beforeinput`, `compositionend` und `input` darauf, `sendText`, `sendChar`, `sendNamed`, die Tastenleiste `#keybar` mit `KEYBAR` und dem klebenden Strg, der Knopf `keys`, die Touch-Handler, `fit` mit der Höhe der Leiste |
| `kernel/desktop.tmxl` | `DESK_SHORTCUTS_MAX` 32, die Statiken `desk_shortcut_*`, `desk_shortcuts_set`, `desk_shortcut_cmd_at`, `desk_icon_count`, `desk_icons_rect`, `desk_draw_shortcut`, `desk_draw_label`, `DESK_DO_SHORTCUTS`, `DESK_DO_SHORTCUT`; `desk_session_start` fragt nach der Datei |
| `kernel/deskcore.tmxl` | `desk_shortcuts_load`, `desk_shortcut_run`, `desk_shortcuts_changed`, `desk_shell_cmd`, nach `shell_start` getippt |
| `kernel/shell.tmxl` | `shortcut [add <Name> <Befehl> \| rm <Name>]` (`shell_cmd_shortcut`, `shell_quoted_text`; der Code der Datei `sc_*` seit 1.1.0 in `kernel/shortcuts.tmxl`), der Haken `shell_shortcuts_changed` |
| `kernel/main.tmxl`, `kernel/shell.tmxl`, `kernel/desktop.tmxl` | Version 0.55.0 |

## Das Handy

Ein Handy öffnet seine Tastatur nur für ein Element, das Text nimmt;
also hält die Seite eine `textarea` in der linken oberen Ecke des
Bilds, ein Pixel groß, unsichtbar und ein Wächter-Leerzeichen lang.
`focusKeys` setzt sie zurück und gibt ihr den Fokus ohne zu rollen
(`preventScroll`): bei einem Mausdruck auf das Bild, nach der Anmeldung
und nach den Knöpfen `copy` und `keys`, wo der Zeiger fein ist, und
über den Knopf `⌨` der Tastenleiste, wo er grob ist (0.56.1), denn die
Tastatur eines Handys soll nur kommen, wenn sie gewollt ist. Der
Viewport verlangt `interactive-widget=resizes-visual`, sodass die
Tastatur nur den sichtbaren Ausschnitt verkleinert und die Seite ihr
Layout behält; die erste Fassung passte das Bild bei jeder
Größenänderung neu ein und legte das Feld links aus dem Rand, was die
Seite wegrollte, wenn die Tastatur kam. Der Tastenlauscher zog vom
Canvas auf das Dokument und wirkt für Canvas und Feld gleichermaßen
(`event.target`), sodass ein Desktop-Browser arbeitet wie bisher; eine
Taste, die das Handy als `Unidentified` oder mit Code 229 meldet,
bleibt unangetastet, da das Feld sie danach meldet.

Die `beforeinput`-Ereignisse des Felds tragen, was die Tastatur des
Handys tat: `insertText` mit dem Text, `insertLineBreak` oder
`insertParagraph` für Enter, `deleteContentBackward` für die
Rücktaste, `deleteContentForward` für Entf; jedes wird angehalten
(`preventDefault`) und als die Tastenbytes geschickt, die die
Tastenereignisse geben, und das Feld geht auf seinen Wächter zurück,
damit die nächste Rücktaste ein Zeichen zum Löschen hat und gemeldet
wird. Mit einer Wischtastatur gesetzter Text kommt als
`insertCompositionText`, das dem Feld überlassen bleibt, und ganz bei
`compositionend` an. Browser ohne `beforeinput` bedient `input`: Der
Inhalt des Felds hinter dem Wächter wird geschickt, ein leeres Feld
bedeutet Rücktaste. `sendText` schickt jedes Zeichen, wie es der
Tastenhandler täte (`sendChar`: ASCII als ein Byte, Latin-1 als zwei
UTF-8-Bytes, alles andere als sein UTF-8), ein Zeilenende als Enter;
`insertFromPaste` wird hier nicht geschickt, da das `paste`-Ereignis
aus M65 es als eine Nachricht trägt.

Die Tastenleiste `#keybar` hält Esc, Tab, Strg, die Pfeile, Pos1,
Ende, Bild auf, Bild ab, Entf, S-Ins (Umschalt+Einfg, die
Zwischenablage des Kernels) und F1 bis F10, jede schickt über
`sendNamed`, dieselbe Tabelle wie der Tastenhandler; Strg klebt: Der
nächste getippte Buchstabe geht als sein Steuercode (`stickyCtrl`,
`takeSticky`, der Knopf solange orange). Die Knöpfe wirken bei
`pointerdown` mit unterdrücktem Standard, sodass der Fokus im Feld
bleibt und die Tastatur des Handys offen. Die Leiste zeigt sich von
selbst, wenn `(pointer: coarse)` zutrifft, und schaltet mit dem Knopf
`keys` in der Statusleiste; `fit` lässt ihr Platz.

Wo der Zeiger grob ist, beginnt das Bild als ganzer Desktop in
Bildschirmbreite, klein, sodass nichts geschoben werden muss und der
Nutzer mit zwei Fingern hineinzoomt; der `zoom` der Leiste
(`zoomFill`) wechselt stattdessen in eine lesbare Größe: `fit` nimmt
dann das Größere aus dem Maßstab der Breite und dem der Höhe und
mindestens 1, sodass eine Glyphe 8 CSS-Pixel oder mehr hat und die
Seite schiebt. Das `minimum-scale=1` des Viewports hindert den Browser
daran, in diesem Modus die ganze Seite auf die Breite des Bilds zu
schrumpfen, was die Leisten unlesbar machte (das Handy des Nutzers
zeigte es). Die Seite rollt
(`overflow: auto`), nichts ist zentriert, das Bild beginnt links
(`align-items: flex-start`, denn ein zentrierter Überhang läuft links
hinaus, wo nichts rollt), und die Tastenleiste sitzt mit kleineren
Knöpfen darüber (`order: -1`), sodass sie erreichbar bleibt, während
die Tastatur den oberen Teil der Seite zeigt. Berührungen gehören zunächst
dem Browser (`touch-action: pan-x pan-y pinch-zoom`): Ein Finger
schiebt die gezoomte Seite, zwei Finger zoomen, und ein Tippen erreicht
den Desktop über die Mausereignisse, die der Browser dafür erzeugt
(eine Berührung setzt `lastTouch`, damit dieser Druck die Tastatur
nicht öffnet); ein doppeltes Tippen öffnet ein Symbol. Der Knopf `drag`
der Tastenleiste (`setDragMode`, die Canvas-Klasse `drag` mit
`touch-action: none`) macht Berührungen stattdessen zur linken Taste:
`touchstart` schickt die Position mit der Taste unten, `touchmove`
folgt, `touchend` und `touchcancel` lassen los, um ein Fenster zu
bewegen oder Text zu wählen. Die erste Fassung nahm jede Berührung als
Taste und ließ nichts zum Browser durch, sodass das Bild weder zu
schieben noch zu zoomen war.

## Die Verknüpfungen

`~/.shortcuts` hält je Zeile eine Verknüpfung, `<Name>`, ein Tabulator
und `<Befehl>`, für eine mit Bild ein weiterer Tabulator und dessen Pfad
(M81, [m81-design.md](m81-design.md)); in einer Zeile ohne Tabulator, wie 1.0.0 und älter sie
schrieben, ist das erste Wort der Name und der Rest der Befehl. Bis zu
`DESK_SHORTCUTS_MAX` 32, ein Name bis 32 Zeichen (64 Bytes UTF-8 in
`DESK_SHORTCUT_NAME`), ein Befehl bis 256 Bytes.

Der Code der Datei ist seit 1.1.0 `kernel/shortcuts.tmxl`, den die
Shell und der erste Kern des Desktops teilen (M81). Das `shortcut` der
Shell (`shell_cmd_shortcut`, `in thread`) liest die
Datei mit den Rechten des Nutzers nach `sc_buf` und druckt
entweder ihre Zeilen als `<Name>: <Befehl>` (oder `no shortcuts`) oder
schreibt sie neu: `sc_rewrite` kopiert jede Zeile außer
der des Namens nach `sc_out`, hängt für `add` `<Name>`, einen
Tabulator und `<Befehl>` an und weist die 33. ab (`shortcut: at most
32 shortcuts`) oder ein `rm` eines Namens, den es nicht gibt
(`shortcut: <Name>: no such shortcut`); `sc_sep` findet den
Namen einer Zeile, den Tabulator oder sonst das erste Leerzeichen. Ein
Name mit Leerzeichen kommt in Anführungszeichen, die ihn zu einem Wort
machen (`shell_unquote`); Leerzeichen an seinen Enden fallen weg, und
`sc_name_ok` nimmt 1 bis 32 Zeichen, jedes druckbares ASCII
oder ein Latin-1-Zeichen, das die Schrift zeichnet (`utf8_cell`). Der
Befehl behält die Anführungszeichen der Zeile
(`shell_quoted_text`, wie `vm stream` es tut). Nach einer Änderung
läuft der Haken `shell_shortcuts_changed(uid)`, den `desktop_init` auf
`desk_shortcuts_changed` zeigen lässt.

Der Desktop hält die Verknüpfungen des Sitzungsnutzers in
`in desk`-Statiken (`desk_shortcut_n`, die Namen und Befehlszeilen).
`desk_session_start` setzt die Zahl auf 0 und stellt
`DESK_DO_SHORTCUTS` mit dem Nutzer ein; der erste Kern
(`desk_shortcuts_load`) findet das Home mit `users_info`, liest
`~/.shortcuts` mit den Rechten des Nutzers (bis 32 KiB) und reicht den
Text in der Domäne an `desk_shortcuts_set`, das die Zeilen parst (leere
und solche ohne Befehl werden übersprungen), eine Auswahl oder einen
Fokus jenseits der verbleibenden Symbole fallen lässt und den
Symbolstreifen neu zeichnet (`desk_icons_rect`).
`desk_shortcuts_changed` tut dasselbe, wenn der Nutzer der Datei der
der Sitzung ist. Text für einen anderen Nutzer wird ignoriert, sodass
ein spätes Laden nach einem Abmelden nichts ändert.

`desk_icon_count` ist sechs feste Symbole plus die Verknüpfungen, so
viele, wie die Breite des Bildschirms fasst (nie weniger als sechs);
`desk_draw_icons`, `desk_icon_press`, Tab und die Pfeile benutzen es,
sodass die Verknüpfungen wie die anderen gewählt, geöffnet und mit der
Tastatur erreicht werden. Das Symbol einer Verknüpfung
(`desk_draw_shortcut`) ist der Kasten mit dem ersten Buchstaben ihres
Namens in Orange und dem Namen darunter als Latin-1-Zellen.
`desk_draw_label` zentriert ihn in bis zu zwei Zeilen zu
`DESK_LABEL_CHARS` 8: Ein längerer Name bricht am letzten Leerzeichen
in den ersten neun Zellen um, ohne eines nach acht, und eine zweite
Zeile, die noch zu lang ist, zeigt sechs Zeichen und `..`. Die Fläche
des Symbols (`desk_icon_rect_at`) ist so breit wie eine Zeile der
Beschriftung, `DESK_ICON_W` 64, und für beide Zeilen `DESK_ICON_H` 54
hoch. `desk_icon_open` stellt ab dem sechsten Symbol
`DESK_DO_SHORTCUT` mit Index und Nutzer ein; der erste Kern
(`desk_shortcut_run`) nimmt die Befehlszeile (`desk_shortcut_cmd_at`),
öffnet über `desktop_open_shell_for` ein Shell-Fenster für den Nutzer,
was das Öffnen der Shell einstellt, und lässt den Befehl in
`desk_shell_cmd[i]`; `desk_shell_open` tippt ihn nach `shell_start`
über `shell_feed`, Byte für Byte und Enter, sodass das Fenster Befehl
und Ausgabe zeigt und für `exit` bleibt.

## Tests

- `kernel/tests/shell_test.tmxl` 263: `shortcut` Liste, add, Ersetzen,
  rm, die behaltenen Anführungszeichen, Namen mit Leerzeichen und
  Latin-1 bis 32 Zeichen, eine Zeile der alten Form, die Abweisungen,
  die 33., der Haken.
- `kernel/tests/desktop_test.tmxl` 63: Der Sitzungsstart fragt nach
  der Datei, `desk_shortcuts_set` für den falschen Nutzer wird
  ignoriert, zwei Verknüpfungen hinter den sechs Symbolen auf einem
  1024 px breiten Bildschirm mit dem Buchstaben in Orange, Tab und die
  Pfeile erreichen sie, ein Doppelklick stellt den Lauf ein, das Ende
  der Sitzung vergisst sie; 63d zeichnet Beschriftungen in zwei Zeilen,
  umbrochen am Leerzeichen oder nach acht Zeichen, mit `..` und mit
  UTF-8 als Latin-1.
- `kernel/tests/deskcore_test.tmxl` 10: `desk_shortcut_run` öffnet ein
  Shell-Fenster, dessen Shell den Befehl tippte und ausführte.
- `scripts/desktop-test.ps1`: `shortcut add Hi echo hi`, ein
  Doppelklick auf das siebte Symbol ändert Kacheln, `exit`, `shortcut
  rm Hi`.
- Das Handy selbst probiert der Nutzer; das Skript der Seite parst
  weiterhin, und `tls-test` holt sie wie bisher über HTTPS.

## Hinweise aus späteren Runden

- 0.56.1, untätige Viewer: Ein Viewer-Platz, der sich nicht
  innerhalb von `REMOTE_LOGIN_TICKS` (60 s) anmeldet, wird in
  `remote_serve` geschlossen (`RemoteViewer.deadline`, gezählt in
  `remote_refused`), da ein Browser, der vor seiner Anmeldung beendet
  wurde, seinen Platz für immer hielt (der kopflose Edge von `tls-test`
  ließ zwei zurück, und die vier Viewer von `desktop-test` kamen
  dann nicht mehr durch). Ein angemeldeter WebSocket-Viewer bekommt
  alle `REMOTE_PING_TICKS` (30 s, `RemoteViewer.ping_at`) ein PING,
  sodass die Wiederholungen von TCP einen toten abbrechen.
  `remote_test.tmxl` 14 prüft beides.
- 0.56.1, die Seite: Am Anmeldeformular verbindet sie sich nach einem
  Schließen nicht mehr von selbst; nur eine Seite, die angemeldet war,
  versucht es alle 2 s erneut, und das nächste `log in` verbindet. Ein
  Browserfenster, das am Anmeldeformular von `tamxos-next` offen bleibt,
  während `desktop-test` läuft, belegt bis zu seiner Frist trotzdem einen
  Platz und lässt den Schritt des Tests mit vier Viewern scheitern.
