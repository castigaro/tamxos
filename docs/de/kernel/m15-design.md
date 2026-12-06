*Deutsche Fassung von [docs/kernel/m15-design.md](../../kernel/m15-design.md); das englische Original ist maßgeblich.*

# M15-Entwurf – der Seed als Archiv

M15 nimmt die Schlüssel aus dem Image, baut den Container ohne Rust aus einem
Bootstrap-Image und lässt TamXOs den Kernel bauen, den es selbst ausführt
(ADR 0021).

## Schlüssel zur Laufzeit (Agent E, Kernel)

- `kernel/arch/x86/fwcfg.tmxl`: die Firmware-Konfiguration von QEMU über den
  Selektor-Port 0x510 (16-Bit-Schreiben) und den Daten-Port 0x511 (8-Bit-Lesen,
  das fortschaltet). `fwcfg_present()` prüft die Signatur `QEMU` bei
  Selektor 0; `fwcfg_find(name, size)` durchläuft das Dateiverzeichnis bei
  Selektor 0x19 (eine Big-Endian-`u32`-Anzahl, dann Einträge aus einer
  Big-Endian-`u32`-Größe, einem Big-Endian-`u16`-Selektor, zwei reservierten
  Bytes und einem 56-Byte-Namen) und gibt den Selektor oder 0 zurück;
  `fwcfg_read(selector, buf, cap)` liest die ersten `cap` Bytes der Datei.
- `kernel/keys.tmxl`: `keys_parse(text, len)` liest Zeilen `NAME=VALUE` im
  `.env`-Stil (optionale Anführungszeichen um den Wert, `#`-Kommentare, Leerzeilen,
  CRLF oder LF, unbekannte Namen werden ignoriert) mit den drei Namen
  `TAMXOS_HOST_SEED` (32 Bytes in Hex), `TAMXOS_AUTHORIZED_KEY` (ein oder
  mehrere 32-Byte-Schlüssel in Hex, genau so, wie `scripts/init-env.ps1` sie
  schreibt und das `decode_hex` des Seeds sie akzeptiert) und
  `TAMXOS_PASSWORD_SHA256` (32 Bytes in Hex; lauter Nullen bedeutet kein
  Passwort). Ein fehlerhafter Wert wird mit einer Meldung ignoriert und lässt
  den Schlüssel ungesetzt. `keys_load()` (Kontext `boot`) liest
  `opt/tamxos/keys` über `fwcfg.tmxl` (höchstens 4096 Bytes) und wertet es aus;
  ohne Host-Seed nimmt es 32 Bytes aus dem Zufallspool. Es gibt eine Zeile auf
  der seriellen Konsole aus, zum Beispiel
  `keys: fw_cfg, host seed, 2 authorized keys, password off` oder
  `keys: no fw_cfg file, random host key, 0 authorized keys, password off`.
- `kernel/ssh/kex.tmxl` bezieht den Host-Seed, die autorisierten Schlüssel und
  den Passwort-Hash aus `keys.tmxl` statt aus den drei eingebetteten Dateien;
  `.ssh/authorized_keys` auf der Platte funktioniert wie bisher.
- `kernel/main.tmxl`: Der Zufallspool ist vor `keys_load()` bereit, und
  `keys_load()` läuft, bevor der Host-Schlüssel abgeleitet wird;
  `kernel_embed_fallback` liefert keine Schlüsseldateien mehr.
- `tamxos.toml` verliert den Abschnitt `[generated]`; der Seed behält die
  Funktion für Manifeste, die sie nutzen.
- Tests: `kernel/tests/keys_test.tmxl` für den Parser (eine vollständige `.env`,
  Anführungszeichen, CRLF, Kommentare, mehrere autorisierte Schlüssel, falsches
  Hex, ein fehlender Wert, ein Passwort aus lauter Nullen); die SSH-Host-Tests
  beziehen ihre Schlüssel über `keys.tmxl` statt aus eingebetteten Dateien.

## Container und Skripte (Lead)

- `docker/Dockerfile`: nur noch die Laufzeitstufe; sie kopiert
  `bootstrap/tamxos.img` aus dem Build-Kontext nach `/tamxos.img`.
- `docker/compose.yml`: keine Build-Argumente; die `.env` wird zum Compose-
  Secret `tamxos_env`; `TAMXOS_REINSTALL` stammt aus der Umgebung von
  `docker compose`, Vorgabe 0.
- `docker/run-qemu.sh`: übergibt `-fw_cfg name=opt/tamxos/keys,file=…`, wenn
  das Secret existiert; installiert das Bootstrap-Image wie bisher (frische
  Platte, `TAMXOS_REINSTALL=1`, ein geändertes Bootstrap oder kein selbst
  installierter Kernel).
- `scripts/bootstrap.ps1`: baut das Image mit dem Seed nach `build/bootstrap/`,
  gibt dessen SHA-256 aus und erstellt mit `-Publish` das Release
  `bootstrap-<date>-<commit>` mit dem Image als Anhang.
- `scripts/deploy.ps1`: nimmt das Bootstrap aus `-Bootstrap <file>` oder lädt
  den neuesten Release-Anhang `bootstrap-` mit `gh` herunter, packt es als
  `bootstrap/tamxos.img`, baut und startet den Container, lädt dann die
  Quellen hoch, führt `build tamxos.toml` und `install tamxos.img` auf TamXOs
  aus und startet den Container neu (`-NoSelfBuild` überspringt das,
  `-Reinstall` erzwingt das Bootstrap im Boot-Bereich).
- `scripts/selfhost-test.ps1` vergleicht weiterhin den Build von TamXOs mit dem
  des Seeds.

## Lead

Deployt zuerst aus einem lokalen Bootstrap, führt die Suite aus, veröffentlicht
ein Release nur mit Zustimmung des Nutzers, schreibt den Roadmap-Eintrag, die
Änderungen an README und `CONTRIBUTING.md` sowie die deutschen Seiten.
