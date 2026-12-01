# Neben Debian

TamXOs kann auf der internen Platte eines PCs neben dem Linux-System
liegen, das schon darauf ist, und von dort ohne den Live-Stick starten.
Debians GRUB-Menü bietet dann beide an: Debian bleibt sein erster
Eintrag, TamXOs kommt darunter. Diese Seite beschreibt den Weg für eine
Platte mit MBR-Partitionstabelle, deren Linux über das BIOS startet, die
Aufteilung eines im Legacy-Modus installierten Debian; [ein PC, der über
UEFI startet](#auf-einem-uefi-pc-mit-gpt-platte), folgt denselben
Schritten mit wenigen Unterschieden, und [ein PC mit
Windows](#neben-windows) ebenso, mit `ntfs info` für sein NTFS-Volume.
Der Entwurf steht in [m24-design.md](../kernel/m24-design.md) und
[m30-design.md](../kernel/m30-design.md).

## Bevor es losgeht

Prüfe zuerst, ob TamXOs mit der Platte und ihrem Dateisystem umgehen
kann: Das [Installations-Nachschlagewerk](install.md#die-platte-neben-einem-anderen-system)
listet die Partitionstabellen, Startarten und Dateisysteme, und welche
davon auf einem echten PC getestet sind.

- Sichere die Daten des anderen Systems. TamXOs prüft jede Prüfsumme,
  bevor es etwas ändert, und führt ein Undo-Log, aber nur eine Sicherung
  schützt vor einem Fehler darin.
- Fahre das andere System sauber herunter; versetze es nicht in den
  Ruhezustand. Ein Dateisystem, das Linux nicht sauber ausgehängt hat,
  wird abgelehnt.
- Die Platte braucht einen freien primären Platz in ihrem MBR. Debians
  übliche Aufteilung belegt zwei: seine Root und die erweiterte
  Partition mit dem Swap.
- Für den GRUB-Eintrag brauchst du root im anderen System (`su -` oder
  `sudo`).

## 1. Den Stick starten und die Platten ansehen

Schreibe einen Stick mit dieser Version ([stick.md](stick.md)), starte
den PC davon und starte die Sitzung mit Enter. `parts` zeigt die
Platten:

```
tamxos:/# parts
sd0 ahci 228936 MiB mbr signature 1a2b3c4d
  sd0p1 2048-466862079 227953 MiB linux active ext4 label "" uuid 0f1e…
  sd0p2 466864126-468860927 975 MiB extended
  sd0p5 466864128-468860927 975 MiB swap swap
  free primary slots: 3 4
ub0 usb 1024 MiB root gpt disk 5c0a…
…
```

Die interne Platte ist die mit `mbr`; der Stick ist `root`. Eine Zeile
`free …` bedeutet, dass es schon eine Lücke gibt; dann geht es mit
Schritt 4 weiter.

## 2. Debians Dateisystem prüfen

`ext4 info` liest das ganze Dateisystem, prüft es und sagt, wie klein es
werden kann. Es schreibt nichts:

```
tamxos:/# ext4 info sd0p1
…
  check: every checksum matches and every block has one owner
  smallest size: 22528 MiB, in steps of 2048 MiB
  shrink: possible
```

Ein abgelehntes Dateisystem nennt den Grund, zum Beispiel ein Journal,
das nach dem Ausschalten von Linux noch eine Wiederherstellung braucht;
dann Linux einmal starten, herunterfahren und es noch einmal versuchen.

## 3. Die Lücke schaffen

`shrink` nimmt die neue Größe von Debians Partition und zeigt zuerst
seinen Plan:

```
tamxos:/# shrink sd0p1 60G
shrink: sd0p1 from 227953 MiB to 61440 MiB, in whole steps of 2048 MiB; a free gap follows it
shrink: nothing written; to check and shrink, repeat the command with sd0p1 as its last word
```

Lass Debian Platz zum Wachsen; 20 GiB für TamXOs sind reichlich. Dann
wiederhole den Befehl mit dem Namen der Partition:

```
tamxos:/# shrink sd0p1 60G sd0p1
…
shrink: sd0p1 is now 61440 MiB and checks out; the free gap behind it takes TamXOs with install-part
```

Das Verkleinern prüft das Dateisystem noch einmal, verschiebt, was
hinter dem neuen Ende liegt, in freie Plätze, schreibt die Metadaten mit
einem Undo-Log auf dem Stick neu, prüft das Ergebnis und kürzt erst dann
die Partition. Auf einer großen Platte dauert es einige Minuten. Hält der
PC mittendrin an, meldet der nächste Start des Sticks `shrink:
unfinished on sd0p1, run shrink undo sd0p1`; `shrink undo sd0p1` stellt
das Dateisystem dann so her, wie es war, und das Verkleinern kann neu
beginnen.

## 4. In die Lücke installieren

`install-part` zeigt zuerst seinen Plan und schreibt nichts:

```
tamxos:/# install-part sd0 rest
install-part: new partition sd0p3 (slot 3, type 0x7f) at sectors 125831168-466862079, …
install-part: nothing written; to go ahead, repeat the command with sd0p3 as its last word
```

Statt `rest` lässt eine Größe wie `20G` den Rest der Lücke frei. Prüfe
den Plan und wiederhole den Befehl dann mit dem Namen der neuen
Partition. Bevor er schreibt, fragt er nach dem Eigentümer des
installierten Systems: einem Nutzernamen, zweimal seinem Passwort, ob
die Platte verschlüsselt werden soll und welche Fernzugänge offen sein
sollen (Enter behält SSH). Enter beim Namen bricht ab, ohne zu
schreiben. Der Name ist frei; `tam` wird nicht mehr vergeben:

```
tamxos:/# install-part sd0 rest sd0p3
user name on the installed system (Enter to stop): bob
password for bob:
retype new password:
encrypt the disk? its first start asks for the passphrase [y/N]: n
remote access of the installed system, s w v or none [s]:
install-user: bob owns the next install, plain, access ssh
…
install-part: sd0p3 holds TamXOs; add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
```

Notiere den Eintrag; er nennt die Partition über ihre Nummer. In einem
einmaligen `ssh host "install-part …"` lässt sich kein Passwort
abfragen; benenne den Eigentümer dann zuerst mit `install-user <name>
<hash>`
([shell.md](shell.md#install-user-name-hash-encrypt-ssh-web-viewer-none--admins)).

## 5. Den Eintrag in GRUB ergänzen

Zieh den Stick ab und starte das andere System wie gewohnt. Hänge als
root den Eintrag an `/etc/grub.d/40_custom` an und aktualisiere GRUB:

```
su -
nano /etc/grub.d/40_custom
update-grub
```

## 6. TamXOs starten

Beim nächsten Start führt GRUBs Menü TamXOs unter Debian auf. Wähle es
mit den Pfeiltasten und Enter. Der erste Start liest den
Einrichtungsblock, den `install-part` hinterlassen hat, formatiert die
TamFS-Partition, legt `/etc/users` mit dem Eigentümer als Admin an,
übernimmt Tastaturlayout, Zeitzone, Rechnernamen und Bildschirmmodus der
Stick-Sitzung, öffnet die gewählten Fernzugänge und fragt nichts – außer
zweimal nach der neuen Platten-Passphrase, wenn du Verschlüsselung
gewählt hast. Dann zeigt der Desktop die Anmeldung: Name und Passwort
des Eigentümers. Das Boot-Protokoll steht in `/var/log/BOOTLOG.TXT`,
weil die Platte keine EFI-Systempartition für TamXOs hat.

Aus TamXOs zeigt `mount sd0p1 debian` Debians Dateien zum Lesen und
Schreiben unter `/mnt/debian`, und `cp` kopiert sie nach TamFS oder auf
einen USB-Stick und zurück ([shell.md](shell.md#mount-partition-name-keep)); `mount sd0p1
debian keep` hängt sie bei jedem Start wieder ein.

## 7. TamXOs ohne Auswahl starten

GRUB startet seinen ersten Eintrag, Debian, solange nichts anderes
gesagt ist. Damit TamXOs das System ist, das von selbst startet, setze in
Debian als root `GRUB_DEFAULT=saved` in `/etc/default/grub` (Debians
eigene Voreinstellung ist `0`) und dann:

```
update-grub
grub-set-default TamXOs
```

GRUB hält die Wahl in `/boot/grub/grubenv`. Debian bleibt für die fünf
Sekunden im Menü, bevor TamXOs startet; es einmal zu wählen ändert die
Voreinstellung nicht. `grub-set-default 0` macht Debian wieder zur
Voreinstellung.

Wo `/etc/default/grub` schon `GRUB_DEFAULT=saved` sagt, geht das auch aus
TamXOs, ohne Debian zu starten: Schreibe eine `grubenv` von genau 1024
Bytes mit der Zeile `saved_entry=TamXOs` (der Rest mit `#` aufgefüllt,
wie GRUBs eigene Datei), kopiere sie mit `scp -O` hinüber, dann
`mount sd0p1 debian`, `cp grubenv /mnt/debian/boot/grub/grubenv` und
`umount debian`.

## Auf einem UEFI-PC mit GPT-Platte

Ein PC, dessen Linux über UEFI startet, hat eine GPT-Platte mit einer
EFI-Systempartition (ESP, FAT32), die GRUB enthält. Die Schritte sind
dieselben, mit diesen Unterschieden:

- Starte den Stick über UEFI, damit TamXOs der Firmware einen
  Boot-Eintrag hinzufügen kann. `parts` zeigt die Platte als `gpt`, die
  ESP als `esp vfat` und Debians Root meist als `sd0p2`; diesen Namen
  nehmen `ext4 info` und `shrink`. Das Verkleinern kürzt den Eintrag in
  beiden Kopien der GPT.
- `install-part` nimmt einen freien GPT-Eintrag, zum Beispiel `sd0p4`.
  Die Partition hält nur TamFS; der Loader mit dem Kernel kommt nach
  `\EFI\TamXOs\TAMXOS.EFI` auf die ESP, neben Debians `\EFI\debian`.
  Unter UEFI legt er außerdem den Boot-Eintrag „TamXOs“ der Firmware am
  Ende von `BootOrder` an, so dass Debian weiter zuerst startet:

```
tamxos:/# install-part sd0 rest sd0p4
install-part: new partition sd0p4 (GPT entry 4, TamFS) at sectors 4720640-7864319, 1535 MiB: TamFS, formatted at its first boot; the loader goes to \EFI\TamXOs\TAMXOS.EFI on sd0p1
install-part: sd0p4 holds TamXOs and sd0p1 its loader \EFI\TamXOs\TAMXOS.EFI
install-part: firmware boot entry Boot0004 "TamXOs" is in BootOrder; bootnext 0004 starts it once
install-part: for a UEFI GRUB, add this entry to /etc/grub.d/40_custom in the other system, then run update-grub:
menuentry "TamXOs" {
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root 1A2B-3C4D
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
```

- TamXOs startet dann auf drei Wegen: über GRUBs Eintrag, sobald du ihn
  wie in Schritt 5 ergänzt hast, über das Boot-Menü der Firmware (die
  Taste dafür ist von PC zu PC verschieden, oft F12) oder einmal über
  `bootnext 0004` vom Stick. Vom TamXOs auf der Platte startet
  `bootnext` mit Debians Nummer Debian einmal.
- Findet der Loader auf seiner ESP GRUB von Debian, Ubuntu oder Fedora
  oder den Bootmanager von Windows, zeigt er zuerst ein Startmenü (seit
  0.34.0): TamXOs startet nach 5 s (`bootmenu` ändert das), die Pfeile, eine Ziffer oder Enter
  wählen ein anderes System, das der Loader dann selbst startet
  ([Das Startmenü](#das-startmenü)).
- Auf einer solchen Platte gehören die Bootsektoren und die ESP Debian.
  TamXOs schreibt nur seine Partition und `\EFI\TamXOs` auf der ESP; das
  Boot-Protokoll ist `/boot/EFI/TamXOs/BOOTLOG.TXT`, und `install` eines
  neuen Kernels ersetzt nur `\EFI\TamXOs\TAMXOS.EFI`.

## Neben Windows

Die Platte eines Windows-PCs ist GPT und startet über UEFI, mit einer
EFI-Systempartition, einer kleinen Microsoft-reservierten Partition, dem
Windows-Volume (NTFS) und einer Wiederherstellungspartition dahinter.
Die Schritte sind die des UEFI-PCs oben, mit `ntfs info` statt
`ext4 info`:

- Fahre Windows zuerst ganz herunter. Schnellstart und Ruhezustand
  lassen ein Speicherabbild in `hiberfil.sys` zurück, und TamXOs lehnt
  das Volume dann ab: Schalte den Schnellstart in den Energieoptionen ab
  (`powercfg /h off` in einer Administrator-Eingabeaufforderung schaltet
  den Ruhezustand ganz ab) oder halte Shift, während du auf
  „Herunterfahren“ klickst. Ein Volume, das Windows nicht sauber
  heruntergefahren hat, wird ebenfalls abgelehnt; lass Windows es prüfen
  (`chkdsk /f`) und fahre es wieder herunter.
- Ein Volume, das BitLocker verschlüsselt, erscheint in `parts` als
  `bitlocker` und lässt sich vom Stick nicht verkleinern: Schalte
  BitLocker dafür in Windows ab, oder verkleinere es in der
  Datenträgerverwaltung von Windows und lass `install-part` die Lücke
  füllen. Halte so oder so den Wiederherstellungsschlüssel bereit; eine
  geänderte Bootreihenfolge kann Windows einmal danach fragen lassen.
- `ntfs info sd0p3` prüft das Volume und nennt die kleinste Größe:

```
tamxos:/# ntfs info sd0p3
…
ntfs sd0p3: label "Windows", 4096-byte clusters, 1024-byte records
  size 487000 MiB, used 91020 MiB, 310221 of 324096 records in use
  state: clean
  check: every cluster has one owner and $Bitmap agrees
  smallest size: 95572 MiB, in whole MiB
  shrink: possible
```

- `shrink sd0p3 400G` zeigt den Plan, `shrink sd0p3 400G sd0p3`
  verkleinert: Windows' Dateien hinter dem neuen Ende ziehen in freie
  Cluster darunter, das Volume wird noch einmal geprüft, und der Eintrag
  in beiden GPT-Kopien wird gekürzt. Die Lücke dahinter liegt zwischen
  dem Windows-Volume und der Wiederherstellungspartition; `install-part
  sd0 rest sd0p5` füllt sie und legt den Boot-Eintrag „TamXOs“ der
  Firmware an. Lass Windows Platz: Es braucht freien Speicher zum
  Laufen.
- Windows hat kein GRUB. TamXOs startet aus dem Boot-Menü der Firmware
  (oft F12), einmal über `bootnext` vom Stick oder aus TamXOs selbst,
  oder von selbst, wenn du seinen Eintrag im Setup der Firmware vor den
  „Windows Boot Manager“ schiebst. `bootnext` mit Windows' Nummer startet
  aus TamXOs einmal Windows. So gestartet zeigt der Loader von TamXOs
  sein Startmenü, aus dem auch Windows startet.
- Manche Firmware, darunter ältere Lenovo ThinkCentre, übergeht jeden
  Eintrag, der nicht „Windows Boot Manager“ oder „Red Hat Enterprise
  Linux“ heißt: Ihr Boot-Menü zeigt kein „TamXOs“, und sie startet diesen
  Eintrag nie. Auf dem Mini-PC, auf dem TamXOs getestet wurde, genügte
  es, den Eintrag umzubenennen: In Windows, in einer
  Administrator-Eingabeaufforderung (`cmd`, nicht PowerShell), listet
  `bcdedit /enum firmware` die Einträge der Firmware, und

```
bcdedit /set {<Bezeichner des TamXOs-Eintrags>} description "Red Hat Enterprise Linux"
bcdedit /set {fwbootmgr} displayorder {<derselbe Bezeichner>} /addfirst
```

  lassen die Firmware ihn starten, als ersten in der Startreihenfolge;
  das F12-Menü zeigt ihn trotzdem nicht. Wo das nicht hilft, lass
  Windows' eigenen Eintrag den Loader von TamXOs starten, dessen
  Startmenü wiederum Windows startet:

```
bcdedit /set {bootmgr} path \EFI\TamXOs\TAMXOS.EFI
```

  `bcdedit /set {bootmgr} path \EFI\Microsoft\Boot\bootmgfw.efi` macht
  es rückgängig. Ist BitLocker an, setze es vorher aus. Große
  Windows-Updates können den Pfad zurücksetzen; dann startet der PC
  direkt Windows, bis du die Zeile erneut ausführst. Ein Menüeintrag im
  Windows-Bootmanager (`bcdedit /copy`) funktioniert nicht: Er startet
  kein EFI-Programm außer Windows' eigenen und antwortet `0xc000007b`.
- Windows behält sein `C:` und sieht von TamXOs nichts als eine
  Partition einer Art, die es nicht kennt; lass diese Partition in der
  Datenträgerverwaltung in Ruhe. Aus TamXOs zeigt `mount sd0p3 win` die
  Windows-Dateien zum Lesen und Schreiben unter `/mnt/win`
  ([shell.md](shell.md#mount-partition-name-keep)).

## Das Startmenü

Seit 0.34.0 sucht der UEFI-Loader von TamXOs auf der ESP, von der er
gestartet wurde, nach den Loadern anderer Systeme: dem Bootmanager von
Windows und GRUB von Debian, Ubuntu oder Fedora. Findet er keinen,
startet er TamXOs sofort; findet er einen oder mehrere, zeigt er:

```
TamXOs boot menu

 > 1  TamXOs
   2  Windows

TamXOs starts in 5 s; arrows, a digit or Enter choose
```

Jede Taste hält den Countdown an. Die Pfeile bewegen die Auswahl, Enter
startet sie, und eine Ziffer startet ihren Eintrag sofort. Der Loader
startet den Loader des anderen Systems selbst; endet dieser, kommt das
Menü zurück. Das Menü schreibt nichts und merkt sich keine Wahl: TamXOs
ist immer die Vorgabe. Unter dem BIOS, über GRUBs Eintrag auf einer
MBR-Platte, gibt es kein Menü.

Der Countdown dauert 5 s. `bootmenu 10` (Admins, in TamXOs, 1 bis 60
Sekunden) ändert ihn sofort im Loader auf der ESP, ohne neues
`install`; `/etc/bootmenu` behält die Wahl, sodass jedes spätere
`install` sie auch in den neuen Loader schreibt. `bootmenu` allein zeigt
die Sekunden des installierten Loaders.

## Was TamXOs anfasst und was nicht

- `parts`, `ext4 info` und `ntfs info` lesen nur.
- `shrink` schreibt nur in Debians oder Windows' Partition und ihren
  Eintrag in Sektor 0, den alten Inhalt jedes Blocks zuerst in das
  Undo-Protokoll auf dem Stick: `/var/shrink/<partition>.log` auf einem
  beständigen Stick, die ungenutzte TamFS-Partition auf einem Live-Stick.
- `install-part` schreibt nur seine eigene Partition: den Bootbereich in
  ihren ersten 4 MiB und TamFS dahinter. `install` eines neuen Kernels
  schreibt diesen Bootbereich.
- In Sektor 0 ändern sie nur die oben genannten Einträge. GRUBs Code
  dort und in den Sektoren vor der ersten Partition wird nie
  geschrieben.
- Auf einer GPT-Platte ändern `shrink` und `install-part` nur ihren
  Eintrag in beiden Kopien der GPT, die Sicherung zuerst; Sektor 0 mit
  seinem Schutz-MBR bleibt. Auf der ESP schreibt `install-part` nur
  `\EFI\TamXOs`, und in der Firmware nur seinen eigenen `Boot####` und
  das Ende von `BootOrder`.
