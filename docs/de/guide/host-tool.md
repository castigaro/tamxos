# Eine TamXOs-Platte auf einem anderen Rechner lesen

`tamfs` ist ein kleines Programm für Windows und Linux, das die Platte
eines TamXOs-Rechners ohne TamXOs liest: um Dateien von einem PC zu
holen, der nicht mehr startet, von einer ausgebauten Platte oder von
einer Kopie der Platte des Containers. Es listet Dateien, gibt sie aus,
kopiert sie heraus, prüft das Dateisystem und hängt es unter Linux als
Ordner ein (M45); auf die Platte schreibt es nie. Wie der Seed-Compiler ist es in Rust nur mit der
Standardbibliothek geschrieben (ADR 0043).

## Bauen

Jedes Release seit 1.19.0 führt das Programm fertig: `tamfs-windows.zip`
mit `tamfs.exe` und `tamfs-linux.zip` mit `tamfs`, einem statischen
Linux-Programm. Selbst bauen:

```
cd tools/tamfs
cargo build --release
```

Das Programm ist `tools/tamfs/target/release/tamfs.exe` unter Windows
und `tools/tamfs/target/release/tamfs` unter Linux. `cargo test` führt
seine Tests aus.
Ein Linux-Programm lässt sich auch unter Windows bauen, als eine Datei,
die auf dem Linux-Rechner keine Bibliotheken braucht, sobald Rust das
Ziel dafür hat:

```
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl --config 'target.x86_64-unknown-linux-musl.linker="rust-lld"'
```

Es liegt dann in `tools/tamfs/target/x86_64-unknown-linux-musl/release/tamfs`.

## Was es liest

`tamfs` nimmt ein Plattenabbild, ein Abbild des Dateisystems oder ein
Laufwerk:

- eine ganze Platte von TamXOs, als Abbild oder als Laufwerk selbst: es
  findet die TamFS-Partition in der GPT;
- eine Platte im Layout vor M19, ohne GPT: TamFS ab Sektor 8192 bis zum
  Ende;
- eine Datei, die nur das Dateisystem oder das verschlüsselte Volume
  enthält.

Laufwerke brauchen Administratorrechte: unter Windows
`\\.\PhysicalDrive1` aus einer Administrator-PowerShell (die Nummern
stehen in der Datenträgerverwaltung oder in `Get-Disk`), unter Linux
`/dev/sdb` mit `sudo`. Das Lesen ändert das Laufwerk nie.

Die Platte eines Containers liegt in seinem Docker-Volume als
`tamxos-disk.img`; `docker inspect tamxos --format "{{range .Mounts}}{{.Name}}{{end}}"`
nennt das Volume. Den Container vor dem Kopieren anhalten, damit die
Kopie vollständig ist:

```
docker stop tamxos
docker run --rm -v <volume>:/data -v /tmp:/out debian:trixie-slim cp /data/tamxos-disk.img /out/
docker start tamxos
```

Die Kopie enthält alles auf der Platte, auch die Schlüssel in `/etc`;
sie danach löschen.

## Eine verschlüsselte Platte

Eine verschlüsselte Platte ([disk.md](disk.md)) braucht ihre
Passphrase, aus der ersten Zeile einer Datei oder aus der Variablen
`TAMFS_PASSPHRASE`; ohne beides fragt `tamfs` im Terminal danach, ohne
sie anzuzeigen:

```
tamfs --passphrase-file pass.txt disk.img info
```

Eine falsche Passphrase antwortet `wrong passphrase`, ein Block, der an
TamXOs vorbei geändert wurde, `block N failed authentication`. Eine
Platte mitten in `encrypt` wird auch gelesen: Die Blöcke, die noch
nicht umgewandelt sind, sind noch im Klartext.

## Befehle

| Befehl | Was er tut |
| --- | --- |
| `tamfs <disk> info` | die Partition, ob das Volume verschlüsselt ist, das Dateisystem mit seinen freien und den für Admins freigehaltenen Blöcken, die Inodes und das Journal |
| `tamfs <disk> ls [-l] [<path>]` | die Einträge eines Verzeichnisses (ohne Pfad die Wurzel), Verzeichnisse mit Schrägstrich; `-l` zeigt dazu die Rechte-Bits, die Benutzernummer des Besitzers und die Größe |
| `tamfs <disk> cat <path>` | eine Datei auf die Standardausgabe |
| `tamfs <disk> get <path> <target>` | kopiert eine Datei oder ein ganzes Verzeichnis; in `<target>` hinein, wenn das ein vorhandenes Verzeichnis ist |
| `tamfs <disk> check` | prüft die Bitmap gegen die Inodes und die Verzeichnisse, wie `disk check`; es endet mit `check: clean` oder listet die Fehler |
| `tamfs <disk> mount [--allow-other] <dir>` | nur Linux: zeigt das Dateisystem nur lesend im Ordner `dir`, bis er ausgehängt wird |

```
> tamfs --passphrase-file pass.txt D:\rescue\disk.img ls /home/testuser
Fotos/
Brief.txt 2048
2 entries
> tamfs --passphrase-file pass.txt D:\rescue\disk.img get /home/testuser D:\rescue
copied 214 files in 6 directories, 81234567 bytes, to D:\rescue\testuser
```

- Pfade sind die von TamXOs, mit Schrägstrichen, `..` als Text
  genommen.
- Namen auf TamFS können Zeichen enthalten, die Windows ablehnt, etwa
  `:` oder `?`, oder auf einen Punkt oder ein Leerzeichen enden; `get`
  schreibt sie mit `_` an deren Stelle und listet jeden als `renamed for
  this system: …`.
- Hat TamXOs mitten in einer Änderung angehalten, kann sein Journal die
  neueste Änderung enthalten; `tamfs` legt sie im Speicher über die
  Platte, wie es ein Einhängen täte, und `info` sagt `its newest record
  replayed in memory`.
- Exit-Codes: 0, wenn alles gut ging, 1, wenn `check` Fehler fand, 2 bei
  jedem Fehler.

## Unter Linux einhängen

`mount` zeigt das ganze Dateisystem in einem leeren Ordner, sodass jedes
Programm es lesen kann: ein Dateimanager, `cp -r`, `grep`. Es spricht
das FUSE-Protokoll des Linux-Kernels auf `/dev/fuse` selbst (ADR 0060)
und bleibt im Vordergrund, bis der Ordner ausgehängt wird:

```
$ mkdir ~/rettung
$ tamfs disk.img mount ~/rettung
passphrase of the disk:
tamfs: mounted read-only at /home/testuser/rettung; unmount with fusermount3 -u /home/testuser/rettung or umount /home/testuser/rettung
```

In einem zweiten Terminal sind die Dateien da; `fusermount3 -u
~/rettung` beendet es, und `tamfs` kehrt zurück.

- **Wer einhängen darf**: root hängt direkt ein; jeder andere Nutzer
  braucht `fusermount3` (oder `fusermount`), das mit dem Paket `fuse3`
  kommt und auf den meisten Desktops installiert ist. Ein Laufwerk wie
  `/dev/sdb` braucht Leserechte für den Nutzer oder `sudo`.
- **Wer hineinsehen darf**: nur der Nutzer, der eingehängt hat, wie bei
  jedem FUSE-Mount. `--allow-other` lässt alle hinein; für einen anderen
  Nutzer als root braucht es `user_allow_other` in `/etc/fuse.conf`.
- **Was es zeigt**: jede Datei und jedes Verzeichnis mit seiner Größe;
  alles gehört dem Nutzer, der eingehängt hat, die Rechte-Bits sind die
  Besitzer-Bits von TamFS für diesen Nutzer und seine Bits für andere
  für alle übrigen, ohne Schreib-Bits; die Zeiten sind 0 (1970), da
  TamFS keine hält, die ein Datum bedeuten. `df` zeigt die Größe und die
  freien Blöcke; was ein Benutzer nehmen darf, lässt die Blöcke heraus,
  die TamXOs für Admins freihält ([disk.md](disk.md#der-anteil-der-admins)).
- **Nur lesend**: Schreiben, Löschen oder Umbenennen antwortet
  `Read-only file system`.
- Windows hat kein FUSE; dort sagt `mount` das, und `ls`, `cat` und
  `get` erledigen die Arbeit.
