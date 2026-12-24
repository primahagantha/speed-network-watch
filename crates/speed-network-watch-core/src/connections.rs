//! Pure domain types and filters for active TCP/UDP network connections.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SocketProto {
    Tcp,
    Tcp6,
    Udp,
    Udp6,
}

impl SocketProto {
    pub fn label(self) -> &'static str {
        match self {
            SocketProto::Tcp => "TCP",
            SocketProto::Tcp6 => "TCP6",
            SocketProto::Udp => "UDP",
            SocketProto::Udp6 => "UDP6",
        }
    }

    pub fn is_tcp(self) -> bool {
        matches!(self, SocketProto::Tcp | SocketProto::Tcp6)
    }

    pub fn is_udp(self) -> bool {
        matches!(self, SocketProto::Udp | SocketProto::Udp6)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TcpState {
    Closed,
    Listen,
    SynSent,
    SynRcvd,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
    DeleteTcb,
    Unknown,
}

impl TcpState {
    /// Maps Win32 `MIB_TCP_STATE` numeric codes (`1..=12`) cleanly.
    pub fn from_mib(raw: u32) -> Self {
        match raw {
            1 => Self::Closed,
            2 => Self::Listen,
            3 => Self::SynSent,
            4 => Self::SynRcvd,
            5 => Self::Established,
            6 => Self::FinWait1,
            7 => Self::FinWait2,
            8 => Self::CloseWait,
            9 => Self::Closing,
            10 => Self::LastAck,
            11 => Self::TimeWait,
            12 => Self::DeleteTcb,
            _ => Self::Unknown,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Established => "Terhubung",
            Self::Listen => "Menunggu",
            Self::TimeWait => "Menutup",
            Self::CloseWait => "Hampir tutup",
            Self::SynSent | Self::SynRcvd => "Menyambung",
            Self::FinWait1 | Self::FinWait2 | Self::Closing | Self::LastAck => "Mengakhiri",
            Self::Closed | Self::DeleteTcb => "Tertutup",
            Self::Unknown => "-",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Established => "Established",
            Self::Listen => "Listening",
            Self::TimeWait => "Time wait",
            Self::CloseWait => "Close wait",
            Self::SynSent | Self::SynRcvd => "Connecting",
            Self::FinWait1 | Self::FinWait2 | Self::Closing | Self::LastAck => "Closing",
            Self::Closed | Self::DeleteTcb => "Closed",
            Self::Unknown => "-",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocketEntry {
    pub proto: SocketProto,
    pub pid: u32,
    pub process_name: String,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: Option<TcpState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionFilter {
    #[default]
    All,
    TcpOnly,
    UdpOnly,
    EstablishedOnly,
}

impl SocketEntry {
    pub fn matches(&self, filter: ConnectionFilter) -> bool {
        match filter {
            ConnectionFilter::All => true,
            ConnectionFilter::TcpOnly => self.proto.is_tcp(),
            ConnectionFilter::UdpOnly => self.proto.is_udp(),
            ConnectionFilter::EstablishedOnly => self.state == Some(TcpState::Established),
        }
    }

    pub fn local_endpoint(&self) -> String {
        if self.local_addr.contains(':') {
            format!("[{}]:{}", self.local_addr, self.local_port)
        } else {
            format!("{}:{}", self.local_addr, self.local_port)
        }
    }

    pub fn remote_endpoint(&self) -> String {
        if self.proto.is_udp() && (self.remote_addr == "0.0.0.0" || self.remote_addr == "::") {
            return "*".to_owned();
        }
        if self.remote_addr.contains(':') {
            format!("[{}]:{}", self.remote_addr, self.remote_port)
        } else {
            format!("{}:{}", self.remote_addr, self.remote_port)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_tcp_udp_and_established_entries() {
        let tcp_est = SocketEntry {
            proto: SocketProto::Tcp,
            pid: 42,
            process_name: "browser.exe".to_owned(),
            local_addr: "192.0.2.10".to_owned(),
            local_port: 54321,
            remote_addr: "198.51.100.5".to_owned(),
            remote_port: 443,
            state: Some(TcpState::from_mib(5)),
        };
        let udp = SocketEntry {
            proto: SocketProto::Udp,
            pid: 99,
            process_name: "dns.exe".to_owned(),
            local_addr: "0.0.0.0".to_owned(),
            local_port: 5353,
            remote_addr: "0.0.0.0".to_owned(),
            remote_port: 0,
            state: None,
        };
        assert!(tcp_est.matches(ConnectionFilter::TcpOnly));
        assert!(tcp_est.matches(ConnectionFilter::EstablishedOnly));
        assert!(!tcp_est.matches(ConnectionFilter::UdpOnly));
        assert!(udp.matches(ConnectionFilter::UdpOnly));
        assert!(!udp.matches(ConnectionFilter::EstablishedOnly));
        assert_eq!(udp.remote_endpoint(), "*");
    }
}
