*Deutsche Fassung von [docs/roadmap4.md](../roadmap4.md); das englische Original ist maßgeblich.*

# Roadmap 4 – Ressourcen ohne feste Grenzen

[roadmap3.md](roadmap3.md) endet mit Version 0.22.1. TamXOs läuft auf
einem echten PC, nutzt ihn aber über feste Zahlen aus frühen Runden:
acht Programmbereiche zu 6 MiB in einem reservierten Bereich von
224 MiB, acht Programme, acht Kerne, eine Frame-Bitmap für 64 GiB,
32 Einträge der Speicherkarte der Firmware, ein Thread pro Programm und
jeder Dienst auf dem ersten Kern.

Diese Roadmap ersetzt diese Zahlen durch eine Ressourcenverwaltung, die
beim Start aus der Hardware entsteht. Derselbe Kernel soll auf einem
Kern mit 2 GB und auf Hunderten Kernen mit einem Terabyte laufen und
behält immer eine Reserve für sich. Weil TamXOs seinen Kernel, seine
Compiler und seine Programme selbst besitzt, kann es Entwürfe wählen,
die andere Systeme nicht mehr ändern können, ohne ihre Programme zu
brechen:

- **Kein Overcommit, kein OOM-Killer.** Speicher wird beim Anfordern
  verbucht; eine Anforderung bekommt echten Speicher oder eine genaue
  Absage, nie ein späteres Beenden.
- **Eine Reserve, die lernt.** Der Kernel misst seinen eigenen
  Spitzenverbrauch, behält ihn über Neustarts und hält mehr als das
  zurück.
- **Fragen vor der Arbeit.** Ein Programm reserviert, was eine Aufgabe
  braucht, bevor es sie beginnt; was zugesagt ist, bleibt zugesagt.
- **Der Prüfer übernimmt die schweren Teile.** Eine Absage, die ein
  Programm nicht behandelt, ein Wettlauf um geteilte Daten und ein
  Kreis zwischen Kernel-Bereichen sind Compilerfehler.
- **Bereiche statt Sperren.** Der Kernel wird in Teile zerlegt, die
  jeweils auf einem Kern zur Zeit laufen, statt Sperren nachzurüsten.

Die Regeln bleiben: Jeder Meilenstein endet mit einem Stand, der auf
`tamxos-next` bootet, seine Tests besteht, in der Doku in beiden
Sprachen beschrieben ist und nach dem Merge den Lenovo erreicht. Größen
jenseits der vorhandenen Maschinen (Heimserver und Lenovo) decken
Host-Tests mit nachgestellten Speicherkarten und Prozessortabellen ab.

## Die Reserve

**Speicher.** Programme dürfen bis zu `usable − R + S` belegen, wobei
`S` der aktive Swap ist. `R` ist das Größere aus einem Grundwert und
dem 1,25-Fachen des gemessenen Spitzenverbrauchs des Kernels, dazu
eine Admin-Reserve:

- der Grundwert: 16 MiB, 512 KiB je Kern, die Seitentabellen des
  Speichers, den Programme abbilden dürfen, 64 KiB je Prozessplatz, der
  größte bisher gesehene Arbeitsspeicher des Compilers und ein
  Mindest-Dateicache von `usable / 100` (4 MiB bis 1 GiB);
- die Spitze: der größte Verbrauch an eigenen Frames des Kernels
  (Tabellen, DMA, Compiler), beim Herunterfahren nach `/etc/memhwm`
  geschrieben und beim Start mit einem Abklingfaktor von 0,9 gelesen;
- die Admin-Reserve: `max(32 MiB, usable / 256)`, damit eine Shell,
  `kill` und ein Login immer gehen.

Druckstufen: grün; gelb, wenn der freie Speicher unter `2R` fällt (der
Kernel verkleinert seine Caches, Programme bekommen `EV_MEMORY`); rot
unter `R` (Anforderungen normaler Nutzer werden abgelehnt); schwarz
unter `R` minus Admin-Reserve (nur der Kernel bekommt Speicher).

**Prozessor.** Der Kernel nimmt sofort, was er braucht, Programme
nutzen den Rest:

- eilige Kernel-Arbeit (Eingabe, Netz, Bildschirm) läuft sofort, in
  Durchgängen von höchstens 0,5 ms;
- längere Kernel-Arbeit (Compiler, große Kopien, Schlüsselableitung)
  bekommt unter Last mindestens 25 % des ersten Kerns, sonst, was frei
  ist;
- Programme nutzen den Rest des ersten Kerns in Scheiben von 1 ms, die
  der Kernel jederzeit zurücknehmen kann; ab acht Kernen gehört etwa
  einer von 32 dem Kernel, unter Last kommen weitere dazu;
- gerecht verteilt wird je Programm, nicht je Thread; das Programm des
  Fensters im Vordergrund zählt doppelt; Zeit, die der Kernel für ein
  Programm arbeitet, wird ihm angerechnet.

**Platte.** 2 % eines TamFS-Volumes (64 MiB bis 8 GiB) dürfen nur
Admins belegen, damit Journal und Logs auf einer vollen Platte
weiterlaufen.

## M47 – Speicher, der skaliert, Version 0.23.0 (erreicht)

- Die Frame-Bitmap richtet sich nach der höchsten nutzbaren Adresse
  (64 KiB bei 2 GB, 32 MiB bei 1 TB), mit einer Übersichtsebene, damit
  Suchen kurz bleiben, und jeder Frame trägt seinen Besitzer
  (Kernel-Tabelle, DMA, Cache, Compiler, Programmdaten,
  Programmtabelle).
- Die Speicherkarte hat keine feste Zahl von Einträgen mehr: Stage 2,
  der UEFI-Lader und die BootInfo geben sie in jeder Länge weiter.
- Die Identitätsabbildung nutzt 1-GiB-Seiten, wo der Prozessor sie hat,
  und deckt den ganzen RAM ab; Kernel-Seiten sind global.
- Die Reserve-Formel und `mem` für gesamt, frei, Reserve,
  Kernel-Verbrauch und Druckstufe; der ungenutzte Kernel-Heap entfällt.

Test: Host-Tests auf nachgestellten Karten von 2 GB, 64 GB und 1 TB
mit Hunderten Einträgen und Lücken; QEMU mit 2, 3 und 12 GB und einem
und vier Kernen; der Lenovo.

Erreicht (ADR 0062, `docs/kernel/m47-design.md`): Stage 2 und der Loader
geben die ganze Speicherkarte über `map_addr` weiter; die Frame-Tabelle
braucht 33 Bytes je MiB RAM unterhalb von 4 GiB, mit den freien Frames
jeder Gruppe von 512 und den belegten nach Besitzer gezählt; RAM oberhalb
von 4 GiB wird bis 127 TiB in 1-GiB-Seiten abgebildet; `mem` zeigt die
Reserve und die Stufe, die Spitze bleibt in `/etc/memhwm`, und der Heap
entfällt. `scripts/memory-test.ps1` bootet 2 GiB mit einem Kern, 12 GiB
mit vier und 2 GiB über SeaBIOS. Globale Kernel-Seiten wandern nach M49,
wo Kerne beginnen, `cr3` neu zu laden.

## M48 – Prozessoren, die skalieren, Version 0.24.0 (erreicht)

- Die Datensätze je Kern richten sich beim Start nach der
  Prozessortabelle; x2APIC mit den x2APIC-Einträgen der MADT,
  32-Bit-APIC-IDs überall.
- Die Kerne starten parallel, sodass 64 Kerne in unter einer Sekunde
  laufen; das Trampolin nimmt Seitentabellen oberhalb von 4 GiB.
- Ein Kern verschläft keine Arbeit mehr, die kurz vor `hlt` ankam.
- `lock cmpxchg`, `lock xadd`, `xchg` mit Speicher und `mfence` in
  beiden Assemblern.

Test: QEMU mit 1, 4, 16 und 64 Kernen, x2APIC an und aus; ein
Host-Test mit einer Prozessortabelle von 300 Einträgen; der Lenovo.

Erreicht (ADR 0063, `docs/kernel/m48-design.md`): die Local-APIC- und
x2APIC-Einträge der MADT liefern jeden Kern, die Postfächer kommen vom
Frame-Allokator, der Local APIC läuft im x2APIC-Modus, wo der Prozessor
ihn hat, und alle Kerne starten zugleich über ein Trampolin, das seinen
Kern an der APIC-ID findet: 64 Kerne in 30 ms auf `tamxos-next`. Kerne
und die Hauptschleife verschlafen kein Wecken mehr. Beide Assembler
haben `cmpxchg`, `xadd`, `xchg` mit Speicher, `mfence` und `lock`. Mehr
als 255 Kerne brauchen Interrupt-Remapping für Geräte, das auf M52
wartet.

## M49 – Ein Fenster pro Programm, Version 0.25.0 (erreicht)

- Jedes Programm bekommt ein großes virtuelles Fenster in der oberen
  Hälfte des Adressraums, unterlegt mit Frames von irgendwo; die festen
  Bereiche, der reservierte Bereich und die Grenze von acht Programmen
  entfallen.
- Code wird schreibgeschützt und Daten nicht ausführbar; Schutzseiten
  unter dem Stack und zwischen den Fenstern; ein zu tief wachsender
  Stack beendet sein Programm, statt ein anderes zu erreichen.
- Der Compiler schreibt direkt in das Fenster und bekommt mehr Seiten,
  wenn das Programm größer als die erste Schätzung ist.
- Dienste prüfen Programmzeiger gegen die abgebildeten Teile und
  kopieren jede Anfrage in Kernel-Speicher, bevor sie sie prüfen.
- Auf einem Kern freigegebene Seiten werden erst wieder benutzt, wenn
  jeder Kern eine neue Epoche durchlaufen hat, sodass kein Kern eine
  veraltete Abbildung behält.

Test: Host-Tests der Prozesstabelle; Programme, die ihren Stack
überlaufen, in ihren Code schreiben, eine nicht abgebildete Seite
berühren oder 100 MiB Statics halten; Prozesse, die in einer Schleife
auf anderen Kernen enden.

Erreicht (ADR 0064, `docs/kernel/m49-design.md`): jedes Programm hat ein
Fenster so groß wie der RAM in der oberen Hälfte, die Prozesstabelle
richtet sich nach dem RAM, und der Run-Bereich entfällt; Code ist nur
lesbar, der Rest nicht ausführbar, ein überlaufender Stack oder ein Lesen
aus einem Loch beendet nur sein Programm, da Seitenfehler und
Doppelfehler nun auf jedem Kern eigene Stacks haben. Dienste lehnen Zeiger
in Löcher ab. Die Seiten des Kernels sind global, und Kerne laden `cr3` je
Programm neu. Das Kopieren der Anfragen in Kernel-Speicher wanderte nach
M51, wo Threads es nötig machen.

## M50 – Speicher anfragen, Version 0.26.0 (erreicht)

- `sys_reserve(bytes)` antwortet sofort mit einer Zusage oder mit der
  freien Menge; was zugesagt ist, bleibt zugesagt. Daneben `sys_grow`,
  `sys_shrink` und `sys_meminfo`.
- Der Prüfer verlangt, dass ein Programm beide Antworten behandelt;
  eine übergangene Absage lässt sich nicht übersetzen.
- `lib/alloc.tmxl` teilt zugesagten Speicher auf; `lib/ui` bekommt den
  Standarddialog für zu wenig Speicher, der die größten Verbraucher
  nennt; ein sicheres Speichern schreibt eine neue Datei und tauscht sie
  in einem Schritt aus.
- Die Druckstufen, `EV_MEMORY`, die Admin-Reserve und die gelernte
  Spitze in `/etc/memhwm`.

Test: Vier Programme auf vier Kernen wachsen, bis sie abgewiesen
werden, während Shell und SSH antworten; nach `kill` kehren die Zahlen
zurück; der Betrachter lehnt ein Bild, das nicht passt, vor dem Laden
ab; auf 2 GB und auf dem Lenovo.

Erreicht (ADR 0065, `docs/kernel/m50-design.md`): `sys_reserve`,
`sys_grow`, `sys_shrink` und `sys_meminfo` arbeiten auf einem Heap über
dem Abbild eines Programms; eine Zusage wird sofort eingeblendet, es
wird also nichts angerechnet, was nicht da ist. Die Antwort ist eine
Union aus `granted` und `refused`, und da eine Nutzlast nur über `match`
gelesen wird, verlangt der Prüfer schon, dass ein Programm beide
behandelt; ein neues Sprachmerkmal war nicht nötig. Das Laden eines
Programms hält dieselbe Reserve ein. `lib/alloc.tmxl`, der Dialog
`ui_dialog_memory`, `EV_MEMORY` bei jedem Wechsel der Stufe, und ein
sicheres Speichern: `fs_replace`, ein Stream auf TamFS über
`<Datei>.saving`, `sys_save`. Der Betrachter fragt vor dem Lesen nach
der Größe einer Datei. Der Datei-Cache ist noch statisch, der Kernel hat
bei gelb also noch keinen Cache zu verkleinern.

## M51 – Threads, Version 0.27.0 (erreicht)

- Atomare Operationen als Intrinsics (`atomic.load`, `store`, `swap`,
  `cas`, `add`) auf ausgerichteten Wörtern, in der Sandbox geprüft.
- Ein Kontext `worker` für Thread-Einstiege: Worker-Code erreicht nur
  Statics, die als `shared` markiert sind, eine geteilte Ganzzahl nur
  über `atomic.*` und Daten, die `guarded by` eine Sperre sind, nur
  innerhalb dieser Sperre; ein Wettlauf um benannte Statics ist ein
  Compilerfehler. Beide Compiler, dieselben Bytes.
- Dienste zum Starten, Beenden und Abwarten von Threads und zum Warten
  auf und Wecken eines Worts; `lib/thread.tmxl` mit Sperre, Kanal und
  `par_for`.
- Die Threads eines Programms teilen sein Fenster; jeder Stack hat
  seine eigene Schutzzone.

Test: Prüferfälle in beiden Compilern; ein Programm, das eine
Rechnung auf alle Kerne verteilt, mit geprüftem Ergebnis und dem
Gewinn in `top`; 64 Threads, die unter einer Sperre genau
mitzählen; `kill` eines Programms mit Threads auf mehreren Kernen.

Erreicht (ADR 0066, `docs/kernel/m51-design.md`): `atomic.load`,
`store`, `swap`, `add` und `cas`, der Kontext `worker`, als `shared` und
`guarded by` eine Sperre gekennzeichnete Statics und `locked m do ...
end`, gleich in beiden Compilern mit denselben Bytes. Ein Thread ist ein
Eintrag der Prozesstabelle im Fenster seines Programms mit einem eigenen
Stack-Platz und einer Schutzseite; die Dienste kopieren ihre Anfragen
zuerst. `lib/thread.tmxl` bringt die Sperre, einen Kanal und `par_for`.
Auf `tamxos-next` braucht eine Summe über vier Kerne 240 ms gegen 670 ms
auf einem, 64 Threads zählen auf eine genaue Summe, und `kill` beendet ein
Programm, das auf jedem Kern dreht.

## M52 – Ein Scheduler auf jedem Kern, Version 0.28.0 (erreicht)

- Jeder Kern plant selbst aus seiner eigenen Warteschlange und holt
  sich Arbeit von anderen, wenn er frei ist; der erste Kern durchsucht
  nicht mehr jeden Kern.
- Die Reserve des Prozessors wie oben; Scheiben von 1 ms, wo der Kernel
  einen Kern teilt; Zeitgeber ohne festen Takt auf Programmkernen.
- Geräte-Interrupts gehen an die Kerne des Kernels; Netzwerkkarten und
  USB wecken den Kernel über MSI und MSI-X, und die Empfangsringe
  wachsen auf 256 Einträge.

Test: Ein Thread gegen sechzehn bekommt etwa die Hälfte; unter
Volllast bleiben das SSH-Echo und ein Tastendruck innerhalb von 5 ms
ihrer Leerlaufzeiten, das Netz verliert keine Pakete; auf einem Kern,
vier und sechzehn, und der Lenovo.

Erreicht (ADR 0067, `docs/kernel/m52-design.md`): eine Warteschlange je
Prozessor hinter einer Sperre aus `atomic.cas`; jeder Kern nimmt aus
seiner eigenen und, wenn er nichts hat, aus der längsten anderen, und
geht nur für Dienste und Enden zum ersten Kern zurück. Der Anteil ist
gerecht je Programm über eine virtuelle Zeit, die seine Threads teilen,
in Mikrosekunden aus dem Zeitstempelzähler angerechnet, das Programm des
Fensters mit dem Fokus mit doppeltem Gewicht. Der Timer schreitet in 1 ms,
die Zeitscheiben von Programmen auf dem ersten Kern enden nach 1 bis 2 ms,
und ab acht Kernen bleibt er beim Kernel; Programmkerne stellen eine
Zeitscheibe von 4 ms nur, solange ein anderer Eintrag wartet. Die
Empfangsringe halten 256 Puffer. Auf `tamxos-next` bekommt ein Programm
mit einem Thread neben einem mit sechzehn 49 % eines Kerns und einen
ganzen Kern von vier oder sechzehn; TCP-Echo, Tastendrücke und ein scp
hin und zurück bleiben unter voller Last bei ihren Zeiten im Leerlauf.
Geräte-Interrupts gingen schon über MSI und MSI-X an den ersten Kern; die
längere Arbeit des Kernels teilt sich den ersten Kern bis M53 weiter mit
den Diensten.

## M52b – Der Live-Stick, Version 0.29.0 (erreicht)

Eine Zwischenrunde, gemeinsam mit dem Nutzer erarbeitet: Der Stick wird
ein Live-System, das nichts zurücklässt.

- `tamxlc stick` schreibt einen Live-Stick, `--persistent` einen, der
  seine Sitzung behält; die Art steht als Markierung im Boot-Bereich des
  Sticks.
- Eine Live-Sitzung hält ihr Dateisystem im RAM; nur das Boot-Log und das
  Rückgängig-Protokoll von `shrink` kommen auf den Stick.
- Kein Stick fragt nach einem Passwort oder bietet Verschlüsselung an; die
  Konsole startet die Sitzung mit Enter, und Zugänge von außen bleiben zu.
- `stick persist`, `stick user` und `stick live erase` wechseln zwischen
  den Arten.
- Eine Installation vom Stick fragt nach Benutzername, Passwort,
  Verschlüsselung und Zugängen oder nimmt sie aus `install-user`; der
  erste Start des installierten Systems richtet sie ohne Dialog ein.

Erreicht (ADR 0068, `docs/kernel/m52b-design.md`): `scripts/stick-test.ps1`
startet einen Live-Stick ohne Passwort, verliert eine Datei über einen
Neustart, behält eine nach `stick persist` mit Anmeldung an der Konsole,
löscht den Stick nach `stick live erase` und installiert auf die
NVMe-Testplatte, die danach mit ihrem eigenen Admin testuser startet.

## M53 – Der Kernel auf allen Kernen

- Kernel-Teile werden Domains (`domain fs`, `static x : T in fs`):
  Eine Domain läuft auf einem Kern zur Zeit und braucht innen keine
  Sperren; der Prüfer lässt keine Domain an die Statics einer anderen
  und lehnt einen Kreis in der angegebenen Ordnung ab (`domain net after
  fs`).
- Ein Dienstaufruf läuft auf dem Kern seines Aufrufers in der Domain, die
  er braucht; billige Dienste (Zeit, Abgeben, Schlafen, Warten und
  Wecken) bleiben ohnehin dort.
- In dieser Reihenfolge, je eine Runde: der Compiler (M53), das
  Dateisystem mit den Platten (M53b), das Netz (M53c), der Desktop mit
  seiner Eingabe (M53d).

Test: die ganze Suite; sechzehn Threads, die gleichzeitig mit Dateien
arbeiten; Netzwerkdurchsatz während einer Übersetzung.

### M53 – Domains und der Compiler, Version 0.30.0 (erreicht)

Erreicht (ADR 0069, `docs/kernel/m53-design.md`): `domain`, `static x : T
in d`, Prozeduren `in d` und `enter d do ... end` in beiden Compilern,
wobei ausgerechnet wird, was `any`-Prozeduren erreichen, wie bei der
Kernsicherheit, und die Ordnung von `after` keinen Kreis hat; Programme
können Domains über `lib/thread.tmxl` nutzen. Der Compiler ist die Domain
`compile`, und `build` läuft auf einem eigenen Kern: Der Compiler dort
erbittet seine Quellen vom ersten Kern und schreibt seine Ausgaben in
Stücken über ihn. Auf `tamxos-next` antwortet das TCP-Echo während eines
Builds in 1,9 ms gegen 2,6 ms im Leerlauf, ein scp-Hin-und-Zurück von 4
MiB dauert während vier Builds 23 s gegen 18 s im Leerlauf, und das auf
einem Kern gebaute Image stimmt weiter Byte für Byte mit dem des Seeds
überein.

### M53b – Das Dateisystem mit den Platten, Version 0.31.0 (erreicht)

- TamFS, sein Journal und seine Verschlüsselung, die Plattentreiber und
  die Mounts werden eine Domain; die Dienste, die mit Dateien arbeiten,
  laufen auf dem Kern ihres Aufrufers in ihr, und der Compiler liest und
  schreibt ohne den ersten Kern.

Test: sechzehn Threads, die gleichzeitig mit Dateien arbeiten; die Suite.

Erreicht (ADR 0070, `docs/kernel/m53b-design.md`): die Domains `mem`,
`rand`, `efi`, `usb` und `fs` neben `compile`, mit eingefrorenen Statics –
denen, die nichts verändert –, die in jedem Kontext gelesen werden; das
Log jedes Kerns geht über `klog`. Die Dateidienste laufen auf dem Kern
des Aufrufers in `fs`, und der erste Kern überlässt die Dateiaufrufe
seiner Programme den Kernen; der Compiler liest und schreibt selbst über
`fs`. Auf `tamxos-next` schreiben sechzehn Threads 16 MiB, lesen sie
zurück und entfernen sie ohne falsches Byte, alle 8256 ihrer
Dateiaufrufe auf den Kernen, während das TCP-Echo in 2,2 ms gegen 2,6 ms
im Leerlauf antwortet.

### M53c – Das Netz, Version 0.32.0 (erreicht)

- Der Netzwerkstack, seine Karten und TLS werden eine Domain, die von
  jedem Kern aus betrieben wird; SSH-Sitzungen und der Web-Desktop folgen
  ihm.

Test: Durchsatz und Echo, während jeder Kern Programme ausführt.

Erreicht (ADR 0071, `docs/kernel/m53c-design.md`): Die Domain `net` hält
die Treiber nach ihrem PCI-Teil, den Stack und TLS; wer sie hält, pumpt
den Ring der Karte, die Timer, das Echo und die TLS-Sitzungen, der erste
Kern in seiner Hauptschleife und die Kerne zwischen Slices und wenn der
Interrupt einer Karte einen weckt. Port 443 ist ein TLS-Socket der Domain,
und SSH, der Web-Desktop und die Shell erreichen das Netz nur über ihre
Socket-Aufrufe. Auf `tamxos-next` antwortet das TCP-Echo, während
`par spin 16` jeden Kern beschäftigt, in 1,9 ms gegen 2,2 ms im Leerlauf,
und 2 MiB kommen mit 17 MiB/s gegen 21 MiB/s im Leerlauf durch es zurück,
wo M53b 3,0 MiB/s gegen 8,3 MiB/s schaffte; HTTPS-Seiten und ein
scp-Hin-und-Zurück halten ihr Tempo.

### M53d – Der Desktop mit seiner Eingabe, Version 0.33.0 (erreicht)

- Desktop, Konsole und Eingabe werden eine Domain; der erste Kern behält
  nur, was noch keine Domain hat.

Test: die Desktop-Tests, während Builds und Übertragungen laufen.

Erreicht (ADR 0072, `docs/kernel/m53d-design.md`): Die Domain `desk`
hält den Framebuffer, die Fenster mit ihren Terminals, den Zeiger, die
Leiste, den Login der Konsole und die Tastaturbelegung; Shells,
Prozessereignisse, das Starten von Programmen und die Stromversorgung
bleiben beim ersten Kern, der die Aufträge der Domain nach jeder Runde
ausführt. Ein Programm auf einem Kern zeichnet sein Fenster dort, und
die PS/2-Handler wecken einen freien Kern, der Tastatur und Maus liest.
Auf `tamxos-next` bestehen `desktop-test` und `console-test`, während 20
Builds und 17 scp-Hin-und-Zurück von 4 MiB laufen, und `apps-test`,
während die Übertragungen weiterlaufen; ohne die Kerne, die die Eingabe
lesen, wartete die Hauptschleife unter dieser Last bis zu 0,94 s auf
eine Taste, und ein gezogenes Fenster verlor seine Zeigerbewegung. Mit
M53d sind die vier Runden von M53 abgeschlossen.

0.33.1 behebt einen PC, der den Stick nicht findet, von dem er gestartet
ist: Intels Chipsätze der Serien 7 bis 9 übergeben ihre USB-Ports zuerst
von EHCI an xHCI, ein PC ohne Root-Disk öffnet die Sitzung der Konsole
ohne Passwort, statt nach einem zu fragen, das er nicht behalten kann,
und `bootlog` in der Shell gibt das Startprotokoll aus dem Speicher aus.
0.33.2 und 0.33.3 bringen die Intel 82579LM des Mini-PCs zum Laufen: Sie
kommt in die e1000-Tabelle, und der Treiber lässt die Bits stehen, die
der Reset in TCTL setzt, ohne die ein PCH-Chip nichts zum Senden abholt;
`net` zeigt die eigenen Zähler der Karte.

## Ein Startmenü, Version 0.34.0 (erreicht, vorgezogen)

- Der UEFI-Loader bietet die anderen Systeme auf seiner ESP an und
  startet sie selbst, für Firmware, die nur den Eintrag von Windows
  startet.

Test: das Menü gegen eine nachgebaute Firmware im Seed; unter OVMF
startet eine Taste im Menü GRUB; der Mini-PC neben Windows.

Erreicht (ADR 0073, `docs/kernel/bootmenu-design.md`): Der Loader sucht
die Loader von Windows, Debian, Ubuntu und Fedora auf seiner ESP und
zeigt, wenn einer da ist, ein Menü, das nach 3 s TamXOs startet oder
den gewählten Loader über `LoadImage` und `StartImage`. Die Firmware des
Mini-PCs startet nur „Windows Boot Manager“, und der Windows-Bootmanager
startet kein fremdes EFI-Programm (`0xc000007b`); dort lässt `bcdedit
/set {bootmgr} path \EFI\TamXOs\TAMXOS.EFI` den Eintrag von Windows
das Menü starten.

## M54 – Seiten bei Bedarf, Version 0.35.0 (erreicht)

- Ein Programm kann auf eine Seite warten, statt zu enden: verbuchte,
  aber noch unberührte Seiten werden beim ersten Zugriff mit Nullen
  gefüllt.
- Dienste heften den Programmspeicher, mit dem sie arbeiten, fest,
  bevor sie ihn berühren, und lösen ihn danach.

Test: Host-Tests des Fehlerpfads; Programme, die weit auseinander
liegenden Speicher berühren; Dienste auf festgehefteten Bereichen,
während andere Kerne Prozesse beenden.

Erreicht (ADR 0074, `docs/kernel/m54-design.md`): `reserve` und `grow`
versprechen ihre Frames in `pmm` und mappen nichts; ein Seitenfehler im
verbuchten Heap kehrt mit den Registern des Programms zurück, und der
Kernel füllt die 64 KiB darum mit genullten Frames aus dem Versprechen
und lässt den Befehl noch einmal laufen, auf dem ersten Kern oder gleich
auf dem Kern, der das Programm lief. Die Fenstertabellen gehören der
neuen Domain `win`, die beim Start die PDPTs der Fenster anlegt und
selbst durch die Tabellen geht, sodass jeder Kern sie ändern darf. Jede
Bereichsprüfung eines Dienstes heftet ihren Bereich fest: Die Seiten
werden gefüllt, bevor der Dienst sie berührt. Eine Verbuchung von 1 GiB
antwortet in 0 ms; 64 MiB Seite für Seite berührt dauern auf
`tamxos-next` 20 ms.

## Die Zeit des Startmenüs, Version 0.36.0 (erreicht, vorgezogen)

- Das Menü zählt wieder 5 s herunter; `bootmenu <Sekunden>` ändert das
  im installierten Loader ohne neues `install`.

Erreicht (ADR 0075): Der Loader hält die Sekunden nach dem Tag `TXBM`,
`bootmenu` schreibt sie dorthin und nach `/etc/bootmenu`, das `install`
in jeden neuen Loader setzt.

## M55 – Swap, Version 0.37.0 (erreicht)

- Eine Auslagerungsdatei von halber RAM-Größe, mindestens 512 MiB,
  höchstens 8 GiB und nie mehr als ein Viertel des freien Platzes, beim
  Start angelegt und beim nächsten Start mit dem RAM vergrößert; keine
  auf Wechselplatten, einem Live-Stick oder Volumes unter 16 GiB.
- Immer verschlüsselt mit einem Schlüssel, der bei jedem Start neu
  gezogen wird; sie zählt zu dem, was Programme belegen dürfen.
- Kernel, Schlüssel, DMA-Puffer und Pixelpuffer auf dem Bildschirm
  werden nie ausgelagert; Seiten gehen nach einem Uhrzeigerverfahren
  über die Zugriffsbits, zuerst vom Programm, das am weitesten über
  seinem Grundwert liegt.
- Warten Programme mehr als ein Zehntel ihrer Zeit auf Seiten, werden
  neue Anforderungen abgelehnt, statt dass die Maschine langsam wird;
  beendet wird nie etwas. `swap` zeigt und schaltet sie.

Test: Programme, die auf einer kleinen Instanz mehr als den RAM
belegen; die Wartegrenze; nach einem Neustart ist nichts lesbar.

Erreicht (ADR 0076, `docs/kernel/m55-design.md`): `/var/swap` bekommt
seine Blöcke über TamFS ohne Daten, und seine Seiten gehen direkt auf
ihre Sektoren unterhalb des Journals und des Volumes, versiegelt mit
ChaCha20-Poly1305 unter einem Schlüssel, der bei jedem Start gezogen
wird; das Dateisystem lehnt Änderungen an der Datei ab, solange die
Auslagerung an ist. `pmm` zählt die freien Slots als Raum für
Versprechen. Die Hauptschleife hält den Anteil des Kernels an der
Reserve in Frames frei, indem sie Seiten ruhender Programme hinausnimmt,
zuerst vom Programm am weitesten über seinem Grundwert, nach einem
Uhrzeigerverfahren über die Zugriffsbits seines Heaps; ein blockierender
Dienst löst seine Festheftung, solange er wartet, sodass schlafende
Programme als ruhend zählen. Der Eintrag einer ausgelagerten Seite hält
ihren Slot, also löst eine Berührung einen Fehler aus, und die Seite
kommt gleich dort zurück, wo der Fehler landet, auf dem ersten Kern oder
einem Kern; eine Bereichsprüfung holt die Seiten zurück, die sie
festheftet. Ein Fehler ohne Frame wartet im neuen Zustand `page`; über
einem Zehntel der Zeit im Warten stockt die Auslagerung, und
Verbuchungen über den RAM hinaus werden abgelehnt. Auf `tamxos-next`,
dessen Volume nach der Regel keine Auslagerung bekommt, gibt `swap on
64` 10 MiB, und zwei Programme zusammen über den RAM hinaus schickten
etwa 15000 Seiten hinaus und zurück, jede heil; das Plattenabbild hielt
nie eine ihrer Seiten im Klartext.

## M56 – Caches und Teilen

Aufgeteilt in drei Runden, jede so groß wie M55.

### M56a – Caches aus Frames, Version 0.38.0 (erreicht)

- Der Dateicache, die Schattenkopie des Bildschirms und die
  Fenstertabelle richten sich nach dem RAM und werden bei gelb
  zurückgegeben.

Erreicht (ADR 0077, `docs/kernel/m56a-design.md`): der Dateicache
behält seine statische Basis von 256 Blöcken und wächst darüber hinaus
aus Frames, ein Frame pro Block, in Zweierpotenzen bis zu einem
Hundertstel des RAMs weniger der Schattenkopie; die Schattenkopie nimmt
Frames in der Größe des Bildschirms. Beide gehen bei Gelb zurück und
kommen nach 30 s Grün wieder, und da ihre Frames in den Stufen als frei
zählen, verschiebt keiner die Stufe selbst. Der Desktop öffnet einen
Fensterplatz pro 256 MiB, 8 bis 32, und ein Shell-Fenster nimmt sein
Terminal aus Frames, solange es offen ist. Die Statics des Kernels
schrumpfen um etwa 12 MiB; `tamxos-next` hält 16 MiB im Cache, und
wachsende Programme, die ihn bis Rot treiben, lassen das statische MiB
übrig, mit beiden Caches 30 s nach ihrem `kill` zurück.

### M56b – Speicher teilen, Version 0.39.0 (erreicht)

- Programme können Speicher teilen, nur lesend oder schreibbar; der
  Desktop bildet die Pixel eines Programms ab, statt sie zu kopieren,
  sodass Fenster jeden Bildschirm füllen.

Test: ein 4K-Bildschirm in QEMU mit maximiertem Editor; zwei
Programme, die über geteilten Speicher Daten tauschen.

Erreicht (ADR 0078, `docs/kernel/m56b-design.md`): ein geteilter Bereich
ist eine Menge von Frames mit einer Zahl der Fenster, die ihn abbilden,
in einem Band jedes Fensters als geteilt markierte Einträge abgebildet,
die keine Freigabe und keine Auslagerung freigibt; die letzte Freigabe
tut es. Sein Erzeuger bildet ihn schreibbar ab, andere Programme
desselben Nutzers nur lesend oder, wenn der Erzeuger es erlaubt,
schreibbar, und ein Schreiben in einen nur lesenden Bereich ist ein
Seitenfehler. Der Desktop hat die Pixel eines Programms nie kopiert;
klein hielten die Fenster die statischen Pixel von Files und Edit und
die Grenze der Lader von 1920 × 1200. Beide Programme reservieren nun
Pixel für den Platz, den der Bildschirm einem Fenster gibt, und die Lader
nehmen Modi bis 4096 × 2400. Auf `tamxos-next` maximiert sich der Editor
auf einem einmaligen 4K-Start auf 1918 × 1050, und zwei Programme
tauschen ein Megabyte über einen geteilten Bereich, während ein drittes,
nur lesend, bei seinem Schreiben einen Seitenfehler bekommt.

### M56c – Der Admin-Anteil der Platte, Version 0.40.0 (erreicht)

- Der Admin-Anteil der Platte in TamFS und in `tamfs`.

Test: eine Platte, die ein normaler Nutzer füllt.

Erreicht (ADR 0079, `docs/kernel/m56c-design.md`): TamFS hält 5 % seines
Datenbereichs, höchstens 1 GiB, für Admins und das System frei, durch
eine Regel statt eines Felds, also bleibt das Format der Platte. Der
Allokator verweigert normalen Benutzern diese Blöcke überall, wo ein Block
genommen wird, `df` und `disk` nennen sie, der Dienst `space` antwortet,
was der Aufrufer nehmen darf, und `tamfs` zeigt sie in `info` und lässt
sie aus den verfügbaren Blöcken von FUSE heraus. Auf `tamxos-next` hält
das Hochladen eines Wegwerf-Benutzers mit 756 freien Blöcken an, und tam
schreibt weiter hinein. Mit M56c ist Roadmap 4 abgeschlossen.

## Wie die Runden laufen

Wie in Roadmap 3: ein Meilenstein ist eine Runde und ein Pull Request,
mit ADR und Designseite zuerst, den Host-Tests und den Skripten auf
`tamxos-next`, der ganzen Suite vor dem PR, der Doku in beiden
Sprachen, dann Merge und Lenovo. Der Teil des Nutzers: jede Runde am
eigenen Bildschirm des Lenovo ausprobieren und die Reihenfolge ändern,
wann immer etwas anderes wichtiger ist.

[roadmap5.md](roadmap5.md) setzt mit fremden Treibern in einem Gast fort.
