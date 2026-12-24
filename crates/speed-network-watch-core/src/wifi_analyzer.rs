//! Pure Wi-Fi frequency/channel mapping, congestion scoring, and safe WLAN profile XML parsing.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::secret::SecretString;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearbyWifi {
    pub ssid: String,
    pub bssid: String,
    pub signal_pct: u32,
    pub rssi_dbm: i32,
    pub freq_khz: u32,
    pub band: String,
    pub channel: u32,
    #[serde(default)]
    pub frequency_mhz: u32,
    #[serde(default)]
    pub phy_standard: String,
    #[serde(default)]
    pub security: String,
    #[serde(default)]
    pub auth_algorithm: String,
    #[serde(default)]
    pub cipher_algorithm: String,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub from_available_list_only: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiScanReport {
    pub networks: Vec<NearbyWifi>,
    pub scan_triggered: bool,
    pub bss_list_available: bool,
    pub status_note: Option<String>,
    pub bss_error_code: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWifiProfile {
    pub interface_guid: String,
    pub interface_description: String,
    pub name: String,
    pub ssid: String,
    pub security: String,
    pub auth_algorithm: String,
    pub cipher_algorithm: String,
    pub has_password: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WifiProfileSecurity {
    pub ssid: Option<String>,
    pub auth_algorithm: String,
    pub cipher_algorithm: String,
    pub security: String,
    pub has_shared_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLoad {
    pub channel: u32,
    pub count: usize,
    pub strongest_pct: u32,
}

/// Converts WLAN center frequency in kHz to `(band_label, channel_number)`.
pub fn freq_khz_to_band_channel(freq_khz: u32) -> (&'static str, u32) {
    let mhz = freq_khz / 1_000;
    if mhz == 2_484 {
        ("2.4 GHz", 14)
    } else if (2_412..=2_472).contains(&mhz) {
        ("2.4 GHz", (mhz - 2_407) / 5)
    } else if (5_170..=5_895).contains(&mhz) {
        ("5 GHz", (mhz - 5_000) / 5)
    } else if mhz == 5_935 {
        ("6 GHz", 2)
    } else if (5_955..=7_115).contains(&mhz) {
        ("6 GHz", (mhz - 5_950) / 5)
    } else {
        ("Other", 0)
    }
}

/// Maps Windows `DOT11_AUTH_ALGORITHM` / profile XML auth tokens to a concise user-facing label.
pub fn format_wifi_security_label(auth: &str, cipher: &str) -> String {
    let a = auth.trim();
    let lower = a.to_ascii_lowercase();
    let base = match lower.as_str() {
        "open" | "802.11 open" => "Open",
        "shared" => "WEP Shared",
        "wpapsk" | "wpa-psk" | "wpa-personal" => "WPA-Personal",
        "wpa" | "wpa-enterprise" => "WPA-Enterprise",
        "wpa2psk" | "wpa2-psk" | "wpa2-personal" => "WPA2-Personal",
        "wpa2" | "wpa2-enterprise" => "WPA2-Enterprise",
        "wpa3sae" | "wpa3-sae" | "wpa3-personal" | "wpa3" => "WPA3-Personal",
        "wpa3ent192" | "wpa3-ent-192" | "wpa3-enterprise" => "WPA3-Enterprise",
        "owe" => "OWE (Enhanced Open)",
        "" => "Unknown",
        _ => a,
    };
    let c = cipher.trim();
    if c.is_empty() || c.eq_ignore_ascii_case("none") || base == "Open" {
        base.to_owned()
    } else {
        format!("{base} ({c})")
    }
}

/// Extracts non-secret metadata (`SSID`, auth, cipher, whether `<sharedKey>` exists) from a
/// Windows WLAN profile XML document without copying `<keyMaterial>`.
pub fn parse_profile_security_summary(xml: &str) -> WifiProfileSecurity {
    let ssid_block = slice_xml_element(xml, "SSID");
    let ssid = ssid_block
        .and_then(|s| slice_xml_element(s, "name"))
        .map(unescape_xml_entities)
        .filter(|s| !s.is_empty());
    let auth_raw = slice_xml_element(xml, "authentication")
        .map(unescape_xml_entities)
        .unwrap_or_default();
    let cipher_raw = slice_xml_element(xml, "encryption")
        .map(unescape_xml_entities)
        .unwrap_or_default();
    let security = format_wifi_security_label(&auth_raw, &cipher_raw);
    let has_shared_key = slice_xml_element(xml, "sharedKey").is_some();
    WifiProfileSecurity {
        ssid,
        auth_algorithm: auth_raw,
        cipher_algorithm: cipher_raw,
        security,
        has_shared_key,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WifiKeyExtractError {
    #[error("Wi-Fi key remained protected by Windows (policy or elevation required)")]
    ProtectedKey,
}

/// Extracts `<sharedKey><keyMaterial>...</keyMaterial></sharedKey>` into a `SecretString`.
///
/// Returns `Ok(None)` when the profile has no shared key (e.g., Open / OWE / Enterprise).
/// Returns `Err(WifiKeyExtractError::ProtectedKey)` if `<protected>true</protected>` is set inside
/// `<sharedKey>`, preventing callers from exposing an encrypted DPAPI hex blob as a passphrase.
pub fn extract_wifi_key_material(xml: &str) -> Result<Option<SecretString>, WifiKeyExtractError> {
    let Some(shared_key) = slice_xml_element(xml, "sharedKey") else {
        return Ok(None);
    };
    if slice_xml_element(shared_key, "protected")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
    {
        return Err(WifiKeyExtractError::ProtectedKey);
    }
    let Some(raw_key) = slice_xml_element(shared_key, "keyMaterial") else {
        return Ok(None);
    };
    let unescaped = Zeroizing::new(unescape_xml_entities(raw_key));
    if unescaped.is_empty() {
        return Ok(None);
    }
    Ok(Some(SecretString::new(unescaped.as_str())))
}

fn slice_xml_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let open_attr = format!("<{tag} ");
    let close = format!("</{tag}>");
    let start_idx = xml.find(&open).map(|i| i + open.len()).or_else(|| {
        let idx = xml.find(&open_attr)?;
        let gt = xml[idx..].find('>')?;
        Some(idx + gt + 1)
    })?;
    let rest = &xml[start_idx..];
    let end_rel = rest.find(&close)?;
    Some(&rest[..end_rel])
}

fn unescape_xml_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.find(';') {
            let entity = &after[1..semi];
            let replacement = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => None,
            };
            if let Some(ch) = replacement {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

pub fn aggregate_channel_load(networks: &[NearbyWifi], band: &str) -> Vec<ChannelLoad> {
    let mut map: BTreeMap<u32, (usize, u32)> = BTreeMap::new();
    for n in networks.iter().filter(|n| n.band == band && n.channel > 0) {
        let entry = map.entry(n.channel).or_insert((0, 0));
        entry.0 += 1;
        entry.1 = entry.1.max(n.signal_pct);
    }
    map.into_iter()
        .map(|(channel, (count, strongest_pct))| ChannelLoad {
            channel,
            count,
            strongest_pct,
        })
        .collect()
}

/// Recommends the least-crowded non-overlapping 2.4 GHz channel (`1`, `6`, or `11`).
pub fn recommend_24ghz_channel(networks: &[NearbyWifi]) -> u32 {
    let mut best_ch = 1u32;
    let mut best_score = u64::MAX;
    for candidate in [1u32, 6, 11] {
        let score: u64 = networks
            .iter()
            .filter(|n| n.band == "2.4 GHz")
            .map(|n| {
                let dist = n.channel.abs_diff(candidate);
                if dist <= 2 {
                    u64::from(n.signal_pct.max(10)) * u64::from(3 - dist)
                } else {
                    0
                }
            })
            .sum();
        if score < best_score {
            best_score = score;
            best_ch = candidate;
        }
    }
    best_ch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_wifi_frequencies_and_recommends_clean_channel() {
        assert_eq!(freq_khz_to_band_channel(2_437_000), ("2.4 GHz", 6));
        assert_eq!(freq_khz_to_band_channel(2_484_000), ("2.4 GHz", 14));
        assert_eq!(freq_khz_to_band_channel(5_180_000), ("5 GHz", 36));
        assert_eq!(freq_khz_to_band_channel(5_935_000), ("6 GHz", 2));
        assert_eq!(freq_khz_to_band_channel(5_955_000), ("6 GHz", 1));
        assert_eq!(freq_khz_to_band_channel(0), ("Other", 0));

        let nets = vec![
            NearbyWifi {
                ssid: "A".to_owned(),
                bssid: "00:00:00:00:00:01".to_owned(),
                signal_pct: 90,
                rssi_dbm: -45,
                freq_khz: 2_412_000,
                band: "2.4 GHz".to_owned(),
                channel: 1,
                frequency_mhz: 2_412,
                phy_standard: "802.11ax (HE / Wi-Fi 6)".to_owned(),
                security: "WPA2-Personal (AES)".to_owned(),
                auth_algorithm: "WPA2-Personal".to_owned(),
                cipher_algorithm: "AES".to_owned(),
                hidden: false,
                from_available_list_only: false,
            },
            NearbyWifi {
                ssid: "B".to_owned(),
                bssid: "00:00:00:00:00:02".to_owned(),
                signal_pct: 80,
                rssi_dbm: -50,
                freq_khz: 2_437_000,
                band: "2.4 GHz".to_owned(),
                channel: 6,
                frequency_mhz: 2_437,
                phy_standard: "802.11n (HT / Wi-Fi 4)".to_owned(),
                security: "WPA2-Personal (AES)".to_owned(),
                auth_algorithm: "WPA2-Personal".to_owned(),
                cipher_algorithm: "AES".to_owned(),
                hidden: false,
                from_available_list_only: false,
            },
        ];
        assert_eq!(recommend_24ghz_channel(&nets), 11);
    }

    #[test]
    fn parses_profile_xml_and_rejects_protected_key_material() {
        let xml = r#"<WLANProfile><name>SampleNet</name><SSIDConfig><SSID><name>Sample&amp;Net</name></SSID></SSIDConfig><MSM><security><authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption></authEncryption><sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>test&amp;key123</keyMaterial></sharedKey></security></MSM></WLANProfile>"#;
        let summary = parse_profile_security_summary(xml);
        assert_eq!(summary.ssid.as_deref(), Some("Sample&Net"));
        assert_eq!(summary.security, "WPA2-Personal (AES)");
        assert!(summary.has_shared_key);

        let key = extract_wifi_key_material(xml)
            .expect("unprotected")
            .expect("present");
        assert_eq!(key.expose(), "test&key123");

        let protected_xml = r#"<WLANProfile><MSM><security><sharedKey><protected>true</protected><keyMaterial>010203AABB</keyMaterial></sharedKey></security></MSM></WLANProfile>"#;
        assert!(extract_wifi_key_material(protected_xml).is_err());

        let open_xml = r#"<WLANProfile><MSM><security><authEncryption><authentication>open</authentication><encryption>none</encryption></authEncryption></security></MSM></WLANProfile>"#;
        assert!(extract_wifi_key_material(open_xml).expect("open").is_none());
    }
}
