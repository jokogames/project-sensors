# Architecture

Application de bureau Windows, en un seul binaire Rust : `pc-sensors.exe`.

## Modules (`src/`)

| Fichier | Rôle |
|---|---|
| `main.rs` | Point d'entrée et fenêtre eframe (maximisée). Gère aussi les modes `--dump` et `--screenshot`. |
| `model.rs` | Structures partagées entre les threads de collecte et l'interface (`Shared`, `Live`, `Section`, `Device`, `TempReading`…). |
| `collector.rs` | Les deux threads de collecte, qui écrivent dans un `Arc<Mutex<Shared>>`. |
| `wmi_info.rs` | Tout ce qui passe par WMI : inventaire des composants, périphériques PnP, températures ACPI, SMART et LibreHardwareMonitor. |
| `elevation.rs` | Détection des droits administrateur et relance avec UAC (`ShellExecuteW "runas"`). |
| `ui.rs` | Interface egui sur une seule page : bandeau de jauges et résumé, puis 3 colonnes de cartes. |

## Threads

```
fast-sensors (toutes les 1 s)        inventory (une fois, puis toutes les 10 s)
  sysinfo : CPU, RAM, volumes,         WMI : composants (une fois)
            réseau, processus          WMI : périphériques PnP (10 s, ou sur ⟳)
  NVML    : GPU NVIDIA
  WMI     : températures
        │                                   │
        └────────► Arc<Mutex<Shared>> ◄─────┘
                          │
                   UI egui (repaint demandé par les threads)
```

Les connexions WMI ne sont pas `Send`. Chaque thread ouvre donc les siennes, et COM est initialisé par la crate `wmi`.

L'historique des températures (120 points, 1 par seconde), avec le min et le max, est tenu par le thread rapide dans `Live::temp_stats`.
