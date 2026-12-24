//! Shared atomic JSON file writer (`<file>.tmp` -> flush+sync -> rename) for JSON stores.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, thiserror::Error)]
pub enum AtomicIoError {
    #[error("serialization failed: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("I/O failed: {0}")]
    Io(#[from] io::Error),
}

pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<PathBuf, AtomicIoError> {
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
    fs::rename(&tmp, path)?;
    Ok(path.to_path_buf())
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
}
