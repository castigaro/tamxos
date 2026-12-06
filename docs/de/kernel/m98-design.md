# M98 – Die Systemlautstärke (1.20.0)

Ein Pegel und eine Stummschaltung für alles, was die Lautsprecher
spielen, aus der Shell und vom Desktop, über Neustarts gehalten (ADR
0148, castigaro/tamxos#3).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/volume.tmxl` | `volume_level`, `volume_muted`, `volume_gain_of`, `volume_unity`, `volume_apply`, `volume_format`, `volume_parse`, `volume_set`, `volume_step`, `volume_read`, `volume_load` |
| `kernel/main.tmxl` | `kernel_audio_hook` skaliert die Stücke der Lautsprecher; `volume_load` in beiden Startlisten |
| `kernel/shellsnd.tmxl`, `kernel/shell.tmxl` | `shell_cmd_volume`, seine Hilfezeile |
| `kernel/desktop.tmxl` | `desk_vol_x`, die beiden Glyphen, `DESK_DLG_VOLUME`, der Dialog und seine Wahl, die gekürzten Knöpfe minimierter Fenster |
| `kernel/tests/volume_test.tmxl`, `shell_test` 267, `desktop_test` 84 | die Tests |
| `scripts/snd-test.ps1` | die Töne bei Lautstärke 30, die Lautstärke nach dem Neustart |

## Der Weg eines Stücks

```
proc_sys_audio ── PROC_AUDIO_PUT p, n ──► kernel_audio_hook
                                            remote_audio_hook(p, n)      die Viewer, wie gesendet
                                            Lautstärke 100, nicht stumm?
                                              ja:   hda_audio_hook(p, n), usb_audio_hook(p, n)
                                              nein: je 2 KiB: volume_apply(p, piece) auf dem Stapel,
                                                    hda_audio_hook(piece), usb_audio_hook(piece)
```

Start und Stopp gehen unverändert durch. `volume_apply` liest jedes
Sample mit Vorzeichen, multipliziert es mit der Verstärkung und teilt
durch 65536, zur Null hin gerundet. Ein ungerades letztes Byte bleibt
weg, da die Geräte ganze Samples nehmen.

## Die Verstärkung

| Pegel | Verstärkung in 1/65536 | Etwa |
| --- | --- | --- |
| 100 | 65536 | 0 dB |
| 70 | 32112 | −6 dB |
| 50 | 16384 | −12 dB |
| 30 | 5898 | −21 dB |
| 10 | 655 | −40 dB |
| 0 oder stumm | 0 | Stille |

Pegel und Stummschaltung sind `shared`-Statics, gelesen mit
`atomic.load`, sodass eine Änderung aus der Shell oder vom Desktop das
nächste Stück auf jedem Kern erreicht.

## Die Datei

`/etc/volume` enthält `<Pegel>` oder `<Pegel> muted` und ein
Zeilenende. Ein Wagenrücklauf oder Leerzeichen am Ende zählen nicht. Ein
Pegel über 100, ein anderes Wort oder eine leere Datei gelten als keine
Datei. `volume_set` schreibt sie bei jeder Änderung. Scheitert das
Schreiben (keine Platte), hält der Pegel bis zum nächsten Neustart, und
die Shell sagt es.

## Der Desktop

Der Lautsprecher sitzt bei `desk_tasks_x − 16`. `DESKTOP_POWER_W`, der
Platz am rechten Ende, wächst von 32 auf 48, sodass die Adresse und die
Knöpfe minimierter Fenster 16 Pixel nach links rücken. Ein Knopf eines
minimierten Fensters, dessen Titel nicht passt, wird auf den restlichen
Platz gekürzt, bis auf ein Zeichen, sodass ein Bildschirm von 640 Pixeln
noch einen zeigt.

Die Zeilen des Dialogs:

| Zeile | Art | Tut |
| --- | --- | --- |
| 0 | Text | `80` oder `80 muted` |
| 1 | Knopf | louder: `volume_step(true)` |
| 2 | Knopf | quieter: `volume_step(false)` |
| 3 | Knopf | mute oder unmute: `volume_set` mit umgedrehter Stummschaltung |
| 4 | Knopf | close |

Nach den Zeilen 1 bis 3 wird der Knopf neu gezeichnet, und der Dialog
öffnet sich mit dem neuen Pegel wieder, sein erster Knopf gewählt.

## Tests

- `volume_test`:
  - die Verstärkungen;
  - die Samples bei 100, 50 und stumm, mit den Extremen eines Samples
    und einem ungeraden Byte;
  - der Text der Datei in beide Richtungen und die abgelehnten Texte;
  - die Schritte ohne Platte;
  - `/etc/volume` auf einer RAM-Platte, eine beschädigte Datei
    eingeschlossen.
- `shell_test` 267: ein Pegel, zehn hinunter und hinauf, die
  Stummschaltung, `cat /etc/volume`, eine abgelehnte 101 und zurück auf
  100. Fall 6 zählt 91 Hilfezeilen.
- `desktop_test` 84:
  - der Lautsprecher öffnet den Dialog;
  - lauter und leiser ändern den Pegel um zehn;
  - stumm streicht den Knopf durch;
  - close beendet den Dialog.

  Die Prüfung der 640-Pixel-Leiste (44) sieht weiterhin ihren gekürzten
  Knopf.
- Auf `tamxos-next`: Stufe 1 und die Skripte von Ton und Desktop:
  `snd-test`, `usb-test`, `desktop-test`, `console-test`, `files-test`,
  `edit-test`, `apps-test`, `native-test`, `desk-load-test` und
  `pass-test`.
