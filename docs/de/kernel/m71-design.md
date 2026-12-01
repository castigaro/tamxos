# M71 – Video mit Spulen und mehr als einem zur Zeit (0.64.0)

Der Player von M64b spielt ein Video je Gast von dessen Anfang. Die
Entscheidung ist ADR 0101; diese Seite beschreibt, wie es gebaut ist.
Der Kernel ist bis auf die Version unverändert: Die Runde lebt im
Dienst (`docker/guest/tamxd.c`) und im Player (`programs/video/`).

## Die Kinder des Dienstes

`main` nimmt eine Verbindung an, setzt ihre Fristen, sammelt die
beendeten Kinder ein (`video_reap_children`, `waitpid` mit `WNOHANG`,
was ihre Regionen freigibt), liest die erste Anfrage (`read_request`:
die 4-Byte-Länge, die Bytes, eine Anfrage über `TAMXD_REQ_MAX` wie
zuvor geleert und abgewiesen) und forkt. Das Kind schließt den
lauschenden Socket, beantwortet die erste Anfrage (`handle_request`:
`stream`, `http` und die Ein-Rahmen-Befehle wie zuvor; ein `video` wird
hier abgewiesen, da der Elternprozess Videos einrichtet) und bedient
die späteren Anfragen der Verbindung (`serve`), dann endet es. Der
Elternprozess schließt seine Kopie der Verbindung und nimmt die nächste
an, sodass Streams nebeneinander laufen und `vm ask` antwortet, während
ein Stream läuft; `sum` und `fill` arbeiten auf dem Share, den ein Kind
eingeblendet erbt.

## Regionen des Shares

Für eine `video`-Anfrage schneidet der Elternprozess die erste Zeile
ab, parst sie (`video_parse`: `w h`, dann `sound <s>`, `from
<Sekunden>` und `region <Bytes>` in beliebiger Reihenfolge, dann die
Quelle) und nimmt eine Region (`video_region`): der Share einmal im
Elternprozess eingeblendet (Kinder erben ihn), das Mindeste, das ein
Ring braucht (`RING_SLOT0` plus zwei Plätze plus der kleine Tonbereich,
wenn Ton in den Ring gewünscht ist), der Wunsch (`region <Bytes>` auf
eine Seite aufgerundet, der ganze Share ohne das Wort, mindestens das
Mindeste und höchstens der Share), dann `video_region_find`: First Fit
für den Wunsch zwischen den belegten Regionen, deren Lücken abgelaufen
werden, sonst die größte Lücke von mindestens dem Mindesten, oder `no
room in the share` (`share too small, <n> MiB needed`, wenn der Share
selbst kleiner als das Mindeste ist). Der Elternprozess trägt die
Region mit pid -1 in `regions[]` (`VIDEO_REGIONS` 8 Einträge) ein, bis der Fork die pid gab, sodass
eine Region nie zweimal vergeben wird.

Das Kind führt `video_run` aus: `ring_base` ist der Offset der Region,
und jede Ring-Hilfe (`ring_put32`, `ring_state`, `video_slot`,
`video_publish`, die des Tons, die Lesezugriffe der Pumpe auf `tail`)
adressiert den Share darüber; `video_layout` errechnet die Plätze aus
der Größe der Region, und Platz 0 und der Tonbereich werden als
absolute Offsets vom Anfang des Shares geschrieben, sodass die
Prüfungen des Players gegen die Größe des Shares wie zuvor gelten. Der
erste Textrahmen endet mit `region <Offset> <Größe>`.

## Spulen und der Start

`from <Sekunden>` setzt `from_ms`. Die Testquelle beginnt bei Bild
`from_ms × fps / 1000` (ihre Bilder behalten ihre Nummern, sodass der
wandernde Balken und der Zähler die Stelle zeigen) und kündigt die
verbleibenden Bilder an; ffmpeg bekommt `-ss <Sekunden>.<ms>` vor
`-i`, und die Bildzahl der Probe wird um die übersprungenen Bilder
verringert. Vor ffprobe schickt das Kind den Textrahmen `wait`, der den
Stream am Leben hält, während eine langsame Quelle geprüft wird; der
Leser des Players überspringt Rahmen, die er nicht kennt.

## Der Player

`programs/video/main.tmxl` nimmt `from=<Sekunden>` unter seinen
Argumenten (`vid_from_word`), baut die Anfrage in `vid_request` (`video
<w> <h> [sound <s>] [from <Sekunden>] region <Bytes> <source>`, die
Region aus `vr_region_wish`: der Kopf, vier Plätze und 1 MiB, wenn Ton
in den Ring geht, höchstens der Share) und liest den Offset der Region
aus dem ersten Textrahmen (`vr_text_region`); `vid_hdr` zeigt auf die
Worte des Kopfs, und jedes Lesen von head, tail und den Worten des Tons
geht darüber. Pfeil links und rechts bitten um einen Sprung von
`VIDEO_SEEK_MS` (10 s), Bild hoch und runter von `VIDEO_SEEK_PAGE_MS`
(eine Minute) ab `vid_position_ms` (der Start des Streams plus die
gezeigten Bilder in ihrer Rate); `vid_play` schließt den Stream dann
wie bei einem Ende und gibt `EXIT_SEEK` zurück, und die Schleife in
`kmain` wartet auf den Lesethread, setzt `vid_from_ms` und öffnet den
nächsten Stream, wobei Zustand des Lesers, Text, Notiz, Pause und Ton
zurückgesetzt werden. Die Statuszeile zeigt die Stelle ab dem Start des
Streams und, wenn die Gesamtzahl bekannt ist, dahinter die Zeit des
ganzen Videos. `VIDEO_W_MAX` und `VIDEO_H_MAX` sind 1920x1080,
`vr_frame_for_room` geht bis k 120.

## Tests

- `kernel/tests/apps_test.tmxl` 14: `vr_region_wish` für 320x180 mit
  und ohne Ton und auf einen Share von 1 MiB gekürzt, `vr_text_region`
  mit und ohne das Wort, `vr_frame_for_room` für einen 4K-Raum und
  einen knapp über 1280x720; 11 folgt der größeren Grenze.
- `scripts/guest-test.ps1` 6e: zwei Player zugleich auf dem linux-Gast
  mit `test:120` und `test:60 from=1`, der erste in Region 0, der
  zweite dahinter mit 30 Bildern, beide `done 0`; 6d wie zuvor mit dem
  Wort region im ersten Rahmen.
- Zwei Kursvideos nebeneinander und ein Sprung mit den Pfeilen probiert
  der Nutzer auf dem Lenovo mit einem neu gebauten gpu-Image.
