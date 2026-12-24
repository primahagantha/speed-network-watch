//! Pure Wi-Fi frequency/channel mapping and congestion scoring.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearbyWifi {
    pub ssid: String,
    pub bssid: String,
    pub signal_pct: u32,
    pub rssi_dbm: i32,
    pub freq_khz: u32,
    pub band: String,
    pub channel: u32,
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
    } else if (5_180..=5_885).contains(&mhz) {
        ("5 GHz", (mhz - 5_000) / 5)
    } else if (5_955..=7_115).contains(&mhz) {
        ("6 GHz", (mhz - 5_950) / 5)
    } else {
        ("Lainnya", 0)
    }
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
        assert_eq!(freq_khz_to_band_channel(5_180_000), ("5 GHz", 36));
        assert_eq!(freq_khz_to_band_channel(5_955_000), ("6 GHz", 1));

        let nets = vec![
            NearbyWifi {
                ssid: "A".to_owned(),
                bssid: "00:00:00:00:00:01".to_owned(),
                signal_pct: 90,
                rssi_dbm: -45,
                freq_khz: 2_412_000,
                band: "2.4 GHz".to_owned(),
                channel: 1,
            },
            NearbyWifi {
                ssid: "B".to_owned(),
                bssid: "00:00:00:00:00:02".to_owned(),
                signal_pct: 80,
                rssi_dbm: -50,
                freq_khz: 2_437_000,
                band: "2.4 GHz".to_owned(),
                channel: 6,
            },
        ];
        assert_eq!(recommend_24ghz_channel(&nets), 11);
    }
}
