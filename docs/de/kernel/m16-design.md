*Deutsche Fassung von [docs/kernel/m16-design.md](../../kernel/m16-design.md); das englische Original ist maßgeblich.*

# M16-Entwurf – Nutzer und Anmeldung

M16 fügt Nutzer, Rechte und TamFS 2 hinzu (ADR 0023) und läuft zuerst auf der
zweiten Instanz `tamxos-next`. Drei Agenten arbeiten parallel: F (TamFS 2),
G (Nutzer und SSH) und H (Desktop-Anmeldung). Diese Seite ist ihr Vertrag.

## TamFS 2 (Agent F: `kernel/fs.tmxl`, `kernel/fsdir.tmxl`, ihre Tests)

- Format: Magic-Zahl `TAMFS002`, Blöcke zu 4 KiB, ein Superblock, die
  Block-Bitmap, eine Inode-Tabelle, die selbst als Datei gespeichert ist und
  um ganze Blöcke wächst (keine feste Grenze für die Zahl der Dateien),
  Inodes zu 128 Bytes mit der Art (frei, Datei, Verzeichnis), den
  Rechte-Bits, dem Eigentümer (`u32`-Nutzernummer), der Größe, einem
  Änderungszähler aus `fs_clock` und Extents (Startblock und Länge) im Inode
  plus einem indirekten Extent-Block, sodass eine Datei auf mindestens 1 GiB
  wachsen kann. Ein Verzeichnis ist eine Datei aus 64-Byte-Einträgen:
  Inode-Nummer (`u32`), Art, Namenslänge und ein Name von bis zu 58 Bytes.
  Das Wurzelverzeichnis gehört Nutzer 1.
- Rechte-Bits sind sechs Bits, geschrieben als zwei Oktalziffern,
  Eigentümer, dann andere: 4 Lesen, 2 Schreiben, 1 Durchsuchen (Ausführen).
  Standardwerte: Dateien `64` (`rw-r--`), Verzeichnisse `75` (`rwxr-x`).
- Pfade: Komponenten durch `/` getrennt, ein führendes `/` optional, `.` und
  `..` aufgelöst, Komponenten von 1 bis 58 Bytes ohne NUL und `/`, insgesamt
  höchstens 255 Bytes.
- Berechtigung: `fs_as(uid: u32, admin: bool)` setzt die Identität für jeden
  folgenden Aufruf, `fs_as_system()` stellt Nutzer 0 wieder her. Das System
  und Admins bestehen jede Prüfung. Sonst gelten die Eigentümer-Bits, wenn
  `uid` der Eigentümer des Inodes ist, sonst die Bits der anderen: eine
  Datei lesen braucht Lesen, sie schreiben oder kürzen braucht Schreiben,
  einen Eintrag anlegen, löschen oder umbenennen braucht Schreiben auf
  seinem Verzeichnis, ein Verzeichnis auflisten braucht Lesen, und jedes
  Verzeichnis entlang eines Pfades braucht Durchsuchen.
- Vorhandene Prozeduren behalten Signatur und Bedeutung, nun auf echten
  Verzeichnissen: `fs_read`, `fs_write`, `fs_size`, `fs_exists`,
  `fs_truncate`, `fs_delete`, `fs_rename`, `fs_count` und `fs_name` (alle
  Dateien, Tiefe zuerst, als volle Pfade), `fs_free_blocks`,
  `fs_total_blocks`, `fs_format`, `fs_mount`, `fs_mounted`, `fs_sync`,
  `fs_selftest` und die `fsdir_*`-Prozeduren, die die Shell und SFTP
  benutzen. `fs_write` legt fehlende Elternverzeichnisse an (im Besitz des
  Aufrufers, Standard-Bits), wenn der Aufrufer das nächstgelegene
  vorhandene beschreiben darf, sodass `write` und `scp -r` wie bisher
  funktionieren.
- Neue Prozeduren:
  - `fs_stat(path: @u8, len: u64, out: @FsStat) -> bool` mit `FsStat`, das
    `kind`, `size`, `owner`, `mode`, `stamp` enthält;
  - `fs_mkdir`, `fs_rmdir` (nur leere Verzeichnisse);
  - `fs_chmod(path, len, mode: u64) -> bool` (Eigentümer oder Admin),
    `fs_chown(path, len, uid: u32) -> bool` (Admin);
  - `fs_list(path: @u8, len: u64, index: u64, out: @FsEntry) -> bool`, der
    `index`-te Eintrag eines Verzeichnisses mit Name, Art, Größe, Eigentümer
    und Modus;
  - `fs_error() -> u64` nach einem fehlgeschlagenen Aufruf, eines von
    `FS_E_NOT_FOUND`, `FS_E_DENIED`, `FS_E_EXISTS`, `FS_E_NOT_EMPTY`,
    `FS_E_NO_SPACE`, `FS_E_NOT_DIR`, `FS_E_IS_DIR`, `FS_E_NAME`, und
    `fs_error_text(code) -> str`: "no such file or directory",
    "permission denied", "already exists", "directory not empty", "no
    space left", "not a directory", "is a directory", "invalid name".
- Diese Prozeduren zuerst hinzufügen, soweit möglich auf dem aktuellen
  Format, damit Agent G dagegen bauen kann; dann das Format umstellen.
- Upgrade: Das Einhängen einer `TAMFS001`-Platte wandelt sie an Ort und
  Stelle um. Datenblöcke bleiben, die neuen Metadaten kommen in freie
  Blöcke, der Superblock wird zuletzt geschrieben, flache Namen mit `/`
  werden zu Verzeichnissen, jeder Inode gehört Nutzer 1 mit den
  Standard-Bits. Die serielle Konsole meldet
  `fs: upgraded TamFS 1 to 2 (N files, M directories)`.
- Write-through wie heute; ein Journal folgt in M17.
- Tests: Die vorhandenen Host-Tests des Dateisystems bleiben grün; neue
  Fälle für Verzeichnisse, mehr als 256 Dateien, eine Datei über 4 MiB,
  jede Rechteregel mit `fs_as`, jeden Fehlercode und das Upgrade einer im
  Test gebauten TamFS-1-Platte.

## Nutzer und SSH (Agent G)

- `kernel/crypto/pbkdf2.tmxl`: `pbkdf2_sha256(pw: @u8, pw_len: u64,
  salt: @u8, salt_len: u64, iterations: u64, out: @u8, out_len: u64)`,
  getestet mit den Vektoren aus RFC 7914 Abschnitt 11.
- Hash-Strings `pbkdf2-sha256$<iterations>$<32 hex digits of salt>$<64 hex
  digits of hash>`; `*` bedeutet kein Passwort. Die Standard-Iterationszahl
  ist eine Konstante, aus einer Messung so gewählt, dass eine Prüfung auf
  TamXOs etwa 0,2 s dauert; die Messung melden.
- `kernel/users.tmxl`: `/etc/users` mit Zeilen `name:uid:role:home:hash`;
  Namen von 1 bis 16 Bytes aus `a-z`, `0-9`, `_` und `-`, beginnend mit
  einem Buchstaben; die Datei gehört Nutzer 0 mit den Bits `60`, `/etc`
  Nutzer 0 mit `75`. `users_init()` (Start, nach dem Dateisystem und
  `keys_load`) legt die Datei mit `tam:1:admin:/:<hash>` an, wenn sie fehlt,
  mit dem Hash aus `TAMXOS_PASSWORD` oder `*`. API: `users_find(name, len)
  -> u32` (`USERS_NONE`, wenn unbekannt), `users_info(uid, out: @UserInfo)
  -> bool` (Name, Rolle, Home), `users_is_admin(uid) -> bool`,
  `users_check_password(uid, pw, len) -> bool`,
  `users_hash(uid, iterations: @u64, salt: @u8, hash: @u8) -> bool` (für die
  Desktop-Challenge), `users_add`, `users_delete`, `users_set_hash`.
- `kernel/keys.tmxl`: `TAMXOS_PASSWORD` ersetzt `TAMXOS_PASSWORD_SHA256`; der
  alte Name wird mit der Meldung
  `keys: TAMXOS_PASSWORD_SHA256 is no longer used; set TAMXOS_PASSWORD`
  ignoriert. `scripts/init-env.ps1` schreibt `TAMXOS_PASSWORD` (PBKDF2 über
  `Rfc2898DeriveBytes.Pbkdf2` von .NET), `-KeyOnly` schreibt `*`.
- Host-Schlüssel: Ein von null verschiedener `TAMXOS_HOST_SEED` aus fw_cfg
  gewinnt, sonst `/etc/ssh/host_key` (32 Bytes, Nutzer 0, Bits `60`), sonst
  32 Bytes aus dem Zufallspool, in diese Datei geschrieben. Die serielle
  Zeile `keys:` nennt die Quelle: `host key from fw_cfg`, `host key from
  disk`, `new host key`.
- SSH: Der Nutzername der Anfrage wird nachgeschlagen; öffentliche Schlüssel
  kommen aus `<home>/.ssh/authorized_keys` (nur wenn die Datei diesem Nutzer
  oder einem Admin gehört) und, für Nutzer 1, aus `TAMXOS_AUTHORIZED_KEY`;
  ein Passwort wird mit `users_check_password` geprüft. Ein unbekannter
  Nutzer scheitert genau wie ein falsches Passwort. Eine Sitzung hält die
  Nutzernummer, das Admin-Flag und ein Arbeitsverzeichnis, das im Home
  beginnt.
- Jede Sitzung setzt `fs_as`, bevor sie handelt (eine Shell-Zeile, eine
  scp- oder SFTP-Anfrage, ein Compiler-Befehl), und danach `fs_as_system()`.
- Shell (`kernel/shell.tmxl`): ein Arbeitsverzeichnis je Shell, relative Pfade
  gegen es aufgelöst, ein Zeilenpuffer von 256 Bytes; neue Befehle `whoami`,
  `users`, `useradd <name> [<hash>]`, `userdel <name>`, `passwd [<name>]`
  (liest das neue Passwort zweimal ohne Echo, mindestens 8 Bytes), `chmod
  <bits> <path>`, `chown <user> <path>`, `mkdir`, `rmdir`, `cd [<path>]`,
  `pwd` und `ls -l` (Art, Bits, Eigentümer, Größe, Name). Nur für Admins:
  `install`, `netloss`, `useradd`, `userdel`, `chown`, `passwd` für einen
  anderen Nutzer. Dateifehler geben `fs_error_text` aus. Für Agent H:
  `shell_set_user(s: @Shell, uid: u32)` (setzt Nutzer, Admin-Flag und
  Arbeitsverzeichnis, leert die Zeile) und `shell_logout(s: @Shell)`.
- scp und SFTP laufen als Nutzer der Sitzung, relative Pfade beginnen im
  Home, `realpath(".")` von SFTP ist das Home.
- Tests: `pbkdf2_test.tmxl`, `users_test.tmxl`, die Host-Tests von SSH und Shell;
  `kernel/tamxl/tests/front_test.tmxl` hat die Deklarationszahlen von
  `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl` fest einprogrammiert – sie
  anpassen, wenn sich diese Dateien ändern. Skripte: `init-env.ps1`,
  `auth-test.ps1` und ein neues `scripts/users-test.ps1` (als `tam`: einen
  Nutzer mit lokal berechnetem Hash und einer `authorized_keys` mit einem
  Wegwerf-Schlüssel anlegen; als dieser Nutzer: `whoami`, `pwd`, eine Datei
  im Home, „permission denied“ für `/etc/users` und für Schreiben außerhalb
  des Homes, `ls -l`; dann `userdel`). Jedes Skript nimmt `-Instance next`.

## Desktop-Anmeldung (Agent H: `kernel/net/remote.tmxl`, `kernel/desktop.tmxl`, `clients/`)

- Protokoll, nach dem INFO des Servers: Der Client sendet LOGIN_USER (den
  Namen), der Server antwortet mit LOGIN_CHALLENGE (Iterationen als
  Big-Endian-`u32`, der 16-Byte-Salt, eine frische 16-Byte-Nonce aus dem
  Zufallspool), der Client sendet LOGIN_PROOF (32 Bytes), der Server
  antwortet mit LOGIN_OK (der Name) oder LOGIN_FAIL. Beweis = HMAC-SHA256
  mit dem 32-Byte-PBKDF2-Hash als Schlüssel über die Nonce, gefolgt von
  `tamxos-desktop-login`. Nachrichtennummern wählen, die nicht mit den
  vorhandenen kollidieren, und dokumentieren.
- Ein unbekannter Nutzer oder einer ohne Passwort bekommt eine Challenge,
  deren Salt die ersten 16 Bytes eines HMAC über den Namen mit einem beim
  Start gezogenen Geheimnis sind, und dann LOGIN_FAIL, sodass sich Namen
  nicht abtasten lassen. Drei Fehlschläge schließen die Verbindung. Vor
  LOGIN_OK bekommt ein Betrachter keine Kacheln, und seine Tasten- und
  Mausereignisse werden ignoriert.
- Der erste Betrachter, der sich anmeldet, besitzt die Desktop-Sitzung: Die
  Shell des Terminals läuft als dieser Nutzer (`shell_set_user`). Weitere
  Betrachter müssen sich als derselbe Nutzer oder als Admin anmelden. Verlässt
  der letzte Betrachter die Sitzung, meldet sich der Desktop ab
  (`shell_logout`).
- Browser-Client (`clients/web/index.html`): ein Anmeldeformular und SHA-256,
  HMAC und PBKDF2 in reinem JavaScript, da die Web Crypto API über
  unverschlüsseltes HTTP nicht verfügbar ist. Keine Kommentare in der
  ausgelieferten Datei.
- Nativer Viewer (`clients/native`, Rust, nur Standardbibliothek): PBKDF2 in
  Rust; der Nutzer aus `--user`, das Passwort aus der Umgebungsvariable
  `TAMXOS_VIEW_PASSWORD` oder einer Abfrage.
- Tests: ein Host-Test der Challenge-Prüfung; `scripts/desktop-test.ps1`
  und `scripts/native-test.ps1` legen per SSH als `tam` einen temporären
  Nutzer mit lokal berechnetem Hash an, melden sich an, prüfen die Kacheln,
  ein abgelehntes falsches Passwort und das Aufräumen.

## Leitung

Deployt auf `tamxos-next`, führt dort die Suite aus, schreibt die
Dokumentation (Handbuch der Shell-Befehle, README, CONTRIBUTING.md, Roadmap) in
beiden Sprachen und deployt erst nach dem Merge auf `tamxos`.
