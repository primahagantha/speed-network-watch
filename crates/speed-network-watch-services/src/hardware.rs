//! Cross-platform CPU, RAM, GPU/VRAM, swap, disk, battery and uptime sampler built on `sysinfo`.
//!
//! Runs on a worker thread and produces pure `core::hardware::HardwareMetrics`. GPU utilization
//! requires consecutive refreshes on the same `Gpus` instance, so callers retain `HardwareSampler`.

use speed_network_watch_core::hardware::HardwareMetrics;
use sysinfo::{Disks, Gpus, System};

pub struct HardwareSampler {
    sys: System,
    gpus: Option<Gpus>,
    disks: Option<Disks>,
}

impl HardwareSampler {
    pub fn new() -> Self {
        Self {
            sys: System::new_all().expect("sysinfo System initialization failed"),
            gpus: Gpus::new().ok(),
            disks: Disks::new_with_refreshed_list().ok(),
        }
    }

    pub fn sample(&mut self) -> HardwareMetrics {
        self.sys.refresh_memory();
        self.sys.refresh_cpu_usage();
        if let Some(disks) = &mut self.disks {
            disks.refresh(false);
        }

        let mut hw = HardwareMetrics {
            cpu_percent: self.sys.global_cpu_usage().clamp(0.0, 100.0),
            logical_cores: self.sys.cpus().len() as u32,
            ram_used_bytes: self.sys.used_memory(),
            ram_total_bytes: self.sys.total_memory(),
            ram_percent: if self.sys.total_memory() > 0 {
                (self.sys.used_memory() as f64 / self.sys.total_memory() as f64 * 100.0) as f32
            } else {
                0.0
            },
            swap_used_bytes: self.sys.used_swap(),
            swap_total_bytes: self.sys.total_swap(),
            uptime_secs: System::uptime().unwrap_or(0),
            ..HardwareMetrics::default()
        };

        if let Some(gpus) = &mut self.gpus {
            gpus.refresh(true);
            // Pick the discrete GPU when present (highest total VRAM or non-integrated), else first.
            let mut best: Option<(u64, f32, Option<u64>, Option<u64>, String)> = None;
            for gpu in gpus.iter() {
                let vendor = gpu.vendor().unwrap_or("").to_lowercase();
                let model = gpu.model().unwrap_or("GPU").to_string();
                let is_integrated =
                    vendor.contains("intel") && !model.to_lowercase().contains("arc");
                let weight = if is_integrated {
                    0u64
                } else {
                    gpu.total_memory().unwrap_or(1)
                };
                if best.is_none() || weight > best.as_ref().map(|b| b.0).unwrap_or(0) {
                    best = Some((
                        weight,
                        gpu.usage().unwrap_or(0.0).clamp(0.0, 100.0),
                        gpu.used_memory(),
                        gpu.total_memory(),
                        if model.trim().is_empty() {
                            "GPU".to_owned()
                        } else {
                            model
                        },
                    ));
                }
            }
            if let Some((_, usage, vram_used, vram_total, name)) = best {
                hw.gpu_name = name;
                hw.gpu_percent = Some(usage);
                hw.gpu_vram_used_bytes = vram_used;
                hw.gpu_vram_total_bytes = vram_total;
            }
        }

        // Aggregate physical (non-removable) disk space, deduplicated by mount point on Linux.
        if let Some(disks) = &self.disks {
            let mut total: u64 = 0;
            let mut avail: u64 = 0;
            for d in disks.iter().filter(|d| !d.is_removable()) {
                let cap = d.total_space();
                if cap >= 16 * 1024 * 1024 * 1024 {
                    total = total.saturating_add(cap);
                    avail = avail.saturating_add(d.available_space());
                }
            }
            if total == 0 {
                if let Some(d) = disks.iter().next() {
                    total = d.total_space();
                    avail = d.available_space();
                }
            }
            hw.disk_total_bytes = total;
            hw.disk_used_bytes = total.saturating_sub(avail);
        }

        hw.battery_percent = battery_percent_f32();
        hw
    }
}

impl Default for HardwareSampler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
fn battery_percent_f32() -> Option<f32> {
    // sysinfo-only crate boundary: battery percentage read from Win32 Power API via a tiny FFI
    // is avoided in `services` (pure crate); `None` here is filled by `app` runtime via `platform`.
    None
}

#[cfg(target_os = "linux")]
fn battery_percent_f32() -> Option<f32> {
    let entries = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for e in entries.flatten() {
        let p = e.path();
        let ty = std::fs::read_to_string(p.join("type")).ok()?;
        if ty.trim() == "Battery" {
            if let Ok(cap) = std::fs::read_to_string(p.join("capacity")) {
                if let Ok(v) = cap.trim().parse::<f32>() {
                    return Some(v.clamp(0.0, 100.0));
                }
            }
        }
    }
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
fn battery_percent_f32() -> Option<f32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_sampler_reports_ram_and_cpu() {
        let mut sampler = HardwareSampler::new();
        let hw = sampler.sample();
        assert!(hw.ram_total_bytes > 0);
        assert!(hw.logical_cores > 0);
        assert!(hw.ram_percent >= 0.0 && hw.ram_percent <= 100.0);
    }
}
