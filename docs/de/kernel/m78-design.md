# M78 – Ein Tonbaukasten für Programme (0.72.0)

`lib/audio`, ein Mischer und ein FM-Synthesizer für Programme: Die
Entscheidung ist ADR 0109; diese Seite beschreibt, wie sie gebaut sind.

## Der Mischer (`lib/audio/mix.tmxl`)

- **Records.** `AmVoice` hält eine Stimme: `data`, `len` in Samples,
  `pos` und `step` in 16.16, `format` (`AM_U8` mit 128 als Stille,
  `AM_S16` in Little Endian), `left` und `right` (`AM_UNITY` 256 spielt
  ein Sample in seiner eigenen Lautstärke), `handle`, `looping` und
  `busy`. `AudioMix` hält `AM_VOICES` 16 davon, wie viele benutzt werden
  (`voices`), das nächste Handle, die Ziele, die spielen (`dest`), den
  Start der Uhr (`start_ms`), die gesendeten Frames (`frames`), die
  Summen `acc` (links und rechts von `AM_FRAMES` 4096 Frames) und die
  Bytes `out`.
- **Abspielen.** `am_init(m, voices)`; `am_start(m, dest)` öffnet
  `sys_audio_start_to(48000, 2, dest)`, `am_stop` schließt es.
  `am_voice` gibt eine freie Stimme oder die belegte mit dem ältesten
  Handle; `am_play_on(m, i, data, len, format, step, left, right,
  looping)` spielt auf Stimme i und gibt das neue Handle zurück;
  `am_play(m, data, len, format, rate, vol, pan)` nimmt `am_voice`,
  `am_step(rate)` (`rate << 16 / 48000`) und `am_pan`, dessen
  Verstärkungen für ein Panorama von 0 bis 256 links `vol * min(256,
  (256 - pan) * 2) / 256` und rechts `vol * min(256, pan * 2) / 256`
  sind, in der Mitte beide voll. `am_find`, `am_playing`,
  `am_set_gains`, `am_set_step`, `am_silence` und `am_silence_all`
  wirken auf ein Handle, zu dem eine neu vergebene Stimme nicht mehr
  passt.
- **Mischen.** `am_mix(m, n)` leert die Summen von n Frames und addiert
  das Sample jeder belegten Stimme (`am_sample`: `(b - 128) << 8` oder
  der vorzeichenbehaftete 16-Bit-Wert) mal ihre Verstärkungen `>> 8`;
  eine Stimme hinter ihrem Ende springt mit `pos % (len << 16)` zurück
  oder endet. `am_send(m, n)` begrenzt die Summen in `out` und ruft
  `sys_audio_put` mit `n * 4` Bytes auf; die Frames zählen auch ohne Ziel
  weiter.
- **Die Uhr.** `AM_LEAD_MS` ist 60. `am_due_at(m, now_ms)` ist `(now_ms + AM_LEAD_MS) * 48000
  / 1000` weniger die gesendeten Frames, höchstens `AM_FRAMES`; liegt sie
  mehr als zweimal den Vorlauf zurück, setzt sie `frames` auf `now_ms`
  und mischt einen Vorlauf (M100, [m100-design.md](m100-design.md)). `am_due` nimmt `sys_uptime_ms` seit `am_start`;
  `am_pump` ist `am_due`, `am_mix`, `am_send`.

## Der Synthesizer (`lib/audio/opl.tmxl`)

Er ist nach dem dokumentierten Verhalten des Chips geschrieben, ohne
Code eines bestehenden Emulators, da der Baukasten wie ganz `lib/` unter
MIT steht; seine Tabellen werden aus ihren Formeln berechnet. Er hat
keinen Rhythmusmodus: Von Register 0xBD nimmt er nur die beiden Tiefen.

- **Records.** `OplOp` hält einen Operator: `phase` (der 10-Bit-Index
  der Welle über 22 Bit Bruchteil, `OPL_PHASE_SHIFT`, auf 32 Bit
  gehalten), `inc`, `env` (die Dämpfung in 1/65536 Schritten von
  0,1875 dB, 0 bis `OPL_ENV_MAX` 511), `stage` (`OPL_OFF`, `ATTACK`,
  `DECAY`, `SUSTAIN`, `RELEASE`), die letzten beiden Ausgaben für die
  Rückkopplung, die Registerfelder `am`, `vib`, `egt`, `ksr`, `mult`,
  `ksl`, `tl`, `ar`, `dr`, `sl`, `rr`, `ws` und die abgeleiteten
  `ksl_att` und `rof`. `OplChan` hält zwei Operatoren, `fnum`, `block`,
  `key`, `fb` und `cnt`; `Opl` neun Kanäle, `wse`, die Tiefen von Tremolo
  und Vibrato und die Stellung beider.
- **Register.** `opl_write(p, reg, val)`: 0x01 Bit 5 die Wellenwahl,
  0xBD Bits 7 und 6 die Tiefen, 0x20, 0x40, 0x60, 0x80 und 0xE0 plus ein
  Operator-Versatz (0 bis 5, 8 bis 13, 16 bis 21: Kanal `group * 3 +
  within % 3`, Operator `within / 3`) dessen Felder, 0xA0 bis 0xA8 und
  0xB0 bis 0xB8 Frequenznummer, Block und Taste, 0xC0 bis 0xC8
  Rückkopplung und Verbindung. Eine gedrückte Taste setzt die Phase
  beider Operatoren auf 0 und beginnt den Anstieg vom aktuellen Pegel;
  eine losgelassene beginnt das Ausklingen. `opl_reset` löscht alles.
- **Abgeleitete Werte.** `opl_update`: `inc = (fnum << block) * 2 * mult
  << 11 * 49716 / 48000`, die Frequenz des Chips `fnum * 49716 / 2 **
  (20 - block)` bei der Ausgaberate; `ksl_att` aus `opl_kslrom[fnum >> 6]
  << 2 - (8 - block) << 5`, nicht unter 0, verschoben um 8, 1, 2 oder 0
  für 0, 3, 1,5 und 6 dB je Oktave; `rof` die Tastenskalenzahl `block *
  2 + fnum Bit 9`, ganz mit KSR, ein Viertel ohne.
- **Hüllkurve.** `opl_rate_inc(r)` ist `(OPL_EG_BASE << (r >> 2)) * (4 +
  (r & 3)) >> 11` für die wirksame Rate `r = 4 * rate + rof`:
  `OPL_EG_BASE` 4562 ergibt die 39,3 s des Datenblatts von 0 bis 96 dB
  bei Rate 1 und 2,4 ms bei Rate 15, umgerechnet von 49716 Hz auf
  48 kHz. Der Anstieg nimmt je Sample `(level + 1) * inc / 6`, eine
  Exponentialkurve von etwa 0,07 der Zeit des Abfalls, und ist ab Rate
  60 sofort da; der Abfall steigt bis `16 * sl` Schritte (`sl` 15 ist
  496), wo ein `egt`-Operator hält und ein anderer mit der Rate des
  Ausklingens weitergeht; das Ausklingen endet bei 511 in `OPL_OFF`.
- **Operatoren.** `opl_wave(o, wse, idx, att)` spiegelt den Index in die
  Viertelwelle, addiert `att << 3` zu `opl_logsin` (`-log2(sin)` in
  1/256-Schritten) und wandelt die Summe mit `opl_exp` (`4096 * 2 ** (-i
  / 256)`) zurück, verschoben um ihre oberen Bits, höchstens 4095; Welle
  1 schweigt in der negativen Hälfte, Welle 2 klappt sie hoch, Welle 3
  behält nur die steigenden Viertel. `opl_att` addiert Hüllkurve,
  `4 * tl`, `ksl_att` und das Tremolo, höchstens 511.
- **Rechnen.** `opl_render(p, acc, n, gain)` bewegt das Tremolo
  (`OPL_AM_PERIOD` 12973 Samples, ein Dreieck bis 26 oder 5 Schritte)
  und das Vibrato (`OPL_VIB_PERIOD` 7869, ein Dreieck von -256 bis 256,
  das den Schritt um bis zu 1/128 oder 1/256 biegt) um ein Sample, dann
  für jeden Kanal mit einem klingenden Operator: den Modulator an seiner
  Phase plus seine Rückkopplung `(out0 + out1) >> (9 - fb)`, den Träger
  an seiner Phase plus der Ausgabe des Modulators für `cnt` 0 oder allein
  und zu ihr addiert für `cnt` 1. Die Summe der Kanäle mal `gain >> 8`
  geht auf beide Seiten von `acc`.

## Das Beispiel und der Kernel

`programs/fm.tmxl` öffnet ein Fenster, bittet um Rohtasten, setzt alle
neun Kanäle auf ein Instrument und spielt C4 bis E5 auf A bis `;`, die
Halbtöne auf W, E, T, Y, U, O, P, einen Kanal je gehaltener Taste; jede
Runde ruft `am_due`, `am_mix`, `opl_render` mit Verstärkung 512 und
`am_send` und schreibt `fm: sound …`, `fm: note <n>` und `fm: release
<n>` ins Log. `kernel/main.tmxl` bettet beide Dateien ein
(`kernel_audio_mix`, `kernel_audio_opl`) für `kernel_embed_fallback`.

## Tests

- Host: `kernel/tests/audio_test.tmxl`: eine Stimme in der Ausgaberate
  spielt jedes Sample einmal und endet, die halbe Rate zweimal,
  Panorama, vorzeichenbehaftete 16-Bit-Samples und eine Schleife, die
  älteste Stimme wird abgegeben, Begrenzen in Bytes, die Uhr mit Vorlauf
  und Stillstand; die Raten des Synthesizers, 440 Hz aus Frequenznummer
  580 in Block 4 bei vollem Pegel, eine Oktave je Block, die
  Verstärkung, ein Loslassen, das binnen Millisekunden verstummt, ein
  Abfall auf den tiefsten Haltepegel, ein Modulator, der die Welle
  ändert, die Halbsinuswelle, die additive Verbindung und ein Reset.
- Live: `apps-test` Abschnitt 8 startet `fm.tmxl`, hält über QMP A und
  J und findet die Noten 60 und 71 in dieser Reihenfolge gespielt und
  losgelassen.
