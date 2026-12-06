*Deutsche Fassung von [docs/kernel/m17-design.md](../../kernel/m17-design.md); das englische Original ist maßgeblich.*

# M17-Entwurf – Verschlüsselung und ein Journal

M17 macht die Platte sicher für einen echten PC (ADR 0026):
- **Verschlüsselung.** Ein optionales verschlüsseltes Volume schützt die
  Dateien und erkennt Änderungen hinter dem Rücken von TamXOs. Die Wahl
  fällt, wenn eine Platte formatiert wird, oder später mit einem
  Admin-Befehl.
- **Journal.** Es hält TamFS über einen Stromausfall hinweg konsistent.

TLS für den Desktop bekommt eine eigene Runde. Das Entsperren per SSH ist
eine Option für später.

Drei Agenten arbeiten parallel:
- A: das verschlüsselte Volume, `kernel/crypt.tmxl` und
  `kernel/crypto/aead.tmxl`;
- B: das Journal und TamFS 3, `kernel/fs.tmxl` und seine Tests;
- C: Entsperren, Einrichten und Shell-Befehle, in `kernel/keys.tmxl`,
  `kernel/shell.tmxl` und der Boot-Abfrage.

Der Lead verdrahtet `kernel/main.tmxl` und kümmert sich um den Container,
die Skripte, die Dokumentation, das Bootstrap-Release und das Deploy. Diese
Seite ist der Vertrag.

Gemeinsame Regeln: kein neues Sprachmerkmal, und der Seed bleibt, wie er
ist. Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
laufen auch im laufenden Kernel auf TamXOs, berühren also nie einen Port und
schreiben nie die echte Platte: Sie benutzen die RAM-Disk über die Hooks
`blk_read` / `blk_write`, wie `kernel/tests/fs_test.tmxl` es tut. Geheimnisse
(Schlüssel, Passphrasen) benutzen den Raum `secret`, wo die vorhandene
Kryptografie es tut, und werden nach Gebrauch gelöscht.

## Sicherheitsregel für jeden Agenten

Heute formatiert `kmain` jede Platte, die es nicht einhängen kann. Ab M17
formatiert TamXOs nur einen **leeren** Dateisystembereich, einen, dessen
erster und letzter Block ganz null sind. Eine Platte mit unbekanntem oder
gesperrtem Header bleibt unberührt, und TamXOs meldet `kernel: file system
locked` oder `kernel: file system unknown` und startet dann ohne
Dateisystem. Der Lead ändert `kmain`; die Agenten B und A liefern
`fs_area_blank() -> bool` (B) und `crypt_detect() -> u64` (A).

## Das verschlüsselte Volume (Agent A: `kernel/crypt.tmxl`, `kernel/crypto/aead.tmxl`, Tests)

- **AEAD.** `kernel/crypto/aead.tmxl` setzt ChaCha20-Poly1305 nach RFC 8439
  auf `chacha20.tmxl` und `poly1305.tmxl` um:
  - `aead_seal(key: secret@u8, nonce: @u8, aad: @u8, aad_len: u64, data:
    @u8, len: u64, tag: @u8)` verschlüsselt an Ort und Stelle;
  - `aead_open(...) -> bool` prüft das Tag in konstanter Zeit und
    entschlüsselt an Ort und Stelle nur, wenn es passt.
  - Getestet mit den Vektoren aus RFC 8439, Abschnitt 2.8.2 und A.5.
- **Layout.** Das Volume liegt im Dateisystembereich hinter dem
  Boot-Bereich. Von seinem Ende rückwärts enthält es:
  - **Header** (der letzte Block): Magic-Zahl `TAMCRYPT`, Version 1,
    Cipher-Kennung 1 (ChaCha20-Poly1305), KDF-Kennung 1
    (PBKDF2-HMAC-SHA256), die Iterationszahl (etwa 1 s auf dem Heimserver,
    gemessen und angegeben), einen 16-Byte-Salt, den 32-Byte-Hauptschlüssel,
    mit AEAD unter dem aus der Passphrase abgeleiteten Schlüssel verpackt
    (Nonce und Tag gespeichert), die Volume-Größe in Blöcken, Anfang und
    Länge der Tag-Tabelle und den Fortschritt der Umwandlung.
  - **Tag-Tabelle**, direkt vor dem Header: ein 64-Byte-Eintrag je
    Volume-Block mit dem aktuellen Tag (16 Bytes), dem aktuellen
    Schreibzähler (`u64`), dem vorherigen Tag und dem vorherigen Zähler. Das
    ergibt 64 Einträge je Block, der Mehraufwand liegt also bei etwa 1,6 %.
  - **Volume-Blöcke** ab dem Anfang des Bereichs; ihre Zahl ist der Rest.
  - Die Metadaten am Ende erlauben es, ein vorhandenes Dateisystem an Ort
    und Stelle zu verschlüsseln, wenn seine letzten Blöcke frei sind.
- **Blöcke.**
  - Block `n` wird mit dem Hauptschlüssel versiegelt, Nonce = `n` als
    32-Bit-Little-Endian-Zahl gefolgt vom Schreibzähler als 64-Bit-Zahl, und
    die AAD = die 8-Byte-Blocknummer.
  - Ein Schreiben erhöht den Zähler. Es schreibt zuerst den Tag-Eintrag
    (das neue Tag und den neuen Zähler als aktuell, die alten als
    vorherige), dann den Block.
  - Ein Lesen prüft gegen das aktuelle Tag und, wenn das scheitert, gegen
    das vorherige. Ein Absturz zwischen den beiden Schreibvorgängen liest
    also noch den alten Block.
  - Ein Block, der an beiden Prüfungen scheitert, ist ein E/A-Fehler (`fs:
    block N failed authentication`), nie stiller Datenmüll.
  - Ein Block, der nie geschrieben wurde, liest sich als Nullen: Zähler 0
    und ein leeres Tag heißen „nie geschrieben“.
- **Zwischenschaltung.** Das Volume sitzt hinter den Hooks `blk_read` /
  `blk_write` von `kernel/blk.tmxl`, sodass `fs.tmxl` nichts davon weiß:
  - `crypt_attach()` sichert die Hooks des Geräts und setzt die eigenen.
  - Anfragen unterhalb des Dateisystembereichs (der Boot-Bereich,
    `install`) gehen unverändert durch.
  - Anfragen darin müssen ganze, ausgerichtete 4-KiB-Blöcke sein und werden
    auf Volume-Blöcke abgebildet.
  - `crypt_volume_sectors()` liefert die Größe, die das Dateisystem sieht.
  - Ein kleiner Cache von Tag-Blöcken hält das Lesen schnell;
    Tag-Schreibvorgänge gehen sofort durch.
- **API.**
  - `crypt_detect() -> u64` liefert `CRYPT_NONE` (kein Header),
    `CRYPT_LOCKED` (Header gefunden, nicht entsperrt) oder `CRYPT_OPEN`.
  - `crypt_unlock(pass: @u8, len: u64) -> bool` leitet den Schlüssel ab,
    entpackt den Hauptschlüssel und schaltet sich dazwischen; eine falsche
    Passphrase scheitert, ohne sich dazwischenzuschalten.
  - `crypt_create(pass, len) -> bool` richtet ein frisches Volume auf einem
    leeren Bereich ein: einen zufälligen Hauptschlüssel und Salt aus dem
    Zufallspool.
  - `crypt_change_pass(old, old_len, new, new_len) -> bool` verpackt den
    Hauptschlüssel neu; keine Daten werden berührt.
  - `crypt_info(out: @CryptInfo)` meldet den Zustand, den Cipher, die
    Iterationen, die Volume-Blöcke und die Tag-Blöcke.
- **Umwandlung an Ort und Stelle.**
  - `crypt_convert_begin(pass, len) -> u64` prüft, dass das Dateisystem die
    Blöcke, die Tag-Tabelle und Header brauchen, nicht benutzt. Es fragt
    `fs_tail_free(blocks) -> bool` (Agent B), das das Dateisystem zugleich
    um so viele Blöcke verkleinert. Es lehnt mit einem Grund ab oder
    schreibt den Header mit Fortschritt 0.
  - `crypt_convert_step(max: u64) -> u64` verschlüsselt bis zu `max`
    Blöcke und liefert, wie viele übrig sind.
  - Der Fortschritt wird alle 256 Blöcke im Header gespeichert. Nach einem
    Absturz setzt `crypt_unlock` beim gespeicherten Fortschritt fort: Der
    Block am Fortschrittspunkt ist verschlüsselt, wenn er sich
    authentifiziert, sonst noch unverschlüsselt.
  - Solange eine Umwandlung nicht fertig ist, entschlüsseln Lesezugriffe
    unter dem Fortschrittspunkt, und Lesezugriffe darüber gehen durch.
  - Ein Zurückwandeln in Klartext wird nicht angeboten.
- **Tests** (`kernel/tests/crypt_test.tmxl`, `aead_test.tmxl`):
  - die RFC-Vektoren;
  - ein Hin- und Rückweg auf einer RAM-Disk;
  - ein gekipptes Bit in einem Block, in einem Tag und im Header;
  - ein Absturz zwischen Tag- und Blockschreiben (ein Hook lässt das zweite
    Schreiben scheitern);
  - eine falsche Passphrase und ein Wechsel der Passphrase;
  - eine Umwandlung mit einem simulierten Absturz an mehreren Stellen, die
    fortsetzt und mit denselben Dateiinhalten endet;
  - die Dateisystem-Host-Tests einmal über einem verschlüsselten
    RAM-Volume (mit Agent B).

## Das Journal und TamFS 3 (Agent B: `kernel/fs.tmxl`, eventuell `kernel/fsjournal.tmxl`, Tests)

- **Format.** TamFS 3, Magic-Zahl `TAMFS003`. Es ist TamFS 2 plus ein
  Journal-Bereich, dessen Anfang, Länge und Folgenummern in den
  reservierten Bytes des Superblocks stehen. Die Standardlänge ist 1/64
  der Blöcke, mindestens 256 und höchstens 8192.
- **Upgrade.** Eine TamFS-2-Platte wird beim Einhängen an Ort und Stelle
  umgewandelt: Das Journal wird aus freien Blöcken vergeben, und der
  Superblock wird zuletzt geschrieben. Die Konsole meldet `fs: upgraded
  TamFS 2 to 3 (journal of N blocks)`. Ohne genug freien Platz bleibt die
  Platte TamFS 2, les- und schreibbar, ohne Journal, und TamXOs sagt es.
- **Transaktionen.**
  - Jede öffentliche Prozedur, die das Dateisystem ändert, ist eine
    Transaktion (`fs_write`, `fs_truncate`, `fs_delete`, `fs_rename`,
    `fs_mkdir`, `fs_rmdir`, `fs_chmod`, `fs_chown`, das Upgrade,
    `fs_tail_free`).
  - Metadatenblöcke laufen durch das Journal: der Superblock, die Bitmap,
    die Inode-Tabelle, indirekte Extent-Blöcke und Verzeichnisblöcke.
  - Dateidaten werden vor dem Festschreiben an ihre Heimat geschrieben
    (Ordered Mode), sodass ein Absturz nie Metadaten zurücklässt, die auf
    nie geschriebene Blöcke zeigen.
  - Eine Transaktion, die größer als das Journal ist, wird in mehrere
    geteilt. Ein Absturz behält dann einen Anfang, und die Dokumentation
    sagt das.
- **Einträge.**
  - Ein Deskriptor-Block listet die Heimat-Blocknummern.
  - Die Blockabbilder folgen.
  - Ein Commit-Block trägt die Folgenummer und einen SHA-256 über den
    Deskriptor und die Abbilder.
  - Nach dem Commit werden die Heimatblöcke geschrieben (der Checkpoint),
    dann rückt der Kopf des Journals weiter.
- **Wiederherstellung.** Beim Einhängen werden festgeschriebene
  Transaktionen hinter dem Kopf der Reihe nach wiederholt; eine Transaktion
  ohne gültigen Commit wird verworfen. Die Konsole meldet `fs: journal
  replayed N transactions`, wenn N > 0.
- **Außerdem geliefert:**
  - `fs_area_blank() -> bool`;
  - `fs_tail_free(blocks: u64) -> bool` (für Agent A);
  - `fs_check(out: @FsCheck) -> bool`, das die Bitmap mit den Inodes
    vergleicht und jedes Verzeichnis durchläuft. Es zählt Blöcke, die als
    belegt markiert, aber nicht referenziert sind, Blöcke, die referenziert,
    aber frei sind, doppelt referenzierte Blöcke und kaputte
    Verzeichniseinträge.
  - Die Shell gibt das als `disk check` aus.
- **Tests:**
  - Alle vorhandenen Dateisystemtests laufen weiter durch.
  - Neue Tests benutzen einen Absturz-Hook: Die RAM-Disk lässt jedes
    Schreiben nach dem N-ten scheitern. Für jedes N über ein `fs_write`,
    ein `fs_rename` und ein `fs_mkdir` hinweg wird die Platte neu
    eingehängt, `fs_check` findet keinen Fehler, und jede Operation ist
    entweder ganz da oder ganz weg (Anfangsregel für geteilte Schreibvorgänge).
  - Dazu das Upgrade von TamFS 2 auf 3 und ein volles Journal.

## Entsperren, Einrichten und Shell (Agent C: `kernel/keys.tmxl`, `kernel/shell.tmxl`, `kernel/console.tmxl` oder ein neues `kernel/unlock.tmxl`, Tests)

- **`.env`.** `TAMXOS_DISK_PASSPHRASE` erreicht den Kernel wie die anderen
  Schlüssel über fw_cfg, über `keys_disk_passphrase(out, cap) -> u64`. Sie
  wird nach Gebrauch gelöscht. `.env.example` und `scripts/init-env.ps1`
  (Lead) nennen sie als optional.
- **Start** (`unlock_boot() in boot`, vom `kmain` des Leads vor dem
  Einhängen aufgerufen):
  - `CRYPT_LOCKED` mit einer Passphrase aus der `.env`: entsperren. Die
    Konsole meldet `disk: unlocked from fw_cfg`.
  - `CRYPT_LOCKED` ohne eine, aber mit einem Framebuffer und einer
    PS/2-Tastatur:
    - Der Bildschirm zeigt eine schlichte Abfrage, `TamXOs – disk
      passphrase:`, ohne Echo.
    - Drei Versuche; Esc überspringt.
    - Die Konsole meldet `disk: unlocked from the keyboard` oder `disk:
      left locked`.
  - Sonst bleibt die Platte gesperrt: `disk: locked, no passphrase`.
  - Ein leerer Bereich (eine frische Platte):
    - Mit einer Passphrase aus der `.env` ein verschlüsseltes Volume
      anlegen.
    - Ohne eine, auf einer Maschine mit Framebuffer und Tastatur, aber ohne
      fw_cfg-Schlüsseldatei (ein echter PC), `Encrypt the disk? [y/N]`
      fragen und bei Ja zweimal nach der Passphrase.
    - Sonst unverschlüsselt formatieren. Das ist die Einrichtungswahl auf
      einem echten PC; der Installer aus M23 wird sie wiederverwenden.
- **Shell (Admins):**
  - `disk` zeigt den Zustand: unverschlüsselt oder verschlüsselt, Cipher,
    KDF-Iterationen, Volume- und Tag-Blöcke, Journal-Größe und
    Wiederholungen, freie Dateisystemblöcke.
  - `disk check` führt `fs_check` aus.
  - `encrypt` fragt zweimal ohne Echo nach einer neuen Passphrase, wie
    `passwd` es tut, führt dann `crypt_convert_begin` aus und geht mit
    Fortschrittszeilen (`encrypt: 40 %`) schrittweise vor. Über SSH bleibt
    die Sitzung am Leben, während es läuft. Am Ende sagt es, dass der
    nächste Start die Passphrase (oder die `.env`) braucht.
  - `diskpass` fragt nach der alten Passphrase und zweimal nach der neuen.
  - Hilfezeilen für alle; Nicht-Admins bekommen die übliche Ablehnung.
- **Tests:** das Parsen der Passphrase in `keys_test.tmxl`, der
  Eingabe-Automat der Abfrage und die Shell-Befehle gegen Platzhalter.

## Lead

- **Reihenfolge in `kmain`.** Zufallspool, Schlüssel, `unlock_boot`,
  Einhängen oder Formatieren unter der Sicherheitsregel, dann die Nutzer.
  Das Einrichten von PS/2 und Framebuffer rückt vor das Entsperren, wo die
  Abfrage sie braucht.
- **Container und Geheimnisse.** Die Behandlung der `.env`, ein neues
  Bootstrap-Release vor dem Deploy (TamFS 3 darf keinem älteren
  Bootstrap-Kernel begegnen), `scripts/crypt-test.ps1` und die Suite auf
  `tamxos-next`.
- **`crypt-test.ps1`.** Es braucht `TAMXOS_DISK_PASSPHRASE` in der lokalen
  `.env`, die der Nutzer setzt:
  - `disk` zeigt unverschlüsseltes TamFS 3;
  - `encrypt` mit dieser Passphrase;
  - `reboot`;
  - die Dateien sind unversehrt, und `disk` zeigt verschlüsselt;
  - ein großes `scp`, das `docker kill` unterbricht, kommt mit sauberem
    `disk check` zurück;
  - ein `diskpass` hin und zurück.
- **Dokumentation.** ADR 0026, `docs/kernel/tamfs.md` (TamFS 3 und das
  Volume-Format), das Handbuch (Plattenverschlüsselung, die Befehle, die
  Boot-Abfrage), die Roadmap, `CONTRIBUTING.md` und die deutschen Seiten.
- `tamxos` bekommt die Runde nach dem Merge und bleibt unverschlüsselt, es
  sei denn, der Nutzer verschlüsselt es.
