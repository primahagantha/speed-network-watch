//! Pure domain types for LAN neighbor scanning and compact offline IEEE OUI vendor lookup.

#![forbid(unsafe_code)]

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanDevice {
    pub ip: String,
    pub mac: String,
    pub vendor: String,
    pub state: String,
    pub is_new: bool,
}

/// Curated offline OUI prefix table (zero network requests, zero large database bloat).
const OUI_TABLE: &[(&str, &str)] = &[
    ("00:0C:29", "VMware"),
    ("00:15:5D", "Microsoft Hyper-V"),
    ("00:1A:11", "Google"),
    ("00:1B:63", "Apple"),
    ("00:1E:C2", "Apple"),
    ("00:25:00", "Apple"),
    ("00:50:56", "VMware"),
    ("00:E0:4C", "Realtek"),
    ("04:D9:F5", "ASUS"),
    ("08:00:27", "VirtualBox"),
    ("0C:80:63", "TP-Link"),
    ("10:FE:ED", "TP-Link"),
    ("14:CC:20", "TP-Link"),
    ("18:E8:29", "Ubiquiti"),
    ("24:0A:C4", "Espressif"),
    ("28:6C:07", "Xiaomi"),
    ("2C:F0:5D", "Micro-Star"),
    ("30:AE:A4", "Espressif"),
    ("34:97:F6", "ASUS"),
    ("3C:5A:B4", "Google"),
    ("40:8D:5C", "Giga-Byte"),
    ("44:D9:E7", "Ubiquiti"),
    ("4C:5E:0C", "MikroTik"),
    ("50:C7:BF", "TP-Link"),
    ("54:B8:0A", "Netgear"),
    ("60:A4:4C", "ASUS"),
    ("64:16:66", "Google"),
    ("70:85:C2", "ASRock"),
    ("74:DA:38", "Edimax"),
    ("78:8A:20", "Ubiquiti"),
    ("84:D8:1B", "TP-Link"),
    ("8C:85:90", "Apple"),
    ("98:DA:C4", "TP-Link"),
    ("A0:36:9F", "Intel"),
    ("A4:5E:60", "Apple"),
    ("B0:BE:76", "TP-Link"),
    ("B8:27:EB", "Raspberry Pi"),
    ("BC:EE:7B", "ASUS"),
    ("C4:AD:34", "MikroTik"),
    ("D8:3A:DD", "Raspberry Pi"),
    ("DC:A6:32", "Raspberry Pi"),
    ("E4:5F:01", "Raspberry Pi"),
    ("F0:9F:C2", "Ubiquiti"),
    ("FC:EC:DA", "Ubiquiti"),
];

pub fn lookup_oui_vendor(mac: &str) -> &'static str {
    let normalized = mac.trim().replace('-', ":").to_ascii_uppercase();
    if normalized.len() < 8 {
        return "Tidak diketahui";
    }
    if let Ok(first) = u8::from_str_radix(&normalized[0..2], 16) {
        if (first & 0x02) != 0 && (first & 0x01) == 0 {
            return "Private / Randomized MAC";
        }
    }
    let prefix = &normalized[..8];
    OUI_TABLE
        .iter()
        .find(|(p, _)| *p == prefix)
        .map(|(_, v)| *v)
        .unwrap_or("Tidak diketahui")
}

/// Flags devices whose MAC address has not been observed in `known_macs`.
pub fn mark_new_devices(devices: &mut [LanDevice], known_macs: &HashSet<String>) {
    for dev in devices {
        let key = dev.mac.to_ascii_uppercase();
        dev.is_new = !known_macs.is_empty() && !known_macs.contains(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_known_randomized_and_unknown_macs() {
        assert_eq!(lookup_oui_vendor("b8:27:eb:00:00:01"), "Raspberry Pi");
        assert_eq!(lookup_oui_vendor("50-C7-BF-11-22-33"), "TP-Link");
        assert_eq!(
            lookup_oui_vendor("02:11:22:33:44:55"),
            "Private / Randomized MAC"
        );
        assert_eq!(lookup_oui_vendor("00:11:22:33:44:55"), "Tidak diketahui");
    }
}
