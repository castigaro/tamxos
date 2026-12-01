*Deutsche Fassung von [docs/guide/users.md](../../guide/users.md); das englische Original ist maßgeblich.*

# Nutzer und Rechte

Jede Anmeldung, jede Datei und jeder Shell-Befehl gehört zu einem Nutzer.
Diese Seite beschreibt die Nutzer, ihre Rollen und Passwörter, die Schlüssel,
mit denen sie sich anmelden, und die Werte in der `.env`, mit denen der
Server TamXOs startet.

## Nutzer

Die Nutzer stehen in der Textdatei `/etc/users`, eine Zeile je Nutzer:

```
tam:1:admin:/:pbkdf2-sha256$40000$<salt>$<hash>
bob:1000:user:/home/bob:*
```

| Feld | Inhalt |
| --- | --- |
| name | 1 bis 16 Bytes aus `a`–`z`, `0`–`9`, `_` und `-`, beginnend mit einem Buchstaben |
| number | die Nutzernummer, der Dateien gehören, von 1 bis 4294967294 |
| role | `admin` oder `user` |
| home | der absolute Pfad, in dem eine Sitzung beginnt |
| hash | das Passwort als PBKDF2-Hash-String oder `*` für kein Passwort |

- Nummer 0 ist das System selbst. Ihm gehören `/etc` und `/home`, und es
  meldet sich nie an; `ls -l` zeigt es als `system`.
- `tam` ist Nutzer 1, ein Admin mit dem Home `/`, sodass die Pfade früherer
  Runden weiter funktionieren. `tam` kann nicht gelöscht werden.
- Neue Nutzer bekommen die Nummern ab 1000 und das Home `/home/<name>`.
- `/etc/users` gehört dem System mit den Bits `60`: Nur das System und
  Admins dürfen es lesen oder schreiben. `/etc` gehört dem System mit den
  Bits `75`.
- TamXOs liest die Datei bei jedem Nachschlagen, eine Änderung gilt also
  sofort. Eine Zeile, die es nicht parsen kann, wird übersprungen und
  behalten; eine Zeile mit fehlerhaftem Hash zählt als Zeile ohne Passwort.

Die Shell-Befehle `users`, `useradd`, `userdel` und `passwd` verwalten die
Datei ([shell.md](shell.md#nutzer)). Für die Rolle gibt es keinen Befehl:
Ein Admin, der einen zweiten Admin möchte, ändert die Rolle in
`/etc/users`, etwa indem er die Datei per `scp` herunterkopiert, `user` in
`admin` ändert und sie zurückkopiert. Dabei die Zeile von `tam` unversehrt
lassen.

### Der erste Start

Startet TamXOs und findet kein `/etc/users`, legt es die Datei mit der
einzigen Zeile `tam:1:admin:/:<hash>` an, mit dem Hash aus `TAMXOS_PASSWORD`
in der `.env` oder `*`, wenn der nicht gesetzt ist. Die serielle Konsole
(`docker logs tamxos`) meldet es:

```
users: created /etc/users with tam, password from TAMXOS_PASSWORD
```

oder `users: created /etc/users with tam, no password`. Ein System, das
von einem Stick installiert wurde (M52b), bekommt stattdessen den bei der
Installation benannten Eigentümer: Der erste Admin, Nummer 1 mit dem
Home `/`, hat dessen Namen und Hash (`users: created /etc/users with
<name> from the install`; [install.md](install.md#4-installieren)).
Spätere Starts
melden die Anzahl, und jeder Start misst eine Passwortprüfung:

```
users: 2 users in /etc/users
users: a password check takes 240 ms (40000 iterations)
```

## Rollen

Admins bestehen jede Rechteprüfung des Dateisystems: Sie lesen und
schreiben jede Datei, auch `/etc/users` und den Host-Schlüssel. Außerdem
dürfen nur Admins

- `useradd`, `userdel` und `chown`;
- `passwd <name>` für einen anderen Nutzer;
- einen Kernel mit `install` in den Boot-Bereich schreiben und Kernel-Code
  mit `test` ausführen;
- `netloss`, den Schalter, der absichtlich Netzwerkpakete verwirft;
- der Desktop-Sitzung eines anderen Nutzers beitreten
  ([login.md](login.md#wer-den-desktop-benutzen-darf)).

Jeder Nutzer darf sich anmelden, mit den Dateien arbeiten, die die Rechte
erlauben, das eigene Passwort ändern und `parse`, `check`, `build` und `run`
benutzen.

Was die Rechte nicht abdecken: `run` führt ein Programm im Kernel aus. Seine
Prüfungen schützen vor Fehlern, nicht vor einem feindlichen Programm, das
sie abschalten und dann mit den Rechten des Kernels handeln kann
([tooling.md](../language/tooling.md#der-compiler-auf-tamxos)). Anmeldungen
nur an Menschen vergeben, denen man das ganze System anvertrauen würde.

## Home-Verzeichnisse

`useradd` legt `/home/<name>` für den neuen Nutzer an, im Besitz des Nutzers
mit den Bits `75`. `/home` selbst gehört dem System, sodass Nutzer neben
ihren Homes nichts anlegen können. `userdel` entfernt die Zeile aus
`/etc/users`, lässt aber das Home und seine Dateien stehen.

Mit den Standard-Bits dürfen andere Nutzer die eigenen Dateien lesen und
die eigenen Verzeichnisse auflisten. Um etwas für sich zu behalten:

```
tamxos:/# chmod 60 secret.txt
secret.txt: rw----
tamxos:/# chmod 70 /home/bob
/home/bob: rwx---
```

[files.md](files.md#rechte) erklärt die Bits.

## Passwörter

TamXOs speichert ein Passwort als PBKDF2-HMAC-SHA256 mit einem zufälligen
Salt von 16 Bytes, 40000 Iterationen und einem Hash von 32 Bytes,
geschrieben als

```
pbkdf2-sha256$<iterations>$<salt as 32 hex digits>$<hash as 64 hex digits>
```

mit kleingeschriebenen Hex-Ziffern und einer Iterationszahl von 1 bis
1000000. Eine Prüfung dauert etwa 0,2 s.

Es gibt vier Wege, ein Passwort zu setzen:

- `passwd` setzt das eigene, `passwd <name>` (Admins) das eines anderen
  Nutzers; die Shell fragt zweimal ohne Echo
  ([shell.md](shell.md#passwd-name)).
- `useradd <name> <hash>` legt einen Nutzer mit einem anderswo berechneten
  Hash an, so wie es `scripts/users-test.ps1` in PowerShell 7 tut.
- `useradd <name>` ohne Hash legt einen Nutzer ohne Passwort an; ein Admin
  führt danach `passwd <name>` aus.
- `TAMXOS_PASSWORD` in der `.env` gibt `tam` ein Passwort, aber nur, wenn
  TamXOs `/etc/users` anlegt. Eine spätere Änderung hat keine Wirkung;
  `passwd` benutzen.

Ein Nutzer ohne Passwort meldet sich per SSH nur mit einem Schlüssel an und
kann sich am Desktop gar nicht anmelden.

Für die Desktop-Anmeldung ist der Hash so gut wie das Passwort, da der
Browser die Kenntnis des Hashes beweist, nicht die des Passworts. Er
verlässt `/etc/users` nie, das nur das System und Admins lesen können.

## Schlüssel

Ein Nutzer meldet sich per SSH mit einem Ed25519-Schlüssel an, wenn der
Schlüssel in `~/.ssh/authorized_keys` im Home des Nutzers steht, eine
`ssh-ed25519`-Zeile je Schlüssel, so wie `ssh-keygen` öffentliche Schlüssel
schreibt:

```
ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI… bob@laptop
```

- Die Datei zählt nur, wenn sie dem Nutzer, dem System oder einem Admin
  gehört; eine von einem anderen Nutzer geschriebene Datei wird ignoriert.
- TamXOs liest die ersten 16 KiB der Datei bei jeder Anmeldung, ein neuer
  Schlüssel gilt also sofort und ein entfernter hört sofort auf zu gelten.
- Für `tam` gelten zusätzlich die Schlüssel in `TAMXOS_AUTHORIZED_KEY` der
  `.env`, sodass die erste Anmeldung keine Datei auf der Platte braucht.

[login.md](login.md#mit-einem-schlüssel) zeigt, wie ein Schlüssel dorthin
kopiert wird.

## Der Host-Schlüssel

Der SSH-Server weist sich mit einem Ed25519-Host-Schlüssel aus. TamXOs nimmt
dessen 32-Byte-Seed aus der ersten Quelle, die einen hat:

1. `TAMXOS_HOST_SEED` in der `.env`, wenn er nicht nur aus Nullen besteht;
2. die Datei `/etc/ssh/host_key` (32 Bytes, dem System gehörend, Bits `60`);
3. der Zufallspool – TamXOs schreibt den neuen Seed dann nach
   `/etc/ssh/host_key`, sodass der nächste Start denselben Schlüssel zeigt.

Die serielle Konsole nennt die Quelle in ihrer `keys:`-Zeile:

```
keys: fw_cfg, host key from disk, 1 authorized keys, password on
```

Der erste Teil sagt, ob der Container die `.env` übergeben hat (`fw_cfg`,
`no fw_cfg file`, `no fw_cfg device`), der zweite, woher der Host-Schlüssel
kam (`host key from fw_cfg`, `host key from disk`, `new host key`), dann
die Zahl der Schlüssel in `TAMXOS_AUTHORIZED_KEY` und ob `TAMXOS_PASSWORD`
einen Hash enthält (`password on`) oder nicht (`password off`).

## Das TLS-Zertifikat

Der Desktop über HTTPS ([login.md](login.md#https)) weist sich mit einem
selbst signierten Zertifikat aus. TamXOs erzeugt es beim ersten Start
zusammen mit einem P-256-Schlüssel und hält beide in `/etc/tls`, dem System
gehörend:

| Datei | Bits | Inhalt |
| --- | --- | --- |
| `/etc/tls/key` | `60` | der private Schlüssel (32 Bytes); nur das System und Admins können ihn lesen |
| `/etc/tls/cert.der` | `64` | das Zertifikat in DER-Form, zehn Jahre gültig, ausgeliefert als `/tamxos.crt` |

Spätere Starts laden das Paar, sodass das Zertifikat dasselbe bleibt. Die
serielle Konsole meldet, woher es kam, und seinen Fingerabdruck:

```
tls: certificate from disk
tls: sha256 fingerprint 3A:9F:…:C4
```

`tls: new certificate` steht für ein eben erzeugtes Paar. Für ein neues
Zertifikat als Admin beide Dateien löschen (`rm /etc/tls/key`,
`rm /etc/tls/cert.der`) und neu starten; Browser warnen dann wieder. Eine
Platte, die sich nicht beschreiben lässt, bekommt bei jedem Start ein neues
Zertifikat (`tls: cannot write /etc/tls, the certificate changes with the
next boot`).

## Die `.env`-Werte

Die nicht versionierte Datei `.env` im Repository enthält die Geheimnisse,
mit denen der Server TamXOs startet. `scripts/deploy.ps1` kopiert sie auf den
Server, der Container reicht sie beim Start an den Kernel weiter, und das
Disk-Image trägt nichts davon. Sie gelangt nie ins Repository.

| Variable | Inhalt |
| --- | --- |
| `TAMXOS_HOST_SEED` | der Seed des Host-Schlüssels als 64 Hex-Ziffern; lauter Nullen = der Schlüssel in `/etc/ssh/host_key` |
| `TAMXOS_AUTHORIZED_KEY` | die rohen 32 Bytes jedes Ed25519-Public-Keys, der sich als `tam` anmelden darf, als Hex, mehrere durch Leerzeichen getrennt; lauter Nullen = keiner |
| `TAMXOS_PASSWORD` | der PBKDF2-Hash-String des Passworts von `tam` oder `*` für keines; nur gelesen, wenn `/etc/users` angelegt wird |
| `TAMXOS_DISK_PASSPHRASE` | optional: die Passphrase der verschlüsselten Platte, 8 bis 128 druckbare ASCII-Zeichen; sie entsperrt die Platte beim Start und verschlüsselt eine leere ([disk.md](disk.md#die-passphrase-in-der-env)) |

Das frühere `TAMXOS_PASSWORD_SHA256` wird nicht mehr gelesen; eine `.env`,
die es noch hat, lässt den Kernel `keys: TAMXOS_PASSWORD_SHA256 is no
longer used; set TAMXOS_PASSWORD` ausgeben. Ein Wert, der sich nicht parsen
lässt, wird als `keys: <variable> is malformed and ignored` gemeldet.

### scripts/init-env.ps1

Das Skript legt die `.env` an oder ergänzt eine vorhandene. Es braucht
PowerShell 7 (`pwsh`).

```
pwsh scripts/init-env.ps1 -Password <text>
```

| Option | Wirkung |
| --- | --- |
| keine | eine frische `.env` bekommt einen neuen Host-Schlüssel-Seed, den in `~/.ssh` gefundenen öffentlichen Schlüssel und `TAMXOS_PASSWORD=*`; eine vorhandene behält ihre Werte und bekommt nur, was fehlt |
| `-Password <text>` | setzt `TAMXOS_PASSWORD` auf den Hash des Textes, mit frischem Salt und 40000 Iterationen |
| `-KeyOnly` | setzt `TAMXOS_PASSWORD=*`: `tam` bekommt kein Passwort |
| `-PublicKey <file>` | nimmt `TAMXOS_AUTHORIZED_KEY` aus dieser Public-Key-Datei statt aus der `.pub`-Datei neben `TAMXOS_SSH_KEY` aus `scripts/site.env` (ohne sie `~/.ssh/id_ed25519.pub`) |
| `-DiskPassphrase <text>` | setzt `TAMXOS_DISK_PASSPHRASE` auf den Text; ohne die Option fügt das Skript keine hinzu und ändert keine |
| `-Force` | beginnt eine neue `.env`, statt die vorhandene zu ergänzen |

Es entfernt außerdem eine alte Zeile `TAMXOS_PASSWORD_SHA256`; dieser
ungesalzene Hash lässt sich ohne das Passwort selbst nicht in einen
PBKDF2-Hash umwandeln.

Zu bedenken: `TAMXOS_PASSWORD` initialisiert nur ein neues `/etc/users`. Auf
einer Installation, die schon Nutzer hat, das Passwort von `tam` mit
`passwd` auf TamXOs ändern.
