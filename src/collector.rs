//! Background threads feeding the shared state.
//!
//! * fast thread (1 s): CPU / RAM / disks / network / processes (sysinfo),
//!   GPU (NVML) and temperatures (WMI).
//! * slow thread: component inventory once, PnP devices every 10 s or on demand.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor, TemperatureThreshold};
use sysinfo::{DiskKind, Disks, Networks, ProcessesToUpdate, System};
use wmi::WMIConnection;

use crate::model::{
    DiskLive, GpuLive, HISTORY_LEN, Live, NetLive, ProcLive, Shared, TempReading, TempStats,
};
use crate::wmi_info::{self, TempSources};

pub struct Collector {
    pub shared: Arc<Mutex<Shared>>,
    pub refresh_devices: Arc<AtomicBool>,
}

impl Collector {
    pub fn start(ctx: eframe::egui::Context, is_admin: bool) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            is_admin,
            ..Default::default()
        }));
        let refresh_devices = Arc::new(AtomicBool::new(false));

        {
            let shared = shared.clone();
            let ctx = ctx.clone();
            thread::Builder::new()
                .name("fast-sensors".into())
                .spawn(move || fast_loop(shared, ctx))
                .expect("thread");
        }
        {
            let shared = shared.clone();
            let flag = refresh_devices.clone();
            thread::Builder::new()
                .name("inventory".into())
                .spawn(move || slow_loop(shared, ctx, flag))
                .expect("thread");
        }
        Self {
            shared,
            refresh_devices,
        }
    }
}

fn slow_loop(shared: Arc<Mutex<Shared>>, ctx: eframe::egui::Context, flag: Arc<AtomicBool>) {
    let Ok(cim) = WMIConnection::new() else {
        return;
    };
    let components = wmi_info::components(&cim);
    {
        let mut s = shared.lock().unwrap();
        s.components = components;
        s.components_loaded = true;
    }
    ctx.request_repaint();

    let mut last = Instant::now() - Duration::from_secs(60);
    loop {
        if last.elapsed() >= Duration::from_secs(10) || flag.swap(false, Ordering::Relaxed) {
            let devices = wmi_info::devices(&cim);
            {
                let mut s = shared.lock().unwrap();
                s.devices = devices;
                s.devices_loaded = true;
            }
            ctx.request_repaint();
            last = Instant::now();
        }
        thread::sleep(Duration::from_millis(250));
    }
}

fn fast_loop(shared: Arc<Mutex<Shared>>, ctx: eframe::egui::Context) {
    let Ok(mut sys) = System::new_all() else {
        return;
    };
    let mut disks = Disks::new_with_refreshed_list().ok();
    let mut nets = Networks::new_with_refreshed_list().ok();
    let nvml = Nvml::init().ok();
    let nvml_driver = nvml.as_ref().and_then(|n| n.sys_driver_version().ok());
    let mut temps = TempSources::new();
    let mut last_tick = Instant::now();
    let mut tick: u64 = 0;

    // Let sysinfo get a first CPU usage delta.
    thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);

    loop {
        let elapsed = last_tick.elapsed().as_secs_f64().max(0.1);
        last_tick = Instant::now();

        sys.refresh_cpu_all();
        sys.refresh_memory();
        if tick.is_multiple_of(2) {
            sys.refresh_processes(ProcessesToUpdate::All, true);
        }
        if let Some(d) = disks.as_mut()
            && tick.is_multiple_of(10)
        {
            d.refresh(true);
        }
        if let Some(n) = nets.as_mut() {
            n.refresh(true);
        }

        let mut live = Live {
            cpu_brand: sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .unwrap_or_default(),
            cpu_total: sys.global_cpu_usage(),
            cores: sys
                .cpus()
                .iter()
                .map(|c| (c.usage(), c.frequency()))
                .collect(),
            mem_used: sys.used_memory(),
            mem_total: sys.total_memory(),
            swap_used: sys.used_swap(),
            swap_total: sys.total_swap(),
            uptime_s: System::uptime().unwrap_or(0),
            ..Default::default()
        };

        if let Some(d) = disks.as_ref() {
            live.disks = d
                .iter()
                .map(|d| DiskLive {
                    name: d.name().to_string_lossy().into_owned(),
                    mount: d.mount_point().display().to_string(),
                    fs: d.file_system().to_string_lossy().into_owned(),
                    kind: match d.kind() {
                        DiskKind::SSD => "SSD".into(),
                        DiskKind::HDD => "HDD".into(),
                        _ => "?".into(),
                    },
                    total: d.total_space(),
                    available: d.available_space(),
                    removable: d.is_removable(),
                })
                .collect();
        }

        if let Some(n) = nets.as_ref() {
            let mut v: Vec<NetLive> = n
                .iter()
                .filter(|(_, d)| d.total_received() + d.total_transmitted() > 0)
                .map(|(name, d)| NetLive {
                    name: name.to_string_lossy().into_owned(),
                    rx_per_s: (d.received() as f64 / elapsed) as u64,
                    tx_per_s: (d.transmitted() as f64 / elapsed) as u64,
                    total_rx: d.total_received(),
                    total_tx: d.total_transmitted(),
                })
                .collect();
            v.sort_by_key(|n| std::cmp::Reverse(n.total_rx + n.total_tx));
            live.nets = v;
        }

        let ncpu = sys.cpus().len().max(1) as f32;
        let mut procs: Vec<ProcLive> = sys
            .processes()
            .values()
            .map(|p| ProcLive {
                name: p.name().to_string_lossy().into_owned(),
                pid: p.pid().as_u32(),
                cpu: p.cpu_usage() / ncpu,
                mem: p.memory(),
            })
            .collect();
        procs.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem)));
        procs.truncate(12);
        live.procs = procs;

        // --- GPU (NVIDIA) ----------------------------------------------
        let mut readings: Vec<TempReading> = Vec::new();
        if let Some(nvml) = &nvml {
            let count = nvml.device_count().unwrap_or(0);
            for i in 0..count {
                let Ok(dev) = nvml.device_by_index(i) else {
                    continue;
                };
                let mem = dev.memory_info().ok();
                let util = dev.utilization_rates().ok();
                let g = GpuLive {
                    name: dev.name().unwrap_or_else(|_| format!("GPU {i}")),
                    temp: dev
                        .temperature(TemperatureSensor::Gpu)
                        .ok()
                        .map(|t| t as f32),
                    temp_slowdown: dev
                        .temperature_threshold(TemperatureThreshold::Slowdown)
                        .ok()
                        .map(|t| t as f32),
                    temp_shutdown: dev
                        .temperature_threshold(TemperatureThreshold::Shutdown)
                        .ok()
                        .map(|t| t as f32),
                    fan_percent: dev.fan_speed(0).ok(),
                    util_gpu: util.as_ref().map(|u| u.gpu),
                    util_mem: util.as_ref().map(|u| u.memory),
                    mem_used: mem.as_ref().map(|m| m.used),
                    mem_total: mem.as_ref().map(|m| m.total),
                    power_w: dev.power_usage().ok().map(|p| p as f32 / 1000.0),
                    clock_core_mhz: dev.clock_info(Clock::Graphics).ok(),
                    clock_mem_mhz: dev.clock_info(Clock::Memory).ok(),
                    driver: nvml_driver.clone(),
                };
                if let Some(t) = g.temp {
                    let crit = g.temp_slowdown.unwrap_or(90.0);
                    readings.push(TempReading {
                        key: format!("nvml:{i}"),
                        label: g.name.clone(),
                        category: "GPU",
                        source: "NVML",
                        celsius: t,
                        warn: crit - 15.0,
                        crit,
                    });
                }
                live.gpus.push(g);
            }
        }

        temps.read(&mut readings, &mut live.notes);
        live.temps = readings;

        {
            let mut s = shared.lock().unwrap();
            // Carry history forward.
            let mut stats = std::mem::take(&mut s.live.temp_stats);
            for r in &live.temps {
                let e = stats.entry(r.key.clone()).or_insert_with(|| TempStats {
                    history: Default::default(),
                    min: r.celsius,
                    max: r.celsius,
                });
                e.history.push_back(r.celsius);
                while e.history.len() > HISTORY_LEN {
                    e.history.pop_front();
                }
                e.min = e.min.min(r.celsius);
                e.max = e.max.max(r.celsius);
            }
            live.temp_stats = stats;
            s.live = live;
        }
        ctx.request_repaint();

        tick += 1;
        let spent = last_tick.elapsed();
        thread::sleep(Duration::from_secs(1).saturating_sub(spent));
    }
}
