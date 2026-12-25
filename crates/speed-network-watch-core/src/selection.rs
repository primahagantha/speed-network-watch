//! Pure adapter selection (Auto / Manual / All) with explicit fallback reporting and
//! double-count prevention when VPN or virtual interfaces coexist with physical NICs.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use super::adapter::{AdapterKind, AdapterSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AdapterMode {
    #[default]
    Auto,
    Manual,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterSelectionConfig {
    pub mode: AdapterMode,
    pub manual_adapter_id: Option<String>,
    pub exclude_vpn: bool,
    pub exclude_virtual: bool,
}

impl Default for AdapterSelectionConfig {
    fn default() -> Self {
        Self {
            mode: AdapterMode::Auto,
            manual_adapter_id: None,
            exclude_vpn: true,
            exclude_virtual: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionResult {
    pub selected_ids: Vec<String>,
    pub mode_used: AdapterMode,
    /// True when Manual target was unavailable/filtered and Auto was substituted.
    /// UI MUST surface this (status badge) so the user never watches an unintended NIC silently.
    pub fell_back: bool,
    pub empty_reason: Option<&'static str>,
}

pub fn resolve_selection(
    config: &AdapterSelectionConfig,
    adapters: &[AdapterSnapshot],
) -> SelectionResult {
    let eligible: Vec<&AdapterSnapshot> = adapters
        .iter()
        .filter(|a| is_eligible(a, config.exclude_vpn, config.exclude_virtual))
        .collect();

    match config.mode {
        AdapterMode::All => {
            let mut ids: Vec<String> = eligible.iter().map(|a| a.id.clone()).collect();
            ids.sort();
            ids.dedup();
            let empty_reason = if ids.is_empty() {
                Some("no_eligible_adapters")
            } else {
                None
            };
            SelectionResult {
                selected_ids: ids,
                mode_used: AdapterMode::All,
                fell_back: false,
                empty_reason,
            }
        }
        AdapterMode::Manual => {
            if let Some(wanted) = &config.manual_adapter_id {
                // Honor an explicit user pick for any live non-loopback interface (e.g. Wi-Fi while
                // Ethernet holds the default route, or a specific VPN/virtual adapter).
                if adapters
                    .iter()
                    .any(|a| &a.id == wanted && a.is_up && a.kind != AdapterKind::Loopback)
                {
                    return SelectionResult {
                        selected_ids: vec![wanted.clone()],
                        mode_used: AdapterMode::Manual,
                        fell_back: false,
                        empty_reason: None,
                    };
                }
            }
            let auto = auto_pick(&eligible);
            SelectionResult {
                selected_ids: auto,
                mode_used: AdapterMode::Auto,
                fell_back: true,
                empty_reason: None,
            }
        }
        AdapterMode::Auto => SelectionResult {
            selected_ids: auto_pick(&eligible),
            mode_used: AdapterMode::Auto,
            fell_back: false,
            empty_reason: None,
        },
    }
}

fn is_eligible(adapter: &AdapterSnapshot, exclude_vpn: bool, exclude_virtual: bool) -> bool {
    if !adapter.is_up || adapter.kind == AdapterKind::Loopback {
        return false;
    }
    if exclude_vpn && adapter.kind == AdapterKind::Vpn {
        return false;
    }
    if exclude_virtual
        && matches!(
            adapter.kind,
            AdapterKind::Virtual | AdapterKind::Tunnel | AdapterKind::FilterDriver
        )
    {
        return false;
    }
    true
}

fn auto_pick(eligible: &[&AdapterSnapshot]) -> Vec<String> {
    let mut sorted = eligible.to_vec();
    sorted.sort_by(|a, b| {
        b.is_default_route
            .cmp(&a.is_default_route)
            .then_with(|| {
                b.kind
                    .is_physical_transport()
                    .cmp(&a.kind.is_physical_transport())
            })
            .then_with(|| b.link_speed_bps.cmp(&a.link_speed_bps))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    sorted
        .first()
        .map(|a| vec![a.id.clone()])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nic(id: &str, kind: AdapterKind, up: bool, def_route: bool) -> AdapterSnapshot {
        AdapterSnapshot {
            id: id.to_owned(),
            index: 1,
            name: id.to_owned(),
            description: String::new(),
            kind,
            is_up: up,
            link_speed_bps: 1_000_000_000,
            rx_bytes: 0,
            tx_bytes: 0,
            mac: None,
            is_default_route: def_route,
        }
    }

    #[test]
    fn all_mode_excludes_vpn_by_default_to_prevent_double_count() {
        let list = vec![
            nic("eth", AdapterKind::Ethernet, true, true),
            nic("vpn", AdapterKind::Vpn, true, false),
            nic("hyperv", AdapterKind::Virtual, true, false),
            nic("loop", AdapterKind::Loopback, true, false),
        ];
        let out = resolve_selection(
            &AdapterSelectionConfig {
                mode: AdapterMode::All,
                ..Default::default()
            },
            &list,
        );
        assert_eq!(out.selected_ids, vec!["eth"]);
        assert!(!out.fell_back);
    }

    #[test]
    fn manual_falls_back_explicitly_when_adapter_disappears() {
        let list = vec![nic("wifi", AdapterKind::WiFi, true, true)];
        let out = resolve_selection(
            &AdapterSelectionConfig {
                mode: AdapterMode::Manual,
                manual_adapter_id: Some("unplugged".to_owned()),
                ..Default::default()
            },
            &list,
        );
        assert_eq!(out.selected_ids, vec!["wifi"]);
        assert!(out.fell_back);
        assert_eq!(out.mode_used, AdapterMode::Auto);
    }

    #[test]
    fn manual_explicit_selection_tracks_wifi_even_when_ethernet_is_default() {
        let list = vec![
            nic("eth", AdapterKind::Ethernet, true, true),
            nic("wifi", AdapterKind::WiFi, true, false),
            nic("vpn", AdapterKind::Vpn, true, false),
        ];
        let out_wifi = resolve_selection(
            &AdapterSelectionConfig {
                mode: AdapterMode::Manual,
                manual_adapter_id: Some("wifi".to_owned()),
                ..Default::default()
            },
            &list,
        );
        assert_eq!(out_wifi.selected_ids, vec!["wifi"]);
        assert!(!out_wifi.fell_back);
        assert_eq!(out_wifi.mode_used, AdapterMode::Manual);

        let out_vpn = resolve_selection(
            &AdapterSelectionConfig {
                mode: AdapterMode::Manual,
                manual_adapter_id: Some("vpn".to_owned()),
                exclude_vpn: true,
                ..Default::default()
            },
            &list,
        );
        assert_eq!(out_vpn.selected_ids, vec!["vpn"]);
        assert!(!out_vpn.fell_back);
    }

    #[test]
    fn auto_prefers_default_route_over_faster_non_default() {
        let mut list = vec![
            nic("fast10g", AdapterKind::Ethernet, true, false),
            nic("wifi", AdapterKind::WiFi, true, true),
        ];
        list[0].link_speed_bps = 10_000_000_000;
        list[1].link_speed_bps = 600_000_000;
        let out = resolve_selection(&AdapterSelectionConfig::default(), &list);
        assert_eq!(out.selected_ids, vec!["wifi"]);
    }
}
