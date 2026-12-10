//! French or English, picked once at start: `--lang fr|en`, then the system's
//! language. Anything other than French gets English.

use std::sync::OnceLock;

static FRENCH: OnceLock<bool> = OnceLock::new();

pub fn french() -> bool {
    *FRENCH.get_or_init(detect)
}

/// The text in the player's language.
pub fn t(en: &'static str, fr: &'static str) -> &'static str {
    if french() { fr } else { en }
}

/// The French labels the app is written with (also its data's keys), in English. The data stays
/// French inside; only what is shown goes through [`tr`].
const ENGLISH: &[(&str, &str)] = &[
    ("Système", "System"),
    ("Carte mère & BIOS", "Motherboard & BIOS"),
    ("Carte mère", "Motherboard"),
    ("Mémoire (RAM)", "Memory (RAM)"),
    ("Mémoire", "Memory"),
    ("Processeur", "Processor"),
    ("Carte(s) graphique(s)", "Graphics card(s)"),
    ("Carte graphique", "Graphics card"),
    ("Stockage", "Storage"),
    ("Écrans", "Displays"),
    ("Écran", "Display"),
    ("Réseau", "Network"),
    ("Audio", "Audio"),
    ("Disque", "Disk"),
    ("Disques", "Disks"),
    ("Modèle", "Model"),
    ("Version", "Version"),
    ("Type", "Type"),
    ("Interface", "Interface"),
    ("Firmware", "Firmware"),
    ("Socket", "Socket"),
    ("Pilote", "Driver"),
    ("Affichage", "Display mode"),
    ("Fabricant", "Manufacturer"),
    ("Emplacement", "Slot"),
    ("Connexion", "Connection"),
    ("Année de fabrication", "Year of manufacture"),
    ("Capacité", "Capacity"),
    ("Cœurs / Threads", "Cores / threads"),
    ("Dernier démarrage", "Last boot"),
    ("Débit du lien", "Link speed"),
    ("Fréquence configurée", "Configured speed"),
    ("Fréquence max", "Max frequency"),
    ("Fréquence nominale", "Rated speed"),
    ("Installé le", "Installed on"),
    (
        "Mémoire (WMI, plafonnée à 4 Go)",
        "Memory (WMI, capped at 4 GB)",
    ),
    ("N° de série", "Serial number"),
    ("Processeur vidéo", "Video processor"),
    ("Révision", "Revision"),
    ("Santé", "Health"),
    ("État", "Status"),
    ("Écran générique", "Generic display"),
    ("Non spécifié", "Unspecified"),
    ("✔ Sain", "✔ Healthy"),
    ("⚠ Avertissement", "⚠ Warning"),
    ("✖ Défaillant", "✖ Failing"),
    ("Inconnu", "Unknown"),
    ("● Connecté", "● Connected"),
    (
        "○ Câble débranché / déconnecté",
        "○ Cable unplugged / disconnected",
    ),
    ("○ Déconnecté", "○ Disconnected"),
    ("Claviers", "Keyboards"),
    ("Souris & pointage", "Mice & pointing"),
    ("Périphériques HID", "HID devices"),
    ("Manettes", "Gamepads"),
    ("Entrées / sorties audio", "Audio inputs / outputs"),
    ("Caméras", "Cameras"),
    ("Appareils portables", "Portable devices"),
    ("Imprimantes", "Printers"),
    ("Ports série / COM", "Serial / COM ports"),
    ("Biométrie", "Biometrics"),
    ("Lecteurs de cartes", "Card readers"),
    ("Vidéo", "Video"),
    (
        "Températures des disques (SMART) : nécessitent les droits administrateur.",
        "Disk temperatures (SMART): need administrator rights.",
    ),
    ("Fabricant système", "System manufacturer"),
    ("Système & carte mère", "System & motherboard"),
    ("RAM utilisée", "RAM used"),
    ("Fichier d'échange", "Page file"),
    ("Charge GPU", "GPU load"),
    ("Ventilateur", "Fan"),
    ("Cœur", "Core"),
    ("Conso.", "Power"),
    ("Bridage", "Throttle"),
    ("Ctrl mém.", "Mem ctrl"),
    ("Arrêt", "Shutdown"),
    ("Processus actifs", "Active processes"),
    ("Réseau & audio", "Network & audio"),
    ("Périphériques branchés", "Plugged-in devices"),
    ("Entrées génériques / système", "Generic / system inputs"),
    ("⟳ Actualiser", "⟳ Refresh"),
    ("Actualisation auto toutes les 10 s", "Refreshed every 10 s"),
    ("Énumération…", "Enumerating…"),
    ("Sans nom", "Unnamed"),
    ("En attente des sondes…", "Waiting for the sensors…"),
    ("TEMPÉRATURES", "TEMPERATURES"),
    ("EN UN COUP D'ŒIL", "AT A GLANCE"),
    ("🛡 ADMINISTRATEUR", "🛡 ADMINISTRATOR"),
    ("🛡 Relancer en admin", "🛡 Restart as admin"),
    (
        "Débloque les températures des disques (SMART)",
        "Unlocks the disk temperatures (SMART)",
    ),
    ("élévation refusée", "elevation refused"),
    ("tout est au frais", "all cool"),
    (
        "ⓘ CPU : lancer LibreHardwareMonitor",
        "ⓘ CPU: start LibreHardwareMonitor",
    ),
    (
        "ⓘ Disques : droits admin requis",
        "ⓘ Disks: admin rights needed",
    ),
    ("Zone thermique ", "Thermal zone "),
    (
        "PC Sensors — informations matérielles",
        "PC Sensors — hardware information",
    ),
];

/// A label as shown: itself in French, its English when there is one, else itself.
pub fn tr(fr: &str) -> &str {
    if french() {
        return fr;
    }
    ENGLISH
        .iter()
        .find(|(f, _)| *f == fr)
        .map_or(fr, |(_, en)| en)
}

/// `Some(true)` for French, `Some(false)` for English, `None` for anything else.
fn pick(tag: &str) -> Option<bool> {
    let tag = tag.trim().to_ascii_lowercase();
    if tag.starts_with("fr") {
        Some(true)
    } else if tag.starts_with("en") {
        Some(false)
    } else {
        None
    }
}

fn detect() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let chosen = args
        .iter()
        .position(|a| a == "--lang")
        .and_then(|i| args.get(i + 1))
        .and_then(|lang| pick(lang));
    chosen
        .or_else(|| sys_locale::get_locale().as_deref().and_then(pick))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn tags() {
        assert_eq!(pick("fr-FR"), Some(true));
        assert_eq!(pick("FR"), Some(true));
        assert_eq!(pick("en-US"), Some(false));
        assert_eq!(pick("de-DE"), None);
    }
}
