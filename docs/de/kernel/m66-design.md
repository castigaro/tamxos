# M66 – Der Handy-Modus (0.58.0)

Eine Runde nach Roadmap 5, aus dem Wunsch des Nutzers, den Desktop auf
dem Handy wie dessen eigene Apps zu benutzen. Die Entscheidung ist
ADR 0096; diese Seite zeigt, wie er gebaut ist.

## Der Bildschirm

`kernel/fb.tmxl` bekam einen zweiten Ort für die Pixel des Bildschirms:

| Statik | Bedeutung |
| --- | --- |
| `fb_phone` | der Bildschirm liegt in Frames des RAM in der Form eines Handys |
| `fb_phone_frames` | wie viele Frames er nahm (0 für einen geliehenen Puffer) |
| `fb_dev_base`, `fb_dev_pitch`, `fb_dev_width`, `fb_dev_height` | der eigene Bildschirm des Geräts, solange das Handy ihn hat |
| `fb_geom_gen` | zählt jede Änderung der Größe des Bildschirms |
| `fb_phone_lent`, `fb_phone_lent_px` | ein Puffer, den Host-Tests statt Frames leihen, über `fb_phone_lend` |

`fb_phone_on(w, h)` begrenzt die Größe auf 200 × 240 bis zu den
2048 × 1536 der Dirty-Map, nimmt zusammenhängende Frames des Kernels
als Besitzer (oder den geliehenen Puffer), nullt sie, gibt beim ersten
Mal die RAM-Kopie zurück, hält den Zustand des Geräts fest und ruft
`fb_init_raw` auf den Frames mit einem Pitch von `w × 4`; ein zweiter
Aufruf mit einer anderen Größe nimmt erst neue Frames und gibt dann die
alten frei. `fb_shadow_take` lehnt ab, solange `fb_phone` gilt, da
`fb_read` dann RAM liest. `fb_phone_off` gibt die Frames frei, ruft
`fb_init_raw` mit dem Zustand des Geräts und nimmt die RAM-Kopie
wieder. `fb_release` (M63) kopiert das Bild des Geräts aus
`fb_dev_base` und verlegt dieses, solange das Handy den Bildschirm hat,
sodass ein Gast die Karte auch im Handy-Modus nehmen kann. `FbInfo`
bekam `phone` und `geom_gen`.

## Der Desktop

`desktop_view(w, h)` (in `desk`) schaltet um: `w` 0 ist das Gerät,
alles andere ein Handy dieser Größe; hat sich `fb_geom_gen` geändert,
ruft es `desktop_screen_changed` und loggt `desktop: screen <W>x<H>
[phone]`. `desktop_screen_changed` führt `desk_layout` aus (das
Rechteck des Bildschirms, die Positionen der Leiste, `desk_phone`),
hält den Zeiger im Bildschirm, beendet ein Ziehen, passt jedes Fenster
neu ein (`desk_refit`), verschiebt den Anmeldedialog des Startbildschirms
(`desktop_login_again`) und zeichnet neu.

`desk_refit` je Art:

- ein Dialog geht in die Mitte (`desk_center`, in die Ecke, wenn er
  größer ist);
- ein Shell-Fenster: Auf einem Handy hält es seine Geometrie in
  `norm_*`, setzt `max` und das angehängte `Window.phone_max` und nimmt
  das volle Raster (`desk_full_cols`, `desk_full_rows`); zurück auf dem
  Gerät nimmt ein Fenster mit `phone_max` wieder seine `norm_*`, ein
  maximiertes das neue volle Raster; dann wird das Raster auf den
  Bildschirm gekürzt und die Ecke auf ihn verschoben;
- ein Programmfenster, das seine Größe ändern kann: auf einem Handy
  `desk_program_fill` (wie bei Shells, dann `EV_RESIZE` mit
  `desk_program_target`, der Raum auf die Fläche der Pixel gekürzt);
  zurück auf dem Gerät `EV_RESIZE` mit der alten Größe oder mit dem
  neuen Raum, wenn es von Hand maximiert war; jedes Programmfenster
  rückt auf den Bildschirm, auf einem Handy nach links oben.

Weitere Regeln des Handys (`desk_phone`): `desk_place_shell` öffnet
Shells gefüllt, mit der Vorgabe des PCs als `norm_*` behalten;
Maximieren tut einem gefüllten Fenster nichts; `desktop_program_open`
setzt ein Programmfenster nach links oben und
`desktop_program_resizable` füllt es sofort; ein Symbol öffnet mit
einem Tippen; `desktop_pointer_show` zeichnet nichts; die Leiste
zeichnet nur die Uhr (`desk_clock_x` 8) und die beiden Knöpfe, ohne
Version, Laufzeit, Adresse, Textfeld und minimierte Fenster.

`desktop_program_resize` prüft `pw × ph` gegen `max_pw × max_ph` statt
jede Seite einzeln, was der Dienst des Kernels schon erlaubt, da
`SYS_RESIZABLE` prüft, dass `w × h × 4` Bytes die Pixel des Programms
sind.

## Die Fensterliste

`DESKTOP_POWER_W` ist 32: der Knopf `desk_tasks_x` (drei Balken, 16
Pixel links vom Ausschaltknopf) und der Ausschaltknopf.
`desk_bar_press` öffnet `DESK_DLG_TASKS`: ein Knopf je Fenster, das
kein Dialog ist (bis zu `DESK_TASKS_MAX` 6, mit `desk_task_wins` und
`desk_task_ids`, Letztere `1 << 62 | pid` für ein Programm,
`2 << 62 | gen` für eine Shell, sodass ein inzwischen neu belegter Platz
nicht für das alte Fenster genommen wird), dann `desktop` und `cancel`.
Ein Fenster öffnet `DESK_DLG_TASK` mit seinem Titel, `switch to`
(`desk_task_switch`: aus dem Minimierten zurück oder nach vorn), `end`
(`desk_task_end`: `DESK_DO_KILL` für ein Programm, `desk_close` für
eine Shell) und `cancel`; `desktop` minimiert alle Fenster
(`desk_show_desktop`).

## Die Symbole

`desk_icon_x(k)` und `desk_icon_y(k)` setzen die Symbole in Reihen zu
`desk_icons_per_row` (so viele, wie in die Breite passen),
`DESK_ICON_ROW` 68 auseinander (60 bis 1.0.0, bevor Beschriftungen
zwei Zeilen bekamen); `desk_icon_count` begrenzt auf die Reihen, die
in die Höhe passen, `desk_icons_rect` deckt alle Reihen über die ganze
Breite.
Auf einem Monitor hält die erste Reihe die sechs Symbole und acht
Verknüpfungen wie bisher.

## Die Viewer und die Seite

`kernel/net/remote.tmxl`: `REMOTE_MSG_VIEW` 0x18 mit Breite und Höhe
als Big-Endian-u16 ruft `desk_remote_view` (`kernel/deskcore.tmxl`, das
`desk` betritt und pollt), gezählt in `remote_views`;
`RemoteViewer.geom` (angehängt) hält das `fb_geom_gen` des letzten
`INFO` des Viewers, und `remote_serve` schickt ein neues `INFO` und
setzt die Kacheln des Viewers zurück, wenn es abweicht.
`clients/web/index.html`: Nach `LOGIN_OK` schickt `sendView` bei einem
groben Zeiger den Viewport geteilt durch die Skala (mindestens 200
breit, sonst eine kleinere Skala), sonst `0 0`, und noch einmal 250 ms
nach einer Größenänderung (`onResize`); ein `INFO` nach der Anmeldung
ändert nur die Größe des Canvas; `zoom` wechselt die Skala 1,5, 2, 1
(`localStorage` `tamxos-scale`); das Viewport-Meta wird auf einem Handy
`resizes-content` ohne Skalieren durch den Nutzer; der Canvas nimmt
dort kein Schieben des Browsers an, und ein senkrechtes Wischen
schickt Radstufen, eine je 24 CSS-Pixel; Pos1, Ende, Bild auf, Bild ab,
Entf und Umschalt+Einfg kommen zu den F-Tasten hinter `Fn`.

## Die Shell

`screen phone [<B>x<H>|off]` (Admins) ruft `desktop_view` innerhalb
von `enter desk`, 270 × 560 ohne Angabe (`SHELL_PHONE_W`,
`SHELL_PHONE_H`), die Größen von `shell_phone_parse` gelesen; `screen`
fügt `, a phone's in memory` an.

## Die Programme

`lib/ui/ui.tmxl`: `union UiPixels` (gewährtes `@u32` oder abgelehnt),
`ui_win_fit(start_w, start_h, min_w, min_h)`, `ui_win_area(start_w,
start_h)`, `ui_take_pixels(g, w, h)`. Jedes Programm reserviert die
Fläche, öffnet in der eingepassten Größe, meldet die Fläche mit
`sys_resizable` an und ordnet sich bei `EV_RESIZE` neu an, wenn die
Größe mindestens sein Minimum ist und in der Fläche liegt, und loggt
`<program>: size <W>x<H>`:

| Programm | Minimum | In einem kleinen Fenster |
| --- | --- | --- |
| Chat | 200 × 150 | das Gespräch ungebrochen in `raw` gehalten und neu auf `(w - 16) / 8` Spalten umgebrochen (höchstens 128), kürzerer Hinweis oder keiner |
| Video | 200 × 150 | ohne Größe ist das Bild das größte 16:9, das in den Raum passt (`vr_frame_for_room`), mittig gezeigt oder nach dem nächsten Nachbarn verkleinert (`vr_fit`) |
| View | 200 × 150 | Bildfläche `h - 24`, bei Größenänderung neu eingepasst (`vi_fit`), kürzere Hinweise |
| Calc | 160 × 200 | `calc_layout`: Knöpfe so groß, wie der Raum erlaubt, Beschriftungen skaliert |
| Clock | 160 × 200 | `clock_layout`: kleinere Zeit, die Runden füllen die Höhe |
| Files | 200 × 150 | eine Seite unter 480 Breite, eine zweizeilige Tastenleiste aus Touch-Zellen unter 536 |
| Edit | 200 × 150 | Baum oder Text unter 560 Breite mit einem Knopf `Files`, die Panes unter 260 Höhe verborgen |

## Die Modelle

Das Platten-Image des gpu-Gasts holt `qwen2.5:0.5b`, `qwen2.5:3b`,
`llama3.2:3b`, `qwen3.5:4b` und `nemotron-3-nano:4b`; `/models` des
Chats listet sie.

## Tests

`kernel/tests/desktop_test.tmxl` 64 (ein geliehener Handy-Bildschirm:
Shell- und Programmfenster gefüllt, eine zweite Shell, Maximieren
abgelehnt, die Reihen der Symbole, die Fensterliste beim Wechseln und
Beenden, der Bildschirm des Geräts zurück mit der alten Größe des
Programms), die Prüfung des Hintergrunds in Abschnitt 14 über die
Reihen der Symbole; `kernel/tests/apps_test.tmxl` 11 (die Anordnungen
von Calc, Clock, View und Video). Live: `desktop-test`, `console-test`,
`files-test`, `edit-test`, `apps-test`, `native-test` und `guest-test`
auf `tamxos-next`, dort `screen phone` über SSH, und die Seite in der
Handy-Emulation von Edge.

## 0.59.0: die Videoliste und die Zeilenenden des Gasts

`programs/videos/` (`main.tmxl` und das reine `list.tmxl`: `VideoList`,
`vl_parse` behält von einer Auflistung die Videodateien nach Endung,
`vl_name`, `vl_label` ohne Endung und mit Leerzeichen für `-` und `_`)
fragt den Gast über `guest_ask_str` nach `run ls /mnt/disk/videos`,
zeichnet Zeilen von 24 Pixeln für einen Finger und startet
`/programs/video/main.tmxl /mnt/disk/videos/<datei> <gast>` mit
`sys_spawn_with`; `EV_CHILD` und `sys_info` melden, wann der Spieler
endete. `apps_test.tmxl` 12 prüft die Liste. Die Shell gab die Antwort
eines Gasts auf `vm ask` und `vm stream` aus, wie sie kam, so dass die
Zeilenvorschübe von `ls` eine Treppe im Terminal hinterließen;
`shell_vm_text` gibt einen Zeilenvorschub ohne vorangehenden
Wagenrücklauf jetzt als Zeilenende des Terminals aus
(`shell_test.tmxl` 257).

## 0.60.0: Ton

ADR 0097. Zwei Wege aus dem Gast, je Video gewählt durch die Anfrage
`video <w> <h> [sound <ring|alsa|both|none>] <quelle>`:

- **Der Ring.** Version 2 des Videorings (M64b) fügt hinzu, little
  endian: 256 `audio_at` (der Versatz des Bereichs hinter den Plätzen, 0
  für keinen), 264 `audio_size` (1 MiB, oder 256 KiB, wenn 1 MiB weniger
  als zwei Plätze ließe), 272 `audio_head` und 280 `audio_tail` in Bytes,
  288 die Rate (48000) und 292 die Kanäle (2), 296 das Format (1, s16le)
  und 300 den Zustand des Tons (0 keiner, 1 läuft, 2 zu Ende). Die zweite
  Ausgabe von ffmpeg geht an fd 3 des Kinds, und `tamxd` pumpt beide
  Pipes mit `poll`, denn ein blockierendes Lesen eines Bilds, während die
  Ton-Pipe voll ist, hielte ffmpeg an. `programs/video/ring.tmxl` liest
  Version 1 oder 2 (`VideoRing.a_at`, `a_size`, `a_rate`, `a_ch`,
  `VR_E_SOUND`, `vr_audio_head`, `vr_audio_set_tail`, `vr_audio_due`,
  `vr_audio_take`); `vid_audio_pump` schickt, was
  `VIDEO_AUDIO_LEAD_MS` 300 vor der Uhr des Bilds fällig ist, in Stücken
  von 16 KiB über den Dienst 58 `audio` (`sys_audio_start(rate,
  channels)`, `sys_audio_put(p, n)`, `sys_audio_stop`), hört bei einer
  Pause auf und beginnt danach neu.
- **Vom Kernel zur Seite.** `proc_sys_audio` hält einen Besitzer
  (`proc_audio_owner`, mit dem Programm in `proc_end` beendet) und ruft
  `proc_audio_hook`, den `remote_init` auf `remote_audio_hook` setzt:
  einen Ring von 256 KiB nach Position (`remote_audio_w`, die Position
  des Starts `remote_audio_from`, die Generation `remote_audio_gen` der
  Starts und Stopps). `remote_send_audio` läuft vor den Kacheln, für jeden
  Viewer (der native Viewer spielt sie über waveOut von winmm, `clients/native/src/audio.rs`): `AUDIO_START`
  0x19 (Rate als Big-Endian-u32, Kanäle), `AUDIO` 0x1B (Stücke bis 4096
  Bytes), `AUDIO_STOP` 0x1A; ein weit zurückliegender Viewer springt auf
  einen halben Ring vor dem Ende; `RemoteViewer.audio_gen`/`audio_pos`
  sind angehängt. Die Seite (`onAudio`) macht aus den Samples
  Web-Audio-Puffer, nacheinander 0,12 s im Voraus eingeplant, und weckt
  ihren `AudioContext` bei jedem Druck, jeder Berührung und Taste
  (`audioWake`), weil Browser Ton erst nach einer Geste starten.
- **ALSA.** Mit `alsa` ist die Tonausgabe von ffmpeg `-f alsa
  plughw:<karte>,<gerät>`: `TAMXD_ALSA`, sonst die erste Karte in
  `/proc/asound/cards`, die nicht NVIDIAs oder HDMI ist (der
  Realtek-Codec des PCH), sonst das erste Wiedergabegerät einer
  HDMI-Karte; `amixer` schaltet vorher Master, PCM, Speaker, Headphone
  und Front auf 90 % laut und die automatische Stummschaltung aus. Die
  gpu-Initramfs bringt `amixer` und `/usr/share/alsa` mit. Für den
  Controller des PCH braucht der Gast ein drittes übergebenes Gerät:
  `VM_PASS_MAX` ist 3, `VM_PCI_DEVS` 9, `VM_PASS_VECTORS` 12 mit den
  Handlern `vmpass_irq8` bis `11` auf 61 bis 64, die dritte Legacy-Leitung
  `VM_PASS_LINE_THIRD` 3, `pass_host`, `pass_was_nvme` und
  `VmStartDevs.bdf` für drei.
- **Die Wahl.** `programs/video/main.tmxl` nimmt `sound=<browser|
  lenovo|both|off>` irgendwo nach der Quelle (`ring`, `alsa`, `both`,
  `none`; Vorgabe browser); `programs/videos/` schaltet mit einem Tipp
  auf seinen Titel oder `s` durch (`vl_sound_name`).

Tests: `remote_test.tmxl` 15, `apps_test.tmxl` 13, `vmpass_test.tmxl`
27, `vmargs_test.tmxl` 3; der Testmodus des Dienstes mit einem Ton für
`test:<n>`; live auf `tamxos-next` und dem Lenovo.

## 0.61.0: Ton im nativen Viewer und ACPI-Tabellen für den Gast

- **Ton im nativen Viewer.** `remote_send_audio` bedient jeden
  angemeldeten Viewer, auch den nativen auf 5900, mit denselben
  `AUDIO_START`, `AUDIO` und `AUDIO_STOP` in seinem Protokoll mit
  Längenrahmen; ältere Viewer übergehen unbekannte Arten.
  `clients/native/src/audio.rs` spielt sie über `waveOut` von winmm:
  `Pacer` hält nach einem Start oder einem Leerlauf 100 ms zurück und
  verwirft Stücke über 1 s Vorrat, `Player` hält jeden `WAVEHDR` mit
  seinen Samples auf dem Heap, bis das Gerät ihn als fertig markiert.
  Ohne Tongerät sagt der Viewer einmal `no sound` und macht weiter.
- **ACPI-Tabellen für den Gast** (ADR 0098). `vmboot_acpi` schreibt
  die Seite bei `0xE0000` (RSDP Revision 0, RSDT, FACS, FADT Revision 1,
  eine leere DSDT, eine MADT mit Prozessor 0, vorhandenen 8259 und NMI
  an LINT1), der e820-Eintrag des BIOS-Bereichs beginnt dort, und
  `acpi_rsdp_addr` der Zero Page (0x070) zeigt darauf. Die MADT hat
  keinen I/O-APIC und muss sagen, was die MP-Tabelle sagte, da Linux die
  MP-Tabelle nicht mehr beachtet, sobald ACPI läuft.
  `vmboot_acpi_cmdline` hängt `acpi=noirq` an, sofern die Zeile kein
  `acpi=` nennt, sodass PCI wie bisher abgesucht und geroutet wird. PCI
  bleibt damit beim Konfigurationsmechanismus 1, und die DSDT braucht
  keine Root-Bridge. Die
  PM1-Blöcke der FADT sind die Ports `0x600` und `0x604`
  (`VM_PORT_PM1_EVT`, `VM_PORT_PM1_CNT`): Status liest 0, das
  Enable-Register liest zurück (`Guest.pm1_en`, angehängt), der
  Steuerblock liest SCI_EN. ACPICA prüft, dass das Enable-Register
  zurückliest, und SCI_EN ist immer gesetzt. Die FADT ist nie eine
  Hardware-Reduced-FADT, mit der Linux die 8259 fallen ließe, die die
  serielle Schnittstelle und die INTx-Leitungen brauchen. Mit ACPI laden
  `wmi`, `video` und NVIDIAs DRM-Module im gpu-Gast.
- **Modulparameter.** busybox `insmod` nimmt keine
  `<module>.<param>`-Wörter von der Befehlszeile, darum übergibt das
  `/init` des Images sie selbst (`params` in
  `docker/guest/make-guest.sh`, Debians Dateinamen `nvidia_current_open`
  auf die Module `nvidia`, `nvidia_drm` und so weiter abgebildet); ohne
  das bleiben `nvidia_drm.modeset` und `fbdev` auf N.

Tests: `remote_test.tmxl` 15 (der native Viewer), `vmboot_test.tmxl`
10, 20 und 21, `vmdev_test.tmxl` 23, `cargo test` in `clients/native`
(`Pacer`, die Nachrichten).

## Bekannte Grenzen

- Eine Sitzung und eine Form: Ein Browser auf einem PC sieht den
  Desktop des Handys, solange das Handy ihn hat; das `VIEW` der letzten
  Anmeldung entscheidet die Form.
- Rechtsklicks (das Baummenü von Edit, das Kontextmenü von Files) haben
  keine Touch-Geste.
- Dialoge des Toolkits, die breiter als das Fenster sind, werden in
  View abgeschnitten.
