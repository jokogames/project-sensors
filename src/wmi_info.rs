//! Everything read through WMI: component inventory, PnP devices and
//! temperature sources that Windows exposes (ACPI thermal zones, SMART,
//! LibreHardwareMonitor when it is running).

use std::collections::HashMap;

use wmi::{Variant, WMIConnection};

use crate::model::{Component, Device, Section, TempReading};

pub type Row = HashMap<String, Variant>;

pub fn query(con: &WMIConnection, q: &str) -> Vec<Row> {
    con.raw_query::<Row>(q).unwrap_or_default()
}

/// String value of a property (numbers are formatted, null -> "").
pub fn s(row: &Row, key: &str) -> String {
    match row.get(key) {
        Some(Variant::String(v)) => v.trim().to_string(),
        Some(Variant::Bool(b)) => if *b { "Oui" } else { "Non" }.into(),
        Some(v) => u(row, key).map(|n| n.to_string()).unwrap_or_else(|| {
            if let Variant::Array(a) = v {
                utf16_array(a)
            } else {
                String::new()
            }
        }),
        None => String::new(),
    }
}

/// Numeric value of a property (WMI returns uint64 as strings).
pub fn u(row: &Row, key: &str) -> Option<u64> {
    match row.get(key)? {
        Variant::String(v) => v.trim().parse().ok(),
        Variant::I1(v) => Some(*v as u64),
        Variant::I2(v) => Some(*v as u64),
        Variant::I4(v) => Some(*v as u64),
        Variant::I8(v) => Some(*v as u64),
        Variant::UI1(v) => Some(*v as u64),
        Variant::UI2(v) => Some(*v as u64),
        Variant::UI4(v) => Some(*v as u64),
        Variant::UI8(v) => Some(*v),
        Variant::R4(v) => Some(*v as u64),
        Variant::R8(v) => Some(*v as u64),
        _ => None,
    }
}

pub fn f(row: &Row, key: &str) -> Option<f64> {
    match row.get(key)? {
        Variant::R4(v) => Some(*v as f64),
        Variant::R8(v) => Some(*v),
        Variant::String(v) => v.trim().parse().ok(),
        _ => u(row, key).map(|v| v as f64),
    }
}

/// Decodes the uint16[] strings used by WmiMonitorID.
fn utf16_array(a: &[Variant]) -> String {
    let chars: Vec<u16> = a
        .iter()
        .filter_map(|v| match v {
            Variant::UI1(c) => Some(*c as u16),
            Variant::UI2(c) => Some(*c),
            Variant::I4(c) => Some(*c as u16),
            Variant::UI4(c) => Some(*c as u16),
            _ => None,
        })
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&chars).trim().to_string()
}

pub fn human_bytes(b: u64) -> String {
    const UNITS: [&str; 6] = ["o", "Ko", "Mo", "Go", "To", "Po"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} o")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

fn push(details: &mut Vec<(String, String)>, k: &str, v: impl Into<String>) {
    let v = v.into();
    if !v.is_empty() && v != "0" {
        details.push((k.to_string(), v));
    }
}

fn with_unit(v: String, unit: &str) -> String {
    if v.is_empty() || v == "0" {
        String::new()
    } else {
        format!("{v} {unit}")
    }
}

fn wmi_date(v: &str) -> String {
    // "20230115000000.000000+000" -> "15/01/2023"
    if v.len() >= 8 && v[..8].chars().all(|c| c.is_ascii_digit()) {
        format!("{}/{}/{}", &v[6..8], &v[4..6], &v[..4])
    } else {
        v.to_string()
    }
}

fn mem_type(code: u64) -> &'static str {
    match code {
        20 => "DDR",
        21 => "DDR2",
        24 => "DDR3",
        26 => "DDR4",
        27 => "LPDDR",
        28 => "LPDDR2",
        29 => "LPDDR3",
        30 => "LPDDR4",
        34 => "DDR5",
        35 => "LPDDR5",
        _ => "",
    }
}

fn bus_type(code: u64) -> &'static str {
    match code {
        1 => "SCSI",
        3 => "ATA",
        6 => "Fibre Channel",
        7 => "USB",
        8 => "RAID",
        9 => "iSCSI",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        17 => "NVMe",
        _ => "Inconnu",
    }
}

fn media_type(code: u64) -> &'static str {
    match code {
        3 => "HDD",
        4 => "SSD",
        5 => "SCM",
        _ => "Non spécifié",
    }
}

fn health(code: u64) -> &'static str {
    match code {
        0 => "✔ Sain",
        1 => "⚠ Avertissement",
        2 => "✖ Défaillant",
        _ => "Inconnu",
    }
}

/// Full component inventory. Slow (a few hundred ms), done once.
pub fn components(cim: &WMIConnection) -> Vec<Section> {
    let mut sections = Vec::new();

    // --- Système -------------------------------------------------------
    let mut sys = Vec::new();
    for cs in query(
        cim,
        "SELECT Manufacturer, Model, SystemType, Name FROM Win32_ComputerSystem",
    ) {
        let mut d = Vec::new();
        push(&mut d, "Fabricant", s(&cs, "Manufacturer"));
        push(&mut d, "Modèle", s(&cs, "Model"));
        push(&mut d, "Architecture", s(&cs, "SystemType"));
        sys.push(Component {
            name: s(&cs, "Name"),
            details: d,
        });
    }
    for os in query(
        cim,
        "SELECT Caption, Version, BuildNumber, OSArchitecture, InstallDate, LastBootUpTime, RegisteredUser FROM Win32_OperatingSystem",
    ) {
        let mut d = Vec::new();
        push(&mut d, "Version", s(&os, "Version"));
        push(&mut d, "Build", s(&os, "BuildNumber"));
        push(&mut d, "Architecture", s(&os, "OSArchitecture"));
        push(&mut d, "Installé le", wmi_date(&s(&os, "InstallDate")));
        push(
            &mut d,
            "Dernier démarrage",
            wmi_date(&s(&os, "LastBootUpTime")),
        );
        sys.push(Component {
            name: s(&os, "Caption"),
            details: d,
        });
    }
    sections.push(Section {
        title: "Système",
        items: sys,
    });

    // --- Processeur ----------------------------------------------------
    let cpus = query(
        cim,
        "SELECT Name, Manufacturer, NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed, \
         L2CacheSize, L3CacheSize, SocketDesignation, VirtualizationFirmwareEnabled, ProcessorId FROM Win32_Processor",
    )
    .into_iter()
    .map(|p| {
        let mut d = Vec::new();
        push(&mut d, "Fabricant", s(&p, "Manufacturer"));
        push(&mut d, "Cœurs / Threads", format!("{} / {}", s(&p, "NumberOfCores"), s(&p, "NumberOfLogicalProcessors")));
        push(&mut d, "Fréquence max", with_unit(s(&p, "MaxClockSpeed"), "MHz"));
        if let Some(l2) = u(&p, "L2CacheSize") {
            push(&mut d, "Cache L2", human_bytes(l2 * 1024));
        }
        if let Some(l3) = u(&p, "L3CacheSize") {
            push(&mut d, "Cache L3", human_bytes(l3 * 1024));
        }
        push(&mut d, "Socket", s(&p, "SocketDesignation"));
        push(&mut d, "Virtualisation (VT-x/AMD-V)", s(&p, "VirtualizationFirmwareEnabled"));
        push(&mut d, "ID", s(&p, "ProcessorId"));
        Component { name: s(&p, "Name"), details: d }
    })
    .collect();
    sections.push(Section {
        title: "Processeur",
        items: cpus,
    });

    // --- Carte mère / BIOS --------------------------------------------
    let mut board = Vec::new();
    for b in query(
        cim,
        "SELECT Manufacturer, Product, Version, SerialNumber FROM Win32_BaseBoard",
    ) {
        let mut d = Vec::new();
        push(&mut d, "Fabricant", s(&b, "Manufacturer"));
        push(&mut d, "Révision", s(&b, "Version"));
        push(&mut d, "N° de série", s(&b, "SerialNumber"));
        board.push(Component {
            name: format!("{} {}", s(&b, "Manufacturer"), s(&b, "Product")),
            details: d,
        });
    }
    for b in query(
        cim,
        "SELECT Manufacturer, SMBIOSBIOSVersion, ReleaseDate, SMBIOSMajorVersion, SMBIOSMinorVersion FROM Win32_BIOS",
    ) {
        let mut d = Vec::new();
        push(&mut d, "Version", s(&b, "SMBIOSBIOSVersion"));
        push(&mut d, "Date", wmi_date(&s(&b, "ReleaseDate")));
        push(
            &mut d,
            "SMBIOS",
            format!(
                "{}.{}",
                s(&b, "SMBIOSMajorVersion"),
                s(&b, "SMBIOSMinorVersion")
            ),
        );
        board.push(Component {
            name: format!("BIOS {}", s(&b, "Manufacturer")),
            details: d,
        });
    }
    sections.push(Section {
        title: "Carte mère & BIOS",
        items: board,
    });

    // --- Mémoire --------------------------------------------------------
    let ram = query(
        cim,
        "SELECT DeviceLocator, BankLabel, Manufacturer, PartNumber, Capacity, Speed, ConfiguredClockSpeed, \
         SMBIOSMemoryType, SerialNumber FROM Win32_PhysicalMemory",
    )
    .into_iter()
    .map(|m| {
        let mut d = Vec::new();
        push(&mut d, "Emplacement", format!("{} {}", s(&m, "BankLabel"), s(&m, "DeviceLocator")).trim().to_string());
        push(&mut d, "Fabricant", s(&m, "Manufacturer"));
        push(&mut d, "Type", mem_type(u(&m, "SMBIOSMemoryType").unwrap_or(0)));
        push(&mut d, "Fréquence nominale", with_unit(s(&m, "Speed"), "MT/s"));
        push(&mut d, "Fréquence configurée", with_unit(s(&m, "ConfiguredClockSpeed"), "MT/s"));
        push(&mut d, "N° de série", s(&m, "SerialNumber"));
        let cap = u(&m, "Capacity").map(human_bytes).unwrap_or_default();
        Component { name: format!("{cap} — {}", s(&m, "PartNumber")), details: d }
    })
    .collect();
    sections.push(Section {
        title: "Mémoire (RAM)",
        items: ram,
    });

    // --- Cartes graphiques ---------------------------------------------
    let gpus = query(
        cim,
        "SELECT Name, DriverVersion, DriverDate, VideoProcessor, AdapterRAM, CurrentHorizontalResolution, \
         CurrentVerticalResolution, CurrentRefreshRate, Status FROM Win32_VideoController",
    )
    .into_iter()
    .map(|g| {
        let mut d = Vec::new();
        push(&mut d, "Processeur vidéo", s(&g, "VideoProcessor"));
        push(&mut d, "Pilote", s(&g, "DriverVersion"));
        push(&mut d, "Date du pilote", wmi_date(&s(&g, "DriverDate")));
        if let Some(r) = u(&g, "AdapterRAM") {
            push(&mut d, "Mémoire (WMI, plafonnée à 4 Go)", human_bytes(r));
        }
        if u(&g, "CurrentHorizontalResolution").is_some() {
            push(
                &mut d,
                "Affichage",
                format!(
                    "{} × {} @ {} Hz",
                    s(&g, "CurrentHorizontalResolution"),
                    s(&g, "CurrentVerticalResolution"),
                    s(&g, "CurrentRefreshRate")
                ),
            );
        }
        push(&mut d, "État", s(&g, "Status"));
        Component { name: s(&g, "Name"), details: d }
    })
    .collect();
    sections.push(Section {
        title: "Carte(s) graphique(s)",
        items: gpus,
    });

    // --- Stockage --------------------------------------------------------
    let storage = WMIConnection::with_namespace_path("ROOT\\Microsoft\\Windows\\Storage")
        .map(|st| {
            query(
                &st,
                "SELECT DeviceId, FriendlyName, MediaType, BusType, Size, HealthStatus, SerialNumber, FirmwareVersion FROM MSFT_PhysicalDisk",
            )
            .into_iter()
            .map(|p| {
                let mut d = Vec::new();
                push(&mut d, "Type", media_type(u(&p, "MediaType").unwrap_or(0)));
                push(&mut d, "Interface", bus_type(u(&p, "BusType").unwrap_or(0)));
                push(&mut d, "Capacité", u(&p, "Size").map(human_bytes).unwrap_or_default());
                push(&mut d, "Santé", health(u(&p, "HealthStatus").unwrap_or(99)));
                push(&mut d, "Firmware", s(&p, "FirmwareVersion"));
                push(&mut d, "N° de série", s(&p, "SerialNumber"));
                push(&mut d, "Disque n°", s(&p, "DeviceId"));
                Component { name: s(&p, "FriendlyName"), details: d }
            })
            .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let storage = if storage.is_empty() {
        query(
            cim,
            "SELECT Model, Size, InterfaceType, MediaType, SerialNumber FROM Win32_DiskDrive",
        )
        .into_iter()
        .map(|p| {
            let mut d = Vec::new();
            push(&mut d, "Interface", s(&p, "InterfaceType"));
            push(&mut d, "Type", s(&p, "MediaType"));
            push(
                &mut d,
                "Capacité",
                u(&p, "Size").map(human_bytes).unwrap_or_default(),
            );
            push(&mut d, "N° de série", s(&p, "SerialNumber"));
            Component {
                name: s(&p, "Model"),
                details: d,
            }
        })
        .collect()
    } else {
        storage
    };
    sections.push(Section {
        title: "Stockage",
        items: storage,
    });

    // --- Écrans ----------------------------------------------------------
    let monitors = WMIConnection::with_namespace_path("ROOT\\WMI")
        .map(|w| {
            query(&w, "SELECT UserFriendlyName, ManufacturerName, ProductCodeID, YearOfManufacture, Active FROM WmiMonitorID")
                .into_iter()
                .map(|m| {
                    let mut d = Vec::new();
                    push(&mut d, "Fabricant (code PnP)", s(&m, "ManufacturerName"));
                    push(&mut d, "Code produit", s(&m, "ProductCodeID"));
                    push(&mut d, "Année de fabrication", s(&m, "YearOfManufacture"));
                    push(&mut d, "Actif", s(&m, "Active"));
                    let mut name = s(&m, "UserFriendlyName");
                    if name.is_empty() {
                        name = "Écran générique".into();
                    }
                    Component { name, details: d }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    sections.push(Section {
        title: "Écrans",
        items: monitors,
    });

    // --- Réseau ----------------------------------------------------------
    let nets = query(
        cim,
        "SELECT Name, Manufacturer, MACAddress, Speed, NetConnectionStatus, NetConnectionID FROM Win32_NetworkAdapter WHERE PhysicalAdapter = TRUE",
    )
    .into_iter()
    .map(|n| {
        let mut d = Vec::new();
        push(&mut d, "Connexion", s(&n, "NetConnectionID"));
        push(&mut d, "Fabricant", s(&n, "Manufacturer"));
        push(&mut d, "Adresse MAC", s(&n, "MACAddress"));
        let status = match u(&n, "NetConnectionStatus") {
            Some(2) => "● Connecté",
            Some(7) => "○ Câble débranché / déconnecté",
            Some(0) => "○ Déconnecté",
            Some(1) => "Connexion…",
            Some(_) => "Autre",
            None => "",
        };
        push(&mut d, "État", status);
        if let Some(sp) = u(&n, "Speed").filter(|s| *s > 0 && *s < u64::MAX / 2) {
            push(&mut d, "Débit du lien", format!("{} Mb/s", sp / 1_000_000));
        }
        Component { name: s(&n, "Name"), details: d }
    })
    .collect();
    sections.push(Section {
        title: "Réseau",
        items: nets,
    });

    // --- Audio -----------------------------------------------------------
    let audio = query(
        cim,
        "SELECT Name, Manufacturer, Status FROM Win32_SoundDevice",
    )
    .into_iter()
    .map(|a| {
        let mut d = Vec::new();
        push(&mut d, "Fabricant", s(&a, "Manufacturer"));
        push(&mut d, "État", s(&a, "Status"));
        Component {
            name: s(&a, "Name"),
            details: d,
        }
    })
    .collect();
    sections.push(Section {
        title: "Audio",
        items: audio,
    });

    sections
}

const GENERIC_PATTERNS: &[&str] = &[
    "root hub",
    "hub usb",
    "usb hub",
    "hub racine",
    "concentrateur",
    "generic usb hub",
    "usb composite",
    "usb composite device",
    "périphérique usb composite",
    "hid-compliant",
    "conforme hid",
    "périphérique d’entrée usb",
    "périphérique d'entrée usb",
    "usb input device",
    "contrôleur hôte",
    "host controller",
    "enumerator",
    "énumérateur",
    "rfcomm",
    "protocol tdi",
    "protocole tdi",
    "microsoft bluetooth le",
    "avrcp",
    "service de",
    "service ",
    "hands-free",
    "mains libres",
    "a2dp",
    "audio endpoint",
    "point de terminaison",
    "contrôleur système",
    "vendor-defined",
    "défini par le fabricant",
    "défini par le fournisseur",
    "consumer control",
    "contrôle consommateur",
    "contrôleur de consommateur",
    "system controller",
    "high definition audio",
    "pilote de",
];

fn classify(class: &str) -> Option<(&'static str, &'static str)> {
    Some(match class {
        "Keyboard" => ("Claviers", "⌨"),
        "Mouse" => ("Souris & pointage", "🖱"),
        "HIDClass" => ("Périphériques HID", "🕹"),
        "XnaComposite" | "XboxComposite" => ("Manettes", "🎮"),
        "USB" => ("USB", "🔌"),
        "Bluetooth" => ("Bluetooth", "📶"),
        "MEDIA" => ("Audio", "🔊"),
        "AudioEndpoint" => ("Entrées / sorties audio", "🎧"),
        "Camera" | "Image" => ("Caméras", "📷"),
        "Monitor" => ("Écrans", "📺"),
        "DiskDrive" => ("Disques", "💾"),
        "WPD" => ("Appareils portables", "📱"),
        "Printer" => ("Imprimantes", "🖨"),
        "Ports" => ("Ports série / COM", "🔗"),
        "Biometric" => ("Biométrie", "🔒"),
        "SmartCardReader" => ("Lecteurs de cartes", "💳"),
        _ => return None,
    })
}

/// Present PnP devices, grouped in user-facing categories.
pub fn devices(cim: &WMIConnection) -> Vec<Device> {
    let mut out: Vec<Device> = query(
        cim,
        "SELECT Name, Manufacturer, Status, PNPClass, DeviceID FROM Win32_PnPEntity WHERE Present = TRUE",
    )
    .into_iter()
    .filter_map(|r| {
        let class = s(&r, "PNPClass");
        let (category, icon) = classify(&class)?;
        let name = s(&r, "Name");
        if name.is_empty() {
            return None;
        }
        let device_id = s(&r, "DeviceID");
        let up = device_id.to_ascii_uppercase();
        let bus = if up.starts_with("BTH") || up.contains("BTHENUM") || up.contains("{00001124") || up.contains("BTHLE") {
            "Bluetooth"
        } else if up.starts_with("USB") || up.contains("VID_") {
            "USB"
        } else if up.starts_with("HID\\") {
            "HID"
        } else if up.starts_with("SWD\\") {
            "Logiciel"
        } else if up.starts_with("PCI") || up.starts_with("HDAUDIO") {
            "Interne (PCI)"
        } else if up.starts_with("DISPLAY") {
            "Vidéo"
        } else if up.starts_with("ACPI") {
            "Interne (ACPI)"
        } else {
            "Autre"
        };
        let lower = name.to_lowercase();
        let generic = GENERIC_PATTERNS.iter().any(|p| lower.contains(p));
        let vid = id_after(&up, "VID_");
        let pid = id_after(&up, "PID_");
        let mut manufacturer = s(&r, "Manufacturer");
        if let Some(v) = vid.as_deref().and_then(usb_vendor)
            && (manufacturer.is_empty() || manufacturer.starts_with('(') || manufacturer == "Microsoft") {
                manufacturer = v.to_string();
            }
        let ids = match (vid, pid) {
            (Some(v), Some(p)) => format!("{v}:{p}"),
            _ => String::new(),
        };
        Some(Device {
            category,
            icon,
            name,
            manufacturer,
            ids,
            status: s(&r, "Status"),
            bus,
            device_id,
            generic,
        })
    })
    .collect();
    out.sort_by(|a, b| {
        a.category
            .cmp(b.category)
            .then(a.generic.cmp(&b.generic))
            .then(a.name.cmp(&b.name))
    });
    out
}

/// Holds the WMI connections used for temperature polling (one per namespace).
pub struct TempSources {
    cim: Option<WMIConnection>,
    storage: Option<WMIConnection>,
    lhm: Option<WMIConnection>,
    lhm_retry: u32,
    disk_names: HashMap<String, String>,
}

impl TempSources {
    pub fn new() -> Self {
        let storage = WMIConnection::with_namespace_path("ROOT\\Microsoft\\Windows\\Storage").ok();
        let disk_names = storage
            .as_ref()
            .map(|st| {
                query(st, "SELECT DeviceId, FriendlyName FROM MSFT_PhysicalDisk")
                    .iter()
                    .map(|r| (s(r, "DeviceId"), s(r, "FriendlyName")))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            cim: WMIConnection::new().ok(),
            storage,
            lhm: None,
            lhm_retry: 0,
            disk_names,
        }
    }

    /// Reads every WMI-based temperature. `notes` collects explanations
    /// for sources that are unavailable.
    pub fn read(&mut self, out: &mut Vec<TempReading>, notes: &mut Vec<String>) {
        // 1. LibreHardwareMonitor / OpenHardwareMonitor (real CPU core temps).
        if self.lhm.is_none() {
            if self.lhm_retry == 0 {
                self.lhm = WMIConnection::with_namespace_path("ROOT\\LibreHardwareMonitor")
                    .or_else(|_| WMIConnection::with_namespace_path("ROOT\\OpenHardwareMonitor"))
                    .ok();
                self.lhm_retry = 15;
            } else {
                self.lhm_retry -= 1;
            }
        }
        let mut lhm_cpu = false;
        if let Some(lhm) = &self.lhm {
            let hw: HashMap<String, (String, String)> =
                query(lhm, "SELECT Identifier, Name, HardwareType FROM Hardware")
                    .iter()
                    .map(|r| (s(r, "Identifier"), (s(r, "Name"), s(r, "HardwareType"))))
                    .collect();
            let rows = query(
                lhm,
                "SELECT Identifier, Name, Value, Parent FROM Sensor WHERE SensorType = 'Temperature'",
            );
            if rows.is_empty() && hw.is_empty() {
                // LHM was closed.
                self.lhm = None;
            }
            for r in rows {
                let Some(v) = f(&r, "Value") else { continue };
                let (hw_name, hw_type) = hw.get(&s(&r, "Parent")).cloned().unwrap_or_default();
                let (category, warn, crit) = match hw_type.as_str() {
                    "Cpu" | "CPU" => {
                        lhm_cpu = true;
                        ("CPU", 75.0, 90.0)
                    }
                    "GpuNvidia" | "GpuAmd" | "GpuIntel" => ("GPU", 75.0, 87.0),
                    "Storage" | "HDD" => ("Stockage", 50.0, 65.0),
                    "Motherboard" | "SuperIO" | "Mainboard" => ("Carte mère", 60.0, 80.0),
                    "Memory" | "RAM" => ("Mémoire", 60.0, 80.0),
                    _ => ("Autre", 70.0, 90.0),
                };
                let name = s(&r, "Name");
                out.push(TempReading {
                    key: format!("lhm:{}", s(&r, "Identifier")),
                    label: if hw_name.is_empty() {
                        name
                    } else {
                        format!("{hw_name} — {name}")
                    },
                    category,
                    source: "LibreHardwareMonitor",
                    celsius: v as f32,
                    warn,
                    crit,
                });
            }
        }
        if !lhm_cpu {
            notes.push(
                "Température du CPU : Windows ne l'expose pas sans pilote noyau. \
                 Lancez LibreHardwareMonitor (option « Remote web server » non requise) en arrière-plan \
                 pour qu'elle apparaisse ici automatiquement."
                    .into(),
            );
        }

        // 2. ACPI thermal zones (perf counters: readable without admin).
        if let Some(cim) = &self.cim {
            let zones = query(
                cim,
                "SELECT Name, HighPrecisionTemperature, Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation",
            );
            for z in zones {
                let k = f(&z, "HighPrecisionTemperature")
                    .map(|v| v / 10.0)
                    .or_else(|| f(&z, "Temperature"));
                let Some(k) = k.filter(|k| *k > 200.0) else {
                    continue;
                };
                let name = s(&z, "Name");
                let short = name.rsplit('.').next().unwrap_or(&name).to_string();
                out.push(TempReading {
                    key: format!("acpi:{name}"),
                    label: format!("Zone thermique {short}"),
                    category: "Carte mère",
                    source: "ACPI",
                    celsius: (k - 273.15) as f32,
                    warn: 70.0,
                    crit: 90.0,
                });
            }
        }

        // 3. SMART disk temperatures (admin required).
        if let Some(st) = &self.storage {
            match st.raw_query::<Row>(
                "SELECT DeviceId, Temperature, TemperatureMax FROM MSFT_StorageReliabilityCounter",
            ) {
                Ok(rows) => {
                    for r in rows {
                        let Some(t) = u(&r, "Temperature").filter(|t| *t > 0 && *t < 150) else {
                            continue;
                        };
                        let id = s(&r, "DeviceId");
                        let name = self
                            .disk_names
                            .get(&id)
                            .cloned()
                            .unwrap_or_else(|| format!("Disque {id}"));
                        let tmax = u(&r, "TemperatureMax").filter(|m| *m > 30 && *m < 150);
                        out.push(TempReading {
                            key: format!("smart:{id}"),
                            label: name,
                            category: "Stockage",
                            source: "SMART",
                            celsius: t as f32,
                            warn: tmax.map(|m| m as f32 - 10.0).unwrap_or(50.0),
                            crit: tmax.map(|m| m as f32).unwrap_or(65.0),
                        });
                    }
                }
                Err(_) => notes.push(
                    "Températures des disques (SMART) : nécessitent les droits administrateur."
                        .into(),
                ),
            }
        }
    }
}

/// Extracts the 4 hex digits after `tag` (e.g. "VID_") in a PnP device id.
fn id_after(id: &str, tag: &str) -> Option<String> {
    let i = id.find(tag)? + tag.len();
    let v = id.get(i..i + 4)?;
    v.chars()
        .all(|c| c.is_ascii_hexdigit())
        .then(|| v.to_string())
}

/// Common USB vendor ids (Windows often reports generic names for HID devices).
fn usb_vendor(vid: &str) -> Option<&'static str> {
    Some(match vid {
        "046D" => "Logitech",
        "045E" => "Microsoft",
        "1532" => "Razer",
        "1B1C" => "Corsair",
        "1038" => "SteelSeries",
        "0951" | "03F0" => "HP / HyperX",
        "258A" => "SINO WEALTH (clavier/souris OEM)",
        "04D9" => "Holtek (clavier/souris OEM)",
        "1EA7" => "SHARKOON / OEM",
        "093A" => "Pixart (capteur souris)",
        "04F2" => "Chicony",
        "413C" => "Dell",
        "17EF" => "Lenovo",
        "054C" => "Sony",
        "057E" => "Nintendo",
        "28DE" => "Valve",
        "0B05" => "ASUS",
        "0CF3" => "Qualcomm Atheros",
        "8087" | "8086" => "Intel",
        "0BDA" => "Realtek",
        "0781" => "SanDisk",
        "0930" => "Toshiba / Kioxia",
        "090C" => "Silicon Motion",
        "13FE" => "Phison",
        "05AC" => "Apple",
        "04E8" => "Samsung",
        "046A" => "Cherry",
        "1462" => "MSI",
        "3434" => "Keychron",
        "2516" => "Cooler Master",
        "1E7D" => "ROCCAT",
        "0738" => "Mad Catz",
        "0E8F" => "GreenAsia (manette OEM)",
        "2DC8" => "8BitDo",
        "0C45" => "Microdia (webcam)",
        "1BCF" => "Sunplus (webcam)",
        "0D8C" => "C-Media (audio USB)",
        "08BB" => "Texas Instruments (audio USB)",
        "1A86" => "QinHeng (CH340)",
        "10C4" => "Silicon Labs",
        "0403" => "FTDI",
        "04A9" => "Canon",
        "04B8" => "Epson",
        "04F9" => "Brother",
        "1395" => "EPOS / Sennheiser",
        "1235" => "Focusrite",
        "0A12" => "Cambridge Silicon Radio (Bluetooth)",
        "0A5C" => "Broadcom",
        "2357" => "TP-Link",
        "0BC2" => "Seagate",
        "1058" => "Western Digital",
        "152D" => "JMicron",
        "174C" => "ASMedia",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_human_readable() {
        assert_eq!(human_bytes(512), "512 o");
        assert_eq!(human_bytes(4 * 1024 * 1024 * 1024), "4.0 Go");
    }

    #[test]
    fn wmi_dates_become_french_dates() {
        assert_eq!(wmi_date("20120111000000.000000+000"), "11/01/2012");
        assert_eq!(wmi_date("n/a"), "n/a");
    }

    #[test]
    fn usb_ids_are_extracted() {
        let id = r"HID\VID_046D&PID_C52B&MI_00\7&1234";
        assert_eq!(id_after(id, "VID_").as_deref(), Some("046D"));
        assert_eq!(id_after(id, "PID_").as_deref(), Some("C52B"));
        assert_eq!(usb_vendor("046D"), Some("Logitech"));
        assert_eq!(id_after(r"ACPI\PNP0501", "VID_"), None);
    }

    #[test]
    fn empty_values_get_no_unit() {
        assert_eq!(with_unit(String::new(), "MT/s"), "");
        assert_eq!(with_unit("0".into(), "MT/s"), "");
        assert_eq!(with_unit("1333".into(), "MT/s"), "1333 MT/s");
    }
}
