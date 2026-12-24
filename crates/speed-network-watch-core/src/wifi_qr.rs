//! `WIFI:` QR payload generator (ZXing de-facto standard).
//!
//! SECURITY: the returned String contains the plaintext password. Never log it, never write
//! it to disk or history, and drop it promptly after rendering/copying.

#![forbid(unsafe_code)]

use super::secret::SecretString;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSecurity {
    Open,
    Wep,
    Wpa,
}

pub fn wifi_qr_payload(
    ssid: &str,
    password: Option<&SecretString>,
    security: WifiSecurity,
    hidden: bool,
) -> String {
    let ssid_esc = escape_field(ssid);
    let hidden_str = if hidden { "true" } else { "false" };
    match security {
        WifiSecurity::Open => format!("WIFI:T:nopass;S:{ssid_esc};H:{hidden_str};;"),
        WifiSecurity::Wep => {
            let pass_esc = password
                .map(|p| escape_field(p.expose()))
                .unwrap_or_default();
            format!("WIFI:T:WEP;S:{ssid_esc};P:{pass_esc};H:{hidden_str};;")
        }
        WifiSecurity::Wpa => {
            let pass_esc = password
                .map(|p| escape_field(p.expose()))
                .unwrap_or_default();
            format!("WIFI:T:WPA;S:{ssid_esc};P:{pass_esc};H:{hidden_str};;")
        }
    }
}

/// Escapes special characters per ZXing Wi-Fi schema. Backslash MUST be escaped first
/// so that subsequent escaping does not double-escape newly inserted backslashes.
pub fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_special_characters_once() {
        assert_eq!(escape_field(r#"a\b;c,d:e\"f"#), r#"a\\b\;c\,d\:e\\\"f"#);
        let pass = SecretString::new("p@ss;word,with:colon\\");
        let payload = wifi_qr_payload("Home;Net", Some(&pass), WifiSecurity::Wpa, false);
        assert_eq!(
            payload,
            r"WIFI:T:WPA;S:Home\;Net;P:p@ss\;word\,with\:colon\\;H:false;;"
        );
    }

    #[test]
    fn open_network_omits_password() {
        assert_eq!(
            wifi_qr_payload("Guest", None, WifiSecurity::Open, true),
            "WIFI:T:nopass;S:Guest;H:true;;"
        );
    }
}
