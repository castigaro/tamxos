*Deutsche Fassung von [docs/guide/files.md](../../guide/files.md); das englische Original ist maßgeblich.*

# Dateien und Verzeichnisse

TamXOs hält seine Dateien auf der eigenen Platte in einem eigenen
Dateisystem, TamFS 3: Verzeichnisse, ein Eigentümer und Rechte-Bits für
jede Datei und jedes Verzeichnis, Dateien bis 64 GiB und ein Journal.
Diese Seite beschreibt es aus Sicht des Nutzers; Verschlüsselung und
Journal stehen in [disk.md](disk.md), das Format auf der Platte steht in
[tamfs.md](../kernel/tamfs.md).

## Der Verzeichnisbaum

| Pfad | Eigentümer | Inhalt |
| --- | --- | --- |
| `/` | `tam` | die Wurzel und das Home von `tam`: die Quellen, `tamxos.toml` und die Images, die `build` schreibt |
| `/etc` | System | `users` ([users.md](users.md#nutzer)) und `ssh/host_key` |
| `/home` | System | die Homes, eines je Nutzer außer `tam`; das erste `useradd` legt es an |
| `/home/<name>` | der Nutzer | die eigenen Dateien des Nutzers |
| `/boot` | – | die EFI-Systempartition in FAT32 mit dem UEFI-Loader, für alle lesbar, von Admins geändert ([shell.md](shell.md#die-efi-systempartition-boot)); seit M19 |

Jede Instanz hat ihre eigene Platte, sodass `tamxos` und `tamxos-next`
verschiedene Dateien halten
([login.md](login.md#die-zweite-instanz-tamxos-next)).

## Pfade

- Komponenten werden durch `/` getrennt. Ein Pfad, der mit `/` beginnt, ist
  absolut; jeder andere ist relativ.
- In der Shell beginnt ein relativer Pfad im Arbeitsverzeichnis, bei `scp`
  und `sftp` im eigenen Home. `~` und `~/…` beginnen in der Shell und bei
  `scp` im eigenen Home.
- `.` ist das Verzeichnis selbst und `..` sein Elternverzeichnis; `..` an der
  Wurzel bleibt an der Wurzel. Keines von beiden kann ein Name sein.
- Ein Name hat 1 bis 58 Bytes und darf jedes Byte außer `/` und dem
  Null-Byte enthalten. Namen unterscheiden Groß- und Kleinschreibung. Die
  Shell trennt Argumente an Leerzeichen, Namen mit Leerzeichen sind dort
  daher umständlich.
- Ein ganzer Pfad hat höchstens 254 Bytes, nachdem er gegen das
  Arbeitsverzeichnis oder das Home aufgelöst wurde.

Verzeichnisse enthalten keine Einträge `.` und `..`, und `ls -l` zeigt sie
nicht.

## Rechte

Jede Datei und jedes Verzeichnis hat einen Eigentümer und sechs Rechte-Bits,
geschrieben als zwei Oktalziffern: die erste für den Eigentümer, die zweite
für alle anderen.

| Ziffer | Datei | Verzeichnis |
| --- | --- | --- |
| 4 | den Inhalt lesen | die Einträge auflisten |
| 2 | den Inhalt ändern | Einträge anlegen, löschen und umbenennen |
| 1 | – | durchsuchen: die Einträge über den Namen erreichen |

So ist `64` gleich `rw-r--` (der Eigentümer liest und schreibt, die anderen
lesen), `60` gleich `rw----` und `75` gleich `rwxr-x`. `ls -l` gibt die Bits
als diese Buchstaben aus, hinter `d` für ein Verzeichnis oder `-` für eine
Datei.

- Eine neue Datei gehört dem Nutzer, der sie anlegt, mit den Bits `64`, ein
  neues Verzeichnis mit `75`. `write`, `scp` und `sftp` legen fehlende
  Verzeichnisse auf dem Weg auf dieselbe Weise an.
- Der Eigentümer bekommt nur die Eigentümer-Bits, auch wenn die zweite
  Ziffer mehr erlaubt. Alle anderen bekommen die zweite Ziffer.
- Das System und Admins bestehen jede Prüfung.
- `chmod` ändert die Bits; nur der Eigentümer und Admins dürfen das. `chown`
  gibt eine Datei oder ein Verzeichnis einem anderen Nutzer; nur Admins
  dürfen das.

Was jede Aktion braucht:

| Aktion | Braucht |
| --- | --- |
| eine Datei lesen: `cat`, `hexdump`, Download, die Quellen des Compilers | Lesen auf der Datei |
| eine Datei ändern: `write`, ein Upload darüber | Schreiben auf der Datei |
| einen Eintrag anlegen, löschen oder umbenennen: `write` einer neuen Datei, `mkdir`, `rm`, `rmdir`, `mv`, ein Upload einer neuen Datei | Schreiben auf dem Verzeichnis, das ihn enthält |
| ein Verzeichnis auflisten: `ls -l`, `sftp ls` | Lesen auf dem Verzeichnis |
| alles unter einem Verzeichnis erreichen, mit `cd` hineinwechseln | Durchsuchen auf jedem Verzeichnis entlang des Pfades |

`ls` ohne `-l` zeigt nur die Dateien, die man lesen darf, in Verzeichnissen,
die man auflisten darf. Eine Datei zu löschen braucht Schreiben auf ihrem
Verzeichnis, nicht auf der Datei.

Das Dateisystem prüft all das selbst, für den Nutzer der Sitzung, sodass
jeder Zugang – die Shell, `scp`, `sftp`, das Desktop-Terminal und die
Compiler-Befehle – denselben Regeln folgt. SFTP-Clients sehen jede Datei als
`0644` und jedes Verzeichnis als `0755` mit Nullzeiten, und ihr `chmod`
gelingt, ohne etwas zu ändern; `chmod` in der Shell benutzen.

## Dateien kopieren

`scp` und `sftp` funktionieren mit ihren Voreinstellungen; beide benutzen
den SFTP-Server von TamXOs. `scp -O` benutzt stattdessen das klassische
scp-Protokoll. Pfade auf TamXOs sind relativ zum eigenen Home.

```
scp -P 2222 report.txt bob@<host>:
scp -P 2222 report.txt bob@<host>:notes/report.txt
scp -P 2222 bob@<host>:notes/report.txt .
scp -P 2222 -r project bob@<host>:
scp -P 2222 tam@<host>:/etc/users users.txt
```

Die erste Zeile kopiert nach `/home/bob`, die zweite nach `/home/bob/notes/`
und legt `notes` an, wenn es fehlt. Die letzte funktioniert nur für Admins;
alle anderen werden abgewiesen.

- Ein Upload über eine vorhandene Datei braucht Schreibrecht auf ihr, ein
  Upload einer neuen Datei Schreibrecht auf dem Verzeichnis. Das klassische
  Protokoll meldet eine Abweisung als `scp: <path>: permission denied`; SFTP
  antwortet mit dem Status `Permission denied`.
- `scp -O` lädt Dateien und Bäume hoch (`-r`, bis zu 8 Ebenen tief), lädt
  aber nur einzelne Dateien herunter. Das voreingestellte `scp` kopiert
  Bäume in beide Richtungen.

`sftp` beginnt im eigenen Home:

```
sftp -P 2222 bob@<host>
sftp> pwd
Remote working directory: /home/bob
sftp> mkdir notes
sftp> put report.txt notes/report.txt
sftp> ls -l notes
```

Es kennt `ls`, `cd`, `pwd`, `get`, `put`, `mkdir`, `rmdir`, `rm` und
`rename`. TamFS hat keine symbolischen Links.

## Grenzen

| Was | Grenze |
| --- | --- |
| Block | 4 KiB |
| Name | 1 bis 58 Bytes |
| Pfad | 254 Bytes nach dem Auflösen |
| Datei | 64 GiB, in höchstens 349 zusammenhängenden Stücken gespeichert; eine Datei, die in mehr Stücke zerfällt, kann nicht mehr wachsen (`no space left`) |
| Dateien und Verzeichnisse | keine feste Zahl; die Tabelle darüber wächst mit der Nutzung der Platte |
| Dateisystem | 4294967295 Blöcke (16 TiB) |
| Platte des Containers | 256 MiB, wenn der Container sie anlegt (seit M19): 4 MiB Boot-Bereich, 55040 Blöcke zu 4 KiB für TamFS und die ESP von 36 MiB am Ende; die Verschlüsselung nimmt 1,6 % der TamFS-Blöcke. Eine vor M19 angelegte Platte hat 64 MiB (15358 Blöcke, davon 256 für das Journal) und wächst bei ihrer Migration um die ESP ([disk.md](disk.md#partitionen-und-die-efi-systempartition)) |
| `cat` | 64 KiB Ausgabe; `hexdump` 256 Bytes |
| `scp -O` | Bäume bis 8 Ebenen beim Hochladen, einzelne Dateien beim Herunterladen |
| SFTP | 256 Einträge je Verzeichnisliste, 8 offene Dateien oder Verzeichnisse je Sitzung |

`df` zeigt die freien und belegten Blöcke der Platte.

Jede Änderung erreicht die Platte, bevor der Befehl antwortet. Das Journal
hält das Dateisystem konsistent, wenn die Maschine abstürzt oder der
Container mitten in einem Schreibvorgang anhält;
[disk.md](disk.md#das-journal-bei-stromausfall) sagt, was übrig bleibt.

## Das Upgrade von TamFS 1

Kernel vor M16 hielten ein flaches Dateisystem, TamFS 1: bis zu 256 Dateien
von bis zu 4 MiB, Namen mit Schrägstrichen, aber keine Verzeichnisse, keine
Eigentümer. Der erste Start eines M16-Kernels wandelt eine solche Platte an
Ort und Stelle um, und die serielle Konsole (`docker logs tamxos`) meldet
es:

```
fs: upgraded TamFS 1 to 2 (212 files, 31 directories)
```

- Die Daten bleiben, wo sie sind. Nur die Verwaltung wird neu geschrieben,
  in freie Blöcke, und die Platte wechselt zu TamFS 2, wenn alles
  geschrieben ist. Ein Absturz vor dem Wechsel hinterlässt eine
  TamFS-1-Platte, die der nächste Start erneut umwandelt.
- Jeder alte Name mit Schrägstrichen wird zu einem Pfad: `kernel/net/tcp.tmxl`
  wird zur Datei `tcp.tmxl` in den Verzeichnissen `kernel` und `kernel/net`.
- Danach gehört alles `tam`, Dateien mit den Bits `64`, Verzeichnisse mit
  `75`.
- Eine Komponente `.` oder `..` eines alten Namens bekommt ein führendes
  `_`. Eine Datei, deren Name auch als Verzeichnis gebraucht wird (`a`
  neben `a/b`), bekommt ein angehängtes `~`.

Derselbe Start gibt der Platte danach ein Journal und macht sie zu TamFS 3
([disk.md](disk.md#das-journal-bei-stromausfall)).

Kann das Upgrade nicht gelingen, lässt TamXOs die TamFS-1-Platte, wie sie
war, formatiert sie nicht und läuft ohne Dateisystem (`kernel: file system
unknown`). Die Konsole nennt den Grund:

```
fs: cannot upgrade TamFS 1 to 2: 9 free blocks needed, 3 free
fs: cannot upgrade TamFS 1 to 2: <name> lies in 400 pieces, at most 349 fit
fs: upgrade of TamFS 1 to 2 failed, the disk is unchanged
```

Ein Kernel von vor M16 kann eine solche Platte noch benutzen, zum Beispiel
um Dateien zu löschen und Platz zu schaffen.

**Warnung:** Ein Kernel von vor M16 kennt TamFS 2 nicht, einer von vor
M17 kennt TamFS 3 nicht. Ein solcher Kernel kann eine umgewandelte Platte
nicht einhängen, formatiert sie und verliert jede Datei. Nie einen älteren
Kernel auf einer umgewandelten Platte starten: kein älteres
Bootstrap-Image auf diese Instanz deployen und kein älteres Image mit
`install` installieren. Vor dem ersten Start eines neuen Meilensteins auf
einer Platte, an der etwas hängt, ihre Dateien mit `scp` herunterkopieren.
