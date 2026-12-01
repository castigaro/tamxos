# Part 3 – Trying it on a PC

In this part you start a PC from the stick, open a session, look around
and log in from another computer. Nothing on the PC's
own disks changes; pulling the stick and restarting brings the PC back to
its own system.

## Before you start

- **Secure Boot off.** The TamXOs loader is not signed, so firmware with
  Secure Boot on refuses it. The setting is in the firmware setup (often
  Del, F2 or F1 right after power-on), usually under "Security" or
  "Boot".
- **A network cable**, if you want SSH and the browser desktop. TamXOs
  has no Wi-Fi.
- Have a look at the list of [supported hardware](../guide/install.md#will-it-run-on-my-pc).
  Unsupported parts are not a danger, they are only not used.

## 1. Start from the stick

Plug the stick in, switch the PC on and open the firmware's boot menu,
often with F12, F11, F8 or Esc right after power-on. Choose the stick;
where it appears twice, take the entry with "UEFI".

The screen shows the boot log, line by line, until the desktop appears.
The log already tells a lot about the PC:

```
kernel: firmware uefi
kernel: pmm has 4162932 of 4180806 frames free
acpi: madt 4 cpus, lapic at 0xfee00000, 1 ioapics
pci: 02:00.0 10ec:8168 class 02/00 irq 11 pcie
usb: keyboard 046d:c31c on xhci0 port 8
ahci: port 0 disk SSD240G, 468862128 sectors
kernel: root disk ub0 (usb, …, boot disk)
kernel: live stick, the session lives in RAM, up to 983 MiB
net: nic rtl8168g mac 52:54:00:12:34:56 msi
net: dhcp 192.168.1.20/24 gateway 192.168.1.1 …
SELFTEST OK (23 checks)
```

`root disk ub0` says that TamXOs runs from the USB stick, and `live
stick` that the session stays in RAM. When the stick
does not appear in the boot menu, or the start stops, the [table of
fixes](../guide/install.md#when-something-goes-wrong) helps.

## 2. The first start

TamXOs sets the session up in RAM: it formats a file system there,
creates the admin `tam` and makes its own SSH host key and TLS
certificate. Then the session opens by itself as `tam`, without a
password; there is nothing to type.

No password is asked and nothing is written to the stick; the next
start begins fresh. The keyboard layout is German; `keymap us` switches
to a US keyboard. Enter on the desktop opens a terminal window with the
shell. F12 shows the boot log again. The power button at the right end
of the status bar, or Ctrl+Alt+Delete, restarts or shuts the PC down.

## 3. Look around

```
tamxos:/# disks
sd0 ahci 468862128 sectors 228936 MiB SSD240G mbr
ub0 usb 7821312 sectors 3819 MiB USB Stick root
tamxos:/# parts
sd0 ahci 228936 MiB mbr signature 1a2b3c4d
  sd0p1 2048-466862079 227953 MiB linux active ext4 label "" uuid 0f1e2d3c-…
  sd0p2 466864126-468860927 975 MiB extended
  sd0p5 466864128-468860927 975 MiB swap swap
  free primary slots: 3 4
…
tamxos:/# net
nic rtl8168g link up ip 192.168.1.20/24 gateway 192.168.1.1 dhcp
…
tamxos:/# usb
…
```

- `disks` lists every disk with its state: `root` is the stick, `mbr` or
  `gpt` a disk with another system, `blank` an empty one.
- `parts` shows the partitions, file systems and free gaps of each disk.
  It only reads.
- `net` shows the network card, its link and the address it got.
- `stick` shows how much RAM the session takes.
- `help` lists all commands; `help <command>` explains one.

## 4. Log in from another computer

Without a password nobody can log in from outside, so a live stick
keeps every way in closed. To try it, give the stick's admin a name and
a password with `stick persist`. That also makes the stick persistent:
the session moves from RAM onto the stick and is kept from now on. Then
open SSH:

```
tamxos:/# stick persist
user name of the stick's admin (Enter to stop): bob
password for bob:
retype new password:
stick: persistent; the session goes on on the stick, and bob logs in with the password from now on
tamxos:/# access ssh on
access ssh on, web off, viewer off, echo off
```

From any computer in the same network, with the address that `net`
shows:

```
ssh bob@192.168.1.20
```

and the password. In a browser, `http://192.168.1.20/` or
`https://192.168.1.20/` shows the desktop with its own login once
`access web on` opened it; the certificate is TamXOs's own, so the
browser asks once whether to trust it ([login.md](../guide/login.md)).
From the next start on, the PC's screen asks for this login too.

To log in with a key instead of the password, copy your public key into
the admin's home, which is `/`:

```
ssh bob@192.168.1.20 "mkdir .ssh"
scp -O ~/.ssh/id_ed25519.pub bob@192.168.1.20:.ssh/authorized_keys
```

`stick live erase` makes the stick live again: its next start wipes the
stick's file system with every user and file on it
([stick.md](../guide/stick.md)).

`-O` selects the classic scp protocol; TamXOs speaks both, but the
examples in this documentation use it.

If the PC keeps another system that gets the same address from your
router, your SSH client will refuse TamXOs's key with `Host key
verification failed`, since the address showed it a different key
before. Give TamXOs its own name for the key:
`ssh -o HostKeyAlias=tamxos bob@<address>`.

## 5. The boot log

`BOOTLOG.TXT` on the stick's FAT32 partition holds the log of the last
start. In TamXOs it is `cat /boot/BOOTLOG.TXT`; on another computer the
stick shows up as a small drive with that file. When something does not
work on your PC – no network, a disk that is missing, a start that
stops – that file or a photo of the screen tells where.

## What you have now

TamXOs runs on your PC from the stick, you know what it found, and you
can reach it over the network. You can stop here: pull the stick, and
the PC is as before.

**Next:** [Part 4 – Installing it](04-install.md), if TamXOs should
start from the PC's disk.
