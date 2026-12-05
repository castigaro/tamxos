# M74 – Ports in den Gast (0.68.0)

Ein Dienst im Gast, erreichbar unter TamXOs' eigener Adresse: Die
Entscheidung ist ADR 0105; diese Seite beschreibt, wie es gebaut ist.

## Die Worte

`forward <Port>` ist ein Wort von `vm start` und von `/vm/<name>/start`
wie `pci` und `shm` (`kernel/virt/vmargs.tmxl`): Mehrere davon nennen
mehrere Ports, höchstens `VM_FWD_MAX` (4), `forward none` nennt keinen
und nimmt auf der Kommandozeile die Ports einer Datei weg
(`VmStartArgs.fwd_set`, wie `pci_set`); ein Port außerhalb von 1 bis
65535, ein fehlender oder ein fünfter ist `VMARGS_FORWARD` (`vm:
forward 1 to 65535, at most four`). `vmargs_format` schreibt sie
zuletzt, je `forward <Port>`. `VmStartDevs` trägt sie in den
angehängten Feldern `fwd` und `fwd_n` zu `vm_start_linux`. Die Shell
verweigert einem gewöhnlichen Nutzer die forward-Worte (`vm: forward
needs an admin`), da sie einen Port von TamXOs öffnen.

## Die Brücke

`kernel/virt/vmfwd.tmxl` hat keine Domäne: Der erste Kern treibt es aus der
Hauptschleife (`vmfwd_poll`, nach `screenshare_poll`). `vm_start_linux`
verweigert vor jeder Änderung einen Start, dessen Port TamXOs' eigener
ist (`vmfwd_reserved`: 22, 80, 443, 5900 und 7, deren Dienste ihre
Verbindungen aus dem Stack nehmen, was `access` auch sagt) oder den
eine andere Weiterleitung belegt (`vmfwd_free`, `VM_START_PORT_TAKEN`,
`vm: port <n> is taken`), öffnet die Ports, nachdem die Geräte
übergeben sind und bevor der Prozess startet (`vmfwd_open`:
`sock_listen`, ein `VmFwdPort` mit dem Platz), merkt sich die
Prozess-ID, sobald sie bekannt ist (`vmfwd_note_pid`), und `vm_end`
schließt die Ports mit ihren Brücken (`vmfwd_close_guest`).

`vmfwd_poll` nimmt je Port und Runde bis zu vier Verbindungen an
(`sock_accept`) und steckt jede in eine freie `VmFwdConn` mit einer
vsock-Verbindung zum Port des Dienstes, die unterwegs ist
(`vmvsock_connect` zu `VM_ASK_PORT`); ohne freie Brücke oder
vsock-Verbindung wird der Socket geschlossen und gezählt (`refused`).
Die Phasen einer Brücke: `VMFWD_CONNECT`, bis die vsock-Verbindung
offen ist (2 s, sonst geht die Brücke), `VMFWD_HELLO`, solange die
gerahmte Anfrage `tcp <Port>` (eine 4-Byte-Länge little endian, dann
der Text) hinausgeht, `VMFWD_RELAY` und `VMFWD_DRAIN`, sobald eine
Seite endete. In `RELAY` schickt die Brücke, was in `in_buf` wartet, an
den vsock (`vmvsock_send` nimmt bis zu 4 KiB, wenn der `out_buf` der
Verbindung leer ist, sonst 0) und liest vom Socket nur, solange
`in_buf` leer ist, sodass das TCP-Fenster den Client hält, solange der
Gast langsam ist; sie nimmt, was der Gast schickte (`vmvsock_recv`), in
`out_buf` und sendet es weiter (`sock_send` nimmt, was die Warteschlange
der Verbindung fasst). Eine nicht mehr offene vsock-Verbindung bringt
die Brücke nach `DRAIN`; ein Client, der schloss (`sock_peer_closed`)
und dessen Bytes durch sind, lässt den vsock Bescheid bekommen
(`vmvsock_close`, ein SHUTDOWN in beide Richtungen) und bringt die
Brücke ebenfalls nach `DRAIN`. In `DRAIN` sendet die Brücke, was der
Gast noch hat, und geht, sobald nichts mehr da ist und die
vsock-Verbindung geschlossen ist, oder nach `VMFWD_DRAIN_TICKS` (5 s).
Ein verschwundener Gast oder ein geschlossener Socket beendet eine
Brücke sofort. Die Socket- und vsock-Aufrufe sitzen hinter Haken
(`vmfwd_recv`, `vmfwd_vs_send`, …), sodass der Hosttest beide Enden
spielt.

`VM_VSOCK_CONNS` ist 8 (`VmVsock.conns`), da der Viewer des Desktops,
der Chat und ein Video Verbindungen halten, während Clients kommen und
gehen.

Die Tabellen sind statisch: `VMFWD_PORTS` 16 lauschende Ports und
`VMFWD_CONNS` 16 Brücken für alle Gäste zusammen, jede Brücke mit
`VMFWD_BUF` 4 KiB je Richtung (`in_buf` zum Gast, `out_buf` zum
Client). `VM_START_PORT_TAKEN` ist 16.

## Der Dienst

`handle_request` von `tamxd` kennt `tcp <Port>`: `do_tcp` verbindet
sich mit `127.0.0.1:<Port>` im Gast, hebt die Leerlaufgrenze der
Verbindung auf und reicht mit `poll` zwischen vsock und TCP-Socket
Bytes in beide Richtungen unverändert weiter, bis eine Seite endet; ein
Port, der nicht antwortet, sendet nichts, sodass TamXOs die Verbindung
schließen sieht und den Client schließt. Das Relais läuft im Kind der
Verbindung wie ein Stream.

## Die Shell

`vm` ergänzt je weitergeleitetem Port ` fwd <Port> conns <n>` nach dem
gemeinsamen Speicher; die Usage nennt `[forward <port>|none]`.

## Die Wache über Gäste (0.68.1)

Auf dem Lenovo stand der gpu-Gast einmal minutenlang auf `running`, mit
eingefrorenem Exit-Zähler und seinem Kern bei `busy 0%`, während die
weitergeleiteten Verbindungen warteten; `vm stop` befreite den Kern
sofort, also brachte der Weck-IPI (Vektor 52) den Gast noch zum Exit,
wo der Timer der Zeitscheibe (Vektor 32) es nicht mehr tat. Die Ursache
wurde nicht gefunden, darum bewacht `vm_watch_poll` (in `vm.tmxl`, aus
der Hauptschleife nach `vmfwd_poll`) jeden Linux-Gast auf einem Kern:
Bleibt sein Exit-Zähler `VM_STALL_TICKS` lang gleich (1 s, während eine
Zeitscheibe spätestens nach 50 ms endet; die reine Regel ist
`vmx_stalled`), schickt sie diesen IPI (`smp_wake`), zählt ihn im
angehängten `Guest.kicks` und protokolliert `vm: guest <id> made no exit
for 1 s on cpu<n>, woken`. Der Kern hält beim Exit, den das Wecken
auslöst (`vmx_kick_note` in `vmx_slice`, erbeten über das angehängte
`Guest.kick_ask`, das `vm_watch_poll` setzt und der Kern löscht), den
Stand des Timers und
seinen Eintrag, die In-Service- und Request-Bits der Vektoren 32 bis 63
und die Prozessorpriorität fest und beendet einen in Bearbeitung
liegengebliebenen Timer-Interrupt, der jeden späteren zurückhielte; der
erste Kern protokolliert sie als `vm: its core had timer count … lvt …
isr … irr … ppr …`, sodass der nächste Hänger seine Ursache nennt. `vm`
ergänzt ` woken <n>`, sobald es geschah.

## Tests

- `kernel/virt/tests/vmfwd_test.tmxl`: Attrappen beider Seiten: ein Port
  geöffnet und abgewiesen, solange belegt, eine Verbindung in eine
  Brücke genommen, die Anfrage `tcp 11434` gerahmt an den Dienst, Bytes
  in beide Richtungen weitergereicht, auch in Stücken, kein Lesen vom
  Client, solange die Gastseite nichts nimmt, das Ende jeder Seite, das
  die andere nach ihren Bytes schließt, ein Gast ohne freie
  vsock-Verbindung oder verschwunden, das Ende des Gasts, das alles
  schließt, und der Port eines zweiten Gasts.
- `kernel/virt/tests/vmargs_test.tmxl` 8: die forward-Worte, ihre Fehler, das
  Zusammenlegen und die zurückgeschriebene Form; `shell_test` 261: `vm
  default` mit forward-Worten und dem Fehlertext.
- `kernel/virt/tests/vmx_test.tmxl` 15 (0.68.1): `vmx_stalled` gilt nur auf
  einem Kern, mit unveränderten Exits, nach der Grenze.
- `scripts/guest-test.ps1` 5c: Der linux-Satz leitet Port 6000 zum
  TCP-Testmodus des Dienstes weiter, der im Gast gestartet wird; QEMU
  bildet für den Test den Port 6000 des Containers über QMP auf den
  von TamXOs ab (`hostfwd_add net0 tcp:127.0.0.1:6000-:6000`), ein
  gerahmtes `uname` und ein `date` auf zwei Verbindungen zugleich
  kommen aus dem Container beantwortet zurück, die Abbildung geht
  wieder, und `vm` zählt die Weiterleitung.

## Hinweise aus späteren Runden

- 0.68.2: Clients über die Weiterleitung schicken kein `num_gpu`, und
  Ollamas eigene Schätzung lässt einen Teil eines 4b-Modells auf der
  einen CPU des Gasts. Das Dockerfile von `docker/guest/` legt deshalb
  jedes geladene Modell unter seinem eigenen Namen neu mit `PARAMETER
  num_gpu 99` an (ein eigener Schritt, damit die Schicht des Ladens im
  Cache bleibt). Ollama hält seine Manifeste dann in
  `models/manifests-v2/ollama.com/library`, was die Modellzeile von
  `make-guest.sh` liest (die alte Ablage weiter als Ausweichweg).
