# PC Sensors

Panel Windows en Rust (egui) qui affiche les infos détaillées du PC, avec les températures mises en avant.

## Une seule page

- **Bandeau du haut** : une jauge circulaire par sonde de température (verte, orange ou rouge selon le seuil, mini-courbe des 2 dernières minutes, min et max au survol), des jauges de charge CPU, RAM, GPU et VRAM, et un résumé du matériel (« En un coup d'œil »).
- **Colonne 1** : système, carte mère et BIOS ; processeur (une barre par thread) ; mémoire (utilisation et barrettes par emplacement).
- **Colonne 2** : carte graphique (avec l'écran, la charge, la VRAM, le ventilateur, les fréquences et les seuils thermiques) ; stockage (disques physiques, santé, volumes) ; processus actifs.
- **Colonne 3** : réseau et audio (avec le débit en direct) ; périphériques branchés, avec leur bus, leur fabricant et leur VID:PID au survol.

## Sources des températures

| Sonde | Source | Droits |
|---|---|---|
| GPU NVIDIA | NVML (pilote NVIDIA) | utilisateur |
| Zones thermiques ACPI | compteurs de perf. `ThermalZoneInformation` | utilisateur |
| Disques (SMART) | `MSFT_StorageReliabilityCounter` | **administrateur** (bouton « Relancer en administrateur ») |
| CPU par cœur, carte mère, etc. | WMI de [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) s'il tourne | LHM lancé en admin |

Windows ne donne pas la température du CPU sans pilote noyau. Si LibreHardwareMonitor tourne en arrière-plan, le panel trouve ses sondes tout seul.

## Utilisation

```powershell
./run.ps1
```

`./run.ps1 -Test` lance les tests, `./run.ps1 -Help` liste les options.

Mode console, pour diagnostiquer (build debug, car la build release n'a pas de console) :

```powershell
./run.ps1 -Debug --dump
```

Pour capturer la fenêtre en PNG après 6 s (avec `--scroll <px>` en option) :

```powershell
./run.ps1 -Debug --screenshot capture.png
```
