*Deutsche Fassung von [docs/guide/login.md](../../guide/login.md); das englische Original ist maßgeblich.*

# Anmelden

TamXOs hat drei Zugänge: den SSH-Server (eine Shell, `scp` und `sftp`), den
Desktop im Browser und den nativen Viewer `tamxos-view`. Alle drei verlangen
einen Nutzer aus `/etc/users` ([users.md](users.md)).

Seit M40 lauscht jeder Zugang nur, wenn er offen ist: `access` in der Shell
zeigt, welche ([shell.md](shell.md#access-zugang-onoff--admins)), und ein Admin
öffnet einen mit `access web on` oder `access viewer on`. Ein Stick hält
jeden Zugang zu, solange sein Admin kein Passwort hat
([stick.md](stick.md#der-erste-start)). Eine Installation vom Stick
fragt, welche Zugänge das installierte System öffnet, mit SSH als
Vorgabe, weil SSH erreichbar bleibt, wenn Bildschirm, Grafik oder eine
Tastatur versagen ([install.md](install.md#4-installieren)). Ein Container, der aus einer `.env` eingerichtet ist, und ein
System, das vor M40 installiert wurde, öffnen nur SSH. Die Portnummern unten
sind die von `tamxos`; `tamxos-next` hat eigene
([zweite Instanz](#die-zweite-instanz-tamxos-next)).

## SSH

```
ssh -p 2222 bob@<host>
```

```
TamXOs shell. Type help.
tamxos:/# whoami
bob
tamxos:/# pwd
/home/bob
tamxos:/# exit
bye
```

- Die Sitzung läuft mit den Rechten ihres Nutzers und beginnt in dessen
  Home: `/` für `tam`, `/home/<name>` für alle anderen.
- Bis zu vier Sitzungen laufen gleichzeitig, von beliebigen Nutzern. Eine
  fünfte Verbindung wird sofort geschlossen.
- Der Shell-Prompt nennt das Arbeitsverzeichnis: `tamxos:/# ` für einen
  Admin in der Wurzel, `tamxos:~$ ` für einen Nutzer zu Hause;
  [shell.md](shell.md) listet die Befehle.
  `exit` beendet die Sitzung.

### Mit einem Schlüssel

TamXOs akzeptiert nur Ed25519-Schlüssel (`ssh-ed25519`). Ein Schlüssel darf
sich anmelden, wenn er

- einer der Schlüssel in `TAMXOS_AUTHORIZED_KEY` der `.env` ist – nur für
  `tam` ([users.md](users.md#die-env-werte));
- eine `ssh-ed25519`-Zeile in `~/.ssh/authorized_keys` im Home des Nutzers
  ist und die Datei dem Nutzer, dem System oder einem Admin gehört. Eine
  Datei, die jemand anderem gehört, wird ignoriert.

TamXOs liest `authorized_keys` bei jeder Anmeldung, ein neuer Schlüssel
gilt also sofort. `-i <Schlüsseldatei>` angeben, wenn der Schlüssel nicht
einer ist, den `ssh` von selbst probiert.

Ein Admin legt den ersten Schlüssel eines neuen Nutzers ab:

```
scp -O -P 2222 bob.pub tam@<host>:/home/bob/.ssh/authorized_keys
```

Ein Nutzer, der sich schon anmelden kann, etwa mit einem Passwort, legt
einen Schlüssel selbst ab:

```
scp -O -P 2222 ~/.ssh/id_ed25519.pub bob@<host>:.ssh/authorized_keys
```

Beide Befehle ersetzen die Datei. Um die vorhandenen Schlüssel zu behalten,
die Datei zuerst auf den eigenen Rechner kopieren, die neue Zeile anfügen
und zurückkopieren. `scp` legt das fehlende Verzeichnis `.ssh` an.

### Mit einem Passwort

Hat der Nutzer ein Passwort, fragt `ssh` danach, nachdem die probierten
Schlüssel abgelehnt wurden:

```
bob@<host>'s password:
```

TamXOs speichert Passwörter als PBKDF2-Hashes; eine Prüfung dauert etwa
0,2 s. Nutzer ohne Passwort (`*` in `/etc/users`) können sich nur mit einem
Schlüssel anmelden. [users.md](users.md#passwörter) beschreibt, wie ein
Passwort gesetzt wird.

### Wenn die Anmeldung scheitert

Ein unbekannter Nutzer, ein falscher Schlüssel und ein falsches Passwort
bekommen dieselbe Antwort, sodass niemand herausfinden kann, welche Namen
existieren:

```
bob@<host>: Permission denied (publickey,password).
```

Nach fünf abgelehnten Anfragen in einer Verbindung schließt TamXOs sie mit
`too many authentication failures`.

### Ein Befehl

Ein Befehl hinter dem Host läuft als eine Shell-Zeile, danach endet die
Sitzung. Banner und Prompt kommen zuerst, die Shell gibt die Zeile als Echo
aus, und kein `bye` folgt:

```
ssh -p 2222 bob@<host> "ls -l"
```

```
TamXOs shell. Type help.
tamxos:/# ls -l
drwxr-x tam                     64 .ssh
-rw-r-- bob                      5 note.txt
2 entries
```

Der Rest der Eingabe erreicht diese eine Zeile, sodass `passwd` seine zwei
Zeilen von der Standardeingabe liest:

```
printf 'a-new-password\na-new-password\n' | ssh -p 2222 bob@<host> passwd
```

```
TamXOs shell. Type help.
tamxos:/# passwd
new password for bob:
retype new password:
password changed for bob
```

Das Passwort steht danach im Verlauf der lokalen Shell; wenn das eine Rolle
spielt, es am Prompt einer interaktiven Sitzung eingeben.

### Der Host-Schlüssel

Bei der ersten Verbindung zeigt `ssh` den Fingerabdruck des Host-Schlüssels
des Servers und fragt, ob ihm vertraut wird. Der Schlüssel bleibt über
Neustarts gleich: Er stammt aus `TAMXOS_HOST_SEED` in der `.env`, wenn
dieser nicht nur aus Nullen besteht, sonst aus `/etc/ssh/host_key`, das
TamXOs beim ersten Start schreibt
([users.md](users.md#der-host-schlüssel)). Eine neue Platte oder ein
geänderter `TAMXOS_HOST_SEED` ergibt einen neuen Host-Schlüssel, und `ssh`
warnt dann, dass sich die Kennung des Zielrechners geändert hat; den alten
Eintrag mit `ssh-keygen -R "[<host>]:2222"` entfernen.

## Der Desktop im Browser

`http://<host>:8080/` öffnen. Die Seite zeigt ein Anmeldeformular mit dem
Titel „TamXOs desktop“, den Feldern user und password und dem Knopf
„log in“.

- Der Browser berechnet den PBKDF2-Hash des Passworts selbst, mit dem Salt
  und der Iterationszahl, die der Server sendet, und beweist ihn mit einem
  HMAC über eine frische Zufalls-Challenge. Das Passwort überquert nie das
  Netz. Über `http://` überqueren die Bilder des Desktops und die
  Tastenanschläge es dagegen im Klartext; [HTTPS](#https) benutzen, wenn
  dem Netz nicht zu trauen ist.
- Nach der Anmeldung steht in der Statusleiste `logged in as bob`, und der
  Desktop zeigt ein Terminal mit einer Shell, die als dieser Nutzer in
  seinem Home läuft. Ins Bild klicken, um ihm die Tastatur zu geben.
- Die Seite behält, solange sie offen ist, den abgeleiteten Hash, nicht das
  Passwort, und meldet sich von selbst wieder an, wenn die Verbindung
  abbricht. Ein Neuladen der Seite vergisst ihn.
- Kopieren und Einfügen gehen mit der Zwischenablage Ihres Rechners
  (M65): Text in einem Shell-Fenster mit der Maus auswählen, einfügen
  mit Strg+V ([desktop.md](desktop.md#fenster)). Über `http://` lässt
  der Browser die Seite erst nach einem Klick kopieren, dann erscheint
  ein Knopf `copy` in der Leiste.
- Auf einem Handy oder Tablet (M66, 0.58.0) nimmt der Desktop nach der
  Anmeldung die Form des Handys an: Die Seite nennt TamXOs ihre Größe,
  und der Desktop wird für sie gezeichnet, sodass er den Bildschirm ohne
  Zoomen und Schieben füllt, jedes Fenster bildschirmfüllend
  ([desktop.md](desktop.md#auf-einem-handy)). Ein Drehen des Handys oder
  das Öffnen seiner Tastatur gibt dem Desktop die neue Form. Ein Tippen
  klickt und öffnet ein Symbol, ein Wischen nach oben oder unten rollt
  wie das Rad. Unter dem Bild hält eine Leiste die Tasten, die dem Handy
  fehlen: `⌨` öffnet die Tastatur des Handys, `drag` lässt Berührungen
  die linke Taste drücken und ziehen, um ein Fenster zu bewegen oder
  Text zu wählen, `zoom` ändert die Größe der Schrift (Skala 1,5, 2 und
  1, vom Browser behalten), dann Esc, Tab, Strg für den nächsten
  Buchstaben und die Pfeile; `Fn` fügt Pos1, Ende, Bild auf, Bild ab,
  Entf, Umschalt+Einfg und F1 bis F11 hinzu; seit 1.4.2 erreichen die
  Tasten der Leiste auch ein Programm mit Rohtasten, etwa ein Spiel.
  `keys` in der Statusleiste blendet die Leiste auf jedem Gerät ein oder
  aus. Die Seite spielt den Ton, den ein Programm schickt, etwa den
  eines Videos (0.60.0), sobald die Seite berührt, angeklickt oder
  getippt wurde; `stats` in der Statusleiste legt drei Zeilen über das
  Bild, jede Sekunde erneuert (0.62.0): Rate und Stücke des Tons, den
  kleinsten Vorlauf, den der eingeplante Ton beim Eintreffen eines
  Stücks hatte, die längste Lücke zwischen Stücken, die Leerläufe und
  die als `late` verworfenen Stücke, solange der Ton mehr als 0,3 s
  voraus lag,
  die Rate der Kacheln und die Nachrichten, die sie tragen (1.4.1), und
  den Zustand des Audiokontexts, mit `viewers` in der Shell als TamXOs'
  Seite davon ([shell.md](shell.md#viewers)). Solange das Handy den
  Desktop hat, zeigt ein Browser auf einem PC die Form des Handys und
  der Monitor den Anmeldebildschirm (0.67.0,
  [desktop.md](desktop.md#ein-ort-zugleich)); meldet das Handy sich ab
  oder ein Browser mit Maus sich an, kehrt die Form des Monitors zurück.

Fehler unter dem Formular:

| Meldung | Bedeutung |
| --- | --- |
| `wrong user or password` | der Name ist unbekannt, der Nutzer hat kein Passwort oder das Passwort ist falsch |
| `the desktop belongs to another user` | jemand anderes ist am Desktop angemeldet |
| `enter a user name` | das Feld user ist leer |
| `logout ended the session` | jemand hat im Terminal `logout` getippt; erneut anmelden |

Nach drei fehlgeschlagenen Anmeldungen schließt der Server die Verbindung;
die Seite verbindet sich mit dem nächsten `log in` neu. Eine Verbindung,
die sich nicht binnen einer Minute anmeldet, wird ebenfalls geschlossen
(0.56.1), und eine Seite am Anmeldeformular verbindet sich dann nicht
von selbst neu, damit eine liegengelassene Seite oder ein vor der
Anmeldung verschwundener Browser keinen der vier Viewer-Plätze hält;
ein angemeldeter Viewer bekommt alle 30 s einen Ping, und einer, dessen
Gerät verschwand, fällt weg, sobald seine Daten unbeantwortet bleiben.
Eine Seite, die angemeldet war, verbindet sich wie bisher von selbst
neu, wenn die Verbindung abbricht.

### Wer den Desktop benutzen darf

TamXOs hat eine Desktop-Sitzung, bis zu vier Betrachter und den lokalen
Bildschirm ([desktop.md](desktop.md#die-sitzung)).

- Der erste Nutzer, der sich anmeldet, besitzt die Sitzung; jedes
  Shell-Fenster läuft als dieser Nutzer. Die Sitzung beginnt mit dem
  leeren Desktop; Enter oder das Symbol öffnet ein Shell-Fenster
  ([desktop.md](desktop.md#fenster)).
- Weitere Betrachter müssen sich als derselbe Nutzer oder als Admin
  anmelden. Ein Admin, der beitritt, sieht die Fenster des Besitzers und
  tippt hinein, mit den Rechten des Besitzers.
- Verlässt der letzte Betrachter die Sitzung und ist am lokalen Bildschirm
  niemand angemeldet, meldet sich der Desktop ab und schließt jedes
  Fenster, sodass der nächste Nutzer nichts von der Sitzung sieht.
- `exit` in einem Shell-Fenster schließt es; `logout` oder das Menü des
  Ausschaltknopfs beendet die Sitzung für alle.
- Ein Nutzer ohne Passwort kann sich am Desktop nicht anmelden. Auf einer
  frischen Installation, deren `.env` `tam` kein Passwort gab, zuerst per
  SSH mit einem Schlüssel anmelden und `passwd` ausführen.

### HTTPS

Stattdessen `https://<host>:8444/` öffnen (`tamxos`; `tamxos-next` benutzt
8445). Die Seite ist dieselbe, und der WebSocket läuft über TLS 1.3, sodass
die Bilder, die Tastenanschläge und die Anmeldung verschlüsselt sind. Die
Seite unter `http://<host>:8080/` zeigt in ihrer Statusleiste einen Link
„switch to HTTPS“, der dorthin führt.

- **Das Zertifikat ist selbst signiert.** TamXOs erzeugt es beim ersten
  Start und hält es in `/etc/tls` ([users.md](users.md#das-tls-zertifikat)),
  sodass es über Neustarts hinweg dasselbe bleibt. Keine Zertifizierungsstelle
  hat es signiert, deshalb warnt der Browser beim ersten Besuch („Ihre
  Verbindung ist nicht privat“, `NET::ERR_CERT_AUTHORITY_INVALID` oder
  ähnlich). Erst weitermachen, wenn der Fingerabdruck verglichen ist.
- **Der Fingerabdruck** steht im Startprotokoll der Maschine, einmal je
  Start, zum Beispiel auf dem Server:

  ```
  docker logs tamxos | grep tls:
  ```

  ```
  tls: certificate from disk
  tls: sha256 fingerprint 3A:9F:…:C4
  ```

  `tls: new certificate` erscheint beim ersten Start einer Platte. Der
  Browser zeigt denselben SHA-256-Fingerabdruck in den
  Zertifikatsdetails seiner Warnseite (auf „Nicht sicher“ klicken und das
  Zertifikat öffnen). Alle 32 Paare vergleichen. Ein anderer Wert heißt, dass
  man nicht mit dem eigenen TamXOs spricht.
- **Import statt Warnung.** `http://<host>:8080/tamxos.crt` (auch
  `https://<host>:8444/tamxos.crt`) liefert das Zertifikat als Datei; die
  Seite verlinkt es als „certificate“. Zuerst seinen Fingerabdruck
  vergleichen, dann zu den vertrauenswürdigen Zertifikaten des Browsers oder
  des Systems hinzufügen. Die Warnung bleibt dann aus, solange das Zertifikat
  dasselbe ist; eine neue Platte oder ein gelöschtes `/etc/tls` erzeugt ein
  neues, und der alte Import passt nicht mehr. Die Datei über einfaches HTTP
  zu holen beweist für sich nichts; der Fingerabdruck tut es.
- **Was sich nicht verbindet.** TamXOs spricht nur TLS 1.3 mit
  `TLS_CHACHA20_POLY1305_SHA256` und `x25519`. Das tut jeder aktuelle
  Browser. Der eigene TLS-Stack von Windows (Schannel), den
  `Invoke-WebRequest` von PowerShell, .NET und `curl.exe` von Windows
  benutzen, bietet nur AES-GCM an und kann sich nicht verbinden; einen
  Browser benutzen, oder `curl` und `openssl` unter Linux. TLS 1.2 und
  älter werden abgelehnt.
- **Einfaches HTTP bleibt** auf Port 8080 (8081), die Seite funktioniert
  dort wie bisher. Jeder im Netz kann lesen und ändern, was es überquert.
- **Manche Systeme lehnen ein Zertifikat ab, das zehn Jahre gilt**
  (Apples Grenze liegt bei 825 Tagen). Die Warnung lässt sich dann nicht
  übergehen, oder der Import wird abgelehnt.

## Der native Viewer

`tamxos-view.exe` ist ein Viewer für Windows (`clients/native`, gebaut mit
`cargo build --release`, oder fertig in `tamxos-view-windows.zip` eines
Releases seit 1.19.0). Er zeigt denselben Desktop über Port 5900.

Der native Viewer benutzt kein TLS: Seine Bilder und Tastenanschläge
überqueren das Netz im Klartext, nur der Anmeldenachweis nicht. Benutzen Sie ihn nur in
einem vertrauenswürdigen Netz; der SSH-Server von TamXOs leitet keine
Ports weiter.

```
tamxos-view [--user <name>] <host>[:port]                        open a viewer window
tamxos-view [--user <name>] --probe <host>[:port]                print the screen size and count tiles for 3 s
tamxos-view [--user <name>] --snapshot <file.png> <host>[:port]  save the screen as a PNG
```

- Der Standardport ist 5900 und der Standardnutzer `tam`.
- Das Passwort kommt aus der Umgebungsvariable `TAMXOS_VIEW_PASSWORD` oder,
  wenn sie nicht gesetzt ist, aus einer Abfrage ohne Echo:
  `password for tam at <host>:5900: `.
- Die Anmeldung läuft wie im Browser: Der Viewer berechnet den Hash und
  sendet einen Beweis, nie das Passwort.
- Der Fenstertitel zeigt den Zustand, zum Beispiel `TamXOs – tam@<host>`.
  Eine abgelehnte Anmeldung setzt `(login failed)` in den Titel und gibt
  `tamxos-view: <host>:5900: login failed: wrong user or password` aus; gehört
  der Desktop einem anderen Nutzer, zeigt der Titel `(desktop busy)`, und der
  Viewer versucht es alle zehn Sekunden neu.
- `--probe` und `--snapshot` geben `error: login failed: wrong user or
  password` aus und enden mit Exit-Code 1, wenn die Anmeldung abgelehnt wird.
- Nach `logout` im Terminal zeigt der Titel `(logged out)`, der Viewer gibt
  `tamxos-view: <host>:5900: logged out` aus und verbindet sich nicht mehr;
  zum Anmelden neu starten. Viewer, die vor M16b gebaut wurden, kennen diese
  Antwort nicht und melden sich von selbst wieder an.
- Der Viewer spielt den Ton, den ein Programm schickt, etwa den eines
  Videos, auf dem Standard-Ausgabegerät von Windows, etwa 0,1 s
  verzögert; Ton, der mehr als 0,3 s zurückliegt, verwirft er.
  Ohne Ausgabegerät gibt er einmal `tamxos-view: no sound: …` aus und
  zeigt den Desktop ohne Ton.

## Die zweite Instanz `tamxos-next`

Der Server betreibt neben `tamxos` einen zweiten Container, `tamxos-next`.
Eine neue Runde von TamXOs läuft dort zuerst; `tamxos` behält den
freigegebenen Stand, bis die Runde gemergt ist.

| | `tamxos` | `tamxos-next` |
| --- | --- | --- |
| SSH | `ssh -p 2222 <user>@<host>` | `ssh -p 2223 <user>@<host>` |
| Browser | `http://<host>:8080/` | `http://<host>:8081/` |
| Browser über TLS | `https://<host>:8444/` | `https://<host>:8445/` |
| nativer Viewer | `tamxos-view <host>` | `tamxos-view <host>:5901` |
| Echo | 7007 | 7008 |

Beide benutzen dieselbe `.env`, sodass die Schlüssel von `tam` aus
`TAMXOS_AUTHORIZED_KEY` auf beiden funktionieren. Alles auf der Platte ist
getrennt: auf einer Instanz hinzugefügte Nutzer, mit `passwd` geänderte
Passwörter, Schlüssel in `authorized_keys` und Dateien. Der Host-Schlüssel
ist nur dann auf beiden derselbe, wenn `TAMXOS_HOST_SEED` gesetzt ist; sonst
behält jede Instanz ihren eigenen in `/etc/ssh/host_key`.
