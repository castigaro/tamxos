*Deutsche Fassung von [docs/kernel/m5-design.md](../../kernel/m5-design.md); das englische Original ist maßgeblich.*

# M5-Entwurf – Nativer Client

Das Remote-Desktop-Protokoll aus M4 (`docs/de/kernel/m4-design.md`) über eine
rohe TCP-Verbindung und ein Windows-Client, geschrieben in Rust nur mit der
Standardbibliothek.

## Rohes Transportprotokoll (Kernel, Port 5900)

Der Kernel lauscht auf Port 5900 (vom Container als 5900 veröffentlicht).
Jede Nachricht in beide Richtungen ist als `u32`-Länge in Big-Endian gefolgt
von der Nutzlast gerahmt; die Nutzlasten sind genau die M4-Nachrichten (INFO,
TILE, CURSOR vom Server; KEY, MOUSE, REFRESH vom Client). Der Server sendet
INFO direkt nach dem Annehmen der Verbindung, dann jede Kachel (den ganzen
Bildschirm), dann geänderte Kacheln, sobald sie auftreten. Über beide
Transporte hinweg gibt es jeweils einen Viewer: Eine zweite Verbindung auf
einem der beiden Ports wartet, bis die erste weg ist. Nachrichten länger als
65535 Bytes sind ungültig.

## Client (`clients/native/`, Binärdatei `tamxos-view`)

- Rust, Edition 2024, keine Crates. Windows-API über von Hand deklarierte
  `extern "system"`-Funktionen in `user32` und `gdi32`; Netzwerk über
  `std::net::TcpStream`; ein Lese-Thread, das Fenster im Haupt-Thread.
- `tamxos-view <host>[:port]` öffnet ein Fenster in der INFO-Größe
  (skalierbar; das Bild wird mit `StretchDIBits` auf den Client-Bereich
  gestreckt), zeichnet den als 32-Bit-Pixel gehaltenen Framebuffer, sendet KEY
  für druckbare Zeichen (WM_CHAR), Enter (13), Backspace (8), Tab (9),
  Escape (27), Strg+Buchstabe (Buchstabe & 0x1f) und Pfeile (27, 91, 65..68
  als drei KEY-Nachrichten), MOUSE für Bewegungen (auf 30 pro Sekunde
  gedrosselt) und Tasten sowie REFRESH, wenn das Fenster wiederhergestellt
  wird. Der Titel zeigt `TamXOs – <host>` und `(disconnected)`, wenn die
  Verbindung abbricht; alle zwei Sekunden wird neu verbunden.
- `tamxos-view --probe <host>[:port]` verbindet, gibt die INFO-Größe aus, zählt
  drei Sekunden lang Kacheln, gibt die Anzahl aus und endet mit 0, wenn
  mindestens zehn eingetroffen sind.
- `tamxos-view --snapshot <file.png> <host>[:port]` verbindet, empfängt, bis
  jede Kachel des Bildschirms mindestens einmal eingetroffen ist oder fünf
  Sekunden vergangen sind, schreibt den Framebuffer als PNG (gespeicherte
  Deflate-Blöcke, CRC-32, Adler-32, von Hand geschrieben) und endet mit 0.
- Das Protokollmodul (Framing, RLE-Dekodierung, Eingabekodierung) hat
  Unit-Tests; `cargo test` führt sie ohne Server aus.

## Tests

`scripts/native-test.ps1` baut den Client im Release-Modus, führt `--probe`
und `--snapshot` gegen den Heimserver aus und prüft, dass das PNG existiert
und größer als 1 KiB ist.
