//! Atomic settings persistence with `.bak` recovery.
//!
//! Write protocol: serialize -> write `<name>.tmp` -> `sync_all` -> copy old file to `.bak`
//! -> atomic rename `<name>.tmp` to `<name>` (Rust std uses `MoveFileExW` with REPLACE_EXISTING).
//! Load protocol: primary -> `.bak` fallback (reporting `recovered_from_backup`) -> defaults.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use speed_network_watch_core::settings::AppSettings;

const FILE_NAME: &str = "settings.json";
const BACKUP_NAME: &str = "settings.json.bak";
const TEMP_NAME: &str = "settings.json.tmp";

#[derive(Debug)]
pub struct LoadOutcome {
    pub settings: AppSettings,
    pub used_default: bool,
    pub recovered_from_backup: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsStoreError {
    #[error("failed to serialize settings: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("settings I/O failed: {0}")]
    Io(#[from] io::Error),
}

pub fn load_from_dir(dir: &Path) -> LoadOutcome {
    let primary = dir.join(FILE_NAME);
    if let Some(s) = read_valid(&primary) {
        return LoadOutcome {
            settings: s,
            used_default: false,
            recovered_from_backup: false,
        };
    }

    let primary_missing = !primary.exists();
    let backup = dir.join(BACKUP_NAME);
    if let Some(s) = read_valid(&backup) {
        return LoadOutcome {
            settings: s,
            used_default: false,
            recovered_from_backup: true,
        };
    }

    LoadOutcome {
        settings: AppSettings::default(),
        used_default: primary_missing,
        recovered_from_backup: false,
    }
}

fn read_valid(path: &Path) -> Option<AppSettings> {
    let raw = fs::read(path).ok()?;
    // Strip optional UTF-8 BOM written by Windows Notepad or PowerShell 5.1.
    let bytes = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    let mut parsed: AppSettings = serde_json::from_slice(bytes).ok()?;
    parsed.validate();
    Some(parsed)
}

pub fn save_to_dir(dir: &Path, settings: &AppSettings) -> Result<PathBuf, SettingsStoreError> {
    fs::create_dir_all(dir)?;
    let mut clean = settings.clone();
    clean.validate();

    let mut json = serde_json::to_string_pretty(&clean)?;
    json.push('\n');

    let target = dir.join(FILE_NAME);
    let tmp = dir.join(TEMP_NAME);
    let backup = dir.join(BACKUP_NAME);

    {
        let mut f = fs::File::create(&tmp)?;
        io::Write::write_all(&mut f, json.as_bytes())?;
        f.sync_all()?;
    }

    if target.exists() {
        // Best-effort backup: never fail a valid save solely because .bak could not update.
        let _ = fs::copy(&target, &backup);
    }

    fs::rename(&tmp, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_creates_backup_and_load_roundtrips() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut s = AppSettings {
            app_theme: speed_network_watch_core::settings::ThemeMode::Light,
            ..Default::default()
        };
        save_to_dir(tmp.path(), &s).expect("first save");

        s.app_theme = speed_network_watch_core::settings::ThemeMode::System;
        save_to_dir(tmp.path(), &s).expect("second save");

        let loaded = load_from_dir(tmp.path());
        assert!(!loaded.used_default && !loaded.recovered_from_backup);
        assert_eq!(
            loaded.settings.app_theme,
            speed_network_watch_core::settings::ThemeMode::System
        );

        // Corrupt the primary -> recovers from .bak (which still has Light theme).
        fs::write(tmp.path().join(FILE_NAME), b"{ not json").expect("corrupt write");
        let recovered = load_from_dir(tmp.path());
        assert!(recovered.recovered_from_backup);
        assert_eq!(
            recovered.settings.app_theme,
            speed_network_watch_core::settings::ThemeMode::Light
        );
    }

    #[test]
    fn missing_file_is_clean_default_without_disk_write() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let outcome = load_from_dir(tmp.path());
        assert!(outcome.used_default);
        assert!(!tmp.path().join(FILE_NAME).exists());
    }

    #[test]
    fn loads_json_with_utf8_bom() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut content = vec![0xEF, 0xBB, 0xBF];
        content.extend_from_slice(br#"{"schema_version":1,"app_theme":"light","language":"en"}"#);
        fs::write(tmp.path().join(FILE_NAME), content).expect("write bom json");
        let outcome = load_from_dir(tmp.path());
        assert!(!outcome.used_default && !outcome.recovered_from_backup);
        assert_eq!(
            outcome.settings.app_theme,
            speed_network_watch_core::settings::ThemeMode::Light
        );
        assert_eq!(
            outcome.settings.language,
            speed_network_watch_core::settings::Language::En
        );
    }
}
