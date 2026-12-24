//! Shared atomic JSON file writer (`<file>.tmp` -> flush+sync -> optional `.bak` -> rename).

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::Serialize;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, thiserror::Error)]
pub enum AtomicIoError {
    #[error("serialization failed: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("I/O failed: {0}")]
    Io(#[from] io::Error),
}

fn backup_path_for(path: &Path) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_os_string();
    name.push(".bak");
    PathBuf::from(name)
}

fn write_temp_json<T: Serialize>(path: &Path, value: &T) -> Result<PathBuf, AtomicIoError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(format!(".{}.{}.tmp", std::process::id(), seq));
    let tmp = PathBuf::from(tmp_name);
    let mut json = serde_json::to_vec_pretty(value)?;
    json.push(b'\n');
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
    }
    Ok(tmp)
}

pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<PathBuf, AtomicIoError> {
    let tmp = write_temp_json(path, value)?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(path.to_path_buf())
}

/// Atomically writes JSON and keeps a best-effort `<path>.bak` copy of the prior non-empty file.
pub fn atomic_write_json_with_backup<T: Serialize>(
    path: &Path,
    value: &T,
) -> Result<PathBuf, AtomicIoError> {
    let tmp = write_temp_json(path, value)?;
    if path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
        let backup = backup_path_for(path);
        // Best-effort backup: never fail a valid save solely because .bak could not update.
        let _ = fs::copy(path, &backup);
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(path.to_path_buf())
}

fn read_json_strip_bom<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = fs::read(path).ok()?;
    let bytes = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    serde_json::from_slice(bytes).ok()
}

/// Loads JSON from `path`, falling back to `<path>.bak` if missing or corrupt.
/// Returns `(value, recovered_from_backup)`.
pub fn load_json_with_backup_status<T: DeserializeOwned>(path: &Path) -> (Option<T>, bool) {
    if let Some(val) = read_json_strip_bom(path) {
        return (Some(val), false);
    }
    let backup = backup_path_for(path);
    if let Some(val) = read_json_strip_bom(&backup) {
        return (Some(val), true);
    }
    (None, false)
}

/// Loads JSON from `path`, falling back to `<path>.bak` if missing or corrupt.
pub fn load_json_with_backup<T: DeserializeOwned>(path: &Path) -> Option<T> {
    load_json_with_backup_status(path).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_custom_extension_and_cleans_tmp() {
        let tmp_dir = tempfile::tempdir().expect("tempdir");
        let target = tmp_dir.path().join("state.dat");
        let written = atomic_write_json(&target, &serde_json::json!({"ok": true})).expect("write");
        assert_eq!(written, target);
        assert!(target.is_file());
        assert!(!tmp_dir.path().join("state.dat.tmp").exists());
        assert!(!tmp_dir.path().join("state.json.tmp").exists());
    }

    #[test]
    fn backup_write_recovers_corrupt_primary_and_strips_bom() {
        let tmp_dir = tempfile::tempdir().expect("tempdir");
        let target = tmp_dir.path().join("store.json");
        atomic_write_json_with_backup(&target, &serde_json::json!({"v": 1})).expect("first");
        atomic_write_json_with_backup(&target, &serde_json::json!({"v": 2})).expect("second");

        fs::write(&target, b"{ corrupt").expect("corrupt");
        let (val, recovered) = load_json_with_backup_status::<serde_json::Value>(&target);
        assert!(recovered);
        assert_eq!(val.expect("recovered")["v"], 1);

        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(br#"{"v": 3}"#);
        fs::write(&target, bom).expect("bom write");
        let (val2, recovered2) = load_json_with_backup_status::<serde_json::Value>(&target);
        assert!(!recovered2);
        assert_eq!(val2.expect("bom")["v"], 3);
    }
}
