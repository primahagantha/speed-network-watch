//! Community Theme & Shape Market catalog schema, validation and submission links.
//!
//! Pure domain logic: the catalog JSON lives in `community/catalog.json` in the repository,
//! is bundled into the binary for offline use, and can also be fetched over HTTPS from the
//! official GitHub raw URL and cached locally by `services`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::custom_assets::{CustomAppTheme, CustomWidgetShape};

pub const COMMUNITY_CATALOG_SCHEMA_VERSION: u32 = 1;
pub const MARKET_CATALOG_RAW_URL: &str = "https://raw.githubusercontent.com/primahagantha/speed-network-watch/master/community/catalog.json";
pub const GITHUB_REPO_URL: &str = "https://github.com/primahagantha/speed-network-watch";
pub const GITHUB_ISSUES_URL: &str = "https://github.com/primahagantha/speed-network-watch/issues";
pub const AUTHOR_GITHUB_URL: &str = "https://github.com/primahagantha";
pub const MAX_CATALOG_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CATALOG_ENTRIES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommunityEntryKind {
    Theme,
    Shape,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityMarketEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    #[serde(default)]
    pub author_url: String,
    pub kind: CommunityEntryKind,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_min_app_version")]
    pub min_app_version: String,
    #[serde(default)]
    pub featured: bool,
    /// Embedded `CustomAppTheme` JSON when `kind == theme`.
    #[serde(default)]
    pub theme: Option<Value>,
    /// Embedded `CustomWidgetShape` JSON when `kind == shape`.
    #[serde(default)]
    pub shape: Option<Value>,
}

fn default_min_app_version() -> String {
    "0.5.0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityCatalog {
    #[serde(default = "default_catalog_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub entries: Vec<CommunityMarketEntry>,
}

fn default_catalog_version() -> u32 {
    COMMUNITY_CATALOG_SCHEMA_VERSION
}

impl CommunityMarketEntry {
    pub fn validated_theme(&self) -> Result<CustomAppTheme, String> {
        if self.kind != CommunityEntryKind::Theme {
            return Err("catalog entry is not a theme".to_string());
        }
        let value = self
            .theme
            .clone()
            .ok_or_else(|| "theme entry is missing embedded 'theme' payload".to_string())?;
        let mut theme: CustomAppTheme =
            serde_json::from_value(value).map_err(|e| format!("invalid theme payload: {e}"))?;
        theme
            .validate()
            .map_err(|e| format!("theme validation failed: {e}"))?;
        Ok(theme)
    }

    pub fn validated_shape(&self) -> Result<CustomWidgetShape, String> {
        if self.kind != CommunityEntryKind::Shape {
            return Err("catalog entry is not a shape".to_string());
        }
        let value = self
            .shape
            .clone()
            .ok_or_else(|| "shape entry is missing embedded 'shape' payload".to_string())?;
        let mut shape: CustomWidgetShape =
            serde_json::from_value(value).map_err(|e| format!("invalid shape payload: {e}"))?;
        shape
            .validate()
            .map_err(|e| format!("shape validation failed: {e}"))?;
        Ok(shape)
    }

    pub fn validate_metadata(&self) -> Result<(), String> {
        if self.id.len() < 3
            || self.id.len() > 64
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(format!("invalid entry id '{}'", self.id));
        }
        if self.name.trim().is_empty() || self.author.trim().is_empty() {
            return Err(format!(
                "entry '{}' must have non-empty name and author",
                self.id
            ));
        }
        if !self.author_url.is_empty() && !self.author_url.starts_with("https://github.com/") {
            return Err(format!(
                "entry '{}' author_url must start with https://github.com/",
                self.id
            ));
        }
        Ok(())
    }
}

pub fn parse_and_validate_catalog(raw: &str) -> Result<CommunityCatalog, String> {
    if raw.len() > MAX_CATALOG_BYTES {
        return Err(format!("catalog exceeds {} byte limit", MAX_CATALOG_BYTES));
    }
    let catalog: CommunityCatalog =
        serde_json::from_str(raw).map_err(|e| format!("catalog JSON parse error: {e}"))?;
    if catalog.schema_version != COMMUNITY_CATALOG_SCHEMA_VERSION {
        return Err(format!(
            "unsupported catalog schema_version {} (expected {})",
            catalog.schema_version, COMMUNITY_CATALOG_SCHEMA_VERSION
        ));
    }
    if catalog.entries.len() > MAX_CATALOG_ENTRIES {
        return Err("catalog has too many entries".to_string());
    }
    let mut seen = std::collections::HashSet::new();
    for entry in &catalog.entries {
        entry
            .validate_metadata()
            .map_err(|e| format!("catalog entry {}: {e}", entry.id))?;
        if !seen.insert(entry.id.as_str()) {
            return Err(format!("duplicate catalog entry id '{}'", entry.id));
        }
        match entry.kind {
            CommunityEntryKind::Theme => {
                let t = entry
                    .validated_theme()
                    .map_err(|e| format!("theme '{}': {e}", entry.id))?;
                if !t.meets_wcag_aa() {
                    return Err(format!(
                        "theme '{}' fails WCAG AA contrast (4.5:1) requirements",
                        entry.id
                    ));
                }
            }
            CommunityEntryKind::Shape => {
                entry
                    .validated_shape()
                    .map_err(|e| format!("shape '{}': {e}", entry.id))?;
            }
        }
    }
    Ok(catalog)
}

/// Offline bundled catalog shipped inside the binary.
pub fn bundled_community_catalog() -> CommunityCatalog {
    parse_and_validate_catalog(include_str!("../../../community/catalog.json")).unwrap_or_else(
        |_| CommunityCatalog {
            schema_version: COMMUNITY_CATALOG_SCHEMA_VERSION,
            updated_at: String::new(),
            entries: Vec::new(),
        },
    )
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    out
}

/// Builds a prefilled GitHub Issue URL for the structured Theme/Shape submission form.
pub fn build_submission_issue_url(entry_title: &str, json_pretty: &str) -> String {
    let title = format!("[Theme Submission] {entry_title}");
    let body = format!(
        "### Theme / Shape Submission\n\nThanks for contributing to Speed Network Watch!\n\n- **Maintainer review:** @primahagantha will validate contrast (WCAG AA), SVG safety and version compatibility before merging into `community/catalog.json`.\n\n<details>\n<summary>Asset JSON (click to expand)</summary>\n\n```json\n{json_pretty}\n```\n\n</details>\n"
    );
    format!(
        "{GITHUB_REPO_URL}/issues/new?labels=theme-submission&title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_is_valid_and_populated() {
        let raw = include_str!("../../../community/catalog.json");
        let catalog =
            parse_and_validate_catalog(raw).expect("bundled catalog must pass validation");
        assert!(catalog.entries.len() >= 10);
        assert!(catalog.entries.iter().any(|e| e.featured));
    }

    #[test]
    fn catalog_rejects_duplicate_ids_and_bad_urls() {
        let mut cat = bundled_community_catalog();
        let first = cat.entries[0].clone();
        cat.entries.push(first.clone());
        assert!(parse_and_validate_catalog(&serde_json::to_string(&cat).unwrap()).is_err());

        let mut bad = bundled_community_catalog();
        bad.entries[0].author_url = "https://evil.example.com".to_string();
        assert!(parse_and_validate_catalog(&serde_json::to_string(&bad).unwrap()).is_err());
    }

    #[test]
    fn submission_url_is_encoded_and_on_official_repo() {
        let url = build_submission_issue_url("My Theme & Co", "{\"a\": 1}");
        assert!(url.starts_with(GITHUB_REPO_URL));
        assert!(url.contains("theme-submission"));
        assert!(!url.contains(' '));
        assert!(url.contains("%26"));
    }
}
