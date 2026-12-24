//! Running process & memory snapshot via `sysinfo` (`system` feature only).
//!
//! Honesty rule: standard non-elevated user-mode APIs do NOT expose per-process network B/s on Windows
//! (that requires ETW kernel providers + admin elevation). We show real process memory and CPU usage
//! and label the network column explicitly as unavailable in non-admin mode rather than inventing numbers.

use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
}

#[derive(Debug)]
pub struct ProcessMonitor {
    sys: System,
}

impl Default for ProcessMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessMonitor {
    pub fn new() -> Self {
        Self {
            sys: System::new_all().expect("sysinfo System initialization failed"),
        }
    }

    pub fn memory_totals(&self) -> (u64, u64) {
        (self.sys.total_memory(), self.sys.used_memory())
    }

    /// Lightweight global CPU% and RAM% snapshot for optional floating widget metrics.
    pub fn system_usage_pct(&mut self) -> (f32, f32) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        let cpu = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        let total = self.sys.total_memory().max(1) as f64;
        let used = self.sys.used_memory() as f64;
        let ram = ((used / total) * 100.0).clamp(0.0, 100.0) as f32;
        (cpu, ram)
    }

    /// Returns a map of PID -> process name for annotating active TCP/UDP sockets.
    pub fn pid_name_map(&mut self) -> std::collections::HashMap<u32, String> {
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        self.sys
            .processes()
            .iter()
            .map(|(pid, p)| (pid.as_u32(), p.name().to_string_lossy().into_owned()))
            .collect()
    }

    /// Refreshes all processes and returns top `limit` sorted by resident memory descending.
    /// Call periodically (>= 500 ms apart) on a worker thread so CPU deltas have a baseline.
    pub fn refresh(&mut self, limit: usize) -> Vec<ProcessEntry> {
        self.sys.refresh_memory();
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut rows: Vec<ProcessEntry> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcessEntry {
                pid: pid.as_u32(),
                name: p.name().to_string_lossy().into_owned(),
                memory_bytes: p.memory(),
                cpu_percent: p.cpu_usage(),
            })
            .collect();
        rows.sort_by(|a, b| {
            b.memory_bytes
                .cmp(&a.memory_bytes)
                .then_with(|| b.cpu_percent.total_cmp(&a.cpu_percent))
        });
        rows.truncate(limit.clamp(1, 200));
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_nonempty_sorted_process_list() {
        let mut m = ProcessMonitor::new();
        let first = m.refresh(25);
        assert!(!first.is_empty());
        for w in first.windows(2) {
            assert!(w[0].memory_bytes >= w[1].memory_bytes);
        }
        let (total, used) = m.memory_totals();
        assert!(total > 0 && used > 0);
    }
}
