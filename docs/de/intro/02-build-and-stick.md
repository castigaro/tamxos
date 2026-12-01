# Teil 2 – Bauen und der Stick

In diesem Teil baust du auf deinem eigenen Rechner den Seed-Compiler, das
TamXOs-Image und das Stick-Image, und schreibst den Stick. Die Beispiele
nutzen Windows; wo sich Linux unterscheidet, folgen die Befehle dafür.

## Was du brauchst

- **git**, um die Quellen zu holen.
- **Rust 1.98 oder neuer**, installiert mit [rustup](https://rustup.rs).
  Der Seed-Compiler nutzt nur die Standardbibliothek von Rust, also lädt
  der Build nichts anderes herunter.
- **PowerShell 7** unter Windows, für die Skripte (`pwsh`).
- **Einen USB-Stick mit 1 GB oder mehr**, dessen Inhalt du nicht
  brauchst: Er wird vollständig überschrieben.

## 1. Die Quellen holen

```
git clone https://github.com/castigaro/tamxos
cd tamxos
```

Alle weiteren Befehle laufen in diesem Ordner, dem Wurzelverzeichnis des
Repos.

## 2. Den Seed-Compiler bauen

```
cd seed
cargo build --release
cargo test
cd ..
```

`cargo build` erzeugt `seed\target\release\tamxlc.exe` (`tamxlc` unter
Linux). `cargo test` ist freiwillig: Es führt die Tests von Encoder,
Assembler, Compiler und Ausführung ohne Emulator aus und sollte mit
`test result: ok` enden.

## 3. Das Image bauen

```
seed\target\release\tamxlc.exe build tamxos.toml
```

```
kernel: 3230 procedures, 1645 statics, text 1209240 bytes, …
wrote build\tamxos.img (1391104 bytes: stage1 512, stage2 8 sectors, kernel 2675 sectors) and build\tamxos.efi (1374208 bytes)
```

Die Zahlen ändern sich mit jeder Version. Das Manifest `tamxos.toml`
nennt den Boot-Code und die Quellen des Kernels; `tamxlc` schreibt unter
`build\` des Ordners, aus dem du es aufrufst, deshalb läuft es im
Wurzelverzeichnis:

- `build\tamxos.img` – Stage 1 für den ersten Sektor, Stage 2 und der
  Kernel; der TamXOs-Befehl `install` setzt es ein.
- `build\tamxos.efi` – der UEFI-Loader, ein Programm, das die Firmware
  startet, mit dem Kernel darin.
- `build\tamxos.map` und `build\tamxos.lst` – Adressen und ein Listing
  des Maschinencodes, für die Fehlersuche.

Für den Stick brauchst du das Image nicht; der nächste Befehl baut es
noch einmal. Es dient später dazu, ein installiertes TamXOs zu
aktualisieren.

## 4. Das Stick-Image bauen

```
seed\target\release\tamxlc.exe stick tamxos.toml
```

```
wrote build\tamxos-stick.img (live stick of 1024 MiB: …)
```

Das schreibt `build\tamxos-stick.img`, 1 GiB groß, einen **Live-Stick**:
TamXOs hält alles einer Sitzung – Nutzer, Einstellungen, Dateien – im
RAM des PCs und schreibt nichts davon auf den Stick, jeder Start beginnt
also frisch. Mit `--persistent` schreibt der Befehl stattdessen einen
**beständigen Stick**, der die Sitzung von Start zu Start auf dem Stick
behält. Beide sind aufgebaut wie eine TamXOs-Platte:

| Teil | Inhalt |
| --- | --- |
| Sektor 0 | Stage 1 und eine schützende Partitionstabelle |
| GPT | die Partitionstabelle, am Anfang und als Kopie am Ende |
| BIOS-Boot-Partition | Stage 2 und der Kernel, für PCs, die über das BIOS starten |
| TamFS-Partition | leer; ein beständiger Stick formatiert sie beim ersten Start und legt dort seine Dateien ab, ein Live-Stick nutzt sie nur für das Undo-Protokoll eines `shrink` |
| EFI-Systempartition | FAT32 mit `\EFI\BOOT\BOOTX64.EFI`, für PCs, die über UEFI starten |

Der Stick enthält keine Schlüssel, keine Nutzer und kein Passwort:
TamXOs erzeugt beim Start seinen eigenen SSH-Host-Schlüssel und sein
Zertifikat, und die Sitzung öffnet sich ohne Passwort. Weitere Optionen
ändern das Image:

- `--persistent` schreibt einen beständigen Stick, wie oben.
- `--size <MiB>` macht es größer (mindestens 43 MiB); die
  TamFS-Partition wächst mit.
- `--active` markiert den schützenden Partitionseintrag als aktiv.
  Manche älteren BIOS starten nur eine Platte mit aktivem Eintrag; eine
  strenge UEFI-Firmware listet den Stick dann dagegen nicht mehr. Nimm es
  nur, wenn der normale Stick auf einem reinen Legacy-PC nicht erscheint.

## 5. Den Stick schreiben

### Unter Windows

Steck den Stick ein, öffne PowerShell **als Administrator** im
Wurzelverzeichnis des Repos und führe aus:

```
pwsh -File scripts\write-stick.ps1
```

Das Skript listet die USB-Platten mit Nummer, Größe und Namen, fragt nach
der Nummer des Sticks und schreibt erst, wenn du diese Nummer ein zweites
Mal eingibst. Es lehnt alles ab, was keine USB-Platte ist, die Platte,
von der Windows läuft, und Platten über 256 GiB. Am Ende verschiebt es
die Kopie der Partitionstabelle in die letzten Sektoren des Sticks; ohne
das bietet eine UEFI-Firmware den Stick womöglich nur als Gerät alter
Art an. `-List` zeigt nur die Platten.

### Unter Linux

Finde das Gerät des Sticks mit `lsblk` (zum Beispiel `/dev/sdb`) und
prüfe es zweimal: `dd` überschreibt jedes Gerät, das du nennst.

```
sudo dd if=build/tamxos-stick.img of=/dev/sdX bs=4M conv=fsync status=progress
sudo sgdisk -e /dev/sdX
```

`sgdisk -e` (aus dem Paket `gdisk`) verschiebt die Kopie der
Partitionstabelle ans Ende des Sticks, wie es das Windows-Skript tut.

## Was du jetzt hast

Einen Stick, der TamXOs auf einem PC startet, über UEFI oder das BIOS,
ohne die Platten des PCs anzufassen.

**Weiter:** [Teil 3 – Auf einem PC ausprobieren](03-try-on-a-pc.md).
