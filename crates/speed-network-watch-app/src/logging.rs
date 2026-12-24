//! Daily rotating structured logging under `<config_dir>/logs` with automatic redaction.

use std::io::{self, Write};
use std::path::Path;

use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::{fmt, EnvFilter};

const MAX_LOG_FILES: usize = 14;

struct RedactingMakeWriter {
    inner: NonBlocking,
}

struct RedactingWriter<W: Write> {
    inner: W,
    buf: Vec<u8>,
}

impl<'a> MakeWriter<'a> for RedactingMakeWriter {
    type Writer = RedactingWriter<<NonBlocking as MakeWriter<'a>>::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter {
            inner: self.inner.make_writer(),
            buf: Vec::new(),
        }
    }
}

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.buf.is_empty() {
            let text = String::from_utf8_lossy(&self.buf);
            let clean = crate::crash::sanitize_text(&text);
            self.inner.write_all(clean.as_bytes())?;
            self.buf.clear();
        }
        self.inner.flush()
    }
}

impl<W: Write> Drop for RedactingWriter<W> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

pub fn init_logging(logs_dir: &Path) -> Option<WorkerGuard> {
    if std::fs::create_dir_all(logs_dir).is_err() {
        return None;
    }
    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("speed-network-watch")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(logs_dir)
        .ok()?;
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let default_level = "info,gpui::text_system=error";
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let _ = fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(RedactingMakeWriter {
            inner: non_blocking,
        })
        .try_init();

    Some(guard)
}

/// Reads the sanitized tail of the newest log file in `logs_dir`.
pub fn latest_log_tail(logs_dir: &Path, max_lines: usize, max_bytes: usize) -> String {
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return String::new();
    };
    let mut files: Vec<(String, std::path::PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("speed-network-watch") && name.contains(".log") {
                Some((name, e.path()))
            } else {
                None
            }
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, path)) = files.into_iter().next() else {
        return String::new();
    };
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let slice = if bytes.len() > max_bytes {
        let mut s = &bytes[bytes.len() - max_bytes..];
        if let Some(nl) = s.iter().position(|&b| b == b'\n') {
            s = &s[nl + 1..];
        } else {
            while let Some(&b) = s.first() {
                if (b & 0xC0) == 0x80 {
                    s = &s[1..];
                } else {
                    break;
                }
            }
        }
        s
    } else {
        &bytes
    };
    let text = String::from_utf8_lossy(slice);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    crate::crash::sanitize_text(&lines[start..].join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_log_tail_skips_partial_first_line_when_truncated() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("speed-network-watch.2026-12-24.log");
        let content = "secret=first-line-must-drop\nINFO ok second line\nINFO ok third line\n";
        std::fs::write(&path, content).expect("write log");
        let tail = latest_log_tail(tmp.path(), 10, 48);
        assert!(!tail.contains("first-line"));
        assert!(!tail.contains("drop"));
        assert!(tail.contains("INFO ok second line"));
        assert!(tail.contains("INFO ok third line"));
    }
}
