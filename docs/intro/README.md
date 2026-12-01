# TamXOs – an introduction

This short series explains what TamXOs is, what the project holds, how
you build it yourself, how it gets onto a USB stick and how it runs on a
PC – first from the stick alone, then installed on the PC's disk, if you
want, next to the system that is there already.

It is written for people who know their way around a computer and a
command line, but not around operating systems. You need no knowledge of
TamXL, the language TamXOs is written in; [the course](../course/README.md)
teaches it.

## Parts

| Part | Content |
| --- | --- |
| [1 – What TamXOs is](01-what-is-tamxos.md) | the idea, what TamXOs can do and what not, the parts of the project, where it runs |
| [2 – Building it and the stick](02-build-and-stick.md) | the tools, building the compiler and the image, the stick image, writing it on Windows or Linux |
| [3 – Trying it on a PC](03-try-on-a-pc.md) | booting the stick, the first start, the shell, the network, logging in from another computer, the boot log |
| [4 – Installing it](04-install.md) | on a whole disk or next to Linux, the GRUB entry, updating and removing it again |

Each part ends with what you have reached and what comes next. The
[installation reference](../guide/install.md) gathers the checklists,
commands and fixes in one page, and the [user guide](../guide/README.md)
describes every command.

## A word on drivers

TamXOs drives only a handful of devices: SATA and NVMe disks, USB
keyboards, mice and sticks, a few Intel and Realtek network cards, and
the screen the firmware sets up. That is not different in kind from any
other operating system – each one runs only on the hardware it has
drivers for – it is only a much shorter list. The stick shows on your PC
what works before anything on its disk changes.
