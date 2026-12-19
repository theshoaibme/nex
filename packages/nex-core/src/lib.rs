use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Role-based access control levels enforced by the cluster leader/root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRole {
    Admin,
    Operator,
    Worker,
    StorageOnly,
}

/// Configurable operational profile controlling resource aggressiveness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationalMode {
    Eco,
    Balanced,
    Turbo,
    RamFocus,
    GpuFocus,
}

/// Hardware and resource capabilities advertised by a node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSpec {
    pub cpu_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub gpu_name: Option<String>,
    pub vram_mb: u64,
}

/// Hardware form factor or cloud runtime category of a Nex node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Laptop,
    #[default]
    Pc,
    Cloud,
}

/// Thermal and health state used for proactive workload throttling/migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    Healthy,
    WarmThrottled,
    OverheatedDraining,
}

/// Snapshot of a connected node in the Nex mesh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSnapshot {
    pub node_id: String,
    pub display_name: Option<String>,
    pub device_type: DeviceKind,
    pub cloud_provider: Option<String>,
    pub auto_control: bool,
    pub cpu_quota_pct: u8,
    pub ram_quota_mb: Option<u64>,
    pub os_name: String,
    pub io_backend: String,
    pub gpu_backend: String,
    pub role: NodeRole,
    pub mode: OperationalMode,
    pub resources: ResourceSpec,
    pub max_temp_celsius: Option<f32>,
    pub health: HealthStatus,
}

/// Patch payload for updating a node's configuration from CLI or UI dialog.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeUpdate {
    pub display_name: Option<String>,
    pub device_type: Option<DeviceKind>,
    pub cloud_provider: Option<Option<String>>,
    pub auto_control: Option<bool>,
    pub cpu_quota_pct: Option<u8>,
    pub ram_quota_mb: Option<Option<u64>>,
    pub role: Option<NodeRole>,
    pub mode: Option<OperationalMode>,
}

/// Live peer metadata advertised over discovery / mesh sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerInfo {
    pub node_id: String,
    pub quic_addr: String,
    pub snapshot: NodeSnapshot,
    pub last_seen_unix: u64,
}

/// In-memory peer registry with TTL expiry.
#[derive(Debug, Default, Clone)]
pub struct PeerRegistry {
    peers: HashMap<String, PeerInfo>,
    ttl_secs: u64,
}

impl PeerRegistry {
    pub fn new(ttl_secs: u64) -> Self {
        Self {
            peers: HashMap::new(),
            ttl_secs,
        }
    }

    pub fn upsert(&mut self, peer: PeerInfo) {
        self.peers.insert(peer.node_id.clone(), peer);
    }

    pub fn remove(&mut self, node_id: &str) {
        self.peers.remove(node_id);
    }

    pub fn get(&self, node_id: &str) -> Option<&PeerInfo> {
        self.peers.get(node_id)
    }

    pub fn list(&self) -> Vec<PeerInfo> {
        self.peers.values().cloned().collect()
    }

    pub fn snapshots(&self) -> Vec<NodeSnapshot> {
        self.peers.values().map(|p| p.snapshot.clone()).collect()
    }

    /// Drops peers that have not been seen within `ttl_secs`.
    pub fn expire_stale(&mut self, now_unix: u64) -> Vec<String> {
        let ttl = self.ttl_secs;
        let stale: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, p)| now_unix.saturating_sub(p.last_seen_unix) > ttl)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale {
            self.peers.remove(id);
        }
        stale
    }

    pub fn len(&self) -> usize {
        self.peers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }
}

/// Wire protocol messages for LAN discovery and mesh control.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WireMessage {
    Announce {
        peer: PeerInfo,
    },
    PinOffer {
        code: String,
        host_node_id: String,
        quic_addr: String,
        expires_at_unix: u64,
    },
    PinRedeem {
        code: String,
        guest: PeerInfo,
    },
    Admit {
        host_node_id: String,
        session_key: [u8; 32],
        quic_addr: String,
        peers: Vec<PeerInfo>,
    },
    AdmitReject {
        reason: String,
    },
    Heartbeat {
        peer: PeerInfo,
    },
    PeerList {
        peers: Vec<PeerInfo>,
    },
}

/// Daemon control-plane requests (local IPC).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlRequest {
    CreatePin { ttl_secs: u64 },
    Status,
    Stop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlResponse {
    PinCreated {
        code: String,
        expires_at_unix: u64,
    },
    Status {
        node_id: String,
        quic_addr: String,
        discovery_addr: String,
        peers: Vec<PeerInfo>,
        active_pin: Option<String>,
    },
    Ok,
    Err { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonEndpoints {
    pub node_id: String,
    pub control_addr: String,
    pub quic_addr: String,
    pub discovery_addr: String,
}

#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid identity file")]
    Invalid,
}

/// Resolves `$NEX_HOME` or `~/.nex`.
pub fn nex_home() -> PathBuf {
    if let Ok(custom) = std::env::var("NEX_HOME") {
        return PathBuf::from(custom);
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".nex")
}

pub fn ensure_nex_home() -> std::io::Result<PathBuf> {
    let home = nex_home();
    fs::create_dir_all(&home)?;
    Ok(home)
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn daemon_meta_path(home: &Path) -> PathBuf {
    home.join("daemon.json")
}

pub fn write_daemon_meta(home: &Path, meta: &DaemonEndpoints) -> std::io::Result<()> {
    let path = daemon_meta_path(home);
    let json = serde_json_lite(meta);
    fs::write(path, json)
}

pub fn read_daemon_meta(home: &Path) -> std::io::Result<Option<DaemonEndpoints>> {
    let path = daemon_meta_path(home);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read_to_string(path)?;
    Ok(parse_daemon_meta(&bytes))
}

pub fn clear_daemon_meta(home: &Path) -> std::io::Result<()> {
    let path = daemon_meta_path(home);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn serde_json_lite(meta: &DaemonEndpoints) -> String {
    // Minimal JSON without pulling serde_json into core — enough for CLI/tests.
    format!(
        "{{\"node_id\":\"{}\",\"control_addr\":\"{}\",\"quic_addr\":\"{}\",\"discovery_addr\":\"{}\"}}",
        escape_json(&meta.node_id),
        escape_json(&meta.control_addr),
        escape_json(&meta.quic_addr),
        escape_json(&meta.discovery_addr)
    )
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn parse_daemon_meta(raw: &str) -> Option<DaemonEndpoints> {
    let node_id = extract_json_string(raw, "node_id")?;
    let control_addr = extract_json_string(raw, "control_addr")?;
    let quic_addr = extract_json_string(raw, "quic_addr")?;
    let discovery_addr = extract_json_string(raw, "discovery_addr")?;
    Some(DaemonEndpoints {
        node_id,
        control_addr,
        quic_addr,
        discovery_addr,
    })
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = raw.find(&needle)? + needle.len();
    let rest = &raw[start..];
    let end = rest.find('"')?;
    Some(rest[..end].replace("\\\"", "\"").replace("\\\\", "\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_expires_stale_peers() {
        let mut reg = PeerRegistry::new(10);
        let snap = NodeSnapshot {
            node_id: "a".into(),
            display_name: Some("Node A".into()),
            device_type: DeviceKind::Pc,
            cloud_provider: None,
            auto_control: true,
            cpu_quota_pct: 100,
            ram_quota_mb: None,
            os_name: "macOS".into(),
            io_backend: "kqueue".into(),
            gpu_backend: "Metal".into(),
            role: NodeRole::Worker,
            mode: OperationalMode::Balanced,
            resources: ResourceSpec {
                cpu_cores: 4,
                total_ram_mb: 8192,
                available_ram_mb: 4096,
                gpu_name: None,
                vram_mb: 0,
            },
            max_temp_celsius: Some(50.0),
            health: HealthStatus::Healthy,
        };
        reg.upsert(PeerInfo {
            node_id: "a".into(),
            quic_addr: "127.0.0.1:1".into(),
            snapshot: snap,
            last_seen_unix: 100,
        });
        assert_eq!(reg.expire_stale(105).len(), 0);
        assert_eq!(reg.expire_stale(120), vec!["a".to_string()]);
        assert!(reg.is_empty());
    }

    #[test]
    fn daemon_meta_roundtrip() {
        let dir = std::env::temp_dir().join("nex_core_meta_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let meta = DaemonEndpoints {
            node_id: "n1".into(),
            control_addr: "127.0.0.1:9".into(),
            quic_addr: "127.0.0.1:10".into(),
            discovery_addr: "127.0.0.1:11".into(),
        };
        write_daemon_meta(&dir, &meta).unwrap();
        let loaded = read_daemon_meta(&dir).unwrap().unwrap();
        assert_eq!(loaded.node_id, "n1");
        assert_eq!(loaded.quic_addr, "127.0.0.1:10");
        let _ = fs::remove_dir_all(&dir);
    }
}
