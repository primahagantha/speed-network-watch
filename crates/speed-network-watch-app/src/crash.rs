//! Local crash capture, log redaction, and opt-in GitHub issue URL generation.
//!
//! Zero silent telemetry: panic reports are stored only under `<config_dir>/crashes/` and are never
//! transmitted over the network. Users can inspect, copy, or explicitly open a pre-filled GitHub
//! bug report URL in their browser.

use std::fs;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const GITHUB_REPO_URL: &str = "https://github.com/primahagantha/speed-network-watch";
pub const GITHUB_ISSUE_NEW_URL: &str =
    "https://github.com/primahagantha/speed-network-watch/issues/new";
pub const MAX_CRASH_REPORTS: usize = 20;
const MAX_REPORT_READ_BYTES: usize = 8 * 1024;
const MAX_GITHUB_URL_LEN: usize = 1_900;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReportInfo {
    pub file_name: String,
    pub path: PathBuf,
    pub markdown: String,
}

/// Installs a panic hook that writes a redacted local report before delegating to the prior hook.
pub fn install_panic_hook(config_dir: PathBuf, logs_dir: PathBuf) {
    let prev = Arc::new(std::panic::take_hook());
    let prev_clone = Arc::clone(&prev);
    std::panic::set_hook(Box::new(move |info| {
        let report = format_panic_report(info, &logs_dir);
        let crashes_dir = config_dir.join("crashes");
        if let Ok(path) = write_crash_report(&crashes_dir, &report) {
            tracing::error!(
                crash_file = %path.file_name().unwrap_or_default().to_string_lossy(),
                "panic captured to local crash report"
            );
        } else {
            tracing::error!("panic occurred and local crash report write failed");
        }
        prev_clone(info);
    }));
}

fn format_panic_report(info: &PanicHookInfo<'_>, logs_dir: &Path) -> String {
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("unnamed");
    let raw_payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_owned()
    };
    let location = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "unknown".to_owned());

    let ts = jiff::Timestamp::now();
    let os = sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_owned());
    let backtrace = std::backtrace::Backtrace::capture();
    let log_tail = crate::logging::latest_log_tail(logs_dir, 30, 4_096);

    let mut out = String::new();
    out.push_str("# Speed Network Watch Crash Report\n\n");
    out.push_str(&format!("- Version: {}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!("- Timestamp: {ts}\n"));
    out.push_str(&format!("- OS: {os} ({})\n", std::env::consts::ARCH));
    out.push_str(&format!("- Thread: {thread_name}\n"));
    out.push_str(&format!("- Location: {location}\n"));
    out.push_str(&format!("- Panic: {raw_payload}\n"));
    if matches!(
        backtrace.status(),
        std::backtrace::BacktraceStatus::Captured
    ) {
        out.push_str("\n## Backtrace\n\n```text\n");
        let bt = backtrace.to_string();
        let capped = &bt[..bt.floor_char_boundary(bt.len().min(3_000))];
        out.push_str(capped);
        out.push_str("\n```\n");
    } else {
        out.push_str("\n- Backtrace: disabled (set RUST_BACKTRACE=1 to capture)\n");
    }
    if !log_tail.is_empty() {
        out.push_str("\n## Recent Log Tail\n\n```text\n");
        out.push_str(&log_tail);
        if !log_tail.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("```\n");
    }
    sanitize_text(&out)
}

pub fn write_crash_report(crashes_dir: &Path, markdown: &str) -> Result<PathBuf, std::io::Error> {
    fs::create_dir_all(crashes_dir)?;
    let ts = jiff::Timestamp::now().as_second();
    let pid = std::process::id();
    let mut path = crashes_dir.join(format!("crash-{ts}-{pid}.md"));
    let mut seq = 1u32;
    while path.exists() && seq < 100 {
        path = crashes_dir.join(format!("crash-{ts}-{pid}-{seq}.md"));
        seq += 1;
    }
    fs::write(&path, sanitize_text(markdown))?;
    prune_old_reports(crashes_dir, MAX_CRASH_REPORTS);
    Ok(path)
}

fn prune_old_reports(crashes_dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(crashes_dir) else {
        return;
    };
    let mut files: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("crash-") && name.ends_with(".md") {
                Some((name, e.path()))
            } else {
                None
            }
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    if files.len() > keep {
        let drop_count = files.len() - keep;
        for (_, path) in files.into_iter().take(drop_count) {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn latest_crash_report(config_dir: &Path) -> Option<CrashReportInfo> {
    let dir = config_dir.join("crashes");
    let entries = fs::read_dir(&dir).ok()?;
    let mut files: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("crash-") && name.ends_with(".md") {
                Some((name, e.path()))
            } else {
                None
            }
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let (file_name, path) = files.into_iter().next()?;
    let bytes = fs::read(&path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let capped = &text[..text.floor_char_boundary(text.len().min(MAX_REPORT_READ_BYTES))];
    Some(CrashReportInfo {
        file_name,
        path,
        markdown: sanitize_text(capped),
    })
}

pub fn clear_crash_reports(config_dir: &Path) -> Result<usize, std::io::Error> {
    let dir = config_dir.join("crashes");
    if !dir.exists() {
        return Ok(0);
    }
    let mut removed = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("crash-") && name.ends_with(".md") {
            fs::remove_file(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Builds a strictly repo-scoped GitHub bug report URL capped below Windows ShellExecuteW limits.
pub fn build_github_crash_issue_url(info: &CrashReportInfo) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let title = format!("[Crash]: v{version} {}", info.file_name);
    let description =
        "Speed Network Watch recorded a local crash report. Please verify the redacted snippet below before submitting.";
    let prefix = format!(
        "{GITHUB_ISSUE_NEW_URL}?template=bug_report.yml&title={}&version={}&description={}&logs=",
        encode_query_component(&title),
        encode_query_component(version),
        encode_query_component(description),
    );
    let remaining = MAX_GITHUB_URL_LEN.saturating_sub(prefix.len());
    let clean = sanitize_text(&info.markdown);
    let mut snippet = String::new();
    for ch in clean.chars() {
        let enc = encode_char(ch);
        if snippet.len() + enc.len() > remaining {
            break;
        }
        snippet.push_str(&enc);
    }
    format!("{prefix}{snippet}")
}

fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        out.push_str(&encode_char(ch));
    }
    out
}

fn encode_char(ch: char) -> String {
    if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
        ch.to_string()
    } else if ch == ' ' {
        "%20".to_owned()
    } else {
        let mut buf = [0u8; 4];
        let encoded = ch.encode_utf8(&mut buf);
        let mut out = String::with_capacity(encoded.len() * 3);
        for b in encoded.as_bytes() {
            use std::fmt::Write as _;
            let _ = write!(out, "%{b:02X}");
        }
        out
    }
}

/// Redacts credentials, Wi-Fi QR keys, long hex tokens, MACs, user paths, and public IPv4s.
pub fn sanitize_text(input: &str) -> String {
    let mut s = redact_url_credentials(input);
    s = redact_wifi_qr_password(&s);
    s = redact_secret_kv(&s);
    s = redact_user_dirs(&s);
    s = redact_mac_addresses(&s);
    s = redact_long_hex(&s);
    redact_public_ipv4(&s)
}

fn redact_url_credentials(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find("://") {
        let after_scheme = &rest[pos + 3..];
        let auth_end = after_scheme
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '?' | '#'))
            .unwrap_or(after_scheme.len());
        let authority = &after_scheme[..auth_end];
        out.push_str(&rest[..pos + 3]);
        if let Some(at) = authority.rfind('@') {
            out.push_str("[REDACTED]@");
            out.push_str(&authority[at + 1..]);
        } else {
            out.push_str(authority);
        }
        rest = &after_scheme[auth_end..];
    }
    out.push_str(rest);
    out
}

fn redact_wifi_qr_password(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find(";P:") {
        out.push_str(&rest[..pos + 3]);
        let after = &rest[pos + 3..];
        let mut escaped = false;
        let mut end = after.len();
        for (i, ch) in after.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
            } else if ch == ';' {
                end = i;
                break;
            }
        }
        out.push_str("[REDACTED]");
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn redact_secret_kv(input: &str) -> String {
    const KEYS: [&str; 6] = [
        "password",
        "passphrase",
        "keymaterial",
        "authorization",
        "token",
        "secret",
    ];
    let mut out = String::with_capacity(input.len());
    for line in input.split_inclusive('\n') {
        let lower = line.to_ascii_lowercase();
        let mut idx = 0usize;
        while idx < line.len() {
            let mut matched: Option<(usize, usize)> = None;
            for key in KEYS {
                if let Some(rel) = lower[idx..].find(key) {
                    let abs = idx + rel;
                    let after_key = abs + key.len();
                    let ok_prefix = abs == 0 || !line.as_bytes()[abs - 1].is_ascii_alphanumeric();
                    if !ok_prefix {
                        continue;
                    }
                    let tail = &line[after_key..];
                    let trimmed = tail.trim_start_matches(' ');
                    if let Some(sep_char) = trimmed.chars().next() {
                        if matches!(sep_char, '=' | ':') {
                            let val_start = line.len() - trimmed.len() + 1;
                            if matched.is_none_or(|(best, _)| abs < best) {
                                matched = Some((abs, val_start));
                            }
                        }
                    }
                }
            }
            if let Some((_, val_start)) = matched {
                out.push_str(&line[idx..val_start]);
                let rest = &line[val_start..];
                let lead_ws = rest.len() - rest.trim_start_matches(' ').len();
                out.push_str(&rest[..lead_ws]);
                let val_part = &rest[lead_ws..];
                let val_end = val_part
                    .find(['\n', '\r', ';', ',', '&'])
                    .unwrap_or(val_part.len());
                out.push_str("[REDACTED]");
                idx = val_start + lead_ws + val_end;
            } else {
                out.push_str(&line[idx..]);
                break;
            }
        }
    }
    out
}

fn redact_user_dirs(input: &str) -> String {
    let mut s = input.to_owned();
    for marker in ["\\Users\\", "/Users/", "/home/"] {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(pos) = find_ascii_case_insensitive(rest, marker) {
            out.push_str(&rest[..pos + marker.len()]);
            let after = &rest[pos + marker.len()..];
            let seg_end = after
                .find(['\\', '/', ' ', '\t', '\n', '\r', ':', '"'])
                .unwrap_or(after.len());
            let name = &after[..seg_end];
            if name.is_empty() || matches!(name, "<USER>" | "<user>" | "Public" | "Default") {
                out.push_str(name);
            } else {
                out.push_str("<USER>");
            }
            rest = &after[seg_end..];
        }
        out.push_str(rest);
        s = out;
    }
    s
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    for i in 0..=(h.len() - n.len()) {
        if h[i..i + n.len()].eq_ignore_ascii_case(n) {
            return Some(i);
        }
    }
    None
}

fn redact_mac_addresses(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 17 <= bytes.len() && is_mac(&bytes[i..i + 17]) {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after_ok = i + 17 == bytes.len() || !bytes[i + 17].is_ascii_alphanumeric();
            if before_ok && after_ok {
                out.push_str("[REDACTED_MAC]");
                i += 17;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_mac(slice: &[u8]) -> bool {
    let sep = slice[2];
    if sep != b':' && sep != b'-' {
        return false;
    }
    for g in 0..6 {
        let base = g * 3;
        if !slice[base].is_ascii_hexdigit() || !slice[base + 1].is_ascii_hexdigit() {
            return false;
        }
        if g < 5 && slice[base + 2] != sep {
            return false;
        }
    }
    true
}

fn redact_long_hex(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i - start >= 32 {
                out.push_str("[REDACTED_HEX]");
            } else {
                out.push_str(&input[start..i]);
            }
        } else {
            let ch = input[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn redact_public_ipv4(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let token = &input[start..i];
            if let Ok(ip) = token.parse::<std::net::Ipv4Addr>() {
                if is_public_ipv4(ip) {
                    out.push_str("[REDACTED_IP]");
                } else {
                    out.push_str(token);
                }
            } else {
                out.push_str(token);
            }
        } else {
            let ch = input[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn is_public_ipv4(ip: std::net::Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    if ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified() {
        return false;
    }
    // Keep well-known public DNS resolver targets and RFC 5737 documentation ranges readable.
    if matches!(
        ip.octets(),
        [1, 1, 1, 1] | [1, 0, 0, 1] | [8, 8, 8, 8] | [8, 8, 4, 4] | [9, 9, 9, 9]
    ) {
        return false;
    }
    if (a == 192 && b == 0 && c == 2)
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
    {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_redacts_secrets_paths_macs_hex_and_public_ips() {
        let raw = concat!(
            "url=https://alice:hunter2@example.com/path\n",
            "WIFI:T:WPA;S:Home;P:my\\;secret;H:false;;\n",
            "Authorization: Bearer abcdef123456\n",
            "path=C:\\Users\\example\\AppData\\Local\n",
            "mac=AA:BB:CC:DD:EE:FF\n",
            "blob=0123456789abcdef0123456789abcdef01\n",
            "pub=198.51.100.12 vs 198.18.0.42 vs 192.168.1.1 vs 1.1.1.1 vs v0.1.0"
        );
        let clean = sanitize_text(raw);
        assert!(!clean.contains("hunter2"));
        assert!(!clean.contains("my\\;secret"));
        assert!(!clean.contains("abcdef123456"));
        assert!(!clean.contains("Users\\example"));
        assert!(!clean.contains("AA:BB:CC:DD:EE:FF"));
        assert!(!clean.contains("0123456789abcdef0123456789abcdef01"));
        assert!(!clean.contains("198.18.0.42"));
        assert!(clean.contains("https://[REDACTED]@example.com/path"));
        assert!(clean.contains("P:[REDACTED];"));
        assert!(clean.contains("C:\\Users\\<USER>\\AppData\\Local"));
        assert!(clean.contains("[REDACTED_MAC]"));
        assert!(clean.contains("[REDACTED_HEX]"));
        assert!(clean.contains("198.51.100.12"));
        assert!(clean.contains("192.168.1.1"));
        assert!(clean.contains("1.1.1.1"));
        assert!(clean.contains("v0.1.0"));
    }

    #[test]
    fn write_and_prune_crash_reports_keep_latest_twenty() {
        let tmp = tempfile::tempdir().unwrap();
        let crashes = tmp.path().join("crashes");
        for i in 0..25 {
            write_crash_report(&crashes, &format!("# report {i}\npassword=secret{i}")).unwrap();
        }
        let count = fs::read_dir(&crashes).unwrap().count();
        assert_eq!(count, MAX_CRASH_REPORTS);

        let latest = latest_crash_report(tmp.path()).expect("latest report");
        assert!(!latest.markdown.contains("secret"));
        assert!(latest.markdown.contains("[REDACTED]"));
        assert_eq!(clear_crash_reports(tmp.path()).unwrap(), MAX_CRASH_REPORTS);
        assert!(latest_crash_report(tmp.path()).is_none());
    }

    #[test]
    fn github_issue_url_is_repo_scoped_and_length_capped() {
        let info = CrashReportInfo {
            file_name: "crash-123-4.md".to_owned(),
            path: PathBuf::from("crash-123-4.md"),
            markdown: format!("password=hidden\n{}", "x".repeat(5_000)),
        };
        let url = build_github_crash_issue_url(&info);
        assert!(url.starts_with(GITHUB_ISSUE_NEW_URL));
        assert!(url.len() <= MAX_GITHUB_URL_LEN);
        assert!(!url.contains("hidden"));
        assert!(url.contains("template=bug_report.yml"));
    }
}
