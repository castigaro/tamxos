# M69 – Der Desktop zurück auf dem Monitor (0.66.0, 0.67.0)

Solange ein Gast die Karte besitzt, zeigte der Monitor die Konsole des
Gasts und nichts von TamXOs. Die Entscheidung ist ADR 0103; diese Seite
beschreibt, wie es gebaut ist.

## Die Aufgabe

`kernel/virt/screenshare.tmxl` hat keine Domäne: Der erste Kern treibt es
aus der Hauptschleife (`screenshare_poll`), und den Zustand des
Bildschirms erreicht es über `enter desk`. `vm_pass_give` ruft
`screenshare_start(k)`, sobald die Anzeige an den Gast in Platz k ging,
`vm_end` `screenshare_stop(k)`. Die Zustände: `SS_WANT` (der erste
Versuch 2 s nach der Übergabe, wenn die Prozess-Id des Gasts bekannt
ist, dann alle 3 s, höchstens 60-mal, da der Gast noch bootet), `SS_OPENING` (die Anfrage des Streams
unterwegs), `SS_FIRST` (der erste Rahmen des Viewers erwartet),
`SS_SHOWING`, `SS_FAILED` (der Viewer lehnte ab, `screen` sagt warum),
`SS_OFF`.

`ss_try_open` liest `FbInfo` und öffnet einen Stream des Eigentümers
`SS_OWNER` zum Dienst des Gasts mit `desktop <w> <h> region <Bytes>`:
die Größe des gezeichneten Bilds (`fb_width × fb_height`, die Zellen,
die TamXOs zeichnet; 960×540 auf dem 1920×1080-Bildschirm des Lenovo
bei Maßstab 2, 1280×800 auf den 2560×1600 von `tamxos-next`) und eine
Kopfseite plus `width × height × 4`, auf Seiten gerundet. Eine
Ablehnung oder ein noch fehlender Dienst versucht es erneut. Der erste
Rahmen des Viewers, `desktop <w>x<h> fb <xres>x<yres> <bpp> scale <s>
region <Offset> <Größe>`, gibt die Region; `ss_begin_show` sucht ihre
Seiten im Share des Gasts (`share_find(vmshm_id(g))`, `share_frame`)
nach `ss_pages`, prüft, dass die Region im Share liegt und das Bild
fasst, schreibt den Kopf und markiert jede Kachel als unveröffentlicht.
Spätere Rahmen des Viewers (`at <Bilder>`) werden gelesen und
verworfen; `error:` beendet die Aufgabe mit seinem Text, ein
Ende-Rahmen lässt sie neu versuchen.

## Die Region

Der Kopf, little endian: Magic `TXDS` (0x53445854) bei 0, Version 1 bei
4, Breite 8, Höhe 12, Stride 16 (`width × 4`), Format 20 (1, BGRA),
Offset der Pixel 24 (4096), die Generation, die TamXOs nach jeder
Änderung hochzählt, bei 32 (u64), die Generation, die der Viewer gezeigt
hat, bei 40 (u64, das einzige Wort des Viewers), das Rechteck der
letzten Änderung bei 48 (x, y, w, h als u32, in Zellen), der Zustand
bei 64. Die Zellen folgen ab 4096, eine Zeile je `stride` Bytes. Jedes
Schreiben geht durch `ss_region_write`, Seite für Seite über die
Host-Adressen der Seiten, sodass die Region irgendwo im Share liegen
darf.

## Veröffentlichen

`ss_publish` betritt `desk` einmal und führt `ss_publish_in` über Zeiger
auf die einfachen Statics aus (die zuletzt veröffentlichten
Kachel-Generationen, die Seiten): Für jede Kachel des gezeichneten
Bilds, deren `fb_tile_gen` von der veröffentlichten abweicht, werden
die Zellen der Kachel (`FB_TILE` je Seite) über `fb_read` gelesen,
sodass die Regel steht, dass nur `fb_pixel` und `fb_read` `fb_base`
anfassen, und Zeile für Zeile in die Region geschrieben
(`ss_copy_tile`, auf das Bild beschnitten), und das Rechteck wächst um
die Kachel; außerhalb von `desk` werden das Rechteck und dann die
Generation geschrieben, in dieser Reihenfolge, sodass der Viewer eine
vollständige Änderung sieht. Der Poll veröffentlicht höchstens alle 2
Ticks (20 ms) und nur, wenn der Viewer die letzte Generation gezeigt
hat, außer 50 Ticks vergingen; die erste Veröffentlichung nach dem
Start des Viewers nimmt das ganze Bild.

## Der Viewer

Der Elternprozess von `tamxd` behandelt eine `desktop`-Anfrage wie ein
`video`: Er parst `desktop <w> <h> [region <Bytes>]` (`desktop_parse`),
nimmt eine Region von mindestens dem Kopf und `w × h × 4` Bytes aus
seiner Tabelle (`video_region_find`) und forkt; das Kind
(`desktop_run`) öffnet `/dev/fb0` (mit `mknod` angelegt, wenn devtmpfs
keinen Knoten hat), liest seinen Modus (`FBIOGET_VSCREENINFO`,
`FBIOGET_FSCREENINFO`; 32 Bit tief oder abgelehnt), blendet ihn ein,
versetzt `/dev/tty0` in `KD_GRAPHICS`, löscht den Bildschirm, bestimmt
den Maßstab (der größte ganze Faktor, mit dem das Bild in den
Framebuffer passt, mindestens 1; 2 auf dem Lenovo) und schickt den
ersten Textrahmen. Dann läuft es: die Generation mit Acquire gelesen;
hat sie sich geändert, wird jede Zeile des Rechtecks aus der Region
kopiert und `scale`-mal gezeichnet, jede Zelle `scale` Pixel breit,
zentriert, wenn der Framebuffer Platz hat, und beschnitten, wenn er
kleiner ist, und die Generation wird mit Release als gesehen abgelegt;
sonst schläft es 2 ms. `at <Bilder>` geht alle 5 s hinaus. Schließt
TamXOs den Stream (`peer_gone`), geht die Konsole in den Textmodus
zurück, und der Viewer endet mit `end <Bilder>`. Das linux-Image
bekommt `bochs`, damit QEMUs VGA einen Framebuffer hat; NVIDIAs kommt
auf dem Lenovo von `nvidia_drm.fbdev=1`.

## Die Shell

`screen` ergänzt hinter `released to a guest` ein `shown by guest <id>
(<n> frames)`, `waiting for guest <id>'s daemon` oder `not shown by
guest <id>: <Grund>`.

## Ein Ort zugleich (0.67.0)

ADR 0104: Der Ort, der sich zuletzt angemeldet hat, hat den Desktop.
`desk_viewers` (`desktop.tmxl`) zählt die Viewer, die drin sind;
`desk_remote_join` ruft nach dem Beitritt eines Viewers
`desktop_viewer_in`, `desk_remote_leave` nach seinem Weggang
`desktop_viewer_out`. `desktop_viewer_in` sperrt eine angemeldete
Konsole über den Haken `desktop_console_takeover` (`console_taken_over`:
`console_lock`, `desktop_leave`, die Logzeile `console: local logout, a
viewer took the desktop`) und ruft `desk_local_update`, das dem
Anmeldebildschirm das Gerät gibt: `fb_local_on` zieht den Desktop mit
seinem Bild in RAM seiner logischen Größe (`fb_ram_take`,
`fb_detach_dev`, `fb_set_raw` ohne Zählen der Größenänderung, sodass
die Viewer ihr Bild behalten), und `desk_local_paint` zeichnet die
Leiste, den Startbildschirm und den Login-Dialog zwischen
`fb_dev_begin` und `fb_dev_end` auf das Gerät; die beiden richten die
Felder des Bildschirms währenddessen auf das Gerät (`fb_fields`),
sodass jeder Maler dort in der Skala des Geräts arbeitet und die Regel
steht, dass nur `fb_pixel` und `fb_read` `fb_base` anfassen.
`desktop_login` und `desktop_login_off` zeichnen den Dialog dort,
solange `fb_local_now`, von `desk_login_place` für das Gerät gesetzt,
und `desk_local_tick` zeichnet die Leiste einmal je Sekunde neu
(`desk_bar_forget` lässt die eigene Leiste des Desktops frisch
zeichnen). `fb_pixel` auf der Gerätefläche vergrößert `fb_dev_dirty`
für die Freigabe-Aufgabe und lässt die Kacheln des Desktops in Ruhe.
Die Anmeldung der Konsole (`console_submit`) ruft nach ihrem Beitritt
`desktop_take_local`: Die Beitritte der Viewer gehen, `DESK_DO_TAKEN`
lässt der erste Kern sie abmelden (`remote_viewers_taken`,
`REMOTE_LOGIN_TAKEN` 4; die Seite und der native Viewer sagen `the
local screen took the desktop`), `fb_local_off` legt den Desktop zurück
auf das Gerät (`fb_attach_dev`, das Neuzeichnen durch
`desk_local_update`), und `desktop_view(0, 0)` beendet die Form eines
Handys. Der Weggang des letzten Viewers und `desktop_end_session` tun
dasselbe. `fb_phone_on` und `fb_phone_off` behalten die Gerätefläche,
solange der Anmeldebildschirm zu sehen ist (`fb_phone_off` nimmt dann
RAM der logischen Größe des Geräts). `FbInfo` bekommt `local`,
`dev_width` und `dev_height`. Die Haken: `console.tmxl` setzt
`desktop_console_in` (`console_logged_in`, ob die Konsole angemeldet
ist) und `desktop_console_takeover`; `remote.tmxl` setzt
`desk_taken_remote` (`kernel/deskcore.tmxl`), über den `DESK_DO_TAKEN`
`remote_viewers_taken` erreicht. Host-Tests, die über
`desk_remote_join` beitreten, leihen dem Bildschirm vorher ein RAM-Bild
(`desk_test_lend` in `kernel/tests/desk_outside.tmxl`, in `desk`
`fb_phone_lend`), da ein Beitritt den Desktop in RAM zieht.

## Die Größe folgt (0.67.0)

Die Größe der Region bestimmt `ss_wanted`: das gezeichnete Bild, oder
die logische Größe des Geräts, solange dort der Anmeldebildschirm zu
sehen ist, da der so gezeichnet wird. `screenshare_poll` vergleicht sie
vor jedem Veröffentlichen mit der Größe der Region und schließt bei
einem Unterschied den Stream und bittet nach `SS_RESIZE_TICKS` um eine
neue Region (`desk: the desktop changed its size, the guest is asked
for a new region`), sodass die Form eines Handys nicht mehr in einer
Region der Gerätegröße landet. Solange der Anmeldebildschirm zu sehen
ist, kopiert `ss_publish` das Rechteck der Gerätefläche
(`fb_dev_dirty_take`, `ss_copy_dev` über `fb_read` zwischen
`fb_dev_begin` und `fb_dev_end`), zuerst ganz (`ss_from_dev`), und
danach jede Kachel des Desktops erneut. Ein `error:`-Rahmen des Viewers
versucht es nun wie eine Ablehnung erneut (`ss_fail` behält den Text
für `screen` nach dem letzten Versuch), da eine Region später frei sein
kann.

## Tests

- `kernel/virt/tests/screenshare_test.tmxl`: Ein freigegebener Bildschirm von
  320x200 veröffentlicht in eine Region aus statischen Seiten: der Kopf,
  zuerst jede Kachel mit dem ganzen Bild als Rechteck und den Zellen,
  wie der Bildschirm sie hält, nichts ohne Änderung, die Kachel eines
  Pixels mit ihrem Rechteck, zwei ferne Kacheln, die das beschnittene
  Bild überspannen; das Wort region im ersten Rahmen des Viewers; der
  Anfragetext; die Zustände der Aufgabe um Start und Stopp.
- `kernel/tests/desktop_test.tmxl` 65 und 66 (0.67.0): Der Beitritt
  eines Viewers sperrt die Konsole, zieht den Desktop unverändert in
  den Speicher und legt Leiste, Logo und Login-Dialog auf das Gerät,
  auch solange der Desktop die Form eines Handys hat; die lokale
  Anmeldung holt den Desktop zurück und meldet die Viewer ab; der
  Weggang des letzten Viewers und ein Logout geben das Gerät ohne die
  Form des Handys zurück. `screenshare_test` 9 und 10: die
  Gerätefläche in der Region, ganz und dann ihr Rechteck, danach jede
  Kachel erneut; die Größe, die die Region haben soll.
  `deskcore_test` leiht dem Desktop ein RAM-Bild.
- `scripts/pass-test.ps1` 5b: Nachdem QEMUs VGA an einen Gast ging, sagt
  `screen` binnen einer Minute `shown by guest <id> (<n> frames)`.
- Den Monitor des Lenovo beobachtet der Nutzer.
