# M45 – FUSE im Host-Werkzeug

ADR 0060 legt die Form fest; diese Seite hält die Einzelheiten. Der
Kernel bleibt unverändert; Version 0.21.0 bleibt.

## Die Teile

| Datei | Was |
| --- | --- |
| `tools/tamfs/src/fuse.rs` | `Request` (der 40-Byte-Kopf und der Rumpf), `Server::handle` und `fuse::linux` mit `serve`, `mount_root` und `mount_helper` |
| `tools/tamfs/src/fs.rs` | `Inode.parent` für `..`, `Fs::read_range` für ein Stück einer Datei |
| `tools/tamfs/src/main.rs` | der Befehl `mount`, das Modul `term` (eine Passphrase ohne Echo) |
| `tools/tamfs/src/tests.rs` | `answers_fuse_requests` |
| `scripts/tamfs-test.ps1` | Schritt 4: das Linux-Werkzeug im Hilfscontainer als root und als Nutzer 1000 eingehängt |

## Die Anfragen

Eine Anfrage ist `fuse_in_header` (Länge, Opcode, unique, Knoten-Id, uid,
gid, pid, Füllung: 40 Bytes) und ihr Rumpf; eine Antwort ist
`fuse_out_header` (Länge, negativer Fehler, unique: 16 Bytes) und ihre
Nutzdaten, geschrieben mit einem `write`.

| Opcode | Antwort |
| --- | --- |
| `INIT` (26) | Major 7, das Minor des Kernels bis 31; ab Minor 23 das 64-Byte-`fuse_init_out` mit `max_write` 128 KiB und `max_pages` 32, darunter das mit 24 Bytes; ein Major über 7 bekommt nur 7 und fragt erneut |
| `LOOKUP` (1) | `fuse_entry_out` mit der Inode-Nummer als Knoten-Id, eine Stunde gültig, oder `ENOENT` |
| `GETATTR` (3) | `fuse_attr_out` |
| `OPEN` (14), `OPENDIR` (27) | die Inode-Nummer als Handle mit `FOPEN_KEEP_CACHE`; `EROFS` für einen anderen Zugriff als Lesen, `EISDIR`/`ENOTDIR` für die falsche Art |
| `READ` (15) | bis zu 128 KiB ab dem Versatz, am Ende weniger |
| `READDIR` (28) | `fuse_dirent`s ab dem Index im Versatz, `.` und `..` zuerst (`..` aus `Inode.parent`), jeder auf 8 Bytes aufgefüllt mit dem Index des nächsten, so viele wie passen |
| `STATFS` (17) | die Blöcke, die freien, die Inodes, Blöcke von 4096, Namen bis 58 Bytes |
| `ACCESS` (34) | 0, `EROFS` mit `W_OK` |
| `RELEASE`, `RELEASEDIR`, `FLUSH` | 0 |
| `DESTROY` (38) | 0, und die Schleife endet |
| `FORGET`, `BATCH_FORGET`, `INTERRUPT` | keine |
| setattr, symlink, mknod, mkdir, unlink, rmdir, rename, link, write, setxattr, removexattr, create, fallocate, rename2, copy_file_range | `EROFS` |
| alles andere | `ENOSYS` |

`fuse_attr` (88 Bytes): Inode, Größe, 512-Byte-Blöcke, drei Zeiten von 0,
der Modus (`S_IFDIR` oder `S_IFREG` mit den Besitzer-Bits von TamFS für
den Nutzer und seinen Bits für andere für Gruppe und andere, die
Schreib-Bits gelöscht), Links (2 für ein Verzeichnis, 1 für eine Datei),
uid und gid des einhängenden Nutzers, `blksize` 4096.

## Das Einhängen

- **root** (`geteuid() == 0`): `/dev/fuse` zum Lesen und Schreiben
  geöffnet, dann `mount("tamfs", dir, "fuse.tamfs", MS_RDONLY |
  MS_NOSUID | MS_NODEV, "fd=N,rootmode=40000,user_id=U,group_id=G[,allow_other]")`.
- **Alle anderen**: `UnixStream::pair`, das Close-on-exec-Flag des einen
  Endes mit `fcntl` gelöscht, `fusermount3 -o
  ro,nosuid,nodev,fsname=tamfs,subtype=tamfs[,allow_other] -- dir` mit
  `_FUSE_COMMFD`, das dieses Ende nennt, dann `recvmsg` am anderen: ein
  Byte und ein `cmsghdr` mit `SOL_SOCKET`/`SCM_RIGHTS`, dessen Daten der
  Deskriptor sind. Fehlt `fusermount3`, wird `fusermount` versucht.
- `serve` liest je `read` eine Anfrage in einen Puffer von 128 KiB plus
  4136 Bytes, beantwortet sie und endet bei `ENODEV` (ausgehängt) oder
  nach `DESTROY`; `EINTR`, `EAGAIN` und `ENOENT` (eine Anfrage, die der
  Kernel aufgab) werden überlesen.

## Die Passphrase

Wenn `Volume::open` meldet, dass die Platte verschlüsselt ist, keine
Passphrase gegeben wurde und die Standardeingabe ein Terminal ist
(`isatty`, unter Windows `GetConsoleMode`), schreibt `tamfs`
`passphrase of the disk: ` auf die Fehlerausgabe, schaltet das Echo ab
(`c_lflag` bei Versatz 12 des 60-Byte-termios unter Linux,
`ENABLE_ECHO_INPUT` unter Windows), liest eine Zeile und öffnet das Gerät
neu.

## Unter Windows für Linux bauen

```
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl --config 'target.x86_64-unknown-linux-musl.linker="rust-lld"'
```

Das Ziel ist Rusts Standardbibliothek für Linux mit musl darin, sodass
die Datei auf jedem x86-64-Linux läuft; `rust-lld` kommt mit Rust.

## Tests

- `answers_fuse_requests` treibt den Server auf dem Testbaum: `INIT` mit
  den Minors 38 und 19, `LOOKUP` und `GETATTR` mit Modus und Besitzer,
  `OPEN` zum Lesen und abgelehnt zum Schreiben oder auf einem
  Verzeichnis, `READ` über Blockgrenzen und hinter das Ende, `READDIR`
  ab 0, ab 3 und in einen Puffer für zwei Einträge, `EROFS` für `mkdir`
  und `write`, `ENOSYS` für `getxattr`, keine Antwort auf `FORGET`,
  `STATFS`, `ACCESS`, `GETATTR` einer freien Inode, `DESTROY`.
- `scripts/tamfs-test.ps1` Schritt 4: das Linux-Werkzeug und die Kopie
  der verschlüsselten Platte in einem Ordner auf dem Server; im
  Hilfscontainer mit `/dev/fuse` und `CAP_SYS_ADMIN` einmal als root und
  einmal als Nutzer 1000 über `fusermount3` (der eine Zeile in der
  `/etc/passwd` des Hilfscontainers braucht, und die Prüfungen laufen als
  dieser Nutzer, da nur der einhängende Nutzer hineinsehen darf): der
  Mount in `/proc/mounts` als `fuse.tamfs ro`, die Prüfsumme jeder Datei
  des per `scp` dorthin gelegten Baums, ein abgelehntes Schreiben,
  `stat -f` mit Blöcken von 4096, 100 Bilder und das Ende des Programms
  nach dem Aushängen. Der Ordner mit der Kopie geht am Ende.
