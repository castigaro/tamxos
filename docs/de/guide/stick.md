*Deutsche Fassung von [docs/guide/stick.md](../../guide/stick.md); das englische Original ist maßgeblich.*

# Der Live-Stick

TamXOs läuft auf einem echten PC direkt von einem USB-Stick, und die
eigenen Platten des PCs werden nicht verändert. Zieht man den Stick und
startet neu, ist der PC wieder bei seinem eigenen System.

Es gibt zwei Arten von Stick (M52b):

- Ein **Live-Stick**, der Normalfall, hält die Sitzung – Nutzer,
  Einstellungen und Dateien – nur im RAM. Nichts davon wird auf den Stick
  geschrieben, nach einem Neustart oder an einem anderen PC beginnt er
  also frisch.
- Ein **beständiger Stick** behält die Sitzung auf seiner eigenen
  TamFS-Partition, von Start zu Start.

Keiner fragt beim ersten Start nach einem Passwort.

## Was der PC braucht

- UEFI-Firmware mit **ausgeschaltetem Secure Boot** (der TamXOs-Loader ist
  nicht signiert); ein PC mit Legacy-BIOS-Start geht auch.
- Einen USB-Anschluss, von dem die Firmware starten kann, und einen
  Bildschirm.
- Eine USB- oder PS/2-Tastatur; eine Maus ist optional.
- Eine Netzwerkkarte aus der Liste in
  [shell.md](shell.md#netzwerkkarten) für SSH und den Desktop im Browser.
- Für einen Live-Stick RAM für das, was die Sitzung schreibt; zum
  Ausprobieren reichen einige hundert MiB.

Das [Installations-Nachschlagewerk](install.md#läuft-es-auf-meinem-pc)
listet die unterstützte Hardware und was davon schon auf einem echten PC
lief, und die [Einführung](../intro/README.md) führt vom Bauen des
Sticks bis zur Installation von TamXOs.

## Den Stick herstellen

Der Stick wird vollständig überschrieben; sichere vorher, was darauf liegt.
Jeder Stick ab 1 GB geht.

1. Baue das Image auf dem Entwicklungsrechner, im Wurzelverzeichnis des
   Repositorys:

   ```
   seed\target\release\tamxlc.exe stick tamxos.toml
   ```

   Das schreibt `build\tamxos-stick.img`, einen Live-Stick (`wrote
   build\tamxos-stick.img (live stick of 1024 MiB: …)`). Mit
   `--persistent` schreibt es stattdessen einen beständigen Stick
   (`persistent stick of 1024 MiB`). `--size <MiB>` macht es größer,
   mindestens 43; `--active` markiert seinen MBR-Eintrag als aktiv, für
   ein BIOS, das nur eine solche Platte startet, und strenge
   UEFI-Firmware führt den Stick dann nicht mehr auf. Das Image enthält
   keine Schlüssel, Nutzer, Passwörter oder Zertifikate.

2. Schreibe es in einer PowerShell als Administrator:

   ```
   pwsh -File scripts\write-stick.ps1
   ```

   Das Skript listet die USB-Platten (`-List` listet nur), fragt nach der
   Nummer des Sticks und schreibt erst, nachdem diese Nummer ein zweites Mal
   getippt wurde. Es weigert sich bei Platten, die keine USB-Platten sind,
   bei der Platte, von der Windows läuft, und bei Platten über 256 GiB.
   Zum Schluss legt es die Sicherungskopie der Partitionstabelle in die
   letzten Sektoren des Sticks; ohne das bietet UEFI-Firmware den Stick
   nur als Legacy-Gerät an, und der Legacy-Start bringt TamXOs nicht auf
   jedem PC hoch.

3. Um Gast-Sets mitzunehmen (0.70.0), gib dem Skript einen Ordner mit
   ihnen: `pwsh -File scripts\write-stick.ps1 -GuestsFrom <Ordner>`. Es
   legt im freien Platz des Sticks eine exFAT-Partition `TAMXGUEST` an
   und kopiert den Ordner darauf; [guests.md](guests.md#gast-sets-auf-dem-stick)
   sagt, was der Ordner enthält.

## Vom Stick starten

1. Stecke den Stick ein und schalte den PC an.
2. Öffne das Boot-Menü der Firmware (oft F12, F11, F8 oder Esc gleich nach
   dem Einschalten) und wähle den USB-Stick, meist mit Markennamen und
   „UEFI“ aufgeführt.
3. Das Boot-Protokoll läuft über den Bildschirm, bis der Desktop erscheint.

Nennt das Menü den Stick nur ohne „UEFI“, stelle den Boot-Modus der
Firmware auf UEFI oder Auto („Legacy only“ versteckt den UEFI-Eintrag). Auf
dem Legacy-Weg zeigt ein `J` in der linken oberen Ecke, dass das BIOS den
Stick gestartet hat; ein blinkender Cursor ohne `J` heißt, dass es das
nicht getan hat. Nach dem `J` schreibt Stage 2 ihre Schritte darunter
(`stage2: start` bis `stage2: video mode`); die letzte sichtbare Zeile
zeigt, wo ein hängender Start stehen geblieben ist.

Das Boot-Protokoll nennt die Art des Sticks: `kernel: live stick, the
session lives in RAM, up to <N> MiB` oder `kernel: persistent stick`. Ein
Live-Stick formatiert sein TamFS bei jedem Start im RAM, ein beständiger
seine TamFS-Partition beim ersten Start. Jeder macht seinen eigenen
SSH-Host-Schlüssel und sein TLS-Zertifikat, ein Live-Stick bei jedem
Start.

## Der erste Start

Der Startbildschirm zeigt keinen Dialog: Sobald der Desktop steht, öffnet
sich die Sitzung von selbst als Admin `tam`, ohne Passwort, und das
Boot-Protokoll sagt `console: session without a password on the stick`.
Nach `logout` öffnet sie sich wieder von selbst. Die Tastaturbelegung ist
deutsch (`de`); `keymap us` in einer Shell wechselt zu US
([shell.md](shell.md#keymap-usde)). Der Ausschaltknopf und
Strg+Alt+Entf fahren die Maschine herunter
([desktop.md](desktop.md#dialoge-und-der-ausschaltknopf)).

Kein Stick fragt nach einem Passwort oder bietet an, sich zu
verschlüsseln. Solange der Admin des Sticks kein Passwort hat, bleibt
jeder Fernzugang – SSH, der Desktop im Browser, der Viewer – auf einem
echten PC zu. Jeder Start läuft so, solange der Admin kein Passwort hat:
auf einem Live-Stick immer, auf einem beständigen, bis `stick user` dem
Admin ein Passwort gibt. Ein beständiger Stick, dessen Admin ein Passwort
hat, zeigt stattdessen die normale Anmeldung.

## Installieren mit dem Installer

Der Desktop des Sticks hat ein siebtes Symbol, Install (0.69.0). Es
startet ein Programm, das Seite für Seite durch die Installation
führt, mit der Maus oder der Tastatur (Enter geht weiter, Esc zurück,
Tab und Leertaste auf der Seite des Benutzers):

1. **Sprache und Tastatur**: Deutsch oder Englisch, QWERTZ oder QWERTY.
2. **Dieser PC**: UEFI oder BIOS, die Kerne und der Speicher, ob die
   Virtualisierung für Gäste bereit ist, und die BIOS-Einstellung zum
   Einschalten, wenn sie aus ist („Intel Virtualization Technology“,
   und „VT-d“ für eine Grafikkarte im Gast). TamXOs installiert sich
   so oder so; Gäste laufen, sobald die Einstellung an ist, ohne neue
   Installation.
3. **Die Platte**: jede Platte außer dem Stick, mit Größe, Modell und
   Inhalt.
4. **Der Weg**: die ganze Platte, deren Inhalt gelöscht wird, oder
   neben Windows oder Linux auf einem UEFI-PC. Daneben nimmt eine
   freie Lücke, wenn es eine gibt, sonst wird die größte Windows- oder
   Linux-Partition verkleinert; der Installer misst, wie weit, und
   bietet den Platz für TamXOs in Schritten von 4 GiB an. Er nennt, was
   im Weg steht: BitLocker, der Schnellstart oder Ruhezustand von
   Windows, ein ruhendes Linux, ein BIOS-PC (dann geht die Installation
   neben einem anderen System von Hand, siehe
   [dualboot.md](dualboot.md)).
5. **Dein Benutzer**: Name, Passwort zweimal, Verschlüsselung, SSH.
6. **Zusammenfassung**: was gelöscht oder verkleinert wird; der Haken
   muss gesetzt sein.

Dann arbeitet der Installer und endet mit einem Knopf, der den PC neu
startet; vorher den Stick abziehen. Neben einem anderen System nimmt
der nächste Start einmal TamXOs, spätere Starts das andere System wie
bisher, und das Startmenü der Firmware bietet beide an. Der Installer
führt dieselben Befehle aus wie unten; [install.md](install.md) zeigt
sie.

## Der Befehl stick

`stick` zeigt die Art des Sticks und auf einem Live-Stick, wie viel RAM
die Sitzung belegt:

```
tamxos:/# stick
stick: live, the session lives in RAM: 12 MiB of up to 983 MiB
```

oder `stick: persistent, the session lives on the stick`. Der Admin
wechselt die Art mit:

| Befehl | Tut |
| --- | --- |
| `stick persist` | nur Live-Stick: fragt nach einem Nutzernamen und einem Passwort (zweimal), gibt sie dem Admin, kopiert die Sitzung aus dem RAM auf den Stick und macht dort weiter |
| `stick user` | nur beständiger Stick: dieselbe Benennung, ohne Kopie |
| `stick live erase` | nur beständiger Stick: der nächste Start ist live und löscht die TamFS-Partition des Sticks |

Nach `stick persist` oder `stick user` verlangt die Konsole die Anmeldung
mit diesem Namen und Passwort, und die Fernzugänge lassen sich mit
`access` öffnen ([login.md](login.md)), unter der Adresse, die `net`
zeigt. Auf einem beständigen Stick mit Passwort verschlüsselt `encrypt`
seine TamFS-Partition wie auf einer Platte ([disk.md](disk.md#encrypt)).
`stick live erase` verliert jede Datei und jeden Nutzer auf dem Stick;
`stick live` allein erklärt das nur.
[shell.md](shell.md#stick-persistuserlive-erase--admins) hat jede
Antwort.

## Was ein Live-Stick behält

- Das Boot-Protokoll: `BOOTLOG.TXT` auf der EFI-Partition des Sticks, wie
  unten.
- Das Undo-Protokoll von `shrink`, roh in die ungenutzte TamFS-Partition
  des Sticks geschrieben, damit ein Absturz während eines Verkleinerns
  beim nächsten Start noch rückgängig zu machen ist. Auf einem Live-Stick
  kann nur ein Verkleinern zugleich unfertig sein.
- Sonst nichts. Die RAM-Platte belegt Speicher nur für das, was
  geschrieben wird; ein Schreiben scheitert, wenn es die Speicherreserve
  der Admins angreifen würde.

Eine Installation vom Stick nimmt Tastaturlayout, Zeitzone, Rechnernamen
und Bildschirmmodus der Sitzung mit, aber keinen ihrer Nutzer und keine
ihrer Dateien ([install.md](install.md#4-installieren)).

Die Container-Instanzen auf dem Heimserver sind keine Sticks: Sie starten
wie bisher von ihrer Platte mit `tam` und den Schlüsseln der `.env`.

## Das Boot-Protokoll

`BOOTLOG.TXT` im Wurzelverzeichnis der EFI-Partition des Sticks enthält das
Protokoll des letzten Starts, gesichert nach dem Start und erneut, wenn neue
Zeilen hinzukommen. In TamXOs ist es `/boot/BOOTLOG.TXT` (`cat
/boot/BOOTLOG.TXT`); an einem anderen PC erscheint der Stick als kleines
FAT32-Laufwerk mit dieser Datei. Wenn ein Start schiefgeht, sagt diese Datei
oder ein Foto des Bildschirms, wo.

Findet ein PC den Stick nicht, von dem er gestartet ist (etwa weil er
seinen USB-Controller nicht sieht), sagt das Protokoll `kernel: no root
disk`. Die Konsole öffnet dann eine Sitzung ohne Passwort, die nichts
behält, und `bootlog` in ihrer Shell gibt das ganze Protokoll aus,
daneben `disks`, `usb` und `pci` (seit 0.33.1).

## Was der Stick nicht tut

- Er schreibt nicht von selbst auf die eigenen Platten des PCs; `disks`
  listet sie als `gpt`, `mbr` oder `unknown`. Nur `install-disk <dev>
  erase`, von einem Admin getippt, überschreibt eine davon – nie bei einer
  Platte benutzen, deren System erhalten bleiben soll.
- Seine Art erreicht nie ein installiertes System: Ein installiertes
  System hat keinen Stick-Modus, und `stick` antwortet dort `stick: not
  running from a stick of M52b or later`.
- Ein zweiter Stick, der nach dem Start eingesteckt wird, kommt nicht als
  Platte hinzu.
- Sticks mit 4096-Byte-Blöcken und reine UAS-Geräte werden nicht benutzt.
