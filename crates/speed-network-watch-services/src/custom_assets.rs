//! Safe filesystem loaders and savers for community custom widget shapes and app themes.
//!
//! Security guarantees:
//! - Rejects symlinks, non-regular files, path traversal names, and canonical escapes outside `dir`.
//! - Caps file size to `MAX_CUSTOM_ASSET_BYTES` (256 KB) using both metadata check and bounded read.
//! - Caps entries scanned per directory to `MAX_CUSTOM_ASSETS_PER_DIR` (64).
//! - Rejects duplicate asset IDs within the same directory.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use speed_network_watch_core::custom_assets::{
    AssetValidationError, CustomAppTheme, CustomWidgetShape, MAX_CUSTOM_ASSETS_PER_DIR,
    MAX_CUSTOM_ASSET_BYTES,
};

use crate::atomic_io::{atomic_write_json_with_backup, AtomicIoError};
use crate::config;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetLoadError {
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedAssets<T> {
    pub items: Vec<T>,
    pub errors: Vec<AssetLoadError>,
}

impl<T> Default for LoadedAssets<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            errors: Vec::new(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CustomAssetIoError {
    #[error(transparent)]
    Validation(#[from] AssetValidationError),
    #[error(transparent)]
    Write(#[from] AtomicIoError),
}

pub fn load_custom_shapes(dir: &Path) -> LoadedAssets<CustomWidgetShape> {
    load_dir_assets(
        dir,
        |s: &mut CustomWidgetShape| s.validate().map_err(|e| e.to_string()),
        |s| &s.id,
        |s| &s.name,
    )
}

pub fn load_custom_themes(dir: &Path) -> LoadedAssets<CustomAppTheme> {
    load_dir_assets(
        dir,
        |t: &mut CustomAppTheme| t.validate().map_err(|e| e.to_string()),
        |t| &t.id,
        |t| &t.name,
    )
}

pub fn load_shapes_from_config(config_dir: &Path) -> LoadedAssets<CustomWidgetShape> {
    load_custom_shapes(&config::resolve_shapes_dir(config_dir))
}

pub fn load_themes_from_config(config_dir: &Path) -> LoadedAssets<CustomAppTheme> {
    load_custom_themes(&config::resolve_themes_dir(config_dir))
}

pub fn save_custom_shape(
    dir: &Path,
    shape: &CustomWidgetShape,
) -> Result<PathBuf, CustomAssetIoError> {
    let mut clean = shape.clone();
    clean.validate()?;
    save_validated_asset(dir, &clean.id, &clean)
}

pub fn save_custom_theme(
    dir: &Path,
    theme: &CustomAppTheme,
) -> Result<PathBuf, CustomAssetIoError> {
    let mut clean = theme.clone();
    clean.validate()?;
    save_validated_asset(dir, &clean.id, &clean)
}

fn save_validated_asset<T: Serialize>(
    dir: &Path,
    validated_id: &str,
    value: &T,
) -> Result<PathBuf, CustomAssetIoError> {
    let target = dir.join(format!("{validated_id}.json"));
    Ok(atomic_write_json_with_backup(&target, value)?)
}

fn is_safe_json_file_name(name: &str) -> bool {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.chars().any(char::is_control)
    {
        return false;
    }
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

fn read_bounded_json(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("metadata error: {e}"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("symlinks and non-regular files are rejected".to_owned());
    }
    if meta.len() > MAX_CUSTOM_ASSET_BYTES {
        return Err(format!(
            "file exceeds {MAX_CUSTOM_ASSET_BYTES} byte limit ({} bytes)",
            meta.len()
        ));
    }
    let file = File::open(path).map_err(|e| format!("open failed: {e}"))?;
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_CUSTOM_ASSET_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("read failed: {e}"))?;
    if (buf.len() as u64) > MAX_CUSTOM_ASSET_BYTES {
        return Err(format!("file exceeds {MAX_CUSTOM_ASSET_BYTES} byte limit"));
    }
    Ok(buf)
}

fn load_dir_assets<T, V, I, N>(dir: &Path, validate: V, get_id: I, get_name: N) -> LoadedAssets<T>
where
    T: DeserializeOwned,
    V: Fn(&mut T) -> Result<(), String>,
    I: Fn(&T) -> &str,
    N: Fn(&T) -> &str,
{
    let mut result = LoadedAssets::default();
    if !dir.is_dir() {
        return result;
    }
    let Ok(canon_dir) = fs::canonicalize(dir) else {
        return result;
    };
    let Ok(entries) = fs::read_dir(&canon_dir) else {
        return result;
    };

    let mut candidate_names: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if !is_safe_json_file_name(name) {
            continue;
        }
        candidate_names.push(name.to_owned());
    }
    candidate_names.sort();

    let mut seen_ids = BTreeSet::new();
    for name in candidate_names.into_iter().take(MAX_CUSTOM_ASSETS_PER_DIR) {
        let path = canon_dir.join(&name);
        // Reject canonical escapes even before reading contents.
        match fs::canonicalize(&path) {
            Ok(canon_file) if canon_file.starts_with(&canon_dir) => {}
            _ => {
                result.errors.push(AssetLoadError {
                    file_name: name,
                    reason: "path escapes asset directory".to_owned(),
                });
                continue;
            }
        }
        let raw = match read_bounded_json(&path) {
            Ok(bytes) => bytes,
            Err(reason) => {
                result.errors.push(AssetLoadError {
                    file_name: name,
                    reason,
                });
                continue;
            }
        };
        let bytes = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
        let mut parsed: T = match serde_json::from_slice(bytes) {
            Ok(val) => val,
            Err(err) => {
                result.errors.push(AssetLoadError {
                    file_name: name,
                    reason: format!("invalid JSON: {err}"),
                });
                continue;
            }
        };
        if let Err(reason) = validate(&mut parsed) {
            result.errors.push(AssetLoadError {
                file_name: name,
                reason,
            });
            continue;
        }
        let id = get_id(&parsed).to_owned();
        if !seen_ids.insert(id.clone()) {
            result.errors.push(AssetLoadError {
                file_name: name,
                reason: format!("duplicate asset id '{id}'"),
            });
            continue;
        }
        result.items.push(parsed);
    }

    result.items.sort_by(|a, b| {
        get_name(a)
            .to_lowercase()
            .cmp(&get_name(b).to_lowercase())
            .then_with(|| get_id(a).cmp(get_id(b)))
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_dir_returns_empty_without_creating_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let shapes_dir = tmp.path().join("shapes");
        let loaded = load_custom_shapes(&shapes_dir);
        assert!(loaded.items.is_empty());
        assert!(loaded.errors.is_empty());
        assert!(!shapes_dir.exists());
    }

    #[test]
    fn loads_valid_shapes_and_themes_with_bom_and_rejects_bad_files() {
        let tmp = tempfile::tempdir().unwrap();
        let shapes_dir = config::resolve_shapes_dir(tmp.path());
        fs::create_dir_all(&shapes_dir).unwrap();

        let valid = CustomWidgetShape {
            id: "compact-ribbon".to_owned(),
            name: "Compact Ribbon".to_owned(),
            width: 240,
            height: 36,
            ..Default::default()
        };
        let mut bom_bytes = vec![0xEF, 0xBB, 0xBF];
        bom_bytes.extend_from_slice(&serde_json::to_vec(&valid).unwrap());
        fs::write(shapes_dir.join("01-ribbon.json"), bom_bytes).unwrap();

        // Duplicate id should be reported as error.
        fs::write(
            shapes_dir.join("02-dup.json"),
            serde_json::to_vec(&valid).unwrap(),
        )
        .unwrap();

        // Oversized (> MAX_CUSTOM_ASSET_BYTES) file should be rejected.
        let huge = vec![b' '; (MAX_CUSTOM_ASSET_BYTES as usize) + 10];
        fs::write(shapes_dir.join("03-huge.json"), huge).unwrap();

        // Traversal id inside JSON should fail validation.
        fs::write(
            shapes_dir.join("04-traversal.json"),
            br#"{"id":"../evil","name":"Evil"}"#,
        )
        .unwrap();

        let loaded = load_shapes_from_config(tmp.path());
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(loaded.items[0].id, "compact-ribbon");
        assert_eq!(loaded.errors.len(), 3);

        // Theme save + load roundtrip.
        let themes_dir = config::resolve_themes_dir(tmp.path());
        let theme = CustomAppTheme {
            id: "matcha-light".to_owned(),
            name: "Matcha Light".to_owned(),
            is_dark: false,
            background: "#f2f5f0".to_owned(),
            card_bg: "#FFFFFF".to_owned(),
            text: "#18241A".to_owned(),
            ..Default::default()
        };
        save_custom_theme(&themes_dir, &theme).unwrap();
        let loaded_themes = load_themes_from_config(tmp.path());
        assert_eq!(loaded_themes.items.len(), 1);
        assert_eq!(loaded_themes.items[0].background, "#F2F5F0");
        assert!(loaded_themes.errors.is_empty());
    }

    #[test]
    fn rejects_path_traversal_file_names() {
        assert!(!is_safe_json_file_name("../a.json"));
        assert!(!is_safe_json_file_name("sub/a.json"));
        assert!(!is_safe_json_file_name("sub\\a.json"));
        assert!(!is_safe_json_file_name("a.txt"));
        assert!(is_safe_json_file_name("my-theme.json"));
    }
}
