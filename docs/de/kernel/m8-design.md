*Deutsche Fassung von [docs/kernel/m8-design.md](../../kernel/m8-design.md); das englische Original ist maßgeblich.*

# M8-Entwurf – Secret-Werte und die Korrektur schmaler Lokale

M8 fügt Seed und Port das dritte nominale Label `secret` hinzu (ADR 0013),
behebt in beiden Code-Generatoren das Problem veralteter oberer Bytes bei
schmalen Lokalen und markiert den kryptografischen Code. Es gelten die
Grundregeln aus `docs/kernel/m1-design.md`. Seed und Port müssen für dieselben
Quellen weiterhin dasselbe Image erzeugen; alles, was den erzeugten Code
ändert, ändert sich in beiden Compilern auf dieselbe Weise.

## Syntax (Seed: Lexer und Parser; Port: `lexer.tmxl`, `parser.tmxl`)

- Neues Schlüsselwort `secret` (Schlüsselwort Nummer 33 in `token.tmxl`, nach
  `handler`).
- Typen: `secret T`, wobei `T` ein Ganzzahltyp oder `bool` ist (`secret` auf
  etwas anderes angewandt ist ein Checker-Fehler „secret applies to integer
  and bool types“); `secret@T` ist ein Zeigertyp: der Space `mem` mit dem
  Element `secret T` (`secret@u8` und `@secret u8` bezeichnen also denselben
  Typ, und die Anzeigeform ist `secret@u8`). Im AST ist der Qualifizierer ein
  Typknoten `T_SECRET` mit `a` = dem inneren Typknoten (Port) bzw.
  `TypeExpr::Secret(Box<TypeExpr>)` (Seed); `secret@T` wird als
  `Ptr(Mem, Secret(T))` geparst.

## Typen (Seed `types.rs`; Port `types.tmxl`)

- Seed: `Type::Secret(Box<Type>)`, das `Int` oder `Bool` umschließt;
  `is_value`, `is_int`, `int_kind`, `width`, `size`, `view` und
  `is_big_endian` sehen hindurch; `display` gibt `secret u8` aus, und
  `Ptr(Mem, Secret(t))` gibt `secret@t` aus. Die Gleichheit bleibt
  strukturell, sodass sich `secret u64` und `u64` unterscheiden.
- Port: `TY_SECRET` mit `elem` = der Typ-ID des inneren Typs, wie die
  anderen internalisiert; dieselben Helfer sehen hindurch; `diag_type` gibt
  dieselben Formen aus.

## Checker-Regeln (Seed `sema.rs`; Port `check.tmxl`)

- `resolve_type`: `secret T` verlangt einen Ganzzahl- oder `bool`-Innentyp;
  `secret@` eines Big-Endian-Ablagetyps wird wie bei `port@` zurückgewiesen.
- Loads: Ein Place mit dem Elementtyp `secret T` hat den Typ `secret T`
  (ergibt sich aus dem Elementtyp). `&place` eines Secret-Elements liefert
  `Ptr(Mem, Secret(T))`.
- Fortpflanzung in `check_binary`, `Unary`, `Cast`: Ist ein Operand secret,
  ist das Ergebnis secret (Vergleiche liefern `secret bool`); die
  Verträglichkeitsprüfung zwischen den beiden Operanden vergleicht die
  einfachen Typen (ein `secret u64` und ein `u64` dürfen addiert werden).
  `Trust` entfernt das Label und zählt eine Deklassifizierung
  (`declassify_count` in `Checked`; `check_declassify_count()` im Port).
- Fehler (Texte wörtlich): Bedingung von `if`/`while` secret → „secret
  values cannot steer control flow“; Grenze von `for` secret → „secret
  values cannot bound a loop“; Index secret → „secret values cannot index
  memory“; `/` oder `%` mit einem Secret-Operanden → „division by or of a
  secret value is not constant-time“; Argument `secret T` für Parameter `T` →
  „expected T, found secret T“ (der gewöhnliche Verträglichkeitsfehler);
  `return` eines Secret-Werts aus einem einfachen Ergebnis → derselbe Text;
  `not` eines `secret bool` ist in Ordnung und secret.
- Erlaubt und gezählt: das Zuweisen oder Binden eines Secret-Werts an einen
  einfachen Place (`secret_stores`) und das Übergeben von `secret@T` an einen
  `@T`-Parameter (`secret_escapes`, wie `frame_escapes`). Ein einfacher Wert
  darf ohne Zählung in einen Secret-Place oder -Parameter.
- Konstantenfaltung: Ein Secret-Literal kann nicht entstehen (Literale sind
  einfach); die Faltung über Secret-Operanden ist erlaubt und behält das
  Label.
- Der Build-Bericht gibt `checker: N secret values declassified, M
  secret stores, K secret pointers handed to plain pointers` aus, wenn
  einer der Werte nicht null ist; `check` und `build` der Shell geben
  dieselbe Zeile aus.

## Code-Generator (beide)

- `Secret` ist unsichtbar: Jedes Matching auf einen Typ entfernt es zuerst
  (Seed: ein Helfer `plain(&Type) -> &Type`; Port: `ty_plain(id)`). Die
  erzeugten Bytes eines markierten Programms sind gleich denen des
  unmarkierten.
- Korrektur schmaler Lokale (Seed `codegen.rs` `gen_stmt` Assign, Port
  `gen.tmxl`): Ist das Ziel von `<-` ein Lokal (`NameRef::Local`), schreibt das
  Speichern den vollen 64-Bit-Slot (`mov [rbp-x], rax`) statt der schmalen
  Breite, sodass spätere 64-Bit-Loads den normalisierten Wert sehen.
  Parameter sind nicht zuweisbar; Statics behalten ihre deklarierte Breite.
  Die erwarteten Bytes in `gen_test.tmxl` für Schnipsel mit Zuweisung an
  schmale Lokale werden aus dem korrigierten Seed neu erzeugt, und ein neuer
  Ausführungstest prüft, dass `var c: i32 =
  0x7FFFFFFF; c <- c + 1; (c < 0)` wahr ist.

## Tests

- Seed: `sema_tests.rs` erhält Fälle für jede obige Regel und die Zähler;
  `host_tests.rs` führt ein markiertes Programm aus, das mit Secret-Werten
  rechnet und das Ergebnis deklassifiziert; der Fall schmaler Lokale läuft
  auf dem Host.
- Port: `check_test.tmxl` spiegelt die Sema-Fälle; `front_test.tmxl` deckt das
  Schlüsselwort und die beiden Typsyntaxen ab; der Differenzvergleich mit dem
  Seed über den Kernel und alle Tests muss identisch bleiben (Typen, Zähler,
  Knotenannotationen) – er wird wie in M6b dringend empfohlen.
- Handbuch: `docs/language/types.md`, `checker.md`, `expressions.md`,
  `lexical.md` (Schlüsselworttabelle), `grammar.md` und `overview.md` erhalten
  die `secret`-Fakten; `codegen.md` verliert das bekannte Problem des
  schmalen Lokals und dokumentiert das Speichern in voller Breite. Die
  deutschen Seiten folgen.

## Den Krypto-Code markieren (Lead, nachdem beide Compiler `secret` akzeptieren)

Der Schlüssel von `chacha20_block`/`chacha20_xor*`, der Schlüssel von
`poly1305_mac`, der Skalar von `x25519` und `x25519_base`, der Seed von
`ed25519_sign`, das Shared Secret und die abgeleiteten Schlüssel in
`kex.tmxl`, die Paketschlüssel in `packet.tmxl` und der Vergleich des
Poly1305-Tags. Jeder Fehler, den der Checker bei der Umstellung meldet, wird
mit seiner Ursache festgehalten; das Ergebnis geht in die Roadmap.

## Markierungsprotokoll

Der Krypto-Code wurde markiert, nachdem beide Compiler `secret` akzeptierten.
Vorgehen: die oben genannten Eingaben markieren, den Checker laufen lassen
(`tamxlc check` je Modul, `tamxlc build` für den Kernel), die Meldung notieren,
beheben, erneut laufen lassen. Der erste Fehler beendet eine Übersetzung,
daher kamen die Meldungen nacheinander. Reihenfolge: `chacha20.tmxl`,
`poly1305.tmxl`, `x25519.tmxl`, `ed25519.tmxl`, dann `packet.tmxl` und `kex.tmxl`
über den Kernel-Build, dann die Host-Tests. Die Zeilennummern sind die der
Datei zum Zeitpunkt der Meldung.

Angewandte Labels:

- `chacha20.tmxl`: Der `key` von `chacha20_block`, `chacha20_xor` und
  `chacha20_xor_ietf` ist `secret@u8`.
- `poly1305.tmxl`: Der Schlüssel und das Tag von `poly1305_mac` sind
  `secret@u8`. Das neue `poly1305_verify(key: secret@u8, data: @u8, len: u64,
  expected: @u8) -> bool` berechnet das Tag in ein `[secret u8; 16]`,
  verknüpft die Byte-Differenzen per ODER in ein `secret u64` und
  deklassifiziert einmal.
- `x25519.tmxl`: Der Skalar von `x25519` und `x25519_base` ist `secret@u8`, die
  geklemmte Kopie ist `z: [secret u8; 32]`, `sel25519` nimmt `b: secret i64`.
- `ed25519.tmxl`: Der Seed von `ed25519_sign` und `ed25519_public_key` ist
  `secret@u8`; der expandierte Schlüssel `d`, die Nonce `r` und der
  Akkumulator `x` von S = r + h·a sind Secret-Arrays; der Skalar von
  `ed25519_scalarmult` und `ed25519_scalarbase` ist `secret@u8`;
  `ed25519_cswap` nimmt `b: secret
  i64`. `ed25519_expand` bleibt einfach (seine Zeiger sind gezählte
  Übergaben).
- `kex.tmxl`: `KexState.ephemeral` und `shared` sind `[secret u8; 32]`,
  `key_c2s` und `key_s2c` sind `[secret u8; 64]`; `kex_derive_key` schreibt
  über `out: secret@u8`. Der Host-Seed bleibt ein eingebettetes `str` und
  wird mit `trust secret@u8` übergeben.
- `packet.tmxl`: `recv_key`, `send_key` und `ssh_pkt_poly_key` sind `[secret
  u8; 64]`; die Tag-Prüfung ruft `poly1305_verify` auf.
- `ssh.tmxl` braucht keine Änderung: Seine beiden `mem.copy`-Aufrufe der
  abgeleiteten Schlüssel in den Paketzustand sind gezählte Übergaben.

### Meldungen im Kernel

| # | Ort | Meldung | Ursache | Art | Lösung |
| --- | --- | --- | --- | --- | --- |
| 1 | `x25519.tmxl:184` | `expected i64, found secret i64` | das Leiterbit `r`, aus `z` genommen, an `sel25519` übergeben | Label-Konflikt | `sel25519(p, q, b: secret i64)`; der Rumpf tauscht bereits mit einer Maske |
| 2 | `ed25519.tmxl:101` | `expected i64, found secret i64` | das Skalarbit, an `ed25519_cswap` übergeben | Label-Konflikt | `ed25519_cswap(p, q, b: secret i64)` |
| 3 | `ed25519.tmxl:293` | `expected secret@u8, found frame@u8` | `ed25519_verify` benutzt den öffentlichen Hash `h` als Skalar von `ed25519_scalarmult` | Übergabe mit `trust` gelöst (öffentlich in secret) | `trust secret@u8 &h[0]` |
| 4 | `ed25519.tmxl:295` | `expected secret@u8, found @u8` | `ed25519_verify` übergibt die öffentliche S-Hälfte an `ed25519_scalarbase` | Übergabe mit `trust` gelöst (öffentlich in secret) | `trust secret@u8 &sig[32]` |
| 5 | `packet.tmxl:95` | `expected secret@u8, found frame@u8` | das neu berechnete Tag ging in ein einfaches Lokal, das Zeile 96 mit dem `bytes_equal` mit vorzeitigem Ausstieg verglich | echtes Konstrukt mit variabler Laufzeit, über das Label des Tags gefunden | `poly1305_verify` ersetzt das Lokal, `poly1305_mac` und `bytes_equal` |
| 6 | `packet.tmxl:154` | `expected secret@u8, found @u8` | der Sendepfad schreibt das Tag direkt in das ausgehende Paket | Übergabe mit `trust` gelöst (öffentlich in secret) | `trust secret@u8 &b[4 + packet_len]`; das Tag geht auf die Leitung |
| 7 | `kex.tmxl:77` | `expected secret@u8, found @u8` | der eingebettete Host-Seed für `ed25519_public_key` | Übergabe mit `trust` gelöst (eingebetteter Schlüssel) | `trust secret@u8 &kex_host_seed.bytes[0]` |
| 8 | `kex.tmxl:191` | `secret values cannot steer control flow` | die Prüfung des Shared Secrets auf lauter Nullen verzweigte bei jedem Byte | echtes Konstrukt mit variabler Laufzeit | ODER in ein `secret u8`, eine Deklassifizierung des Befunds |
| 9 | `kex.tmxl:200` | `expected secret@u8, found @u8` | der eingebettete Host-Seed für `ed25519_sign` | Übergabe mit `trust` gelöst (eingebetteter Schlüssel) | `trust secret@u8 &kex_host_seed.bytes[0]` |

Zu 5: Mit nur dem als `[secret u8; 16]` neu markierten Tag-Lokal ließ der
Checker Zeile 96 durch – es zählte als ein weiterer an das `@u8` von
`bytes_equal` übergebener Secret-Zeiger – und hielt erst bei Meldung 6 an.
Der Vergleich wurde nur gefunden, weil `poly1305_mac` sein Tag als secret
deklariert, sodass der einfache Puffer nicht mehr passte.

### Meldungen in den Host-Tests

| # | Ort | Meldung | Ursache | Lösung |
| --- | --- | --- | --- | --- |
| T1 | `chacha_test.tmxl:218` | `expected secret@u8, found @u8` | `poly_case` übergibt seinen einfachen `key` an `poly1305_mac` | `poly_case(key: secret@u8, ...)` |
| T2 | `chacha_test.tmxl:218` | `expected secret@u8, found @u8` | das einfache Static `tag` als Tag-Ausgabe | `tag: [secret u8; 16]` |
| T3 | `chacha_test.tmxl:224` | `expected secret@u8, found @u8` | der einfache Testschlüssel `key_seq` | `key_seq`, `key_80`, `zero_key` secret |
| T4 | `chacha_test.tmxl:248` | `expected secret@u8, found @u8` | der Poly1305-Testschlüssel `key_252` | `key_252`, `key_r1`, `key_r1_r8`, `key_r2`, `key_r2_sff` secret |
| T5 | `chacha_test.tmxl:269` | `expected secret@u8, found @u8` | der aus dem Block in `out` genommene Einmalschlüssel | `out: [secret u8; 64]` |
| T6 | `x25519_test.tmxl:66` | `expected secret@u8, found @u8` | der Skalar aus RFC 7748 | die vier privaten Skalare secret |
| T7 | `x25519_test.tmxl:70` | `expected secret@u8, found @u8` | der Iterationsfall benutzt den öffentlichen Punkt 9 als Skalar | ein eigenes `k_nine: [secret u8; 32] = [9]` |
| T8 | `x25519_test.tmxl:98` | `expected secret@u8, found @u8` | der In-place-Fall benutzt einen Puffer als Skalar und Ausgabe | `buf: [secret u8; 32]` |
| T9 | `ed25519_test.tmxl:74` | `expected secret@u8, found @u8` | der Seed aus RFC 8032 | die drei Seeds secret |

Alle Test-Meldungen waren Label-Konflikte an Aufrufstellen; keine brauchte
`trust`. `chacha_test.tmxl` führt nun außerdem `poly1305_verify` auf jedem
Poly1305-Vektor aus und prüft, dass ein Tag mit umgedrehtem ersten oder
letzten Byte abgelehnt wird (Fall 22); `packet_test.tmxl` deckt es über das
manipulierte Paket ab (Fall 14).

### Ergebnis

Kernel: 9 Meldungen – 2 echte Konstrukte mit variabler Laufzeit (der
MAC-Vergleich und die Nullprüfung des Shared Secrets), 2 Helfer-Parameter,
die als secret deklariert werden mussten, und 5 mit `trust` gelöste
Übergaben (3 öffentliche Werte, die in einen Secret-Zeigerparameter
eingehen, 2 für den eingebetteten Host-Seed). Der Körper- und Leitercode im
Stil von TweetNaCl lief bis auf die beiden Swap-Parameter unverändert durch.

Build vor der Markierung:

```
kernel: 1262 procedures, 476 statics, text 431241 bytes, blob 471344 bytes, bss 54327872 bytes, 63 trust casts
checker: 519 frame@ pointers handed to mem@ parameters
```

Build nach der Markierung:

```
kernel: 1263 procedures, 476 statics, text 431389 bytes, blob 471488 bytes, bss 54327872 bytes, 70 trust casts
checker: 517 frame@ pointers handed to mem@ parameters
checker: 2 secret values declassified, 2 secret stores, 36 secret pointers handed to plain pointers
```

- Die 2 Deklassifizierungen: der Nullbefund in `kex_ecdh_reply` und das
  Differenzwort in `poly1305_verify`.
- Die 2 Secret-Stores: `sel25519` schreibt die getauschten Limbs in die
  einfachen Körperelemente zurück.
- Die 36 Übergaben: 13 in `poly1305_mac` (9 Schlüssel-Loads und 4
  Tag-Stores über `poly1305_load32` und `poly1305_store32`), 1 in
  `chacha20_block` (`chacha20_load32`), 8 in `ed25519.tmxl` (`ed25519_expand`
  mit je zwei Zeigern aus jedem seiner zwei Aufrufer, SHA-512 über `d` und
  in `r`, `ed25519_reduce` von `r`, `ed25519_mod_l` von `x`), 8 in `kex.tmxl`
  (dreimal `wire_write_mpint` des Shared Secrets, zweimal SHA-256 hinein und
  einmal `wire_write_bytes` des abgeleiteten Schlüssels, `random_bytes` in
  den ephemeren Schlüssel, die Ausgabe von `x25519` in `shared`), 2 in
  `packet.tmxl` (der Poly1305-Schlüssel aus `chacha20_block`), 4 in `ssh.tmxl`
  (die zwei `mem.copy` der abgeleiteten Schlüssel).
- Trust-Casts +7: die 5 Übergaben aus der Tabelle und die 2
  Deklassifizierungen. Frame-Escapes -2: Der Hash in `ed25519_verify` geht
  jetzt über `trust`, und das Tag-Lokal von `ssh_packet_recv` zog in
  `poly1305_verify` um.

Image: Die markierten Quellen, mit entferntem `secret` und
`trust secret@u8` gebaut, ergeben ein byteidentisches Image und eine
identische Map, die Labels erzeugen also keinen Code. Gegenüber dem Build vor
der Markierung unterscheiden sich drei Prozeduren: `poly1305_verify` ist neu
(192 Bytes), `ssh_packet_recv` ist 42 Bytes kürzer (ein Aufruf statt
`poly1305_mac` und `bytes_equal`), und `kex_ecdh_reply` ist 2 Bytes kürzer
(die Constant-Time-Nullprüfung). Alle anderen Prozeduren behalten ihre
Größe; der Text wächst um 148 Bytes.

### Bewertung

Was das Label gefunden hat: die zwei Stellen, an denen ein Secret-Wert den
Kontrollfluss steuerte, eine direkt (die Nullprüfung) und eine über einen
Label-Konflikt (das Tag). Beide sind klassisch: Ein MAC-Vergleich mit
vorzeitigem Ausstieg ist ein Lehrbuch-Timing-Orakel, und eine Verzweigung je
Byte des Shared Secrets zeigt, welche Bytes null sind. Außerdem ließ es die
beiden Swap-Helfer ihr Maskenargument als secret deklarieren; seither
prüft der Checker, dass die Skalarbits der X25519-Leiter und der
Ed25519-Double-and-add-Schleife nichts als die Swap-Masken erreichen – keine
Verzweigung, keinen Index und keine Division auf ihnen.

Was es nicht finden kann:

- Das Label geht bei einem Store in unmarkierten Speicher verloren.
  `sel25519` schreibt die getauschten Limbs in einfache `@i64`-Körperelemente,
  sodass die Körperarithmetik hinter der Leiter (`gf25519_mul`, `car25519`,
  `inv25519`, `pack25519`) ungeprüft ist. Das Lesen zeigt, dass sie auf Daten
  verzweigungsfrei ist; der Checker beweist es nicht.
- Übergaben von Secret-Zeigern an einfache Helfer werden gezählt, nicht
  zurückgewiesen. In ChaCha20 und Poly1305 endet das Label beim ersten Load
  (`chacha20_load32`, `poly1305_load32`), weil diese Helfer Schlüssel und
  Nonce bzw. Nachricht gleichermaßen bedienen und ein Zeigerparameter nicht
  beides sein kann; die Rümpfe von Chiffre und MAC sind ungeprüft. Der
  MAC-Vergleich wurde nur gefunden, weil `poly1305_mac` ein Secret-Tag
  deklariert: Wäre das Tag `@u8` geblieben, wäre `bytes_equal` als eine
  weitere gezählte Übergabe durchgegangen. Dieselbe Regel verbirgt ein
  verbleibendes Leck: `wire_write_mpint` entfernt die führenden Nullbytes des
  Shared Secrets in einer datenabhängigen Schleife und verzweigt auf dessen
  oberstem Bit (drei Aufrufstellen in `kex.tmxl`). Die mpint-Kodierung von K
  ist durch den SSH-Schlüsselaustausch vorgeschrieben, und die gehashte
  Länge hängt davon ab; ein Constant-Time-Kodierer würde das Leck daher
  verkleinern, ohne es zu beseitigen. Es bleibt offen.
- Das genaue Zeigerabgleichen macht aus öffentlichen Daten, die in einen
  Secret-Parameter eingehen, ein `trust` (3 der 5 Kernel-Trusts). Diese
  Richtung kann keine Laufzeit verraten, aber `trust secret@u8` auf einem
  Ausgabepuffer (`packet.tmxl:154`) lässt den Aufgerufenen außerdem Secret-Werte
  in Speicher schreiben, den der Aufrufer als einfach liest, ohne dass ein
  Secret-Store gezählt wird.

Soll die Übergaberegel zum Fehler werden? So nicht: 33 der 36 Übergaben
gehen an Helfer, die auf diesen Daten Constant-Time sind (SHA-2, `mem.copy`,
`random_bytes`, Ausgabepuffer, die gemeinsamen Load-Helfer, die
Skalarreduktion), und ein Fehler würde doppelte Helfer oder etwa 33 weitere
`trust`-Casts bedeuten. Er sollte in einer späteren Runde zusammen mit einem
label-polymorphen Zeigerparameter zum Fehler werden – einem, der `@T` und
`secret@T` annimmt und im Helfer als secret geprüft wird. Die Load-Helfer,
SHA-2, `mem.copy` und die Wire-Writer würden ihn deklarieren; eine Übergabe
an einen Helfer, der das nicht tut, würde zurückgewiesen. Das würde
`wire_write_mpint` an seinen drei Aufrufstellen und den MAC-Vergleich ohne
Hilfe des Tag-Labels markieren und die Trusts „öffentlich in secret“
beseitigen.
