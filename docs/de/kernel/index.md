# Teilsysteme und ihre Designseiten

Jeder Meilenstein hat eine Designseite, die sein Teilsystem beschreibt:
die Sätze, die Prozeduren, die Regeln, auf die sich der Code verlässt,
seine Grenzen und seine Tests, am Ende mit Hinweisen aus späteren Runden.
Die Seite wird vor einer Änderung am Teilsystem gelesen und in beiden
Sprachen aktuell gehalten. Die ADRs unter
[docs/decisions/](../../decisions/) halten die Entscheidungen fest, die
Roadmaps unter [docs/de/](../) die Meilensteine in ihrer Reihenfolge.
Host-Tests sind `*_test.tmxl`-Dateien unter `kernel/` (und `*.rs`-Tests
des Seeds), Live-Skripte sind `scripts/<name>.ps1`.

| Meilenstein | Thema | Hauptdateien | Designseite | ADR | Host-Tests | Live-Skripte |
|---|---|---|---|---|---|---|
| M16 | Nutzer, Rechte, TamFS 2 | `kernel/fs.tmxl`, `kernel/fsdir.tmxl`, `kernel/users.tmxl` | [m16-design.md](m16-design.md) | 0023 | `users_test`, `pbkdf2_test` | `users-test`, `auth-test` |
| M17 | Journal und verschlüsseltes Volume | `kernel/fsjournal.tmxl`, `kernel/crypt.tmxl`, `kernel/unlock.tmxl`, `kernel/crypto/aead.tmxl` | [m17-design.md](m17-design.md) | 0026 | `fs_test`, `crypt_test`, `aead_test`, `keys_test` | `crypt-test` |
| M17 | TamFS 3, das Format auf der Platte | `kernel/fs.tmxl`, `kernel/fsjournal.tmxl`, `kernel/fsdir.tmxl`, `kernel/crypt.tmxl` | [tamfs.md](tamfs.md) | 0023, 0026 | `fs_test` | `storage-test` |
| M17b | TLS für den Desktop | `kernel/net/tls.tmxl`, `kernel/crypto/p256.tmxl`, `kernel/net/x509.tmxl`, `kernel/net/remote.tmxl` | [m17b-design.md](m17b-design.md) | 0027 | `p256_test`, `x509_test`, `tls_test` | `tls-test` |
| M19 | UEFI-Boot, GPT, die ESP unter /boot | `boot/uefi.asm`, `kernel/gpt.tmxl`, `kernel/fat.tmxl`, `kernel/vfs.tmxl` | [m19-design.md](m19-design.md) | 0029 | `fat_test`, `vfs_test`, `gpt_test`, `efimap_test` | `uefi-test`, `install-test` |
| M20 | Speicher: AHCI, NVMe, die Root-Disk, install-disk | `kernel/ahci.tmxl`, `kernel/nvme.tmxl`, `kernel/blkdev.tmxl`, `kernel/setup.tmxl` | [m20-design.md](m20-design.md) | 0030, 0031 | `ahci_test`, `nvme_test`, `blkdev_test`, `setup_test` | `disk-test` |
| M21 | Netzwerkkarten | `kernel/net/e1000.tmxl`, `kernel/net/igb.tmxl`, `kernel/net/rtl8169.tmxl`, `kernel/net/nic.tmxl` | [m21-design.md](m21-design.md) | 0032 | `e1000_test`, `igb_test`, `rtl_test` | `nic-test` |
| M22 | USB-Tastatur und -Maus | `kernel/usb/xhci.tmxl`, `kernel/usb/usb.tmxl`, `kernel/usb/hid.tmxl`, `kernel/input.tmxl` | [m22-design.md](m22-design.md) | 0033 | `xhci_test`, `usb_test`, `hid_test` | `usb-test` |
| M23 | Der Live-Stick: USB-Speicher, Boot-Log, Stick-Image | `kernel/usb/msc.tmxl`, `kernel/bootlog.tmxl`, `kernel/console.tmxl`, `kernel/blkdev.tmxl` | [m23-design.md](m23-design.md) | 0034 | `msc_test`, `bootlog_test`, `console_test` | `stick-test` |
| M24 | Neben Debian: MBR-Partitionen, ext4 prüfen und verkleinern, UEFI und GPT | `kernel/parts.tmxl`, `kernel/ext4.tmxl`, `kernel/shrink.tmxl`, `kernel/efirt.tmxl` | [m24-design.md](m24-design.md) | 0035 | `parts_test`, `ext4_test`, `partgpt_test` | `dualboot-test` |
| M25 | Linux-Partitionen lesen | `kernel/mnt.tmxl`, `kernel/vfs.tmxl` | [m25-design.md](m25-design.md) | 0036 | `mnt_test` | `mount-test` |
| M25b | Mounts unter /mnt und cp | `kernel/mounts.tmxl`, `kernel/mnt.tmxl`, `kernel/fat.tmxl`, `kernel/vfs.tmxl` | [m25b-design.md](m25b-design.md) | 0037 | `mnt_test`, `mounts_test` | `mount-test` |
| M25c | ext4 schreiben | `kernel/ext4w.tmxl`, `kernel/ext4.tmxl`, `kernel/mounts.tmxl`, `kernel/rtc.tmxl` | [m25c-design.md](m25c-design.md) | 0038 | `ext4w_test` | `mount-test` |
| M26 | NTFS lesen | `kernel/ntfs.tmxl`, `kernel/mounts.tmxl`, `kernel/vfs.tmxl` | [m26-design.md](m26-design.md) | 0039 | `ntfs_test` | `ntfs-test` |
| M26d | exFAT und lange FAT32-Namen | `kernel/exfat.tmxl`, `kernel/mounts.tmxl`, `kernel/vfs.tmxl`, `kernel/fat.tmxl` | [m26d-design.md](m26d-design.md) | 0040 | `exfat_test` | `exfat-test` |
| M26f | Komprimierte NTFS-Dateien und CompactOS | `kernel/ntfs_lz.tmxl`, `kernel/ntfs.tmxl` | [m26f-design.md](m26f-design.md) | 0041 | `ntfs_lz_test`, `ntfs_test` | `ntfs-test` |
| M27 | NTFS schreiben | `kernel/ntfsw.tmxl`, `kernel/vfs.tmxl` | [m27-design.md](m27-design.md) | 0042 | `ntfsw_test` | `ntfsw-test`, `chkdsk-test` |
| M29 | Härtung: NX, Durchsicht der Parser, Fuzzing | `kernel/paging.tmxl`, `kernel/exceptions.tmxl`, `kernel/ssh/ssh.tmxl`, `kernel/net/tcp.tmxl` | [m29-design.md](m29-design.md) | 0044 | `fuzz_net_test`, `fuzz_web_test`, `fuzz_ssh_test` | `smoke`, `dev-test` |
| M30 | NTFS verkleinern | `kernel/ntfs_shrink.tmxl`, `kernel/shrink.tmxl`, `kernel/shrinklog.tmxl` | [m30-design.md](m30-design.md) | 0045 | `ntfs_shrink_test` | `ntfs-shrink-test`, `chkdsk-shrink-test` |
| M31 | Prompt, Scrollback und die Uhr in der Statusleiste | `kernel/clock.tmxl`, `kernel/shell.tmxl`, `kernel/term.tmxl`, `kernel/keymap.tmxl` | [m31-design.md](m31-design.md) | 0046 | `clock_test`, `shell_test`, `desktop_test`, `keymap_test` | `console-test`, `ssh-test` |
| M32 | Fenster auf dem Desktop | `kernel/desktop.tmxl`, `kernel/term.tmxl`, `kernel/dialog.tmxl`, `kernel/draw.tmxl` | [m32-design.md](m32-design.md) | 0047 | `desktop_test`, `console_test` | `console-test`, `desktop-test`, `native-test` |
| M33 | Startbildschirm und Anmeldedialog | `kernel/desktop.tmxl`, `kernel/console.tmxl`, `kernel/dialog.tmxl` | [m33-design.md](m33-design.md) | 0048 | `desktop_test`, `console_test` | `console-test` |
| M34 | Programme als Prozesse | `kernel/proc.tmxl`, `kernel/tamxl/run.tmxl`, `kernel/desktop.tmxl`, `lib/sys.tmxl` | [m34-design.md](m34-design.md) | 0049 | `proc_test` | `proc-test` |
| M35 | Das Toolkit und der Dateimanager | `lib/ui/ui.tmxl`, `lib/ui/widgets.tmxl`, `programs/files/main.tmxl`, `kernel/proc.tmxl` | [m35-design.md](m35-design.md) | 0050 | `ui_test`, `proc_test` | `files-test` |
| M36 | Der Editor | `programs/edit/main.tmxl`, `kernel/pterm.tmxl`, `lib/tamxl/lexer.tmxl`, `kernel/tamxl/gen.tmxl` | [m36-design.md](m36-design.md) | 0051, 0080 | `edit_test`, `proc_test`, `keymap_test`, `ui_test` | `edit-test` |
| M37 | Mehrere Kerne | `kernel/smp.tmxl`, `kernel/proc.tmxl`, `kernel/shell.tmxl` | [m37-design.md](m37-design.md) | 0052 | `proc_test`, `check_test` | `smp-test` |
| M38 | Lose Enden und Zeitzonen | `kernel/clock.tmxl`, `kernel/smp.tmxl`, `kernel/proc.tmxl` | [m38-design.md](m38-design.md) | 0053 | `clock_test` | `smp-test`, `tls-test` |
| M39 | Der Bildschirm von der Firmware | `boot/stage2.asm`, `boot/uefi.asm`, `kernel/fb.tmxl`, `kernel/install.tmxl` | [m39-design.md](m39-design.md) | 0054 | `seed/src/asm/tests.rs`, `screen_test` | – |
| M40 | Fernzugriff nach Wahl | `kernel/access.tmxl`, `kernel/console.tmxl`, `kernel/net/tcp.tmxl`, `kernel/net/udp.tmxl` | [m40-design.md](m40-design.md) | 0055 | `access_test`, `console_test` | `access` |
| M41 | Umlaute: UTF-8, Latin-1-Zellen, die Skalierung des Bildschirms | `kernel/utf8.tmxl`, `lib/ui/utf8.tmxl`, `kernel/font.tmxl`, `kernel/fb.tmxl` | [m41-design.md](m41-design.md) | 0056 | `utf8_test`, `shell_test`, `keymap_test`, `desktop_test` | `console-test`, `edit-test` |
| M42 | Bereichsprüfungen in der Sprache | `kernel/tamxl/check.tmxl`, `kernel/tamxl/gen.tmxl`, `kernel/tamxl/run.tmxl`, `kernel/proc.tmxl` | [m42-design.md](m42-design.md) | 0057 | `gen_test`, `run_test` | `run-safety-test`, `proc-test`, `smp-test` |
| M43 | Die Platte über SSH entsperren | `kernel/unlock.tmxl`, `kernel/shell.tmxl`, `kernel/main.tmxl` | [m43-design.md](m43-design.md) | 0058 | `unlock_test`, `shell_test` | `unlock-test` |
| M44 | Betrachter, Rechner und Uhr | `programs/view/image.tmxl`, `programs/calc/num.tmxl`, `programs/clock/civil.tmxl`, `lib/ui/ui.tmxl` | [m44-design.md](m44-design.md) | 0059 | `apps_test`, `ui_test` | `apps-test` |
| M45 | FUSE im Host-Werkzeug | `tools/tamfs/src/fuse.rs`, `tools/tamfs/src/main.rs` | [m45-design.md](m45-design.md) | 0060 | `tools/tamfs/src/tests.rs` | `tamfs-test` |
| M46 | Feinschliff: veränderbare Fenster, Desktop-Tasten, Hostname | `kernel/desktop.tmxl`, `kernel/hostname.tmxl`, `kernel/usb/usb.tmxl`, `kernel/proc.tmxl` | [m46-design.md](m46-design.md) | 0061 | `desktop_test`, `console_test`, `shell_test`, `usb_test` | die ganze Suite |
| M47 | Speicher, der mitwächst | `kernel/pmm.tmxl`, `kernel/paging.tmxl`, `kernel/memory.tmxl`, `kernel/boot_info.tmxl` | [m47-design.md](m47-design.md) | 0062 | `pmm_test`, `paging_test`, `memory_test`, `efimap_test` | `memory-test` |
| M48 | Prozessoren, die mitwachsen | `kernel/acpi.tmxl`, `kernel/lapic.tmxl`, `kernel/smp.tmxl`, `kernel/irq.tmxl` | [m48-design.md](m48-design.md) | 0063 | `acpi_test`, `proc_test`, `x86_test`, `asm_test` | `cores-test` |
| M49 | Ein Fenster pro Programm | `kernel/proc.tmxl`, `kernel/tamxl/run.tmxl`, `kernel/tss.tmxl`, `kernel/paging.tmxl` | [m49-design.md](m49-design.md) | 0064 | `proc_test`, `desktop_test`, `paging_test` | `windows-test` |
| M50 | Speicher anfragen | `kernel/proc.tmxl`, `kernel/memory.tmxl`, `lib/alloc.tmxl`, `kernel/fs.tmxl` | [m50-design.md](m50-design.md) | 0065 | `proc_test`, `alloc_test`, `memory_test`, `paging_test` | `reserve-test`, `apps-test` |
| M51 | Threads | `kernel/proc.tmxl`, `lib/thread.tmxl`, `kernel/tamxl/check.tmxl`, `lib/sys.tmxl` | [m51-design.md](m51-design.md) | 0066 | `proc_test`, `check_test`, `gen_test` | `threads-test` |
| M52 | Ein Scheduler auf jedem Kern | `kernel/sched.tmxl`, `kernel/proc.tmxl`, `kernel/smp.tmxl`, `kernel/pit.tmxl` | [m52-design.md](m52-design.md) | 0067 | `proc_test`, `e1000_test`, `igb_test`, `rtl_test` | `sched-test` |
| M52b | Live- und persistenter Stick, Installationen vom Stick | `kernel/live.tmxl`, `kernel/setupblock.tmxl`, `kernel/shellstick.tmxl`, `kernel/shrinklog.tmxl` | [m52b-design.md](m52b-design.md) | 0068, 0093 | `live_test`, `parts_test`, `shell_test` | `stick-test` |
| M53 | Domains und der Compiler auf eigenem Kern | `kernel/domain.tmxl`, `kernel/compiler.tmxl`, `kernel/tamxl/check.tmxl`, `kernel/smp.tmxl` | [m53-design.md](m53-design.md) | 0069 | `domain_test`, `check_test` | `build-load-test` |
| M53b | Das Dateisystem mit den Platten als Domain | `kernel/domain.tmxl`, `kernel/klog.tmxl`, `kernel/etc.tmxl`, `kernel/proc.tmxl` | [m53b-design.md](m53b-design.md) | 0070 | `domain_test`, `proc_test`, `check_test` | `fs-threads-test` |
| M53c | Das Netz als Domain | `kernel/net/net.tmxl`, `kernel/net/sock.tmxl`, `kernel/netcore.tmxl`, `kernel/net/tlssock.tmxl` | [m53c-design.md](m53c-design.md) | 0071 | `tcp_test`, `tls_test`, `fuzz_tls_test`, `remote_tls_test` | `net-cores-test` |
| M53d | Der Desktop und seine Eingabe als Domain | `kernel/desktop.tmxl`, `kernel/deskcore.tmxl`, `kernel/deskpump.tmxl`, `kernel/fb.tmxl` | [m53d-design.md](m53d-design.md) | 0072 | `desktop_test`, `deskcore_test`, `console_test` | `desk-load-test` |
| 0.34.0 | Das Startmenü des UEFI-Laders | `boot/uefi.asm`, `kernel/install.tmxl` | [bootmenu-design.md](bootmenu-design.md) | 0073, 0075 | `seed/src/asm/tests.rs`, `asm_test`, `screen_test` | `dualboot-test`, `uefi-test` |
| M54 | Seiten bei Bedarf | `kernel/winmap.tmxl`, `kernel/pmm.tmxl`, `kernel/proc.tmxl`, `kernel/smp.tmxl` | [m54-design.md](m54-design.md) | 0074 | `winmap_test`, `proc_test` | `pages-test` |
| M55 | Auslagerung | `kernel/swap.tmxl`, `kernel/winmap.tmxl`, `kernel/pmm.tmxl`, `kernel/proc.tmxl` | [m55-design.md](m55-design.md) | 0076 | `swap_test`, `winmap_test`, `proc_test` | `swap-test` |
| M56a | Caches aus Frames | `kernel/fs.tmxl`, `kernel/fb.tmxl`, `kernel/memlevel.tmxl`, `kernel/desktop.tmxl` | [m56a-design.md](m56a-design.md) | 0077 | `fscache_test`, `desktop_test` | `cache-test` |
| M56b | Speicher teilen | `kernel/share.tmxl`, `kernel/winmap.tmxl`, `kernel/proc.tmxl`, `docker/run-qemu.sh` | [m56b-design.md](m56b-design.md) | 0078 | `share_test`, `screen_test` | `share-test`, `edit-test` |
| M56c | Der Anteil der Admins an der Platte | `kernel/fs.tmxl`, `kernel/proc.tmxl`, `kernel/shell.tmxl`, `tools/tamfs/src/fs.rs` | [m56c-design.md](m56c-design.md) | 0079 | `fs_perm_test` | `diskshare-test`, `tamfs-test` |
| M57 | Was die Maschinen können | `kernel/virt.tmxl`, `kernel/acpi.tmxl`, `kernel/shellvirt.tmxl`, `docker/run-qemu.sh` | [m57-design.md](m57-design.md) | 0082 | `virt_test` | `virt-test` |
| M58 | Ein Hypervisor-Kern | `kernel/vmx.tmxl`, `kernel/ept.tmxl`, `kernel/vmexit.tmxl`, `kernel/vm.tmxl` | [m58-design.md](m58-design.md) | 0083 | `ept_test`, `vmexit_test`, `vmx_test`, `proc_test` | `vm-test` |
| M59a | Ein Linux-Kernel startet | `kernel/vmboot.tmxl`, `kernel/vmmsr.tmxl`, `kernel/vmcpuid.tmxl`, `kernel/vmdev.tmxl` | [m59a-design.md](m59a-design.md) | 0084 | `vmboot_test`, `vmcpuid_test`, `vmmsr_test`, `vmdev_test` | `vm-linux-test` |
| M59b | Der Gast startet bis zur Shell | `kernel/vmint.tmxl`, `kernel/vmapic.tmxl`, `kernel/vmpic.tmxl`, `kernel/vmserial.tmxl` | [m59b-design.md](m59b-design.md) | 0085 | `vmint_test`, `vmapic_test`, `vmpic_test`, `vmserial_test` | `vm-linux-test` |
| M60a | Ein PCI-Bus für den Gast | `kernel/vmpci.tmxl`, `kernel/vmvirtq.tmxl`, `kernel/vmvirtio.tmxl`, `kernel/vmblk.tmxl` | [m60a-design.md](m60a-design.md) | 0086 | `vmpci_test`, `vmvirtq_test`, `vmvirtio_test`, `vmblk_test` | `vm-linux-test` |
| M60b | virtio-net für den Gast | `kernel/vmnet.tmxl`, `kernel/net/vmtap.tmxl`, `kernel/net/nic.tmxl`, `kernel/net/virtio_net.tmxl` | [m60b-design.md](m60b-design.md) | 0087 | `vmnet_test`, `vmtap_test`, `virtio_net_test` | `vm-linux-test` |
| M61 | Der Connector: guest@, vsock, geteilter Speicher | `kernel/guestmem.tmxl`, `kernel/vmvsock.tmxl`, `kernel/vmshm.tmxl`, `kernel/vm.tmxl` | [m61-design.md](m61-design.md) | 0088 | `guestmem_test`, `vmvsock_test`, `vmshm_test`, `check_test` | `guest-test` |
| M62 | Geräte übergeben (IOMMU) | `kernel/iommu.tmxl`, `kernel/vmpass.tmxl`, `kernel/pci.tmxl`, `kernel/nvme.tmxl` | [m62-design.md](m62-design.md) | 0089 | `iommu_test`, `vmpass_test`, `nvme_test` | `pass-test` |
| M63 | Die GTX 1650 im Gast | `kernel/vmpass.tmxl`, `kernel/fb.tmxl`, `kernel/pci.tmxl`, `kernel/ept.tmxl` | [m63-design.md](m63-design.md) | 0090 | `fb_release_test`, `pci_test`, `vmpass_test`, `proc_test` | `pass-test` |
| M64a | Sprachmodelle im Gast: Streams, Chat | `kernel/vm.tmxl`, `lib/guest.tmxl`, `kernel/ept.tmxl`, `programs/chat/main.tmxl` (tamxos-apps) | [m64a-design.md](m64a-design.md) | 0091 | `shell_test`, `ept_test`, `vmboot_test`, `apps_test` | `guest-test` |
| M64b | Video von der Karte | `kernel/vmshm.tmxl`, `kernel/shellvm.tmxl`, `programs/video/main.tmxl` (tamxos-apps), `programs/video/ring.tmxl` (tamxos-apps) | [m64b-design.md](m64b-design.md) | 0092 | `shell_test`, `vmshm_test`, `vmpci_test`, `apps_test` | `guest-test` |
| M65 | Komfort: Gast-Vorgaben, Verlauf, Zwischenablage | `kernel/vmargs.tmxl`, `kernel/shell.tmxl`, `kernel/term.tmxl`, `kernel/net/remote.tmxl` | [m65-design.md](m65-design.md) | 0094 | `vmargs_test`, `shell_test`, `desktop_test`, `remote_test` | `desktop-test`, `guest-test` |
| M65b | Die Tastatur des Handys und die Verknüpfungen des Nutzers | `clients/web/index.html`, `kernel/desktop.tmxl`, `kernel/deskcore.tmxl`, `kernel/net/remote.tmxl` | [m65b-design.md](m65b-design.md) | 0095 | `shell_test`, `desktop_test`, `deskcore_test`, `remote_test` | `desktop-test` |
| M66 | Der Handy-Modus | `kernel/fb.tmxl`, `kernel/desktop.tmxl`, `kernel/net/remote.tmxl`, `lib/ui/ui.tmxl` | [m66-design.md](m66-design.md) | 0096 | `desktop_test`, `apps_test` | `desktop-test`, `apps-test` |
| 0.59.0 | Die Videoliste | `programs/videos/main.tmxl` (tamxos-apps), `programs/videos/list.tmxl` (tamxos-apps), `kernel/shellvm.tmxl` | [m66-design.md](m66-design.md) | – | `apps_test`, `shell_test` | `guest-test` |
| 0.60.0 | Ton für Videos | `programs/video/main.tmxl` (tamxos-apps), `kernel/proc.tmxl`, `kernel/net/remote.tmxl`, `kernel/vmpass.tmxl` | [m66-design.md](m66-design.md) | 0097 | `remote_test`, `apps_test`, `vmpass_test`, `vmargs_test` | `guest-test` |
| 0.61.0 | ACPI-Tabellen für den Gast | `kernel/vmboot.tmxl`, `kernel/vmdev.tmxl`, `docker/guest/make-guest.sh` | [m66-design.md](m66-design.md) | 0098 | `vmboot_test`, `vmdev_test` | – |
| M67 | Den Ton der Viewer messen | `kernel/net/remote.tmxl`, `kernel/shellviewers.tmxl`, `kernel/net/sock.tmxl`, `clients/web/index.html` | [m67-design.md](m67-design.md) | 0099 | `remote_test`, `front_test` | `tls-test`, `desktop-test` |
| M72 | Längere Anfragen an den Gast | `kernel/vm.tmxl`, `kernel/vmvsock.tmxl`, `kernel/shellvm.tmxl`, `lib/guest.tmxl` | [m72-design.md](m72-design.md) | 0100 | `vmvsock_test`, `shell_test`, `apps_test` | `guest-test` |
| M71 | Video mit Spulen, mehrere zugleich | `docker/guest/tamxd.c`, `programs/video/main.tmxl` (tamxos-apps), `programs/video/ring.tmxl` (tamxos-apps) | [m71-design.md](m71-design.md) | 0101 | `apps_test` | `guest-test` |
| M70 | Ein eigener Soundtreiber (HD Audio) | `kernel/snd/hda.tmxl`, `kernel/shellsnd.tmxl`, `lib/sys.tmxl`, `programs/video/main.tmxl` (tamxos-apps) | [m70-design.md](m70-design.md) | 0102 | `hda_test`, `shell_test` | `snd-test` |
| M69 | Der Desktop zurück auf dem Monitor, ein Ort zur Zeit | `kernel/screenshare.tmxl`, `kernel/fb.tmxl`, `kernel/desktop.tmxl`, `docker/guest/tamxd.c` | [m69-design.md](m69-design.md) | 0103, 0104 | `screenshare_test`, `desktop_test`, `deskcore_test` | `pass-test` |
| M74 | Ports in den Gast, eine Wache über Gäste | `kernel/vmfwd.tmxl`, `kernel/vmargs.tmxl`, `kernel/vm.tmxl`, `docker/guest/tamxd.c` | [m74-design.md](m74-design.md) | 0105 | `vmfwd_test`, `vmargs_test`, `shell_test`, `vmx_test` | `guest-test` |
| M76a | Geführte Installation vom Stick | `programs/install/main.tmxl`, `programs/install/probe.tmxl`, `kernel/shellmachine.tmxl`, `kernel/pterm.tmxl` | [m76-design.md](m76-design.md) | 0106 | `setup_test`, `parts_test`, `apps_test`, `proc_test`, `desktop_test`, `shell_test` | `installer-test` |
| M76b | Gäste vom Stick | `programs/guests/main.tmxl`, `programs/guests/about.tmxl`, `kernel/setupblock.tmxl`, `scripts/write-stick.ps1` | [m76-design.md](m76-design.md) | 0107 | `parts_test`, `desktop_test`, `apps_test` | `installer-test` |
| M77 | Rohtasten | `kernel/keymap.tmxl`, `kernel/console.tmxl`, `kernel/desktop.tmxl`, `kernel/net/remote.tmxl` | [m77-design.md](m77-design.md) | 0108 | `keymap_test`, `desktop_test`, `remote_test` | `apps-test` |
| M78 | Ein Tonbaukasten: Mischer und FM-Synthesizer | `lib/audio/mix.tmxl`, `lib/audio/opl.tmxl`, `programs/fm.tmxl` | [m78-design.md](m78-design.md) | 0109 | `audio_test` | `apps-test` |
| M79 | Die Rohmaus | `kernel/desktop.tmxl`, `kernel/deskcore.tmxl`, `kernel/net/remote.tmxl`, `clients/web/index.html` | [m79-design.md](m79-design.md) | 0110 | `desktop_test`, `remote_test` | `apps-test` |
| M80 | Gleitkommazahlen | `kernel/fpu.tmxl`, `kernel/tamxl/float.tmxl`, `seed/src/lang/float.rs`, `lib/math.tmxl` | [m80-design.md](m80-design.md) | 0111 | `float_tests.rs`, `float_test`, `float2_test`, `gen_test`, `proc_test`, `math_test` | `threads-test`, `guest-test` |
| M81 | Verknüpfungen wie auf anderen Desktops | `kernel/ppm.tmxl`, `kernel/shortcuts.tmxl`, `kernel/deskshort.tmxl`, `kernel/desktop.tmxl`, `kernel/deskcore.tmxl`, `kernel/shell.tmxl` | [m81-design.md](m81-design.md) | 0113 | `shell_test`, `desktop_test` | `desktop-test` |
| 1.2.0 | Nur, was ein Betriebssystem braucht: Chat, Video und der Satz der Grafikkarte ziehen nach tamxos-apps | `docker/guest/make-guest.sh`, `programs/tone.tmxl`, `scripts/snd-test.ps1` | [m58-design.md](m58-design.md) | 0114 | `apps_test` | `snd-test`, `guest-test` |
| M82 | Vollbild, eine Zeilenkopie für das Übertragen, wo die Sitzung gezeigt wird | `kernel/fb.tmxl`, `kernel/desktop.tmxl`, `kernel/deskcore.tmxl`, `kernel/proc.tmxl`, `lib/sys.tmxl` | [m82-design.md](m82-design.md) | 0116 | `fb_row_test`, `desktop_test` | `desktop-test`, `pass-test` |
| M83 | Finger für Programme | `kernel/desktop.tmxl`, `kernel/net/remote.tmxl`, `clients/web/index.html`, `lib/sys.tmxl`, `programs/fingers.tmxl` | [m83-design.md](m83-design.md) | 0117 | `desktop_test`, `remote_test` | `desktop-test` |
| 1.4.1 | Kacheln im Bündel für den Web-Desktop | `kernel/net/remote.tmxl`, `clients/web/index.html` | [m67-design.md](m67-design.md) | 0118 | `remote_test` | `desktop-test`, `tls-test` |
| 1.4.2 | Die Tastenleiste des Web-Desktops für Programme mit Rohtasten | `clients/web/index.html` | [m83-design.md](m83-design.md) | – | – | `desktop-test` |

## Frühere Meilensteine

Die Meilensteine vor M16 bauten die Sprache, den ersten Kernel, das Netz,
SSH und die Desktops; ihre Seiten beschreiben den Grund, auf dem die
späteren stehen.

| Meilenstein | Thema | Designseite |
|---|---|---|
| M1 | Kernel-Grundlagen | [m1-design.md](m1-design.md) |
| M2 | Netzwerk | [m2-design.md](m2-design.md) |
| M3 | SSH-Server | [m3-design.md](m3-design.md) |
| M4 | Browser-Desktop | [m4-design.md](m4-design.md) |
| M5 | Nativer Client | [m5-design.md](m5-design.md) |
| M6a | Speicher | [m6a-design.md](m6a-design.md) |
| M6b | Der TamXL-Compiler in TamXL | [m6b-design.md](m6b-design.md) |
| M7 | Entwickeln auf TamXOs | [m7-design.md](m7-design.md) |
| M8 | Secret-Werte und die Korrektur schmaler Lokale | [m8-design.md](m8-design.md) |
| M9 | Getaggte Unions, match und normalisierte Loads von Lokalen | [m9-design.md](m9-design.md) |
| M10 | Indextypen, Mehrfach-Fall-Arme und die is-Bindung | [m10-design.md](m10-design.md) |
| M11 | Sicheres Ausführen | [m11-design.md](m11-design.md) |
| M11b | Begrenztes Ausführen | [m11b-design.md](m11b-design.md) |
| M12 | Speichern und Übertragen | [m12-design.md](m12-design.md) |
| M13 | Netzwerk-Robustheit | [m13-design.md](m13-design.md) |
| M14 | Arenen | [m14-design.md](m14-design.md) |
| M15 | Der Seed als Archiv | [m15-design.md](m15-design.md) |
| M16b | Lokaler Bildschirm und Eingabe | [m16b-design.md](m16b-design.md) |
| M18 | Eine moderne Plattform | [m18-design.md](m18-design.md) |
