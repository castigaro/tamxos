# M57 – Was die Maschinen können

ADR 0082 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.42.0, der erste Meilenstein von Roadmap 5. M57 liest nur, was der
Prozessor und die IOMMU bieten; eingeschaltet wird nichts.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/virt.tmxl` | `virt_read_cpu`, `virt_decode`, `virt_parse_dmar`, `virt_unit_of`, `virt_read_units`, `virt_init` und die Startzeilen |
| `kernel/arch/x86/acpi.tmxl` | `acpi_dmar_addr`: der ACPI-Durchlauf merkt sich, wo die DMAR-Tabelle liegt |
| `kernel/virt/shellvirt.tmxl` | der Shell-Befehl `virt` |
| `docker/run-qemu.sh` | eine Datei `/data/iommu` fügt für einen Start `intel-iommu,intremap=on` mit `kernel-irqchip=split` hinzu |
| `kernel/virt/tests/virt_test.tmxl` | die Auswertung und eine im Speicher gebaute DMAR-Tabelle |
| `scripts/virt-test.ps1` | der Test auf `tamxos-next` |

## Der Prozessor

CPUID-Blatt 1, Bit 5 von ECX nennt VMX. Erst dann werden die MSRs
gelesen, da sie ohne VMX einen Fehler auslösen:

| MSR | Was `virt_decode` daraus nimmt |
| --- | --- |
| `0x3A` Feature Control | Bit 0 gesperrt, Bit 2 VMX außerhalb von SMX; nutzbar, wenn nicht gesperrt oder Bit 2 gesetzt |
| `0x480` VMX Basic | Bits 30:0 die Revision der VMCS, 44:32 ihre Größe, Bit 55 die echten Steuerbits |
| `0x482` prozessorbasierte Steuerung | Bit 63: die zweite Steuerung darf benutzt werden |
| `0x48B` zweite Steuerung | erlaubte Einsen in Bit 33 EPT, 37 VPID, 39 uneingeschränkter Gast |
| `0x48C` EPT und VPID | Bits 6 vier Stufen, 14 Write-back, 16 Seiten von 2 MiB, 17 Seiten von 1 GiB |

`0x48B` wird nur gelesen, wenn Bit 63 von `0x482` es erlaubt, `0x48C`
nur, wenn EPT oder VPID erlaubt sind.

## Die DMAR-Tabelle

| Offset | Feld |
| --- | --- |
| 36 | Host-Adressbreite minus 1 |
| 37 | Flags, Bit 0 Interrupt-Remapping |
| 48 | Remapping-Strukturen: Typ (u16), Länge (u16), Inhalt |

Typ 0 (DRHD, eine Einheit): Flags bei 4 (Bit 0: alle Geräte des
Segments, die die anderen Einheiten übrig lassen), Segment bei 6,
Registerbasis bei 8, Geräte-Scopes ab 16. Typ 1 (RMRR, ein reservierter
Bereich): Segment bei 6, Basis bei 8, Grenze bei 16, Geräte-Scopes ab
24. Andere Typen werden übersprungen. Ein Geräte-Scope: Art bei 0 (1
Endgerät, 2 Bridge, 3 I/O-APIC, 4 HPET), Länge bei 1, Startbus bei 5,
Pfad aus Gerät- und Funktionspaaren ab 6.

| Grenze | Wert |
| --- | --- |
| Einheiten | 8 (`VIRT_UNITS`) |
| Geräte-Scopes | 64 (`VIRT_SCOPES`) |
| reservierte Bereiche | 8 (`VIRT_RESERVED`) |

Der Registerblock jeder Einheit wird ungecacht eingeblendet für ihre
Version (Offset 0, Bits 7:4 Haupt-, 3:0 Nebenversion), Fähigkeiten (8;
Bit 10: vierstufige Tabellen) und erweiterten Fähigkeiten (16; Bit 1
Invalidierung über eine Warteschlange, Bit 3 Interrupt-Remapping, Bit 6
Durchreichen).

## Welche Einheit ein Gerät abdeckt

`virt_unit_of(bus, dev, func)`: ein Endgeräte-Scope mit einem Pfad aus
einem Element, der das Gerät nennt; sonst ein Bridge-Scope, dessen
sekundärer bis untergeordneter Bus (gelesen über `virt_bridge_buses`,
PCI-Offset 0x18) den Bus des Geräts enthält; sonst die Einheit für alle
Geräte von Segment 0; sonst `VIRT_NONE`. QEMUs IOMMU nennt jedes Gerät
in ihren Scopes, echte PCs geben oft einer Einheit die eingebaute
Grafik und einer anderen alles Übrige.

## Was die Maschinen geantwortet haben

| Maschine | VT-x | EPT | IOMMU |
| --- | --- | --- | --- |
| `tamxos-next` (verschachtelt in KVM auf einem i5-4570) | ja, VMCS 4096 Bytes | vier Stufen, Write-back, 2 MiB, 1 GiB; VPID, uneingeschränkt | keine; mit `/data/iommu` eine Einheit bei `0xfed90000`, Version 1.0, Interrupt-Remapping, Warteschlange, Durchreichen, 9 Scopes für alle 8 Geräte |

| großer Lenovo (M710t, GTX 1650) | ja, VMCS 1024 Bytes, Revision 4 | vier Stufen, Write-back, 2 MiB, 1 GiB; VPID, uneingeschränkt | keine, bis VT-d in der Firmware eingeschaltet war; dann eine Einheit bei `0xfed90000`, Version 1.0, für alle Geräte, Interrupt-Remapping, Warteschlange, Durchreichen, Breite 39 Bits, ein reservierter Bereich `0xde0bf000` bis `0xde0defff` für den USB-Controller `00:14.0`; die GTX 1650 (`01:00.0`) und ihr HDMI-Audioteil (`01:00.1`) hinter dem Root-Port `00:01.0` |

Der Mini-PC war in dieser Runde ausgeschaltet.

## Tests

- `kernel/virt/tests/virt_test.tmxl`: MSR-Werte wie bei Haswell, VMX
  gesperrt, keine zweite Steuerung, kein VMX; eine DMAR-Tabelle mit
  einer Einheit für ein Endgerät, einer für eine Bridge, einer für alle
  Geräte und einem reservierten Bereich; die Einheit jedes Geräts;
  abgeschnittene Tabellen und andere Signaturen; ein Scope, der über
  seine Einheit hinausläuft; keine Einheit für alle Geräte.
- `scripts/virt-test.ps1` (`tamxos-next`): die Startzeilen und `virt`
  auf der verschachtelten Maschine, ein Start mit der IOMMU, deren
  Einheit und Geräte Startprotokoll und `virt` nennen, während jeder
  Selbsttest besteht und SSH antwortet, dann wieder die einfache
  Maschine.
