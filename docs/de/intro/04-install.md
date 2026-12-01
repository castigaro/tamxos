# Teil 4 – Installieren

Bisher lief TamXOs vom Stick. In diesem Teil zieht es auf die Platte des
PCs, damit es ohne den Stick startet. Es gibt zwei Wege:

- **eine ganze eigene Platte** – einfach, aber alles auf dieser Platte
  geht verloren;
- **neben dem System, das schon da ist**, zum Beispiel Debian – TamXOs
  schafft Platz, indem es das Dateisystem von Linux verkleinert, zieht in
  die Lücke, und das Boot-Menü von Linux bietet beide an.

Beides läuft vom Stick, und erst nachdem du den Namen des Ziels ein
zweites Mal getippt hast. **Sichere zuerst die Daten des PCs.** TamXOs
prüft viel, bevor es schreibt, und führt ein Undo-Log, aber nur eine
Sicherung schützt vor einem Fehler in diesen Prüfungen.

## Der Eigentümer des installierten Systems

Das installierte System bekommt einen eigenen Eigentümer: seinen Admin,
mit einem Namen und einem Passwort, die du wählst; `tam` wird nicht mehr
vergeben. Sobald eine Installation schreiben würde, fragt sie:

```
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]:
install-user: bob owns the next install, plain, access ssh
```

Enter beim Namen bricht ab, ohne zu schreiben. Die letzte Frage nennt
die Zugänge, die auf dem installierten System lauschen: `s` für SSH, `w`
für den Web-Desktop, `v` für den Viewer, oder `none`; Enter behält SSH.
Mit `y` bei der Verschlüsselung fragt das installierte System bei seinem
ersten Start nach seiner neuen Platten-Passphrase. `install-user` fragt
dasselbe vorab
([shell.md](../guide/shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)).

Die Installation nimmt nur diese Antworten mit und dazu Tastaturlayout,
Zeitzone, Rechnernamen und Bildschirmmodus der Sitzung – das Passwort als
Hash, nie als Text. Der erste Start des installierten Systems richtet
sich danach ein und fragt sonst nichts; er macht seinen eigenen
SSH-Host-Schlüssel und sein Zertifikat.

## Eine ganze Platte

`disks` zeigt die Platten. Eine Platte im Zustand `blank` kann TamXOs
direkt aufnehmen; jede andere braucht das Wort `erase`, das sie
vollständig überschreibt:

```
tamxos:/# install-disk sd0 erase
install-disk: copying 1024 MiB to sd0
…
install-disk: sd0 holds TamXOs; it boots from the BIOS and from UEFI
```

Vor der Kopie fragt es nach dem Eigentümer, wie oben. Die Kopie nimmt
Bootbereich und Loader des Sticks mit und gibt der Platte ein leeres
Dateisystem von der Größe dessen auf dem Stick; keiner der Nutzer und
keine der Dateien des Sticks kommen mit, und der Rest einer größeren
Platte bleibt ungenutzt. Stick abziehen, neu starten, und der PC startet
TamXOs von seiner Platte, mit der Anmeldung seines Eigentümers.
[disk.md](../guide/disk.md#install-disk-dev-erase) enthält die
Einzelheiten.

## Neben Linux

Das ist der Weg für einen PC, der sein Linux behalten soll. Er braucht
ein Linux, dessen Root ein ext4-Dateisystem ist (wie bei jedem aktuellen
Debian oder Ubuntu), und geht für zwei Arten von PCs:

- eine **MBR-Platte, deren Linux über das BIOS startet** (Debian im
  Legacy-Modus installiert) – so ist der Test-PC des Projekts
  eingerichtet;
- eine **GPT-Platte, deren Linux über UEFI startet** – der übliche
  moderne PC; bisher nur im Emulator getestet.

[dualboot.md](../guide/dualboot.md) zeigt jeden Schritt mit seiner
vollen Ausgabe. Kurz:

1. **Prüfen.** `parts` nennt die Linux-Partition, zum Beispiel `sd0p1`,
   und `ext4 info sd0p1` prüft ihr ganzes Dateisystem. Es liest jeden
   Inode, jedes Verzeichnis und jede Bitmap und endet mit `shrink:
   possible` oder dem Grund, warum nicht. Linux muss sauber
   heruntergefahren worden sein, nicht in den Ruhezustand.

2. **Verkleinern.** Wähle die neue Größe von Linux und lass ihm Platz zum
   Wachsen:

   ```
   tamxos:/# shrink sd0p1 100G
   shrink: sd0p1 from 227953 MiB to 102400 MiB, in whole steps of 2048 MiB; a free gap follows it
   shrink: nothing written; to check and shrink, repeat the command with sd0p1 as its last word
   tamxos:/# shrink sd0p1 100G sd0p1
   …
   shrink: sd0p1 is now 102400 MiB and checks out; the free gap behind it takes TamXOs with install-part
   ```

   Es prüft noch einmal, kopiert, was hinter dem neuen Ende liegt, in
   freie Plätze, schreibt die Metadaten des Dateisystems neu – jeden
   alten Block zuerst ins Undo-Log auf dem Stick –, prüft das Ergebnis
   und kürzt erst dann die Partition. Hält der PC mittendrin an, meldet
   es der nächste Start des Sticks, und `shrink undo sd0p1` stellt alles
   wieder her.

3. **Linux einmal ansehen.** Stick abziehen, Linux starten, sehen, dass
   es läuft wie vorher, sauber herunterfahren und den Stick wieder
   starten.

4. **Einziehen.** `install-part sd0 32G` zeigt den Plan für eine
   TamXOs-Partition von 32 GiB in der Lücke (`rest` nimmt sie ganz); mit
   dem Namen der neuen Partition als letztem Wort wiederholt, fragt es
   wie oben nach dem Eigentümer und schreibt:

   ```
   tamxos:/# install-part sd0 32G sd0p3
   user name on the installed system (Enter to stop): bob
   …
   install-part: sd0p3 holds TamXOs; add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
   menuentry "TamXOs" {
       insmod part_msdos
       insmod chain
       set root=(hd0,msdos3)
       chainloader +1
   }
   ```

   Auf einer GPT-Platte sieht der Eintrag anders aus, und der Loader
   kommt auf die EFI-Systempartition der Platte; unter UEFI trägt sich
   TamXOs außerdem ins Boot-Menü der Firmware ein.

5. **GRUB Bescheid geben.** In Linux als root den ausgegebenen Block an
   `/etc/grub.d/40_custom` anhängen und `update-grub` ausführen:

   ```
   sudo tee -a /etc/grub.d/40_custom <<'EOF'
   menuentry "TamXOs" {
       insmod part_msdos
       insmod chain
       set root=(hd0,msdos3)
       chainloader +1
   }
   EOF
   sudo update-grub
   ```

6. **Starten.** Beim nächsten Start listet GRUB TamXOs unter Linux. Der
   erste Start von der Platte formatiert die Partition von TamXOs, legt
   den Eigentümer an und fragt nichts – nur nach der neuen
   Platten-Passphrase, wenn du Verschlüsselung gewählt hast. Dann meldest
   du dich mit Name und Passwort des Eigentümers an. Linux bleibt der
   Standard-Eintrag von GRUB.

## Auf dem neuesten Stand halten

Ein installiertes TamXOs baut sich selbst. Kopiere die neuen Quellen
darauf, führe in seiner Shell `build tamxos.toml` und `install
tamxos.img` aus, dann `reboot`; das
[Installations-Nachschlagewerk](../guide/install.md#tamxos-auf-dem-pc-aktualisieren)
listet die Befehle. `install` schreibt nur dorthin, wovon diese
Installation startet; neben Linux fasst es die Partitionen von Linux nie
an.

## Wieder entfernen

TamXOs beschränkt sich auf seine eigene Partition, seinen GRUB-Eintrag
und auf einer GPT-Platte seinen Ordner `\EFI\TamXOs` und seinen Eintrag
in der Firmware. Es zu entfernen heißt, diese in Linux zu löschen; das
[Installations-Nachschlagewerk](../guide/install.md#tamxos-wieder-entfernen)
listet die Schritte, auch wie Linux den Platz zurückbekommt.

## Was du jetzt hast

TamXOs auf deinem PC, gestartet von seiner eigenen Platte oder aus GRUB
neben Linux, aktualisiert von sich selbst. Das
[Benutzerhandbuch](../guide/README.md) beschreibt, was du damit machen
kannst, und [der Kurs](../course/README.md) bringt die Sprache bei, um
Programme und Kernel-Befehle dafür zu schreiben.
