# M67 – Ton auf dem Handy (0.62.0): die Messung

Der Ton eines Videos stockt auf dem Handy des Nutzers und spielt in der
Emulation ganz; die Runden, die rieten, gingen zurück. Die Entscheidung
ist ADR 0099; diese Seite beschreibt, wie die Messung gebaut ist. Der
Weg des Tons ist gegenüber 0.60.0 unverändert.

## Der Verdacht

`remote_serve` läuft je Viewer einmal pro Runde der Hauptschleife:
`remote_send_audio`, dann `remote_send_tiles`, dann `remote_flush`,
das den Ausgabepuffer `RemoteViewer.out` (16 KiB, `REMOTE_OUT_CAP`) an
den Socket gibt. Ein Tonstück (4 KiB, `REMOTE_AUDIO_PIECE`) kommt nur
hinein, solange `out_len + 4160` passt; Kacheln kommen hinein, solange
`out_len + 6200` passt, bis zu 48 je Runde. Die Kacheln eines
laufenden Videos ändern sich mit jedem Bild, also füllen sie jeden
Platz, den der Socket lässt, und auf einem Link, der langsamer ist als
die Kacheln, ist der Ausgabepuffer in den meisten Runden voll: Ton
kommt in Schüben von drei oder vier Stücken (60 bis 85 ms) hinein,
wenn der Socket abgeflossen ist, und wartet dann. Die Seite plant
jedes Stück bei `audioNext` ein und startet, wenn das in der
Vergangenheit liegt, 120 ms voraus neu (`audioNext = now + 0.12`),
sodass jeder Schub spielt und das Warten danach Stille ist. Der
tiefere Puffer von 0.61.1 war dafür gedacht und machte es schlimmer;
was das Handy wirklich sieht, ist nicht bekannt, darum misst diese
Runde.

## Die Zähler des Kernels

An `RemoteViewer` angehängt (in `remote_attach` genullt):

| Feld | Zählt |
| --- | --- |
| `tiles_n` | an diesen Viewer gesendete Kacheln |
| `tiles_held` | Runden, in denen `remote_send_tiles` anhielt, weil der Ausgabepuffer keinen Platz hatte |
| `audio_n` | gesendete Tonstücke |
| `audio_held` | Runden, in denen ein Stück auf Platz wartete |
| `audio_skips` | Sprünge eines Viewers, der mehr als `REMOTE_AUDIO_CAP - REMOTE_AUDIO_PIECE` zurücklag, auf einen halben Ring vor das Ende |
| `audio_behind_max` | der größte Rückstand des Viewers hinter `remote_audio_w` in Bytes, vor einem Sprung gemessen |

`sock_queued(h)` (`kernel/net/sock.tmxl`, betritt `net`) nennt die
Bytes, die eine Verbindung angenommen hat und die Gegenseite noch nicht
bestätigt hat: `tcp_queued` ist `tx_tail - tx_head` der Verbindung,
`tlssock_queued` zählt den Klartext dazu, den ein TLS-Socket noch
unversiegelt hält. Es liest nur, und `front_test` zählt die neue
Deklaration von `tcp.tmxl`.

## Der Shell-Befehl

`viewers` (`kernel/shellviewers.tmxl`, jeder Benutzer) gibt eine erste
Zeile mit `remote_logged_in()`, den Plätzen, `remote_tiles_sent`,
`remote_audio_pieces` und `remote_audio_on` aus, dann je nicht leerem
Platz eine Zeile: Nummer, Transport, `tls`, der Benutzer oder `(not
logged in)`, die sechs Zähler als `tiles`, `held`, `sound`, `held`,
`skips`, `max`, dazu `behind` (was dem Viewer gerade fehlt, 0 bei
ausgeschaltetem Ton oder wenn der Viewer von diesem Start noch nichts
weiß), `queued` aus `sock_queued` und `out` aus `out_len`. Die Shell
läuft auf dem ersten Kern, wo die Statics des Remote-Servers liegen.

## Die Seite

`clients/web/index.html` bekommt eine Taste `stats` in der Statusleiste
und eine Einblendung `#stats` am unteren Rand des Bilds (`position:
absolute` in `#stage`, `pointer-events: none`, sodass Layout und die
Ansicht des Handys unverändert bleiben). Solange sie an ist, zählt
`statsCount` jede Nachricht nach Art und behält die längste Lücke
zwischen AUDIO-Nachrichten, `onAudio` behält den kleinsten Vorlauf
(`audioNext - currentTime` beim Eintreffen eines Stücks) und zählt die
Leerläufe (ein Stück, das `audioNext` in der Vergangenheit findet), und
`statsShow` schreibt jede Sekunde drei Zeilen und dasselbe in die
Konsole: `sound <kB/s> <Stücke/s>, lead <s>, gap <ms>, dry <n> (<n> in
all)`, `tiles <kB/s> <n>/s in <n> messages/s, other <kB/s>` (die
Nachrichten seit 1.4.1), `ctx <Zustand> <Rate> Hz, out <ms>, scheduled
<Quellen>`. Die Zähler beginnen jede Sekunde neu,
außer `dry … in all`.

## Ablesen

Auf dem Handy im WLAN mit laufendem Video: `stats` auf der Seite und
`viewers` über SSH zugleich, einmal mit laufendem und einmal mit Space
angehaltenem Bild. Die Lösung folgt aus dem, was sie zeigen:

- `held` des Tons und `queued` hoch, `gap` lang, `lead` klein: Die
  Kacheln verdrängen den Ton auf dem Link, also geht der Ton vor den
  Kacheln oder über eine eigene Verbindung;
- `gap` lang, aber `queued` klein: Der Link selbst pausiert
  (Stromsparen des WLAN), also braucht die Seite einen Puffer, der
  einmal spät beginnt und nie aufholt;
- `ctx` nicht `running`, oder Lücken nur bei angehaltenem Bild: Der
  Browser drosselt die Seite, also muss die Seite damit umgehen.

Bis diese Messung die Lösung entscheidet, bleibt das Timing des Tons
das von 0.60.0, und eine Runde, die das Handy berührt, wird vor ihrem
Merge auf dem Handy ausprobiert.

## Tests

- `kernel/net/tests/remote_test.tmxl` 16: die Zähler nach Test 15
  (Kacheln und Stücke gesendet, ein Sprung, der größte Rückstand), ein
  Stück, das bei vollem Ausgabepuffer wartet, ein frischer Anschluss
  bei 0.
- `kernel/tamxl/tests/front_test.tmxl`: 82 Prozeduren in `tcp.tmxl`.
- `scripts/tls-test.ps1` holt die Seite über HTTPS,
  `scripts/desktop-test.ps1` fährt das Protokoll wie zuvor; das Handy
  selbst liest der Nutzer ab.

## Später: Kacheln im Bündel (1.4.1)

Auf dem Handy des Nutzers kamen die Finger von TamX Invaders spät an.
In der Handy-Emulation von Edge mit sechsfach gebremster CPU war der
Haupt-Thread der Seite zu etwa 90 % beschäftigt, zwei Drittel davon
mit einer WebSocket-Nachricht je Kachel, etwa 2000 in der Sekunde.
ADR 0118 bündelt sie:

- `remote_send_tiles` sammelt die Kacheln eines WebSocket-Viewers in
  `remote_batch` als `TILES`-Nachricht (0x21): TILE-Nachrichten, jede
  hinter ihrer Länge als Big-Endian-u16, höchstens `REMOTE_BATCH_CAP`
  (8188) Bytes. Eine Kachel kommt hinein, solange `out_len` plus das
  bisherige Bündel plus 6200 passt. Das Bündel geht am Ende der Runde
  in den Puffer, oder vor einer Kachel, die es überlaufen ließe.
  `remote_send_batch` reiht es ein; passt es wider Erwarten nicht, lässt
  `remote_reset_sent` alle Kacheln neu senden, statt diese zu verlieren.
  Der rohe Transport behält eine TILE je Nachricht.
- `decodeTiles` der Seite gibt jede TILE an `decodeTile`, das die Pixel
  in die `ImageData` schreibt und einen schmutzigen Rahmen erweitert.
  `paint` zeichnet diesen Rahmen einmal je Animationsbild.
- `stats` zeigt `tiles <kB/s> <n>/s in <n> messages/s`.

Gemessen in derselben Emulation mit dem Spiel, sank die Verzögerung der
Seite von 404 ms im Mittel und höchstens 819 ms auf 19 bis 23 ms im
Mittel und höchstens 70 ms, während die Seite etwa 13 000 statt 2000
Kacheln in der Sekunde annahm. Auf dem Handy des Nutzers folgt das Spiel
seitdem den Fingern, und der Ton eines Videos spielt durch: Der
Haupt-Thread war die Ursache von beidem.

Test: `remote_test` 17. Der ganze Bildschirm von 64 × 64 kommt in
einer TILES-Nachricht. Ein Bildschirm aus Rauschen teilt sich an
`REMOTE_BATCH_CAP`; eine Kachel wartet und geht in der nächsten Runde.
