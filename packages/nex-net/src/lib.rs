use anyhow::{anyhow, Context, Result};
use nex_core::{
    now_unix, clear_daemon_meta, write_daemon_meta, ControlRequest, ControlResponse,
    DaemonEndpoints, DeviceKind, HealthStatus, NodeSnapshot, NodeUpdate, OperationalMode, PeerInfo,
    PeerRegistry, WireMessage,
};
use nex_sec::{create_share_pin, redeem_share_pin, NodeIdentity, SharePin};
use quinn::{ClientConfig, Endpoint, ServerConfig};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio::task::JoinHandle;

/// Selects the best node for a workload using headroom-first, thermal-aware, and mode-aware scoring.
pub fn select_best_node<'a>(
    nodes: &'a [NodeSnapshot],
    mode: OperationalMode,
) -> Option<&'a NodeSnapshot> {
    nodes
        .iter()
        .filter(|n| n.health != HealthStatus::OverheatedDraining)
        .max_by_key(|n| score_node(n, mode))
}

fn score_node(node: &NodeSnapshot, mode: OperationalMode) -> i64 {
    let ram_score = node.resources.available_ram_mb as i64;
    let vram_score = (node.resources.vram_mb as i64) * 4;
    let thermal_penalty = match node.health {
        HealthStatus::Healthy => 0,
        HealthStatus::WarmThrottled => -50_000,
        HealthStatus::OverheatedDraining => -1_000_000,
    };

    let base = match mode {
        OperationalMode::RamFocus => ram_score * 3 + vram_score,
        OperationalMode::GpuFocus | OperationalMode::Turbo => vram_score * 3 + ram_score,
        OperationalMode::Balanced | OperationalMode::Eco => ram_score + vram_score,
    };
    base + thermal_penalty
}

/// Default LAN discovery UDP port.
pub const DEFAULT_DISCOVERY_PORT: u16 = 47822;

#[derive(Clone)]
pub struct MeshConfig {
    pub home: PathBuf,
    pub discovery_bind: SocketAddr,
    pub quic_bind: SocketAddr,
    pub control_bind: SocketAddr,
    pub peer_ttl_secs: u64,
    pub broadcast: bool,
}

impl Default for MeshConfig {
    fn default() -> Self {
        Self {
            home: nex_core::nex_home(),
            discovery_bind: SocketAddr::from((Ipv4Addr::UNSPECIFIED, DEFAULT_DISCOVERY_PORT)),
            quic_bind: SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
            control_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            peer_ttl_secs: 30,
            broadcast: true,
        }
    }
}

struct ActivePin {
    pin: SharePin,
    host_quic_addr: String,
}

struct MeshState {
    identity: NodeIdentity,
    local_snapshot: NodeSnapshot,
    registry: PeerRegistry,
    active_pin: Option<ActivePin>,
    quic_addr: SocketAddr,
    discovery_addr: SocketAddr,
}

/// Running mesh daemon handle (host or guest).
pub struct MeshDaemon {
    state: Arc<RwLock<MeshState>>,
    control_addr: SocketAddr,
    stop_tx: mpsc::Sender<()>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

impl MeshDaemon {
    pub fn control_addr(&self) -> SocketAddr {
        self.control_addr
    }

    pub async fn node_id(&self) -> String {
        self.state.read().await.identity.node_id.clone()
    }

    pub async fn quic_addr(&self) -> SocketAddr {
        self.state.read().await.quic_addr
    }

    pub async fn discovery_addr(&self) -> SocketAddr {
        self.state.read().await.discovery_addr
    }

    pub async fn peers(&self) -> Vec<PeerInfo> {
        self.state.read().await.registry.list()
    }

    pub async fn local_snapshot(&self) -> NodeSnapshot {
        self.state.read().await.local_snapshot.clone()
    }

    pub async fn active_pin_info(&self) -> Option<(String, u64)> {
        self.state
            .read()
            .await
            .active_pin
            .as_ref()
            .map(|p| (p.pin.code.clone(), p.pin.expires_at_unix))
    }

    pub async fn cluster_secret(&self) -> [u8; 32] {
        self.state.read().await.identity.cluster_secret
    }

    pub async fn upsert_peer(&self, peer: PeerInfo) {
        self.state.write().await.registry.upsert(peer);
    }

    pub async fn remove_peer(&self, node_id: &str) -> bool {
        let mut st = self.state.write().await;
        if st.registry.get(node_id).is_some() {
            st.registry.remove(node_id);
            true
        } else {
            false
        }
    }

    pub async fn update_node(&self, node_id: &str, patch: NodeUpdate) -> Option<NodeSnapshot> {
        let mut st = self.state.write().await;
        let apply_patch = |snap: &mut NodeSnapshot| {
            if let Some(name) = &patch.display_name {
                snap.display_name = Some(name.clone());
            }
            if let Some(dt) = patch.device_type {
                snap.device_type = dt;
            }
            if let Some(cp) = &patch.cloud_provider {
                snap.cloud_provider = cp.clone();
            }
            if let Some(auto) = patch.auto_control {
                snap.auto_control = auto;
            }
            if let Some(cpu) = patch.cpu_quota_pct {
                snap.cpu_quota_pct = cpu.clamp(1, 100);
            }
            if let Some(ram) = patch.ram_quota_mb {
                snap.ram_quota_mb = ram;
            }
            if let Some(role) = patch.role {
                snap.role = role;
            }
            if let Some(mode) = patch.mode {
                snap.mode = mode;
            }
        };

        if st.identity.node_id == node_id {
            apply_patch(&mut st.local_snapshot);
            return Some(st.local_snapshot.clone());
        }
        if let Some(mut peer) = st.registry.get(node_id).cloned() {
            apply_patch(&mut peer.snapshot);
            let updated = peer.snapshot.clone();
            st.registry.upsert(peer);
            return Some(updated);
        }
        None
    }

    pub async fn create_pin(&self, ttl_secs: u64) -> Result<(String, u64)> {
        let mut st = self.state.write().await;
        let pin = create_share_pin(&st.identity.cluster_secret, ttl_secs, 8);
        let code = pin.code.clone();
        let expires = pin.expires_at_unix;
        st.active_pin = Some(ActivePin {
            pin,
            host_quic_addr: st.quic_addr.to_string(),
        });
        Ok((code, expires))
    }

    pub async fn status(&self) -> ControlResponse {
        let st = self.state.read().await;
        ControlResponse::Status {
            node_id: st.identity.node_id.clone(),
            quic_addr: st.quic_addr.to_string(),
            discovery_addr: st.discovery_addr.to_string(),
            peers: st.registry.list(),
            active_pin: st.active_pin.as_ref().map(|p| p.pin.code.clone()),
        }
    }

    pub async fn stop(&self) -> Result<()> {
        let _ = self.stop_tx.send(()).await;
        let mut tasks = self.tasks.lock().await;
        for t in tasks.drain(..) {
            t.abort();
        }
        Ok(())
    }
}

/// Boots a host mesh daemon: discovery + QUIC + control IPC.
pub async fn start_host(config: MeshConfig, snapshot: NodeSnapshot) -> Result<Arc<MeshDaemon>> {
    install_crypto();
    let identity = NodeIdentity::load_or_create(&config.home)?;
    let mut snapshot = snapshot;
    snapshot.node_id = identity.node_id.clone();

    let (endpoint, quic_addr) = make_server_endpoint(config.quic_bind)?;
    let udp = UdpSocket::bind(config.discovery_bind)
        .await
        .with_context(|| format!("bind discovery {}", config.discovery_bind))?;
    if config.broadcast {
        let _ = udp.set_broadcast(true);
    }
    let discovery_addr = udp.local_addr()?;

    let control = TcpListener::bind(config.control_bind).await?;
    let control_addr = control.local_addr()?;

    let state = Arc::new(RwLock::new(MeshState {
        identity,
        local_snapshot: snapshot,
        registry: PeerRegistry::new(config.peer_ttl_secs),
        active_pin: None,
        quic_addr,
        discovery_addr,
    }));

    let meta = DaemonEndpoints {
        node_id: state.read().await.identity.node_id.clone(),
        control_addr: control_addr.to_string(),
        quic_addr: quic_addr.to_string(),
        discovery_addr: discovery_addr.to_string(),
    };
    write_daemon_meta(&config.home, &meta)?;

    let (stop_tx, mut stop_rx) = mpsc::channel::<()>(1);
    let daemon = Arc::new(MeshDaemon {
        state: state.clone(),
        control_addr,
        stop_tx,
        tasks: Mutex::new(Vec::new()),
    });

    let mut tasks = Vec::new();
    tasks.push(tokio::spawn(discovery_loop(
        udp,
        state.clone(),
        config.broadcast,
    )));
    tasks.push(tokio::spawn(quic_accept_loop(endpoint, state.clone())));
    tasks.push(tokio::spawn(control_loop(control, state.clone())));
    tasks.push(tokio::spawn(heartbeat_loop(state.clone())));

    {
        let mut guard = daemon.tasks.lock().await;
        *guard = tasks;
    }

    // Background: abort tasks on stop signal without consuming daemon
    let daemon_bg = daemon.clone();
    tokio::spawn(async move {
        let _ = stop_rx.recv().await;
        let mut tasks = daemon_bg.tasks.lock().await;
        for t in tasks.drain(..) {
            t.abort();
        }
        let _ = clear_daemon_meta(&config.home);
    });

    Ok(daemon)
}

/// Join an existing host via Share Pin (UDP discover or direct `--peer` discovery addr).
pub async fn join_with_pin(
    config: MeshConfig,
    snapshot: NodeSnapshot,
    pin_code: &str,
    peer_discovery: Option<SocketAddr>,
) -> Result<Arc<MeshDaemon>> {
    install_crypto();
    let identity = NodeIdentity::load_or_create(&config.home)?;
    let mut snapshot = snapshot;
    snapshot.node_id = identity.node_id.clone();

    let (endpoint, quic_addr) = make_server_endpoint(config.quic_bind)?;
    let udp = UdpSocket::bind(config.discovery_bind)
        .await
        .with_context(|| format!("bind discovery {}", config.discovery_bind))?;
    if config.broadcast {
        let _ = udp.set_broadcast(true);
    }
    let discovery_addr = udp.local_addr()?;

    let guest_peer = PeerInfo {
        node_id: identity.node_id.clone(),
        quic_addr: quic_addr.to_string(),
        snapshot: snapshot.clone(),
        last_seen_unix: now_unix(),
    };

    let admit = discover_and_redeem(
        &udp,
        pin_code,
        &guest_peer,
        peer_discovery,
        config.broadcast,
    )
    .await?;

    let host_quic: SocketAddr = admit
        .quic_addr
        .parse()
        .context("host quic addr")?;
    let client = make_client_endpoint(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))?;
    let conn = client
        .connect(host_quic, "localhost")?
        .await
        .context("quic connect to host")?;

    // Send heartbeat introducing ourselves
    send_wire_quic(&conn, &WireMessage::Heartbeat { peer: guest_peer.clone() }).await?;
    send_wire_quic(
        &conn,
        &WireMessage::PeerList {
            peers: vec![guest_peer.clone()],
        },
    )
    .await?;

    let mut registry = PeerRegistry::new(config.peer_ttl_secs);
    for p in admit.peers {
        registry.upsert(p);
    }
    // Also record host
    registry.upsert(PeerInfo {
        node_id: admit.host_node_id.clone(),
        quic_addr: admit.quic_addr.clone(),
        snapshot: NodeSnapshot {
            node_id: admit.host_node_id.clone(),
            display_name: None,
            device_type: DeviceKind::Pc,
            cloud_provider: None,
            auto_control: true,
            cpu_quota_pct: 100,
            ram_quota_mb: None,
            os_name: "remote".into(),
            io_backend: "quic".into(),
            gpu_backend: "unknown".into(),
            role: nex_core::NodeRole::Admin,
            mode: OperationalMode::Balanced,
            resources: nex_core::ResourceSpec {
                cpu_cores: 0,
                total_ram_mb: 0,
                available_ram_mb: 0,
                gpu_name: None,
                vram_mb: 0,
            },
            max_temp_celsius: None,
            health: HealthStatus::Healthy,
        },
        last_seen_unix: now_unix(),
    });

    let control = TcpListener::bind(config.control_bind).await?;
    let control_addr = control.local_addr()?;

    let state = Arc::new(RwLock::new(MeshState {
        identity,
        local_snapshot: snapshot,
        registry,
        active_pin: None,
        quic_addr,
        discovery_addr,
    }));

    let meta = DaemonEndpoints {
        node_id: state.read().await.identity.node_id.clone(),
        control_addr: control_addr.to_string(),
        quic_addr: quic_addr.to_string(),
        discovery_addr: discovery_addr.to_string(),
    };
    write_daemon_meta(&config.home, &meta)?;

    let (stop_tx, mut stop_rx) = mpsc::channel::<()>(1);
    let daemon = Arc::new(MeshDaemon {
        state: state.clone(),
        control_addr,
        stop_tx,
        tasks: Mutex::new(Vec::new()),
    });

    let mut tasks = Vec::new();
    tasks.push(tokio::spawn(discovery_loop(
        udp,
        state.clone(),
        config.broadcast,
    )));
    tasks.push(tokio::spawn(quic_accept_loop(endpoint, state.clone())));
    tasks.push(tokio::spawn(control_loop(control, state.clone())));
    tasks.push(tokio::spawn(heartbeat_loop(state.clone())));
    tasks.push(tokio::spawn(quic_connection_reader(conn, state.clone())));

    {
        let mut guard = daemon.tasks.lock().await;
        *guard = tasks;
    }

    let home = config.home.clone();
    let daemon_bg = daemon.clone();
    tokio::spawn(async move {
        let _ = stop_rx.recv().await;
        let mut tasks = daemon_bg.tasks.lock().await;
        for t in tasks.drain(..) {
            t.abort();
        }
        let _ = clear_daemon_meta(&home);
    });

    Ok(daemon)
}

/// Send a control request to a running daemon.
pub async fn control_request(addr: SocketAddr, req: ControlRequest) -> Result<ControlResponse> {
    let mut stream = TcpStream::connect(addr).await?;
    write_framed(&mut stream, &req).await?;
    read_framed(&mut stream).await
}

async fn discover_and_redeem(
    udp: &UdpSocket,
    pin_code: &str,
    guest: &PeerInfo,
    peer_discovery: Option<SocketAddr>,
    broadcast: bool,
) -> Result<AdmitPayload> {
    let redeem = WireMessage::PinRedeem {
        code: pin_code.to_string(),
        guest: guest.clone(),
    };
    let bytes = bincode::serialize(&redeem)?;

    if let Some(addr) = peer_discovery {
        udp.send_to(&bytes, addr).await?;
    } else if broadcast {
        let bcast = SocketAddr::from((Ipv4Addr::BROADCAST, DEFAULT_DISCOVERY_PORT));
        let _ = udp.send_to(&bytes, bcast).await;
        // Also try localhost default for same-host tests
        let local = SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_DISCOVERY_PORT));
        let _ = udp.send_to(&bytes, local).await;
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut buf = vec![0u8; 65535];
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            // Retry redeem to any PinOffer we might still hear
            return Err(anyhow!(
                "timed out waiting for Admit for pin {pin_code}; try --peer <host:discovery_port>"
            ));
        }
        let result = tokio::time::timeout(remaining, udp.recv_from(&mut buf)).await;
        let (n, from) = match result {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => {
                return Err(anyhow!(
                    "timed out waiting for Admit for pin {pin_code}; try --peer <host:discovery_port>"
                ))
            }
        };
        if let Ok(msg) = bincode::deserialize::<WireMessage>(&buf[..n]) {
            match msg {
                WireMessage::PinOffer { code, .. } if code == pin_code => {
                    // Send redeem targeted at offerer
                    udp.send_to(&bytes, from).await?;
                }
                WireMessage::Admit {
                    host_node_id,
                    session_key,
                    quic_addr,
                    peers,
                } => {
                    let _ = session_key;
                    return Ok(AdmitPayload {
                        host_node_id,
                        quic_addr,
                        peers,
                    });
                }
                WireMessage::AdmitReject { reason } => {
                    return Err(anyhow!("join rejected: {reason}"));
                }
                _ => {}
            }
        }
    }
}

struct AdmitPayload {
    host_node_id: String,
    quic_addr: String,
    peers: Vec<PeerInfo>,
}

async fn discovery_loop(udp: UdpSocket, state: Arc<RwLock<MeshState>>, broadcast: bool) {
    let mut buf = vec![0u8; 65535];
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let st = state.read().await;
                let peer = PeerInfo {
                    node_id: st.identity.node_id.clone(),
                    quic_addr: st.quic_addr.to_string(),
                    snapshot: st.local_snapshot.clone(),
                    last_seen_unix: now_unix(),
                };
                let announce = WireMessage::Announce { peer };
                if let Ok(bytes) = bincode::serialize(&announce) {
                    if broadcast {
                        let bcast = SocketAddr::from((Ipv4Addr::BROADCAST, st.discovery_addr.port()));
                        let _ = udp.send_to(&bytes, bcast).await;
                    }
                }
                if let Some(active) = &st.active_pin {
                    if now_unix() <= active.pin.expires_at_unix {
                        let offer = WireMessage::PinOffer {
                            code: active.pin.code.clone(),
                            host_node_id: st.identity.node_id.clone(),
                            quic_addr: active.host_quic_addr.clone(),
                            expires_at_unix: active.pin.expires_at_unix,
                        };
                        if let Ok(bytes) = bincode::serialize(&offer) {
                            if broadcast {
                                let bcast = SocketAddr::from((Ipv4Addr::BROADCAST, st.discovery_addr.port()));
                                let _ = udp.send_to(&bytes, bcast).await;
                            }
                        }
                    }
                }
                drop(st);
                let mut st = state.write().await;
                st.registry.expire_stale(now_unix());
            }
            recv = udp.recv_from(&mut buf) => {
                let Ok((n, from)) = recv else { continue };
                let Ok(msg) = bincode::deserialize::<WireMessage>(&buf[..n]) else { continue };
                handle_discovery_message(&udp, &state, msg, from).await;
            }
        }
    }
}

async fn handle_discovery_message(
    udp: &UdpSocket,
    state: &Arc<RwLock<MeshState>>,
    msg: WireMessage,
    from: SocketAddr,
) {
    match msg {
        WireMessage::Announce { peer } => {
            let mut st = state.write().await;
            if peer.node_id != st.identity.node_id {
                let mut p = peer;
                p.last_seen_unix = now_unix();
                st.registry.upsert(p);
            }
        }
        WireMessage::PinRedeem { code, guest } => {
            let response = {
                let mut st = state.write().await;
                if st.active_pin.is_none() {
                    WireMessage::AdmitReject {
                        reason: "no active share pin".into(),
                    }
                } else {
                    let secret = st.identity.cluster_secret;
                    let host_id = st.identity.node_id.clone();
                    let host_quic = st.quic_addr.to_string();
                    let host_snap = st.local_snapshot.clone();
                    let mut peers = st.registry.list();
                    let redeem_result = {
                        let active = st.active_pin.as_mut().unwrap();
                        redeem_share_pin(&mut active.pin, &code, &secret, &guest.node_id)
                    };
                    match redeem_result {
                        Ok((session_key, _tok)) => {
                            peers.push(PeerInfo {
                                node_id: host_id.clone(),
                                quic_addr: host_quic.clone(),
                                snapshot: host_snap,
                                last_seen_unix: now_unix(),
                            });
                            let mut g = guest.clone();
                            g.last_seen_unix = now_unix();
                            st.registry.upsert(g);
                            WireMessage::Admit {
                                host_node_id: host_id,
                                session_key,
                                quic_addr: host_quic,
                                peers,
                            }
                        }
                        Err(e) => WireMessage::AdmitReject {
                            reason: e.to_string(),
                        },
                    }
                }
            };
            if let Ok(bytes) = bincode::serialize(&response) {
                let _ = udp.send_to(&bytes, from).await;
            }
        }
        _ => {}
    }
}

async fn quic_accept_loop(endpoint: Endpoint, state: Arc<RwLock<MeshState>>) {
    while let Some(connecting) = endpoint.accept().await {
        let state = state.clone();
        tokio::spawn(async move {
            let Ok(conn) = connecting.await else { return };
            let _ = quic_connection_reader(conn, state).await;
        });
    }
}

async fn quic_connection_reader(conn: quinn::Connection, state: Arc<RwLock<MeshState>>) {
    loop {
        match conn.accept_uni().await {
            Ok(mut recv) => {
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    match recv.read(&mut buf).await {
                        Ok(Some(n)) => data.extend_from_slice(&buf[..n]),
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
                if let Ok(msg) = bincode::deserialize::<WireMessage>(&data) {
                    apply_mesh_message(&state, msg).await;
                }
            }
            Err(_) => break,
        }
    }
}

async fn apply_mesh_message(state: &Arc<RwLock<MeshState>>, msg: WireMessage) {
    match msg {
        WireMessage::Heartbeat { peer } | WireMessage::Announce { peer } => {
            let mut st = state.write().await;
            if peer.node_id != st.identity.node_id {
                let mut p = peer;
                p.last_seen_unix = now_unix();
                st.registry.upsert(p);
            }
        }
        WireMessage::PeerList { peers } => {
            let mut st = state.write().await;
            for mut p in peers {
                if p.node_id != st.identity.node_id {
                    p.last_seen_unix = now_unix();
                    st.registry.upsert(p);
                }
            }
        }
        _ => {}
    }
}

async fn send_wire_quic(conn: &quinn::Connection, msg: &WireMessage) -> Result<()> {
    let bytes = bincode::serialize(msg)?;
    let mut send = conn.open_uni().await?;
    send.write_all(&bytes).await?;
    send.finish()?;
    Ok(())
}

async fn heartbeat_loop(state: Arc<RwLock<MeshState>>) {
    let mut tick = tokio::time::interval(Duration::from_secs(3));
    // Track outbound client endpoints per peer for heartbeats — simplified: re-connect each time
    let clients: Arc<Mutex<HashMap<String, quinn::Connection>>> =
        Arc::new(Mutex::new(HashMap::new()));
    loop {
        tick.tick().await;
        // Refresh local RAM + thermal into the advertised snapshot before heartbeats.
        {
            let (_caps, resources) = nex_hal::probe_host();
            let sampled_temp = std::env::var("NEX_SAMPLED_TEMP_C")
                .ok()
                .and_then(|v| v.parse::<f32>().ok());
            let health = nex_health::evaluate_temperature(
                sampled_temp,
                nex_health::ThermalPolicy::from_env(78.0, 90.0),
            );
            let mut st = state.write().await;
            st.local_snapshot.resources = resources;
            st.local_snapshot.max_temp_celsius = sampled_temp;
            st.local_snapshot.health = health;
        }
        let (local_peer, peers) = {
            let st = state.read().await;
            let local = PeerInfo {
                node_id: st.identity.node_id.clone(),
                quic_addr: st.quic_addr.to_string(),
                snapshot: st.local_snapshot.clone(),
                last_seen_unix: now_unix(),
            };
            (local, st.registry.list())
        };
        for peer in peers {
            if peer.node_id == local_peer.node_id {
                continue;
            }
            let Ok(addr) = peer.quic_addr.parse::<SocketAddr>() else {
                continue;
            };
            let mut map = clients.lock().await;
            if !map.contains_key(&peer.node_id) {
                if let Ok(endpoint) =
                    make_client_endpoint(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))
                {
                    if let Ok(connecting) = endpoint.connect(addr, "localhost") {
                        if let Ok(conn) = connecting.await {
                            map.insert(peer.node_id.clone(), conn);
                        }
                    }
                }
            }
            if let Some(conn) = map.get(&peer.node_id) {
                let _ = send_wire_quic(
                    conn,
                    &WireMessage::Heartbeat {
                        peer: local_peer.clone(),
                    },
                )
                .await;
            }
        }
    }
}

async fn control_loop(listener: TcpListener, state: Arc<RwLock<MeshState>>) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            continue;
        };
        let state = state.clone();
        tokio::spawn(async move {
            let Ok(req) = read_framed::<ControlRequest>(&mut stream).await else {
                return;
            };
            let resp = match req {
                ControlRequest::CreatePin { ttl_secs } => {
                    let mut st = state.write().await;
                    let pin = create_share_pin(&st.identity.cluster_secret, ttl_secs, 8);
                    let code = pin.code.clone();
                    let expires = pin.expires_at_unix;
                    st.active_pin = Some(ActivePin {
                        pin,
                        host_quic_addr: st.quic_addr.to_string(),
                    });
                    ControlResponse::PinCreated {
                        code,
                        expires_at_unix: expires,
                    }
                }
                ControlRequest::Status => {
                    let st = state.read().await;
                    ControlResponse::Status {
                        node_id: st.identity.node_id.clone(),
                        quic_addr: st.quic_addr.to_string(),
                        discovery_addr: st.discovery_addr.to_string(),
                        peers: st.registry.list(),
                        active_pin: st.active_pin.as_ref().map(|p| p.pin.code.clone()),
                    }
                }
                ControlRequest::Stop => ControlResponse::Ok,
            };
            let _ = write_framed(&mut stream, &resp).await;
        });
    }
}

async fn write_framed<T: serde::Serialize>(stream: &mut TcpStream, value: &T) -> Result<()> {
    let bytes = bincode::serialize(value)?;
    let len = (bytes.len() as u32).to_be_bytes();
    stream.write_all(&len).await?;
    stream.write_all(&bytes).await?;
    Ok(())
}

async fn read_framed<T: serde::de::DeserializeOwned>(stream: &mut TcpStream) -> Result<T> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).await?;
    Ok(bincode::deserialize(&buf)?)
}

fn install_crypto() {
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let _ = provider.install_default();
}

fn make_server_endpoint(bind: SocketAddr) -> Result<(Endpoint, SocketAddr)> {
    let (config, _cert) = configure_server()?;
    let endpoint = Endpoint::server(config, bind)?;
    let addr = endpoint.local_addr()?;
    Ok((endpoint, addr))
}

fn make_client_endpoint(bind: SocketAddr) -> Result<Endpoint> {
    let mut endpoint = Endpoint::client(bind)?;
    endpoint.set_default_client_config(configure_client());
    Ok(endpoint)
}

fn configure_server() -> Result<(ServerConfig, CertificateDer<'static>)> {
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".into()])?;
    let cert_der = CertificateDer::from(cert.cert);
    let key = PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der());
    let mut server_config =
        ServerConfig::with_single_cert(vec![cert_der.clone()], key.into())?;
    let transport = Arc::get_mut(&mut server_config.transport).unwrap();
    transport.max_concurrent_uni_streams(1024_u16.into());
    Ok((server_config, cert_der))
}

fn configure_client() -> ClientConfig {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let crypto = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(SkipServerVerification::new(provider))
        .with_no_client_auth();
    ClientConfig::new(Arc::new(
        quinn::crypto::rustls::QuicClientConfig::try_from(crypto).unwrap(),
    ))
}

#[derive(Debug)]
struct SkipServerVerification(Arc<rustls::crypto::CryptoProvider>);

impl SkipServerVerification {
    fn new(provider: Arc<rustls::crypto::CryptoProvider>) -> Arc<Self> {
        Arc::new(Self(provider))
    }
}

impl rustls::client::danger::ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// Bind a discovery UDP socket (compat helper).
pub fn bind_discovery_socket(bind_addr: &str) -> std::io::Result<std::net::UdpSocket> {
    let socket = std::net::UdpSocket::bind(bind_addr)?;
    socket.set_broadcast(true)?;
    Ok(socket)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nex_core::{NodeRole, ResourceSpec};

    #[test]
    fn scheduler_prefers_healthy_high_headroom_node() {
        let hot_node = NodeSnapshot {
            node_id: "hot".into(),
            display_name: None,
            device_type: DeviceKind::Pc,
            cloud_provider: None,
            auto_control: true,
            cpu_quota_pct: 100,
            ram_quota_mb: None,
            os_name: "Linux".into(),
            io_backend: "io_uring".into(),
            gpu_backend: "CUDA".into(),
            role: NodeRole::Worker,
            mode: OperationalMode::Balanced,
            resources: ResourceSpec {
                cpu_cores: 16,
                total_ram_mb: 65536,
                available_ram_mb: 48000,
                gpu_name: None,
                vram_mb: 24576,
            },
            max_temp_celsius: Some(92.0),
            health: HealthStatus::OverheatedDraining,
        };
        let cool_node = NodeSnapshot {
            node_id: "cool".into(),
            display_name: None,
            device_type: DeviceKind::Laptop,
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
                cpu_cores: 10,
                total_ram_mb: 32768,
                available_ram_mb: 20000,
                gpu_name: None,
                vram_mb: 16384,
            },
            max_temp_celsius: Some(58.0),
            health: HealthStatus::Healthy,
        };

        let nodes = [hot_node, cool_node];
        let chosen = select_best_node(&nodes, OperationalMode::Balanced)
            .expect("should pick healthy node");
        assert_eq!(chosen.node_id, "cool");
    }
}
