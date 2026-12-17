# M56a – Caches aus Frames

ADR 0077 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.38.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/memlevel.tmxl` | `mem_level_now` und `mem_grow_ok`, geteilte Wörter, die `mem_poll` schreibt; `mem_caches_grow`, `mem_caches_drop` |
| `kernel/memory.tmxl` | `mem_cache_bytes` (der Cache-Anteil des Grundwerts), die Frames der Caches in `mem_reserve` als frei gezählt, `MEM_CALM_TICKS` (30 s) |
| `kernel/fs.tmxl` | der Dateicache: `FsCacheEntry`, `fs_cache_dir`, `fs_cache_index`, `fs_cache_holds`, `fs_cache_mark`, `fs_cache_bytes_of`, `fs_cache_size`, `fs_cache_poll`, `fs_cache_shrink` |
| `kernel/fb.tmxl` | die Schattenkopie: `fb_shadow` als Zeiger, `fb_shadow_take`, `fb_shadow_give`, `fb_shadow_lend` für Host-Tests, `FbInfo.shadow` |
| `kernel/desktop.tmxl` | `desk_shadow_poll` einmal pro Sekunde; 32 Plätze, `desk_windows`, `desk_set_windows`, `Window.term` als Zeiger, `desk_term_take`/`desk_term_give` |
| `kernel/deskcore.tmxl` | 32 Shells als Zeiger, `desk_shell_take`, ein Ausgabe-Hook pro Platz |
| `kernel/main.tmxl` | das Ziel des Caches und die Plätze aus dem RAM; `fs_cache_poll` in `kernel_fs_poll` |
| `kernel/shell.tmxl` | eine Zeile `caches` in `mem`, die Größe des Caches in `df` |

## Der Dateicache

| Einträge | Wo |
| --- | --- |
| 0 bis 255 | die statische Basis, `fs_cache_data`, `fs_cache_tag`, `fs_cache_valid` |
| 256 bis n − 1 | je ein Frame, Tag und Frame in einem `FsCacheEntry` von 16 Bytes, 256 pro Seite, die Seiten in `fs_cache_dir` (1024, also 262144 Einträge, 1 GiB) |

Der Eintrag eines Blocks ist die Blocknummer seines Sektors, maskiert
mit n − 1. Das Ziel ist der Cache-Anteil des Grundwerts, ein Hundertstel
des RAMs von 4 MiB bis 1 GiB, weniger der Schattenkopie des Bildschirms,
abgerundet auf eine Zweierpotenz von Einträgen.

```
kernel_fs_poll (alle 100 ms, in fs)
  fs_cache_poll
    gelb oder schlechter   -> fs_cache_shrink: jeder Frame und jede Seite zurück, n = 256, alle Einträge geleert
    darf wachsen, n < Ziel -> bis zu 1024 Frames für die Einträge n .. 2n - 1, dann n = 2n
```

Ein größerer Cache lässt die alte Kopie eines Blocks an dem Eintrag
liegen, den der kleinere benutzte; dort schaut niemand nach, solange der
Cache größer ist, und das Schrumpfen leert die Basis, bevor sie wieder
benutzt wird. Schreibzugriffe gehen zuerst auf das Gerät und dann in den
Eintrag des Blocks, also verliert ein verworfener Cache nichts.

## Die Schattenkopie des Bildschirms

`fb_init` nimmt `Breite × Höhe × 4` Bytes zusammenhängender Frames des
Besitzers `cache` für die Kopie; misslingt das, lesen Lesezugriffe vom
Gerät. `desk_shadow_poll` (aus `desktop_tick`, einmal pro Sekunde) gibt
die Kopie bei Gelb zurück und nimmt sie wieder, sobald die Caches wachsen
dürfen und der Desktop den Bildschirm hat; dann zeichnet es den ganzen
Desktop neu, sodass die Kopie jeden Pixel hält.

Es wird keine Kopie genommen, solange der Desktop für einen
Viewer oder ein Handy im RAM liegt, wo `fb_read` das Bild selbst liest.
Ein Wechsel des Bildschirms (`fb_set_raw`) markiert die Kopie als
ungültig, behält aber ihre Frames; `fb_shadow_take` verwendet sie
wieder, wenn die neue Größe passt, und gibt sie sonst zurück, und
`fb_shadow_give` gibt sie auch dann bei Gelb zurück. Früher ging eine im
RAM genommene Kopie verloren, wenn der Desktop auf das Gerät
zurückkehrte: 3 MiB des Besitzers `cache`, die niemand hielt, und der
cache-test fand sie bei Rot. `fb_shadow_test` deckt das ab.

## Die Stufen

`mem_reserve` nimmt die freien Frames plus die Frames der Caches als
freien Speicher. Ein wachsender Cache nimmt Frames aus dem Cache-Anteil
des Grundwerts, also ändert sich keine Stufe mit ihm; bei Gelb geben die
Caches echte Frames an die Versprechen der Programme zurück. Was Programme nehmen dürfen,
zählt nur die echten freien Frames (`MemReserve.cache` wird in
`mem_for_programs` abgezogen, und `proc_mem_avail` liest `pmm`), also
rechnet eine Verbuchung nie mit einem Cache; Programme, die ihrer
Grenze nahe kommen, bringen die Stufe vorher auf Gelb, was die Caches
für sie frei macht. `mem_poll`
merkt sich, wann die Stufe grün wurde, und setzt `mem_grow_ok` nach
`MEM_CALM_TICKS`. Es veröffentlicht die Stufe und `mem_grow_ok` als
geteilte Wörter in `kernel/memlevel.tmxl`, da `fs` und `desk` die Uhr
nicht lesen können und die ruhige Zeit darum nicht selbst ausrechnen.

## Die Fenstertabelle

| Teil | Größe | Wann |
| --- | --- | --- |
| `desk_wins`, `desk_order` | 32 Plätze zu etwa 1 KiB | statisch |
| ein Terminal (`Term`) | 79 Frames, 322 KiB | genommen, wenn ein Shell-Fenster aufgeht, zurückgegeben, wenn es schließt |
| eine Shell (`Shell`) | 18 Frames, 72 KiB | genommen, wenn ihr Platz das erste Mal aufgeht, dann behalten |

`desk_windows` ist einer pro 256 MiB RAM, 8 bis 32; `desk_find_free`
schaut nur auf diese Plätze.

## Zahlen auf `tamxos-next`

| Was | Wert |
| --- | --- |
| das Ziel des Caches bei 2973 MiB mit einer Schattenkopie von 2 MiB | 16 MiB, erreicht 30 s nach dem Start |
| das Kernel-Abbild mit seinen Statics | 93 MiB, etwa 12 MiB weniger als in 0.37.0 |
| vier wachsende Programme bis Rot | der Dateicache auf sein statisches MiB, die Schattenkopie weg, beide 30 s nach `kill` zurück |

## Tests

- `kernel/tests/fscache_test.tmxl`: eine RAM-Platte von 8 MiB und ein
  Test-pmm; das abgerundete Ziel, Wachstum in Schritten nur, solange der
  Speicher wachsen darf, eine Datei von 600 Blöcken zweimal gelesen ohne
  die Platte, ein Schrumpfen bei Gelb mit jedem Frame zurück, kein
  Wachstum bei Gelb, und ein nach dem Wachsen geschriebener Block, der
  nach einem Schrumpfen so gelesen wird, wie er geschrieben wurde.
- `kernel/tests/desktop_test.tmxl` Abschnitte 26 bis 28: ohne Kopie
  lesen Lesezugriffe vom Gerät; mit einer geliehenen Kopie lesen sie die
  Kopie, die bei Gelb geht und mit einem Neuzeichnen zurückkommt;
  Abschnitt 61: das Terminal eines Shell-Fensters aus dem Vorrat und
  zurück, die Plätze aus `desk_set_windows` und ein abgelehntes Fenster,
  wenn der Vorrat leer ist.
- `kernel/tests/desk_pool.tmxl` und `desk_outside.tmxl`: Terminals und
  Shells für Host-Tests aus statischen Vorräten.
- `scripts/cache-test.ps1` (`tamxos-next`): der Cache an seinem Ziel und
  die Schattenkopie da nach 30 s Grün, wachsende Programme auf jedem
  Kern bis Rot, beide Caches zurückgegeben, eine Datei von 4 MiB heil,
  die Shell antwortet, und beide nach `kill` zurück.
