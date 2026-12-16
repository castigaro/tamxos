# M70 – Ein eigener Soundtreiber für TamXOs (0.65.0)

Die Lautsprecher des Lenovo spielten nur über das ALSA eines Gasts. Die
Entscheidung ist ADR 0102; diese Seite beschreibt, wie der Treiber
gebaut ist.

## Der Controller

`kernel/snd/hda.tmxl` hat keine Domäne: Der Audiodienst füttert ihn auf
dem ersten Kern, und die Hauptschleife pollt ihn dort. `hda_init` (nach
den Platten in `kmain`) nimmt die erste PCI-Funktion der Klasse 4,
Unterklasse 3, setzt ihr Befehlsregister, beansprucht sie und ruft
`hda_setup`; ein Fehlschlag lässt die Funktion für einen Gast frei,
ohne Controller steht `hda: none` im Protokoll.

Registerzugriff, Einblenden und Protokoll sitzen hinter Haken
(`hda_rd32`, `hda_wr32`, `hda_rd16`, `hda_wr16`, `hda_rd8`, `hda_wr8`,
`hda_map`, `hda_log`), die `kernel/tests/hda_test.tmxl` auf sein
Controller-Modell richtet.

`hda_setup` blendet BAR0 ein (16 KiB über den Haken `hda_map`), liest
GCAP für die Zahl der Eingangs- und Ausgangsströme (der Deskriptor des
Ausgangsstroms ist der erste nach den Eingängen, bei `0x80 + 0x20 ×
ISS`), setzt den Controller über GCTL.CRST zurück, wartet in STATESTS
auf einen Codec und nimmt den niedrigsten, und richtet CORB und RIRB in
der ersten Seite von `hda_dma` ein (ein Static von 140 KiB, bei
`hda_dma_base` auf eine Seite ausgerichtet): die größte Größe, die
jeder unterstützt (256, 16 oder 2 Einträge), die Lesezeiger
zurückgesetzt, RINTCNT 1, beide laufend, der RIRB mit gesetzter
Antwort-Interrupt-Steuerung bei ausgeschaltetem globalem Interrupt, da
der Controller Antworten bis RINTCNT zählt und erst weitermacht, wenn
das Flag in RIRBSTS gelöscht ist (QEMUs Modell setzt das Flag nur mit
eingeschalteter Steuerung). `hda_cmd` legt ein Befehlswort hinter
CORBWP, wartet, bis RIRBWP am Lesezeiger des Treibers vorbeigeht, und
löscht das Flag; `hda_verb` kodiert ein 12-Bit-Verb mit 8 Bit
Nutzlast, `hda_verb4` ein 4-Bit-Verb mit 16 Bit. Jedes Warten ist durch
`HDA_SPINS` begrenzt. Ein Codec frisch aus dem Link-Reset kann den
ersten Befehl verstreichen lassen (der des Lenovo tut es, 0.67.0):
`hda_codec_setup` startet dann den RIRB neu (`hda_rirb_resync`: die
DMA-Engine gestoppt, RIRBWP zurückgesetzt, das Flag gelöscht, die
Engine an, der Lesezeiger bei 0, sodass eine späte Antwort die
folgenden nicht verschieben kann) und fragt den Vendor noch einmal.

## Der Codec

`hda_codec_setup` liest Hersteller und Unterknoten des Wurzelknotens,
nimmt die erste Funktionsgruppe vom Typ 1 (Audio) und schaltet sie
ein, bewertet dann jeden Pin-Komplex darunter (`hda_pin_rank`: ein
Lautsprecher 3, ein Line-Out 2, Kopfhörer 1, nichts für einen Pin ohne
Ausgang oder Verbindung) und folgt dem besten durch `hda_find_path`:
die Einträge der Verbindungsliste (kurze oder lange Form), höchstens
vier Widgets tief, bis zu einem Audio-Ausgangswandler; ein Selektor auf
dem Weg wird auf den genommenen Eintrag gestellt, der Eingangsverstärker
eines Mixers dafür entstummt. Dann werden die Widgets des Pfads
eingeschaltet, ihre Ausgangsverstärker auf die 0-dB-Stufe ihrer
Fähigkeiten gesetzt, der Pin für die Ausgabe freigegeben (`0x40`,
`0xC0` für Kopfhörer) mit EAPD, wenn er es hat, und der Wandler auf
Strom 1 mit dem Format `0x0011` (48 kHz, 16 Bit, zwei Kanäle) gesetzt.
Die Startzeile nennt Funktion, Codec, Pin mit Art und Wandler.
Seit M99 wird so jeder Ausgangs-Pin eingerichtet, nicht nur der beste,
und eine Kopfhörerbuchse schaltet den Lautsprecher stumm
([m99-design.md](m99-design.md)).

## Der Strom

`hda_stream_setup` setzt den Deskriptor des Ausgangsstroms zurück,
schreibt eine BDL aus acht Einträgen von 16 KiB über den zyklischen
Puffer von 128 KiB hinter der BDL-Seite, CBL, LVI 7, das Format, die
Adresse des Puffers und die Stromnummer 1 ins Steuerregister, nicht
laufend. `hda_start_stream` nullt den Puffer und setzt RUN;
`hda_stop_stream` löscht es.

## Der Weg des Tons

Der Audiodienst (`proc_sys_audio`) nimmt über den Kanälen eines Starts
die erbetenen Ziele: `PROC_AUDIO_VIEWERS` 0x100 und
`PROC_AUDIO_SPEAKERS` 0x200, keines heißt die Viewer; er fragt den
Haken `proc_audio_can` (kmain: `kernel_audio_can`, die Viewer und die
Lautsprecher, wenn `hda_present`), welche davon spielen, gibt sie im
Start an `proc_audio_hook` weiter (kmain: `kernel_audio_hook`, das
`remote_audio_hook` und `hda_audio_hook` hintereinander ruft, seit 1.20.0
mit den Samples der Lautsprecher auf die Systemlautstärke skaliert,
[m98-design.md](m98-design.md)) und antwortet sie. Die Viewer spielen, außer der Start bat allein um die
Lautsprecher. `hda_audio_hook` startet den Strom für einen Start, der
um die Lautsprecher mit 48 kHz stereo bittet, legt die Stücke nach
Position in einen Ring von 256 KiB (ein überlaufener Ring springt auf
einen halben Ring zurück) und hält den Strom bei einem Stopp an.
`hda_poll` liest LPIB, zählt, was der Link seit dem letzten Poll
spielte, lässt eine zurückgefallene Füllung aufholen und füllt bis
`HDA_AHEAD` (57344 Bytes, etwa 300 ms) voraus in Stücken von 4 KiB: aus
dem Ring, solange er Ton hat, sonst Stille, in `silence` gezählt,
solange der Ton eines Programms an ist. Seit M100 füllt Stille nur bis
`HDA_FLOOR` (etwa 21 ms), und die gespielten Bytes werden gelöscht
([m100-design.md](m100-design.md)).

`lib/sys.tmxl` bekommt `SYS_AUDIO_VIEWERS`, `SYS_AUDIO_SPEAKERS` und
`sys_audio_start_to(rate, channels, dest)`, das die spielenden Ziele
antwortet; `sys_audio_start` bleibt die Viewer. `vid_pick_dest` des
Players bildet sein Ton-Wort ab: `browser` auf die Viewer; `lenovo`
bittet einmal um die Lautsprecher, nimmt sie, wenn der Kernel sie hat
(die Anfrage bittet den Dienst dann um `ring`-Ton), und sonst das ALSA
des Gasts; `both` dasselbe mit den Viewern dazu. Es protokolliert
`video: sound to …`.

## Die Runde eines Gasts

`vm_pass_give` behandelt die Funktion, die `hda_owns`, wie die NVMe:
`hda_release` hält den Strom an, setzt den Controller zurück und
markiert den Treiber als freigegeben; `vm_pass_reclaim` versucht
`hda_reclaim` (BARs und Befehlsregister zurück, `hda_setup` erneut)
vor `nvme_reclaim`. `snd` sagt derweil `released to a guest`.

## Shell und Container

`snd` (`kernel/shellsnd.tmxl`) gibt Controller, Codec und seinen Weg
aus und die Wiedergabe mit den gespielten Bytes, der eingefüllten
Stille, den wartenden Bytes und den Starts. Eine Datei `/data/hda`
lässt `run-qemu.sh` für einen Start `-device intel-hda` mit einem
`hda-output`-Codec auf einem `none`-Audiodev hinzufügen (`run-qemu:
one-shot hd audio controller`); QEMU betreibt den Strom trotzdem und
verbraucht den Puffer.

## Tests

- `kernel/tests/hda_test.tmxl` 11 (0.67.0): Das Modell lässt den ersten
  Befehl nach dem Reset verstreichen (`m_sleepy`), und der Aufbau
  gelingt mit Vendor und Pfad, nachdem der RIRB neu gestartet wurde.

- `kernel/tests/hda_test.tmxl`: ein Controller-Modell hinter den Haken
  (Register nach Offset, der CORB von einem Codec aus drei Knoten wie
  QEMUs in den RIRB beantwortet, LPIB vom Test gesetzt): Reset, Codec,
  die Ringe, die gesehenen Verben, Stromdeskriptor und BDL, Stille zum
  Start vorausgefüllt, ein Stück hinter der Link-Position, der Umlauf,
  der Stopp, abgewiesene Starts, die Freigabe, ein Codec ohne
  Ausgangs-Pin.
- `kernel/tests/shell_test.tmxl` 6: 87 Hilfezeilen mit `snd`.
- `scripts/snd-test.ps1` (`tamxos-next`): ein Start mit `/data/hda`,
  die Startzeile und `snd`, ein Video von 150 Testbildern mit
  `sound=lenovo`, dessen Ton der Controller spielt (gespielte Bytes über
  800000, Stille unter 300000), der normale Start ohne Controller.
- Die Lautsprecher des Lenovo probiert der Nutzer, mit `00:1f.3` aus
  den `pci`-Worten des gpu-Satzes genommen.
