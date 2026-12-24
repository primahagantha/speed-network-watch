//! Single boundary for environment-variable overrides and data directory resolution.
//!
//! Rule: `std::env::var` for application configuration is called ONLY here. Tests pass a
//! lookup closure (`BTreeMap`) instead of calling `std::env::set_var` (which is `unsafe` in Rust 2024).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigOverrides {
    pub config_dir: Option<PathBuf>,
    pub speedtest_base_url: Option<String>,
    pub artifact_dir: Option<PathBuf>,
}

impl ConfigOverrides {
    pub fn from_lookup<F>(get: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let config_dir = get("SPEED_NETWORK_WATCH_CONFIG_DIR")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        let speedtest_base_url = get("SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL")
            .map(|s| s.trim().to_owned())
            .filter(|s| is_valid_http_base_url(s));

        let artifact_dir = get("SPEED_NETWORK_WATCH_ARTIFACT_DIR")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        Self {
            config_dir,
            speedtest_base_url,
            artifact_dir,
        }
    }

    pub fn from_process_env() -> Self {
        Self::from_lookup(|k| std::env::var(k).ok())
    }
}

/// Minimal structural check for `http://host[:port][/path]` URLs. Rejects embedded credentials
/// (`user:pass@host`) so URLs never carry secrets into logs. Full URL parsing lands with the HTTP client.
pub fn is_valid_http_base_url(raw: &str) -> bool {
    if raw.chars().any(char::is_whitespace) {
        return false;
    }
    let rest = if let Some(r) = raw.strip_prefix("http://") {
        r
    } else if let Some(r) = raw.strip_prefix("https://") {
        r
    } else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    !authority.is_empty() && !authority.contains('@') && !authority.starts_with(':')
}

/// Resolves the settings directory:
/// 1. `SPEED_NETWORK_WATCH_CONFIG_DIR` / CLI override
/// 2. Portable mode: directory `speed-network-watch-data/` next to the executable if a `speed-network-watch.portable` marker exists
/// 3. `%APPDATA%\SpeedNetworkWatch` on Windows (`$XDG_CONFIG_HOME/speed-network-watch` or `$HOME/.config/speed-network-watch` elsewhere).
pub fn resolve_config_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    if let Some(dir) = ConfigOverrides::from_process_env().config_dir {
        return dir;
    }
    portable_or_user_dir()
}

fn portable_or_user_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if exe_dir.join("speed-network-watch.portable").exists() {
                return exe_dir.join("speed-network-watch-data");
            }
        }
    }

    dirs::config_dir()
        .map(|dir| dir.join("SpeedNetworkWatch"))
        .unwrap_or_else(|| PathBuf::from("speed-network-watch-data"))
}

/// Resolves the diagnostic artifact directory. Defaults to the OS temp directory,
/// NEVER an AI session/brain folder (see `.agent/rules/privacy_and_paths.md`).
pub fn resolve_artifact_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    if let Some(dir) = ConfigOverrides::from_process_env().artifact_dir {
        return dir;
    }
    std::env::temp_dir().join("speed-network-watch-artifacts")
}

pub fn resolve_logs_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("logs")
}

pub fn resolve_crashes_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("crashes")
}

pub fn resolve_shapes_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("shapes")
}

pub fn resolve_themes_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("themes")
}

pub fn config_file_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn url_validation_rejects_credentials_and_non_http() {
        assert!(is_valid_http_base_url("http://127.0.0.1:8080"));
        assert!(is_valid_http_base_url("https://speed.example.com/base"));
        assert!(!is_valid_http_base_url("ftp://example.com"));
        assert!(!is_valid_http_base_url("https://user:pass@example.com"));
        assert!(!is_valid_http_base_url("https://example.com/with space"));
        assert!(!is_valid_http_base_url(""));
    }

    #[test]
    fn lookup_closure_reads_expected_keys_without_mutating_env() {
        let mut map = BTreeMap::new();
        map.insert(
            "SPEED_NETWORK_WATCH_CONFIG_DIR".to_owned(),
            "  custom-config/profile  ".to_owned(),
        );
        map.insert(
            "SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL".to_owned(),
            "http://127.0.0.1:9000".to_owned(),
        );
        let o = ConfigOverrides::from_lookup(|k| map.get(k).cloned());
        assert_eq!(o.config_dir, Some(PathBuf::from("custom-config/profile")));
        assert_eq!(o.artifact_dir, None);
        assert!(
            resolve_artifact_dir(Some(PathBuf::from("rel-artifacts"))).ends_with("rel-artifacts")
        );
        assert_eq!(
            o.speedtest_base_url.as_deref(),
            Some("http://127.0.0.1:9000")
        );
    }
}
