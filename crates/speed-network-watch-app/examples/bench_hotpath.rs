//! Release-mode microbenchmark for Speed Network Watch hot paths.
//!
//! Run: `cargo run --release -p speed-network-watch-app --example bench_hotpath`
//! Always record machine context and iteration count when quoting timings.

use std::hint::black_box;
use std::time::{Duration, Instant};

use speed_network_watch_core::adapter::{classify_adapter, AdapterKind, AdapterSnapshot};
use speed_network_watch_core::dataplan::{CivilDate, DataPlanUsage};
use speed_network_watch_core::rate::RateTracker;
use speed_network_watch_core::selection::{resolve_selection, AdapterSelectionConfig};
use speed_network_watch_core::units::{format_bytes_iec, format_speed, SpeedUnit};
use speed_network_watch_core::wifi_qr::{wifi_qr_payload, WifiSecurity};
use speed_network_watch_services::qr_export::qr_png_bytes;

fn build_69_adapters() -> Vec<AdapterSnapshot> {
    let templates = [
        (6u32, "Ethernet", "Realtek PCIe 2.5GbE Family Controller"),
        (71, "Wi-Fi", "Intel(R) Wi-Fi 6E AX211 160MHz"),
        (53, "Tailscale", "Tailscale Tunnel Wintun"),
        (53, "vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter"),
        (24, "Loopback", "Software Loopback Interface 1"),
        (6, "Ethernet-Npcap", "Npcap Packet Driver (NPCAP)"),
    ];
    (0..69u32)
        .map(|i| {
            let (t, name, desc) = templates[(i as usize) % templates.len()];
            let full_name = format!("{name}-{i}");
            AdapterSnapshot {
                id: format!("00000000-0000-4000-8000-{i:012x}"),
                index: i + 1,
                name: full_name.clone(),
                description: desc.to_owned(),
                kind: classify_adapter(t, &full_name, desc),
                is_up: i % 2 == 0,
                link_speed_bps: 1_000_000_000,
                rx_bytes: u64::from(i) * 1_024 * 1_024,
                tx_bytes: u64::from(i) * 512 * 1_024,
                mac: Some("AA:BB:CC:DD:EE:FF".to_owned()),
                is_default_route: i == 0,
            }
        })
        .collect()
}

fn bench<F: FnMut()>(label: &str, iters: u32, mut f: F) {
    // Warmup
    for _ in 0..10 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    let per_iter_us = elapsed.as_secs_f64() * 1_000_000.0 / f64::from(iters);
    println!("{label:<42} {per_iter_us:>8.2} us/iter  ({iters} iters, {elapsed:.2?})");
}

fn main() {
    println!("Speed Network Watch — Hot-Path Benchmark (--release)");
    println!("====================================================");

    let adapters = build_69_adapters();
    let cfg = AdapterSelectionConfig::default();

    bench("classify_adapter (x69)", 5_000, || {
        let mut physical = 0usize;
        for a in &adapters {
            if classify_adapter(6, &a.name, &a.description) == AdapterKind::Ethernet {
                physical += 1;
            }
        }
        black_box(physical);
    });

    bench("resolve_selection Auto (69 NICs)", 10_000, || {
        black_box(resolve_selection(&cfg, &adapters));
    });

    let sel = resolve_selection(&cfg, &adapters);
    let mut tracker = RateTracker::default();
    let t0 = Instant::now();
    let _ = tracker.update(&adapters, &sel.selected_ids, t0);
    let mut tick = 1u64;
    bench("RateTracker::update steady (69 NICs)", 10_000, || {
        let t = t0 + Duration::from_secs(tick);
        tick += 1;
        black_box(tracker.update(&adapters, &sel.selected_ids, t));
    });

    bench("format_speed + format_bytes_iec", 20_000, || {
        black_box(format_speed(125_000_000, SpeedUnit::Auto, 2));
        black_box(format_bytes_iec(536_870_912));
    });

    let mut plan = DataPlanUsage::new(CivilDate::new(2026, 12, 24), 1);
    bench("DataPlanUsage alert check", 20_000, || {
        black_box(plan.add_usage_and_check_alerts(1024, 500_000_000_000, &[50, 75, 90, 100]));
    });

    let qr = wifi_qr_payload("SpeedNetworkWatch-Test", None, WifiSecurity::Open, false);
    bench("qr_png_bytes", 200, || {
        black_box(qr_png_bytes(&qr).expect("qr png"));
    });

    #[cfg(windows)]
    {
        use speed_network_watch_core::nic_source::NicSource;
        let nic = speed_network_watch_platform::default_nic_source();
        bench("Win32 GetIfTable2 snapshot (live)", 200, || {
            black_box(nic.snapshot().expect("GetIfTable2"));
        });
    }
}
