# M99 – Kopfhörer (1.21.0)

Jeder Ausgang des HD-Audio-Codecs spielt, und Kopfhörer in einer
Buchse, die einen Stecker erkennt, schalten den Lautsprecher stumm (ADR
0149). Controller, Strom und Ring bleiben wie in
[m70-design.md](m70-design.md).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/snd/hda.tmxl` | `hda_codec_setup` über alle Ausgänge, `hda_output_setup`, `hda_jack_in`, `hda_jacks`, `hda_sense`, `hda_sense_every`, `hda_speaker_muted`, die Buchsen in `hda_poll` und `hda_start_stream`, `hda_msg_out` für die Startzeilen |
| `kernel/shellsnd.tmxl` | `snd` gibt je Ausgang eine Zeile aus und die Stummschaltung des Lautsprechers |
| `kernel/tests/hda_test.tmxl` 12–14 | ein zweites Codec-Modell mit Lautsprecher an Pin 3 und Kopfhörern an Pin 5 |

## Die Ausgänge

`HdaCtrl` bekommt hinter `starts` angehängt: `outs_n` und je Ausgang
`out_pin`, `out_kind`, `out_dac` und `out_jack`, dann `sense_next` und
`hp_in`, das M100 in `plugged` umbenannte, als Line-Out-Buchsen dazukamen
([m100-design.md](m100-design.md)).

```
hda_codec_setup
  jeder Pin: hda_pin_rank > 0 ──► höchstens 32 Pins mit ihrem Rang
  Kandidaten: Rang 3, dann 2, dann 1, höchstens 4 (HDA_OUTS)
  vom letzten Kandidaten zum besten:
    hda_find_path(pin) ──► hda_output_setup(pin, k, done)
      Pfad eingeschaltet, Ausgangsverstärker auf 0 dB, Pin 0x40 oder 0xC0, EAPD
      Wandler: Strom 1, Format 0x0011, außer ein schon eingerichteter teilt ihn
      Buchse: Kopfhörer, erkennt Stecker, an einer Buchse, nicht übersteuert
  die eingerichteten Ausgänge rücken in Rangfolge zusammen; hda.pin, hda.dac, hda.path = der beste
  hda_sense()
```

Ein Pin mit mehr als einer Verbindung wird auf den Eintrag gestellt,
den sein Pfad nahm (`SET_SELECT`), wie es ein Selektor auf dem Weg
schon wurde.

## Die Buchse

| Wann | Was |
| --- | --- |
| Einrichtung, `hda_start_stream` | `hda_sense()` |
| `hda_poll`, solange der Controller da ist | `hda_sense()`, sobald `arch_ticks()` `sense_next` erreicht, dann `sense_next` eine Viertelsekunde weiter (`arch_tick_hz() / 4`, 25 Ticks ohne Rate) |

`hda_sense` fragt jede Buchse (erst `SET_PIN_SENSE` `0x709`, wenn der
Pin einen Auslöser braucht, dann `GET_PIN_SENSE` `0xF09`); eine mit
gesetztem Bit 31 zählt als eingesteckte Kopfhörer. Bei einem Wechsel
setzt sie die Pin-Steuerung jedes Lautsprecher-Pins auf `0x00` (drin)
oder `0x40` (draußen) und schreibt `hda: headphones in` oder
`hda: headphones out` ins Log. Line-Outs und die Kopfhörer behalten
ihre Steuerung.

## Die Zeilen

Startlog, mit dem besten Ausgang in der Zeile des Controllers und einer
Zeile je weiterem Ausgang:

```
hda: 00:1f.3 8086:a2f0 codec 0 vendor 10ec0662, output pin 0x15 (speaker) through 0x03, stream 1 at 48 kHz stereo
hda: output pin 0x1b (headphones, unplugged) through 0x02
```

`snd` gibt dieselben Ausgangszeilen mit dem Strom aus und, solange der
Treiber einen Lautsprecher stumm schaltet, die Zeile
`speaker muted for headphones`.

## Tests

- `hda_test` 12: Lautsprecher und Kopfhörer hinter den Wandlern 2 und 4:
  beide Pins freigegeben, beide Wandler je einmal auf Strom 1 mit dem
  Format, die Buchse bei der Einrichtung einmal gefragt und leer
  gefunden, die Startzeilen.
- `hda_test` 13: ein Stecker schaltet den Lautsprecher beim nächsten
  Blick stumm (`0x00`); ein Poll einen Tick vor der Viertelsekunde fragt
  nichts; herausziehen gibt ihn wieder frei (`0x40`); die Logzeilen.
- `hda_test` 14: Kopfhörer ohne Erkennung hinter dem Wandler des
  Lautsprechers: der Wandler einmal gesetzt, die Buchse nie gefragt, der
  Lautsprecher spielt mit Stecker weiter.
- `snd-test` auf `tamxos-next`: QEMUs Codec hat einen Line-Out, also
  bleiben Startzeile und `snd` wie bisher.
- Der Lenovo: `snd` nennt Lautsprecher und Kopfhörer; ein Stecker
  bringt den Ton auf die Kopfhörer und `snd` sagt `plugged in`,
  Herausziehen holt den Lautsprecher zurück.
