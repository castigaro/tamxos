# M29 – Härtung

Entwurf der Härtung gegen feindliche Eingaben aus dem Netz (ADR 0044):
kein Code aus Daten, eine Durchsicht jedes Netzwerk-Parsers mit den
Korrekturen, die sie ergab, und Fuzz-Tests im Host-Harness.

## Kein Code aus Daten

`paging_harden(info, code_end, image_end)` in `kernel/paging.tmxl`
läuft in `kmain` direkt nachdem Seite 0 ausgeblendet ist:

1. Es braucht NX (Bit 20 von EDX bei CPUID `0x80000001`, gelesen von
   der `asm proc` `paging_cpu_has_nx` (seit M85c in `arch_mmu_no_exec` von `kernel/arch/x86/mmu.tmxl`)) und setzt `EFER.NXE` (MSR
   `0xC0000080`, Bit 11). Ohne NX ändert es nichts, und der Start sagt
   `kernel: no NX on this cpu`.
2. `paging_flags` setzt `PAGE_NO_EXEC` auf jede Seite des nutzbaren RAM
   in der Speicherkarte und auf die Daten des Kernels vom Codeende bis
   `kernel_end` (der UEFI-Loader meldet den Bereich des Kernels als
   reserviert). Ganze 2-MiB-Seiten ändern sich an Ort und Stelle,
   andere werden in 4-KiB-Seiten geteilt.
3. Es löscht `PAGE_NO_EXEC` von `KERNEL_LOAD` bis zur Seite nach
   `code_end` und `PAGE_WRITE` auf den Seiten, die ganz darunter liegen.
4. Es setzt `CR0.WP` (`paging_set_wp` (seit M85c `arch_mmu_write_protect`)) und lädt `cr3` neu.

`code_end` ist die Adresse einer Zeichenkette in `kmain`: Der Seed und
der Compiler in TamXL schreiben den Code, dann jede Zeichenkette und
eingebettete Datei, dann die initialisierten Statics, dann bss, also
hält jede Seite unter einer Zeichenkette nur Code und Konstanten.
Höchstens die Seite mit der Zeichenkette bleibt zugleich beschreibbar
und ausführbar. Nachdem der Run-Bereich belegt ist, macht
`paging_allow_exec` ihn wieder ausführbar; Programme von `run` und
`test` werden dort hinein übersetzt und dort aufgerufen. Reservierter
Speicher, ACPI-Tabellen, die UEFI-Runtime-Dienste und Gerätespeicher
behalten ihre Abbildung.

Der Selbsttest `nx` (in `kernel/main.tmxl`) schreibt ein `ret` in einen
frischen Frame und ruft ihn über `nx_call` auf. Der Seitenfehler kommt
bei `exception_report` an, das `exception_probe_at` gleich `cr2` sieht,
aus dem Aufruf zurückkehrt, wie es das `ret` täte (`rip` vom Stack,
`rsp` plus 8), und `exception_probe_hit` setzt. Danach prüft er mit
`paging_flags_of`, dass der eigene Code des Selbsttests (`nx_here`)
ausführbar und schreibgeschützt ist und ein Static beschreibbar und
nicht ausführbar.

## Die Durchsicht und ihre Korrekturen

Drei Durchsichten haben jede Länge, die ein Paket trägt, bis zu dem
Kopieren oder Indizieren verfolgt, das sie bestimmt: den IP-Stack mit
den Empfangswegen der Treiber, HTTP, WebSocket, base64, das
Desktop-Protokoll, TLS und X.509, und SSH mit scp und SFTP. Keine fand
einen Zugriff außerhalb der Grenzen. Sie fanden Wege, einen Platz zu
belegen oder den Server umsonst arbeiten zu lassen, die nun geschlossen
sind:

- SSH: Eine Sitzung, die nach `SSH_LOGIN_TICKS` (60 s) nicht angemeldet
  ist, endet; mehr als `SSH_MAX_PROBES` Schlüsselproben ohne Signatur
  beenden die Sitzung; Kanaldaten über das Fenster hinaus beenden sie,
  statt abgeschnitten zu werden.
- Desktop: Eine Raw-Nachricht, länger als der Eingabepuffer, und ein
  WebSocket-Rahmen, der nie zerlegt werden kann (`ws_frame_bad`:
  reservierte Bits, eine 64-Bit-Länge, mehr als der Puffer), schließen
  die Verbindung; ein neuer Anmeldename bei offener Herausforderung
  zählt als Fehlversuch.
- TCP: Ein Reset zählt nur bei `rcv_nxt`, einer woanders im Fenster
  bekommt ein ACK (RFC 5961); die MSS der Gegenseite hat die Untergrenze
  `TCP_MIN_MSS` (64).
- UDP: Das Echo antwortet nur auf Datagramme an diesen Rechner.
- scp: Eine Fehlerzeile behält ihren Zeilenumbruch, wie lang der Name
  auch ist, und eine Steuerzeile über 128 Bytes lässt die Sitzung
  scheitern.
- SFTP: `FSETSTAT` mit einer Größe über ein zum Lesen geöffnetes Handle
  wird abgelehnt.

## Fuzz-Tests

Jeder Test verändert gültige Eingaben mit einem festen
xorshift64-Startwert: gekippte Bits, überschriebene Bytes, gekürzte und
verlängerte Eingaben und Längenfelder an ihren Grenzen. Vor jedem
Aufruf folgen der Eingabe 64 Bytes `0xA5`, die danach unverändert sein
müssen.

- `kernel/net/tests/fuzz_net_test.tmxl` – ARP-, ICMP-, UDP-, DHCP- und
  TCP-Rahmen durch `eth_input`, die meisten mit neu berechneten
  Prüfsummen, Verbindungen aus echten Handshakes, `dhcp_parse` und
  `tcp_parse_mss`. Er prüft die Längen gesendeter Rahmen, die
  Invarianten der TCP-Ringe und der Bereiche außer der Reihe,
  Untergrenzen, wie oft jeder Weg erreicht wurde, und am Ende ein
  korrektes Echo.
- `kernel/net/tests/fuzz_web_test.tmxl` – `http_parse_request`,
  `ws_parse_frame` und `ws_frame_bad`, `base64_decode`, die
  Nachrichten-, Raw- und WebSocket-Behandlung des Desktops in jedem
  Anmeldezustand und TLS: ClientHellos in zufälligen Stücken, das
  Finished des Clients und Records nach einem Handshake, aus
  gespeicherten Abzügen des Servers.
- `kernel/ssh/tests/fuzz_ssh_test.tmxl` – die Paketschicht im Klartext
  und verschlüsselt, der Wire-Leser, KEXINIT und ECDH_INIT, die
  scp-Befehlszeile und eine Empfangssitzung und jede SFTP-Anfrage. Er
  fand, dass `ssh_packet_recv` die Länge eines abgelehnten Pakets
  behielt; der Nachweis bleibt im Test.

Sie laufen in etwa einer Sekunde je Test auf dem Entwicklerrechner und
in zwei bis drei Sekunden auf TamXOs, innerhalb der 10 s von `test`.

## Hinweise aus späteren Runden

- Nichts darf in Code- oder Zeichenketten-Bytes schreiben; auf den
  Seiten unter `code_end` löst ein solches Schreiben unter `CR0.WP`
  einen Fehler aus.
- Jeder Fuzz-Test bleibt auf TamXOs unter etwa 3 s, damit er deutlich
  innerhalb der 10 s von `test` bleibt.
- Eine Änderung an Paging oder dem frühen Start läuft auf `tamxos-next`
  einmal auch über SeaBIOS (eine Datei `/data/firmware` mit `bios`):
  Unter UEFI meldet der Loader den Bereich des Kernels als reserviert,
  unter dem BIOS ist er nutzbares RAM, und ein Fehler dort, bevor die
  Handler arbeiten, ist ein Triple Fault, der die Instanz mitnimmt.
