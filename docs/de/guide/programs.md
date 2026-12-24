# Der Betrachter, der Rechner und die Uhr

Drei kleine Programme des Desktops (M44). Jedes startet mit einem
Doppelklick auf sein Symbol (`View`, `Calc`, `Clock`) oder aus einer
Shell mit `start` und läuft als Nutzer der Sitzung in einem eigenen
Fenster. Wie jedes Programm braucht es eine Desktop-Sitzung: Über SSH
gestartet endet es mit `no window`.

```
view foto.bmp
start /programs/calc/main.tmxl
start /programs/clock/main.tmxl
```

`view <Datei>` ist kurz für `start /programs/view/main.tmxl <Datei>`.

## Der Betrachter

`View` zeigt eine Textdatei oder ein Bild. Der Dateimanager startet ihn
mit F3, Enter oder einem Doppelklick auf eine Datei
([filemanager.md](filemanager.md)); aus einer Shell mit `view <Datei>`
mit einem Pfad ab dem
Arbeitsverzeichnis oder der Wurzel. Ohne Datei fragt er nach einem Pfad;
Enter öffnet ihn, Esc beendet.

Der Betrachter fragt nach so viel Speicher, wie die Datei lang ist,
bevor er sie liest, liest die ganze Datei und entscheidet nach ihren
ersten Bytes; ist der Speicher nicht frei, siehe
[Zu wenig Speicher](#zu-wenig-speicher):

- **Bilder**: BMP mit 1, 4, 8, 24 oder 32 Bit je Pixel ohne Kompression,
  und PPM und PGM (`P3`, `P6`, `P2`, `P5`) mit Werten bis 255. Ein Bild
  öffnet ins Fenster eingepasst, nie größer als seine eigene Größe. Die
  Statuszeile zeigt den Namen, die Größe in Pixeln, die Art und den Zoom.
- **Text**: alles andere, als UTF-8; `h` wechselt zu Hex und zurück. Ein
  Bild, das der Betrachter nicht lesen kann (ein komprimiertes BMP,
  16-Bit-Werte, ein kaputter Kopf), erscheint als Hex mit dem Grund in der
  Statuszeile.

| Taste | Bild | Text |
| --- | --- | --- |
| `+`, `-` | hinein- und hinauszoomen, von 1/16 bis 8-fach | |
| `f` | ins Fenster einpassen | |
| `1` | tatsächliche Größe | |
| Pfeile, Bild auf, Bild ab | das Bild verschieben | blättern |
| Pos1 | nach oben links | an den Anfang |
| `h` | | Text oder Hex |
| `o` | eine andere Datei öffnen | eine andere Datei öffnen |
| F10, Esc, `q` | beenden | beenden |

Mit der Maus: Das Bild mit der linken Taste ziehen; das Rad schiebt es
auf und ab oder blättert im Text.

## Der Rechner

`Calc` arbeitet mit den Tasten und der Maus. Er rechnet dezimal mit bis
zu zwölf Stellen vor dem Punkt und sechs danach und arbeitet von links
nach rechts wie ein Taschenrechner: `2 + 3 × 4 =` ergibt 20, nicht 14.

| Taste | Knopf | Tut |
| --- | --- | --- |
| `0`–`9`, `.` oder `,` | die Ziffern, `.` | eine Zahl tippen |
| `+`, `-`, `*` oder `x`, `/` | `+ - × ÷` | eine Rechenart |
| `=`, Enter | `=` | das Ergebnis |
| `%` | `%` | Prozent: `200 + 10 % =` ergibt 220 |
| F9, `n` | `±` | das Vorzeichen wechseln |
| Rücktaste | | die letzte Ziffer entfernen |
| Entf | `CE` | die getippte Zahl löschen |
| Esc | `C` | alles löschen |
| Strg+C, Strg+V | | die Anzeige kopieren, eine Zahl einfügen |
| F10, `q` | | beenden |

Eine Division durch null zeigt `Cannot divide by 0`, ein Ergebnis über
zwölf Stellen `Overflow`; die nächste Taste beginnt von vorn.

## Die Uhr

`Clock` zeigt die lokale Zeit groß, das Datum darunter und die Zeitzone
aus `/etc/timezone` mit ihrem Versatz, etwa `Europe/Berlin, UTC+01:00`.
Einer Änderung der Zone mit `timezone` ([shell.md](shell.md)) folgt sie
binnen zehn Sekunden. Ohne Zone zeigt sie nur den Versatz.

Darunter liegt eine Stoppuhr mit Zehntelsekunden:

| Taste | Knopf | Tut |
| --- | --- | --- |
| Leertaste, Enter | `Start/Stop` | startet und stoppt |
| `l` | `Lap` | nimmt eine Runde, solange sie läuft; die letzten sechs Runden erscheinen mit der Zeit seit der Runde davor |
| `r` | `Reset` | stoppt und löscht sie |
| F10, Esc, `q` | | beenden |

## Chat und Video

Der Chat mit einem Sprachmodell, der Videoplayer und die Videoliste
brauchen einen Linux-Gast mit der Grafikkarte und gehören deshalb nicht
zu TamXOs: Sie sind die Pakete Chat, Video und Videos des Repositorys
`tamxos-apps`, neben dem Gastset GPU, das sie benutzen. Jedes hat eine
Seite, die sagt, was es braucht und wie man es installiert;
installieren heißt, seinen Ordner nach `/programs/` zu kopieren
([guests.md](guests.md) für den Teil des Gasts).

## Zu wenig Speicher

Seit 0.26.0 fragt ein Programm den Kernel nach Speicher, bevor es eine
Aufgabe beginnt, und der Kernel gibt ihn sofort oder sagt nein; er
nimmt Speicher nie später zurück. Lautet die Antwort nein, sagt das
Programm es in einem Dialog **Too little memory**: was wie viel
brauchte, wie viel frei ist, und die drei Programme mit dem meisten
Speicher samt ihren Nummern, damit eines davon mit `kill` oder über sein
Fenster beendet werden kann. Enter oder `OK` schließt den Dialog; das
Programm macht mit dem weiter, was es hatte.

Seit 0.35.0 gilt der Speicher, den ein Programm bekommt, sofort als
vergeben, aber eine Seite davon wird erst mit Nullen gefüllt, wenn das
Programm sie zum ersten Mal benutzt: Ein großer Bereich kommt ohne
Warten, und ein nie benutzter Teil kostet keinen echten Speicher, auch
wenn ihn derweil niemand sonst nehmen kann.

Seit 0.37.0 gibt eine Maschine mit Auslagerung ([disk.md](disk.md#auslagerung))
Programmen mehr als ihren RAM: Seiten wartender Programme gehen in die
Auslagerungsdatei und kommen zurück, wenn sie berührt werden, was einen
Lesezugriff auf die Platte kostet. Warten Programme mehr als ein Zehntel
ihrer Zeit auf Seiten, werden neue Anforderungen, die die Auslagerung
bräuchten, abgelehnt, statt dass alles langsamer wird; kein Programm wird
wegen Speicher beendet.

Seit 0.39.0 können Programme Speicher teilen (ADR 0078):
`sys_share_make` gibt einem Programm einen genullten Bereich und eine
Kennung, mit der andere Programme desselben Nutzers ihn über
`sys_share_map` abbilden, nur lesend oder, wenn der Erzeuger es
erlaubt, schreibbar; `sys_share_drop` gibt ihn ab, und der Speicher geht,
wenn kein Programm ihn mehr abbildet. Ein Schreiben in einen nur
lesenden Bereich beendet das Programm mit einem Seitenfehler.
`sys_win_room` nennt die größten Pixel, die ein Fenster zeigen kann,
also kann ein Programm genug für ein maximiertes Fenster auf jedem
Bildschirm reservieren, wie Files und Edit es tun.

Seit 0.48.0 können Programme einen Linux-Gast des Hypervisors fragen
(ADR 0088): `guest_ask` aus `lib/guest.tmxl` schickt eine Anfrage von
bis zu 65532 Bytes (seit 0.63.0; davor 4092) an den Dämon im Gast mit dieser Prozesskennung und
legt seine Antwort im Puffer des Programms ab, oder antwortet mit einem
Code, der sagt, warum nicht (kein solcher Gast des Nutzers, kein Dämon,
keine Antwort binnen 2 s, zu groß, jede Verbindung belegt);
`guest_shm` nennt die Kennung des gemeinsamen Speichers des Gastes, den
`sys_share_map` wie jeden Share abbildet und den der Dämon über sein
PCI-Gerät sieht. `programs/ask.tmxl` zeigt beides; das `vm ask` der
Shell tut dasselbe von Hand ([shell.md](shell.md)).

Seit 0.71.0 kann ein Programm um Rohtasten bitten (ADR 0108):
`sys_keys_raw(true)` nach `sys_window` lässt sein Fenster jede Taste als
`EV_KEYCODE` bekommen, den Scancode von Satz 1 (0x100 für die Tasten mit
E0-Präfix wie die Pfeile) in `a` und 1 für Drücken oder 0 für Loslassen
in `b`, auch Strg, Umschalt und Alt allein, statt der Tastenbytes. Das
braucht ein Spiel, in dem eine Taste gehalten wird. Die Codes sind Lagen
auf der Tastatur, keine Zeichen; Alt+Tab, Alt+F4 und F12 bleiben beim
Desktop. Sie kommen von der eigenen Tastatur, vom Web-Desktop und vom
nativen Viewer gleichermaßen; ein nativer Viewer von vor 0.71.0 sendet
keine Codes. Seit 1.4.2 senden auch die Tasten der Leiste des
Web-Desktops Codes. `programs/keys.tmxl` schreibt jeden Code, den es
bekommt, als `keys: <Code> down|up` ins Log.

Seit 0.73.0 kann ein Programm die Maus nehmen (ADR 0110):
`sys_mouse_raw(true)` lässt sein Fenster Weg und Tasten der Maus als
`EV_MOUSERAW` bekommen (`a` und `b` der Weg, nach rechts und unten
positiv, `c` die Tasten), solange es oben liegt, und der Zeiger des
Desktops verschwindet. Alt+Tab oder jedes andere Fenster oben gibt den
Zeiger zurück. Im Web-Desktop sperrt die Seite beim nächsten Klick den
Zeiger des Browsers, Esc gibt ihn frei; der native Viewer hält seinen
Cursor in seinem Fenster, solange es den Fokus hat. `programs/mouse.tmxl`
bewegt ein Kreuz um den Weg.

Seit 0.72.0 haben Programme einen Tonbaukasten (ADR 0109): `use
"/lib/audio/mix.tmxl"` gibt einen Mischer mit bis zu 16 Stimmen aus 8-
oder 16-Bit-Samples, jede mit Lautstärke, Panorama und Tonhöhe, der mit
48 kHz Stereo über die Lautsprecher und den Web-Desktop spielt
(`am_start`, `am_play`, `am_pump` einmal je Bild), und `use
"/lib/audio/opl.tmxl"` einen FM-Synthesizer nach Art des OPL2-Chips,
der über die Register des Chips beschrieben und vor dem Senden zum
Mischer addiert wird. `programs/fm.tmxl` spielt ihn von der Tastatur: A
bis `;` sind C4 bis E5, W, E, T, Y, U, O, P die Halbtöne, solange eine
Taste gehalten wird; Loslassen von Esc beendet es.

Seit 0.74.0 rechnen Programme mit Gleitkommazahlen (ADR 0111): `f64`
und `f32` wie in C und Rust, Literale wie `1.5`, `2.5e-3` oder
`0x1.8p3` und `as` zwischen ihnen und den Ganzzahlen
([docs/language/types.md](../language/types.md#gleitkommazahlen)). Jedes
Programm und jeder Thread behält seine eigenen Register und seinen
Rundungsmodus, auf jedem Kern und neben Gästen. `use "/lib/math.tmxl"`
bringt die Funktionen von C's `math.h` für beide Formate, auf 1 ULP
genau: `math_sqrt`, `math_sin`, `math_cos`, `math_atan2`, `math_exp`,
`math_log`, `math_pow`, `math_floor`, `math_fmod`, `math_fma` und die
übrigen, die `f32`-Formen enden auf `_f` (`math_sin_f`); `math_fmt`
schreibt einen Wert als kürzesten Text, der beim Einlesen denselben
Wert ergibt, `math_fmt_fixed` und `math_fmt_exp` mit einer Zahl von
Nachkommastellen, `math_parse` liest einen ein, und `math_print` gibt
einen ins Log des Programms aus. `start /programs/floats.tmxl` lässt
sechzehn Threads Reihen unter den vier Rundungsarten addieren und
schreibt ins Log, ob jede Summe stimmt.

Seit 1.3.0 kann ein Fenster mit veränderbarer Größe ins Vollbild
(ADR 0116): `sys_fullscreen(true)` oder, wie TamX Invaders auf F11,
`sys_fullscreen_toggle()` legt es ohne Rahmen und Statusleiste über
den ganzen Bildschirm. Der Desktop schickt `EV_RESIZE` mit der Größe,
die es annehmen soll, wie beim Maximieren; `sys_screen_size` nennt
sie, damit ein Programm seine Pixel reservieren kann, und ein
kleineres Bild liegt in der Mitte auf Schwarz. Das Vollbild endet mit
`sys_fullscreen(false)` und von selbst, wenn ein anderes Fenster nach
vorn kommt (Alt+Tab, ein Dialog), das Fenster minimiert wird oder sich
der Bildschirm ändert; die Tasten des Desktops bleiben. `sys_place`
sagt, wo die Sitzung gezeigt wird: `SYS_PLACE_LOCAL` für den eigenen
Bildschirm der Maschine, `SYS_PLACE_VIEWERS` für den Web-Desktop oder
den nativen Viewer, im Handy-Modus mit `SYS_PLACE_PHONE`, sodass ein
Programm seinen Ton dorthin schicken kann. Seit 1.3.0 kopiert der
Desktop die Pixel eines Fensters außerdem zeilenweise auf den
Bildschirm, was das Übertragen großer Fenster schneller macht.

Seit 1.4.0 kann ein Programm die Finger des Web-Desktops nehmen
(ADR 0117): `sys_touch_raw(true)` nach `sys_window` lässt Drücken,
Bewegen und Loslassen jedes Fingers als `EV_TOUCH` kommen, solange das
Fenster vorn ist: die Nummer des Fingers 0 bis 9 im unteren Byte von
`a` und die Phase darüber (`TOUCH_DOWN`, `TOUCH_MOVE`, `TOUCH_UP`), der
Ort relativ zu den Pixeln des Fensters in `b` und `c`. Zwei Daumen
zugleich gehen, wie es Joystick und Knöpfe eines Spiels brauchen.
Solange macht die Seite aus den Fingern weder Klicks noch das
Mausrad; die Tastenleiste bleibt. Ein anderes Fenster davor gibt die
Finger dem Desktop zurück. `programs/fingers.tmxl` zeichnet unter
jeden Finger ein Quadrat und schreibt `fingers: <n> down|up <x> <y>`
ins Log.

Seit 1.30.0 kann ein Programm die Gamepads nehmen (ADR 0162), am Pi 400
einen Bluetooth-Controller wie einen DualShock 4 oder einen Nachbau
([pi.md](pi.md#bluetooth-geräte)): `sys_pad(true)` nach `sys_window`
lässt jede Änderung eines Pads als `EV_PAD` kommen, solange das Fenster
vorn ist, und sofort sowie jedes Mal, wenn das Fenster wieder nach vorn
kommt, den Zustand jedes Pads, das da ist. `a` hält die Knöpfe als Bits
`PAD_*` in der Reihenfolge des Standard-Gamepads der Browser
(`PAD_SOUTH` Kreuz oder A, `PAD_EAST`, `PAD_WEST`, `PAD_NORTH`,
`PAD_L1`, `PAD_R1`, `PAD_L2`, `PAD_R2`, `PAD_SELECT` Share, `PAD_START`
Options, `PAD_L3`, `PAD_R3`, das Steuerkreuz `PAD_UP`, `PAD_DOWN`,
`PAD_LEFT`, `PAD_RIGHT`, `PAD_HOME` PS, `PAD_TOUCH`), den Hat in Bit 32
bis 35 (`PAD_HAT_NONE`, `PAD_HAT_N` bis `PAD_HAT_NW` im Uhrzeigersinn),
die Nummer des Pads 0 bis 3 in Bit 40 bis 47 und `PAD_STATE` oder,
einmal, wenn es geht, `PAD_GONE` in Bit 48 bis 55; `pad_axis(ev.b,
PAD_LX)`, `PAD_LY`, `PAD_RX` und `PAD_RY` geben die Sticks von -32767
bis 32767, rechts und unten positiv, `pad_axis(ev.c, PAD_L2_AXIS)` und
`PAD_R2_AXIS` die Trigger von 0 bis 32767. Ein Programm, das nie
`sys_pad` aufruft, bekommt nichts. `programs/pad.tmxl` zeigt Sticks,
Trigger und Knöpfe eines Pads und schreibt `pad: <n> buttons <hex> hat
<h> left <x> <y> right <x> <y> triggers <l2> <r2>` ins Log. In der
WebAssembly-Laufzeit des Portals geben die Gamepads des Browsers
dasselbe Ereignis ([wasm-design.md](../kernel/wasm-design.md#das-gamepad)).

Seit 1.25.0 können Programme TCP nutzen (ADR 0154): `sys_net_listen`
auf einem Port ab 1024, `sys_net_accept`, `sys_net_connect` zu einer
IPv4-Adresse, die `sys_ip_parse` aus ihrer Punktschreibweise liest,
`sys_net_send` und `sys_net_recv` von bis zu 64 KiB, `sys_net_close`
(die Gegenseite bekommt alles Gesendete, dann das Ende) und
`sys_net_abort` (sofort ein Reset), `sys_net_state` (`NET_CONNECTING`,
`NET_OPEN`, `NET_PEER_CLOSED`, `NET_CLOSED`, `NET_LISTENING`),
`sys_net_info` und `sys_net_addr`. Nichts wartet: Ein Aufruf nimmt oder
gibt, was er kann, und antwortet sonst 0; ein Spiel fragt also einmal je
Bild, ein Werkzeug schläft zwischen seinen Runden. Die Sockets gehören
dem Programm und schließen sich an seinem Ende. Ein Programm hält vier
Verbindungen und zwei Horcher, alle Programme zusammen sechs
Verbindungen und vier Horcher; die eigenen Ports von TamXOs (22, 80,
443, 5900, 7) und ein Port, auf dem schon jemand horcht, werden mit
`SYS_E_PORT` abgelehnt, die Grenzen mit `SYS_E_LIMIT`, eine Maschine
ohne Netz mit `SYS_E_NO_NET`. 127.0.0.1 und die eigene Adresse der
Maschine erreichen ein Programm auf derselben Maschine. `net` in der
Shell zeigt jeden Socket eines Programms. `programs/pingpong.tmxl` zeigt
alles: `start /programs/pingpong.tmxl serve 7300` schickt zurück, `ask
<ip> 7300 200` misst Umläufe, `bulk <ip> 7300 1024` schickt ein MiB
durch das Echo. Im Container erreicht man von außen nur Port 7300, auf
dem Docker-Host als 7300, 7301 für `tamxos-next` und 7302 für
`tamxos-arm`.

Der Kernel hält immer eine Reserve für sich und einen Anteil für Admins
zurück (`mem` in der Shell zeigt beide): Haben die Programme normaler
Benutzer den Rest genommen, gehen die Shell eines Admins, `kill` und eine
Anmeldung weiterhin. Ein Programm, das ein Admin gestartet hat, darf in
den Anteil der Admins hinein.

## Grenzen

- Ein Fenster je Programm, in fester Größe.
- Der Betrachter liest eine Datei nur ganz, eine Datei größer als der
  freie Speicher wird also nicht gezeigt. PNG und JPEG werden nicht
  gelesen.
- Der Rechner kennt keinen Vorrang und keinen Speicher.
- Die Schrift zeigt ASCII und Latin-1; andere Zeichen eines Textes
  erscheinen als `?`.
