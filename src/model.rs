//! Data model shared between the collector threads and the UI.

use std::collections::{BTreeMap, VecDeque};

/// Number of samples kept in each temperature history (1 sample / second).
pub const HISTORY_LEN: usize = 120;

/// A single temperature reading, whatever its source.
#[derive(Clone, Debug)]
pub struct TempReading {
    /// Stable key used for history tracking.
    pub key: String,
    /// Human readable sensor name.
    pub label: String,
    /// Category shown in the UI (CPU, GPU, Stockage, Carte mère...).
    pub category: &'static str,
    /// Where the value comes from (NVML, ACPI, SMART, LibreHardwareMonitor).
    pub source: &'static str,
    pub celsius: f32,
    /// Temperature considered "hot" for this sensor (warning threshold).
    pub warn: f32,
    /// Temperature considered critical for this sensor.
    pub crit: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TempStats {
    pub history: VecDeque<f32>,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, Default)]
pub struct GpuLive {
    pub name: String,
    pub temp: Option<f32>,
    pub temp_slowdown: Option<f32>,
    pub temp_shutdown: Option<f32>,
    pub fan_percent: Option<u32>,
    pub util_gpu: Option<u32>,
    pub util_mem: Option<u32>,
    pub mem_used: Option<u64>,
    pub mem_total: Option<u64>,
    pub power_w: Option<f32>,
    pub clock_core_mhz: Option<u32>,
    pub clock_mem_mhz: Option<u32>,
    pub driver: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DiskLive {
    pub name: String,
    pub mount: String,
    pub fs: String,
    pub kind: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
}

#[derive(Clone, Debug, Default)]
pub struct NetLive {
    pub name: String,
    pub rx_per_s: u64,
    pub tx_per_s: u64,
    pub total_rx: u64,
    pub total_tx: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ProcLive {
    pub name: String,
    pub pid: u32,
    pub cpu: f32,
    pub mem: u64,
}

/// Values refreshed every second.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub cpu_brand: String,
    pub cpu_total: f32,
    pub cores: Vec<(f32, u64)>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub uptime_s: u64,
    pub disks: Vec<DiskLive>,
    pub nets: Vec<NetLive>,
    pub gpus: Vec<GpuLive>,
    pub procs: Vec<ProcLive>,
    pub temps: Vec<TempReading>,
    pub temp_stats: BTreeMap<String, TempStats>,
    /// Informational notes on unavailable sensor sources.
    pub notes: Vec<String>,
}

/// A hardware component with its key/value details.
#[derive(Clone, Debug, Default)]
pub struct Component {
    pub name: String,
    pub details: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct Section {
    pub title: &'static str,
    pub items: Vec<Component>,
}

/// A connected (present) Plug-and-Play device.
#[derive(Clone, Debug, Default)]
pub struct Device {
    pub category: &'static str,
    pub icon: &'static str,
    pub name: String,
    pub manufacturer: String,
    pub status: String,
    pub bus: &'static str,
    pub device_id: String,
    /// "VID:PID" for USB/HID devices.
    pub ids: String,
    pub generic: bool,
}

#[derive(Default)]
pub struct Shared {
    pub live: Live,
    pub components: Vec<Section>,
    pub components_loaded: bool,
    pub devices: Vec<Device>,
    pub devices_loaded: bool,
    pub is_admin: bool,
}
