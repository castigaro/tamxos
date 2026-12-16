# Logging in

TamXOs has three ways in: the SSH server (a shell, `scp` and `sftp`), the
desktop in the browser and the native viewer `tamxos-view`. All three ask
for a user from `/etc/users` ([users.md](users.md)).

Since M40 each way listens only when it is open: `access` in the shell
shows which ([shell.md](shell.md#access-way-onoff--admins)), and an
admin opens one with `access web on` or `access viewer on`. A stick
keeps every way closed while its admin has no password
([stick.md](stick.md#the-first-start)). An install from the stick asks
which ways the installed system opens, SSH by default, since it stays
reachable when the screen, the graphics or a keyboard fail
([install.md](install.md#4-install)). A container
set up from a `.env`, and a system installed before M40, open SSH alone. The port numbers
below are those of `tamxos`; `tamxos-next` uses its own
([second instance](#the-second-instance-tamxos-next)).

## SSH

```
ssh -p 2222 bob@<host>
```

```
TamXOs shell. Type help.
tamxos:/# whoami
bob
tamxos:/# pwd
/home/bob
tamxos:/# exit
bye
```

- The session runs with the rights of its user and starts in the user's
  home: `/` for `tam`, `/home/<name>` for everybody else.
- Up to four sessions run at a time, from any users. A fifth connection is
  closed at once.
- The shell prompt names the working directory: `tamxos:/# ` for an
  admin at the root, `tamxos:~$ ` for a user at home;
  [shell.md](shell.md) lists the commands.
  `exit` ends the session.

### With a key

TamXOs accepts Ed25519 keys only (`ssh-ed25519`). A key may log in when it
is

- one of the keys in `TAMXOS_AUTHORIZED_KEY` of the `.env` – for `tam`
  only ([users.md](users.md#the-env-values));
- an `ssh-ed25519` line of `~/.ssh/authorized_keys` in the user's home,
  and the file belongs to the user, to the system or to an admin. A file
  that belongs to anybody else is ignored.

TamXOs reads `authorized_keys` at every login, so a new key works at once.
Add `-i <key file>` when your key is not one that `ssh` tries by itself.

An admin installs the first key of a new user:

```
scp -O -P 2222 bob.pub tam@<host>:/home/bob/.ssh/authorized_keys
```

A user who can already log in, with a password for example, installs a key
alone:

```
scp -O -P 2222 ~/.ssh/id_ed25519.pub bob@<host>:.ssh/authorized_keys
```

Both commands replace the file. To keep the keys already in it, copy it to
your machine first, add the new line and copy it back. `scp` creates the
missing directory `.ssh`.

### With a password

When the user has a password, `ssh` asks for it after the keys it tried
were refused:

```
bob@<host>'s password:
```

TamXOs stores passwords as PBKDF2 hashes; one check takes about 0.2 s.
Users without a password (`*` in `/etc/users`) can log in with a key only.
[users.md](users.md#passwords) tells how a password is set.

### When the login fails

An unknown user, a wrong key and a wrong password get the same answer, so
nobody can find out which names exist:

```
bob@<host>: Permission denied (publickey,password).
```

After five refused requests in one connection TamXOs closes it with
`too many authentication failures`.

### One command

A command after the host runs as one shell line, then the session ends.
The banner and the prompt come first, the shell echoes the line, and no
`bye` follows:

```
ssh -p 2222 bob@<host> "ls -l"
```

```
TamXOs shell. Type help.
tamxos:/# ls -l
drwxr-x tam                     64 .ssh
-rw-r-- bob                      5 note.txt
2 entries
```

The rest of the input reaches that one line, so `passwd` reads its two
lines from standard input:

```
printf 'a-new-password\na-new-password\n' | ssh -p 2222 bob@<host> passwd
```

```
TamXOs shell. Type help.
tamxos:/# passwd
new password for bob:
retype new password:
password changed for bob
```

The password then stands in your local shell history; type it at the
prompt of an interactive session when that matters.

### The host key

On the first connection `ssh` shows the fingerprint of the server's host
key and asks whether to trust it. The key stays the same across restarts:
it comes from `TAMXOS_HOST_SEED` in the `.env` when that is not all zeros,
otherwise from `/etc/ssh/host_key`, which TamXOs writes at its first boot
([users.md](users.md#the-host-key)). A new disk or a changed
`TAMXOS_HOST_SEED` gives a new host key, and `ssh` then warns that the
remote host identification has changed; remove the old entry with
`ssh-keygen -R "[<host>]:2222"`.

## The desktop in the browser

Open `http://<host>:8080/`. The page shows a login form titled "TamXOs
desktop" with the fields user and password and the button "log in".

- The browser computes the PBKDF2 hash of the password itself, with the
  salt and the iteration count the server sends, and proves it with an
  HMAC over a fresh random challenge. The password never crosses the
  network. Over `http://` the pictures of the desktop and your keystrokes
  still do, in clear; use [HTTPS](#https) whenever the network is not one
  you trust.
- After the login the status bar says `logged in as bob`, and the desktop
  shows a terminal with a shell that runs as that user in its home.
  Click the picture to give it the keyboard.
- The page keeps the derived hash, not the password, while it is open and
  logs in again by itself when the connection drops. Reloading the page
  forgets it.
- Copy and paste work with your machine's clipboard (M65): select text
  in a shell window with the mouse, paste with Ctrl+V
  ([desktop.md](desktop.md#windows)). Over `http://` the browser lets
  the page copy only after a click, so a `copy` button appears in the
  bar then.
- On a phone or tablet (M66, 0.58.0) the desktop takes the phone's shape
  after the login: the page tells TamXOs its size, and the desktop is
  drawn for it, so it fills the screen without zooming or panning, every
  window full screen ([desktop.md](desktop.md#on-a-phone)). Turning the
  phone or opening its keyboard gives the desktop the new shape. A tap
  clicks and opens an icon, a swipe up or down scrolls like the wheel.
  Below the picture a bar holds the keys the phone lacks: `⌨` opens the
  phone's keyboard, `drag` makes touches press the left button and drag,
  for moving a window or selecting text, `zoom` changes the size of the
  text (scale 1.5, 2 and 1, kept by the browser), then Esc, Tab, Ctrl
  for the next letter and the arrows; `Fn` adds Home, End, PageUp,
  PageDown, Delete, Shift+Insert and F1 to F11; since 1.4.2 the bar's
  keys reach a program with raw keys too, such as a game. `keys` in the
  status bar hides or shows the bar on any device. The page plays the
  sound a program sends, such as a video's (0.60.0), once the page was
  touched, clicked or typed in; `stats` in the status bar lays three
  lines over the picture, refreshed every second (0.62.0): the sound's
  rate and pieces, the smallest lead the scheduled sound had when a
  piece came, the longest gap between pieces, the dry runs and the
  pieces dropped as `late` while the sound was more than 0.3 s ahead,
  the
  tiles' rate and the messages that carry them (1.4.1), and the audio
  context's state, with `viewers` in the shell as TamXOs' side of it
  ([shell.md](shell.md#viewers)). While the phone has the desktop, a
  browser on a PC shows the phone's shape and the monitor the login
  screen (0.67.0, [desktop.md](desktop.md#one-place-at-a-time)); the
  phone logging out, or a browser with a mouse logging in, takes the
  monitor's shape back.

Errors under the form:

| Message | Meaning |
| --- | --- |
| `wrong user or password` | the name is unknown, the user has no password or the password is wrong |
| `the desktop belongs to another user` | someone else is logged in to the desktop |
| `enter a user name` | the user field is empty |
| `logout ended the session` | someone typed `logout` in the terminal; log in again |

After three failed logins the server closes the connection; the page
connects again with the next `log in`. A connection that does not log
in within a minute is closed too (0.56.1), and a page at the login form
does not connect again by itself then, so a page left open or a browser
that went away before logging in does not hold one of the four viewer
slots; a logged-in viewer is pinged every 30 s, and one whose device
vanished is dropped once its data goes unanswered. A page that was
logged in reconnects by itself when the connection drops, as before.

### Who may use the desktop

TamXOs has one desktop session, up to four viewers and the local screen
([desktop.md](desktop.md#the-session)).

- The first user who logs in owns the session; every shell window runs
  as that user. The session begins with the empty desktop; Enter or the
  icon opens a shell window ([desktop.md](desktop.md#windows)).
- Further viewers must log in as the same user or as an admin. An admin
  who joins sees and types into the owner's windows, with the owner's
  rights.
- When the last viewer leaves and nobody is logged in at the local
  screen, the desktop logs out and closes every window, so the next user
  sees nothing of the session.
- `exit` in a shell window closes it; `logout`, or the power button's
  menu, ends the session for everybody.
- A user without a password cannot log in to the desktop. On a fresh
  installation whose `.env` gave `tam` no password, log in over SSH with a
  key and run `passwd` first.

### HTTPS

Open `https://<host>:8444/` instead (`tamxos`; `tamxos-next` uses 8445).
The page is the same, and the WebSocket runs over TLS 1.3, so the pictures,
the keystrokes and the login are encrypted. The page at `http://<host>:8080/`
shows a link "switch to HTTPS" in its status bar that leads there.

- **The certificate is self-signed.** TamXOs makes it at its first boot
  and keeps it in `/etc/tls` ([users.md](users.md#the-tls-certificate)),
  so it stays the same across restarts. No authority has signed it, so
  the browser warns at the first visit ("Your connection is not private",
  `NET::ERR_CERT_AUTHORITY_INVALID` or similar). Continue only after you
  compared the fingerprint.
- **The fingerprint** is in the boot log of the machine, once per boot,
  for example on the server:

  ```
  docker logs tamxos | grep tls:
  ```

  ```
  tls: certificate from disk
  tls: sha256 fingerprint 3A:9F:…:C4
  ```

  `tls: new certificate` appears at the first boot of a disk. The browser
  shows the same SHA-256 fingerprint in the certificate details of its
  warning page (click the "Not secure" mark and open the certificate).
  Compare all 32 pairs. A different value means that you are not talking
  to your TamXOs.
- **Import instead of a warning.** `http://<host>:8080/tamxos.crt` (also
  `https://<host>:8444/tamxos.crt`) serves the certificate as a file; the
  page links it as "certificate". Compare its fingerprint first, then add
  it to the trusted certificates of the browser or the system. The warning
  then stays away as long as the certificate is the same; a new disk or a
  deleted `/etc/tls` makes a new one and the old import no longer fits.
  Fetching the file over plain HTTP proves nothing by itself; the
  fingerprint does.
- **What does not connect.** TamXOs speaks TLS 1.3 with
  `TLS_CHACHA20_POLY1305_SHA256` and `x25519` only. Every current browser
  does. Windows' own TLS stack (Schannel), used by PowerShell's
  `Invoke-WebRequest`, .NET and `curl.exe` from Windows, offers AES-GCM
  only and cannot connect; use a browser, or `curl` and `openssl` from
  Linux. TLS 1.2 and older are refused.
- **Plain HTTP stays** on port 8080 (8081), so the page works there as
  before. Anybody on the network can read and change what crosses it.
- **Some systems refuse a certificate that is valid for ten years**
  (Apple's limit is 825 days). The warning then cannot be passed or
  the import is declined.

## The native viewer

`tamxos-view.exe` is a viewer for Windows (`clients/native`, built with
`cargo build --release`, or ready in `tamxos-view-windows.zip` of a
release since 1.19.0). It shows the same desktop over port 5900.

The native viewer does not use TLS: its pictures and keystrokes cross the
network in clear, only the login proof does not. Use it only on a network you
trust; the SSH server of TamXOs does not forward ports.

```
tamxos-view [--user <name>] <host>[:port]                        open a viewer window
tamxos-view [--user <name>] --probe <host>[:port]                print the screen size and count tiles for 3 s
tamxos-view [--user <name>] --snapshot <file.png> <host>[:port]  save the screen as a PNG
```

- The default port is 5900 and the default user `tam`.
- The password comes from the environment variable `TAMXOS_VIEW_PASSWORD`,
  or from a prompt without echo when the variable is unset:
  `password for tam at <host>:5900: `.
- The login works as in the browser: the viewer computes the hash and
  sends a proof, never the password.
- The window title shows the state, for example `TamXOs – tam@<host>`.
  A refused login puts `(login failed)` into the title and prints
  `tamxos-view: <host>:5900: login failed: wrong user or password`; when
  the desktop belongs to another user the title shows `(desktop busy)` and
  the viewer tries again every ten seconds.
- `--probe` and `--snapshot` print `error: login failed: wrong user or
  password` and end with exit code 1 when the login is refused.
- After `logout` in the terminal the title shows `(logged out)`, the
  viewer prints `tamxos-view: <host>:5900: logged out` and stops
  connecting; start it again to log in. Viewers built before M16b do not
  know this answer and log in again by themselves.
- The viewer plays the sound a program sends, such as a video's, on
  Windows' default output device, about 0.1 s behind; it drops sound
  that falls more than 0.3 s behind. Without an output device it
  prints `tamxos-view: no sound: …` once and shows the desktop without
  sound.

## The second instance `tamxos-next`

The server runs a second container, `tamxos-next`, next to `tamxos`. A new
round of TamXOs runs there first; `tamxos` keeps the released state until
the round is merged.

| | `tamxos` | `tamxos-next` |
| --- | --- | --- |
| SSH | `ssh -p 2222 <user>@<host>` | `ssh -p 2223 <user>@<host>` |
| browser | `http://<host>:8080/` | `http://<host>:8081/` |
| browser over TLS | `https://<host>:8444/` | `https://<host>:8445/` |
| native viewer | `tamxos-view <host>` | `tamxos-view <host>:5901` |
| echo | 7007 | 7008 |

Both use the same `.env`, so `tam`'s keys from `TAMXOS_AUTHORIZED_KEY`
work on both. Everything on the disk is separate: users added on one
instance, passwords changed with `passwd`, keys in `authorized_keys` and
files. The host key is the same on both only when `TAMXOS_HOST_SEED` is
set; otherwise each instance keeps its own in `/etc/ssh/host_key`.
