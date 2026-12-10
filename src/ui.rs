//! egui front-end: a single-page dashboard.
//!
//! Layout:
//!   header  — machine, OS, uptime, admin badge
//!   hero    — circular gauges: every temperature sensor, then CPU / RAM / GPU / VRAM load
//!   3 columns of cards grouping static inventory with live values.

use crate::lang::{t, tr};
use std::f32::consts::PI;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, TextStyle, Ui, pos2, vec2,
};

use crate::collector::Collector;
use crate::elevation;
use crate::model::{Component, Device, HISTORY_LEN, Section, Shared, TempReading, TempStats};
use crate::wmi_info::human_bytes;

// --- Palette ---------------------------------------------------------------
const BG: Color32 = Color32::from_rgb(14, 16, 21);
const CARD: Color32 = Color32::from_rgb(24, 27, 34);
const CARD_STROKE: Color32 = Color32::from_rgb(40, 45, 56);
const TRACK: Color32 = Color32::from_rgb(38, 42, 52);
const TEXT: Color32 = Color32::from_rgb(228, 231, 238);
const MUTED: Color32 = Color32::from_rgb(130, 137, 152);
const ACCENT: Color32 = Color32::from_rgb(99, 179, 237);
const GREEN: Color32 = Color32::from_rgb(72, 199, 142);
const ORANGE: Color32 = Color32::from_rgb(246, 173, 85);
const RED: Color32 = Color32::from_rgb(245, 101, 101);
const VIOLET: Color32 = Color32::from_rgb(159, 122, 234);
const GAUGE_W: f32 = 104.0;

/// Shortens sensor names so they fit under a gauge.
fn short_label(s: &str) -> String {
    let mut s = s.to_string();
    for p in [
        "NVIDIA GeForce ",
        "NVIDIA ",
        "AMD Radeon ",
        "Intel(R) ",
        "Zone thermique ",
    ] {
        s = s.replace(p, "");
    }
    s.trim().to_string()
}

pub struct SensorsApp {
    collector: Collector,
    show_generic: bool,
    elevate_error: bool,
    /// `--screenshot <file.png>`: capture the window after a few seconds, then quit.
    screenshot: Option<std::path::PathBuf>,
    /// `--scroll <px>` (with `--screenshot`): fixed scroll offset for the capture.
    scroll: Option<f32>,
}

impl SensorsApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = TRACK;
        v.faint_bg_color = Color32::from_rgb(30, 34, 42);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.5);
        v.override_text_color = Some(TEXT);
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.global_style_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 5.0);
            if let Some(f) = s.text_styles.get_mut(&TextStyle::Body) {
                f.size = 13.5;
            }
            if let Some(f) = s.text_styles.get_mut(&TextStyle::Small) {
                f.size = 11.0;
            }
        });
        let collector = Collector::start(cc.egui_ctx.clone(), elevation::is_admin());
        let screenshot = std::env::args()
            .skip_while(|a| a != "--screenshot")
            .nth(1)
            .map(std::path::PathBuf::from);
        let scroll = std::env::args()
            .skip_while(|a| a != "--scroll")
            .nth(1)
            .and_then(|v| v.parse().ok());
        Self {
            collector,
            show_generic: false,
            elevate_error: false,
            screenshot,
            scroll,
        }
    }
}

// --- Small helpers -----------------------------------------------------------

fn temp_color(t: f32, warn: f32, crit: f32) -> Color32 {
    if t >= crit {
        RED
    } else if t >= warn {
        ORANGE
    } else {
        GREEN
    }
}

fn load_color(p: f32) -> Color32 {
    if p >= 90.0 {
        RED
    } else if p >= 70.0 {
        ORANGE
    } else {
        ACCENT
    }
}

fn fmt_uptime(s: u64) -> String {
    let (d, h, m) = (s / 86400, (s % 86400) / 3600, (s % 3600) / 60);
    if d > 0 {
        format!("{d} j {h} h {m:02}")
    } else {
        format!("{h} h {m:02} min")
    }
}

fn find<'a>(sections: &'a [Section], title: &str) -> &'a [Component] {
    sections
        .iter()
        .find(|s| s.title == title)
        .map(|s| s.items.as_slice())
        .unwrap_or(&[])
}

fn detail<'a>(c: &'a Component, key: &str) -> &'a str {
    c.details
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| crate::lang::tr(v.as_str()))
        .unwrap_or("")
}

/// Rounded card with an icon + title header.
fn card(ui: &mut Ui, icon: &str, title: &str, right: Option<RichText>, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_STROKE))
        .corner_radius(CornerRadius::from(12u8))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).size(16.0).color(ACCENT));
                ui.label(
                    RichText::new(tr(title).to_uppercase())
                        .size(12.5)
                        .strong()
                        .color(MUTED),
                );
                if let Some(r) = right {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(r));
                }
            });
            ui.add_space(4.0);
            add(ui);
        });
    ui.add_space(10.0);
}

/// Key on the left (muted), value on the right.
fn kv(ui: &mut Ui, k: &str, v: impl Into<RichText>) {
    let v: RichText = v.into();
    if v.text().is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(k)).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::Label::new(v).truncate());
        });
    });
}

/// Title line of an item inside a card.
fn item_title(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(tr(text)).size(14.5).strong().color(TEXT)).truncate());
}

fn sub(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().color(MUTED)).truncate());
}

fn thin_sep(ui: &mut Ui) {
    ui.add_space(3.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, CARD_STROKE);
    ui.add_space(3.0);
}

fn badge(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.18))
        .corner_radius(CornerRadius::from(6u8))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(tr(text)).small().strong().color(color));
        });
}

/// Slim custom progress bar with label above it.
fn meter(ui: &mut Ui, label: &str, value: &str, frac: f32, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(label)).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).strong());
        });
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 3.0, TRACK);
    let mut fill = r;
    fill.set_width(r.width() * frac.clamp(0.0, 1.0));
    p.rect_filled(fill, 3.0, color);
    ui.add_space(2.0);
}

/// 270° ring gauge.
fn gauge(
    ui: &mut Ui,
    frac: f32,
    color: Color32,
    big: &str,
    unit: &str,
    caption: &str,
    caption2: &str,
) {
    let w = GAUGE_W;
    ui.allocate_ui_with_layout(vec2(w, 120.0), Layout::top_down(Align::Center), |ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 82.0), Sense::hover());
        let c = rect.center() + vec2(0.0, 5.0);
        let r = 36.0;
        let arc = |f: f32| -> Vec<egui::Pos2> {
            let n = 60;
            (0..=n)
                .map(|i| {
                    let a = (135.0_f32).to_radians() + 1.5 * PI * f * i as f32 / n as f32;
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect()
        };
        let p = ui.painter();
        p.line(arc(1.0), Stroke::new(7.0, TRACK));
        let f = frac.clamp(0.0, 1.0);
        if f > 0.005 {
            // soft glow + main arc
            p.line(arc(f), Stroke::new(13.0, color.gamma_multiply(0.15)));
            p.line(arc(f), Stroke::new(7.0, color));
        }
        p.text(
            c + vec2(0.0, -3.0),
            Align2::CENTER_CENTER,
            big,
            FontId::proportional(23.0),
            TEXT,
        );
        p.text(
            c + vec2(0.0, 16.0),
            Align2::CENTER_CENTER,
            unit,
            FontId::proportional(11.0),
            color,
        );
        ui.add(egui::Label::new(RichText::new(caption).strong().size(12.5)).truncate());
        ui.add(egui::Label::new(RichText::new(caption2).small().color(MUTED)).truncate());
        resp
    })
    .inner
    .on_hover_text(format!("{}\n{}", tr(caption), tr(caption2)));
}

fn sparkline(ui: &mut Ui, st: &TempStats, color: Color32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, TRACK.gamma_multiply(0.6));
    let rect = rect.shrink2(vec2(4.0, 0.0));
    let h = &st.history;
    if h.len() < 2 {
        return;
    }
    let lo = h.iter().cloned().fold(f32::MAX, f32::min) - 1.0;
    let hi = h.iter().cloned().fold(f32::MIN, f32::max) + 1.0;
    let n = HISTORY_LEN as f32 - 1.0;
    let off = HISTORY_LEN - h.len();
    let pts: Vec<_> = h
        .iter()
        .enumerate()
        .map(|(i, v)| {
            pos2(
                rect.left() + rect.width() * ((i + off) as f32 / n),
                rect.bottom() - 2.0 - (rect.height() - 4.0) * ((v - lo) / (hi - lo)),
            )
        })
        .collect();
    ui.painter().line(pts, Stroke::new(1.5, color));
}

/// Vertical bars, one per logical CPU.
fn core_bars(ui: &mut Ui, cores: &[(f32, u64)]) {
    let n = cores.len().max(1) as f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let gap = 4.0;
    let bw = ((rect.width() - gap * (n - 1.0)) / n).max(2.0);
    let p = ui.painter();
    for (i, (u, _)) in cores.iter().enumerate() {
        let x = rect.left() + i as f32 * (bw + gap);
        let track = egui::Rect::from_min_size(pos2(x, rect.top()), vec2(bw, rect.height()));
        p.rect_filled(track, 3.0, TRACK);
        let h = rect.height() * (u / 100.0).clamp(0.02, 1.0);
        let bar = egui::Rect::from_min_size(pos2(x, rect.bottom() - h), vec2(bw, h));
        p.rect_filled(bar, 3.0, load_color(*u));
    }
    resp.on_hover_ui(|ui| {
        for (i, (u, f)) in cores.iter().enumerate() {
            ui.label(format!("Thread {i:>2} : {u:>5.1} %  ·  {f} MHz"));
        }
    });
}

// --- App ---------------------------------------------------------------------

impl eframe::App for SensorsApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if ui.ctx().input(|i| i.time) > 6.0
            && let Some(path) = self.screenshot.take()
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |img| {
                        let rgba: Vec<u8> =
                            img.pixels().iter().flat_map(|c| c.to_array()).collect();
                        let [w, h] = img.resolution();
                        let _ = image::save_buffer(
                            &path,
                            &rgba,
                            w as u32,
                            h as u32,
                            image::ColorType::Rgba8,
                        );
                        std::process::exit(0);
                    }),
                ));
        }
        let shared = self.collector.shared.clone();
        let s = shared.lock().unwrap();

        egui::Panel::top("header")
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(19, 22, 28))
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show(ui, |ui| self.header(ui, &s));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                let mut area = ScrollArea::vertical().auto_shrink([false, false]);
                if let Some(o) = self.scroll {
                    area = area.vertical_scroll_offset(o);
                }
                area.show(ui, |ui| {
                    hero(ui, &s);
                    ui.add_space(12.0);
                    ui.columns(3, |cols| {
                        column_system(&mut cols[0], &s);
                        column_gpu_storage(&mut cols[1], &s);
                        column_io(
                            &mut cols[2],
                            &s,
                            &mut self.show_generic,
                            &self.collector.refresh_devices,
                        );
                    });
                });
            });
    }
}

impl SensorsApp {
    fn header(&mut self, ui: &mut Ui, s: &Shared) {
        let host = find(&s.components, "Système");
        let machine = host.first().map(|c| c.name.as_str()).unwrap_or("PC");
        let os = host
            .get(1)
            .map(|c| format!("{} · build {}", c.name, detail(c, "Build")))
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(RichText::new("◉").size(22.0).color(ACCENT));
            ui.vertical(|ui| {
                ui.label(RichText::new(machine).size(18.0).strong());
                ui.label(RichText::new(os).small().color(MUTED));
            });
            ui.add_space(18.0);
            badge(
                ui,
                &format!(
                    "⏱ {} {}",
                    t("up for", "allumé depuis"),
                    fmt_uptime(s.live.uptime_s)
                ),
                ACCENT,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if s.is_admin {
                    badge(ui, "🛡 ADMINISTRATEUR", GREEN);
                } else {
                    let b =
                        egui::Button::new(RichText::new(tr("🛡 Relancer en admin")).color(ORANGE))
                            .fill(ORANGE.gamma_multiply(0.12))
                            .stroke(Stroke::new(1.0, ORANGE.gamma_multiply(0.5)))
                            .corner_radius(CornerRadius::from(8u8));
                    if ui
                        .add(b)
                        .on_hover_text(tr("Débloque les températures des disques (SMART)"))
                        .clicked()
                    {
                        if elevation::relaunch_as_admin() {
                            std::process::exit(0);
                        }
                        self.elevate_error = true;
                    }
                    if self.elevate_error {
                        ui.label(RichText::new(tr("élévation refusée")).small().color(ORANGE));
                    }
                }
            });
        });
    }
}

// --- Hero: gauges ----------------------------------------------------------

fn hero(ui: &mut Ui, s: &Shared) {
    let live = &s.live;
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_STROKE))
        .corner_radius(CornerRadius::from(14u8))
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("🌡").size(15.0).color(ACCENT));
                ui.label(
                    RichText::new(tr("TEMPÉRATURES"))
                        .size(12.5)
                        .strong()
                        .color(MUTED),
                );
                if let Some(hot) = live
                    .temps
                    .iter()
                    .max_by(|a, b| a.celsius.total_cmp(&b.celsius))
                {
                    let c = temp_color(hot.celsius, hot.warn, hot.crit);
                    let state = if c == RED {
                        "critique"
                    } else if c == ORANGE {
                        "chaud"
                    } else {
                        tr("tout est au frais")
                    };
                    badge(ui, &format!("max {:.0} °C · {state}", hot.celsius), c);
                }
                // Missing sources, condensed: full text on hover.
                for n in &live.notes {
                    let short = if n.starts_with("Température du CPU") {
                        tr("ⓘ CPU : lancer LibreHardwareMonitor")
                    } else if n.contains("SMART") {
                        tr("ⓘ Disques : droits admin requis")
                    } else {
                        "ⓘ"
                    };
                    ui.label(
                        RichText::new(short)
                            .small()
                            .color(ORANGE.gamma_multiply(0.85)),
                    )
                    .on_hover_text(n);
                }
            });
            ui.horizontal(|ui| {
                let mut temps: Vec<&TempReading> = live.temps.iter().collect();
                temps.sort_by(|a, b| a.category.cmp(b.category).then(a.label.cmp(&b.label)));
                for r in temps {
                    let c = temp_color(r.celsius, r.warn, r.crit);
                    ui.vertical(|ui| {
                        ui.set_width(GAUGE_W);
                        let st = live.temp_stats.get(&r.key);
                        let range = st
                            .map(|s| {
                                format!(
                                    "
min {:.0} °C · max {:.0} °C",
                                    s.min, s.max
                                )
                            })
                            .unwrap_or_default();
                        gauge(
                            ui,
                            r.celsius / r.crit.max(1.0),
                            c,
                            &format!("{:.0}", r.celsius),
                            "°C",
                            &short_label(&r.label),
                            &format!("{}{range}", r.source),
                        );
                        if let Some(st) = st {
                            sparkline(ui, st, c, GAUGE_W);
                        }
                    });
                }
                if live.temps.is_empty() {
                    ui.label(RichText::new(tr("En attente des sondes…")).color(MUTED));
                }

                // Separator, then load gauges.
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 120.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        pos2(r.center().x, r.top() + 8.0),
                        pos2(r.center().x, r.bottom() - 8.0),
                    ],
                    Stroke::new(1.0, CARD_STROKE),
                );

                let cpu = live.cpu_total;
                gauge(
                    ui,
                    cpu / 100.0,
                    load_color(cpu),
                    &format!("{cpu:.0}"),
                    "%",
                    "CPU",
                    &format!("{} threads", live.cores.len()),
                );
                let ram = live.mem_used as f32 / live.mem_total.max(1) as f32 * 100.0;
                gauge(
                    ui,
                    ram / 100.0,
                    if ram >= 90.0 { RED } else { VIOLET },
                    &format!("{ram:.0}"),
                    "%",
                    "RAM",
                    &format!(
                        "{} / {}",
                        human_bytes(live.mem_used),
                        human_bytes(live.mem_total)
                    ),
                );
                for g in &live.gpus {
                    if let Some(u) = g.util_gpu {
                        gauge(
                            ui,
                            u as f32 / 100.0,
                            load_color(u as f32),
                            &u.to_string(),
                            "%",
                            "GPU",
                            &short_label(&g.name),
                        );
                    }
                    if let (Some(used), Some(total)) = (g.mem_used, g.mem_total) {
                        let p = used as f32 / total.max(1) as f32 * 100.0;
                        gauge(
                            ui,
                            p / 100.0,
                            if p >= 90.0 { RED } else { VIOLET },
                            &format!("{p:.0}"),
                            "%",
                            "VRAM",
                            &format!("{} / {}", human_bytes(used), human_bytes(total)),
                        );
                    }
                }

                let (r, _) = ui.allocate_exact_size(vec2(18.0, 120.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        pos2(r.center().x, r.top() + 8.0),
                        pos2(r.center().x, r.bottom() - 8.0),
                    ],
                    Stroke::new(1.0, CARD_STROKE),
                );
                summary(ui, s);
            });
        });
}

/// "At a glance" component list shown in the hero, right of the gauges.
fn summary(ui: &mut Ui, s: &Shared) {
    let first = |title: &str| find(&s.components, title).first();
    let ram = find(&s.components, "Mémoire (RAM)");
    let ram_type = ram.first().map(|m| detail(m, "Type")).unwrap_or("");
    let ram_speed = ram
        .first()
        .map(|m| detail(m, "Fréquence nominale"))
        .unwrap_or("");
    let rows: Vec<(&str, &str, String)> = vec![
        (
            "⚙",
            "CPU",
            first("Processeur")
                .map(|c| short_label(&c.name.replace("CPU ", "")))
                .unwrap_or_default(),
        ),
        (
            "🎮",
            "GPU",
            first("Carte(s) graphique(s)")
                .map(|c| c.name.clone())
                .unwrap_or_default(),
        ),
        (
            "🗄",
            "RAM",
            format!(
                "{} {ram_type} · {} {} · {ram_speed}",
                human_bytes(s.live.mem_total),
                ram.len(),
                t("modules", "barrettes")
            ),
        ),
        (
            "💾",
            "Disque",
            first("Stockage")
                .map(|d| format!("{} · {}", d.name, detail(d, "Capacité")))
                .unwrap_or_default(),
        ),
        (
            "🔧",
            "Carte mère",
            first("Carte mère & BIOS")
                .map(|b| b.name.clone())
                .unwrap_or_default(),
        ),
        (
            "📺",
            "Écran",
            first("Écrans").map(|m| m.name.clone()).unwrap_or_default(),
        ),
    ];
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(
            RichText::new(tr("EN UN COUP D'ŒIL"))
                .size(11.0)
                .strong()
                .color(MUTED),
        );
        egui::Grid::new("summary")
            .num_columns(3)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                for (icon, k, v) in rows {
                    if v.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(icon).color(ACCENT));
                    ui.label(RichText::new(tr(k)).color(MUTED));
                    ui.add(egui::Label::new(RichText::new(v).strong()).truncate());
                    ui.end_row();
                }
            });
    });
}

// --- Column 1: system, CPU, memory, processes --------------------------------

fn column_system(ui: &mut Ui, s: &Shared) {
    let live = &s.live;
    let sys = find(&s.components, "Système");
    let board = find(&s.components, "Carte mère & BIOS");

    card(ui, "🖥", "Système & carte mère", None, |ui| {
        if let Some(os) = sys.get(1) {
            item_title(ui, &os.name);
            sub(
                ui,
                &format!(
                    "{} · {} · {} {}",
                    detail(os, "Version"),
                    detail(os, "Architecture"),
                    t("installed on", "installé le"),
                    detail(os, "Installé le")
                ),
            );
            thin_sep(ui);
        }
        if let Some(b) = board.first() {
            item_title(ui, &b.name);
            sub(ui, &format!("{} {}", tr("Révision"), detail(b, "Révision")));
        }
        if let Some(bios) = board.get(1) {
            kv(
                ui,
                &bios.name,
                format!("v{} · {}", detail(bios, "Version"), detail(bios, "Date")),
            );
        }
        if let Some(cs) = sys.first() {
            kv(ui, "Fabricant système", detail(cs, "Fabricant"));
        }
    });

    let cpu = find(&s.components, "Processeur");
    let freq_avg = if live.cores.is_empty() {
        0
    } else {
        live.cores.iter().map(|c| c.1).sum::<u64>() / live.cores.len() as u64
    };
    card(
        ui,
        "⚙",
        "Processeur",
        Some(
            RichText::new(format!("{:.0} %", live.cpu_total))
                .strong()
                .color(load_color(live.cpu_total)),
        ),
        |ui| {
            let name = cpu
                .first()
                .map(|c| c.name.as_str())
                .unwrap_or(&live.cpu_brand);
            item_title(ui, name);
            if let Some(c) = cpu.first() {
                sub(
                    ui,
                    &format!(
                        "{} {} · {} · L2 {} · L3 {}",
                        detail(c, "Cœurs / Threads"),
                        t("cores / threads", "cœurs / threads"),
                        detail(c, "Socket"),
                        detail(c, "Cache L2"),
                        detail(c, "Cache L3")
                    ),
                );
            }
            ui.add_space(4.0);
            core_bars(ui, &live.cores);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("≈ {freq_avg} MHz"))
                        .small()
                        .color(MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(c) = cpu.first() {
                        ui.label(
                            RichText::new(format!("max {}", detail(c, "Fréquence max")))
                                .small()
                                .color(MUTED),
                        );
                    }
                });
            });
        },
    );

    let ram = find(&s.components, "Mémoire (RAM)");
    let p = live.mem_used as f32 / live.mem_total.max(1) as f32 * 100.0;
    card(
        ui,
        "🗄",
        "Mémoire",
        Some(RichText::new(human_bytes(live.mem_total)).strong()),
        |ui| {
            meter(
                ui,
                "RAM utilisée",
                &format!("{} ({p:.0} %)", human_bytes(live.mem_used)),
                p / 100.0,
                if p >= 90.0 { RED } else { VIOLET },
            );
            if live.swap_total > 0 {
                let sp = live.swap_used as f32 / live.swap_total as f32;
                meter(
                    ui,
                    "Fichier d'échange",
                    &format!(
                        "{} / {}",
                        human_bytes(live.swap_used),
                        human_bytes(live.swap_total)
                    ),
                    sp,
                    MUTED,
                );
            }
            if !ram.is_empty() {
                thin_sep(ui);
                for m in ram {
                    let slot = detail(m, "Emplacement")
                        .rsplit(' ')
                        .next()
                        .unwrap_or("")
                        .replace("Channel", "");
                    let (size, part) = m.name.split_once(" — ").unwrap_or((&m.name, ""));
                    ui.horizontal(|ui| {
                        badge(ui, &slot, VIOLET);
                        ui.label(RichText::new(size).strong());
                        ui.label(RichText::new(detail(m, "Fabricant")).color(MUTED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(detail(m, "Fréquence nominale"))
                                    .small()
                                    .color(MUTED),
                            );
                            ui.label(
                                RichText::new(detail(m, "Type"))
                                    .small()
                                    .strong()
                                    .color(VIOLET),
                            );
                        });
                    })
                    .response
                    .on_hover_text(format!(
                        "{}
Référence {part}
N° de série {}",
                        detail(m, "Emplacement"),
                        detail(m, "N° de série")
                    ));
                }
            }
        },
    );
}

// --- Column 2: GPU, storage, displays ----------------------------------------

fn column_gpu_storage(ui: &mut Ui, s: &Shared) {
    let live = &s.live;
    let gpus = find(&s.components, "Carte(s) graphique(s)");

    for (i, gc) in gpus.iter().enumerate() {
        let g = live
            .gpus
            .iter()
            .find(|g| g.name == gc.name)
            .or(live.gpus.get(i));
        let right = g.and_then(|g| g.temp).map(|t| {
            let crit = g.and_then(|g| g.temp_slowdown).unwrap_or(90.0);
            RichText::new(format!("{t:.0} °C"))
                .strong()
                .size(15.0)
                .color(temp_color(t, crit - 15.0, crit))
        });
        card(ui, "🎮", "Carte graphique", right, |ui| {
            item_title(ui, &gc.name);
            let drv = g
                .and_then(|g| g.driver.clone())
                .unwrap_or_else(|| detail(gc, "Pilote").to_string());
            sub(
                ui,
                &format!("{} {drv} · {}", tr("Pilote"), detail(gc, "Affichage")),
            );
            for m in find(&s.components, "Écrans") {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("📺").color(MUTED));
                    ui.label(RichText::new(&m.name).strong());
                    ui.label(
                        RichText::new(format!(
                            "{} · {}",
                            detail(m, "Fabricant (code PnP)"),
                            detail(m, "Année de fabrication")
                        ))
                        .small()
                        .color(MUTED),
                    );
                });
            }
            if let Some(g) = g {
                ui.add_space(4.0);
                if let Some(u) = g.util_gpu {
                    meter(
                        ui,
                        "Charge GPU",
                        &format!("{u} %"),
                        u as f32 / 100.0,
                        load_color(u as f32),
                    );
                }
                if let (Some(used), Some(total)) = (g.mem_used, g.mem_total) {
                    let p = used as f32 / total.max(1) as f32;
                    meter(
                        ui,
                        "VRAM",
                        &format!("{} / {}", human_bytes(used), human_bytes(total)),
                        p,
                        VIOLET,
                    );
                }
                if let Some(f) = g.fan_percent {
                    meter(
                        ui,
                        "Ventilateur",
                        &format!("{f} %"),
                        f as f32 / 100.0,
                        GREEN,
                    );
                }
                thin_sep(ui);
                egui::Grid::new(format!("gpu{i}"))
                    .num_columns(4)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        fn cell(ui: &mut Ui, k: &str, v: Option<String>) {
                            ui.label(RichText::new(tr(k)).small().color(MUTED));
                            ui.label(RichText::new(v.unwrap_or_else(|| "—".into())).strong());
                        }
                        cell(ui, "Cœur", g.clock_core_mhz.map(|c| format!("{c} MHz")));
                        cell(ui, "Mémoire", g.clock_mem_mhz.map(|c| format!("{c} MHz")));
                        ui.end_row();
                        cell(ui, "Conso.", g.power_w.map(|p| format!("{p:.1} W")));
                        cell(ui, "Bridage", g.temp_slowdown.map(|t| format!("{t:.0} °C")));
                        ui.end_row();
                        cell(ui, "Ctrl mém.", g.util_mem.map(|u| format!("{u} %")));
                        cell(ui, "Arrêt", g.temp_shutdown.map(|t| format!("{t:.0} °C")));
                        ui.end_row();
                    });
            }
        });
    }

    let disks = find(&s.components, "Stockage");
    card(ui, "💾", "Stockage", None, |ui| {
        for d in disks {
            let temp = live
                .temps
                .iter()
                .find(|t| t.source == "SMART" && t.label == d.name);
            ui.horizontal(|ui| {
                badge(ui, detail(d, "Type"), ACCENT);
                badge(ui, detail(d, "Interface"), MUTED);
                ui.add(egui::Label::new(RichText::new(&d.name).strong()).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(t) = temp {
                        ui.label(
                            RichText::new(format!("{:.0} °C", t.celsius))
                                .strong()
                                .color(temp_color(t.celsius, t.warn, t.crit)),
                        );
                    }
                });
            });
            let h = detail(d, "Santé");
            let hc = if h.contains('✔') {
                GREEN
            } else if h.contains('⚠') {
                ORANGE
            } else {
                RED
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(detail(d, "Capacité")).small().color(MUTED));
                ui.label(RichText::new(h).small().color(hc));
                ui.label(
                    RichText::new(format!("fw {}", detail(d, "Firmware")))
                        .small()
                        .color(MUTED),
                );
            });
            ui.add_space(3.0);
        }
        if !live.disks.is_empty() {
            thin_sep(ui);
        }
        for v in &live.disks {
            let used = v.total.saturating_sub(v.available);
            let p = used as f32 / v.total.max(1) as f32;
            let label = format!(
                "{}  {} · {} {}{}",
                v.mount,
                if v.name.is_empty() {
                    tr("Sans nom")
                } else {
                    &v.name
                },
                v.fs,
                v.kind,
                if v.removable {
                    t(" · removable", " · amovible")
                } else {
                    ""
                }
            );
            meter(
                ui,
                &label,
                &format!(
                    "{} {} / {}",
                    human_bytes(v.available),
                    t("free", "libres"),
                    human_bytes(v.total)
                ),
                p,
                load_color(p * 100.0),
            );
        }
    });

    card(ui, "📈", "Processus actifs", None, |ui| {
        for pr in s.live.procs.iter().take(8) {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width() * 0.6, 18.0),
                    Layout::left_to_right(Align::Center),
                    |ui| ui.add(egui::Label::new(RichText::new(&pr.name)).truncate()),
                )
                .inner
                .on_hover_text(format!("PID {}", pr.pid));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(human_bytes(pr.mem)).small().color(MUTED));
                    ui.label(
                        RichText::new(format!("{:>4.1} %", pr.cpu)).color(load_color(pr.cpu * 4.0)),
                    );
                });
            });
        }
    });
}

// --- Column 3: network, audio, peripherals --------------------------------

fn column_io(
    ui: &mut Ui,
    s: &Shared,
    show_generic: &mut bool,
    refresh: &std::sync::atomic::AtomicBool,
) {
    let live = &s.live;

    card(ui, "🌐", "Réseau & audio", None, |ui| {
        for (i, a) in find(&s.components, "Réseau").iter().enumerate() {
            if i > 0 {
                thin_sep(ui);
            }
            let conn = detail(a, "Connexion");
            let up = detail(a, "État").contains('●');
            ui.horizontal(|ui| {
                ui.label(RichText::new("●").color(if up { GREEN } else { MUTED }));
                ui.add(egui::Label::new(RichText::new(&a.name).strong()).truncate());
            });
            sub(
                ui,
                &format!(
                    "{conn} · {} · {}",
                    detail(a, "Débit du lien"),
                    detail(a, "Adresse MAC")
                ),
            );
            if let Some(n) = live.nets.iter().find(|n| n.name == conn) {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("↓ {}/s", human_bytes(n.rx_per_s)))
                            .strong()
                            .color(GREEN),
                    );
                    ui.label(
                        RichText::new(format!("↑ {}/s", human_bytes(n.tx_per_s)))
                            .strong()
                            .color(ACCENT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Σ {} / {}",
                                human_bytes(n.total_rx),
                                human_bytes(n.total_tx)
                            ))
                            .small()
                            .color(MUTED),
                        );
                    });
                });
            }
        }
        let audio = find(&s.components, "Audio");
        if !audio.is_empty() {
            thin_sep(ui);
            for a in audio {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🔊").color(if detail(a, "État") == "OK" {
                        GREEN
                    } else {
                        ORANGE
                    }));
                    ui.add(egui::Label::new(&a.name).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(detail(a, "Fabricant")).small().color(MUTED));
                    });
                });
            }
        }
    });

    let visible: Vec<&Device> = s
        .devices
        .iter()
        .filter(|d| *show_generic || !d.generic)
        // internal disks and monitors already have their own cards
        .filter(|d| {
            *show_generic
                || !(matches!(d.category, "Disques" | "Écrans")
                    && !matches!(d.bus, "USB" | "Bluetooth"))
        })
        .collect();
    card(
        ui,
        "🔌",
        "Périphériques branchés",
        Some(
            RichText::new(visible.len().to_string())
                .strong()
                .color(ACCENT),
        ),
        |ui| {
            if !s.devices_loaded {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr("Énumération…")).color(MUTED));
                });
                return;
            }
            for d in &visible {
                let ok = d.status == "OK";
                ui.horizontal(|ui| {
                    ui.label(RichText::new(d.icon).color(if ok { ACCENT } else { ORANGE }))
                        .on_hover_text(format!(
                            "{} · {} {}",
                            tr(d.category),
                            t("status:", "état :"),
                            d.status
                        ));
                    let name = RichText::new(&d.name).color(if d.generic { MUTED } else { TEXT });
                    let hover = format!(
                        "{}
{}
{}",
                        d.manufacturer, d.ids, d.device_id
                    );
                    ui.add(egui::Label::new(name).truncate())
                        .on_hover_text(hover);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let c = match d.bus {
                            "USB" => ACCENT,
                            "Bluetooth" => VIOLET,
                            _ => MUTED,
                        };
                        badge(ui, d.bus, c);
                        if !d.manufacturer.is_empty() && !d.manufacturer.starts_with('(') {
                            ui.label(RichText::new(&d.manufacturer).small().color(MUTED));
                        }
                    });
                });
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.checkbox(
                    show_generic,
                    RichText::new(tr("Entrées génériques / système"))
                        .small()
                        .color(MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button(tr("⟳ Actualiser"))
                        .on_hover_text(tr("Actualisation auto toutes les 10 s"))
                        .clicked()
                    {
                        refresh.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                });
            });
        },
    );
}
