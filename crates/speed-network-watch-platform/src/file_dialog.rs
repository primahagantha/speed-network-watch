//! Native OS file-picker dialogs for custom PNG/WebP/SVG icons and local GeoIP CSV files.
//!
//! Always invoke from a background worker thread, never the GPUI UI thread, so OS modal message
//! loops cannot re-enter GPUI's `RefCell<App>`.

use std::path::PathBuf;

use crate::facade::PlatformError;

/// Opens a native file dialog filtered to `.png`, `.webp`, and `.svg` icons.
/// Returns `Ok(None)` when the user cancels.
pub fn pick_icon_file() -> Result<Option<PathBuf>, PlatformError> {
    pick_file_with_filter(
        "Icon Files (*.png;*.webp;*.svg)\0*.png;*.webp;*.svg\0All Files (*.*)\0*.*\0\0",
        "Select custom icon (PNG/WebP <= 64 KB, SVG <= 16 KB)",
        "*.png *.webp *.svg",
    )
}

/// Opens a native file dialog filtered to local IPv4 GeoIP CSV files.
pub fn pick_geoip_file() -> Result<Option<PathBuf>, PlatformError> {
    pick_file_with_filter(
        "GeoIP CSV (*.csv;*.txt)\0*.csv;*.txt\0All Files (*.*)\0*.*\0\0",
        "Select offline IPv4 GeoIP CSV file",
        "*.csv *.txt",
    )
}

/// Opens a native file dialog filtered to local IP/CIDR blocklist CSV files.
pub fn pick_blocklist_file() -> Result<Option<PathBuf>, PlatformError> {
    pick_file_with_filter(
        "IP Blocklist CSV (*.csv;*.txt)\0*.csv;*.txt\0All Files (*.*)\0*.*\0\0",
        "Select offline IP/CIDR blocklist CSV file",
        "*.csv *.txt",
    )
}

fn pick_file_with_filter(
    win_filter: &str,
    title: &str,
    linux_glob: &str,
) -> Result<Option<PathBuf>, PlatformError> {
    #[cfg(windows)]
    {
        let _ = linux_glob;
        pick_file_windows(win_filter, title)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = win_filter;
        pick_file_linux(title, linux_glob)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (win_filter, title, linux_glob);
        Err(PlatformError::UnsupportedOs)
    }
}

#[cfg(windows)]
fn pick_file_windows(win_filter: &str, title_str: &str) -> Result<Option<PathBuf>, PlatformError> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter: Vec<u16> = win_filter.encode_utf16().collect();
    let title: Vec<u16> = title_str.encode_utf16().chain(std::iter::once(0)).collect();
    let mut path_buf = vec![0u16; 1024];

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(path_buf.as_mut_ptr()),
        nMaxFile: path_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    // SAFETY: `filter`, `title`, and `path_buf` live across `GetOpenFileNameW`; `lStructSize`
    // matches `OPENFILENAMEW` and `nMaxFile` matches `path_buf.len()`. Runs on a worker thread.
    let accepted = unsafe { GetOpenFileNameW(&mut ofn) }.as_bool();
    if !accepted {
        return Ok(None);
    }
    let len = path_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(path_buf.len());
    if len == 0 {
        return Ok(None);
    }
    Ok(Some(PathBuf::from(String::from_utf16_lossy(
        &path_buf[..len],
    ))))
}

#[cfg(target_os = "linux")]
fn pick_file_linux(title: &str, linux_glob: &str) -> Result<Option<PathBuf>, PlatformError> {
    use std::process::Command;

    let title_arg = format!("--title={title}");
    let filter_arg = format!("--file-filter=Files | {linux_glob}");
    let kfilter = format!("{linux_glob}|Supported files");
    let attempts: &[(&str, Vec<&str>)] = &[
        ("zenity", vec!["--file-selection", &title_arg, &filter_arg]),
        ("kdialog", vec!["--getopenfilename", ".", &kfilter]),
    ];

    let mut found_tool = false;
    for (bin, args) in attempts {
        match Command::new(bin).args(args).output() {
            Ok(out) => {
                found_tool = true;
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                    if !s.is_empty() {
                        return Ok(Some(PathBuf::from(s)));
                    }
                }
                return Ok(None);
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => {
                return Err(PlatformError::Os(format!(
                    "failed to launch {bin} file picker: {err}"
                )));
            }
        }
    }
    if !found_tool {
        return Err(PlatformError::Os(
            "no native picker found (install zenity or kdialog, or paste SVG/data URI in JSON)"
                .to_owned(),
        ));
    }
    Ok(None)
}
