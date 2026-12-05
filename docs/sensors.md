# Sources des informations

## Températures

| Sonde | Source | Droits | Remarques |
|---|---|---|---|
| GPU NVIDIA | NVML (`nvml.dll`, fourni par le pilote NVIDIA) | utilisateur | Donne aussi les seuils de bridage et d'arrêt, la charge, la VRAM, le ventilateur, la consommation et les fréquences. |
| Zones thermiques ACPI | `Win32_PerfFormattedData_Counters_ThermalZoneInformation` | utilisateur | Sondes de la carte mère exposées par le BIOS. **Ce n'est pas la température du CPU.** |
| Disques | `MSFT_StorageReliabilityCounter` (namespace `ROOT\Microsoft\Windows\Storage`) | **admin** | Associé au disque par `DeviceId` dans `MSFT_PhysicalDisk`. |
| CPU, carte mère, etc. | WMI `ROOT\LibreHardwareMonitor` (ou `ROOT\OpenHardwareMonitor`) | LHM lancé en admin | Utilisé seulement si LibreHardwareMonitor tourne. Nouvelle tentative de connexion toutes les 15 s. |

### Pourquoi pas de température du CPU sans outil tiers

La température des cœurs se lit dans des registres du processeur (MSR) : sur Intel, `IA32_THERM_STATUS` (0x19C) et `IA32_TEMPERATURE_TARGET` (0x1A2, qui donne TjMax) ; sur AMD, le registre SMN du SMU. Seul un pilote noyau (ring 0) peut y accéder. Speccy, HWiNFO, CPU-Z et LibreHardwareMonitor installent tous un pilote pour ça. Windows n'offre aucune API en mode utilisateur pour cette valeur.

## Inventaire (WMI `ROOT\CIMV2`, sauf mention contraire)

| Carte | Classes |
|---|---|
| Système | `Win32_ComputerSystem`, `Win32_OperatingSystem` |
| Processeur | `Win32_Processor` |
| Carte mère & BIOS | `Win32_BaseBoard`, `Win32_BIOS` |
| Mémoire | `Win32_PhysicalMemory` (type déduit de `SMBIOSMemoryType`) |
| GPU | `Win32_VideoController` (+ NVML pour les valeurs en direct) |
| Stockage | `MSFT_PhysicalDisk` (repli sur `Win32_DiskDrive`) + sysinfo pour les volumes |
| Écrans | `WmiMonitorID` (`ROOT\WMI`) |
| Réseau | `Win32_NetworkAdapter WHERE PhysicalAdapter = TRUE`, croisé avec sysinfo par nom de connexion pour le débit |
| Audio | `Win32_SoundDevice` |
| Périphériques | `Win32_PnPEntity WHERE Present = TRUE`, classés par `PNPClass` |

Pour les périphériques, Windows donne souvent des noms génériques (« Souris HID »). Le VID:PID est donc extrait du `DeviceID`, et le fabricant est déduit d'une table de VID courants (`usb_vendor`). Les entrées génériques (hubs, contrôleurs, services Bluetooth…) sont masquées par défaut : voir `GENERIC_PATTERNS`.
