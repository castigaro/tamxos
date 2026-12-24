*Deutsche Fassung von [docs/guide/desktop.md](../../guide/desktop.md); das englische Original ist maßgeblich.*

# Der Desktop

Der Desktop ist ein Bildschirm in der Größe, die der Modus der Firmware
gibt (M39, seit 0.39.0 bis 4096×2400; ab einer Breite von 1600 Pixeln
wird jedes Pixel doppelt so groß gezeichnet, aus 1920×1080 wird so ein
Desktop von 960×540 und aus einem 4K-Bildschirm von 3840×2160 einer von
1920×1080, mit Glyphen von 16×16, M41), mit einer Statusleiste oben und Fenstern darunter: Shell-Fenster mit je einer eigenen Shell und
Dialoge. Er wird an drei Stellen gezeigt: im Browser, im nativen Viewer und auf dem eigenen
Bildschirm der Maschine. Alle drei sehen dasselbe Bild.
[login.md](login.md) erklärt, wie sich der Browser und der native Viewer
anmelden. Diese Seite behandelt das Fenster, den lokalen Bildschirm und wie
sich alle eine Sitzung teilen.

## Die Statusleiste

Von links nach rechts zeigt die Statusleiste:
- die Version;
- das Feld der lokalen Anmeldung (siehe unten);
- die Zeit seit dem Start in Stunden und Minuten, wie `uptime -h` sie
  druckt;
- die Uhrzeit, `HH:MM` in der Ortszeit von `timezone`
  ([shell.md](shell.md#timezone-zoneoffset-l--admins)), oder `--:--`, solange
  die Uhr der Maschine kein Datum zeigt;
- die Knöpfe der minimierten Fenster ([Fenster](#fenster));
- der Name der Maschine ([shell.md](shell.md#hostname-name--admins)) und ihre IP-Adresse;
- den Knopf der Lautstärke, einen Lautsprecher, durchgestrichen, solange
  der Ton stumm ist (1.20.0, [Die Lautstärke](#die-lautstärke));
- den Knopf der Fensterliste, drei Balken (M66, [Die Fensterliste](#die-fensterliste));
- den Ausschaltknopf ([Dialoge und der Ausschaltknopf](#dialoge-und-der-ausschaltknopf)).

Auf einem Handy ([Auf einem Handy](#auf-einem-handy)) zeigt die Leiste
nur die Uhrzeit links und die drei Knöpfe rechts.

Ein Knopf eines minimierten Fensters, dessen Titel nicht zwischen
Uhrzeit und Adresse passt, zeigt den Titel gekürzt (1.20.0).

## Fenster

Eine Sitzung beginnt mit einem leeren Desktop: die Symbole `Shell`,
`Files`, `Edit`, `View`, `Calc` und `Clock` oben links und sonst nichts. Enter oder ein Doppelklick auf das
erste Symbol öffnet ein Shell-Fenster in der Bildschirmmitte; jedes
weitere öffnet sich etwas weiter rechts und unten, bis zu einem Fenster pro 256 MiB RAM zugleich,
8 bis 32 (M56a). Jedes
Shell-Fenster hat eine eigene Shell, die als Nutzer der Sitzung läuft.
Ein Doppelklick auf `Files` startet den Dateimanager
([filemanager.md](filemanager.md)), einer auf `Edit` den Editor
([editor.md](editor.md)), und die auf `View`, `Calc` und `Clock` den
Betrachter, den Rechner und die Uhr ([programs.md](programs.md)),
jeweils als Nutzer der Sitzung. Auf einer Platine mit Bluetooth-Chip,
dem Raspberry Pi, und an einem PC mit einem USB-Bluetooth-Adapter, der
bei seinem Start steckt, folgt das Symbol `Blue-tooth` und startet das
Programm Bluetooth ([pi.md](pi.md#bluetooth-geräte), M125). Ihre eigenen Verknüpfungen folgen
darauf (M65b): `shortcut add Hello start /programs/hello.tmxl` in
einer Shell setzt ein Symbol `Hello` mit einem `H` auf den Desktop, und
ein Doppelklick darauf startet das Programm wie die festen Symbole.
Jeder andere Befehl und ein Start, der scheitert, öffnet ein neues
Shell-Fenster, das ihn ausführt, sodass seine Ausgabe zu lesen ist und
`exit` es schließt; `shortcut add GPU vm start gpu` ist die andere, die
der Lenovo braucht.
Ein Name darf bis zu 32 Zeichen lang sein, mit Leerzeichen in
doppelten Anführungszeichen: `shortcut add "TamX Invaders" ...`
beschriftet sein Symbol in zwei Zeilen, `TamX` und `Invaders`; eine
Zeile fasst acht Zeichen, und ein Name, der für zwei zu lang ist, endet
auf `..`. Eine Verknüpfung kann statt ihres Buchstabens ein Bild von
bis zu 30 × 30 Pixeln zeigen, `shortcut icon <Name> <Datei>`. Bis zu
32, abgelegt in `.shortcuts` in Ihrem Home, gelistet mit
`shortcut`, entfernt mit `shortcut rm <Name>`
([shell.md](shell.md#shortcut-add-name-befehl--icon-name-datei--rm-name)); die Symbole
ändern sich sofort, so viele, wie der Bildschirm breit genug ist.

Der Desktop selbst legt Verknüpfungen an, ändert und löscht sie, wie
andere Desktops es tun (1.1.0). Die rechte Maustaste auf freier Fläche
öffnet ein Menü mit `new shortcut...`: Ein Formular fragt nach Name,
Befehl und auf Wunsch einem Bild (ein Pfad ab Ihrem Home oder ab der
Wurzel); Tab geht von Feld zu Feld, Enter im Bildfeld oder `OK`
speichert, und das neue Symbol steht dort, wo die rechte Taste
gedrückt wurde. Die rechte Taste auf einem Symbol bietet `open` und,
für eine Verknüpfung, `edit...` mit demselben Formular und `delete`.
Ein Klick auf ein Symbol gibt dem Desktop die Tastatur, bis ein Fenster
angeklickt wird: Entf fragt dann, ob die gewählte Verknüpfung gehen
soll, Enter öffnet das Symbol. Jedes Symbol lässt sich mit der Maus in
eine andere Zelle des Rasters ziehen; auf ein anderes Symbol
fallengelassen, tauschen die beiden die Plätze. Die Plätze bleiben in
`.desktop` in Ihrem Home, eine Zeile je Symbol, sodass der Desktop
beim nächsten Anmelden gleich aussieht.

Der leere Desktop hört auch auf die Tastatur, wie auf anderen Systemen:
Tab geht zum Ausschaltknopf in der Statusleiste, dann weiter durch die
Symbole, Umschalt+Tab zurück; die Pfeiltasten wandern zwischen den
Symbolen; Enter oder die Leertaste öffnet das Gewählte, Esc lässt es
los. Ein gewähltes Symbol hat einen orangen Rand, ein gewählter
Ausschaltknopf erscheint invertiert. Enter ohne Auswahl öffnet ein
Shell-Fenster.

- **Die Titelleiste** zeigt den Namen und an ihrem rechten Ende drei
  Knöpfe: minimieren, maximieren und schließen. Das Fenster mit der
  Tastatur hat die hellere Titelleiste; ein Klick irgendwo in ein
  Fenster holt es nach vorn und gibt ihm die Tastatur.
- **Verschieben**: die Titelleiste mit der linken Maustaste ziehen. Das
  Fenster bleibt ganz auf dem Bildschirm und unterhalb der Statusleiste.
- **Größe ändern**: die Leiste unter dem Text ziehen, die mit dem
  orangen Griff an ihrem rechten Ende. Die linke obere Ecke bleibt, wo
  sie ist: je 8 Pixel horizontaler Weg kommt eine Spalte hinzu oder
  fällt weg, je 10 Pixel vertikaler Weg eine Zeile, von 20×5 bis zu dem,
  was auf den Bildschirm passt. Maximieren füllt den Bildschirm unter
  der Statusleiste; der Knopf noch einmal stellt das Fenster zurück.
- **Text bei Größenänderung**: Der Text bleibt, wo er war. Ein
  schmaleres Fenster schneidet lange Zeilen ab; es bricht sie nicht neu
  um. Ein niedrigeres Fenster wirft oben Zeilen weg, sodass die Zeile
  mit dem Cursor sichtbar bleibt.
- **Minimieren** nimmt das Fenster vom Desktop und legt einen Knopf mit
  seinem Namen in die Statusleiste; ein Klick darauf holt es zurück.
- **Schließen** oder `exit` in seiner Shell beendet diese Shell und
  schließt das Fenster; die Sitzung läuft weiter, auch ohne Fenster.
- **Tasten**: Alt+Tab holt das unterste Fenster nach vorn, eins nach dem
  anderen; Alt+F4 schließt das vordere Fenster. Strg+Alt+F9 öffnet ein
  neues Shell-Fenster über allem, auch wenn ein Dialog die Tastatur
  hält oder jedes Fenster geschlossen ist. Strg+Alt+Entf (die Taste
  Entf oder die des Ziffernblocks) öffnet das Ausschaltmenü
  ([Dialoge und der Ausschaltknopf](#dialoge-und-der-ausschaltknopf)).
  Browser und nativer Viewer senden Strg+Alt+F9 ebenfalls; Alt+Tab und
  Alt+F4 bleiben dort beim Host, stattdessen dient die Maus.
- **Zurückblättern**: Jedes Terminal behält die letzten 1000 Zeilen, die
  oben hinausgelaufen sind. Umschalt+Bild auf und Umschalt+Bild ab
  blättern seitenweise darin, Strg+Pos1 geht zur ältesten Zeile und
  Strg+Ende zurück ans Ende; das Mausrad bewegt drei Zeilen je Raste.
  Solange die Ansicht zurückgeblättert ist, zeigt eine schmale orange
  Marke am rechten Rand des Fensters, wo sie steht, und der Cursor ist
  nicht zu sehen. Neue Ausgabe oder eine getippte Taste bringt die
  Ansicht ans Ende zurück. Die Zeilen gehen mit dem Fenster.
- **Kopieren und Einfügen** (M65): Mit der linken Maustaste über den
  Text eines Shell-Fensters ziehen, um ihn auszuwählen; die gewählten
  Zellen erscheinen invertiert, und das Loslassen kopiert sie in die
  Zwischenablage, die Zeilen ohne ihre Leerzeichen am Ende und mit
  einem Zeilenumbruch dazwischen. Die nächste Taste, neue Ausgabe oder
  ein Klick beendet die Auswahl. Umschalt+Einfg tippt die
  Zwischenablage in das Shell-Fenster; Programme lesen sie ebenfalls
  bei Umschalt+Einfg und füllen sie über `sys_clip_put`
  ([shell.md](shell.md#programme)), der Editor mit Strg+C. Im Browser
  ist die Zwischenablage mit der Ihres Rechners verbunden: Was Sie auf
  dem Desktop oder im Editor kopieren, landet in der Zwischenablage
  des Browsers (über reines HTTP, oder wenn der Browser erst einen
  Klick verlangt, erscheint ein Knopf `copy` in der Leiste, und ein
  Klick erledigt es), und Strg+V oder das Einfügen des Browsers bringt
  die Zwischenablage Ihres Rechners in das oberste Fenster, bis zu
  4 KiB auf einmal. Der native Viewer macht noch nicht mit.

### Programmfenster

Ein mit `start` gestartetes Programm kann ein eigenes Fenster öffnen
([shell.md](shell.md#programme)): seine Pixel, vom Programm gezeichnet,
unter einer Titelleiste mit zwei Knöpfen, minimieren und schließen. Das
Fenster öffnet sich vorn, etwas weiter rechts und unten als das letzte,
und wird wie ein Shell-Fenster an der Titelleiste verschoben. Ein
Programm, das sich neu anordnen kann, wie Files und Edit, hat auch den
Maximieren-Knopf: Er füllt den Bildschirm unter der Statusleiste, wie
groß er auch ist (M56b), und ein zweiter Klick stellt es zurück (M46). Seit
0.58.0 kann das jedes Programm des Systems (M66), in der Form, die der
Bildschirm hat: Ein Programm darf jede Größe annehmen, deren Fläche
seine Pixel fassen. Seit 1.3.0 darf ein solches Programm auch den ganzen
Bildschirm ohne Rahmen und Statusleiste nehmen, wie TamX Invaders auf
F11 (M82); Alt+Tab oder ein anderes Fenster davor beendet es. Andere
Programme behalten die Größe ihrer Pixel.
Die Tasten des vorderen Fensters, die Maus in seinem Inhalt (Drücken,
Bewegen, Loslassen und das Rad) und der Wechsel des Fokus erreichen das
Programm als Ereignisse. Der Schließknopf und Alt+F4 schicken ihm das
Schließ-Ereignis; ein Programm, das nicht von selbst endet, wird eine
Sekunde später beendet. Endet das Programm, von selbst oder durch
`kill`, verschwindet sein Fenster. Das Fenster gehört zur Sitzung: Ein
Programm eines anderen Nutzers öffnet keines, es sei denn, der Nutzer ist
Admin, und `logout` beendet die Programme, die Fenster hatten.

## Die Fensterliste

Der Knopf mit drei Balken links vom Ausschaltknopf (M66) listet die
Fenster der Sitzung, auch die minimierten, bis zu sechs, dann `desktop`
und `cancel`. Wer ein Fenster wählt, wird gefragt, was damit geschehen
soll: `switch to` holt es nach vorn, auch aus der Leiste der minimierten
Fenster; `end` beendet es sofort, ein Programm wie `kill`, ohne es
vorher zu fragen, ein Shell-Fenster wie `exit`; `cancel` lässt es, wie
es ist. `desktop` minimiert alle Fenster, sodass die Symbole zu sehen
sind.

## Auf einem Handy

Ein Handy, das sich am Browser-Desktop anmeldet (M66,
[login.md](login.md)), gibt dem Desktop die Form des Handys: Der
Bildschirm zieht in den Speicher, mit Breite und Höhe des Handys
geteilt durch eine Skala von 1,5, sodass Text und Symbole etwa so groß
sind wie in anderen Apps, und das Bild füllt das Handy ohne Zoomen und
Schieben. Dann:

- füllt jedes Fenster den Bildschirm unter der Leiste: Ein Shell-Fenster
  öffnet sich maximiert und bleibt es, ein Programm nimmt sofort den
  ganzen Raum;
- öffnet ein Symbol mit einem Tippen; Symbole, die nicht in eine Reihe
  passen, kommen in die nächste;
- wechselt der Knopf der Fensterliste zwischen den Fenstern und beendet
  sie;
- gibt ein Drehen des Handys oder das Öffnen seiner Tastatur dem
  Bildschirm die neue Form, und jedes Fenster folgt;
- zeigt der Monitor den Anmeldebildschirm, da der Desktop an einem
  Ort zugleich ist (0.67.0, [Ein Ort zugleich](#ein-ort-zugleich)), und
  ein Browser auf einem PC sieht den Desktop des Handys.

Der Desktop bleibt der des Handys, bis das Handy sich abmeldet
(0.67.0), ein Browser mit Maus sich anmeldet oder ein Admin `screen
phone off` tippt
([shell.md](shell.md#screen-bxhautophone-bxhoff)); dann kehrt jedes Fenster
zu seiner früheren Größe zurück. Die Programme ordnen sich für den
schmalen Bildschirm an: Files zeigt eine Seite und Edit den Baum oder
den Text, eins nach dem anderen, die Knöpfe von Calc wachsen.

## Die Lautstärke

Der Lautsprecher in der Statusleiste öffnet den Dialog „volume“: den
Pegel von 0 bis 100, dahinter `muted`, solange der Ton aus ist, und die
Knöpfe louder, quieter, mute (unmute, solange stumm) und close. Lauter
und leiser ändern den Pegel um zehn, lauter beendet auch die
Stummschaltung, und der Dialog kommt mit dem neuen Pegel wieder, bis
close. Die Lautstärke gilt für alles, was die Lautsprecher der Maschine
spielen, über HD Audio oder eine USB-Soundkarte, und bleibt über
Neustarts, wie auch `volume` in der Shell sie setzt
([shell.md](shell.md#volume-0-100updownmuteunmute)). Im Web-Desktop und
im nativen Viewer gilt die Lautstärke des Browsers oder des eigenen
Rechners; der Lautsprecher setzt die der Maschine (1.20.0).

## Dialoge und der Ausschaltknopf

Der Ausschaltknopf am rechten Ende der Statusleiste öffnet ein Menü:
abmelden, neu starten, herunterfahren, abbrechen. In einer Sitzung sind
Neu starten und Herunterfahren für Admins und fragen in einem zweiten
Dialog noch einmal; Abmelden beendet die Sitzung wie `logout`. Auf dem
Startbildschirm, wenn niemand angemeldet ist, wirkt der Knopf ebenso:
Jeder an der Maschine darf sie neu starten oder herunterfahren, wieder
nach einer zweiten Frage, und Abmelden ist ausgegraut. Das
Boot-Protokoll sagt dann `kernel: reboot requested by the start screen`
oder `kernel: power off requested by the start screen`.

Strg+Alt+Entf auf der eigenen Tastatur der Maschine, mit der Taste Entf
oder der des Ziffernblocks, öffnet überall dasselbe Menü – auf dem
Startbildschirm und in einer Sitzung –, sodass sich auch eine Maschine
ohne funktionierende Maus sauber herunterfahren lässt. Solange das Menü
auf dem Startbildschirm offen ist, nimmt es die Tasten statt des Logins.

Ein Dialog hält
Tastatur und Maus, bis er beantwortet ist: Hoch, Runter und Tab wechseln
zwischen seinen Knöpfen, Enter wählt, Esc bricht ab, und ein Klick auf
einen Knopf wählt ihn.

## Der lokale Bildschirm

Auf einem PC erscheint der Desktop auf dem angeschlossenen Monitor, und eine
PS/2- oder USB-Tastatur und -Maus bedienen ihn
([shell.md](shell.md#usb-geräte)). Im Container vertritt das Display von
QEMU den Monitor, und die emulierte PS/2-Tastatur und -Maus von QEMU vertreten die
echten. Das Display ist nur vom Server selbst erreichbar, deshalb geht es
über einen SSH-Tunnel:

```
ssh -L 5910:127.0.0.1:5910 <server>
```

Solange der Tunnel offen ist, einen beliebigen VNC-Viewer auf
`localhost:5910` richten. `tamxos-next` benutzt an beiden Stellen 5911
statt 5910. Das Display hat kein eigenes Passwort; der Tunnel schützt es.

**F12** auf der lokalen Tastatur legt jederzeit das Boot-Protokoll über
den Desktop, angemeldet oder nicht, mit neuen Zeilen, sobald sie kommen;
F12 noch einmal oder Esc bringt den Desktop zurück. Solange das
Protokoll zu sehen ist, bewirken andere Tasten und die lokale Maus
nichts.

Nimmt ein Gast die Grafikkarte, auf der TamXOs zeichnet (`vm start …
pci` in [shell.md](shell.md)), wie auf einem PC, dessen einzige Karte
an den Gast geht, gibt TamXOs seinen Bildschirm frei (0.50.0): Der
Desktop läuft mit seinen Fenstern und seiner Sitzung im Speicher weiter,
erreichbar über den Browser und den nativen Viewer, und seit M69 legt
der Dienst des Gasts dieses Bild zurück auf den Monitor (`screen` sagt
`released to a guest, shown by guest <id>`), sodass die lokale Tastatur
und Maus ihn bedienen wie zuvor. Endet der Gast, bleibt der Monitor bis
zum nächsten Start dunkel.

### Ein Ort zugleich

Seit 0.67.0 ist der Desktop an dem Ort, der sich zuletzt angemeldet
hat. Solange ein Browser oder der native Viewer ihn hat, zeigt der
Monitor den Anmeldebildschirm (die Leiste, das Logo und den
Login-Dialog; `screen` sagt `the login screen shows while 1 viewer has
the desktop`), und ein im Browser geöffnetes Video ist dort weder zu
sehen noch zu hören. Eine Anmeldung am Monitor übernimmt den Desktop:
Jeder Viewer wird abgemeldet (seine Seite sagt `the local screen took
the desktop`), und die Sitzung mit ihren Fenstern geht am Monitor
weiter. Umgekehrt sperrt ein Browser, der sich anmeldet, während am
Monitor jemand angemeldet ist, den Monitor, der wieder den
Anmeldebildschirm zeigt, und die Sitzung geht im Browser weiter. Meldet
sich der letzte Viewer ab, zeigt der Monitor wieder den Desktop. Tasten
am Monitor gehen währenddessen an seinen Login-Dialog; die Maus ruht.

### Anmelden am lokalen Bildschirm

Solange niemand angemeldet ist, zeigt der Bildschirm den
Startbildschirm: das TamXOs-Logo, die Version, unten die Adresse der
Maschine mit ihrem Namen davor und in der Mitte den Login-Dialog. Auf
einem Stick, dessen Admin kein Passwort hat, gibt es keinen Dialog: Die
Sitzung öffnet sich von selbst, sobald der Desktop steht, und nach
`logout` wieder ([stick.md](stick.md#der-erste-start)).
Tasten am lokalen Bildschirm gehen an den Login, bis sich dort jemand
anmeldet, auch solange in einem Browser eine Sitzung offen ist, deren
Desktop der Monitor nicht zeigt (0.67.0); die Maus wirkt auf den
Login-Dialog des Startbildschirms.

1. Enter drücken. Das Feld `user` des Dialogs nimmt die Tastatur.
2. Den Nutzernamen tippen und Tab oder Enter drücken.
3. Das Feld `password` zeigt je getipptem Zeichen ein Sternchen. Enter
   drücken oder `log in` anklicken.
4. Der Startbildschirm weicht dem Desktop, und die Tasten gehen an ihn:
   Enter öffnet ein Shell-Fenster ([Fenster](#fenster)).

Tab wechselt zwischen Name und Passwort, ein Klick auf ein Feld ebenso.
Die Belegung ist die, die `keymap` gespeichert hat
([Die Tastaturbelegung](#die-tastaturbelegung)); der Login ändert sie
nicht. Esc bricht ab, Backspace korrigiert. Ein falscher Name oder ein falsches Passwort
zeigt zwei Sekunden lang `login incorrect` im Dialog; in dieser Zeit
getippte Tasten werden verworfen. Ein Nutzer ohne Passwort kann sich am
lokalen Bildschirm nicht anmelden. Hält jemand anderes den Desktop, sagt
der Dialog `desktop in use` (siehe die Regeln unten).

Läuft eine aus einem Browser oder dem nativen Viewer geöffnete Sitzung,
zeigt der Bildschirm diesen Desktop, und die lokale Anmeldung geht
stattdessen über das Feld der Statusleiste: Enter, `login: `, der Name,
`password: `, das Passwort.

### Die Tastaturbelegung

TamXOs macht aus den Tasten Zeichen mit einer Belegung: `de` (deutsch,
die Voreinstellung seit 0.29.1) oder `us`. Ein Admin setzt sie mit
`keymap us`
([shell.md](shell.md#keymap-usde)). Bei `de` gehen die Umlaute, `ß`,
`§`, `°` und mit AltGr `²`, `³` und `µ` als UTF-8 an die Shell und die
Programme (M41); AltGr liefert außerdem `@ { [ ] } \ ~ |`. Der
Zeichensatz hat neben ASCII die Latin-1-Zeichen, Text in UTF-8 erscheint
also mit seinen Umlauten und Akzenten; ein Zeichen jenseits von Latin-1
wie `€` bleibt erhalten, erscheint aber als `?`, und die Taste für `€`
ergibt nichts. Manche
VNC-Viewer senden Tasten statt Zeichen, andere Zeichen; kommen die Zeichen
falsch an, die andere Belegung versuchen.

## Die Sitzung

Es gibt eine Desktop-Sitzung. Sie gehört dem Nutzer, der sich zuerst
angemeldet hat, aus einem Browser, einem nativen Viewer oder am lokalen
Bildschirm.

- Wer sich sonst noch anmeldet, muss derselbe Nutzer oder ein Admin sein.
  Ein Admin, der beitritt, tippt mit den Rechten des Besitzers in dessen
  Terminal.
- Die Sitzung endet, wenn der letzte Browser oder native Viewer geht und am
  lokalen Bildschirm niemand angemeldet ist. Das Terminal wird dann
  geleert.
- Eine Anmeldung am lokalen Bildschirm gilt bis `logout`.
- `logout` im Terminal beendet die Sitzung sofort für alle:
  - das Terminal wird geleert;
  - Browser zeigen ihr Anmeldeformular mit `logout ended the session`;
  - der native Viewer zeigt `(logged out)` im Titel und verbindet sich
    nicht mehr;
  - der lokale Bildschirm wird gesperrt.
- `exit` im Terminal startet nur eine frische Shell für denselben Nutzer.

Da alle drei Stellen dasselbe Bild zeigen, sieht, wer an der Maschine
steht, eine Sitzung, die aus einem Browser geöffnet wurde. Hineintippen
kann er nicht, ohne sich anzumelden.
