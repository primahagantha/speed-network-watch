//! Multi-source speed test catalog and protocol-aware endpoint URL builders.
//!
//! Pure URL/domain logic only — all HTTP sockets live in `services::speedtest`.
//! Three transport conventions are supported:
//! - `Cloudflare`: `/__down?bytes=N` and `POST /__up` (Cloudflare + self-hosted clones).
//! - `LibreSpeed`: `garbage.php?ckSize=M` and `empty.php` (LibreSpeed HTTP backend).
//! - `FileDownload`: direct large-file URLs (CDN/hoster mirrors); upload uses an optional
//!   Cloudflare `__up` fallback (clearly disclosed) or is skipped honestly.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SpeedTestProtocol {
    #[default]
    Cloudflare,
    LibreSpeed,
    FileDownload,
}

impl SpeedTestProtocol {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cloudflare => "Cloudflare HTTP",
            Self::LibreSpeed => "LibreSpeed",
            Self::FileDownload => "Direct File",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedTestSource {
    pub id: String,
    pub name: String,
    pub operator: String,
    pub region: String,
    pub base_url: String,
    pub protocol: SpeedTestProtocol,
    /// Path appended to `base_url`, or an absolute `http(s)://` URL for `FileDownload`.
    pub download_path: String,
    /// Path used for lightweight latency probes (`1` byte on Cloudflare).
    pub ping_path: String,
    /// Native upload endpoint, `None` for download-only mirrors.
    pub upload_path: Option<String>,
    pub default_streams: u8,
    pub auto_eligible: bool,
    pub builtin: bool,
}

impl SpeedTestSource {
    pub fn is_auto(&self) -> bool {
        self.id == "auto"
    }

    pub fn supports_upload(&self) -> bool {
        self.upload_path.is_some()
    }

    /// Builds a cache-busted download URL for a target block size in bytes.
    pub fn download_url(&self, bytes: u64, nonce: u64) -> String {
        let base = join_base_path(&self.base_url, &self.download_path);
        match self.protocol {
            SpeedTestProtocol::Cloudflare => {
                format!("{base}{}bytes={bytes}&nc={nonce}", query_sep(&base))
            }
            SpeedTestProtocol::LibreSpeed => {
                let mb = ((bytes as f64 / 1_048_576.0).round() as u64).clamp(1, 256);
                format!("{base}{}ckSize={mb}&nc={nonce}", query_sep(&base))
            }
            SpeedTestProtocol::FileDownload => {
                format!("{base}{}nc={nonce}", query_sep(&base))
            }
        }
    }

    pub fn ping_url(&self, nonce: u64) -> String {
        let base = join_base_path(&self.base_url, &self.ping_path);
        match self.protocol {
            SpeedTestProtocol::Cloudflare => format!("{base}?bytes=1&nc={nonce}"),
            SpeedTestProtocol::LibreSpeed => format!("{base}{}nc={nonce}", query_sep(&base)),
            SpeedTestProtocol::FileDownload => {
                format!("{base}{}nc={nonce}", query_sep(&base))
            }
        }
    }

    pub fn native_upload_url(&self) -> Option<String> {
        self.upload_path
            .as_deref()
            .map(|p| join_base_path(&self.base_url, p))
    }

    /// Upload URL plus a human-readable note when Cloudflare fallback is used.
    pub fn effective_upload_url(&self, allow_cloudflare_fallback: bool) -> Option<(String, bool)> {
        if let Some(native) = self.native_upload_url() {
            return Some((native, false));
        }
        if allow_cloudflare_fallback {
            Some(("https://speed.cloudflare.com/__up".to_owned(), true))
        } else {
            None
        }
    }
}

fn query_sep(url: &str) -> char {
    if url.contains('?') {
        '&'
    } else {
        '?'
    }
}

pub fn join_base_path(base: &str, path: &str) -> String {
    let p = path.trim();
    if p.starts_with("https://") || p.starts_with("http://") {
        return p.to_owned();
    }
    let b = base.trim().trim_end_matches('/');
    if p.starts_with('/') {
        format!("{b}{p}")
    } else {
        format!("{b}/{p}")
    }
}

pub fn is_valid_http_url(raw: &str) -> bool {
    let t = raw.trim();
    (t.starts_with("https://") || t.starts_with("http://"))
        && t.len() >= 10
        && t.len() <= 500
        && !t.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Validates a user-supplied custom speed test URL and wraps it as a `SpeedTestSource`.
/// Bare domains like `speed.example.com` are auto-prefixed with `https://`.
pub fn custom_speedtest_source(
    raw: &str,
    protocol: SpeedTestProtocol,
) -> Result<SpeedTestSource, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("custom speed test URL is empty".to_owned());
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        if let Some((_, port)) = trimmed.split('/').next().unwrap_or("").split_once(':') {
            if !port.is_empty() && !port.chars().all(|c| c.is_ascii_digit()) {
                return Err(
                    "unsupported URL scheme for speed test source (use http:// or https://)"
                        .to_owned(),
                );
            }
        } else if trimmed.contains(':') {
            return Err("unsupported URL scheme for speed test source".to_owned());
        }
    }
    let normalized = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    if !is_valid_http_url(&normalized) {
        return Err("invalid HTTP(S) URL for speed test source".to_owned());
    }
    let is_direct_file = !normalized.ends_with('/') && {
        let last = normalized.rsplit('/').next().unwrap_or("");
        last.contains('.')
    };
    let eff_proto = if protocol == SpeedTestProtocol::FileDownload || is_direct_file {
        if is_direct_file && protocol != SpeedTestProtocol::LibreSpeed {
            SpeedTestProtocol::FileDownload
        } else {
            protocol
        }
    } else {
        protocol
    };

    let src = match eff_proto {
        SpeedTestProtocol::Cloudflare => SpeedTestSource {
            id: "custom".to_owned(),
            name: format!("Custom · {}", host_label(&normalized)),
            operator: "Custom URL".to_owned(),
            region: "User-defined".to_owned(),
            base_url: normalized.trim_end_matches('/').to_owned(),
            protocol: SpeedTestProtocol::Cloudflare,
            download_path: "/__down".to_owned(),
            ping_path: "/__down".to_owned(),
            upload_path: Some("/__up".to_owned()),
            default_streams: 4,
            auto_eligible: false,
            builtin: false,
        },
        SpeedTestProtocol::LibreSpeed => {
            let scheme_end = normalized.find("://").map(|i| i + 3).unwrap_or(0);
            let after_scheme = &normalized[scheme_end..];
            let slash_idx = after_scheme.find('/').map(|i| scheme_end + i);
            let (host_root, subpath) = match slash_idx {
                Some(idx) => (&normalized[..idx], &normalized[idx..]),
                None => (normalized.as_str(), ""),
            };
            let host_root = host_root.trim_end_matches('/').to_owned();
            let backend_prefix =
                if subpath.starts_with("/backend") || subpath.is_empty() || subpath == "/" {
                    "/backend"
                } else {
                    ""
                };
            let bp = format!("{backend_prefix}/garbage.php");
            let gp = format!("{backend_prefix}/empty.php");
            SpeedTestSource {
                id: "custom".to_owned(),
                name: format!("LibreSpeed · {}", host_label(&host_root)),
                operator: "Custom LibreSpeed".to_owned(),
                region: "User-defined".to_owned(),
                base_url: host_root,
                protocol: SpeedTestProtocol::LibreSpeed,
                download_path: bp,
                ping_path: gp.clone(),
                upload_path: Some(gp),
                default_streams: 2,
                auto_eligible: false,
                builtin: false,
            }
        }
        SpeedTestProtocol::FileDownload => SpeedTestSource {
            id: "custom".to_owned(),
            name: format!("Direct File · {}", host_label(&normalized)),
            operator: "Custom File".to_owned(),
            region: "User-defined".to_owned(),
            base_url: normalized.clone(),
            protocol: SpeedTestProtocol::FileDownload,
            download_path: String::new(),
            ping_path: String::new(),
            upload_path: None,
            default_streams: 4,
            auto_eligible: false,
            builtin: false,
        },
    };
    Ok(src)
}

fn host_label(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("custom")
        .to_owned()
}

pub fn auto_speedtest_source() -> SpeedTestSource {
    SpeedTestSource {
        id: "auto".to_owned(),
        name: "Auto (Lowest Latency)".to_owned(),
        operator: "Multi-provider probe".to_owned(),
        region: "Nearest".to_owned(),
        base_url: String::new(),
        protocol: SpeedTestProtocol::Cloudflare,
        download_path: String::new(),
        ping_path: String::new(),
        upload_path: None,
        default_streams: 4,
        auto_eligible: true,
        builtin: true,
    }
}

fn cloudflare_source(
    id: &str,
    name: &str,
    region: &str,
    base: &str,
    auto_eligible: bool,
) -> SpeedTestSource {
    SpeedTestSource {
        id: id.to_owned(),
        name: name.to_owned(),
        operator: "Cloudflare".to_owned(),
        region: region.to_owned(),
        base_url: base.to_owned(),
        protocol: SpeedTestProtocol::Cloudflare,
        download_path: "/__down".to_owned(),
        ping_path: "/__down".to_owned(),
        upload_path: Some("/__up".to_owned()),
        default_streams: 4,
        auto_eligible,
        builtin: true,
    }
}

fn file_source(
    id: &str,
    name: &str,
    operator: &str,
    region: &str,
    base: &str,
    path: &str,
    default_streams: u8,
) -> SpeedTestSource {
    SpeedTestSource {
        id: id.to_owned(),
        name: name.to_owned(),
        operator: operator.to_owned(),
        region: region.to_owned(),
        base_url: base.to_owned(),
        protocol: SpeedTestProtocol::FileDownload,
        download_path: path.to_owned(),
        ping_path: path.to_owned(),
        upload_path: None,
        default_streams,
        auto_eligible: true,
        builtin: true,
    }
}

/// Curated built-in speed test sources. Position 0 is `auto`.
pub fn builtin_speedtest_sources() -> Vec<SpeedTestSource> {
    vec![
        auto_speedtest_source(),
        cloudflare_source(
            "cloudflare",
            "Cloudflare Global",
            "Global Anycast",
            "https://speed.cloudflare.com",
            true,
        ),
        file_source(
            "digitalocean-sgp1",
            "DigitalOcean Singapore",
            "DigitalOcean",
            "Singapore (APAC)",
            "https://speedtest-sgp1.digitalocean.com",
            "/100mb.test",
            4,
        ),
        file_source(
            "linode-sg",
            "Linode / Akamai Singapore",
            "Akamai (Linode)",
            "Singapore (APAC)",
            "https://speedtest-singapore.linode.com",
            "/100MB-singapore.bin",
            4,
        ),
        file_source(
            "linode-tokyo",
            "Linode / Akamai Tokyo",
            "Akamai (Linode)",
            "Tokyo, JP",
            "https://speedtest-tokyo2.linode.com",
            "/100MB-tokyo2.bin",
            4,
        ),
        file_source(
            "digitalocean-blr1",
            "DigitalOcean Bangalore",
            "DigitalOcean",
            "India (APAC)",
            "https://speedtest-blr1.digitalocean.com",
            "/100mb.test",
            4,
        ),
        file_source(
            "cachefly",
            "CacheFly Global CDN",
            "CacheFly",
            "Global CDN",
            "https://cachefly.cachefly.net",
            "/100mb.test",
            4,
        ),
        file_source(
            "hetzner-fsn",
            "Hetzner Falkenstein",
            "Hetzner",
            "Germany (EU)",
            "https://fsn1-speed.hetzner.com",
            "/100MB.bin",
            4,
        ),
        file_source(
            "hetzner-nbg",
            "Hetzner Nuremberg",
            "Hetzner",
            "Germany (EU)",
            "https://nbg1-speed.hetzner.com",
            "/100MB.bin",
            4,
        ),
        file_source(
            "hetzner-hel",
            "Hetzner Helsinki",
            "Hetzner",
            "Finland (EU)",
            "https://hel1-speed.hetzner.com",
            "/100MB.bin",
            4,
        ),
        file_source(
            "hetzner-ash",
            "Hetzner Ashburn",
            "Hetzner",
            "US East",
            "https://ash-speed.hetzner.com",
            "/100MB.bin",
            4,
        ),
        file_source(
            "hetzner-hil",
            "Hetzner Hillsboro",
            "Hetzner",
            "US West",
            "https://hil-speed.hetzner.com",
            "/100MB.bin",
            4,
        ),
        file_source(
            "linode-frankfurt",
            "Linode / Akamai Frankfurt",
            "Akamai (Linode)",
            "Germany (EU)",
            "https://speedtest-frankfurt.linode.com",
            "/100MB-frankfurt.bin",
            4,
        ),
        file_source(
            "linode-london",
            "Linode / Akamai London",
            "Akamai (Linode)",
            "UK (EU)",
            "https://speedtest-london.linode.com",
            "/100MB-london.bin",
            4,
        ),
        file_source(
            "linode-newark",
            "Linode / Akamai Newark",
            "Akamai (Linode)",
            "US East",
            "https://speedtest-newark.linode.com",
            "/100MB-newark.bin",
            4,
        ),
        file_source(
            "ovh-roubaix",
            "OVHcloud Proof",
            "OVHcloud",
            "Roubaix (FR / EU)",
            "https://proof.ovh.net",
            "/files/100Mb.dat",
            4,
        ),
        file_source(
            "tele2-stockholm",
            "Tele2 Stockholm",
            "Tele2",
            "Sweden (EU)",
            "https://speedtest.tele2.net",
            "/100MB.zip",
            2,
        ),
        file_source(
            "digitalocean-nyc",
            "DigitalOcean New York",
            "DigitalOcean",
            "US East",
            "https://speedtest-nyc3.digitalocean.com",
            "/100mb.test",
            4,
        ),
        file_source(
            "digitalocean-fra",
            "DigitalOcean Frankfurt",
            "DigitalOcean",
            "Germany (EU)",
            "https://speedtest-fra1.digitalocean.com",
            "/100mb.test",
            4,
        ),
        cloudflare_source(
            "cloudflare-edge-alt",
            "Cloudflare Global Edge (Alt)",
            "Global Anycast",
            "https://speed.cloudflare.com",
            false,
        ),
    ]
}

/// Looks up a built-in source by id (excluding placeholder hint rows from runtime use).
pub fn find_builtin_source(id: &str) -> Option<SpeedTestSource> {
    let trimmed = id.trim();
    if trimmed == "__never__" {
        return None;
    }
    builtin_speedtest_sources()
        .into_iter()
        .find(|s| s.id == trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_ids_unique_and_urls_build_correctly() {
        let list = builtin_speedtest_sources();
        assert!(list.len() >= 18);
        let mut ids: Vec<&str> = list.iter().map(|s| s.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), list.len());
        for s in &list {
            if !s.is_auto() {
                assert!(is_valid_http_url(&s.download_url(4_000_000, 123)));
                assert!(is_valid_http_url(&s.ping_url(124)));
            }
        }
        let cf = find_builtin_source("cloudflare").unwrap();
        assert_eq!(
            cf.download_url(2_000_000, 42),
            "https://speed.cloudflare.com/__down?bytes=2000000&nc=42"
        );
        assert!(cf.native_upload_url().is_some());
        let do_sgp = find_builtin_source("digitalocean-sgp1").unwrap();
        assert!(do_sgp.download_url(1, 7).contains("100mb.test?nc=7"));
        assert!(do_sgp.effective_upload_url(true).unwrap().1);
        assert!(do_sgp.effective_upload_url(false).is_none());
    }

    #[test]
    fn custom_url_supports_librespeed_and_direct_file() {
        let ls = custom_speedtest_source("https://ls.example.org", SpeedTestProtocol::LibreSpeed)
            .unwrap();
        assert!(ls
            .download_url(2 * 1_048_576, 9)
            .contains("/backend/garbage.php?ckSize=2&nc=9"));
        let ls2 = custom_speedtest_source(
            "https://ls.example.org/backend/garbage.php",
            SpeedTestProtocol::LibreSpeed,
        )
        .unwrap();
        assert_eq!(ls2.download_path, "/backend/garbage.php");
        let df = custom_speedtest_source(
            "mirror.example.net/files/100MB.bin",
            SpeedTestProtocol::FileDownload,
        )
        .unwrap();
        assert_eq!(df.protocol, SpeedTestProtocol::FileDownload);
        assert!(df.base_url.starts_with("https://"));
        assert!(
            custom_speedtest_source("javascript:alert(1)", SpeedTestProtocol::Cloudflare).is_err()
        );
    }
}
