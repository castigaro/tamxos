# M97 – Images zum Herunterladen (1.19.0)

Die vierzehnte Runde von [Roadmap 8](../roadmap8.md): fertige Images der
Pi-Karte und des Live-Sticks für PCs, die jedes Schreibwerkzeug auf eine
Karte oder einen Stick bringt, ohne Schlüssel, für die ganze Pi-4-Familie
(ADR 0147).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/blkdev.tmxl` | `blkdev_zeros`, `blkdev_card_grow`, aufgerufen von `blkdev_use_card` |
| `kernel/gpt.tmxl` | `gpt_move_backup`, aufgerufen von `gpt_init` |
| `kernel/arch/a64/rng.tmxl` | den RNG200: `a64_rng_restart`, `a64_rng_word`, `a64_rng_set`, `arch_entropy_has`, `arch_entropy` |
| `kernel/arch/a64/boot.tmxl` | `arch_boot_firmware` startet den RNG200, den der Gerätebaum nennt |
| `seed/src/sdcard.rs` | `config.txt` nennt die Pi-4-Familie |
| `scripts/release-assets.ps1` | jedes Asset eines Releases in `build\release`: die beiden Images ohne Schlüssel, die Werkzeuge für Windows und Linux, die VS-Code-Erweiterung, `SHA256SUMS` |
| `scripts/pi-boot-test.ps1` | der zweite Start: eine Karte ohne Schlüssel, so kopiert, wie sie ist |
| `kernel/tests/blkdev_test.tmxl`, `kernel/tests/gpt_test.tmxl` | Test 23 zum Wachsen der Karte; Tests 11, 26 und 27 zur verschobenen Sicherung |

## Die Karte wächst

```
blkdev_use_card(i, k)
  blkdev_card_grow(i, k)
    k primär, nichts dahinter, keine erweiterte Partition?        sonst bleibt sie
    Ende = (Gerät - first) & ~7, höchstens 0xFFFFFFF8 Sektoren
    Ende hinter dem Ende der Partition?                           sonst bleibt sie
    erste 4 KiB von TamFS (first + 8192) und letzte 4 KiB null?   sonst bleibt sie
    neue letzte 4 KiB nullen, Größe im MBR-Eintrag schreiben, flush
    Protokoll "kernel: card's TamFS partition grown from A to B sectors, the card's end"
  TamFS von first + 8192 bis zum (neuen) Ende
```

Der Setup-Block von `--keys` liegt im zweiten 4-KiB-Block von TamFS,
also wächst auch eine Karte mit Schlüsseln. Ein formatiertes TamFS hat
seinen Kopf im ersten Block und wächst nie wieder. Fällt der Strom
zwischen den beiden Schreibvorgängen aus, bleibt der alte MBR, und der
nächste Start lässt die Partition erneut wachsen.

## Die Sicherung zieht um

`gpt_init` liest eine gültige primäre Tabelle einer TamXOs-Platte, deren
`alternate` vor dem letzten Sektor des Geräts liegt und deren Sicherung
dort gültig ist. Dann macht `gpt_move_backup` Folgendes:

1. Es setzt `alternate` auf den letzten Sektor und `last_usable` 34
   Sektoren vor das Ende.
2. Es versiegelt die primäre Tabelle und schreibt die Sicherung: erst
   die Einträge, dann den Kopf.
3. Es schreibt die primäre Tabelle.

Eine Platte, die TamXOs mit einem anderen System teilt, gehört nicht
TamXOs und behält ihre GPT. Die Migration aus M19, der die Sicherung
fehlte, schreibt sie wie bisher.

## Der RNG200

| Wort | Register | Zweck |
| --- | --- | --- |
| 0 | `RNG_CTRL` | Bits 0–12 lassen den Generator laufen; 1 ist an |
| 1 | `RNG_SOFT_RESET` | 1, dann 0 setzt den Generator zurück |
| 2 | `RBG_SOFT_RESET` | 1, dann 0 setzt den Bitgenerator zurück |
| 6 | `RNG_INT_STATUS` | Bit 31 ein festgefahrener Generator, Bit 5 ein gescheiterter NIST-Test; Einsen schreiben löscht sie |
| 8 | `RNG_FIFO_DATA` | das nächste 32-Bit-Wort |
| 9 | `RNG_FIFO_COUNT` | Bits 0–7 die wartenden Wörter |

`a64_rng_set` startet den Generator neu und wirft seine ersten 64
Wörter weg. Auf jedes wartet es bis zu einer Sekunde, erst danach setzt
es `rng_base`. `arch_entropy` nimmt zwei Wörter mit je bis zu 10 ms.
Ein Fehler startet den Generator neu und antwortet false, also mischt
der Pool für diesen Wert Jitter ein.

Die Domäne `rand` ruft `arch_entropy`, deshalb lesen die Wartezeiten den
Zähler direkt über `a64_cntvct` und `a64_cntfrq`, nicht über `arch_us`,
dessen Frequenz eine gewöhnliche Static ist.

## Die Assets

`release-assets.ps1` baut jedes Asset eines Releases nach
`build\release`; die Namen bleiben von Release zu Release, sodass
`releases/latest/download/<Name>` immer das neueste findet:

| Asset | Enthält | Größe in 1.19.0 |
| --- | --- | --- |
| `tamxos-pi4-sd.zip` | `tamxos-<Version>-pi4-sd.img`, die Karte des Pi von 1 GiB ohne Schlüssel, mit der Firmware und `LICENCE.broadcom` | 3,1 MiB |
| `tamxos-pc-stick.zip` | `tamxos-<Version>-pc-stick.img`, der Live-Stick für PCs von 1 GiB | 2,8 MiB |
| `tamxos-view-windows.zip` | `tamxos-view.exe`, der native Viewer | 141 KiB |
| `tamfs-windows.zip`, `tamfs-linux.zip` | das Host-Werkzeug `tamfs` | 146 und 327 KiB |
| `tamxlc-windows.zip`, `tamxlc-linux.zip` | der Compiler `tamxlc` mit `lib/` und den Beispielen des Kurses, beide MIT, und einer `README.txt` | 698 und 817 KiB |
| `tamxl-vscode.vsix` | die VS-Code-Erweiterung | 55 KiB |
| `SHA256SUMS` | das SHA-256 jedes Assets und beider Images | |

- **Die Images:**
  - `tamxlc sdcard tamxos-pi.toml` ohne `--keys`; das Skript lehnt eine
    Karte mit Setup-Block ab.
  - `tamxlc stick tamxos.toml`, ein Live-Stick, dessen Sitzung bis
    `stick persist` im RAM bleibt.
  - Beide werden mit `C:\Windows\System32\tar.exe` gezippt, Deflate,
    im Arbeitsordner gestartet, weil dieses `tar` einen
    Laufwerksbuchstaben für einen entfernten Host hält.
- **Die Werkzeuge:**
  - gebaut mit `cargo build --release`, für Linux mit dem Ziel
    `x86_64-unknown-linux-musl`, dem Linker `rust-lld` und entfernten
    Symbolen: statische Programme ohne eine libc des Systems;
  - die ZIPs kommen aus `ZipArchive` von .NET, das die
    Ausführungsrechte der Linux-Programme behält;
  - jedes ZIP trägt `LICENSE`, das von `tamxlc` auch `LICENSE-MIT`.
- **Die Erweiterung:** ein `.vsix`, wie `vsce` es schreibt, ohne npm:
  - `extension.vsixmanifest` aus `package.json`;
  - `[Content_Types].xml` mit den Endungen der Dateien;
  - das Paket unter `extension/` ohne `test/` und `install.ps1`.

  `code --install-extension tamxl-vscode.vsix` installiert es.

## Tests

- `blkdev_test` 23 prüft vier Fälle:
  - ein benutztes TamFS bleibt;
  - eine Partition mit einer weiteren dahinter bleibt;
  - eine leere wächst mit neun Schreibvorgängen;
  - eine zweite Wahl der Wurzel schreibt nichts.
- `gpt_test`:
  - 26 und 27: eine um 8192 Sektoren gewachsene Platte bekommt ihre
    Sicherung verschoben, und der nächste Start schreibt nichts;
  - 11: auch eine migrierte, weiter gewachsene Platte verschiebt ihre
    Sicherung.
- `pi-boot-test` prüft zwei Starts:
  - die Karte mit Schlüsseln, die `write-stick.ps1` wachsen ließ;
  - danach eine Karte ohne Schlüssel, in eine Datei von 2 GiB kopiert.
    Dieser Start prüft das Wachsen, das Formatieren, den gezogenen
    Hostschlüssel in `/etc/ssh/host_key`, `access: none`, die Sitzung
    ohne Passwort und `df` über die ganze Karte.
- Der RNG200 läuft nur auf dem echten Pi. QEMUs `raspi4b` schaltet
  seinen Knoten ab.
