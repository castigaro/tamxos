*Deutsche Fassung von [docs/kernel/m7-design.md](../../kernel/m7-design.md); das englische Original ist maßgeblich.*

# M7-Entwurf – Entwickeln auf TamXOs

Nach M6 baut und installiert sich TamXOs selbst. M7 verlegt den täglichen
Arbeitskreislauf auf das System: Tests laufen auf TamXOs, mehrere Entwickler
(oder Skripte) können gleichzeitig angemeldet sein, und die Sprache erhält ein
vollständiges Handbuch auf Englisch und Deutsch. Es gelten die Grundregeln aus
`docs/de/kernel/m1-design.md`.

## Ziel

- `run <test.tmxl>` in der Shell kompiliert einen Test im Host-Stil (ein
  Programm mit `kmain(u: u64) -> u64`) von der Platte mit dem Compiler in
  TamXL, führt ihn im Kernel aus und gibt `result: N` aus, genau wie
  `tamxlc run` auf dem Entwicklungsrechner. `scripts/dev-test.ps1` lädt den Baum
  hoch und führt jeden Test unter `kernel/**/tests/` auf TamXOs aus.
- Der SSH-Server nimmt bis zu vier Sitzungen gleichzeitig an, jede mit eigener
  Shell oder eigener scp-Übertragung; `scripts/ssh-test.ps1` öffnet zwei
  Sitzungen nebeneinander und prüft, dass beide antworten.
- `docs/language/` ist eine vollständige Referenz von TamXL; `docs/de/`
  spiegelt jede Dokumentationsseite auf Deutsch (ADRs bleiben Englisch).

## Tests auf TamXOs ausführen (lead)

`kernel/tamxl/run.tmxl`:

```
proc run_program(root: @u8, len: u64) -> bool in any    -- loads, checks (kmain not required), generates with ENTRY_HOST into run_buf, relocates and calls the stub
proc run_result() -> u64 in any
```

Der Puffer `run_buf` ist ein Static von 192 MiB (der Container gibt der
Maschine 512 MiB): zuerst der Blob, dahinter das bss des Tests; ein Test, der
die Shell einbindet, trägt den Compiler, den Build und die Run-Puffer
selbst mit sich und braucht mehr als 100 MiB.
Relokationen werden mit der Adresse des Puffers gepatcht; der Stub wird über
ein Static mit Prozedurtyp aufgerufen, dessen Slot mit der Pufferadresse
überschrieben wird (`trust @u64`), wie es `gen_test.tmxl` tut. Der Test läuft auf
dem Kernel-Stack mit aktivierten Interrupts; er hat eigene Statics und kann die
des Kernels nicht erreichen, darf aber auch keine Hardware berühren (die
Host-Tests tun das nie). Die Shell gibt `checked: ...` und `result: N` aus oder
die Diagnose. Fehler innerhalb des Tests (ein Seitenfehler) enden wie jeder
andere im Exception-Handler des Kernels.

## Mehrere SSH-Sitzungen (agent A)

`kernel/ssh/ssh.tmxl` hält jeden sitzungsbezogenen Wert in `record SshSession`
(Paketzustand, Zustandsautomat, Kanal, Fenster, Eingabewarteschlange,
Shell-Ausgabepuffer, die `Shell` und die `ScpSession`, Rekey- und
Auth-Zähler, den Schlüsselaustausch-Zustand, der heute in Statics von `kex.tmxl`
lebt) und hält davon `SSH_MAX_SESSIONS = 4` in einem statischen Array.
`ssh_poll` nimmt an, solange ein Slot frei ist, und pollt jede aktive Sitzung;
ein fünfter Client wird sofort geschlossen. Der Zufallspool, der Host-Schlüssel
und der autorisierte Schlüssel bleiben global. `ssh_selftest` und die Zähler
funktionieren weiter. `scripts/ssh-test.ps1` ersetzt den Schritt „zweite
Sitzung abgewiesen“ durch: eine Sitzung halten (rohes TCP), in einer zweiten
`version` ausführen (muss antworten), eine dritte und vierte mit
`-tt`-Sitzungen öffnen, die `uptime` ausführen, und prüfen, dass die fünfte
abgewiesen wird. Der Exec-Schwanz, das Rekeying und die scp-Übertragungen
müssen ihre Tests weiter bestehen.

## Sprachhandbuch (agent B, Englisch; agent D, Deutsch)

`docs/language/` wird zu einer Referenz mit diesen Seiten, die jeweils für sich
stehen und von `overview.md` aus verlinkt sind (das zum Index und zur
einseitigen Tour wird): `lexical.md` (Zeichen, Kommentare, Token, Literale,
Zeilenumbrüche und Klammern, Schlüsselwörter), `grammar.md` (die vollständige
Grammatik in EBNF mit Rangfolge), `types.md` (Ganzzahlen, bool, `str`, Zeiger
mit Spaces, Records und Layout, Arrays, Prozedurtypen, Kontexte,
Big-Endian-Speicherung, `frame@`), `declarations.md` (`use`, `record`, `const`,
`static` und Initialisierer, `proc`, `asm proc`, `handler`, die Built-ins
`handler_stubs` und `kernel_end`), `statements.md` (Binden und Verändern,
Blöcke, `if`, Schleifen, `return`), `expressions.md` (Operatoren, Casts,
`trust`, `sizeof`, `embed`, Regeln der Konstantenfaltung), `checker.md` (was
der Checker durchsetzt: Spaces, Kontexte, Veränderlichkeit, Werttypen,
Literalzeiger, Frame-Ausbrüche, die Fehlertexte), `codegen.md`
(Aufrufkonvention, Stack-Frames, Laden und Speichern je Space, die
Einstiegs-Stubs, das Image-Layout), `intrinsics.md`, `asm.md` (der
Assembler-Dialekt), `tooling.md` (`tamxlc` auf dem Entwicklungsrechner, die
Shell-Befehle `parse`, `check`, `build`, `install`, `run` auf TamXOs,
Host-Tests) und `style.md` (die Konventionen des Projekts:
Ein-Satz-Kommentare, `_print`-Prozeduren, statische Puffer, Hooks für Tests).
Die maßgebliche Quelle ist der Compiler (`seed/src/lang/`, `kernel/tamxl/`);
jede Aussage wird gegen ihn geprüft, die Beispiele stammen aus dem Kernel und
kompilieren.

Die deutschen Seiten unter `docs/de/language/` folgen den englischen Seite für
Seite; `docs/de/` trägt außerdem `README.md`, `roadmap.md`,
`boot/protocol.md` und `kernel/*-design.md`.
