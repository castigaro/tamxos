# M58 – Ein Hypervisor-Kern

ADR 0083 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.43.0, der zweite Meilenstein von Roadmap 5: Der erste Gast läuft auf
einem Kern von `tamxos-next`, wo VT-x in KVM verschachtelt ist.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/guest.tmxl` | die Records `VmRegs`, `VmExit` und `Guest`, die Tabelle `vm_guests` (4 Plätze, `in core`), die Konstanten `VM_*` und die Ausgabehelfer `vm_out_*` |
| `kernel/virt/vmx.tmxl` | VMX auf einem Kern: `vmx_ready`, `vmx_prepare`, `vmx_core_on`, `vmx_core_off` (seit M85d gerufen über `virt_core_off`), die VMCS (`vmx_write_controls`, `vmx_write_guest`, `vmx_write_host`), `vmx_slice`, `vmx_enter` und jeder VMX-Befehl als `asm proc … in core` |
| `kernel/virt/ept.tmxl` | der Speicher des Gasts: `ept_build`, `ept_free`, `ept_host_frame`, `ept_pointer` |
| `kernel/virt/vmexit.tmxl` | was ein Austritt bedeutet: `vmexit_handle`; der erste Gast `vm_hello_code` |
| `kernel/virt/vm.tmxl` | das Leben eines Gasts: `vm_start_hello`, `vm_end` |
| `kernel/virt/shellvm.tmxl` | der Shell-Befehl `vm` |
| `kernel/proc.tmxl` | `Process.guest`, `proc_start_guest`, `proc_mem_of`, `proc_core_may`, `proc_place`, `proc_place_guest`, `proc_after`, `proc_end` |
| `kernel/sched.tmxl` | `sched_pop` überlässt Gäste den Kernen |
| `kernel/smp.tmxl` | `core_run_guest` (seit M85d `virt_core_run` in `kernel/virt/hyp.tmxl`); `vmx_core_off` in `core_trap` |
| `kernel/pmm.tmxl` | der Besitzer `PMM_OWN_GUEST` |
| `kernel/shell.tmxl` | die Hilfezeile, die Verteilung, `guests:` in `mem` |
| `kernel/virt/tests/ept_test.tmxl`, `vmexit_test.tmxl`, `vmx_test.tmxl` | Host-Tests der Tabellen, der Austritte und der Arithmetik |
| `kernel/tests/proc_test.tmxl` (`test_guests`), `shell_test.tmxl` | der Eintrag im Scheduler; der Befehl ohne VT-x |
| `scripts/vm-test.ps1` | der Test auf `tamxos-next` |

## VMX auf einem Kern

`vmx_ready()` ist wahr, wenn `virt.tmxl` (M57) VMX nutzbar mit EPT,
vierstufigen Tabellen, Write-back und uneingeschränkten Gästen gefunden
hat. Nur Kerne jenseits des ersten treten in den VMX-Root-Betrieb ein:
Der erste Kern führt den eigenen Code des Kernels, jeden Dienst und die
Kernel-Tests aus, und nichts davon darf davon abhängen, was VMX
hinterlässt.

`vmx_prepare()` läuft auf dem ersten Kern vor dem ersten Gast, einmal.
Es rechnet `vmx_setup` (ein `VmxSetup` `in core`) aus den
Fähigkeits-MSRs aus und nimmt für jeden Kern einen VMXON-Bereich:

| Feld | Woher |
| --- | --- |
| `revision` | `virt_cpu.revision` (IA32_VMX_BASIC Bits 30:0) |
| `pin`, `proc1`, `exit`, `entry` | die gewünschten Bits, angepasst durch die echten MSRs `0x48D` bis `0x490`, wenn Bit 55 von IA32_VMX_BASIC gesetzt ist, sonst durch `0x481` bis `0x484` |
| `proc2` | die gewünschten Bits der zweiten Steuerung, angepasst durch `0x48B`, mit VPID, wenn der Prozessor es hat |
| `cr0_fixed0`, `cr0_fixed1`, `cr4_fixed0`, `cr4_fixed1` | `0x486` bis `0x489` |
| `guest_cr0`, `guest_cr4` | die Steuerregister des Real-Mode-Gasts aus den festen Bits |
| `invept_single`, `invept_all` | `0x48C` Bit 20 mit Bit 25 oder 26 |
| `tss_base`, `tss_size` | die TSS-Tabelle von `tss.tmxl` und `sizeof(Tss)` |
| `efer` | das IA32_EFER des Wirts |
| `gdtr` | der GDT-Zeiger nach `tss_init`, als Letztes im Record, da seine 10 Bytes das Folgende aus der Ausrichtung brächten |

Eine Steuerung ist `vmx_adjust(wanted, msr) = (wanted | msr &
0xFFFFFFFF) & (msr >> 32)`: Die Bits der unteren Hälfte werden
erzwungen, die obere Hälfte erlaubt den Rest. Ein Steuerregister ist
`vmx_fixed(v, fixed0, fixed1) = (v | fixed0) & fixed1`. Der
VMXON-Bereich eines Kerns ist ein Frame des Besitzers `PMM_OWN_KERNEL`
mit der Revision im ersten Doppelwort, gehalten in
`vmx_cores[k].region` (64 Plätze; ein Kern mit höherem Index führt nie
einen Gast aus).

`vmx_core_on(c, p)` läuft auf dem Kern am Anfang jeder Zeitscheibe und
tut seine Arbeit einmal, erneut wenn ein Reset CR4.VMXE gelöscht hat:
Ein nicht gesperrtes IA32_FEATURE_CONTROL (`0x3A`) wird mit der Sperre
und VMX außerhalb von SMX geschrieben, ein gesperrtes ohne dieses Bit
scheitert; CR0 wird `(cr0 | fixed0) & fixed1`, CR4 `(cr4 | fixed0 |
VMXE) & fixed1`; `vmxon` nimmt den Bereich. Ohne TSS je Kern, ohne
Bereich oder mit abgewiesenem `vmxon` wird der Kern als `failed`
markiert, das Protokoll des Prozesses erhält `vm: vmxon failed on
cpuN`, und die Zeitscheibe endet mit `PROC_WHY_FAULT`.

`vmx_core_off(c)` führt `vmxoff` auf einem Kern aus, der nach einem
Fehler im eigenen Code anhält (`core_trap`, vor `core_halt` (seit M85c `arch_core_halt`)), da ein
INIT einen Kern im VMX-Betrieb nicht neu starten kann und `smp_restart`
und `cores fault <n>` das brauchen.

## Die VMCS

Die VMCS eines Gasts ist ein Frame des Besitzers `PMM_OWN_GUEST` mit
der Revision im ersten Doppelwort (`vmx_vcpu_make`), freigegeben mit dem
Eintrag (`vmx_vcpu_free`). `vmx_slice` schreibt sie in der ersten
Zeitscheibe des Gasts ganz (`g.fresh`): `vmclear`, `vmptrld`, die
Steuerung, den Gast-Zustand; in jeder späteren Zeitscheibe nur
`vmptrld`. Dann, in jeder Zeitscheibe: INVEPT (single-context für den
EPTP des Gasts, wenn der Prozessor es hat, sonst all-context), der
Wirt-Zustand dieses Kerns und `rip`, `rsp` und `rflags` des Gasts aus
dem Record `Guest`.

Die gewünschte Steuerung, und warum:

| Steuerung | Gewünscht | Warum |
| --- | --- | --- |
| pin-basiert (`0x4000`) | Bit 0 Austritt bei externem Interrupt, Bit 3 bei NMI | der Timer der Zeitscheibe und der Weck-IPI lassen den Gast austreten |
| erste (`0x4002`) | Bit 7 Austritt bei HLT, Bit 24 bei jedem Port-Zugriff, Bit 31 zweite Steuerung | der Gast endet durch Anhalten; jeder Port läuft durch `vmexit_handle`; keine MSR-Bitmap, also tritt jedes `rdmsr` und `wrmsr` aus |
| zweite (`0x401E`) | Bit 1 EPT, Bit 7 uneingeschränkter Gast, Bit 5 VPID bei `virt_cpu.vpid` | Real Mode ohne Paging im Gast; die VPID ist der Platz plus eins |
| Austritt (`0x400C`) | Bit 9 64-Bit-Wirt, Bits 20 und 21 IA32_EFER sichern und laden; nicht Bit 15 | der Interrupt, der die Zeitscheibe beendet hat, wird nicht quittiert, bleibt also anhängig und erreicht `core_trap` nach `sti` |
| Eintritt (`0x4012`) | Bit 15 IA32_EFER laden; nicht Bit 9 | das EFER des Gasts ist 0, und er ist nicht im IA-32e-Modus |

Die übrigen Steuerfelder sind 0: die Ausnahme-Bitmap, Maske und Muster
der Seitenfehler, die Zahl der CR3-Ziele, die MSR-Listen, die
Interrupt-Information des Eintritts, die Gast/Wirt-Masken von CR0 und
CR4 (die Leseschatten halten die Werte des Gasts); der EPT-Zeiger ist
`ept_pointer(g.ept)`, der Link-Zeiger lauter Einsen.

Der Wirt-Zustand (`vmx_write_host`), in jeder Zeitscheibe geschrieben,
da der Gast vorher auf einem anderen Kern gelaufen sein kann: CR0, CR3
und CR4, wie der Kern sie hat; CS `0x08`, ES, SS, DS, FS und GS `0x10`,
TR `TSS_FIRST + 16 × (Index + 1)`; FS-Basis 0, GS-Basis das Postfach
des Kerns (was `core_self` aus IA32_GS_BASE liest), TR-Basis `tss_base +
(Index + 1) × tss_size`; die GDTR-Basis aus dem Setup, die IDTR-Basis
`&core_idt[0]`; SYSENTER CS, ESP und EIP 0; das EFER des Wirts.
HOST_RSP und HOST_RIP schreibt `vmx_enter` bei jedem Eintritt.

Der Gast-Zustand des Real-Mode-Gasts (`vmx_write_guest`): CR0 `((fixed0
& ~(PE | PG)) & fixed1) | ET` (ein uneingeschränkter Gast darf PE und PG
gelöscht lassen; NE bleibt gesetzt), CR4 `fixed0 & fixed1` (VMXE), CR3
0; CS mit den Zugriffsrechten `0x9B`, ES, SS, DS, FS und GS mit `0x93`,
alle mit Selektor 0, Basis 0 und Grenze `0xFFFF`; LDTR unbenutzbar
(`0x10000`); TR ein beschäftigtes 32-Bit-TSS (`0x8B`) mit Grenze
`0xFFFF`; GDTR und IDTR Basis 0, Grenze `0xFFFF`; DR7 `0x400`;
IA32_DEBUGCTL, IA32_EFER, der Aktivitätszustand, der
Unterbrechbarkeitszustand, die anhängigen Debug-Ausnahmen und die
SYSENTER-Felder 0. RIP, RSP und RFLAGS kommen mit jeder Zeitscheibe aus
dem Record (`VM_HELLO_LOAD`, `VM_HELLO_STACK` und 2 am Anfang).

`vmx_enter(regs, launch)` sichert rbx, rbp und r12 bis r15, behält den
Zeiger auf die `VmRegs` auf dem Stack, schaltet Interrupts ab, schreibt
HOST_RSP (`0x6C14`) und HOST_RIP (`0x6C16`, sein Label `.exit`), lädt die
Register des Gasts aus dem Record (Offsets 0 bis 112, rdi zuletzt) und
führt beim ersten Eintritt einer Zeitscheibe `vmlaunch` aus, nach einem
Austritt, der weitergeht, `vmresume`. Ein abgewiesener Eintritt fällt
durch und antwortet 1, was `vmx_slice` als `fault: entry refused, error
N` mit dem Feld des VM-Befehlsfehlers `0x4400` protokolliert. Bei
`.exit` kommt der Prozessor mit den Registern des Gasts und
abgeschalteten Interrupts an: Sie werden in den Record gespeichert, die
Interrupts kommen wieder, und die Antwort ist 0. Die Interrupts sind von
`cpu.cli()` in `core_run_guest` vor `core_arm` bis zum Eintritt aus,
sodass der Timer der Zeitscheibe nicht vor dem Gast feuern und
verloren gehen kann.

Nach einem Austritt liest `vmx_read_exit` den Grund (`0x4402`), die
Qualifikation (`0x6400`), die Befehlslänge (`0x440C`), die physische
Gastadresse (`0x2400`) und die Interrupt-Information (`0x4404`) nach
`g.exit`, RIP, RSP und RFLAGS in den Record, zählt den Austritt und
führt bei einem CPUID-Austritt das `cpuid` des Prozessors selbst für
Blatt und Unterblatt des Gasts nach `g.exit.raw` aus. Dann entscheidet
`vmexit_handle`, was der Gast geschrieben hat oder seine Fehlerzeile
geht aus `g.out` ins Protokoll des Prozesses, und bei `VM_ACT_RUN`
werden das neue `rip` und `rflags` zurückgeschrieben und die Schleife
geht weiter, sofern nicht `Core.stop` oder `kill_pending` gesetzt ist.

`vmx_slice_end` beendet jede Zeitscheibe: `vmclear`, damit der Gast auf
einen anderen Kern gehen und der erste Kern die VMCS freigeben kann;
`lgdt` und `lidt`, da ein VM-Austritt beide Grenzen bei `0xFFFF` lässt;
`sti`.

## EPT

`ept_build(bytes, &frames)` bildet den physischen Gastbereich `[0,
bytes)` (ein Vielfaches von 4 KiB, höchstens 1 GiB) über vier Stufen,
PML4, PDPT, PD und PT, auf frische Frames ab, nur mit Seiten von 4 KiB;
die Tabellen und die Seiten sind Frames des Besitzers `PMM_OWN_GUEST`,
vom pmm genullt. Es antwortet mit der physischen Adresse der PML4 und
den genommenen Frames, oder 0 mit allem wieder freigegeben, wenn ein
Frame ausgeht. Ein MiB nimmt 256 Seiten und 4 Tabellen, 260 Frames;
2 MiB und eine Seite reichen in eine zweite Seitentabelle, 518.

| Eintrag | Bits |
| --- | --- |
| PML4E, PDPTE, PDE | Bits 2:0 lesen, schreiben, ausführen (`0x7`); Bits 51:12 die nächste Tabelle |
| PTE | `0x77`: lesen, schreiben, ausführen, Speichertyp 6 (Write-back) in Bits 5:3, PAT ignorieren in Bit 6; Bits 51:12 der Frame |
| EPTP | die PML4 mit `0x1E`: Speichertyp 6 in Bits 2:0, ein Durchlauf über vier Stufen in Bits 5:3, keine Accessed- und Dirty-Flags |

`ept_free(root)` durchläuft die Tabellen, gibt jede Seite und Tabelle
frei und antwortet, wie viele. `ept_host_frame(root, gpa)` nennt den
Frame, der eine Gastseite hält, 0 ohne einen; der Lader des ersten
Gasts kopiert seinen Code darüber. `ept_pointer(root)` ist der EPTP für
die VMCS.

Der Besitzer `guest` (`PMM_OWN_GUEST` 7, `PMM_OWNERS` 8) zählt als
belegt wie die Frames eines Programms, nie als die des Kernels oder
eines Caches. Die EPT-Tabellen, die Seiten und die VMCS gehören ihm, die
VMXON-Bereiche dem Kernel. `vm_start_hello` prüft zuerst
`proc_mem_avail(admin)` gegen den Speicher des Gasts plus 8 Seiten, wie
der Start eines Programms, damit die Reserve des Nutzers hält; `ps`
zeigt den Speicher eines Gasts als seine Frames mal 4 KiB, `vm`
dasselbe in KiB, und `mem` eine Zeile `guests: N MiB`, solange Frames
gehalten werden. Nichts lagert sie aus: Sie liegen in keinem
Programmfenster, also sieht die Uhr des Swap sie nie.

## Die Austritte

`vmexit_handle(g)` liest `g.exit`, `g.regs`, `g.rip` und `g.rflags`,
darf die Register und `g.rip` ändern, hängt an `g.out` an und antwortet
mit einem von `VM_ACT_RUN` (erneut eintreten), `VM_ACT_SLICE` (die
Zeitscheibe endet, der Gast bleibt bereit), `VM_ACT_HALT` (der Gast ist
zu Ende) und `VM_ACT_FAULT` (der Gast ist mit der Meldung in `g.out` zu
Ende). Bits 15:0 des Grunds sind der Grundgrund, Bit 31 ein
gescheiterter Eintritt. Jede Fehlerzeile endet mit einem Zeilenumbruch.

| Grund | Aktion | Meldung oder Wirkung |
| --- | --- | --- |
| gescheiterter Eintritt (Bit 31) | fault | `fault: entry failed, reason N, qualification 0x…` |
| 1 externer Interrupt | slice | der Timer oder der Weck-IPI; der Interrupt bleibt anhängig |
| 0 Ausnahme, ein NMI (Bits 10:8 der Information 2) | slice | |
| 0 jede andere Ausnahme | fault | `fault: exception N at 0x<rip>` |
| 2 dreifacher Fehler | fault | `fault: triple fault at 0x<rip>` |
| 10 CPUID | run | die Antwort des Prozessors, mit Nullen erweitert; Blatt 1 mit Bit 5 von ECX (VMX) gelöscht und Bit 31 (Hypervisor) gesetzt; Blatt `0x40000000` antwortet `0x40000000` und `TamXOs      ` in EBX, ECX, EDX |
| 12 HLT | halt | |
| 30 Port-Zugriff | run | OUT eines Bytes nach `0x3F8` hängt es an `g.out` an, OUT anderswohin wird verworfen; IN von `0x3FD` (der Leitungsstatus) antwortet `0x60`, IN anderswoher lauter Einsen in der verlangten Größe (die obere Hälfte von RAX bei 4 Bytes gelöscht, bei 1 und 2 erhalten); ein String-Befehl ist `fault: string i/o at 0x<rip>` |
| 31 RDMSR | fault | `fault: rdmsr 0x<ecx> at 0x<rip>` |
| 32 WRMSR | fault | `fault: wrmsr 0x<ecx> at 0x<rip>` |
| 18 VMCALL | fault | `fault: vmcall at 0x<rip>` |
| 28 CR-Zugriff | fault | `fault: cr access at 0x<rip>` |
| 48 EPT-Verletzung | fault | `fault: ept violation at 0x<gpa> (read|write|fetch) rip 0x<rip>` |
| 49 EPT-Fehlkonfiguration | fault | `fault: ept misconfiguration at 0x<gpa> rip 0x<rip>` |
| alles andere | fault | `fault: exit N at 0x<rip>` |

Zwei weitere Meldungen kommen aus `vmx.tmxl`: `fault: entry refused,
error N`, wenn `vmlaunch`, `vmresume`, `vmclear` oder `vmptrld`
abgewiesen wird, und `vm: vmxon failed on cpuN`. Der Timer der
Zeitscheibe (Vektor 32) und der Weck-IPI (52) beenden einen Gast über
den Austritt bei externem Interrupt; da die Austrittssteuerung den
Interrupt nicht quittiert, erreicht er `core_trap` nach `sti`, wo er nur
quittiert wird, da `Core.running` falsch bleibt, solange ein Gast
läuft.

## Der Scheduler

Ein Gast ist ein Eintrag `Process` (M34, M51) mit `guest` auf seinem
Platz in `vm_guests` plus eins, 0 für ein Programm oder einen Thread.
`proc_start_guest` macht ihn wie `proc_start_as` ohne Übersetzung,
Fenster oder Kontext: `base`, `cap`, `low`, `high` und `heap` 0, `owner`
und `win` `PROC_NONE`, der Name `vm hello`, der Zustand `PROC_READY`;
`vm_guests[slot].entry` nennt den Eintrag. `proc_mem_of` antwortet mit
den Frames des Gasts mal 4 KiB.

- Nie der erste Kern. `sched_pop(k, me, region)` überspringt jeden
  Eintrag mit `guest != 0`, wenn `me` 0 ist, in welcher Warteschlange es
  auch sucht, sodass der erste Kern Programme aus der Warteschlange
  eines beschäftigten Kerns stiehlt, Gäste aber dort lässt.
  `proc_core_may` ist für einen Gast wahr (er hat keinen Bereich), also
  nimmt ihn ein Kern. `proc_place` wählt für einen Gast nie Warteschlange
  0, und wenn kein Kern frei und ohne Auftrag ist, wählt
  `proc_place_guest` die Warteschlange eines Kerns: ein gestarteter Kern
  vor einem, der nie geantwortet hat, die wenigsten wartenden Einträge
  unter Gleichen, nie ein Kern, der angehalten hat, Warteschlange 1,
  wenn jeder Kern angehalten hat. `vm_start_hello` weist ohne zweiten
  Kern ab (`smp_online() < 2` oder `sched_nq < 2`).
- `core_run` übergibt einen Eintrag mit `guest != 0` an
  `core_run_guest`: `base` und `cap` 0, `stop` 0, `held` der Eintrag,
  `running` bleibt falsch. Jede Runde: `kill_pending` beendet ihn als
  getötet; `cpu.cli()`, `core_arm(c)`, `vmx_slice(c, g, p)`; die Zeit
  wird `busy_us` und über `sched_charge` angerechnet; eine Zeitscheibe,
  die ohne `stop` oder `kill_pending` unterbrochen endet, pumpt Netz und
  Desktop und geht weiter, oder, wenn etwas wartet (`sched_waiting`),
  schiebt den Eintrag zurück in die eigene Warteschlange des Kerns.
  Jeder andere Weg zurück geht über die Rückwarteschlange mit
  `back_why` und dem Antwort-IPI.
- `proc_after` auf dem ersten Kern: `PROC_WHY_EXIT` beendet den Eintrag
  mit `PROC_END_EXIT` und Code 0; `PROC_WHY_FAULT` beendet ihn mit
  `PROC_END_FAULT` ohne `proc_log_fault`, da die Meldung schon im
  Protokoll steht; `PROC_WHY_PREEMPTED` macht ihn bereit; ein Töten
  behandelt `proc_back` wie bei Programmen.
- `proc_end` ruft `vm_end(slot)` und löscht `guest`: der VMCS-Frame, die
  EPT-Tabellen mit den Seiten und der Platz gehen zurück. `proc_end`
  läuft nur, während der erste Kern den Eintrag hält, und jede
  Zeitscheibe endete mit `vmclear`, also hat dann kein Kern die VMCS
  geladen.
- `kill <id>` (`proc_kill_index`): ein wartender Gast wird entfernt und
  sofort beendet; einer auf einem Kern bekommt `Core.stop` und einen
  Weck-IPI, der den Gast austreten lässt, und `vmx_slice` oder
  `core_run_guest` antwortet `PROC_WHY_KILLED`. Ein `vm kill` oder `vm
  stop` gibt es noch nicht.

## Die Shell

`vm` gibt `vmx: ready` oder `vmx: not available` aus (`vmx_ready`), dann
eine Zeile je benutztem Gast, `guest <slot> pid <pid> <state> exits <n>
<KiB>K` mit dem Zustand, wie `ps` ihn zeigt, oder `no guests`. `vm
hello` startet den ersten Gast für den Nutzer der Shell, jeder darf:
`started <pid> vm hello`, oder `vm: no vt-x with ept and unrestricted
guests`, `vm: no core for guests`, `vm: too many guests` (4 Plätze),
`vm: too many processes`, `vm: not enough memory`. Alles andere
antwortet `usage: vm [hello]`. `ps` zeigt den Eintrag als `vm hello` mit
seinen Frames als Speicher und dem Kern, auf dem er lief, `log <pid>`,
was er geschrieben hat, und seine Fehlerzeile, `kill <pid>` beendet ihn;
`mem` fügt `guests: N MiB` hinzu, solange Frames von Gästen gehalten
werden. Die Formate stehen in `kernel/virt/shellvm.tmxl`, die Beispiele im
Handbuch (`docs/de/guide/shell.md`).

## Der erste Gast

`vm_hello_code()` in `vmexit.tmxl` ist eine `asm proc`, deren
64-Bit-Prolog die Adresse ihres `.start` antwortet; von dort läuft
`bits 16`-Code bei `VM_HELLO_LOAD` (`0x1000`) mit CS, DS und SS 0 und SP
bei `VM_HELLO_STACK` (`0x7000`) in einem Gast von `VM_HELLO_MEM` (1
MiB), jede Adresse `LOAD + .label - .start`, wie es das SMP-Trampolin
tut. Er löscht DS, richtet SI auf seinen Text, lädt DX mit `0x3F8` und
sendet `hello from the guest` und einen Zeilenumbruch Byte für Byte mit
`lodsb` und `out dx, al`, führt einmal `cpuid` mit EAX 1 aus, damit der
Austritt geübt wird, und hält an (`hlt` in einer Schleife).
`vm_start_hello` baut den Speicher, kopiert `VM_HELLO_SIZE` (256) Bytes
von dieser Adresse in den Frame `ept_host_frame(g.ept, VM_HELLO_LOAD)`,
macht die VMCS und den Eintrag. Der Gast braucht 23 Austritte, 21 für
die Bytes, einen für `cpuid` und einen für `hlt`, dazu etwaige
Interrupts, und endet als `done 0` mit der Zeile in seinem Protokoll.

## Gäste, die es gibt

Seit 1.2.0 (ADR 0114) bringt TamXOs nur den kleinen Linux-Gast aus
`docker/guest/` mit; die Sätze darüber hinaus, etwa GPU für die
Grafikkarte, sind Pakete des Repositorys `tamxos-apps`, gebaut auf einem
PC mit Docker. Ihre Sätze werden auf eine Maschine kopiert und laufen
über Versionen von TamXOs hinweg weiter, also bleibt der Hypervisor zu
ihnen kompatibel: das Boot-Protokoll, die Geräte und die Karte des
Gasts unterhalb von 4 GiB, der vsock und der geteilte Speicher. Eine
Änderung, die einen Gast bricht, den es gibt, kommt als Issue in
`tamxos-apps`, damit seine Sätze neu gebaut werden.

## Tests

- `kernel/virt/tests/ept_test.tmxl`: ein pmm über einer statischen Arena; ein
  MiB nimmt 260 Frames des Besitzers `guest` und keinen des Kernels; die
  Bits der Einträge auf jeder Stufe; jede Tabelle und Seite ein einmal
  angetroffener Frame; der Wirt-Frame der ersten, der letzten und nicht
  abgebildeter Seiten auf jeder Stufe; die Seiten genullt und getrennt;
  der EPTP; die Freigabe gibt alles zurück; 2 MiB und eine Seite reichen
  in eine zweite Seitentabelle (518 Frames); keine Größe, eine krumme
  Größe und mehr als ein GiB abgewiesen; genau genug Frames, einer zu
  wenig, 8, 2, 1 und keiner, jeweils ohne etwas genommen zu lassen.
- `kernel/virt/tests/vmexit_test.tmxl`: ein von Hand gefüllter `Guest` für
  jeden Grund der Tabelle: OUT und IN in jeder Größe, String-Zugriffe,
  CPUID-Blatt 1 und `0x40000000`, HLT, ein externer Interrupt, ein NMI
  und ein #GP, ein dreifacher Fehler, EPT-Verletzungen für Lesen,
  Schreiben und Holen, eine Fehlkonfiguration, ein gescheiterter
  Eintritt, `rdmsr`, `wrmsr`, `vmcall`, ein CR-Zugriff und ein
  unbekannter Grund, mit Aktion, Registern, `rip` und den Bytes in
  `out`; die Opcodes des ersten Gasts, der Port, der Text, `cpuid`
  direkt vor `hlt` und die Adresse des Texts in seinem `mov`.
- `kernel/virt/tests/vmx_test.tmxl`: `vmx_adjust` mit der gewünschten
  Steuerung durch typische MSRs, `vmx_fixed`, CR0 und CR4 des Wirts und
  des Gasts; die einzigen Teile von `vmx.tmxl`, die ohne VMX-Befehl
  laufen.
- `kernel/tests/proc_test.tmxl`, `test_guests` (442 bis 447): der
  Eintrag eines Gasts ohne Code, Fenster oder Kontext und sein Speicher
  aus den Frames; in die Warteschlange des Kerns gelegt, auch während
  Programme auf dem ersten Kern laufen; der erste Kern stiehlt ein
  Programm, lässt den Gast aber; der Kern nimmt ihn; ein Anhalten
  beendet ihn als `done` mit freiem Platz; ein Fehler beendet ihn mit
  der Meldung, die der Kern protokolliert hat, und ohne Zeile `fault:
  #`; ein unterbrochener Gast wartet wieder; einer, der gelegt wird,
  während der Kern in einem Auftrag, aus oder angehalten ist, geht
  trotzdem in die Warteschlange eines Kerns; ein Töten eines wartenden
  Gasts beendet ihn mit seinem Platz.
- `kernel/tests/shell_test.tmxl`: die Hilfezeile, und auf einem Host
  ohne VT-x antwortet `vm` mit `vmx: not available` und `no guests`, `vm
  hello` wird abgewiesen, `vm x` gibt die Verwendung aus.
- `scripts/vm-test.ps1` (`tamxos-next`, verschachtelt): `vm` nennt VT-x
  bereit und keinen Gast; `vm hello` zweimal, jeder Gast `done 0` auf
  einem Kern jenseits des ersten binnen 10 s mit `hello from the guest`
  in seinem Protokoll und ohne Fehler, `version` antwortet direkt nach
  dem Start; danach kein Gast gelistet, die Kerne laufen mit
  unveränderten Neustarts, keine Zeile `smp: cpu N stopped` im
  Startprotokoll dazugekommen, der freie Speicher binnen eines MiB
  zurück und keine Zeile `guests:` in `mem`.

## Bekannte Grenzen von M58

Keine MSR-Bitmap, also beendet jedes `rdmsr` und `wrmsr` den Gast;
EPT-Seiten nur von 4 KiB und höchstens 1 GiB je Gast; kein `vm kill`
oder `vm stop` (`kill <id>` geht); eine virtuelle CPU je Gast; höchstens
4 Gäste (`VM_SLOTS`); Gäste nur auf Kernen jenseits des ersten und nie
auf einer Maschine mit einem Kern; ein Kern, der in der
Austrittsbehandlung eines Gasts stirbt, hinterlässt keine Fehlermeldung
im Protokoll (der erste Kern beendet den Eintrag als gescheitert ohne
Zeile); die VMCS wird in der ersten Zeitscheibe ganz und der
Wirt-Zustand in jeder geschrieben; eine EPT-Verletzung beendet den Gast,
statt ein Gerät nachzubilden; kein Interrupt erreicht einen Gast.

## Was M59 braucht

Das Linux-Boot-Protokoll (`bzImage` und eine initramfs von TamFS,
`boot_params`, ein Gast im Protected und Long Mode mit eigenem CR0 und
CR4 hinter den Masken und der IA-32e-Eintrittssteuerung); mehr Speicher
je Gast mit EPT-Seiten von 2 MiB; die MSR-Bitmap und die MSRs, die Linux
erwartet; ein 16550 mit Eingabe und die Konsole des Gasts in einem
Shell-Fenster; ein lokaler APIC je virtueller CPU mit
Interrupt-Einspeisung, ein I/O-APIC, ein Timer und die ACPI-Tabellen;
EPT-Verletzungen als Weg zu nachgebildeten Geräten; `vm start <Name>`
und `vm stop`; das Gast-Image aus `docker/guest/`.
