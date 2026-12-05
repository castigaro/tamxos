*Deutsche Fassung von [docs/guide/README.md](../../guide/README.md); das englische Original ist maßgeblich.*

# TamXOs-Benutzerhandbuch

Dieses Handbuch richtet sich an Menschen, die TamXOs benutzen: anmelden, in
der Shell arbeiten, Dateien ablegen und Nutzer verwalten. Um TamXOs auf einen PC zu
bringen, beginne mit der [Einführung](../intro/README.md). Es erklärt nicht,
wie TamXOs gebaut ist; dafür siehe das
[Sprachhandbuch](../language/overview.md), den
[Kurs](../course/README.md) und [CONTRIBUTING.md](../CONTRIBUTING.md). Wo Handbuch und System
voneinander abweichen, hat das System recht.

## Seiten

| Seite | Inhalt |
| --- | --- |
| [login.md](login.md) | SSH mit Schlüsseln und Passwörtern, ein Befehl über SSH, der Desktop im Browser und über HTTPS, der native Viewer, der Host-Schlüssel, die zweite Instanz `tamxos-next` |
| [desktop.md](desktop.md) | das Terminalfenster, Verschieben und Größenänderung, Programmfenster, der lokale Bildschirm mit Anmeldung und Tastaturbelegung, die gemeinsame Desktop-Sitzung und `logout` |
| [shell.md](shell.md) | jeder Shell-Befehl mit seinen Argumenten, einem Beispiel und seinen Fehlern; Programme als Prozesse mit `start`, `ps`, `kill`, `log` und `top` |
| [editor.md](editor.md) | der Editor `Edit`: der Baum, Tabs, Tasten und Maus, die Farben, Prüfen, Starten und Testen mit den Problemen und der Debug-Konsole, die Terminal-Ansicht |
| [filemanager.md](filemanager.md) | der Dateimanager `Files`: zwei Fenster über `/`, `/boot`, `/mnt` und dem Home, seine Tasten und die Maus, Kopien mit Fortschritt, Eigenschaften, Lesezeichen |
| [programs.md](programs.md) | der Betrachter `View` für Texte und BMP-, PPM- und PGM-Bilder, der Rechner `Calc`, die Uhr `Clock` mit ihrer Stoppuhr und wohin der Chat und der Videoplayer gingen |
| [guests.md](guests.md) | die Linux-Gäste des Hypervisors: die Dateien des Gasts und ihr Hochladen, `vm start` mit Speicher, Platte, Netz und gemeinsamem Speicher, die Verbindung (`vm ask`, `vm stream`), Geräte übergeben mit `pci` und `iommu`, der Gast der Grafikkarte, was zu tun ist, wenn etwas fehlschlägt |
| [users.md](users.md) | Nutzer und Rollen, Home-Verzeichnisse, `/etc/users`, Passwörter und `passwd`, Schlüssel in `~/.ssh/authorized_keys`, das TLS-Zertifikat in `/etc/tls`, was Admins dürfen, die `.env`-Werte |
| [files.md](files.md) | TamFS 3: Verzeichnisse, Pfade, Rechte-Bits, `scp` und `sftp`, Grenzen, das Upgrade von TamFS 1 |
| [disk.md](disk.md) | die verschlüsselte Platte: wann sie gewählt wird, `TAMXOS_DISK_PASSPHRASE`, die Boot-Abfrage, `disk`, `disk check`, `encrypt`, `diskpass`, was geschützt ist, das Journal und Stromausfall, die Partitionen und die EFI-Systempartition, die SATA- und NVMe-Platten, `disks` und `install-disk` |
| [install.md](install.md) | von den Quellen auf den PC: unterstützte Hardware und Platten, bauen, der Stick, ausprobieren, auf eine ganze Platte oder neben Linux installieren, aktualisieren, entfernen, Lösungen |
| [pi.md](pi.md) | TamXOs auf der Raspberry-Pi-4-Familie (Pi 4 Model B und Pi 400): was man braucht, der Download, die Karte mit Raspberry Pi Imager, balenaEtcher oder dd schreiben, der erste Start ohne Passwort, Benutzer, Zugang über das Netz, die serielle Konsole, Updates, die Karte selbst bauen, Lösungen |
| [stick.md](stick.md) | der Live- und der beständige Stick für einen echten PC: bauen und schreiben, davon starten, der erste Start, der Befehl `stick`, `BOOTLOG.TXT` |
| [dualboot.md](dualboot.md) | TamXOs neben Linux oder Windows auf einer MBR- oder GPT-Platte: `parts`, `ext4 info` oder `ntfs info`, `shrink`, `install-part`, der GRUB- oder Firmware-Eintrag, was TamXOs anfasst |
| [host-tool.md](host-tool.md) | `tamfs` unter Windows oder Linux: bauen, ein Plattenabbild oder ein Laufwerk, die Passphrase einer verschlüsselten Platte, `info`, `ls`, `cat`, `get`, `check` und `mount` über FUSE unter Linux |

## Wo TamXOs läuft

TamXOs läuft als Docker-Container auf einem Server; QEMU ist die Maschine.
Der Container leitet fünf Ports weiter, und QEMU zeigt den eigenen
Bildschirm der Maschine auf einem sechsten, den nur der Server selbst
erreicht. Die Entwicklung des Projekts läuft in `tamxos-next`; die Ports von
`tamxos` sind die der Compose-Datei, und `tamxos-arm` führt den ARM-Kernel
in QEMUs `virt`-Maschine nur aus, während Tests laufen. Seit M40 lauscht nur SSH, bis `access`
die anderen Zugänge öffnet ([shell.md](shell.md#access-zugang-onoff--admins)).

| Dienst | `tamxos` | `tamxos-next` | `tamxos-arm` |
| --- | --- | --- | --- |
| SSH, `scp`, `sftp` | 2222 | 2223 | 2224 |
| Desktop im Browser | 8080 | 8081 | 8082 |
| Desktop über HTTPS (TLS 1.3) | 8444 | 8445 | 8446 |
| nativer Viewer `tamxos-view` | 5900 | 5901 | 5902 |
| TCP- und UDP-Echo | 7007 | 7008 | 7009 |
| lokaler Bildschirm (VNC, nur Server) | 5910 | 5911 | 5912 |

Jede Instanz hat ihre eigene Platte; Nutzer, Passwörter und Dateien der einen
sieht die andere nicht.

## Eine erste Sitzung

```
ssh -p 2222 tam@<host>
```

```
TamXOs shell. Type help.
tamxos:/# whoami
tam
tamxos:/# pwd
/
tamxos:/# ls -l
drwxr-x tam                    192 course
drwxr-x system                 128 etc
drwxr-x system                  64 home
-rw-r-- tam                      8 note.txt
4 entries
tamxos:/# exit
bye
```

`<host>` durch den Namen oder die Adresse des Servers ersetzen. `tam` ist der
erste Admin und existiert auf jeder Installation; andere Nutzer bekommen ihre
Namen von einem Admin ([users.md](users.md)). Die Auflistung zeigt, was auf
der eigenen Platte liegt, und sieht daher anders aus.

## Begriffe in diesem Handbuch

- **Nutzer**: ein Name in `/etc/users` mit einer Nummer, einer Rolle, einem
  Home-Verzeichnis und einem Passwort oder keinem.
- **Admin**: ein Nutzer mit der Rolle `admin`; Admins bestehen jede
  Rechteprüfung und dürfen die mit „Admins“ gekennzeichneten Befehle
  benutzen.
- **Home**: das Verzeichnis, in dem eine Sitzung beginnt, `/` für `tam`,
  `/home/<name>` für alle anderen.
- **das System**: Nutzernummer 0, der Eigentümer von `/etc` und `/home`;
  niemand meldet sich als das System an.
