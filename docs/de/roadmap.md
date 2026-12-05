*Deutsche Fassung von [docs/roadmap.md](../roadmap.md); das englische Original ist maßgeblich.*

# Roadmap

Jeder Meilenstein endet in einem Zustand, der im Container auf dem Heimserver
bootet. Nichts gilt als „fertig“, bevor `scripts/smoke.ps1` es dort bestätigt.

## M0 – Erster Boot im Container

Seed-Compiler (x86-Encoder, Assembler, TamXL v0, Image-Writer), Stage 1 und
Stage 2; der Kernel schreibt das Banner auf COM1 und zeichnet ein Testmuster
in den Framebuffer. Fertig, wenn `docker logs tamxos` `TamXOs 0.0.1 booted`
zeigt. Erreicht: Der Container auf dem Heimserver bootet bis zum Banner, der
Framebuffer ist eingerichtet und beschrieben, der Selbsttest folgt in M1.

## M1 – Kernel-Grundlagen

GDT/IDT, Exceptions, PIC und PIT, physischer Frame-Allocator aus der
E820-Karte, Paging, Kernel-Heap, PCI-Scan, Timer, Selbsttest-Framework über
die serielle Schnittstelle (`SELFTEST OK`), QEMU-Beendigung über
`isa-debug-exit`. Sprache: `handler ... at vector N`, `frame@`-Zeiger.

Erreicht: Der Kernel lädt seine eigene GDT und eine IDT mit 48 Handlern,
läuft mit aktivierten Interrupts und einem PIT-Takt von 100 Hz, verwaltet
physische Frames, kerneleigene Seitentabellen und einen Heap, scannt PCI (das
virtio-net-Gerät für M2 wird gefunden) und besteht auf dem Heimserver acht
Selbsttests. Die QEMU-Beendigung über `isa-debug-exit` ist zurückgestellt,
weil der ausgelieferte Container nach dem Selbsttest weiterlaufen muss;
`frame@`-Zeiger wandern nach M2.

## M2 – Netzwerk

virtio-net-Treiber, Ethernet, ARP, IPv4, ICMP, UDP, TCP (Handshake,
Neuübertragung, Fenster). Fertig, wenn ein TCP-Echo auf einem weitergeleiteten
Port `nc` vom Entwicklungsrechner beantwortet. Sprache: Feldtypen
`u16be`/`u32be`, getaggte Unions und `match`, benannte Arenen.

Erreicht: Ein gepollter virtio-net-Treiber und der Stack in TamXL (Ethernet,
ARP, IPv4, ICMP, UDP, TCP mit Stop-and-Wait und Neuübertragung) beantworten
ICMP von innen sowie TCP- und UDP-Echo vom Entwicklungsrechner durch den
Container; `scripts/echo-test.ps1` besteht. Auf spätere Meilensteine
verschoben: getaggte Unions und `match`, Arenen, `frame@`-Zeiger,
Überlastkontrolle, ein Persist-Timer und zufällige initiale Sequenznummern.

## M3 – SSH-Server

SHA-256/512, HMAC, X25519, Ed25519-Host-Schlüssel, ChaCha20-Poly1305,
SSH-Transport (RFC 4253), Benutzerauthentifizierung (RFC 4252, Public Key),
Verbindungsprotokoll (RFC 4254: session, pty-req, shell) und eine
Kernel-Shell. Fertig, wenn `ssh -p 2222 user@<homeserver>` die TamXOs-Shell
liefert. Sprache: `secret@`-Bereich, die Intrinsics `mul_wide` und
`add_carry`.

Erreicht: Ein unveränderter OpenSSH-Client meldet sich über den kerneleigenen
Stack an der Kernel-Shell an, mit curve25519-sha256, ssh-ed25519 und
chacha20-poly1305@openssh.com, in TamXL nach TweetNaCl und den RFCs
geschrieben; `scripts/ssh-test.ps1` besteht für Exec-Befehle und eine
interaktive Sitzung. Die Intrinsics `mul_wide` und `add_carry` wurden nicht
gebraucht. Zurückgestellt: Public-Key-Authentifizierung, Rekeying, mehrere
Sitzungen, `secret@`.

## M4 – Browser-Desktop

Compositor (Fenster, Terminal, Zeiger), minimaler HTTP-Server, WebSocket
(SHA-1, Base64, Framing), das projekteigene Frame-Protokoll (Kachel-Updates,
Eingabeereignisse), eingebettete Client-Seite. Fertig, wenn
`http://<homeserver>:8080` den Desktop zeigt und Maus und Tastatur
funktionieren.

Erreicht: Der Kernel liefert die Viewer-Seite aus und stuft `/ws` auf Port 80
hoch; der Desktop (Statusleiste, Terminalfenster mit der Shell, Zeiger) wird
als RLE-Kacheln von 32×32 Pixeln in ein Browser-Canvas gespiegelt, Tasten und
Maus gehen zurück, und `scripts/desktop-test.ps1` besteht. Jeweils ein Viewer;
das SSH- und das Desktop-Terminal teilen sich eine Shell. Zurückgestellt: eine
zweite Shell-Instanz, Fenster über das Terminal hinaus, Zeilenabstand in der
Terminal-Schrift.

## M5 – Nativer Client

Dasselbe Protokoll über rohes TCP, ein Rust-Client für Windows.

Erreicht: Der Kernel lauscht auf Port 5900 mit Nachrichten mit vorangestellter
Länge, und `clients/native` (Rust, nur Standardbibliothek, Win32 über von Hand
deklariertes FFI) zeigt den Desktop in einem Fenster, sendet Tasten und Maus
und bietet `--probe` und `--snapshot` für Tests; `scripts/native-test.ps1`
besteht mit vollständiger Kachelabdeckung. TCP erhielt ein
Go-Back-N-Sendefenster mit Fast Retransmit (ADR 0009), der Framebuffer einen
RAM-Schatten für Lesezugriffe.

## Aufräumen nach M5

Vor M6 erledigt: Public-Key-Anmeldung (`ssh-ed25519`, Schlüssel aus der nicht
versionierten `.env`), die Forschungsmodus-Anmeldung `none` abgeschaltet,
vom Client ausgelöstes Rekeying, zufällige initiale TCP-Sequenznummern,
`frame@`-Zeiger im Checker (479 Übergaben im Kernel gezählt, ein Ausweg mit
`trust` explizit gemacht), eine Shell-Instanz je Besitzer, Flusskontrolle für
die Shell-Ausgabe über SSH und Terminalzeilen von 10 px. Noch offen:
`secret@`, getaggte Unions und `match`, Arenen, mehrere SSH-Sitzungen,
Überlastkontrolle.

## M6 – Selbst-Hosting

virtio-blk und ein Dateisystem, der in TamXL geschriebene TamXL-Compiler,
der auf TamXOs läuft. Der Rust-Seed wird ausgemustert. Der Meilenstein läuft in
Schritten.

### M6a – Speicher

Ein gepollter virtio-blk-Treiber auf einer rohen 64-MiB-Platte im
Docker-Volume `tamxos-data`, das flache Dateisystem TamFS (4-KiB-Blöcke, 256
Inodes, zwölf direkte Blocknummern und ein indirekter Block je Datei,
Write-through), eine scp-Senke und -Quelle auf dem SSH-Sitzungskanal
(`scp -O`) und die Shell-Befehle `ls`, `cat`, `rm`, `write`, `df` und
`hexdump`. Fertig, wenn `scripts/storage-test.ps1` eine Datei hineinkopiert,
sie über die Shell und scp wieder liest und nach einem Container-Neustart
wiederfindet.

Erreicht: Der Container hält seine Platte im Volume `tamxos-data`; der Kernel
formatiert sie beim ersten Boot und hängt sie danach ein (auch über
Image-Neubauten hinweg), `scp -O` bewegt Dateien in beide Richtungen (1 MiB
in etwa drei Sekunden hinauf und unter zwei hinunter), die Shell listet,
gibt aus, dumpt, schreibt und entfernt Dateien, und `scripts/storage-test.ps1`
besteht einschließlich des Neustarts. Noch offen: Verzeichnisse, SFTP, ein
Block-Cache, mehr als eine Datei je scp-Sitzung, ein wiederaufnehmbares `cat`
statt des 80-KiB-SSH-Ausgabepuffers.

### M6b – Der Compiler in TamXL

Lexer, Parser, Checker, Code-Generator und x86-Encoder von TamXL, in TamXL
geschrieben, vom Seed gebaut und auf TamXOs über das Dateisystem laufend: Der
Compiler auf dem Kernel liest die Kernel-Quellen von der Platte und schreibt
ein neues Image. Fertig, wenn ein auf TamXOs gebautes Image im Container bootet
und den Selbsttest besteht.

Erreicht in Runde 1: Das Frontend (Lexer, Parser, Quell-Lader) und der
x86-Encoder sind nach TamXL unter `kernel/tamxl/` auf statischen Arenen
portiert (ADR 0011); die Portierung wurde über alle Kerneldateien und 1200
mutierte Varianten gegen den Seed geprüft, der Encoder gegen alle 250
Seed-Vektoren. Der Kernel-Baum gelangt mit `scp -O -r` auf die Platte, und der
Shell-Befehl `parse kernel/main.tmxl` auf TamXOs lädt die gesamte Kernel-Quelle
in der Reihenfolge des Seeds und meldet ihre Deklarationen. Offen: Checker
(Runde 2), Code-Generator, Assembler, Image-Writer und Manifest (Runde 3), der
Byte-für-Byte-Vergleich und der Installationspfad (Runde 4).

Erreicht in Runde 2: Der Checker (internierte Typen, Record-Layouts, die
Phasen und Fehlertexte des Seeds), der Assembler, der Manifest-Leser und der
Image-Writer sind portiert; der Checker stimmt bei jeder Kernel- und
Testdatei mit dem Seed überein, der Assembler reproduziert beide Boot-Dateien
Byte für Byte und stimmte bei 11.500 Zufallsprogrammen mit dem Seed überein.
Auf TamXOs meldet `check kernel/main.tmxl` die Zahlen des Seeds (931
Prozeduren, 377 Statics, 59 trust-Casts, 499 frame@-Übergaben); eingebettete
Dateien stammen von der Platte oder aus den eigenen Kopien des laufenden
Kernels. Offen: Code-Generator und Build-Treiber (Runde 3), der
Image-Vergleich und der Installationspfad (Runde 4).

Erreicht in Runde 3: Der Code-Generator und der Build-Treiber sind portiert;
`build tamxos.toml` auf TamXOs assembliert die Boot-Dateien, kompiliert den
Kernel aus den Quellen auf seiner Platte und schreibt `tamxos.img` in 1,5 s,
und `scripts/selfhost-test.ps1` bestätigt, dass dieses Image Byte für Byte
das Image ist, das der Seed aus demselben Baum baut (463360 Bytes). Da der
Compiler Teil der Kernel-Quellen ist, hat er sich selbst kompiliert. Offen:
der Installationspfad (Boot vom selbst gebauten Image) und eine Eigenheit des
Seeds, die die Portierung nachbilden musste: Ein mit `<-` zugewiesenes
schmales Lokal behält veraltete obere Bytes in seinem Slot, sodass ein
`i32`-Lokal, das sein Vorzeichen wechselt, falsch verglichen wird (Korrektur
im Seed und in der Portierung gemeinsam).

### M6c – Das selbst gebaute Image booten

Der Container bootet von der virtio-Platte; die ersten 4 MiB sind der
Boot-Bereich, TamFS folgt (ADR 0012). `install <image>` kopiert ein gebautes
Image in den Boot-Bereich und markiert es, und `run-qemu.sh` behält einen
selbst installierten Boot-Bereich über Neustarts hinweg, während ein neues
Deploy oder `TAMXOS_REINSTALL=1` das Seed-Image zurückspielt. Fertig, wenn
`scripts/install-test.ps1` auf TamXOs einen Kernel mit der Version
`0.0.4-self` baut, ihn installiert, den Container neu startet und dieses
Banner sieht und dann auf demselben Weg das Original wiederherstellt.

Erreicht: TamXOs baut, installiert und bootet seinen eigenen Kernel; der Seed
wird nur noch für das erste Image eines Containers gebraucht und als
Referenz, gegen die die Portierung verglichen wird. Stage 2 lädt Kernel bis zu
1136 Sektoren (568 KB; der Kernel mit dem Compiler hat 901). Offen: mehrere
SSH-Sitzungen (ein zweiter Client wird sofort abgewiesen, solange einer aktiv
ist, und die Testskripte wiederholen den Versuch), die i32-Lokal-Eigenheit des
Seeds und die Sprachmerkmale, von denen der Compiler profitieren würde
(getaggte Unions, `match`, Arenen).

## M7 – Entwickeln auf TamXOs

Der tägliche Ablauf zieht auf das System um: `run <test.tmxl>` übersetzt einen
Test im Host-Stil von der Platte mit dem Compiler in TamXL und führt ihn im
Kernel aus, `scripts/dev-test.ps1` führt jeden Test unter `kernel/**/tests/`
auf TamXOs aus, der SSH-Server nimmt vier Sitzungen gleichzeitig an, und die
Sprache erhält ein Referenzhandbuch unter `docs/language/` mit einem
deutschen Gegenstück unter `docs/de/` (jede Dokumentationsseite außer den
ADRs ist ab jetzt zweisprachig).

Erreicht: Alle 34 Host-Tests bestehen auf TamXOs in etwa 40 Sekunden
einschließlich Upload und Anmeldungen (der Kernel reserviert 192 MiB Frames
für die Programme, die er ausführt; die Maschine hat 512 MiB), vier
SSH-Sitzungen laufen nebeneinander, eine fünfte wird sofort abgewiesen, und
das Handbuch deckt lexikalische Struktur, Grammatik, Typen, Deklarationen,
Anweisungen, Ausdrücke, den Checker, den Code-Generator, Intrinsics, den
Assembler-Dialekt, die Werkzeuge und die Stilregeln ab. Der Rust-Seed bleibt
der Bootstrap und die Referenz für den Byte-Vergleich; die Entwicklung hängt
nicht mehr von ihm ab.

## M8 – Secret-Werte

Das dritte nominale Label (ADR 0013): `secret T` und `secret@T` folgen den
Werten durch Arithmetik und typisierte Parameter, und der Checker weist eine
Secret-Bedingung, -Schleifengrenze, -Indexierung und einen Secret-Operanden
einer Division zurück. Der Code-Generator ignoriert das Label, sodass Seed
und Port byteidentisch bleiben; das Speichern in schmale Lokale ist in beiden
behoben. Der Kurs unter `docs/course/` vermittelt die Sprache vom ersten
Programm bis zu einem auf TamXOs gebauten Shell-Befehl, mit einer deutschen
Fassung unter `docs/de/course/`.

Erreicht, und das Forschungsergebnis: Das Markieren der Krypto-Module und des
Schlüsselaustauschs ergab neun Checker-Meldungen. Zwei waren echte
Timing-Lecks – das Poly1305-Tag wurde mit einer Schleife mit vorzeitigem
Ausstieg verglichen, und die Prüfung des X25519-Shared-Secrets auf lauter
Nullen verzweigte bei jedem Byte – und beide sind mit Constant-Time-Code
behoben; zwei waren Helfer, die einen Secret-Parameter deklarieren mussten
(die Swap-Masken der Leitern), fünf waren Übergaben, die mit `trust` gelöst
wurden (öffentliche Werte in Secret-Parametern, der eingebettete Host-Seed).
Der Kernel meldet 2 Deklassifizierungen, 2 Secret-Stores und 36 an einfache
Helfer übergebene Secret-Zeiger. Das Label geht verloren, wo Secret-Daten in
unmarkierten Speicher geschrieben werden, sodass die Körperarithmetik
ungeprüft bleibt, und Übergaben werden gezählt statt zurückgewiesen: Die
mpint-Kodierung des Shared Secrets in `wire_write_mpint` verzweigt weiterhin
auf ihren führenden Bytes (ein akzeptiertes Leck, wie in anderen
Implementierungen). Offen: ein Zeigerparameter, der einfache und
Secret-Puffer annimmt, damit die Übergaberegel zum Fehler werden kann; der
verbleibende Fall des Speicherns in schmale Lokale über `frame@`-Zeiger;
getaggte Unions und `match`, Arenen.

## M9 – Getaggte Unions und match

`union`, `match` und `is` in Seed und Port (ADR 0014): ein Tag und ein
Payload-Wort, Literale, die Places zugewiesen werden, ein vollständiges
`match` mit Payload-Bindungen. Loads schmaler Lokale erweitern jetzt auf
64 Bit wie Loads aus dem Speicher, was den letzten Fall des Speicherns in
schmale Lokale schließt. Lektion 13 des Kurses lehrt Unions.

Erreicht, und die Beobachtungen: Der Port ist auf jeder Wurzel mit dem Seed
identisch; die ersten drei Aufrufstellen (die Konstantenwerte des Checkers,
die Arten der Static-Initialisierer, der scp-Sitzungszustand) wurden ohne
eine einzige Checker-Meldung umgestellt, und absichtliche Fehler auf Kopien
wurden wie erwartet gefunden – ein fehlender Fall, ein Payload auf einem Fall
ohne Payload, ein falsch geschriebener Fall, ein übrig gebliebener Vergleich
einer Union mit einer Zahl. Was der Checker nicht sehen kann, ist die
Bedeutung eines `u64`-Payloads: Das Vertauschen zweier wortgroßer Payloads
oder die Verwendung eines Blob-Index als Prozedurindex übersetzt sich und
wird nur von den Tests gefangen. Die Lesbarkeit verbesserte sich dort, wo
Arten implizite Payload-Felder trugen; die Kosten sind die leeren Zweige, die
für die Vollständigkeit nötig sind, und der Wächter `match`/`else return`,
um in geradlinigem Code einen Payload herauszunehmen. Offen: Zweige mit
mehreren Fällen (`case A, B then`), eine `if let`-artige Form, eigene
Indextypen für Payloads, Arenen und der Secret-Zeigerparameter aus M8.

## M10 – Indextypen und zwei Match-Formen

`type Name = IntType` (eigene Ganzzahltypen), `case A, B then` und
`if u is Case(x) then` in beiden Compilern (ADR 0015), auf jeder Wurzel
identisch; das Image bleibt durch benannte Typen unverändert. Lektion 14 lehrt
`secret` und Indextypen, Lektion 13 die beiden Formen.

Erreicht, und die Messung, die ein negatives Ergebnis ist: Eigene Typen für
die Blob-, Prozedur-, Static- und Typindizes des Compilers lösten 168
Checker-Meldungen aus und fanden keine echte Verwechslung; 47 der Meldungen
brauchten ein neues `as` (aus Zählern berechnete Indizes, gemeinsame
`u64`-Felder wie Knotenoperanden und Fixup-Indizes, Kodierungen Index plus
eins), 48 lenkten eine bestehende Erweiterung um, 73 waren Signaturen, die
folgen mussten. Knoten- und Namens-IDs wurden auf Kopien gemessen und nicht
übernommen: Hunderte Änderungen, ohne dass etwas gefangen wurde, weil fast
jede Prozedur sie berührt. Arrays tragen keinen Indextyp, also wird ein
rohes `table[i]` nie geprüft; der Schutz kommt von typisierten Zugriffsprozeduren
um die Tabellen, und die Tabellen des Compilers hatten sie bereits. Schluss
für die Forschungsfrage: Ein nominaler Indextyp zahlt sich dort aus, wo
Indizes über Zugriffsprozeduren und Union-Payloads Modulgrenzen überqueren,
nicht innerhalb eines Moduls, dessen Indizes in gemeinsamen wortgroßen Feldern
leben; die Kosten sind ein `as` an jedem berechneten Index. Die beiden
Match-Formen entfernten wie beabsichtigt die leeren Arme von `scp_feed` und
den Wächter von `scp_pump`. Offen: Arrays mit Indextyp (`[T; N] by
BlobIndex`), falls sich die Kosten lohnen sollen, Arenen und der
Secret-Zeigerparameter aus M8.

## M11 – Sicheres Ausführen: der Checker als Sandbox

Ein mit `run` gestartetes Programm läuft auf einem eigenen Stack im Laufpuffer
mit einem gesicherten Rückkehrkontext (ADR 0016): Eine Exception, deren
fehlerhafte Adresse im Puffer liegt, oder ein Timer-Tick nach dem Limit von
10 s, der das Programm in seinem eigenen Code antrifft, läuft zur Shell
zurück, die `fault: #PF at 0x... (address 0x...)` oder `timeout after 10 s`
meldet. `run` prüft im eingeschränkten Modus beider Compiler – kein `trust`,
kein `port@`/`mmio@`/`phys@`, kein `asm proc`, kein `handler`, kein
`cpu`-Intrinsic außer `pause`, kein Literal als Zeiger, kein Zugriff auf die
eingebauten Statics –, während `test` die eigenen Tests des Kernels mit
derselben Wiederherstellung uneingeschränkt ausführt. `sys.write` gibt
Programmen einen Ausgabekanal über den eingebauten Slot `sys_services`; Seite 0
ist nicht abgebildet, sodass Null-Zugriffe einen Fault auslösen. Lektion 15
lehrt Ausgabe und Grenzen.

Erreicht: `scripts/run-safety-test.ps1` zeigt eine Null-Dereferenzierung und
eine Endlosschleife, die in der Shell enden, während der Kernel lebt, die
Einschränkungstexte und `test`, das dasselbe Programm uneingeschränkt ausführt;
alle 34 Kernel-Tests bestehen über `test`, das Image bleibt zwischen den
Compilern byte-identisch. Zwei Sandbox-Lücken, die der Autor des Seeds bei der
Umsetzung der Regeln fand, wurden zu eigenen Regeln (ein Schreiben auf
`sys_services` hätte jede Adresse aufgerufen; Literal-Zeiger in Initialisierern
fälschten Zeiger), also genau die Art von Fund, um die es der Forschungsfrage
geht: Die Fluchtwege sind nominal und aufzählbar, sodass jeder zu schließen
eine Checker-Regel ist. Offen bleibt der Index außerhalb des Bereichs, weil v0
keine Grenzen kennt; Slices oder Fat Pointer sind die Sprachrunde, die ihn
schließen würde. Außerdem offen: Ein Programm, das in einem Kernel-Dienstaufruf
steckt, wird erst beim nächsten Tick abgebrochen, der es in seinem eigenen Code
antrifft.

## M11b – Begrenztes Ausführen

Mit `run` gestartete Programme werden von beiden Compilern im Sandbox-Modus
erzeugt (ADR 0017): Jeder Zugriff über einen Place, `mem.copy` und `mem.set`
wird über die eingebauten Slots `sys_low` und `sys_high` gegen den Laufpuffer
geprüft, und eine Verletzung ruft `sys_trap` auf, das der Kernel auf `run_trap`
zeigen lässt; die Shell meldet `fault: bounds at 0x...`. Ein konstanter Index
hinter dem Ende eines Arrays ist in beiden Modi ein Übersetzungsfehler. Das
Kernel-Image ohne das Flag ist bis auf drei bss-Wörter unverändert; der mit dem
Flag übersetzte Kernel wächst von 461 KB auf 629 KB Text, was die Kosten der
Prüfungen sind.

Erreicht, und eine Korrektur der Behauptung: Verirrte Indizes weit außerhalb des
Puffers enden in der Shell, wie `scripts/run-safety-test.ps1` zeigt. Aber die
Grenz-Slots, der Stack des Programms und sein Code liegen im geprüften Bereich,
sodass ein Programm, das seine eigenen Steuerdaten mit einem Index im Bereich
überschreibt, die Grenze erweitern oder den Kontrollfluss umlenken kann – der
Autor des Seeds fand das beim Testen. Die Sandbox macht `run` daher robust gegen
Fehler, ist aber keine Verteidigung gegen ein feindliches Programm; auf dem
Heimserver ist das hinnehmbar, da jeder, der sich anmelden darf, auch einen
Kernel bauen und installieren darf. Offen: Slots und Code außerhalb des
geprüften Bereichs, Prüfungen von indirekten Aufrufzielen, geschützte
Rücksprungadressen – oder Objektgrenzen über Slices, die das meiste davon
überflüssig machen würden.

## M12 – Speichern und Übertragen

Ein SFTP-Server der Version 3 auf dem Sitzungskanal (ADR 0018), sodass `scp`,
`scp -r` und `sftp` mit ihren Voreinstellungen funktionieren; eine
Verzeichnisansicht über das flache TamFS (Verzeichnisse sind Namenspräfixe,
`mkdir` hält leere im Speicher, Bäume werden als Ganzes umbenannt und
entfernt); die Shell-Befehle `ls <prefix>`, `rm -r <dir>` und
`mv <old> <new>`; ein Write-through-Cache aus 256 Blöcken; Anmeldeschlüssel
aus der `.env` (mehrere) und aus `.ssh/authorized_keys` auf der Platte; das
Passwort als SHA-256 in der `.env` statt einer Konstante im Quelltext, mit
Nullen für die reine Schlüsselanmeldung; und der Zufallspool, der aus `rdrand`
oder Timing-Jitter befüllt und vor jedem Schlüsselaustausch neu befüllt wird.

Erreicht: `scripts/sftp-test.ps1` kopiert Dateien und einen Baum mit dem
Standard-`scp` hinauf und herunter und führt einen `sftp`-Batch aus (mkdir,
put, ls, rename, ls -l, get, rm, rmdir); `scripts/auth-test.ps1` zeigt einen
frischen Schlüssel erst abgewiesen, nach dem Hochladen nach
`.ssh/authorized_keys` akzeptiert und nach dem Entfernen der Datei wieder
abgewiesen; der Container befüllt den Pool unter KVM aus `rdrand`. Der Bau des
Images auf TamXOs dauert mit dem Cache 1,4 s statt 1,8 s, bei einem größeren
Kernel. Offen: Die SFTP-Ausgabe verlässt den Kernel noch in Kanalpaketen von
1 KiB, große Downloads sind daher langsam; mit `mkdir` angelegte Verzeichnisse
sind nicht persistent; symbolische Links und SFTP-Erweiterungen werden nicht
angeboten.

## M13 – Netzwerk-Robustheit

TCP misst seinen Neuübertragungs-Timeout (RFC 6298 in Ticks, Karns Regel,
Backoff), betreibt Reno-Staukontrolle mit Fast Recovery, prüft ein
geschlossenes Fenster mit Fensterproben, hält Daten außer der Reihe in bis zu
acht Bereichen und wiederholt das angekündigte Fenster bei doppelten ACKs
(ADR 0019). Der Shell-Befehl `netloss <n>` verwirft zum Testen TCP-Segmente mit
einer Wahrscheinlichkeit von n Promille, denn QEMUs User-Mode-Netzwerk beendet
das TCP des Gastes selbst und kann nichts verwerfen. SSH-Kanalpakete wachsen
auf 16 KiB, Client-Pakete auf 32 KiB, die TCP-Ringe auf 16 und 64 KiB, die
Verbindungen auf sechzehn. Vier Desktop-Betrachter sehen gleichzeitig zu. Die
Hauptschleife hält erst nach einer Runde ohne Fortschritt an.

Erreicht, mit Zahlen (2 MiB mit `scp`, SFTP-Modus, auf dem Heimserver):

| | Upload | Download |
| --- | --- | --- |
| vor M13, ohne Verlust | 2,5 s | 1,6 s |
| nach M13, ohne Verlust | 2,0 s | 1,4 s |
| 2 % Verlust, vor den Empfänger-Korrekturen | 74 s | 2,1 s |
| 2 % Verlust, nach ihnen | 16 s | 2,1 bis 9 s |

Etwa eine Sekunde jeder Übertragung entfällt auf den Verbindungsaufbau des
Windows-Clients – der Standard-OpenSSH-Server auf demselben Rechner braucht
genauso lange –, die Übertragungen selbst laufen also mit etwa 2 MB/s hinauf
und 5 MB/s herunter. Bei Verlust begrenzte das BSD-abgeleitete TCP von slirp
den Upload, das einen ACK nur dann als doppelt zählt, wenn das Fenster
unverändert ist; das Wiederholen des Fensters und das Behalten von Daten außer
der Reihe senkten einen simulierten verlustbehafteten Upload von 2379 auf 163
Ticks und den echten um den Faktor vier bis fünf. Es bleibt der eigene
Ein-Sekunden-Timeout von slirp nach Verlusten, die es mit drei doppelten ACKs
nicht beheben kann (ein Verlust am Ende eines Schwalls oder Antworten, die
seinen Zähler für doppelte ACKs zurücksetzen). `scripts/net-load-test.ps1`
prüft die Übertragungen mit und ohne Verlust; `scripts/desktop-test.ps1` öffnet
zwei und vier Betrachter und lässt einen fünften abweisen. Der Echo-Dienst
hatte seit M5 Slot-Nummern statt Handles weitergereicht; behoben.

## M14 – Arenen

Arenen mit Lebensdauern (ADR 0020): `arena nodes : [AstNode; 262144] in
compile` deklariert statischen Speicher mit einem Füllzähler, der zur
Lebensdauer `compile` gehört; ein Zeiger hinein hat den Typ
`nodes@AstNode`; `arena.new`, `arena.used` und `arena.reset` nehmen
Elemente, zählen sie und leeren die Lebensdauer. Die Lebensdauer ist ein
Kontext: Nur Prozeduren `in compile` allozieren und berühren die Wurzeln
der Lebensdauer, `any`-Prozeduren dürfen übergebene Arena-Zeiger halten,
`thread`- und `boot`-Prozeduren setzen zurück und können keine halten, und
`irq`-Code erreicht überhaupt keine Lebensdauer. Wenn ein Reset läuft, ist
keine Prozedur aktiv, die einen Zeiger in die Lebensdauer hält, und der
Reset leert jede Static, die einen behalten könnte. Beide Compiler setzen
das gleich um, Lektion 16 des Kurses lehrt es.

Die Forschungsfrage war, ob ein nominales Lebensdauer-Label billig bleibt,
wenn der Checker Zeiger zurückweisen muss, die in eine Static oder einen
Interrupt-Handler entkommen. Die eigenen Tabellen des Compilers haben sie
beantwortet:

| | vorher | nachher |
| --- | --- | --- |
| Compiler-Tabellen, die Arenen sind | – | 35 |
| Prozeduren `in compile` (Tests) | 0 | 444 (76) |
| Prozeduren `in thread` (Tests) | 0 | 20 (119) |
| Trust-Casts | 75 | 75 |
| an `@T`-Parameter übergebene Arena-Zeiger | – | 30 |
| Image | 574976 Byte | 575488 Byte |
| Hosttest-Schleife auf dem Entwicklerrechner | 2,70 s | 1,99 s |
| `build tamxos.toml` auf TamXOs | 1,4 s | 1,4 s |

Für den Checker lautet die Antwort ja: eine Space-Art, eine Kontext-Art und
eine Handvoll Regeln kosten rund 370 Zeilen im Checker des Seeds und 780
Zeilen im Port, und der erzeugte Code gewinnt nur die Bump-Allokation und
den Reset, keine Prüfungen zur Laufzeit. Allozieren über Arenen kostet
nichts Messbares; die Testschleife wurde schneller, weil das Nullen von
Elementschleifen zu `rep stosb` wanderte. Die Labels kosten mehr als der
Checker: Die Umstellung löste 459 Zurückweisungen aus, alle als Folge der
Labels (156 Arena-Zugriffe außerhalb von `compile`, 288 Aufrufe nach
`compile` aus `any`, 15 Aufrufe nach `thread`), und keine davon zeigte auf
eine echte Flucht – der Compiler hatte seine Zeiger von Hand diszipliniert
gehalten. In den Tests fing die Regel ein hängendes Muster: eine
`boot`-Prozedur, die einen Knotenzeiger über einen Reset hinweg hielt. Das
`thread`-Label breitete sich in den SSH- und Desktop-Code aus, der zur Shell
führt. Was die Regeln nicht ausdrücken können: Lebensdauern verschachteln
sich nicht, daher bleiben Tabellen, die pro Datei, pro Assemblierung, pro
Prozedur oder pro Zeile geleert werden, einfache Arrays; erst schreiben und
später übernehmen (die Blob-Tabelle); und die Reihenfolge „erst Reset, dann
die reservierten Plätze neu nehmen“, die nur die Tests fangen. Die 30
Übergaben an allgemeine Byte-Routinen bleiben ungeprüft wie die
`frame@`-Übergaben.

## M15 – Der Keim als Archiv

Der Container baut ohne Rust (ADR 0021). Die SSH-Schlüssel haben das Image
verlassen: Die `.env` erreicht den Container als Compose-Secret und den
Gast als Firmware-Konfigurationsdatei `opt/tamxos/keys` von QEMU, die der
Kernel beim Booten über die Ports 0x510 und 0x511 liest
(`kernel/arch/x86/fwcfg.tmxl`, `kernel/keys.tmxl`); ohne sie zieht der Kernel einen
zufälligen Host-Schlüssel. Das Image ist daher für jede Installation
dasselbe und kann veröffentlicht werden. Der Docker-Build kopiert ein
Bootstrap-Image, das der Seed gebaut hat (`scripts/bootstrap.ps1`;
`-Publish` veröffentlicht es als `bootstrap-<date>-<commit>`, das
`scripts/deploy.ps1` standardmäßig herunterlädt, und `-Bootstrap <file>`
nimmt ein lokales). Das Deploy startet das Bootstrap, lädt die Quellen hoch,
lässt TamXOs seinen eigenen Kernel bauen und installieren und startet den
Container neu, sodass der laufende Kernel immer der ist, den TamXOs gebaut
hat. Der Seed bleibt im Repository als Referenz – `scripts/selfhost-test.ps1`
vergleicht jedes selbst gebaute Image Byte für Byte mit dem des Seeds – und
als Zeugnis, wie die Sprache gebootstrappt wurde. Ein neues Bootstrap ist
nur nötig, wenn die Quellen ein Sprachmerkmal nutzen, das der installierte
Compiler noch nicht kennt.

Erreicht: Aus einem Boot-Bereich ohne selbst gebauten Kernel installiert
das Deploy das Bootstrap (583680 Byte), TamXOs baut aus den hochgeladenen
Quellen dasselbe Image, installiert es und bootet es. Kein Schlüssel steckt
im Image, in seiner Historie oder in der Umgebung des Containers, und die
ganze Suite besteht gegen den selbst gebauten Kernel.

## M16 – Nutzer und Login

Nutzer stehen in `/etc/users` mit Rolle, Home und einem PBKDF2-Passwort
(40000 Runden, etwa 0,24 s pro Prüfung auf dem Heimserver); SSH-Logins
nennen einen Nutzer und verwenden dessen Schlüssel; jede Sitzung handelt
mit den Rechten ihres Nutzers, die TamFS 2 selbst durchsetzt (ADR 0023).
TamFS 2 hat echte Verzeichnisse, eine Inode-Tabelle, die als Datei wächst,
Extents für Dateien bis 64 GiB sowie Besitzer und Rechte pro Datei; eine
flache TamFS-1-Platte wird beim Einhängen an Ort und Stelle umgestellt. Der
Host-Schlüssel liegt in `/etc/ssh/host_key`, wenn fw_cfg keinen liefert.
Browser und nativer Viewer verlangen einen Login und beweisen den
Passwort-Hash mit einem HMAC über eine Challenge, sodass das Passwort nie
übers Netz geht; der erste angemeldete Nutzer besitzt den Desktop. Neue
Shell-Befehle: `whoami`, `users`, `useradd`, `userdel`, `passwd`, `chmod`,
`chown`, `mkdir`, `rmdir`, `cd`, `pwd` und `ls -l`; `install`, `netloss`,
`test` und die Nutzerbefehle sind Admins vorbehalten. Ein zweiter
Container, `tamxos-next`, führt neue Runden aus, bevor `tamxos` sie
bekommt. Stage 2 kopiert den Kernel jetzt blockweise oberhalb von 1 MiB,
weil der M16-Kernel (1299 Sektoren) die 568 KiB unterhalb von 640 KiB
überschritten hat.

Erreicht: Auf `tamxos-next` hat der laufende M15-Kernel den M16-Kernel aus
den hochgeladenen Quellen gebaut, und dessen erster Start hat die
64-MiB-Platte umgestellt (132 Dateien, 11 Verzeichnisse). Die ganze Suite
besteht dort, mit dem neuen `scripts/users-test.ps1` (ein Nutzer mit
eigenem Schlüssel und Passwort, seine Rechte, `passwd` ohne Echo,
Ablehnungen, die nicht verraten, welche Namen existieren) und dem Login in
`desktop-test.ps1` und `native-test.ps1`. Das Image wuchs von 583680 auf
669696 Byte. Unterwegs gefunden: Ein auf TamXOs gebauter Kernel bettete die
Webseite des Kernels ein, der ihn gebaut hatte; die Skripte laden die Seite
deshalb jetzt mit den Quellen hoch. Ein Kernel von vor M16 kennt TamFS 2
nicht und formatiert eine solche Platte; daher wird das Bootstrap-Release
erneuert, bevor `tamxos` M16 bekommt.

## Die Sprache bekommt ihren Namen

Nach M16 verlor die Sprache ihren Platzhalternamen: Aus mylang wurde TamXL,
gesprochen „TamX Language“, mit Quelldateien auf `.tmxl` und dem Compiler
`tamxlc` (ADR 0024). Jede Datei wurde mit `git mv` verschoben; der Seed und
der Compiler auf TamXOs bauen weiterhin Byte für Byte dasselbe Image.

## M16b – Lokaler Bildschirm und Eingabe

Eine Runde vor M17 nimmt den eigenen Bildschirm der Maschine in Gebrauch
(ADR 0025):
- Ein PS/2-Treiber für den i8042-Controller, mit Tastatur und Maus auf IRQ 1
  und IRQ 12. PS/2 wandert von M18 hierher.
- Tastenbelegungen `us` und `de` vom Scancode-Satz 1 nach ASCII, gehalten in
  `/etc/keymap`.
- Eine lokale Konsole, die sich in einer Zeile der Statusleiste anmeldet.
- Eine Desktop-Sitzung, geteilt von den entfernten Betrachtern und der
  lokalen Konsole.
- Ein Terminalfenster, das an seiner Titelleiste verschoben und an einer
  Leiste unter dem Text in der Größe geändert werden kann, von 20×5 bis zu
  dem, was auf den Bildschirm passt.
- Neue Shell-Befehle: `reboot` (ein Reset über das Reset-Steuerregister, den
  8042 oder einen Triple Fault; im Container endet dann QEMU, und Docker
  startet es neu), `keymap` und `logout`. `logout` beendet die
  Desktop-Sitzung für alle; der Browser und der native Viewer erfahren es
  aus einem neuen LOGIN_FAIL-Grund und melden sich nicht von selbst wieder
  an.
- Das VNC-Display von QEMU vertritt den Monitor des PCs, nur auf dem
  Loopback des Servers. Das neue `scripts/console-test.ps1` tippt und
  bewegt die Maus über QMP; `scripts/reboot-test.ps1` prüft den Neustart.

Erreicht: Auf `tamxos-next` hat der laufende Kernel den M16b-Kernel
gebaut, und das Ergebnis stimmte Byte für Byte mit dem des Seeds überein;
das Image wuchs von 669696 auf 696320 Byte. Alle 16 Skripte laufen dort
durch:
- `console-test` meldet sich über die emulierte PS/2-Tastatur von QEMU an,
  tippt einen Befehl, verschiebt das Fenster mit der emulierten Maus und
  ändert seine Größe, dann meldet es sich ab.
- `desktop-test` zieht das Fenster über das Browser-Protokoll.
- `reboot-test` findet den Container nach 6 s mit unversehrten Dateien
  wieder.

## M17 – Verschlüsselung und ein Journal

Die Platte wird sicher für einen echten PC (ADR 0026):
- Ein optionales verschlüsseltes Volume unter den Block-Hooks versiegelt
  jeden 4-KiB-Block mit ChaCha20-Poly1305 (ein neues
  `kernel/crypto/aead.tmxl` nach RFC 8439). Eine Tag-Tabelle mit dem
  aktuellen und dem vorherigen Tag jedes Blocks und ein Header mit dem
  Hauptschlüssel, verpackt über PBKDF2-HMAC-SHA256 mit 160000 Iterationen,
  liegen am Ende des Bereichs. Ein geänderter Block ist ein E/A-Fehler
  (`fs: block N failed authentication`), und ein Absturz zwischen Tag- und
  Blockschreiben liest noch den alten Block.
- Die Wahl fällt, wenn eine leere Platte eingerichtet wird: mit
  `TAMXOS_DISK_PASSPHRASE` in der `.env` oder auf einem echten PC an einer
  Abfrage auf dem lokalen Bildschirm. Eine unverschlüsselte Platte wird
  später mit `encrypt` verschlüsselt, an Ort und Stelle und fortsetzbar.
- Beim Start wird die Platte aus der `.env` über fw_cfg entsperrt oder über
  eine Abfrage, die auf der PS/2-Tastatur getippt wird; `diskpass` ändert
  die Passphrase.
- TamFS 3 fügt ein Metadaten-Journal im Ordered Mode hinzu. Jede Änderung
  ist eine Transaktion aus Deskriptor, Blockabbildern und einem
  Commit-Block mit einem SHA-256. Ein Einhängen wiederholt einen Eintrag,
  der seine Heimatblöcke nicht erreicht hat, und eine TamFS-2-Platte wird
  an Ort und Stelle umgewandelt.
- Nur eine leere Platte wird formatiert; eine unbekannte oder gesperrte
  bleibt unberührt.
- Neue Shell-Befehle für Admins: `disk`, `disk check`, `encrypt` und
  `diskpass`. Das neue `scripts/crypt-test.ps1` verschlüsselt, startet neu,
  schießt den Container während eines Hochladens ab und ändert die
  Passphrase hin und zurück.

Erreicht: Auf `tamxos-next` hat der laufende Kernel den M17-Kernel Byte für
Byte wie der Seed gebaut; das Image wuchs von 696320 auf 814592 Byte. Der
erste Start hat die 64-MiB-Platte auf TamFS 3 mit einem Journal von 256
Blöcken umgestellt. Alle 17 Skripte laufen dort durch; `crypt-test` hat
die Platte über SSH an Ort und Stelle verschlüsselt, der Neustart hat sie
aus der `.env` entsperrt, ein mit `docker kill` abgebrochener Upload von
8 MiB hinterließ ein sauberes `disk check`, und `diskpass` hat die
Passphrase gewechselt und zurückgesetzt. Die wichtigsten Tests liefen
danach noch einmal auf der verschlüsselten Platte. Unterwegs gefunden:
Die SHA-256-Prüfsummen des Journals machten kleine Schreibvorgänge
langsam, deshalb wurde `sha256_block` ausgerollt und dreimal schneller,
und ein `encrypt` über SSH konnte abbrechen, wenn der Client seine
Eingabe schloss.

## M17b – TLS für den Desktop

Der Browser-Desktop bekommt HTTPS und WSS (ADR 0027):
- Nur TLS 1.3, in `kernel/net/tls.tmxl` mit HKDF in
  `kernel/crypto/hkdf.tmxl`: die Chiffre-Suite
  `TLS_CHACHA20_POLY1305_SHA256` und die Gruppe `x25519`. Andere Versionen
  und Angebote bekommen einen Alert.
- ECDSA mit P-256 und SHA-256 (Nonces nach RFC 6979) in
  `kernel/crypto/p256.tmxl`, weil Browser Ed25519-Zertifikate ablehnen, und
  ein selbst signiertes X.509-Zertifikat in `kernel/net/x509.tmxl` (zehn
  Jahre, `subjectAltName`, `keyUsage`, `extKeyUsage` serverAuth).
- Der Schlüssel und das Zertifikat liegen in `/etc/tls/key` und
  `/etc/tls/cert.der` (`kernel/tlskeys.tmxl`) und entstehen beim ersten
  Start. Das Startprotokoll zeigt `tls: new certificate` oder `tls:
  certificate from disk` und den SHA-256-Fingerabdruck zum Vergleich mit dem
  des Browsers.
- `kernel/net/remote.tmxl` lauscht auf Gast-Port 443 mit einem TLS-Kontext je
  Betrachter-Slot (Host-Ports 8444 für `tamxos`, 8445 für `tamxos-next`;
  8443 ist auf dem Heimserver belegt). Einfaches HTTP auf 80 bleibt,
  liefert das Zertifikat als `/tamxos.crt` und verlinkt die Seite auf HTTPS.
- Grenzen: eine Browser-Warnung, bis das Zertifikat importiert ist, keine
  Windows-Schannel-Clients (kein ChaCha20), der native Viewer auf 5900 noch
  unverschlüsselt, keine Session-Wiederaufnahme.
- Das neue `scripts/tls-test.ps1` prüft den Handshake und den Fingerabdruck
  mit `openssl`, die Seite mit `curl`, eine WSS-Anmeldung mit Python auf dem
  Server, abgelehnte AES-only- und TLS-1.2-Angebote und die Seite in Edge
  ohne Oberfläche.

Erreicht: Auf `tamxos-next` hat der laufende Kernel den M17b-Kernel Byte
für Byte wie der Seed gebaut; das Image wuchs von 814592 auf 863744 Byte.
Alle 18 Skripte laufen dort durch, auf der verschlüsselten Platte:
`tls-test` sah OpenSSL TLS 1.3 mit TLS_CHACHA20_POLY1305_SHA256 und
einer ECDSA-Signatur aushandeln, den Fingerabdruck aus dem
Bootprotokoll, eine WSS-Anmeldung mit 773 Kacheln, die abgelehnten
Angebote nur mit AES und mit TLS 1.2 und Edge, das die Seite über HTTPS
lädt; nach einem Neustart kam das Zertifikat unverändert von der Platte.
Unterwegs gefunden: Port 8443 ist auf dem Heimserver belegt, deshalb
nutzt HTTPS 8444 und 8445; die TCP-Tabelle der lauschenden Ports wuchs
für Port 443 von 4 auf 8 Einträge; die Ausgabe von Edge erreicht ein
Skript nur über Start-Process; und `install-test` liest das Protokoll
jetzt ab dem letzten Start des Containers, weil das Bootprotokoll sein
Fenster von 60 Zeilen überschritten hatte.

## M18 – Eine moderne Plattform

TamXOs zieht auf QEMUs q35-Maschine um, noch von SeaBIOS gebootet (ADR 0028):
- `kernel/arch/x86/acpi.tmxl` liest den RSDP, die XSDT oder RSDT, die MADT, die
  FADT, die MCFG und die HPET-Tabelle und prüft jede Prüfsumme; aus der
  DSDT wird nur das Paket `_S5_` gelesen, ohne AML-Interpreter.
- Local APIC und I/O-APIC lösen den 8259-PIC ab; ISA-Leitungen behalten
  über die Overrides der MADT ihre Vektoren 32 + n (IRQ 0 → GSI 2).
- Der APIC-Timer, mit dem HPET kalibriert, tickt mit 100 Hz statt des
  PIT; `pit_ticks()` und seine Verwandten behalten ihre Namen.
- Die PCI-Konfiguration läuft über ECAM aus der MCFG, und die
  Netzwerkkarte unterbricht über MSI-X auf Vektor 48; `net` zählt das als
  `irq`.
- Der Frame-Allokator deckt 64 GiB ab, und die Identitätsabbildung wächst
  mit dem RAM oberhalb von 4 GiB; `tamxos-next` läuft mit 3G, was dort
  1 GiB hinlegt.
- Das neue Admin-Kommando `poweroff` schaltet die Maschine über ACPI aus,
  und `reboot` versucht zuerst das Reset-Register der FADT.
- Jedes Teil fällt zurück, wenn seine Tabelle fehlt (PIC und PIT,
  Kalibrierung mit dem PIT, Port-I/O, Polling, die alte Reset-Kette),
  sodass derselbe Kernel mit `TAMXOS_MACHINE=pc` weiter auf i440fx
  bootet.
- Das neue `scripts/platform-test.ps1` prüft die Zeilen des Startprotokolls, die
  MSI-X-Interrupts, die Timer-Rate und ein `poweroff`, nach dem der
  Container zurückkommt.

Erreicht: Auf `tamxos-next` läuft der Kernel auf q35 mit SeaBIOS. Er liest
die ACPI-Tabellen, betreibt Local APIC und I/O-APIC, tickt mit dem gegen
den HPET kalibrierten APIC-Timer mit 100 Hz, erreicht die
PCI-Konfiguration über ECAM und nimmt die Interrupts der Netzwerkkarte
über MSI-X auf Vektor 48 entgegen. Er nutzt das 1 GiB oberhalb von 4 GiB,
das ihm 3G Speicher geben, schaltet die Maschine mit `poweroff` aus und
setzt sie über ACPI zurück; auf i440fx übernehmen die Rückfallwege.

## M19 – UEFI-Boot

TamXOs bootet über UEFI ebenso wie über das BIOS, von derselben
GPT-Platte (ADR 0029):
- Der eigene Loader `boot/uefi.asm`, von Seed und Port assembliert und
  als EFI-Anwendung `tamxos.efi` im Format PE32+ mit dem Kernel darin
  verpackt, nimmt den Framebuffer aus GOP, den RSDP aus der
  Konfigurationstabelle und die Speicherkarte aus UEFI, beendet die Boot
  Services, kopiert den Kernel nach 1 MiB und übergibt dieselbe BootInfo
  wie Stage 2, jetzt mit `rsdp` und `firmware`. Die Assembler lernten
  `[rel label]`; die Host-Tests des Seeds führen den Maschinencode des
  Loaders gegen eine nachgebildete Firmware aus.
- Die Platte: ein schützender MBR mit Stage 1, die GPT, eine
  BIOS-Boot-Partition mit Stage 2 und dem Kernel, die TamFS-Partition ab
  Sektor 8192 und eine EFI-Systempartition von 36 MiB in FAT32, die
  `EFI/BOOT/BOOTX64.EFI` enthält.
- Eine Platte des alten Layouts wird an Ort und Stelle migriert: Ihr
  TamFS oder verschlüsseltes Volume bleibt, wo es ist, ESP und
  Backup-GPT kommen hinter das alte Ende, und der Container vergrößert
  die Plattendatei passend.
- `kernel/fat.tmxl` und die Pfadschicht `kernel/vfs.tmxl` hängen die ESP
  unter `/boot` ein: `ls`, `cat`, `hexdump`, `write`, `mkdir`, `rmdir`
  und `rm` arbeiten dort, Änderungen für Admins. `install` kopiert das
  `tamxos.efi` neben dem Image nach `/boot/EFI/BOOT/BOOTX64.EFI`, und
  `disk` listet die Partitionen.
- `build` schreibt `tamxos.efi` neben `tamxos.img`, auf TamXOs Byte für
  Byte dasselbe wie im Seed.
- Der Container wählt die Firmware mit `TAMXOS_FIRMWARE` (`bios` oder
  `uefi`, OVMF aus Debian); unter UEFI kommt der Bootstrap-Loader von
  einem schreibgeschützten FAT-Laufwerk, bis TamXOs seinen eigenen
  installiert. Das neue `scripts/uefi-test.ps1` prüft das
  Startprotokoll, die Partitionen, den Loader auf der ESP, eine Datei
  hin und zurück über `/boot` und einen Neustart, der von der Platte
  bootet.

Erreicht: `tamxos-next` wurde an Ort und Stelle migriert – seine Platte
von 64 MiB wuchs auf 204833 Sektoren, das verschlüsselte TamFS in
8192–131071 blieb unberührt, und die ESP in 131072–204799 wurde
formatiert. Es bootet jetzt über OVMF mit dem eigenen Loader aus der ESP
in 1280×800, findet über UEFI einen RSDP der Revision 2 mit einer XSDT
und ECAM bei 0xe0000000. `tamxos` bootet weiter über SeaBIOS.

## M20 – Speicher

TamXOs bedient die Platten eines aktuellen PCs und installiert sich auf
sie (ADR 0030):
- `kernel/ahci.tmxl` bedient SATA-Platten hinter einem AHCI-Controller
  und `kernel/nvme.tmxl` NVMe-Namespaces, beide mit Polling und 5 s
  Zeitlimit, über statische Bounce-Puffer und nur für Platten mit
  512-Byte-Sektoren. Ihre Host-Tests laufen gegen ein Modell des
  Controllers im Speicher.
- `kernel/blkdev.tmxl` führt die virtio-Platte, die NVMe-Namespaces und
  die SATA-Platten als `vd0`, `nvme0` und `sd0` und wählt die
  Root-Platte: die erste, die TamXOs enthält, sonst `vd0`. GPT,
  Verschlüsselung, TamFS und ESP arbeiten auf jeder Root unverändert.
  Eine leere SATA- oder NVMe-Platte wird nie eingerichtet.
- Der neue Befehl `disks` listet die Geräte mit Größe, Modell und
  Zustand, und `disk` nennt die Root-Platte in seiner ersten Zeile.
- Der neue Admin-Befehl `install-disk <dev> [erase]`
  (`kernel/setup.tmxl`) kopiert den Boot-Bereich, die TamFS-Partition –
  eine verschlüsselte als Chiffretext – und die ESP auf eine leere
  Platte, oder mit `erase` auf jede Platte außer der Root, und gibt ihr
  eine eigene GPT mit neuen GUIDs. Er läuft in Schritten von 1 MiB, und
  die Root nimmt währenddessen keine Schreibzugriffe an.
- Mit `TAMXOS_TEST_DISKS=1` hängt der Container eine SATA- und eine
  NVMe-Testplatte von je 256 MiB an, und eine Datei `/data/boot-from`
  lässt einen Start allein von einer davon booten. Das neue
  `scripts/disk-test.ps1` installiert auf beide, bootet von jeder und
  kehrt zur virtio-Platte zurück.

Erreicht: Auf `tamxos-next` brachte `install-disk` TamXOs auf die SATA-
und die NVMe-Testplatte. OVMF bootete den Loader von jeder allein; der
Kernel nahm `sd0` und `nvme0` als Root-Platte, entsperrte das
verschlüsselte Volume, hängte die 201 Dateien und die ESP ein, und SSH
antwortete mit der Markierungsdatei, die vor der Kopie geschrieben
wurde.

Danach wurde die Root-Platte zur Boot-Platte (ADR 0031): Stage 2 und
der UEFI-Loader nennen die Platte, von der sie kamen, über eine
GPT-GUID, und der Kernel nimmt diese TamXOs-Platte, auch wenn eine
andere in seiner Tabelle vorn steht.

## M21 – Netzwerkkarten

TamXOs bedient die Netzwerkchips aktueller PCs (ADR 0032):
- `kernel/net/e1000.tmxl` bedient die Intel 8254x, 82574L/82583V und die
  Onboard-Chips I217, I218 und I219; `kernel/net/igb.tmxl` die
  82575/82576, 82580, I350, I354, I210/I211 und die 2,5-GbE-Chips I225
  und I226; `kernel/net/rtl8169.tmxl` die Realtek RTL8111/8168 und
  RTL8125. Alle drei arbeiten mit Polling und sind gegen Modelle ihrer
  Chips getestet.
- `kernel/net/nic.tmxl` nimmt nach virtio-net die erste Karte, die
  anläuft, und meldet `net: nic <name> mac <adresse> msi|polled`. Die
  Intel- und Realtek-Karten wecken die CPU über MSI, das `pci.tmxl` jetzt
  einrichtet. `net` nennt die Karte und ihren Link.
- `TAMXOS_NIC` wählt die Karte des Containers, und eine Datei
  `/data/nic` tauscht sie für einen Start. Das neue
  `scripts/nic-test.ps1` bootet nacheinander mit QEMUs `e1000`, `e1000e`
  und `igb`.

Erreicht: Auf `tamxos-next` bootete TamXOs mit jeder der drei
nachgebildeten Intel-Karten; SSH, das TCP- und UDP-Echo und ein
`scp`-Hin-und-Zurück von 1 MiB liefen über jede, und der 82574L und der
82576 meldeten sich über MSI. Der nachgebildete 82576 zeigte, dass die
igb-Familie nach dem Reset einen Neustart der Autonegotiation braucht.
Der I219, der I225/I226 und die Realtek-Chips treffen in M23 auf echte
Hardware.

## M22 – USB-Tastatur und -Maus

TamXOs nimmt Eingaben am Gerät über USB wie über PS/2 entgegen (ADR
0033, `docs/kernel/m22-design.md`):
- `kernel/usb/xhci.tmxl` bedient bis zu vier xHCI-Controller: die
  Übergabe vom BIOS, Reset, Befehls- und Ereignisringe, Slots, Control-
  und Interrupt-Transfers und die Root-Ports, geweckt über MSI oder
  MSI-X.
- `kernel/usb/usb.tmxl` meldet Geräte an Root-Ports und hinter USB-2-
  und USB-3-Hubs an, mit dem Transaction Translator für langsame Geräte
  hinter einem High-Speed-Hub, führt eine Tabelle von 32 Geräten und
  behandelt Hot-Plug; `usb` in der Shell listet Controller und Geräte.
- `kernel/usb/hid.tmxl` übersetzt Tastatur-Reports des Boot-Protokolls
  in Scancode-Satz 1 mit Tastenwiederholung, sodass `keymap.tmxl`
  USB-Tasten wie PS/2-Tasten dekodiert, liest Boot-Reports von Mäusen
  und wertet den Report-Deskriptor eines Tablets für seine absolute
  Position aus. `kernel/input.tmxl` führt die Quellen für die Konsole und
  die Entsperr-Abfrage der Platte zusammen.
- `TAMXOS_USB=1` oder eine Datei `/data/usb` hängt QEMUs xHCI mit einer
  Tastatur, einem Tablet und einem Hub mit einer Maus dahinter an und
  schaltet den PS/2-Controller ab; das neue `scripts/usb-test.ps1` nutzt
  das.

Erreicht: Auf `tamxos-next` meldete sich ohne PS/2-Controller ein
Wegwerf-Nutzer mit der USB-Tastatur an der lokalen Konsole an und tippte
einen Befehl, Tablet und die Maus hinter dem Hub zogen das Fenster, und
eine zweite Tastatur wurde beim Einstecken zur Laufzeit erkannt und beim
Abziehen entfernt. QEMUs `qemu-xhci` bietet nur MSI-X, das der Treiber
dann nutzt. Ein Low-Speed-Gerät hinter einem High-Speed-Hub ist nur auf
dem Host getestet, da QEMUs Hub ein Full-Speed-Hub ist.

## M23 – Der Live-Stick

TamXOs startet einen echten PC von einem USB-Stick, ohne dessen Platten
anzufassen (ADR 0034, `docs/kernel/m23-design.md`):
- `kernel/usb/msc.tmxl` bedient USB-Sticks über das Bulk-Only-Transport-
  Protokoll und SCSI auf Bulk-Endpunkten des xHCI-Treibers; ein Stick ist
  die Platte `ub0` und als Boot-Platte das Root.
- `kernel/bootlog.tmxl` hält das Protokoll des Starts, spiegelt es auf den
  Bildschirm, bis der Desktop übernimmt, und schreibt es nach
  `BOOTLOG.TXT` auf die ESP des Sticks.
- Ein Stick ohne `.env` lässt tams Passwort an der lokalen Konsole vor der
  ersten Anmeldung setzen.
- `tamxlc stick` schreibt `build/tamxos-stick.img`, und
  `scripts/write-stick.ps1` bringt es von Windows auf einen Stick. Die
  PCI-Tabelle wächst auf 128 Funktionen.

Erreicht im Container: Auf `tamxos-next` startete OVMF ohne PS/2-Controller
das Image von einem nachgebildeten USB-Stick, TamXOs nahm den Stick als
Root, formatierte sein TamFS, sicherte `BOOTLOG.TXT` und ließ die
USB-Tastatur tams Passwort setzen und sich anmelden.

Erreicht am echten PC: Ein Lenovo ThinkCentre M710t startete den Stick über
UEFI und über sein Legacy-BIOS, das Debian auf seiner eigenen Platte blieb
unberührt. TamXOs bekam über den RTL8168G eine Adresse per DHCP, nahm
SSH-Anmeldungen vom Entwicklerrechner an und zeigte den Desktop auf dem
eigenen Bildschirm des PCs, bedient mit USB-Tastatur und -Maus. Die
Korrekturen, die er verlangte (Empfangsstillstände und ASPM der
Realtek-Karte, Report-Deskriptoren für Mäuse, das Tastaturlayout beim
ersten Start, die Modusliste des BIOS und ein Bootsektor ohne BPB-Bereich
im Code), stehen in `docs/kernel/m23-design.md`.

## Geplante Runden

Jede Runde endet wie bisher mit einem Stand, der auf TamXOs byteidentisch
baut, die Server-Skripte besteht und seine Dokumentation in beiden
Sprachen mitbringt. Sprach- und Systemrunden wechseln sich ab; die
Forschungsbeobachtung jeder Sprachrunde wandert in diese Datei.

### M10 – Sprachpolitur aus den Beobachtungen von M9 (erreicht, siehe oben)

Mehrfach-Fälle in einem Arm (`case A, B then`), die Bindungsform `if u is
Case(x) then ... end` für geradlinigen Code und eigene Indextypen (`type
BlobIndex = u64`: nominale Ganzzahltypen, die sich ohne `as` weder mit
`u64` noch untereinander mischen), angewendet auf die Blob-, Prozedur-,
Static-, Typ- und Knotenindizes des Compilers. Die Forschungsfrage: Wie
viele der Payload-Verwechslungen, die M9 nicht sehen konnte, fängt ein
nominaler Indextyp im Code des Compilers selbst? Kurslektion 14 behandelt
`secret` und Indextypen. Eine Runde, beide Compiler.

### M11 – Sicheres run: der Checker als Sandbox (erreicht, siehe oben)

Ein mit `run` gestartetes Programm darf den Kernel nicht mitreißen. Drei
Teile: Ein Fehler im Programm kehrt mit Name und Adresse der Ausnahme in
die Shell zurück, statt anzuhalten (der Stub sichert einen Rückkehrkontext,
zu dem der Ausnahmehandler zurückspringt), ein Zeitlimit aus dem PIT-Takt
bricht ein durchgehendes Programm ab, und ein eingeschränkter Prüfmodus für
`run`-Programme: kein `trust`, kein `port@`/`mmio@`/`phys@`, kein `asm
proc`, kein `handler`, keine `secret`-Deklassifizierung. In diesem Modus
erreicht ein Programm, das der Checker annimmt, nichts außer seinem eigenen
Speicher – damit ist der Typprüfer die Isolationsgrenze von TamXOs, die
einzige, die es hat. Dieselbe Runde gibt Programmen einen Ausgabekanal (ein
Intrinsic `sys.write`, das über einen vom Stub gefüllten Slot aufruft), so
dass Kursprogramme über SSH ausgeben können.

### M12 – Ablage und Übertragung (erreicht, siehe oben)

Ein SFTP-Subsystem, damit `scp` und `sftp` ohne `-O` funktionieren,
Auflisten nach Präfix (`ls kernel/net/`), `rm -r` und `mv`, ein kleiner
Blockcache für die Lesezugriffe des Compilers, mehr als ein autorisierter
Schlüssel und ein Nur-Schlüssel-Modus sowie eine Entropiequelle (`rdrand`,
wenn die CPU es hat, sonst Timing-Jitter) für den SSH-Zufallspool.

### M13 – Netzwerk-Robustheit (erreicht, siehe oben)

Congestion Control (Slow Start und additive Erhöhung), Zero-Window-Probes
und ein Persist-Timer, ein Retransmission-Timer mit gemessener
Umlaufzeit und mehrere Desktop-Betrachter gleichzeitig. Geprüft mit den
vorhandenen Skripten unter Last (eine große scp-Übertragung mit im Kernel
eingestreutem Paketverlust, da QEMUs User-Mode-Netzwerk das TCP des Gastes
beendet und keine Verwerf-Option bietet).

### M14 – Arenen (erreicht, siehe oben)

Das letzte Label aus ADR 0001: benannte Arenen mit Lebensdauer,
`arena@A`-Zeiger, die ihre Arena nicht überleben dürfen, und das
Zusammenspiel mit Handlern und DMA-Puffern, an dem Cyclones Regionen
schwer wurden. Erst der Entwurf (ADR), dann beide Compiler, dann die
Arenen des Compilers selbst als Anwendungsstellen. Die Forschungsfrage:
Bleibt ein nominales Lebensdauer-Label billig, wenn der Checker einen
Zeiger abweisen muss, der in ein Static oder einen Interrupt-Handler
entkommt?

### M15 – Der Keim als Archiv (erreicht, siehe oben)

Der Container baut ohne Rust: Der Docker-Build nimmt ein als Release
veröffentlichtes Bootstrap-Image, TamXOs baut seinen Kernel aus den
Quellen auf der Platte selbst, und der Keim bleibt im Repository als
Referenz für den Bytevergleich und als Protokoll, wie die Sprache
gebootstrappt wurde.

Die nächsten Runden bringen TamXOs von den virtuellen Geräten in QEMU auf
einen aktuellen PC (erstes Ziel ist ein Desktop mit Intel Core i5 und
SATA-SSD). Alles außer der letzten Runde wird in QEMU entwickelt und
getestet, das einen modernen Rechner nachbilden kann; neue Runden laufen
zuerst in einem zweiten Container, `tamxos-next`, während `tamxos` den
veröffentlichten Stand behält.

### M16 – Nutzer und Login (erreicht, siehe oben)

Ein zweiter Container `tamxos-next` auf dem Heimserver (eigenes Volume,
eigenes Image und die Ports 2223, 8081, 5901 und 7008;
`scripts/deploy.ps1 -Instance next`). Passwörter werden als
PBKDF2-HMAC-SHA256 mit einem Salz pro Nutzer und so vielen Runden
gespeichert, dass ein Login etwa 0,2 s dauert. Eine Nutzerdatenbank auf
der Platte mit den Rollen Admin und Nutzer, Home-Verzeichnissen und einer
`authorized_keys` pro Nutzer; die Shell-Befehle `whoami`, `users`,
`useradd`, `userdel` und `passwd`. TamFS Version 2: echte Verzeichnisse,
eine wachsende Dateitabelle statt 256 fester Plätze, Extents für große
Dateien, Besitzer und Rechte pro Datei, die Shell, scp, SFTP und `run`
beachten, und eine automatische Umstellung bestehender Platten. Der
Host-Schlüssel wird beim ersten Booten erzeugt und auf der Platte
gespeichert; fw_cfg bleibt eine Option für den Container. Der Desktop
verlangt einen Login, ohne das Passwort im Klartext zu senden.

### M16b – Lokaler Bildschirm und Eingabe (erreicht, siehe oben)

Auf Wunsch des Nutzers eingeschoben: `reboot`, ein verschiebbares und in
der Größe änderbares Terminalfenster sowie die PS/2-Tastatur und -Maus mit
lokaler Anmeldung, aus M18 vorgezogen, weil M17 die Platte von der Tastatur
aus entsperrt.

### M17 – Verschlüsselung und ein Journal (erreicht, siehe oben)

TamFS wird im Ruhezustand mit ChaCha20-Poly1305 pro Block verschlüsselt,
der Schlüssel aus einer Passphrase abgeleitet und im Container über das
Secret, auf Hardware über die Tastatur entsperrt. Ein Journal lässt TamFS
einen Stromausfall überstehen. TLS ist in die nächste Runde gewandert, das
Entsperren per SSH zu den Optionen für später.

### M17b – TLS für den Desktop (erreicht, siehe oben)

TLS 1.3 für den Browser-Desktop (HTTPS und WSS) mit einem selbst signierten
Zertifikat aus den vorhandenen Bausteinen, sodass die Bilder und
Tastenanschläge des Desktops das Netz nicht mehr im Klartext überqueren.

### M18 – Eine moderne Plattform (erreicht, siehe oben)

Der QEMU-Maschinentyp q35, noch von SeaBIOS gebootet: die ACPI-Tabellen
(RSDP, XSDT, MADT, FADT, MCFG, HPET), Local APIC und I/O-APIC statt des
8259-PIC, HPET- oder APIC-Timer statt des PIT, PCIe-Konfiguration über
ECAM, MSI-X-Interrupts, Speicher oberhalb von 4 GiB, Ausschalten und
Neustart über ACPI. PS/2-Tastatur und -Maus kamen früher, in M16b.

### M19 – UEFI-Boot (erreicht, siehe oben)

Ein eigener UEFI-Lader im Format PE32+, den Seed und Port schreiben; eine
GPT-Platte mit einer kleinen EFI-Systempartition in FAT32, die nur
`EFI/BOOT/BOOTX64.EFI` enthält, einer BIOS-Boot-Partition für Stage 2 und
den Kernel und einer TamFS-Partition; der Bildschirmspeicher aus GOP und
die UEFI-Speicherkarte. QEMU bootet es mit der Firmware OVMF (ADR 0022);
`tamxos-next` wechselte auf OVMF, während `tamxos` weiter über das BIOS
bootet. Eine Pfadschicht (TamFS unter `/`, FAT32 unter `/boot`) lässt
`install` in die EFI-Partition schreiben.

### M20 – Speicher (erreicht, siehe oben)

Treiber für AHCI (SATA) und NVMe, GPT-Partitionen und `install` auf eine
echte Platte: Lader, Kernel und TamFS. virtio-blk bleibt für den
Container.

### M21 – Netzwerkkarten (erreicht, siehe oben)

Intel e1000, e1000e und igb (von QEMU nachgebildet), Intel I219 (der
Onboard-Chip vieler Intel-Desktops), I225 und I226 sowie Realtek
RTL8111, 8168 und 8125. Die letzten kann QEMU nicht nachbilden; sie
werden auf dem Ziel-PC getestet.

### M22 – USB-Tastatur und -Maus (erreicht, siehe oben)

Ein Treiber für den xHCI-Host-Controller, Hubs sowie HID-Tastaturen und
-Mäuse, sodass der Desktop auf dem eigenen Bildschirm des PCs läuft und
mit dessen Tastatur und Maus bedient wird. QEMU bildet alles nach
(`qemu-xhci`, `usb-kbd`, `usb-tablet`).

### M23 – Der echte PC (erreicht, siehe oben)

Ein Image für einen USB-Stick, der Start des Ziel-PCs mit ausgeschaltetem
Secure Boot, das Boot-Log auf dem Bildschirm und in einer Datei, da eine
serielle Konsole fehlt, und die Korrekturen, die echte Hardware verlangt.
Auf eine interne Platte wird TamXOs nur auf ausdrücklichen Wunsch
installiert, weil das das System darauf ersetzt.

### M24 – Neben Debian (erreicht, auch auf dem Lenovo)

TamXOs zieht vom Live-Stick auf die interne Platte eines PCs, der Debian
von einer MBR-Platte über das BIOS startet, und startet ohne Stick aus
Debians GRUB-Menü (ADR 0035, `docs/kernel/m24-design.md`). Drei Runden:
M24a listet die Platten (`parts`), lernt MBR-Partitionen und legt in
einer freien Lücke eine TamXOs-Partition mit eigenem Bootbereich an, die
GRUB nachlädt; M24b schafft die Lücke, indem TamXOs selbst Debians
ext4-Partition verkleinert, mit einem vorausschreibenden Undo-Log auf
dem Stick, getestet an echten ext4-Images mit `e2fsck` vor dem Lenovo;
M24c macht dasselbe für UEFI-PCs mit GPT-Platten, mit dem Loader auf der
geteilten ESP und einem Boot-Eintrag der Firmware.

M24a im Container erreicht: Auf `tamxos-next` installierte sich TamXOs,
vom Stick-Image gestartet, in die Lücke einer Testplatte, die wie die des
Lenovo gebaut ist (MBR, GRUB, ext4-Root, Swap); danach starteten SeaBIOS
und GRUB es von dieser Partition und Debians Kernel aus dem anderen
Eintrag, wobei Sektor 0 außerhalb des neuen Eintrags, GRUBs Sektoren, der
ext4-Root und der Swap Byte für Byte unverändert blieben und `e2fsck`
sauber war.

M24b im Container erreicht: Auf einer 4-GiB-Testplatte, deren ext4 bis
zum Swap reicht, mit Dateien, deren Inodes und Blöcke hinter 2 GiB
liegen, prüfte `ext4 info` jede Prüfsumme und jeden Besitzer, ein nach
drei Stapeln angehaltenes Verkleinern wurde beim nächsten Start genannt
und mit `shrink undo` zurückgenommen, und `shrink sd0p1 2048M` schuf eine
Lücke von 1791 MiB; nach jedem Schritt war `e2fsck -fn` sauber und jede
Datei stimmte mit ihrer Prüfsumme. `install-part` füllte die Lücke, und
GRUB startete aus dem verkleinerten ext4 TamXOs und Debians Kernel.

M24c im Container erreicht: Unter OVMF, auf einer 4-GiB-GPT-Testplatte
mit einer FAT32-ESP mit GRUB für UEFI, einem ext4-Root und Swap,
verkleinerte der Stick den Root auf 2 GiB, mit sauberem `e2fsck` und
jeder Datei unverändert, und `install-part` legte TamFS in die Lücke,
den Loader nach `\EFI\TamXOs` auf die ESP und einen Firmware-Eintrag
„TamXOs“ ans Ende von `BootOrder`, mit beiden GPT-Kopien intakt und dem
Rest der ESP, Sektor 0 und dem Swap unverändert. `BootNext` startete
TamXOs dann ohne Stick von der geteilten ESP, und GRUBs Einträge
starteten TamXOs und Debians Kernel. Auf dem Lenovo, der über das BIOS
startet, sind M24a und M24b der Weg; M24c wartet auf einen UEFI-PC mit
Linux.

M24 auf dem Lenovo erreicht: Der Live-Stick prüfte Debians ext4,
verkleinerte es von 228 auf 100 GiB, `install-part` legte eine
TamXOs-Partition von 32 GiB in die Lücke, und Debians GRUB startet TamXOs
nun von dort, während Debian wie zuvor startet. Sein RTL8168G zeigte
dann, warum er seit M23 die ersten Frames verlor und den Empfang
einstellte: Er wurde eingerichtet, bevor seine Verbindung stand; der
Treiber richtet ihn jetzt noch einmal ein, sobald sie steht, und DHCP,
der Selbsttest und ein Hin und Zurück von 8 MiB bestehen auf Anhieb.

### M25 – Linux-Partitionen lesen (im Container erreicht)

`mount <partition>` zeigt eine ext2-, ext3- oder ext4-Partition
schreibgeschützt unter `/mnt` für Admins, so dass `ls`, `cat` und
`hexdump` Debians Dateien lesen, ohne Debian zu starten (ADR 0036,
`docs/kernel/m25-design.md`). Der Leser in `kernel/mnt.tmxl` folgt
Extent-Bäumen und den Blocklisten von ext2 und ext3, durchläuft
Verzeichnisse samt indizierten, prüft die Prüfsumme jedes Inodes und
schreibt nichts.

Im Container erreicht: Auf `tamxos-next` hängte das laufende TamXOs die
ext4-Root der Debian-Testplatte ein; `cat` zeigte dieselbe
`/etc/os-release` wie `debugfs`, `ls` die 400 Einträge eines
indizierten Verzeichnisses, Größen und einen symbolischen Link,
Schreibversuche wurden abgelehnt, und `e2fsck` fand das Dateisystem
weiter sauber.

### M25b – Mounts unter /mnt und cp (im Container erreicht)

Bis zu vier Partitionen erscheinen unter `/mnt/<name>`: ext2, ext3 und
ext4 schreibgeschützt, FAT32 zum Lesen und Schreiben (ADR 0037,
`docs/kernel/m25b-design.md`). `mount` listet die Partitionen und fragt,
welche eingehängt werden soll, unter welchem Namen und ob bei jedem
Start; `/etc/mounts` findet behaltene über UUID oder Seriennummer
wieder, auch auf einem später eingesteckten USB-Stick. `cp` kopiert
Dateien zwischen TamFS, `/boot` und `/mnt` als schrittweiser Auftrag.

Im Container erreicht: Auf `tamxos-next` hängte das laufende TamXOs das
ext4 der Debian-Testplatte und einen mit `mkfs.vfat` gemachten
FAT32-Stick ein, kopierte Debians 12 MB große Kernel-Kopie auf den Stick
und Dateien zurück nach TamFS, hängte den Stick nach einem Neustart und
über den Dialog wieder ein, und `e2fsck` und `fsck.fat` fanden beide
sauber, mit der Prüfsumme der Kopie gleich der von Debians Datei.

### M25c – ext4 schreiben (im Container und auf dem Lenovo erreicht)

`write`, `mkdir`, `rmdir`, `rm` und `cp` wirken auf ext4-Mounts (ADR
0038, `docs/kernel/m25c-design.md`). Jede Änderung ist eine Transaktion
über das eigene jbd2-Journal des Dateisystems mit Prüfsummen v3, so dass
ein Stromausfall den alten oder den neuen Stand hinterlässt, und Linux,
`e2fsck` oder TamXOs spielt sie ein. Neue Dateien bekommen Besitzer und
Gruppe ihres Verzeichnisses; indizierte Verzeichnisse behalten ihren
Index und teilen volle Blätter. Ein Dateisystem, das Linux eingehängt
oder im Ruhezustand hat oder nicht sauber heruntergefahren hat, bleibt
schreibgeschützt, und `mount` sagt warum.

Im Container erreicht: Auf `tamxos-next` beschrieb das laufende TamXOs
die Debian-Testplatte – ein Verzeichnis, Dateien, eine Kopie von 12 MB,
eine ersetzte Datei, 300 Einträge in einem indizierten Verzeichnis mit
400, Entfernen – und hielt eine Änderung nach ihrem Commit an;
`e2fsck -E journal_only` spielte sie auf einer Kopie ein wie Linux und
fand die Kopie sauber, TamXOs spielte sie beim nächsten Einhängen ein,
und `e2fsck -fn` fand die Platte sauber, die neuen Dateien im Besitz wie
`/home/user`. Der Host-Test schneidet eine Änderung nach jedem ihrer
Schreibzugriffe ab und prüft nach jedem Einspielen das ganze
Dateisystem.

Auf dem Lenovo erreicht: TamXOs hängte Debians Root als `/mnt/lnux` zum
Lesen und Schreiben ein und schrieb eine Testdatei in das
Home-Verzeichnis des Nutzers.

### M25d – Verlauf, Vervollständigung und cd in der Shell (im Container erreicht)

Die Pfeiltasten hoch und runter blättern durch die letzten 16
Befehlszeilen einer Sitzung, Tab vervollständigt Befehle und Pfade auf
TamFS, unter `/boot` und unter `/mnt` und listet die Möglichkeiten beim
zweiten Drücken, und `cd` wechselt nach `/boot` und in die Mounts, wo
`ls` das Arbeitsverzeichnis listet (`docs/guide/shell.md`). Der
selbst gehostete Compiler bekam Platz für doppelt so viele Knoten im
Syntaxbaum.

Im Container erreicht: Auf `tamxos-next` holte eine SSH-Sitzung frühere
Zeilen mit der Pfeiltaste zurück, vervollständigte `vers` und `/bo`,
listete die Befehle, die mit `u` beginnen, und listete `/boot` und
`/boot/EFI` nach `cd`.

### M26 – NTFS lesen (im Container erreicht)

Eine Windows-Partition wird schreibgeschützt unter `/mnt/<name>`
eingehängt (ADR 0039, `docs/kernel/m26-design.md`): `kernel/ntfs.tmxl`
liest die MFT mit ihren Fixups, Runs, Löchern, Attributlisten und
Verzeichnis-B-Bäumen, zeigt Namen mit Umlauten und vergleicht sie ohne
Groß- und Kleinschreibung, zeigt symbolische Links und Junctions und
lehnt komprimierte, verschlüsselte und CompactOS-Dateien ab. `mount`
warnt, wenn Windows im Ruhezustand ist oder mit Schnellstart beendet
wurde.

Im Container erreicht: Auf `tamxos-next` hängte das laufende TamXOs eine
mit ntfs-3g gemachte NTFS-Platte mit dem Label aus `$Volume` ein,
bemerkte ihr Windows im Ruhezustand, listete 500 Einträge, las einen
Namen in anderer Schreibung und einen mit Umlauten, kopierte eine Datei
von 12 MB nach TamFS mit der Prüfsumme von `ntfscat`, lehnte Änderungen
ab und ließ das Volume unverändert.

### M26b – Zeile bearbeiten, mv und cp -r (im Container erreicht)

Die Pfeiltasten links und rechts, Pos1, Ende, Entf und Strg-A, E, K und
U bearbeiten die Befehlszeile am Cursor, wofür das Terminal des Desktops
lernte, den Cursor zu bewegen und eine Zeile zu leeren. `mv` benennt um
und verschiebt unter `/boot` und auf FAT32- und ext4-Mounts (auf ext4 in
einer Transaktion, `..` und Links eines Verzeichnisses folgen), und `cp
-r` kopiert ganze Verzeichnisse zwischen TamFS, `/boot` und `/mnt` als
schrittweiser Auftrag (`docs/guide/shell.md`).

Im Container erreicht: Auf `tamxos-next` benannte `mv` Dateien und ein
Verzeichnis auf der Debian-Testplatte um und verschob sie, `cp -r`
kopierte ihr indiziertes Verzeichnis mit 699 Einträgen nach TamFS und
einen Baum auf den FAT32-Stick und von dort auf ext4, und `e2fsck -fn`
fand die Platte sauber.

### M26c – Lange FAT-Namen und Version 0.1.0 (im Container erreicht)

FAT32 unter `/boot` und auf Mounts liest und schreibt lange Namen, wie
Windows sie hält: bis zu 255 Zeichen mit Umlauten, gefunden über den
langen Namen oder den 8.3-Alias ohne Groß- und Kleinschreibung,
geschrieben mit langen Einträgen vor einem eindeutigen Alias wie
`LONGNA~1.TXT`; ein 8.3-Name in Kleinbuchstaben bleibt ein Eintrag mit
den Groß/Klein-Flags von Windows. `mv` und `cp -r` behalten lange Namen.
TamXOs meldet jetzt die Version 0.1.0; die mittlere Stelle steigt mit
neuen Funktionen, die letzte mit Fehlerkorrekturen.

Im Container erreicht: Auf `tamxos-next` eine Datei mit langem Namen auf
dem FAT32-Stick, und `fsck.fat` fand den Stick sauber.

### M26d – exFAT, Version 0.2.0 (im Container erreicht)

exFAT-Partitionen, die meisten USB-Sticks und SD-Karten, werden unter
`/mnt/<name>` zum Lesen und Schreiben eingehängt (ADR 0040,
`docs/kernel/m26d-design.md`): die Belegungs-Bitmap, Läufe und Ketten,
Eintragsmengen mit Prüfsummen und Namens-Hashes über die
Großschreibtabelle, das Dirty-Flag um jede Änderung; `ls`, `cat`, `cp`,
`cp -r`, `write`, `mkdir`, `rmdir`, `rm` und `mv` wirken dort.

Im Container erreicht: Auf `tamxos-next` hängte das laufende TamXOs einen
von Linux angelegten Stick ein, kopierte eine Datei von 12 MB nach TamFS
mit der Prüfsumme, die Linux liest, schrieb, verschob und entfernte
Dateien, kopierte einen Baum von 300 Bildern in beide Richtungen, und
`fsck.exfat` und Linux fanden den Stick sauber mit dem, was TamXOs
geschrieben hatte.

### M26e – Anführungszeichen in der Shell, Version 0.3.0 (im Container erreicht)

Doppelte Anführungszeichen halten einen Pfad mit Leerzeichen zusammen,
wie ihn Namen auf Windows-Sticks und -Partitionen brauchen, und Tab setzt
einen solchen Namen von selbst in Anführungszeichen
(`docs/guide/shell.md`).

Im Container erreicht: Auf `tamxos-next` legte eine SSH-Sitzung
`"/boot/Eigene Bilder/Foto vom See.txt"` an, beschrieb, vervollständigte,
listete und entfernte es.

### M26f – Komprimiertes NTFS und CompactOS, Version 0.4.0 (im Container erreicht)

Dateien, die NTFS komprimiert (LZNT1), und Dateien, die CompactOS mit
XPRESS oder LZX gepackt hat, lesen sich unter `/mnt` wie alle anderen
(ADR 0041, `docs/kernel/m26f-design.md`); `kernel/ntfs_lz.tmxl` hält die
drei Dekoder.

Im Container erreicht: Auf `tamxos-next` kopierte das laufende TamXOs
eine komprimierte Datei von 6 MB und zwei CompactOS-Dateien in LZX und
XPRESS von einer NTFS-Platte, die ntfs-3g und wimlib angelegt hatten,
nach TamFS, jede mit der Prüfsumme ihres Originals, und führte alle 95
Host-Tests auf sich selbst aus.

### M27 – NTFS schreiben, Version 0.6.0 (im Container erreicht)

Eine NTFS-Partition, die Windows sauber hinterlassen hat, wird zum
Lesen und Schreiben eingehängt (ADR 0042, `docs/kernel/m27-design.md`):
`kernel/ntfsw.tmxl` legt Verzeichnisse an und entfernt sie, schreibt,
ersetzt, benennt und verschiebt Dateien, vergrößert die MFT und schreibt
den Index jedes Verzeichnisses, das es ändert, neu. Ein Windows im
Ruhezustand, der Schnellstart oder ein unsauberes Herunterfahren halten
die Partition schreibgeschützt.

Im Container erreicht: Auf `tamxos-next` schrieb das laufende TamXOs auf
eine NTFS-Platte von ntfs-3g, kopierte eine Datei von 12 MB und 500
Dateien in beide Richtungen, verschob, benannte und löschte Dateien, und
ntfs-3g las jede Datei mit ihrer Prüfsumme und `ntfsfix` fand das Volume
sauber. Gegen Windows selbst (`scripts/chkdsk-test.ps1`): Auf einer VHD,
die Windows formatiert und gefüllt hatte, mit einem komprimierten
Ordner, CompactOS-Dateien in LZX und XPRESS und 1000 kleinen Dateien,
las TamXOs jede Datei mit ihrer Prüfsumme, kopierte, verschob, benannte
und löschte dann; `chkdsk` fand keine Probleme, und Windows las alles,
was TamXOs geschrieben hatte.

### M28 – Ein Host-Werkzeug für TamFS (auf dem Entwicklerrechner erreicht)

`tools/tamfs`, in Rust nur mit der Standardbibliothek, liest eine
TamXOs-Platte auf einem anderen Rechner: die TamFS-Partition einer
GPT-Platte oder eines Abbilds, das verschlüsselte Volume mit seiner
Passphrase, den neuesten Journal-Eintrag im Speicher, `info`, `ls`,
`cat`, `get` und `check` (ADR 0043, `docs/guide/host-tool.md`).

Auf dem Entwicklerrechner erreicht: Das Werkzeug las die verschlüsselte
Platte von `tamxos-next`, fand sie sauber und kopierte einen Baum von 104
Dateien heraus, den scp dort abgelegt hatte, jede mit ihrer Prüfsumme.

### M29 – Härtung, Version 0.5.0 (im Container erreicht)

Daten können nicht mehr als Code laufen, und der Code des Kernels kann
nicht mehr beschrieben werden (NX und `CR0.WP`); eine Durchsicht jedes
Netzwerk-Parsers fand keinen Zugriff außerhalb der Grenzen und schloss
die Wege, einen Verbindungsplatz zu belegen oder den Server umsonst
arbeiten zu lassen; Fuzz-Tests verändern die Eingaben des IP-Stacks,
des Desktops, von TLS, SSH, scp und SFTP (ADR 0044,
`docs/kernel/m29-design.md`).

Im Container erreicht: Auf `tamxos-next` bestand der Selbsttest `nx`
unter UEFI, `run` und `test` liefen weiter im Run-Bereich mit ihrer
Fehlerbehandlung, `bootnext` erreichte die UEFI-Runtime-Dienste, die
Tests für SSH, SFTP, scp, Desktop, Echo und Paketverlust bestanden, und
alle 98 Host-Tests, darunter die drei Fuzz-Tests, bestanden auf TamXOs
selbst.

### M30 – NTFS verkleinern, Version 0.7.0 (im Container erreicht)

`shrink` nimmt ein Windows-Volume wie Debians ext4 (ADR 0045,
`docs/kernel/m30-design.md`): `kernel/ntfs_shrink.tmxl` prüft, dass
jeder Cluster einen Besitzer hat und `$Bitmap` dem zustimmt, kopiert,
was hinter dem neuen Ende liegt, in freie Cluster darunter, schreibt die
Run-Listen, `$Bitmap`, `$BadClus` und die Bootsektoren durch das
Undo-Log von M24 neu, prüft das Ergebnis und kürzt die Partition;
`ntfs info` führt die Prüfung allein aus und nennt die kleinste Größe.
Ein Volume im Ruhezustand, ein dirty markiertes oder eines mit
BitLocker wird abgelehnt.

Im Container erreicht: Auf `tamxos-next` verkleinerte der Stick eine
NTFS-Platte von ntfs-3g von 255 auf 120 MiB, Dateien hinter dem neuen
Ende in Stücken in die Löcher verschoben, machte ein nach zwei Stapeln
angehaltenes Verkleinern rückgängig, und `ntfsfix`, `ntfsresize` und
ntfs-3g fanden das Volume gesund mit jeder Datei unversehrt. Gegen
Windows selbst (`scripts/chkdsk-shrink-test.ps1`): Eine VHD, die
Windows formatiert und gefüllt hatte, wurde vom Stick verkleinert, und
Windows sah die kleinere Partition, `chkdsk` fand keine Probleme, und
jede Datei las sich mit ihrer Prüfsumme.

### Wie es weitergeht

[roadmap2.md](roadmap2.md) hält die nächsten Meilensteine: den Desktop
mit Fenstern, einen Startbildschirm und ein Logo, Programme als
Prozesse, einen Dateimanager, einen Editor und die weiteren Kerne. Die
Optionen dieser Roadmap – Grenzprüfungen in der Sprache, das Entsperren
der verschlüsselten Platte per SSH, FUSE auf dem Host-Werkzeug – stehen
dort unter den Optionen danach.
