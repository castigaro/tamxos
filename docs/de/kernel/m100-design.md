# M100 – Ton ohne Verzögerung (1.22.0)

Ton spielt bald nachdem ein Programm ihn schickt, auf den Lautsprechern
und in den Viewern, und ein Stecker in einer Line-Out-Buchse schaltet
den Lautsprecher stumm wie Kopfhörer (ADR 0151). Ausgänge und Buchsen
bleiben wie in [m99-design.md](m99-design.md), der Mischer wie in
[m78-design.md](m78-design.md).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/snd/hda.tmxl` | `HDA_FLOOR`, `hda_clear`, die Füllung in `hda_poll`, `lead_low`, `gap_max` und `poll_us` in `HdaCtrl`, Line-Out-Buchsen in `hda_output_setup`, `HDA_JACK_IN` und das Log in `hda_sense`, `hda_mute_reason`, `plugged` |
| `kernel/shellsnd.tmxl` | die Zeile `timing`, der Zustand jeder Buchse, der Grund für den stummen Lautsprecher |
| `lib/audio/mix.tmxl` | `am_due_at` überspringt einen verspäteten Teil |
| `clients/web/index.html` | ein Stück wird verworfen, solange der Vorlauf über 0,3 s liegt, `late` in `stats` |
| `clients/native/src/audio.rs` | `CAP_MS` 300 |
| `kernel/tests/hda_test.tmxl` 4–6, 15, 16, `kernel/tests/audio_test.tmxl` 6, `drops_pieces_beyond_300_ms` | die Tests |

## Die Füllung

```
hda_poll, solange der Strom läuft
  Lücke seit dem letzten Poll (arch_us) ──► gap_max
  LPIB ──► moved = die Bytes, die der Link passierte; hda_clear(lpib_last, moved)
  played += moved; ein Unterlauf rückt fill auf played
  Ton eines Programms kam in den Puffer: lead_low = min(lead_low, fill - played)
  Füllen in Stücken von 4096 Bytes:
    der Ring hat Ton ──► kopieren, solange fill - played < HDA_AHEAD (57344)
    der Ring ist leer ──► Stille, solange fill - played < HDA_FLOOR (4096)
```

| | Vorher | Jetzt |
| --- | --- | --- |
| Stille beim Start | 300 ms | 21 ms |
| Verzögerung eines Mischer-Programms | etwa 360 ms | etwa 80 ms |
| ein Unterlauf spielt | Ton der Runde davor | Stille |

`lead_low` beginnt mit jedem Strom bei `HDA_AHEAD` und `gap_max` bei 0.
`snd` gibt `timing: lowest lead <ms> ms, longest poll gap <ms> ms` aus,
sobald ein Strom lief, seit M101 mit der vorgehaltenen Stille und den
Unterläufen ([m101-design.md](m101-design.md)); ein niedrigster Vorlauf von 0 heißt, der Link
hat die Füllung eingeholt.

## Der Mischer

`am_due_at(m, now_ms)` fragt nach den Frames bis `now_ms + AM_LEAD_MS`
weniger den gesendeten Frames. Sind das mehr als zweimal der Vorlauf
(5760 Frames), ist der Ton für jetzt nicht gesendet und käme zu spät.
Dann setzt der Mischer `frames` auf `now_ms` und gibt einen Vorlauf
zurück (2880 Frames). Vorher holte er alles unter einer Sekunde nach,
und die Verzögerung wuchs um den Hänger.

## Die Viewer

| Viewer | Vorlauf beim Start oder nach Leerlauf | Höchstens |
| --- | --- | --- |
| Web-Desktop | 0,12 s | 0,3 s; ein Stück darüber wird verworfen und als `late` gezählt |
| `tamxos-view` | 100 ms gesammelt vor dem ersten Schreiben | 300 ms gehalten, ein Stück darüber wird verworfen |

## Die Buchsen

Ein Line-Out-Pin kommt unter derselben Regel wie Kopfhörer zu den
Buchsen: Er erkennt einen Stecker (Pin-Fähigkeit Bit 2) an einer Buchse
(Konfiguration Bits 31:30 null, keine Übersteuerung in Bit 8).
`out_jack` bekommt `HDA_JACK_IN` für eine Buchse mit Stecker.
`hda_sense` schreibt jeden Wechsel einer Buchse als `hda: <kind> in`
oder `hda: <kind> out` ins Log und schaltet die Lautsprecher-Pins stumm,
solange irgendeine Buchse einen Stecker hat (`plugged`). `snd` gibt
`speaker muted for headphones` aus, wenn Kopfhörer stecken, sonst
`speaker muted for line out`.

## Tests

- `hda_test` 4: der erste Poll füllt `HDA_FLOOR` Stille.
- `hda_test` 5: ein Stück kommt direkt dahinter; hat der Link es
  passiert, sind seine Bytes gelöscht, der niedrigste Vorlauf ist 0 und
  die Untergrenze füllt sich wieder.
- `hda_test` 6: der Umlauf des Puffers.
- `hda_test` 15: 64 KiB auf einmal: 56 KiB kommen in den Puffer, der
  Rest wartet, der niedrigste Vorlauf, sobald Ton im Puffer war.
- `hda_test` 16: eine Line-Out-Buchse: der Pin auf `0x40`, ein Stecker
  schaltet den Lautsprecher für den Line-Out stumm, Herausziehen gibt
  ihn wieder frei.
- `audio_test` 6: 120 ms zurück holt der Mischer noch auf, 130 ms zurück
  springt er auf jetzt, ein Hänger von 5 s ebenso.
- `drops_pieces_beyond_300_ms` in `clients/native`.
- `snd-test` auf `tamxos-next`; auf dem Lenovo die Treffer von TamX Puck
  zum Bild und die Zeitwerte von `snd`, während es spielt.
