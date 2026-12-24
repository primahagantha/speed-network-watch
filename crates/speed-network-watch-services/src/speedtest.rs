//! HTTP throughput speed test engine (`reqwest` async on a dedicated current-thread Tokio runtime).
//!
//! Transport & accuracy decisions:
//! - TLS via Windows **Schannel** (`native-tls` feature -> `secur32.dll`): zero OpenSSL DLLs, zero
//!   C crypto builds, uses Windows enterprise root certificates.
//! - `Accept-Encoding: identity` + `Cache-Control: no-cache` + unique cache-busting query nonce so
//!   compressible payloads or proxy caches can never produce fake multi-gigabit numbers.
//! - TCP slow-start warmup (`config.warmup_ms`) excluded from final steady-state averages.
//! - Idle-chunk timeout (15 s) rather than total-transfer timeout so long transfers are not killed,
//!   and `tokio::select!` with `CancellationToken` for instant mid-download/mid-upload cancellation.
//! - Progress callbacks throttled to <= 8 Hz to keep GPUI UI rendering at 60 FPS without message floods.

use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use speed_network_watch_core::speedtest::{
    percentile_f64, steady_state_bps, SlidingRate, SpeedTestConfig, SpeedTestPhase,
    SpeedTestProgress, SpeedTestResult,
};
use speed_network_watch_core::speedtest_servers::{
    builtin_speedtest_sources, SpeedTestProtocol, SpeedTestSource,
};
use speed_network_watch_core::stats::{jitter, loss_percent};
pub use tokio_util::sync::CancellationToken;

use crate::config::is_valid_http_base_url;

pub const DEFAULT_SPEEDTEST_BASE_URL: &str = "https://speed.cloudflare.com";
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(120);
const IDLE_CHUNK_TIMEOUT: Duration = Duration::from_secs(15);
static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, thiserror::Error)]
pub enum SpeedTestError {
    #[error("invalid speed test base URL: {0}")]
    InvalidBaseUrl(String),
    #[error("HTTP client setup failed: {0}")]
    ClientSetup(String),
    #[error("speed test server unreachable: {0}")]
    Unreachable(String),
}

fn next_nonce() -> u64 {
    let time_part = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    time_part
        ^ NONCE_COUNTER
            .fetch_add(1, Ordering::Relaxed)
            .rotate_left(17)
}

fn server_label_from_base(base: &str) -> String {
    let no_scheme = base
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    no_scheme.split('/').next().unwrap_or("custom").to_owned()
}

fn host_and_port_from_base(base: &str) -> (String, u16) {
    let is_https = base.trim().starts_with("https://");
    let authority = server_label_from_base(base);
    if let Some((h, p)) = authority.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return (h.trim_matches(['[', ']']).to_owned(), port);
        }
    }
    (
        authority.trim_matches(['[', ']']).to_owned(),
        if is_https { 443 } else { 80 },
    )
}

fn resolve_target_ip_and_ms(base: &str) -> (Option<String>, Option<f64>) {
    use std::net::ToSocketAddrs;
    let (host, port) = host_and_port_from_base(base);
    let t0 = Instant::now();
    let res = (host.as_str(), port).to_socket_addrs();
    let ms = t0.elapsed().as_secs_f64() * 1_000.0;
    match res {
        Ok(mut iter) => {
            let ip = iter.next().map(|a| a.ip().to_string());
            (ip, Some(ms))
        }
        Err(_) => (None, None),
    }
}

fn extract_pop_from_headers(headers: &reqwest::header::HeaderMap) -> Option<String> {
    if let Some(city) = headers
        .get("cf-meta-city")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(city.to_owned());
    }
    if let Some(ray) = headers.get("cf-ray").and_then(|v| v.to_str().ok()) {
        if let Some((_, colo)) = ray.rsplit_once('-') {
            let c = colo.trim();
            if !c.is_empty() && c.len() <= 8 {
                return Some(c.to_owned());
            }
        }
    }
    None
}

fn format_http_version(v: reqwest::Version) -> String {
    match v {
        reqwest::Version::HTTP_09 => "HTTP/0.9".to_owned(),
        reqwest::Version::HTTP_10 => "HTTP/1.0".to_owned(),
        reqwest::Version::HTTP_11 => "HTTP/1.1".to_owned(),
        reqwest::Version::HTTP_2 => "HTTP/2".to_owned(),
        reqwest::Version::HTTP_3 => "HTTP/3".to_owned(),
        _ => format!("{v:?}"),
    }
}

fn push_capped_sample(buf: &mut Vec<u64>, val: u64) {
    if buf.len() >= 40 {
        buf.remove(0);
    }
    buf.push(val);
}

/// Platform TLS: Schannel (`native-tls`) on Windows, rustls with platform verifier on Linux.
trait PlatformTls {
    fn use_platform_tls(self) -> Self;
}

impl PlatformTls for reqwest::ClientBuilder {
    fn use_platform_tls(self) -> Self {
        #[cfg(windows)]
        {
            self.use_native_tls()
        }
        #[cfg(not(windows))]
        {
            self.use_rustls_tls()
        }
    }
}

fn new_client(cfg: &SpeedTestConfig) -> Result<reqwest::Client, SpeedTestError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(cfg.request_timeout_ms))
        .use_platform_tls()
        .redirect(reqwest::redirect::Policy::limited(5))
        .pool_max_idle_per_host(4)
        .build()
        .map_err(|e| SpeedTestError::ClientSetup(e.to_string()))
}

/// Runs a full Ping -> Download -> Upload speed test synchronously on the **calling worker thread**
/// using the classic Cloudflare-compatible base URL (preserved for callers and loopback tests).
pub fn run_speed_test(
    config: SpeedTestConfig,
    base_url: Option<String>,
    cancel: CancellationToken,
    on_progress: &dyn Fn(SpeedTestProgress),
) -> Result<SpeedTestResult, SpeedTestError> {
    let raw_base = base_url.unwrap_or_else(|| DEFAULT_SPEEDTEST_BASE_URL.to_owned());
    if !is_valid_http_base_url(&raw_base) {
        return Err(SpeedTestError::InvalidBaseUrl(raw_base));
    }
    let trimmed = raw_base.trim_end_matches('/').to_owned();
    let source = SpeedTestSource {
        id: "custom-or-default".to_owned(),
        name: server_label_from_base(&trimmed),
        operator: "Custom".to_owned(),
        region: String::new(),
        base_url: trimmed,
        protocol: SpeedTestProtocol::Cloudflare,
        download_path: "/__down".to_owned(),
        ping_path: "/__down".to_owned(),
        upload_path: Some("/__up".to_owned()),
        default_streams: 1,
        auto_eligible: false,
        builtin: false,
    };
    run_speed_test_with_source(config, source, 1, false, cancel, on_progress)
}

/// Multi-source, multi-stream speed test entry point (Cloudflare HTTP, LibreSpeed, direct-file mirrors).
pub fn run_speed_test_with_source(
    mut config: SpeedTestConfig,
    source: SpeedTestSource,
    streams: u8,
    allow_upload_fallback: bool,
    cancel: CancellationToken,
    on_progress: &dyn Fn(SpeedTestProgress),
) -> Result<SpeedTestResult, SpeedTestError> {
    config.validate();
    if !is_valid_http_base_url(&source.base_url) {
        return Err(SpeedTestError::InvalidBaseUrl(source.base_url.clone()));
    }
    let streams = streams.clamp(1, 8);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| SpeedTestError::ClientSetup(e.to_string()))?;
    rt.block_on(run_async(
        config,
        source,
        streams,
        allow_upload_fallback,
        cancel,
        on_progress,
    ))
}

async fn run_async(
    cfg: SpeedTestConfig,
    source: SpeedTestSource,
    streams: u8,
    allow_upload_fallback: bool,
    cancel: CancellationToken,
    on_progress: &dyn Fn(SpeedTestProgress),
) -> Result<SpeedTestResult, SpeedTestError> {
    let client = new_client(&cfg)?;
    let started_at = jiff::Timestamp::now().to_string();
    let started = Instant::now();
    let base = source.base_url.trim_end_matches('/').to_owned();
    let server_label = if source.name.trim().is_empty() {
        server_label_from_base(&base)
    } else {
        source.name.clone()
    };

    let mut state = ProgressState::default();
    state.progress.server_label = server_label.clone();

    // Real DNS resolution timing + target IP lookup (runs off the UI thread).
    if !cancel.is_cancelled() {
        let base_dns = base.clone();
        let (ip, dns_ms) = tokio::task::spawn_blocking(move || resolve_target_ip_and_ms(&base_dns))
            .await
            .unwrap_or((None, None));
        state.progress.server_ip = ip;
        state.progress.dns_lookup_ms = dns_ms;
    }

    // ---- Phase 1: Latency / jitter / min / max / p95 / packet loss / TTFB ----
    let mut rtts: Vec<f64> = Vec::new();
    let mut sent: u64 = 0;
    let mut received: u64 = 0;

    for i in 0..cfg.ping_count {
        if cancel.is_cancelled() {
            state.cancelled = true;
            break;
        }
        sent += 1;
        let t0 = Instant::now();
        let url = source.ping_url(next_nonce());
        let req = client
            .get(&url)
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .send();

        let outcome = tokio::select! {
            _ = cancel.cancelled() => {
                state.cancelled = true;
                None
            }
            r = tokio::time::timeout(Duration::from_millis(cfg.request_timeout_ms), req) => Some(r),
        };

        match outcome {
            None => break,
            Some(Ok(Ok(resp))) if resp.status().is_success() => {
                let elapsed_ms = t0.elapsed().as_secs_f64() * 1_000.0;
                if state.progress.ttfb_ms.is_none() {
                    state.progress.ttfb_ms = Some(elapsed_ms);
                }
                if state.progress.protocol.is_none() {
                    state.progress.protocol = Some(format_http_version(resp.version()));
                }
                if state.progress.server_pop.is_none() {
                    state.progress.server_pop = extract_pop_from_headers(resp.headers());
                }
                if state.progress.server_ip.is_none() {
                    state.progress.server_ip = resp.remote_addr().map(|a| a.ip().to_string());
                }
                rtts.push(elapsed_ms);
                received += 1;
                drop(resp);
            }
            Some(Ok(Ok(resp))) => {
                drop(resp);
            }
            Some(Ok(Err(_))) | Some(Err(_)) => {
                if cancel.is_cancelled() {
                    state.cancelled = true;
                    break;
                }
            }
        }

        state.progress.phase = SpeedTestPhase::Ping;
        state.progress.ping_ms = mean_f64(&rtts);
        state.progress.ping_min_ms = rtts.iter().copied().reduce(f64::min);
        state.progress.ping_max_ms = rtts.iter().copied().reduce(f64::max);
        state.progress.ping_p95_ms = percentile_f64(&rtts, 0.95);
        state.progress.ping_sent = sent as u32;
        state.progress.ping_received = received as u32;
        state.progress.jitter_ms = jitter(&rtts);
        state.progress.packet_loss_pct = loss_percent(sent, received);
        state.progress.elapsed_ms = started.elapsed().as_millis() as u64;
        state.progress.bytes_transferred = 0;
        state.progress.current_bps = 0;
        state.progress.average_bps = 0;
        on_progress(state.progress.clone());

        if i + 1 < cfg.ping_count {
            tokio::select! {
                _ = cancel.cancelled() => {
                    state.cancelled = true;
                    break;
                }
                _ = tokio::time::sleep(Duration::from_millis(25)) => {}
            }
        }
    }

    if rtts.is_empty() && !state.cancelled {
        // Latency failure does not abort throughput phases (some firewalls block probe endpoints),
        // but keep `ping_ms = None` so UI reports unavailable honestly rather than 0 ms.
        state.progress.ping_ms = None;
    }

    // ---- Phase 2: Download (with concurrent loaded-latency / bufferbloat probe) ----
    let mut download_bps = 0u64;
    let mut download_peak_bps = 0u64;
    let mut download_bytes = 0u64;
    let mut download_elapsed_ms = 0u64;
    let mut loaded_rtts: Vec<f64> = Vec::new();
    if !state.cancelled {
        let probe_client = client.clone();
        let probe_source = source.clone();
        let probe_cancel = cancel.clone();
        let probe_handle = tokio::spawn(async move {
            let mut samples = Vec::new();
            for _ in 0..6 {
                tokio::select! {
                    _ = probe_cancel.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_millis(650)) => {}
                }
                let t0 = Instant::now();
                let u = probe_source.ping_url(next_nonce());
                let req = probe_client
                    .get(&u)
                    .header(reqwest::header::CACHE_CONTROL, "no-cache")
                    .header(reqwest::header::ACCEPT_ENCODING, "identity")
                    .send();
                if let Ok(Ok(resp)) = tokio::time::timeout(Duration::from_millis(2_500), req).await
                {
                    if resp.status().is_success() {
                        samples.push(t0.elapsed().as_secs_f64() * 1_000.0);
                    }
                }
            }
            samples
        });

        let phase_start = Instant::now();
        let total_bytes = Arc::new(AtomicU64::new(0));
        let error_count = Arc::new(AtomicU64::new(0));
        let http_error_status = Arc::new(AtomicU16::new(0));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<u64>();
        let mut set = tokio::task::JoinSet::new();
        let target_duration = Duration::from_millis(cfg.download_duration_ms);
        let byte_cap = cfg.download_byte_cap;
        let stream_count = streams.clamp(1, 8);

        for _ in 0..stream_count {
            let c = client.clone();
            let src = source.clone();
            let cancel_w = cancel.clone();
            let tx_w = tx.clone();
            let total_w = Arc::clone(&total_bytes);
            let err_w = Arc::clone(&error_count);
            let status_w = Arc::clone(&http_error_status);
            set.spawn(async move {
                while !cancel_w.is_cancelled() && total_w.load(Ordering::Relaxed) < byte_cap {
                    let url = src.download_url(25_000_000, next_nonce());
                    let req = c
                        .get(&url)
                        .header(reqwest::header::CACHE_CONTROL, "no-cache")
                        .header(reqwest::header::ACCEPT_ENCODING, "identity")
                        .send();
                    let sent = tokio::time::timeout(Duration::from_millis(12_000), req).await;
                    let Ok(Ok(resp)) = sent else {
                        err_w.fetch_add(1, Ordering::Relaxed);
                        tokio::time::sleep(Duration::from_millis(150)).await;
                        continue;
                    };
                    if !resp.status().is_success() {
                        status_w.store(resp.status().as_u16(), Ordering::Relaxed);
                        err_w.fetch_add(1, Ordering::Relaxed);
                        tokio::time::sleep(Duration::from_millis(150)).await;
                        continue;
                    }
                    let mut resp = resp;
                    loop {
                        let chunk = tokio::time::timeout(IDLE_CHUNK_TIMEOUT, resp.chunk()).await;
                        match chunk {
                            Ok(Ok(Some(bytes))) => {
                                let n = bytes.len() as u64;
                                total_w.fetch_add(n, Ordering::Relaxed);
                                if tx_w.send(n).is_err() {
                                    return;
                                }
                                if total_w.load(Ordering::Relaxed) >= byte_cap {
                                    return;
                                }
                            }
                            Ok(Ok(None)) => break,
                            Ok(Err(_)) | Err(_) => {
                                err_w.fetch_add(1, Ordering::Relaxed);
                                break;
                            }
                        }
                    }
                }
            });
        }
        drop(tx);

        let mut measured_bytes: u64 = 0;
        let mut after_bytes: u64 = 0;
        let mut after_start: Option<Instant> = None;
        let mut sr = SlidingRate::new(1_000);
        let mut last_emit = Instant::now() - PROGRESS_EMIT_INTERVAL * 2;
        let mut last_best: u64 = 0;
        state.progress.phase = SpeedTestPhase::Download;
        on_progress(state.progress.clone());

        loop {
            if cancel.is_cancelled() {
                state.cancelled = true;
                break;
            }
            let elapsed_now = phase_start.elapsed();
            if elapsed_now >= target_duration || total_bytes.load(Ordering::Relaxed) >= byte_cap {
                break;
            }
            if error_count.load(Ordering::Relaxed) >= (8 * stream_count as u64)
                && measured_bytes == 0
            {
                break;
            }
            tokio::select! {
                _ = cancel.cancelled() => {
                    state.cancelled = true;
                    break;
                }
                maybe_n = tokio::time::timeout(Duration::from_millis(60), rx.recv()) => {
                    if let Ok(Some(n)) = maybe_n {
                        let now = Instant::now();
                        measured_bytes = measured_bytes.saturating_add(n);
                        if after_start.is_none() && phase_start.elapsed() >= Duration::from_millis(cfg.warmup_ms) {
                            after_start = Some(now);
                        }
                        if after_start.is_some() {
                            after_bytes = after_bytes.saturating_add(n);
                        }
                        let cur = sr.push(now, measured_bytes);
                        last_best = last_best.max(cur);
                    }
                }
            }
            if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
                last_emit = Instant::now();
                let cur = sr.push(Instant::now(), measured_bytes);
                last_best = last_best.max(cur);
                let avg = steady_state_bps(
                    measured_bytes,
                    phase_start.elapsed(),
                    after_bytes,
                    after_start.map(|s| s.elapsed()).unwrap_or(Duration::ZERO),
                );
                state.progress.bytes_transferred = measured_bytes;
                state.progress.current_bps = cur;
                state.progress.average_bps = avg;
                state.progress.best_bps = last_best;
                state.progress.elapsed_ms = started.elapsed().as_millis() as u64;
                push_capped_sample(&mut state.progress.download_samples, cur);
                on_progress(state.progress.clone());
            }
        }
        set.abort_all();
        while set.join_next().await.is_some() {}

        download_elapsed_ms = phase_start.elapsed().as_millis() as u64;
        download_bytes = measured_bytes;
        download_bps = steady_state_bps(
            measured_bytes,
            phase_start.elapsed(),
            after_bytes,
            after_start.map(|s| s.elapsed()).unwrap_or(Duration::ZERO),
        );
        download_peak_bps = last_best.max(download_bps);
        state.best_download_bps = download_peak_bps;
        let http_status = http_error_status.load(Ordering::Relaxed);
        if measured_bytes == 0 && http_status != 0 {
            return Err(SpeedTestError::Unreachable(format!(
                "server rejected request with HTTP {http_status} from {server_label}"
            )));
        }
        probe_handle.abort();
        if let Ok(samples) = probe_handle.await {
            loaded_rtts = samples;
        }
        state.progress.download_loaded_ping_ms = mean_f64(&loaded_rtts);
        state.progress.loaded_ping_ms = state.progress.download_loaded_ping_ms;
    }

    // ---- Phase 3: Upload (with concurrent loaded-latency probe) ----
    let mut upload_bps = 0u64;
    let mut upload_peak_bps = 0u64;
    let mut upload_bytes = 0u64;
    let mut upload_elapsed_ms = 0u64;
    let mut ul_loaded_rtts: Vec<f64> = Vec::new();
    if !state.cancelled {
        if let Some((up_url, _used_fallback)) = source.effective_upload_url(allow_upload_fallback) {
            let probe_client = client.clone();
            let probe_source = source.clone();
            let probe_cancel = cancel.clone();
            let ul_probe_handle = tokio::spawn(async move {
                let mut samples = Vec::new();
                for _ in 0..6 {
                    tokio::select! {
                        _ = probe_cancel.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_millis(650)) => {}
                    }
                    let t0 = Instant::now();
                    let u = probe_source.ping_url(next_nonce());
                    let req = probe_client
                        .get(&u)
                        .header(reqwest::header::CACHE_CONTROL, "no-cache")
                        .header(reqwest::header::ACCEPT_ENCODING, "identity")
                        .send();
                    if let Ok(Ok(resp)) =
                        tokio::time::timeout(Duration::from_millis(2_500), req).await
                    {
                        if resp.status().is_success() {
                            samples.push(t0.elapsed().as_secs_f64() * 1_000.0);
                        }
                    }
                }
                samples
            });

            let phase_start = Instant::now();
            let mut total_bytes: u64 = 0;
            let mut after_bytes: u64 = 0;
            let mut after_start: Option<Instant> = None;
            let mut consecutive_errors: u32 = 0;
            let payload = vec![0x4Eu8; cfg.upload_chunk_bytes];
            let mut last_emit = Instant::now() - PROGRESS_EMIT_INTERVAL * 2;
            let mut best_cur: u64 = 0;
            let mut last_cur: u64 = 0;

            state.progress.phase = SpeedTestPhase::Upload;
            state.progress.current_bps = 0;
            state.progress.average_bps = 0;
            state.progress.best_bps = 0;
            state.progress.bytes_transferred = 0;
            on_progress(state.progress.clone());

            'upload_outer: while phase_start.elapsed()
                < Duration::from_millis(cfg.upload_duration_ms)
                && total_bytes < cfg.upload_byte_cap
            {
                if cancel.is_cancelled() {
                    state.cancelled = true;
                    break 'upload_outer;
                }

                let remaining = cfg.upload_byte_cap.saturating_sub(total_bytes);
                let chunk_len = remaining.min(payload.len() as u64) as usize;
                if chunk_len == 0 {
                    break 'upload_outer;
                }
                let body = if chunk_len == payload.len() {
                    payload.clone()
                } else {
                    payload[..chunk_len].to_vec()
                };

                let req = client
                    .post(&up_url)
                    .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                    .header(reqwest::header::ACCEPT_ENCODING, "identity")
                    .header(reqwest::header::CACHE_CONTROL, "no-cache")
                    .body(body)
                    .send();

                let result = tokio::select! {
                    _ = cancel.cancelled() => {
                        state.cancelled = true;
                        break 'upload_outer;
                    }
                    r = tokio::time::timeout(Duration::from_millis(cfg.request_timeout_ms), async {
                        let mut resp = req.await.map_err(|e| e.to_string())?;
                        if !resp.status().is_success() {
                            return Err(format!("HTTP {}", resp.status().as_u16()));
                        }
                        loop {
                            match tokio::time::timeout(IDLE_CHUNK_TIMEOUT, resp.chunk()).await {
                                Ok(Ok(Some(_))) => continue,
                                Ok(Ok(None)) => break,
                                Ok(Err(e)) => return Err(e.to_string()),
                                Err(_) => break,
                            }
                        }
                        Ok::<(), String>(())
                    }) => r,
                };

                match result {
                    Ok(Ok(())) => {
                        consecutive_errors = 0;
                        total_bytes = total_bytes.saturating_add(chunk_len as u64);
                        if after_start.is_none()
                            && phase_start.elapsed() >= Duration::from_millis(cfg.warmup_ms)
                        {
                            after_start = Some(Instant::now());
                        }
                        if after_start.is_some() {
                            after_bytes = after_bytes.saturating_add(chunk_len as u64);
                        }

                        let now = Instant::now();
                        let dt = phase_start.elapsed();
                        // Approximate recent throughput using cumulative/elapsed for short loop bursts and
                        // steady-state for display smoothing.
                        let cur = if !dt.is_zero() {
                            (u128::from(total_bytes).saturating_mul(1_000_000_000)
                                / dt.as_nanos().max(1)) as u64
                        } else {
                            0
                        };
                        last_cur = cur;
                        best_cur = best_cur.max(cur);

                        if now.duration_since(last_emit) >= PROGRESS_EMIT_INTERVAL {
                            last_emit = now;
                            let avg = steady_state_bps(
                                total_bytes,
                                phase_start.elapsed(),
                                after_bytes,
                                after_start.map(|s| s.elapsed()).unwrap_or(Duration::ZERO),
                            );
                            state.progress.bytes_transferred = total_bytes;
                            state.progress.current_bps = cur;
                            state.progress.average_bps = avg;
                            state.progress.best_bps = best_cur;
                            state.progress.elapsed_ms = started.elapsed().as_millis() as u64;
                            push_capped_sample(&mut state.progress.upload_samples, cur);
                            on_progress(state.progress.clone());
                        }

                        if total_bytes >= cfg.upload_byte_cap {
                            break 'upload_outer;
                        }
                    }
                    Ok(Err(http_err)) if http_err.starts_with("HTTP ") => {
                        return Err(SpeedTestError::Unreachable(format!(
                            "server rejected upload with {http_err} from {server_label}"
                        )));
                    }
                    Ok(Err(_)) | Err(_) => {
                        consecutive_errors += 1;
                        if consecutive_errors >= 4 && total_bytes == 0 {
                            return Err(SpeedTestError::Unreachable(format!(
                                "upload failed from {server_label}"
                            )));
                        }
                        tokio::select! {
                            _ = cancel.cancelled() => {
                                state.cancelled = true;
                                break 'upload_outer;
                            }
                            _ = tokio::time::sleep(Duration::from_millis(100)) => {}
                        }
                    }
                }
            }

            upload_elapsed_ms = phase_start.elapsed().as_millis() as u64;
            upload_bytes = total_bytes;
            upload_bps = steady_state_bps(
                total_bytes,
                phase_start.elapsed(),
                after_bytes,
                after_start.map(|s| s.elapsed()).unwrap_or(Duration::ZERO),
            );
            upload_peak_bps = best_cur.max(upload_bps);
            ul_probe_handle.abort();
            if let Ok(samples) = ul_probe_handle.await {
                ul_loaded_rtts = samples;
            }
            state.progress.upload_loaded_ping_ms = mean_f64(&ul_loaded_rtts);
            let _ = last_cur;
        } else {
            // Download-only mirror without fallback enabled: skip upload honestly.
            state.progress.upload_loaded_ping_ms = None;
            state.progress.phase = SpeedTestPhase::Upload;
            on_progress(state.progress.clone());
        }
    }

    state.progress.phase = if state.cancelled {
        SpeedTestPhase::Cancelled
    } else {
        SpeedTestPhase::Done
    };
    state.progress.current_bps = 0;
    state.progress.average_bps = if state.cancelled {
        0
    } else {
        download_bps.max(upload_bps)
    };
    state.progress.elapsed_ms = started.elapsed().as_millis() as u64;
    on_progress(state.progress.clone());

    let worst_loaded = match (
        state.progress.download_loaded_ping_ms,
        state.progress.upload_loaded_ping_ms,
    ) {
        (Some(d), Some(u)) => Some(d.max(u)),
        (Some(d), None) => Some(d),
        (None, Some(u)) => Some(u),
        (None, None) => None,
    };

    Ok(SpeedTestResult {
        started_at,
        duration_ms: started.elapsed().as_millis() as u64,
        download_bps,
        download_peak_bps,
        download_bytes,
        download_duration_ms: download_elapsed_ms,
        upload_bps,
        upload_peak_bps,
        upload_bytes,
        upload_duration_ms: upload_elapsed_ms,
        ping_ms: state.progress.ping_ms,
        ping_min_ms: state.progress.ping_min_ms,
        ping_max_ms: state.progress.ping_max_ms,
        ping_p95_ms: state.progress.ping_p95_ms,
        ping_sent: state.progress.ping_sent,
        ping_received: state.progress.ping_received,
        loaded_ping_ms: worst_loaded,
        download_loaded_ping_ms: state.progress.download_loaded_ping_ms,
        upload_loaded_ping_ms: state.progress.upload_loaded_ping_ms,
        jitter_ms: state.progress.jitter_ms,
        packet_loss_pct: state.progress.packet_loss_pct,
        dns_lookup_ms: state.progress.dns_lookup_ms,
        ttfb_ms: state.progress.ttfb_ms,
        server_label,
        server_ip: state.progress.server_ip.clone(),
        server_pop: state.progress.server_pop.clone(),
        protocol: state.progress.protocol.clone(),
        download_samples: state.progress.download_samples.clone(),
        upload_samples: state.progress.upload_samples.clone(),
        cancelled: state.cancelled,
    })
}

/// Probes built-in speed test sources concurrently and returns them sorted by measured latency.
/// Unreachable sources are sorted last (`None` latency). Never call on the UI thread.
pub fn rank_speedtest_sources(timeout_ms: u64) -> Vec<(SpeedTestSource, Option<f64>)> {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => {
            return builtin_speedtest_sources()
                .into_iter()
                .map(|s| (s, None))
                .collect()
        }
    };
    rt.block_on(async {
        let client = match reqwest::Client::builder()
            .connect_timeout(Duration::from_millis(timeout_ms.min(4_000)))
            .use_platform_tls()
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()
        {
            Ok(c) => c,
            Err(_) => {
                return builtin_speedtest_sources()
                    .into_iter()
                    .map(|s| (s, None))
                    .collect()
            }
        };
        let mut set = tokio::task::JoinSet::new();
        for src in builtin_speedtest_sources() {
            if !src.auto_eligible {
                continue;
            }
            let c = client.clone();
            set.spawn(async move {
                let t0 = Instant::now();
                let url = src.ping_url(next_nonce());
                let res = tokio::time::timeout(
                    Duration::from_millis(timeout_ms.clamp(500, 5_000)),
                    c.get(&url)
                        .header(reqwest::header::CACHE_CONTROL, "no-cache")
                        .send(),
                )
                .await;
                let ms = match res {
                    Ok(Ok(resp)) if resp.status().is_success() => {
                        t0.elapsed().as_secs_f64() * 1_000.0
                    }
                    _ => f64::INFINITY,
                };
                (src, ms)
            });
        }
        let mut ranked: Vec<(SpeedTestSource, Option<f64>)> = Vec::new();
        while let Some(Ok((src, ms))) = set.join_next().await {
            ranked.push((src, if ms.is_finite() { Some(ms) } else { None }));
        }
        ranked.sort_by(|a, b| {
            let la = a.1.unwrap_or(f64::INFINITY);
            let lb = b.1.unwrap_or(f64::INFINITY);
            la.partial_cmp(&lb).unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked
    })
}

/// Picks the fastest reachable auto-eligible source (falls back to Cloudflare if probes all fail).
pub fn pick_auto_speedtest_source(timeout_ms: u64) -> SpeedTestSource {
    let ranked = rank_speedtest_sources(timeout_ms);
    for (src, ms) in ranked {
        if ms.is_some() {
            return src;
        }
    }
    speed_network_watch_core::speedtest_servers::auto_speedtest_source()
}

#[derive(Default)]
struct ProgressState {
    progress: SpeedTestProgress,
    cancelled: bool,
    best_download_bps: u64,
}

fn mean_f64(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;

    struct LoopbackServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl LoopbackServer {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
            let addr = listener.local_addr().unwrap();
            listener.set_nonblocking(true).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_t = stop.clone();
            let handle = thread::spawn(move || {
                while !stop_t.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => handle_conn(stream),
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(3));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                base_url: format!("http://{addr}"),
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for LoopbackServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn handle_conn(mut stream: TcpStream) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let mut buf = Vec::with_capacity(2048);
        let mut chunk = [0u8; 2048];
        let header_end = loop {
            if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
                break pos + 4;
            }
            if buf.len() > 32 * 1024 {
                return;
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        };

        let header_text = String::from_utf8_lossy(&buf[..header_end]).into_owned();
        let first_line = header_text.lines().next().unwrap_or("");
        let content_length = header_text
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.trim().parse::<usize>().ok())
            .unwrap_or(0);

        if first_line.starts_with("POST") {
            let mut already = buf.len() - header_end;
            while already < content_length {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => already += n,
                }
            }
            let body = b"OK";
            let _ = write_all_resp(&mut stream, body.len(), b"OK");
        } else {
            let bytes_param = first_line
                .split_whitespace()
                .next()
                .and_then(|path| path.split('?').nth(1))
                .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("bytes=")))
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1024)
                .min(4 * 1024 * 1024);
            let zeros = vec![0u8; bytes_param];
            let _ = write_all_resp(&mut stream, bytes_param, &zeros);
        }
    }

    fn write_all_resp(
        stream: &mut TcpStream,
        content_len: usize,
        body: &[u8],
    ) -> std::io::Result<()> {
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {content_len}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(hdr.as_bytes())?;
        stream.write_all(body)?;
        stream.flush()
    }

    fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack.windows(needle.len()).position(|w| w == needle)
    }

    fn tiny_config() -> SpeedTestConfig {
        SpeedTestConfig {
            download_duration_ms: 3_000,
            upload_duration_ms: 3_000,
            download_byte_cap: 256 * 1024,
            upload_byte_cap: 192 * 1024,
            upload_chunk_bytes: 64 * 1024,
            ping_count: 3,
            request_timeout_ms: 3_000,
            warmup_ms: 100,
        }
    }

    #[test]
    fn full_speed_test_runs_offline_against_loopback() {
        let server = LoopbackServer::start();
        let cancel = CancellationToken::new();
        let progress_count = std::cell::Cell::new(0usize);
        let res = run_speed_test(tiny_config(), Some(server.base_url.clone()), cancel, &|p| {
            progress_count.set(progress_count.get() + 1);
            assert!(matches!(
                p.phase,
                SpeedTestPhase::Ping
                    | SpeedTestPhase::Download
                    | SpeedTestPhase::Upload
                    | SpeedTestPhase::Done
            ));
        })
        .expect("loopback speed test succeeds");

        assert!(!res.cancelled, "{res:?}");
        assert_eq!(
            res.server_label,
            server.base_url.trim_start_matches("http://")
        );
        assert!(
            res.download_bps > 0,
            "download throughput measured: {res:?}"
        );
        assert!(res.upload_bps > 0, "upload throughput measured: {res:?}");
        assert!(res.download_bytes > 0 && res.upload_bytes > 0);
        assert!(res.download_peak_bps >= res.download_bps);
        assert!(res.upload_peak_bps >= res.upload_bps);
        assert!(res.ping_ms.is_some(), "HTTP ping measured");
        assert!(
            res.ping_min_ms.is_some() && res.ping_max_ms.is_some() && res.ping_p95_ms.is_some()
        );
        assert_eq!(res.ping_sent, 3);
        assert_eq!(res.ping_received, 3);
        assert_eq!(res.packet_loss_pct, Some(0.0));
        assert!(res.server_ip.is_some());
        assert!(res.dns_lookup_ms.is_some());
        assert!(res.ttfb_ms.is_some());
        assert_eq!(res.protocol.as_deref(), Some("HTTP/1.1"));
        assert!(progress_count.get() >= 3, "emits phase transitions");
        assert!(res.duration_ms < 5_000);
    }

    #[test]
    fn pre_cancelled_token_finishes_immediately_as_cancelled() {
        let server = LoopbackServer::start();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let phases = std::cell::RefCell::new(Vec::new());
        let t0 = Instant::now();
        let res = run_speed_test(tiny_config(), Some(server.base_url.clone()), cancel, &|p| {
            phases.borrow_mut().push(p.phase)
        })
        .unwrap();
        assert!(res.cancelled);
        assert!(t0.elapsed() < Duration::from_millis(2_000));
        assert!(phases.borrow().contains(&SpeedTestPhase::Cancelled));
    }

    #[test]
    fn rejects_urls_with_credentials() {
        let cancel = CancellationToken::new();
        let err = run_speed_test(
            tiny_config(),
            Some("https://user:pass@example.com".to_owned()),
            cancel,
            &|_| {},
        )
        .unwrap_err();
        assert!(matches!(err, SpeedTestError::InvalidBaseUrl(_)));
    }
}
