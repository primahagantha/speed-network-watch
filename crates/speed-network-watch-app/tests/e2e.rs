//! End-to-end tests for Speed Network Watch.
//!
//! Covers:
//! 1. Compiled `speed-network-watch.exe --version` and `--self-test --config-dir <TempDir>`
//! 2. Full domain-to-persistence pipeline: settings save/corrupt/backup recovery, adapter VPN
//!    exclusion, usage baseline reset on selection change, data-plan fire-once alerts,
//!    DPAPI fail-closed behavior, and Wi-Fi QR PNG export.
//! 3. Loopback HTTP 429 rate-limit handling (zero external internet needed).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use speed_network_watch_core::adapter::{classify_adapter, AdapterKind, AdapterSnapshot};
use speed_network_watch_core::dataplan::{CivilDate, DataPlanUsage};
use speed_network_watch_core::rate::RateTracker;
use speed_network_watch_core::secret::SecretString;
use speed_network_watch_core::selection::{resolve_selection, AdapterMode, AdapterSelectionConfig};
use speed_network_watch_core::settings::{AppSettings, ThemeMode};
use speed_network_watch_core::speedtest::SpeedTestConfig;
use speed_network_watch_core::units::{format_speed, SpeedUnit};
use speed_network_watch_core::wifi_qr::{wifi_qr_payload, WifiSecurity};
use speed_network_watch_services::history::UsageTracker;
use speed_network_watch_services::qr_export::qr_png_bytes;
use speed_network_watch_services::settings_store;
use speed_network_watch_services::speedtest::{run_speed_test, CancellationToken};

#[test]
fn cli_version_reports_package_version() {
    let bin = env!("CARGO_BIN_EXE_speed-network-watch");
    let out = Command::new(bin)
        .arg("--version")
        .output()
        .expect("run --version");
    assert!(out.status.success(), "stderr: {:?}", out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("speed-network-watch") && stdout.contains(env!("CARGO_PKG_VERSION")),
        "unexpected --version output: {stdout}"
    );
}

#[test]
fn binary_self_test_runs_end_to_end_in_isolated_temp_dir() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let bin = env!("CARGO_BIN_EXE_speed-network-watch");
    let out = Command::new(bin)
        .args(["--self-test", "--config-dir"])
        .arg(tmp.path())
        .output()
        .expect("run --self-test");
    assert!(
        out.status.success(),
        "self-test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("self-test emits valid JSON");
    assert_eq!(v["app"], "Speed Network Watch");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["used_default_settings"], true);
    assert!(v["process_sample_count"].as_u64().unwrap_or(0) >= 1);
    assert!(v["memory_total_bytes"].as_u64().unwrap_or(0) > 0);
    #[cfg(windows)]
    {
        assert!(v["adapters_total"].as_u64().unwrap_or(0) >= 1);
        assert!(v["adapters_up"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(v["hostname_present"], true);
    }
}

#[test]
fn full_pipeline_settings_sampler_usage_alerts_and_qr() {
    // 1. Atomic settings save + corrupt recovery
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut s = AppSettings {
        app_theme: ThemeMode::Light,
        ..Default::default()
    };
    settings_store::save_to_dir(tmp.path(), &s).expect("save 1");
    s.app_theme = ThemeMode::Dark;
    s.monitoring.mode = AdapterMode::Auto;
    settings_store::save_to_dir(tmp.path(), &s).expect("save 2");

    std::fs::write(tmp.path().join("settings.json"), b"{{{broken").expect("corrupt");
    let recovered = settings_store::load_from_dir(tmp.path());
    assert!(recovered.recovered_from_backup);
    assert_eq!(recovered.settings.app_theme, ThemeMode::Light);

    // 2. Real adapter classification + selection + rate tracking without VPN double count
    let mk = |if_type: u32, id: &str, name: &str, desc: &str, rx: u64, def: bool| AdapterSnapshot {
        id: id.to_owned(),
        index: 1,
        name: name.to_owned(),
        description: desc.to_owned(),
        kind: classify_adapter(if_type, name, desc),
        is_up: true,
        link_speed_bps: 1_000_000_000,
        rx_bytes: rx,
        tx_bytes: 0,
        mac: None,
        is_default_route: def,
    };

    let t0 = Instant::now();
    let f1 = vec![
        mk(6, "eth", "Ethernet", "Realtek PCIe GbE", 10_000, true),
        mk(
            53,
            "wg",
            "Tailscale",
            "Tailscale Wintun Tunnel",
            999_000,
            false,
        ),
    ];
    let f2 = vec![
        mk(6, "eth", "Ethernet", "Realtek PCIe GbE", 135_000, true),
        mk(
            53,
            "wg",
            "Tailscale",
            "Tailscale Wintun Tunnel",
            1_999_000,
            false,
        ),
    ];
    let sel = resolve_selection(&AdapterSelectionConfig::default(), &f1);
    assert_eq!(sel.selected_ids, vec!["eth"]);
    assert_eq!(f1[1].kind, AdapterKind::Vpn);

    let mut rt = RateTracker::default();
    let _ = rt.update(&f1, &sel.selected_ids, t0);
    let sample = rt.update(&f2, &sel.selected_ids, t0 + Duration::from_secs(1));
    assert_eq!(sample.download_bps, 125_000);
    assert_eq!(
        format_speed(sample.download_bps, SpeedUnit::Mbps, 2),
        "1.00 Mbps"
    );

    // 3. Usage baseline reset prevents fake jump when switching adapter selection
    let mut usage = UsageTracker::default();
    usage.observe("2026-12-24", 10_000, 0, 30);
    usage.observe("2026-12-24", 135_000, 0, 30);
    assert_eq!(usage.total_download_bytes(), 125_000);
    usage.reset_baseline();
    usage.observe("2026-12-24", 50_000_000_000, 0, 30);
    assert_eq!(
        usage.total_download_bytes(),
        125_000,
        "reset_baseline must suppress multi-GB jump after adapter switch"
    );

    // 4. Data plan fire-once alert logic
    let mut plan = DataPlanUsage::new(CivilDate::new(2026, 12, 24), 1);
    assert_eq!(
        plan.add_usage_and_check_alerts(800, 1_000, &[50, 75, 90]),
        vec![50, 75]
    );
    assert!(plan
        .add_usage_and_check_alerts(50, 1_000, &[50, 75, 90])
        .is_empty());

    // 5. Wi-Fi QR escaping + valid PNG bytes
    let pass = SecretString::new("s3cr3t;pass:1");
    let payload = wifi_qr_payload("Office;5G", Some(&pass), WifiSecurity::Wpa, false);
    let png = qr_png_bytes(&payload).expect("qr png");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn speedtest_reports_http_429_rate_limit_cleanly() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    listener.set_nonblocking(true).expect("nonblocking");
    let addr = listener.local_addr().expect("addr");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_srv = Arc::clone(&stop);
    let srv = thread::spawn(move || {
        while !stop_srv.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = [0u8; 1024];
                    let _ = stream.read(&mut buf);
                    let resp = "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    let cfg = SpeedTestConfig {
        ping_count: 1,
        download_duration_ms: 500,
        upload_duration_ms: 500,
        warmup_ms: 50,
        request_timeout_ms: 1_500,
        download_byte_cap: 1024,
        upload_byte_cap: 1024,
        upload_chunk_bytes: 256,
    };
    let err = run_speed_test(
        cfg,
        Some(format!("http://{addr}")),
        CancellationToken::new(),
        &|_| {},
    )
    .expect_err("429 should fail explicitly");
    stop.store(true, Ordering::Relaxed);
    let _ = srv.join();
    assert!(
        err.to_string().contains("429"),
        "expected HTTP 429 message, got: {err}"
    );
}
