# M72 – Längere Anfragen (0.63.0)

Eine Anfrage an den Dienst des Gasts fasste 4092 Bytes; der Chat kürzte
sein Gespräch, damit es passte. Die Entscheidung ist ADR 0100; diese
Seite beschreibt, wie es gebaut ist.

## Woher die Grenze kam

`vm_ask_step` schickte die gerahmte Anfrage mit einem `vmvsock_send`,
das nur in den leeren `out_buf` der Verbindung von `VM_VSOCK_OUT` 4 KiB
kopiert und höchstens dessen Größe nimmt, und der Schritt zählte die
Anfrage erst als gesendet, wenn sie ganz hinausging. So konnte eine
Anfrage mit ihrer 4-Byte-Länge nie über 4096 Bytes kommen, und
`VM_ASK_MAX` sagte 4092; `tamxd` wies mehr mit `error: request too
big` ab, und `lib/guest.tmxl` baute HTTP-Anfragen in einem Puffer
dieser Größe.

## Die Stücke

`VmAsk` bekommt `sent` (angehängt), in `vm_ask_begin` genullt. In der
Phase `VM_ASK_SEND` schickt der Schritt ab `msg[sent]` für `n - sent`
Bytes, zählt dazu, was der Puffer nahm, erneuert die Frist
(`VM_ASK_MS`, 2 s) und setzt `moved`; erreicht `sent` die Länge `n`,
ist die Phase `VM_ASK_LEN`. Der virtio-vsock-Treiber des Gasts leert
`out_buf`, während der Gast läuft, also wartet jedes Stück nach dem
ersten auf den Gast, und `vm_stream_sent` und die Pumpe der Shell
treiben die Anfrage wie zuvor: `VM_STREAM_WAIT`, solange Stücke
bleiben, `VM_ASK_OK`, sobald das letzte draußen ist. Eine Verbindung,
die schließt, oder ein Puffer, der sich in 2 s nicht leert, beendet die
Anfrage wie zuvor (`VM_ASK_NO_DAEMON`, `VM_ASK_TIMEOUT`).

## Die Größen

| Wo | Vorher | Jetzt |
| --- | --- | --- |
| `VM_ASK_MAX` (`kernel/virt/vm.tmxl`) | 4092 | 65532 |
| `VmStream.msg` | 4096 | 65536 |
| `proc_ask_msg` (`kernel/proc.tmxl`, die gerahmte Anfrage des Dienstes `guest_ask`) | 4096 | 65536 |
| `TAMXD_REQ_MAX` (`docker/guest/tamxd.c`) | 4092 | 65532 |
| `GUEST_REQ_MAX`, `guest_http_buf` (`lib/guest.tmxl`) | 4092 | 65532 |
| `BODY_CAP`, `chat_body` (`programs/chat/main.tmxl`) | 4000 | 32000 |
| `CH_CAP` (`programs/chat/settings.tmxl`) | 8192 | 32768 |
| `CH_Q_MAX`, `CH_A_MAX` | 512, 2048 | 2048, 8192 |

`vm ask` und `vm stream` der Shell behalten ihre kurzen Puffer
(`Shell.vm_msg` 264 Bytes, der des Streams 520), da eine Shell-Zeile
kurz ist; `programs/llm.tmxl` schickt einen Prompt und behält seine
4000. Der Befehl `http` des Dienstes trägt den Rumpf wie zuvor nach
dem ersten Zeilenende, sodass ein Chat-Rumpf von 32 KB Ollama ganz
erreicht. Der Dienst in einem vor 0.63.0 gebauten Gast-Image weist
mehr als 4092 Bytes weiter mit `error: request too big` ab, was der
Chat als Antwort zeigt.

## Die Empfangspuffer des Gasts

Beim Bau der Stücke kam ein älterer Fehler zutage: Eine Anfrage über
etwa 3700 Bytes erreichte den Gast nie, während jeder Host-Test
bestand. `vm vsock <id>` (neu, `shell_vm_vsock` in `kernel/virt/shellvm.tmxl`: je Verbindung
der Zustand, die Ports, die Bytes, die auf den Weg hinaus warten, die
geschuldeten Pakete, die gesendeten und bestätigten Bytes, der Puffer
des Gasts und sein Zähler, die Bytes, die auf das Lesen warten, dann
die Pakete in beide Richtungen und die verworfenen) zeigte die
Verbindung offen mit ihren wartenden 3913 Bytes, den Kredit des Gasts
bei 262144 und zwei Millionen verworfene Pakete: `vmvsock_poll` baute
das ganze Paket, fand den Empfangspuffer des Gasts zu klein dafür,
zählte einen Verlust und versuchte es mit dem nächsten Puffer, für
immer. Linux 6.12 bietet vsock-Empfangspuffer unter 4 KiB (die 4 KiB
weniger die Verwaltung seines Socket-Puffers), während `VM_VSOCK_OUT`
4096 ist und das Modell annahm, ein Paket aus Kopf und 4096 Bytes
passe. Jetzt nimmt der Poll zuerst die Empfangskette, misst ihren Platz
(`vmvsock_room`), und `vmvsock_pick` schneidet ein Datenpaket auf
diesen Platz hinter dem Kopf zu, solange der Kredit das Stück deckt;
`vmvsock_commit` zählt die gesendeten Bytes und rückt den Rest an den
Anfang des Puffers für die nächste Kette; `vmvsock_owed` sagt dem
Poll, ob etwas geschuldet ist, bevor er einen Puffer nimmt, sodass ein
leerer Poll weiter keinen nimmt. Die längsten Rümpfe des Chats, nahe
4000 Bytes, liefen vor dieser Änderung live nie.

## Tests

- `kernel/virt/tests/vmvsock_test.tmxl` 16: 3913 Bytes in vier
  Empfangspuffer über Seitengrenzen und in einen Puffer von 2000 Bytes,
  der 1956 nimmt und 1957 für den nächsten lässt.

- `kernel/tests/shell_test.tmxl` 264: Eine Anfrage von 10000 Bytes
  geht in Stücken von 4096, 4096 und 1812 hinaus, während der
  gespielte Dienst den Puffer leert, jedes mit den nächsten Bytes, und
  der Stream wartet nach dem letzten auf Rahmen; 254 weist weiter
  `VM_ASK_MAX + 1` ab.
- `kernel/tests/apps_test.tmxl` 10: Ein Prompt und eine Antwort von
  9000 Bytes werden auf 2048 und 8192 gekürzt, und ein Verlauf von
  32 KiB behält vier Paare von 8104 Bytes.
- `scripts/guest-test.ps1` auf `tamxos-next`: `vm ask`, `vm stream` und
  die Programme wie zuvor; ein neu gebautes Gast-Image und der Chat mit
  einem langen Gespräch laufen auf dem Lenovo. In Abschnitt 6 schickt
  `programs/ask.tmxl` ein `run echo` mit 16000 Buchstaben, eine Anfrage
  von 16009 Bytes, die in vier Stücken hinausgeht, und protokolliert
  `ask: long request 16009 bytes, echo 16000 bytes whole`.
