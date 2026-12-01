# TamXOs – eine Einführung

Diese kurze Reihe erklärt, was TamXOs ist, was das Projekt enthält, wie
du es selbst baust, wie es auf einen USB-Stick kommt und wie es auf einem
PC läuft – erst nur vom Stick, dann auf Wunsch auf der Platte des PCs
installiert, auch neben dem System, das schon darauf ist.

Sie richtet sich an Leute, die sich mit einem Rechner und einer
Kommandozeile auskennen, aber nicht mit Betriebssystemen. Kenntnisse von
TamXL, der Sprache, in der TamXOs geschrieben ist, brauchst du nicht;
[der Kurs](../course/README.md) bringt sie bei.

## Teile

| Teil | Inhalt |
| --- | --- |
| [1 – Was TamXOs ist](01-what-is-tamxos.md) | die Idee, was TamXOs kann und was nicht, die Teile des Projekts, wo es läuft |
| [2 – Bauen und der Stick](02-build-and-stick.md) | die Werkzeuge, den Compiler und das Image bauen, das Stick-Image, unter Windows oder Linux schreiben |
| [3 – Auf einem PC ausprobieren](03-try-on-a-pc.md) | vom Stick starten, der erste Start, die Shell, das Netzwerk, Anmelden von einem anderen Rechner, das Boot-Protokoll |
| [4 – Installieren](04-install.md) | auf eine ganze Platte oder neben Linux, der GRUB-Eintrag, aktualisieren und wieder entfernen |

Jeder Teil endet damit, was du erreicht hast und was als Nächstes kommt.
Das [Installations-Nachschlagewerk](../guide/install.md) sammelt die
Prüflisten, Befehle und Lösungen auf einer Seite, und das
[Benutzerhandbuch](../guide/README.md) beschreibt jeden Befehl.

## Ein Wort zu den Treibern

TamXOs steuert nur eine Handvoll Geräte: SATA- und NVMe-Platten,
USB-Tastaturen, -Mäuse und -Sticks, einige Netzwerkkarten von Intel und
Realtek und den Bildschirm, den die Firmware einrichtet. Grundsätzlich
ist das bei jedem anderen Betriebssystem nicht anders – jedes läuft nur
auf der Hardware, für die es Treiber hat –, die Liste ist nur viel kürzer.
Der Stick zeigt auf deinem PC, was geht, bevor sich auf seiner Platte
etwas ändert.
