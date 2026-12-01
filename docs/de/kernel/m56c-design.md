# M56c – Der Anteil der Admins an der Platte

ADR 0079 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.40.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/fs.tmxl` | `FS_ADMIN_SHARE_MAX`, `fs_privileged`, `fs_admin_share`, `fs_free_for_me`; `fs_take` und `fs_alloc` verweigern normalen Benutzern den Anteil |
| `kernel/proc.tmxl` | der Dienst `space` antwortet `fs_free_for_me` unter dem Benutzer des Programms |
| `kernel/shell.tmxl` | `df` und `disk` nennen die für Admins freigehaltenen Blöcke |
| `tools/tamfs/src/fs.rs`, `main.rs`, `fuse.rs` | `admin_share`, die Zeile von `info`, `bavail` in `STATFS` |
| `scripts/diskshare-test.ps1` | der Test auf `tamxos-next` |

## Die Regel

```
share = min((block_count - data_block) / 20, 262144)
```

Der Datenbereich ist das, was `df` als Gesamtzahl zählt. Eine Berechtigung
ist bevorzugt, wenn sie das System (uid 0) oder ein Admin ist, wie `fs_as`
sie setzt. `fs_take(b)` schlägt für alle anderen fehl, solange
`fs_free_count <= share` gilt; da jeder Block einer Datei, eines
Verzeichnisses, eines Extent-Blocks und der Inode-Tabelle dort durchgeht,
hält das Schreiben eines normalen Benutzers mit `FS_E_NO_SPACE` an, und
seine Transaktion nimmt nichts. Das gilt auch, wenn der letzte Extent
einer Datei an Ort und Stelle wächst; ein neuer Weg, Blöcke zu nehmen,
muss ebenfalls durch `fs_take` gehen, sonst ist der Anteil undicht.

| Platte | Datenbereich | Freigehalten |
| --- | --- | --- |
| `tamxos-next` | 15120 Blöcke | 756 Blöcke, 3 MiB |
| 8 GiB | 2 Mi Blöcke | 104857 Blöcke, 409 MiB |
| ab 20 GiB | ab 5 Mi Blöcke | 262144 Blöcke, 1 GiB |

## Wer was sieht

| Wo | Was |
| --- | --- |
| `df` | `<free> of <total> blocks free, <used> used, <kept> kept for admins` |
| `disk` | `file system: TamFS 3, <free> of <total> blocks free, <kept> kept for admins` |
| `space` (Dienst 26) | `free` ist, was der Aufrufer nehmen darf: alles für Admins, die freien Blöcke weniger dem Anteil für einen normalen Benutzer |
| `tamfs <disk> info` | `file system: TAMFS003, <n> blocks of 4 KiB, <free> free, <kept> kept for admins, generation <g>` |
| FUSE `statfs` | `bfree` alle freien Blöcke, `bavail` ohne den Anteil |

## Tests

- `kernel/tests/fs_perm_test.tmxl` Abschnitt 18: ein normaler Benutzer
  füllt eine RAM-Platte bis zum Anteil, ein weiterer Block und eine Datei
  von einem Byte werden abgelehnt (das abgelehnte Schreiben lässt seine
  neue Datei leer zurück, wie auf einer vollen Platte), ein Admin und das
  System schreiben weiter, der Benutzer schreibt nach dem Löschen wieder,
  und die Prüfung der Platte ist sauber.
- `tools/tamfs` `cargo test`: `bavail` ist `bfree` weniger dem Anteil.
- `scripts/diskshare-test.ps1` (`tamxos-next`): das scp eines
  Wegwerf-Benutzers über die freien Blöcke hinaus wird abgelehnt und lässt
  den Anteil übrig, weitere 64 KiB werden abgelehnt, tam schreibt weiter in
  den Anteil, und Blöcke und Benutzer sind danach wieder fort. `userdel`
  behält das Home-Verzeichnis, darum löschen Skripte, die Benutzer
  anlegen, `/home/<name>` mit `rm -r`; rekursive Uploads rufen `scp` im
  Staging-Ordner mit relativen Namen auf.
- `scripts/tamfs-test.ps1` prüft die Zeile von `info` und `bavail` unter
  `bfree` am FUSE-Mount.
