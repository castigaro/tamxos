*Deutsche Fassung von [docs/kernel/m12-design.md](../../kernel/m12-design.md); das englische Original ist maßgeblich.*

# M12-Entwurf – Speichern und Übertragen

M12 fügt einen SFTP-Server hinzu, eine Verzeichnisansicht über TamFS mit den
Shell-Befehlen, die sie nutzen, einen Blockcache, mehr Anmeldeschlüssel mit
konfigurierbarem Passwort und eine bessere Zufallsquelle (ADR 0018). Die
Grundregeln aus `docs/kernel/m1-design.md` gelten.

## Verzeichnisansicht und Dateioperationen (Agent B)

`kernel/fs.tmxl`:

```
proc fs_rename(old: @u8, old_len: u64, new: @u8, new_len: u64) -> bool in any   -- file only; fails when old is absent, new exists or is not a valid name
proc fs_cache_hits() -> u64 in any
proc fs_cache_misses() -> u64 in any
```

Blockcache in `fs_dev_read`/`fs_dev_write`: 256 Einträge zu je 4096 Bytes,
direkt abgebildet über den absoluten ersten Sektor des Blocks (`fs_base + block *
8`): Der Index ist dieser Sektor geteilt durch 8, modulo 256, das Tag der
volle Sektor, dazu ein Gültig-Flag; ein Lesen trifft oder füllt; ein Schreiben
schreibt zuerst das Gerät und aktualisiert dann den Eintrag; `fs_format` und
`fs_mount` verwerfen alles; ein fehlgeschlagenes Schreiben auf das Gerät
verwirft den Eintrag. Die Zähler zählen die Aufrufe von `fs_dev_read`.

`kernel/fsdir.tmxl` (neu), auf `fs.tmxl` aufgesetzt; ein „Pfad“ ist eine
Bytefolge, zuerst normalisiert (leere und `.`-Segmente entfallen, `..` wird
aufgelöst, führendes `/` entfällt, abschließendes `/` entfällt; die Wurzel ist
der leere Pfad):

```
const FSDIR_ENTRY_CAP: u64 = 256
record FsDirEntry name_start: u32 name_len: u32 is_dir: bool size: u64 end    -- name relative to the listed directory
record FsDirList count: u64 entries: [FsDirEntry; 256] names: [u8; 16384] end
proc fsdir_normalize(path: @u8, len: u64, out: @u8, cap: u64) -> u64 in any   -- returns the length, FSDIR_BAD when invalid (more than 55 bytes, `..` above the root)
proc fsdir_is_dir(p: @u8, len: u64) -> bool in any          -- root, an in-memory directory, or a prefix of a file name followed by `/`
proc fsdir_is_file(p: @u8, len: u64) -> bool in any
proc fsdir_list(p: @u8, len: u64, out: @FsDirList) -> bool in any   -- immediate children, directories first in first-seen order, then files in inode order; false when p is not a directory
proc fsdir_mkdir(p: @u8, len: u64) -> bool in any           -- false when a file or directory of that name exists or the table (64) is full
proc fsdir_rmdir(p: @u8, len: u64) -> bool in any           -- only an empty directory (in-memory entry with no files under it)
proc fsdir_rename(old: @u8, old_len: u64, new: @u8, new_len: u64) -> bool in any   -- a file, or every file under a directory; checks all new names (length, collisions) before renaming anything
proc fsdir_remove_tree(p: @u8, len: u64) -> u64 in any      -- removes every file under the directory, returns the count
```

Shell (`kernel/shell.tmxl`): `ls` bleibt unverändert (alle Dateien, volle
Namen); `ls <prefix>` listet die Dateien, deren Namen mit dem Präfix beginnen,
im selben Format und mit derselben Summenzeile; `rm -r <dir>` antwortet mit
`removed <n> files`; `mv <old> <new>` benennt eine Datei oder ein Verzeichnis
um (`moved <old> to <new>` oder `mv failed`); `df` gibt eine zweite Zeile
`cache: <hits> hits, <misses> misses` aus. Hilfezeilen für die neuen Formen.

Tests: `kernel/tests/fs_test.tmxl` (Umbenennen, die Cache-Zähler und die
Kohärenz nach Schreibvorgängen, Formatieren und erneutes Einhängen), neu
`kernel/tests/fsdir_test.tmxl` (Normalisierung, die Verzeichnisansicht, mkdir,
rmdir, Umbenennen von Dateien und Bäumen mit der Kollisionsprüfung,
remove_tree, Reihenfolge der Auflistung und die Obergrenze der Einträge),
`shell_test.tmxl` (die neuen Befehle).

## SFTP-Server (Agent A)

`kernel/ssh/sftp.tmxl` (neu): `record SftpSession` mit einem Paketpuffer von
65536 Bytes, der zusammengesetzten Länge, einer Handle-Tabelle mit 8 Einträgen
(Art: keine, Datei oder Verzeichnis; der normalisierte Pfad; bei Dateien die
Öffnungs-Flags; bei Verzeichnissen ein `FsDirList`-Schnappschuss – höchstens
zwei Verzeichnis-Handles, die Schnappschüsse teilen sich) und einem
Ausgabe-Hook wie bei der scp-Sitzung:

```
proc sftp_begin(s: @SftpSession, write: proc(@u8, u64)) in any
proc sftp_feed(s: @SftpSession, c: u8) in any       -- assembles packets and answers each complete one through the hook
proc sftp_failed(s: @SftpSession) -> bool in any    -- a malformed packet or a packet longer than the buffer
```

Protokoll: uint32 Länge, Byte Typ, uint32 Anfrage-ID (außer bei INIT und
VERSION), Felder wie im Entwurf. INIT → VERSION 3 ohne Erweiterungen.
Statuscodes OK 0, EOF 1, NO_SUCH_FILE 2, PERMISSION_DENIED 3, FAILURE 4,
BAD_MESSAGE 5, OP_UNSUPPORTED 8, mit englischer Meldung und leerem
Sprach-Tag. Attribute: Flags SIZE | PERMISSIONS | ACMODTIME; Dateien
`0100644` mit ihrer Größe, Verzeichnisse `040755` mit Größe 0, Zeiten 0.
OPEN: READ, WRITE, APPEND, CREAT, TRUNC, EXCL wie im Entwurf (CREAT mit TRUNC
kürzt oder legt über `fs_truncate` an; EXCL schlägt fehl, wenn die Datei
existiert; WRITE ohne CREAT schlägt bei einer fehlenden Datei fehl); Handles
sind 4-Byte-Strings. READ antwortet mit DATA mit höchstens 32768 Bytes oder
EOF. WRITE speichert am Offset mit `fs_write` (FAILURE, wenn das Dateisystem
es ablehnt, etwa jenseits der Maximalgröße). READDIR antwortet mit NAME mit
allen verbleibenden Einträgen des Schnappschusses, die in 32768 Bytes passen,
danach EOF; der lange Name lautet
`drwxr-xr-x    1 tam      tam             0 Jan  1  1970 name` oder
`-rw-r--r--    1 tam      tam      <size right-aligned in 8> Jan  1  1970 name`.
REALPATH antwortet mit einem Namen: `/` plus dem normalisierten Pfad (`/` für
die Wurzel), mit den Attributen eines Verzeichnisses oder einer Datei, wenn
sie existiert, sonst mit leeren Attributen. STAT und LSTAT antworten mit ATTRS
oder NO_SUCH_FILE; SETSTAT und FSETSTAT gelingen ohne Änderungen, wenn das
Ziel existiert (das Kürzen über SIZE wird bei Dateien angewandt). MKDIR,
RMDIR, REMOVE (nur Dateien) und RENAME werden auf die Verzeichnisansicht
abgebildet.

`kernel/ssh/ssh.tmxl`: Die Kanalanfrage `subsystem` mit dem Namen `sftp` startet
eine `SftpSession` auf der Sitzung (ein Flag neben `scp_active`, gegenseitig
ausschließend mit Shell, exec und scp); Kanaldaten speisen `sftp_feed` so, wie
die scp-Eingabe gespeist wird (Eingabewarteschlange, Fenster-Guthaben); der
Kanal endet, wenn der Client EOF sendet. Andere Subsystem-Namen werden mit
einem Fehler beantwortet.

Tests: `kernel/ssh/tests/sftp_test.tmxl` auf einer RAM-Platte: INIT/VERSION, ein
vollständiger Upload (OPEN CREAT|TRUNC|WRITE, WRITE in Stücken, CLOSE) und
Download (OPEN READ, READ bis EOF), STAT von Dateien und Verzeichnissen,
REALPATH von `.`, `/`, `a/../b`, OPENDIR/READDIR mit Verzeichnissen und
Dateien und den langen Namen, MKDIR/RMDIR, RENAME einer Datei und eines
Verzeichnisses, REMOVE, Fehler (fehlende Datei, ungültiges Handle,
nicht unterstützte Operation, abgeschnittenes Paket) sowie Pakete, die Byte
für Byte und in einem Stück eingespeist werden. `scripts/sftp-test.ps1`: mit
dem Standard-Client `scp` ohne `-O` hinauf und herunter mit
Hash-Vergleich, `scp -r` eines kleinen Baums ohne `-O` und ein `sftp -b`-Batch
(mkdir, put, ls, rename, get, rm, rmdir), dessen Ausgabe geprüft wird.

## Anmeldung und Entropie (Agent C)

- `.env`: `TAMXOS_AUTHORIZED_KEY` kann mehrere 64-stellige Schlüssel enthalten,
  durch Leerraum getrennt (die erzeugte Datei hält sie unmittelbar
  hintereinander); neu `TAMXOS_PASSWORD_SHA256` (64 Hex-Ziffern, nur Nullen
  schalten die Passwortanmeldung ab), in `tamxos.toml` `[generated]` auf
  `kernel/keys/password_sha256.bin` abgebildet, als Docker-Build-Argument
  weitergereicht (`docker/Dockerfile`, `docker/compose.yml`), von
  `scripts/init-env.ps1` ergänzt, wenn sie fehlt (Voreinstellung: das SHA-256
  von `tamxos`, damit sich für bestehende Einrichtungen nichts ändert;
  `-Password <text>` setzt ein anderes, `-KeyOnly` schreibt Nullen),
  `.env.example` aktualisiert. `kernel_embed_fallback` in `kernel/main.tmxl`
  liefert die neue Datei an den Compiler auf TamXOs.
- `kernel/net/base64.tmxl`: `base64_decode(src: @u8, len: u64, out: @u8,
  cap: u64) -> u64` (liefert die Länge, `BASE64_BAD` bei ungültiger Eingabe,
  Padding wird akzeptiert).
- `kernel/ssh/kex.tmxl`, neue Prozeduren (die alten bleiben als dünne Hüllen,
  bis der Lead `ssh.tmxl` umverdrahtet):

  ```
  proc kex_key_allowed(pk: @u8, len: u64) -> bool in any          -- an embedded key, or an ssh-ed25519 line of .ssh/authorized_keys
  proc kex_verify_signature_for(pk: @u8, sig: @u8, data: @u8, len: u64) -> bool in any
  proc kex_password_enabled() -> bool in any
  proc kex_password_ok(p: @u8, len: u64) -> bool in any            -- SHA-256 of the offered password equals the embedded hash
  proc kex_auth_methods() -> str in any                            -- "publickey,password" or "publickey"
  ```

  `.ssh/authorized_keys` wird bei jeder Prüfung über `fs_read` gelesen
  (höchstens 16 KiB); Zeilen, die leer sind, mit `#` beginnen oder nicht
  `ssh-ed25519 <base64>` lauten, werden übersprungen; der dekodierte Blob muss
  aus dem String `ssh-ed25519` plus einem 32-Byte-String bestehen.
- `kernel/ssh/random.tmxl`: `random_init` mischt 64 `rdrand`-Werte ein, wenn
  CPUID-Leaf 1 sie meldet (ECX-Bit 30), sonst 256 Timing-Jitter-Proben (das
  niedrige Byte der Differenz zweier Zeitstempelzähler-Lesungen um eine kurze
  Schleife); `random_reseed()` mischt 4 `rdrand`-Werte ein (oder 16
  Jitter-Proben) und wird vom Schlüsselaustausch aufgerufen, bevor er seinen
  flüchtigen Schlüssel erzeugt; `random_source() -> u64` (1 rdrand, 0 Jitter);
  `random_selftest()`; die Befehle stammen aus einer `asm proc` mit `cpuid`
  und `rdrand` (mit `db` kodiert, falls der Encoder sie nicht kennt), die
  `rdrand` höchstens 10-mal wiederholt, bis das Carry-Flag gesetzt ist.
  `main.tmxl` protokolliert `kernel: random pool seeded from the hardware
  source` (oder `from timing jitter`; seit 1.19.0, als der RNG200 des Pi
  als zweite Quelle dazukam, nennt die Zeile nicht mehr `rdrand`) und
  ergänzt den Selbsttest `random`.
- Tests: `kernel/net/tests/base64_test.tmxl` (neu oder erweitert: RFC-4648-Vektoren,
  Padding, ungültige Eingabe), ein kex-Host-Test für den
  `authorized_keys`-Parser auf einer RAM-Platte (gültige Zeile, Kommentar,
  falscher Typ, fehlerhaftes Base64, mehrere Schlüssel) und für den
  Passwort-Hash; `scripts/auth-test.ps1`: erzeugt mit `ssh-keygen` einen
  temporären Ed25519-Schlüssel, zeigt, dass er sich nicht anmelden kann, lädt
  seinen öffentlichen Schlüssel mit `scp` nach `.ssh/authorized_keys` hoch,
  meldet sich damit an, entfernt die Datei und zeigt, dass er wieder
  abgewiesen wird.

## Lead

Verdrahtet die Benutzerauthentifizierung in `ssh.tmxl` auf die neuen
`kex_*`-Prozeduren um (die Methodenliste, die Schlüsselprüfung je angebotenem
Schlüssel, die Signatur mit dem angebotenen Schlüssel, der Passwort-Hash) und
entfernt `SSH_PASSWORD`; misst `build tamxos.toml` auf TamXOs vor und nach dem
Cache; führt die Server-Suite sowie `sftp-test.ps1` und `auth-test.ps1` aus;
Doku (README, CONTRIBUTING.md, Roadmap, deutsche Seiten).
