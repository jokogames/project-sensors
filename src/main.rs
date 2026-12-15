#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod collector;
mod elevation;
mod lang;
mod model;
mod ui;
mod update;
mod wmi_info;

/// `pc-sensors --dump` : imprime l'inventaire et les températures dans la console.
fn dump() {
    let cim = wmi::WMIConnection::new().expect("WMI");
    println!("== Températures ==");
    let mut temps = Vec::new();
    let mut notes = Vec::new();
    if let Ok(nvml) = nvml_wrapper::Nvml::init() {
        for i in 0..nvml.device_count().unwrap_or(0) {
            if let Ok(d) = nvml.device_by_index(i) {
                let t = d.temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu);
                println!("  [GPU/NVML] {} : {:?} °C", d.name().unwrap_or_default(), t);
            }
        }
    }
    wmi_info::TempSources::new().read(&mut temps, &mut notes);
    for t in temps {
        println!(
            "  [{}/{}] {} : {:.1} °C",
            t.category, t.source, t.label, t.celsius
        );
    }
    for n in notes {
        println!("  ⓘ {n}");
    }
    for s in wmi_info::components(&cim) {
        println!("== {} ==", s.title);
        for c in s.items {
            println!("  {}", c.name);
            for (k, v) in c.details {
                println!("      {k}: {v}");
            }
        }
    }
    println!("== Périphériques (non génériques) ==");
    for d in wmi_info::devices(&cim).into_iter().filter(|d| !d.generic) {
        println!(
            "  [{}] {} — {} ({}, {}) {}",
            d.category, d.name, d.manufacturer, d.bus, d.status, d.ids
        );
    }
}

fn main() -> eframe::Result {
    update::on_launch();
    update::look_in_background();
    if std::env::args().any(|a| a == "--dump") {
        dump();
        return Ok(());
    }
    // `--screenshot` : capture de la page entière (fenêtre haute, non maximisée).
    let full_page = std::env::args().any(|a| a == "--screenshot");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(lang::tr("PC Sensors — informations matérielles"))
            .with_icon(eframe::egui::IconData {
                rgba: include_bytes!("../logo/icon-64.rgba").to_vec(),
                width: 64,
                height: 64,
            })
            .with_inner_size(if full_page {
                [1366.0, 1500.0]
            } else {
                [1340.0, 720.0]
            })
            .with_min_inner_size([1000.0, 600.0])
            .with_maximized(!full_page),
        ..Default::default()
    };
    eframe::run_native(
        "pc-sensors",
        options,
        Box::new(|cc| Ok(Box::new(ui::SensorsApp::new(cc)))),
    )
}
