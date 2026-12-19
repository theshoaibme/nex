use anyhow::Result;
use nex_core::{
    now_unix, DeviceKind, HealthStatus, NodeRole, NodeSnapshot, NodeUpdate, OperationalMode,
    PeerInfo, ResourceSpec,
};
use nex_net::MeshDaemon;
use nex_sec::{issue_token, verify_token};
use nex_store::{LocalCasStore, StorageBackend};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct HttpState {
    pub daemon: Arc<MeshDaemon>,
    pub home: PathBuf,
    pub http_addr: SocketAddr,
    pub storage_auto_sync: Arc<RwLock<bool>>,
    pub issued_tokens: Arc<RwLock<Vec<IssuedTokenInfo>>>,
}

#[derive(Clone, Serialize)]
pub struct IssuedTokenInfo {
    pub subject: String,
    pub role: NodeRole,
    pub scope: String,
    pub expires_at_unix: u64,
    pub mac_hex: String,
    pub verified: bool,
}

#[derive(Serialize)]
struct StatusPayload {
    node_id: String,
    quic_addr: String,
    discovery_addr: String,
    http_addr: String,
    active_pin: Option<String>,
    pin_expires_at_unix: Option<u64>,
    local: NodeSnapshot,
    peers: Vec<PeerInfo>,
}

#[derive(Deserialize)]
struct CreatePinBody {
    ttl_secs: Option<u64>,
}

#[derive(Deserialize)]
struct ConnectNodeBody {
    name: String,
    device_type: DeviceKind,
    cloud_provider: Option<String>,
    address: Option<String>,
    pin: Option<String>,
    role: Option<NodeRole>,
    mode: Option<OperationalMode>,
    auto_control: Option<bool>,
    cpu_cores: Option<usize>,
    ram_total_gb: Option<u64>,
}

#[derive(Deserialize)]
struct StoragePostBody {
    auto_sync: Option<bool>,
    data: Option<String>,
}

#[derive(Deserialize)]
struct TokenPostBody {
    subject: Option<String>,
    role: Option<NodeRole>,
    scope: Option<String>,
    ttl_secs: Option<u64>,
}

pub async fn start_http_server(
    bind_addr: SocketAddr,
    daemon: Arc<MeshDaemon>,
    home: PathBuf,
) -> Result<SocketAddr> {
    let listener = TcpListener::bind(bind_addr).await?;
    let actual_addr = listener.local_addr()?;
    let state = HttpState {
        daemon,
        home,
        http_addr: actual_addr,
        storage_auto_sync: Arc::new(RwLock::new(true)),
        issued_tokens: Arc::new(RwLock::new(Vec::new())),
    };

    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let st = state.clone();
            tokio::spawn(async move {
                let _ = handle_connection(stream, st).await;
            });
        }
    });

    Ok(actual_addr)
}

async fn handle_connection(mut stream: TcpStream, state: HttpState) -> Result<()> {
    let mut buf = vec![0u8; 65536];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Ok(());
    }
    let raw = String::from_utf8_lossy(&buf[..n]);
    let mut lines = raw.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    if method == "OPTIONS" {
        return write_response(&mut stream, "204 No Content", "").await;
    }

    let body_str = raw.split("\r\n\r\n").nth(1).unwrap_or("").trim();

    let (status, json) = match (method, path) {
        ("GET", "/api/status") => {
            let (pin, pin_exp) = match state.daemon.active_pin_info().await {
                Some((c, e)) => (Some(c), Some(e)),
                None => (None, None),
            };
            let payload = StatusPayload {
                node_id: state.daemon.node_id().await,
                quic_addr: state.daemon.quic_addr().await.to_string(),
                discovery_addr: state.daemon.discovery_addr().await.to_string(),
                http_addr: state.http_addr.to_string(),
                active_pin: pin,
                pin_expires_at_unix: pin_exp,
                local: state.daemon.local_snapshot().await,
                peers: state.daemon.peers().await,
            };
            ("200 OK", serde_json::to_string(&payload)?)
        }
        ("POST", "/api/pin") => {
            let ttl = serde_json::from_str::<CreatePinBody>(body_str)
                .ok()
                .and_then(|b| b.ttl_secs)
                .unwrap_or(300);
            let (code, expires_at_unix) = state.daemon.create_pin(ttl).await?;
            (
                "200 OK",
                serde_json::json!({ "code": code, "expires_at_unix": expires_at_unix }).to_string(),
            )
        }
        ("POST", "/api/nodes") => match serde_json::from_str::<ConnectNodeBody>(body_str) {
            Ok(req) => {
                if let Some(pin) = req.pin.as_deref().filter(|s| !s.is_empty()) {
                    if let Some((active, _)) = state.daemon.active_pin_info().await {
                        if pin != active {
                            return write_response(
                                &mut stream,
                                "400 Bad Request",
                                &serde_json::json!({ "error": "Invalid Share Pin" }).to_string(),
                            )
                            .await;
                        }
                    }
                }
                let node_id = format!(
                    "{}-{}",
                    match req.device_type {
                        DeviceKind::Cloud => "cloud",
                        DeviceKind::Laptop => "laptop",
                        DeviceKind::Pc => "pc",
                    },
                    &hex::encode(&blake3::hash(format!("{}-{}", req.name, now_unix()).as_bytes()).as_bytes()[..4])
                );
                let ram_mb = req.ram_total_gb.unwrap_or(match req.device_type {
                    DeviceKind::Cloud => 16,
                    DeviceKind::Pc => 64,
                    DeviceKind::Laptop => 32,
                }) * 1024;
                let fallback_addr = state.daemon.discovery_addr().await.to_string();
                let peer = PeerInfo {
                    node_id: node_id.clone(),
                    quic_addr: req
                        .address
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(fallback_addr),
                    snapshot: NodeSnapshot {
                        node_id: node_id.clone(),
                        display_name: Some(req.name.trim().to_string()),
                        device_type: req.device_type,
                        cloud_provider: req.cloud_provider.filter(|s| !s.trim().is_empty()),
                        auto_control: req.auto_control.unwrap_or(true),
                        cpu_quota_pct: 100,
                        ram_quota_mb: None,
                        os_name: if req.device_type == DeviceKind::Cloud {
                            "Linux (Cloud)".into()
                        } else {
                            "Remote".into()
                        },
                        io_backend: if req.device_type == DeviceKind::Cloud {
                            "io_uring".into()
                        } else {
                            "quic".into()
                        },
                        gpu_backend: if req.device_type == DeviceKind::Cloud {
                            "CUDA".into()
                        } else {
                            "Auto".into()
                        },
                        role: req.role.unwrap_or(NodeRole::Worker),
                        mode: req.mode.unwrap_or(OperationalMode::Balanced),
                        resources: ResourceSpec {
                            cpu_cores: req.cpu_cores.unwrap_or(if req.device_type == DeviceKind::Cloud { 8 } else { 4 }),
                            total_ram_mb: ram_mb,
                            available_ram_mb: (ram_mb as f64 * 0.78) as u64,
                            gpu_name: if req.device_type == DeviceKind::Cloud {
                                Some("Cloud GPU".into())
                            } else {
                                None
                            },
                            vram_mb: if req.device_type == DeviceKind::Cloud { 16384 } else { 0 },
                        },
                        max_temp_celsius: Some(54.0),
                        health: HealthStatus::Healthy,
                    },
                    last_seen_unix: now_unix(),
                };
                state.daemon.upsert_peer(peer.clone()).await;
                ("200 OK", serde_json::to_string(&peer)?)
            }
            Err(e) => (
                "400 Bad Request",
                serde_json::json!({ "error": format!("invalid body: {e}") }).to_string(),
            ),
        },
        ("PATCH", p) if p.starts_with("/api/nodes/") => {
            let id = p.trim_start_matches("/api/nodes/");
            match serde_json::from_str::<NodeUpdate>(body_str) {
                Ok(patch) => match state.daemon.update_node(id, patch).await {
                    Some(updated) => ("200 OK", serde_json::to_string(&updated)?),
                    None => (
                        "404 Not Found",
                        serde_json::json!({ "error": "node not found" }).to_string(),
                    ),
                },
                Err(e) => (
                    "400 Bad Request",
                    serde_json::json!({ "error": format!("invalid patch: {e}") }).to_string(),
                ),
            }
        }
        ("DELETE", p) if p.starts_with("/api/nodes/") => {
            let id = p.trim_start_matches("/api/nodes/");
            if state.daemon.remove_peer(id).await {
                ("200 OK", serde_json::json!({ "removed": id }).to_string())
            } else {
                (
                    "404 Not Found",
                    serde_json::json!({ "error": "peer not found" }).to_string(),
                )
            }
        }
        ("GET", "/api/storage") => {
            let store_dir = state.home.join("store");
            let mut chunk_count = 0usize;
            let mut total_bytes = 0u64;
            if let Ok(entries) = std::fs::read_dir(&store_dir) {
                for entry in entries.flatten() {
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_file() {
                            chunk_count += 1;
                            total_bytes += meta.len();
                        }
                    }
                }
            }
            let auto_sync = *state.storage_auto_sync.read().await;
            (
                "200 OK",
                serde_json::json!({
                    "store_path": store_dir.to_string_lossy(),
                    "chunk_count": chunk_count,
                    "total_bytes": total_bytes,
                    "auto_sync": auto_sync,
                    "cipher": "AES-256-GCM / BLAKE3",
                    "backends": [
                        { "name": "Local CAS", "cipher": "AES-256-GCM", "status": "Active" },
                        {
                            "name": "S3 Store",
                            "cipher": "XChaCha20",
                            "status": if std::env::var("NEX_S3_BUCKET").is_ok() { "Configured" } else { "Standby" }
                        },
                        {
                            "name": "Hugging Face",
                            "cipher": "Client AEAD",
                            "status": if std::env::var("HF_TOKEN").is_ok() { "Configured" } else { "Standby" }
                        }
                    ]
                })
                .to_string(),
            )
        }
        ("POST", "/api/storage") => match serde_json::from_str::<StoragePostBody>(body_str) {
            Ok(req) => {
                if let Some(auto) = req.auto_sync {
                    *state.storage_auto_sync.write().await = auto;
                }
                let mut stored_hash = None;
                let mut verified = false;
                if let Some(data) = req.data.filter(|s| !s.is_empty()) {
                    let store_dir = state.home.join("store");
                    let mut store = LocalCasStore::open(&store_dir)?;
                    let key = state.daemon.cluster_secret().await;
                    let mut nonce = [0u8; 24];
                    let h = blake3::hash(format!("{}-{}", data, now_unix()).as_bytes());
                    nonce.copy_from_slice(&h.as_bytes()[..24]);
                    let hash = store.put_chunk(&key, nonce, data.as_bytes())?;
                    let loaded = store.get_chunk(&key, &hash)?;
                    verified = loaded.as_deref() == Some(data.as_bytes());
                    stored_hash = Some(hex::encode(hash));
                }
                let auto_sync = *state.storage_auto_sync.read().await;
                (
                    "200 OK",
                    serde_json::json!({
                        "auto_sync": auto_sync,
                        "stored_hash": stored_hash,
                        "verified": verified
                    })
                    .to_string(),
                )
            }
            Err(e) => (
                "400 Bad Request",
                serde_json::json!({ "error": format!("invalid storage body: {e}") }).to_string(),
            ),
        },
        ("GET", "/api/security") => {
            let node_id = state.daemon.node_id().await;
            let tokens = state.issued_tokens.read().await.clone();
            (
                "200 OK",
                serde_json::json!({
                    "node_id": node_id,
                    "identity": "Ed25519",
                    "transport": "X25519 mTLS",
                    "integrity": "BLAKE3",
                    "issued_tokens": tokens
                })
                .to_string(),
            )
        }
        ("POST", "/api/security/token") => {
            let body = serde_json::from_str::<TokenPostBody>(body_str).unwrap_or(TokenPostBody {
                subject: None,
                role: None,
                scope: None,
                ttl_secs: None,
            });
            let key = state.daemon.cluster_secret().await;
            let subject = body
                .subject
                .unwrap_or_else(|| "worker-node".to_string());
            let role = body.role.unwrap_or(NodeRole::Worker);
            let scope = body.scope.unwrap_or_else(|| "cluster:compute".to_string());
            let ttl = body.ttl_secs.unwrap_or(300);
            let tok = issue_token(&key, &subject, role, &scope, ttl);
            let verified = verify_token(&key, &tok);
            let info = IssuedTokenInfo {
                subject: tok.node_id,
                role: tok.role,
                scope: tok.scope,
                expires_at_unix: tok.expires_at_unix,
                mac_hex: hex::encode(tok.mac_tag),
                verified,
            };
            state.issued_tokens.write().await.insert(0, info.clone());
            ("200 OK", serde_json::to_string(&info)?)
        }
        _ => (
            "404 Not Found",
            serde_json::json!({ "error": "not found" }).to_string(),
        ),
    };

    write_response(&mut stream, status, &json).await
}

async fn write_response(stream: &mut TcpStream, status: &str, body: &str) -> Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, PATCH, DELETE, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if !body.is_empty() {
        stream.write_all(body.as_bytes()).await?;
    }
    Ok(())
}
