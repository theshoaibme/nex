mod http;

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use nex_core::{
    ensure_nex_home, read_daemon_meta, ControlRequest, ControlResponse, DeviceKind, NodeRole,
    NodeSnapshot, OperationalMode,
};
use nex_hal::probe_host;
use nex_health::{evaluate_temperature, ThermalPolicy};
use nex_mem::MemoryPool;
use nex_net::{
    control_request, join_with_pin, select_best_node, start_host, MeshConfig, DEFAULT_DISCOVERY_PORT,
};
use nex_sec::{issue_token, verify_token};
use nex_store::{LocalCasStore, StorageBackend};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "nex", about = "Nex — local mesh daemon & lightweight join utility")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Probe local hardware / thermal snapshot
    Probe,
    /// Cross-crate smoke verification
    VerifyAll,
    /// Start the local mesh daemon (host)
    Start {
        #[arg(long, default_value_t = DEFAULT_DISCOVERY_PORT)]
        discovery_port: u16,
        #[arg(long, default_value = "0.0.0.0:0")]
        quic_bind: String,
        #[arg(long, default_value = "127.0.0.1:0")]
        control_bind: String,
        /// HTTP JSON API bind address for the Web / Desktop UI
        #[arg(long, default_value = "127.0.0.1:47823")]
        http_bind: String,
        /// Disable UDP broadcast (tests / constrained networks)
        #[arg(long)]
        no_broadcast: bool,
    },
    /// Create a Share Pin on the running daemon
    Pin {
        #[command(subcommand)]
        action: PinCmd,
    },
    /// Join a host mesh using a Share Pin
    Join {
        #[arg(long)]
        pin: String,
        /// Host discovery address (host:port). Required when broadcast is blocked.
        #[arg(long)]
        peer: Option<String>,
        #[arg(long, default_value_t = 0)]
        discovery_port: u16,
        #[arg(long, default_value = "0.0.0.0:0")]
        quic_bind: String,
        #[arg(long)]
        home: Option<PathBuf>,
        /// Device kind: laptop | pc | cloud
        #[arg(long, default_value = "pc")]
        device_type: String,
        /// Optional cloud provider (e.g. colab, kaggle, runpod)
        #[arg(long)]
        provider: Option<String>,
        /// Optional display name for the node
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        no_broadcast: bool,
    },
    /// Show status of the local running daemon
    Status,
    /// Stop signal via control plane (best-effort)
    Stop,
}

#[derive(Subcommand, Debug)]
enum PinCmd {
    /// Mint a 6-digit Share Pin (default TTL 600s)
    Create {
        #[arg(long, default_value_t = 600)]
        ttl: u64,
    },
}

fn parse_device_kind(s: &str) -> DeviceKind {
    match s.trim().to_ascii_lowercase().as_str() {
        "laptop" => DeviceKind::Laptop,
        "cloud" => DeviceKind::Cloud,
        _ => DeviceKind::Pc,
    }
}

fn local_snapshot_with(
    display_name: Option<String>,
    device_type: DeviceKind,
    cloud_provider: Option<String>,
) -> NodeSnapshot {
    let (caps, resources) = probe_host();
    let policy = ThermalPolicy::from_env(78.0, 90.0);
    let sampled_temp = std::env::var("NEX_SAMPLED_TEMP_C")
        .ok()
        .and_then(|v| v.parse::<f32>().ok());
    let health = evaluate_temperature(sampled_temp, policy);
    let default_name = display_name.or_else(|| std::env::var("NEX_NODE_NAME").ok());
    NodeSnapshot {
        node_id: std::env::var("NEX_NODE_ID").unwrap_or_else(|_| "local-node".into()),
        display_name: default_name,
        device_type,
        cloud_provider,
        auto_control: true,
        cpu_quota_pct: 100,
        ram_quota_mb: None,
        os_name: caps.os_name,
        io_backend: caps.io_backend,
        gpu_backend: caps.gpu_backend,
        role: NodeRole::Worker,
        mode: OperationalMode::Balanced,
        resources,
        max_temp_celsius: sampled_temp,
        health,
    }
}

fn local_snapshot() -> NodeSnapshot {
    let dt = std::env::var("NEX_DEVICE_TYPE")
        .map(|v| parse_device_kind(&v))
        .unwrap_or_else(|_| {
            if cfg!(target_os = "macos") {
                DeviceKind::Laptop
            } else {
                DeviceKind::Pc
            }
        });
    let cp = std::env::var("NEX_CLOUD_PROVIDER").ok();
    local_snapshot_with(None, dt, cp)
}

fn parse_addr(s: &str) -> Result<SocketAddr> {
    s.parse().with_context(|| format!("parse addr {s}"))
}

async fn resolve_control_addr() -> Result<SocketAddr> {
    let home = ensure_nex_home()?;
    let meta = read_daemon_meta(&home)?.ok_or_else(|| anyhow!("no running daemon (missing daemon.json in NEX_HOME)"))?;
    meta.control_addr
        .parse()
        .with_context(|| format!("control_addr {}", meta.control_addr))
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Probe => {
            println!("{:#?}", local_snapshot());
        }
        Commands::VerifyAll => {
            let snap = local_snapshot();
            let selected = select_best_node(std::slice::from_ref(&snap), OperationalMode::Balanced)
                .map(|n| n.node_id.clone())
                .unwrap_or_default();
            let key = [42u8; 32];
            let tok = issue_token(&key, &selected, NodeRole::Admin, "cluster:*", 300);
            let tok_ok = verify_token(&key, &tok);
            let mut pool = MemoryPool::new(4096);
            pool.allocate_page(1, vec![1, 2, 3, 4]);
            let preempted = pool.preempt_for_local_user(1024, Some("peer-02"));
            let store_dir = std::env::temp_dir().join("nex_cli_verify");
            let mut store = LocalCasStore::open(&store_dir).expect("open store");
            let hash = store.put_chunk(&key, [9u8; 24], b"nex-wal-ok").expect("put");
            let loaded = store.get_chunk(&key, &hash).expect("get");
            let _ = std::fs::remove_dir_all(&store_dir);
            println!(
                "selected={selected} token_ok={tok_ok} preempted={} store_ok={} ram_mb={}",
                preempted.len(),
                loaded.as_deref() == Some(&b"nex-wal-ok"[..]),
                snap.resources.total_ram_mb
            );
        }
        Commands::Start {
            discovery_port,
            quic_bind,
            control_bind,
            http_bind,
            no_broadcast,
        } => {
            let home = ensure_nex_home()?;
            let config = MeshConfig {
                home: home.clone(),
                discovery_bind: SocketAddr::from((Ipv4Addr::UNSPECIFIED, discovery_port)),
                quic_bind: parse_addr(&quic_bind)?,
                control_bind: parse_addr(&control_bind)?,
                peer_ttl_secs: 30,
                broadcast: !no_broadcast,
            };
            let mut host_snap = local_snapshot();
            host_snap.role = NodeRole::Admin;
            let daemon = start_host(config, host_snap).await?;
            let http_addr = http::start_http_server(parse_addr(&http_bind)?, daemon.clone(), home).await?;
            println!(
                "nex daemon started node_id={} discovery={} quic={} control={} http={}",
                daemon.node_id().await,
                daemon.discovery_addr().await,
                daemon.quic_addr().await,
                daemon.control_addr(),
                http_addr
            );
            println!("Create a pin with: nex pin create");
            println!("Press Ctrl-C to stop.");
            tokio::signal::ctrl_c().await?;
            daemon.stop().await?;
            println!("stopped");
        }
        Commands::Pin { action } => match action {
            PinCmd::Create { ttl } => {
                let addr = resolve_control_addr().await?;
                let resp = control_request(addr, ControlRequest::CreatePin { ttl_secs: ttl }).await?;
                match resp {
                    ControlResponse::PinCreated {
                        code,
                        expires_at_unix,
                    } => {
                        println!("share_pin={code} expires_at_unix={expires_at_unix}");
                        let home = ensure_nex_home()?;
                        let discovery = read_daemon_meta(&home)?
                            .map(|m| m.discovery_addr)
                            .unwrap_or_else(|| format!("127.0.0.1:{DEFAULT_DISCOVERY_PORT}"));
                        println!("Guest join: nex join --pin {code} --peer {discovery}");
                    }
                    ControlResponse::Err { message } => return Err(anyhow!(message)),
                    other => return Err(anyhow!("unexpected response: {other:?}")),
                }
            }
        },
        Commands::Join {
            pin,
            peer,
            discovery_port,
            quic_bind,
            home,
            device_type,
            provider,
            name,
            no_broadcast,
        } => {
            let home = match home {
                Some(h) => {
                    std::fs::create_dir_all(&h)?;
                    h
                }
                None => ensure_nex_home()?,
            };
            let peer_addr = peer
                .as_ref()
                .map(|p| parse_addr(p))
                .transpose()?;
            let config = MeshConfig {
                home,
                discovery_bind: SocketAddr::from((Ipv4Addr::UNSPECIFIED, discovery_port)),
                quic_bind: parse_addr(&quic_bind)?,
                control_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
                peer_ttl_secs: 30,
                broadcast: !no_broadcast,
            };
            let snap = local_snapshot_with(name, parse_device_kind(&device_type), provider);
            let daemon = join_with_pin(config, snap, &pin, peer_addr).await?;
            println!(
                "joined mesh node_id={} peers={}",
                daemon.node_id().await,
                daemon.peers().await.len()
            );
            for p in daemon.peers().await {
                println!(
                    "  peer {} quic={} ram_free_mb={} health={:?}",
                    p.node_id,
                    p.quic_addr,
                    p.snapshot.resources.available_ram_mb,
                    p.snapshot.health
                );
            }
            println!("Press Ctrl-C to stop.");
            tokio::signal::ctrl_c().await?;
            daemon.stop().await?;
        }
        Commands::Status => {
            let addr = resolve_control_addr().await?;
            let resp = control_request(addr, ControlRequest::Status).await?;
            match resp {
                ControlResponse::Status {
                    node_id,
                    quic_addr,
                    discovery_addr,
                    peers,
                    active_pin,
                } => {
                    println!("node_id={node_id}");
                    println!("quic_addr={quic_addr}");
                    println!("discovery_addr={discovery_addr}");
                    println!("active_pin={}", active_pin.unwrap_or_else(|| "-".into()));
                    println!("peers={}", peers.len());
                    for p in peers {
                        println!(
                            "  - {} @ {} | {} cores | {}/{} MB RAM | {:?}",
                            p.node_id,
                            p.quic_addr,
                            p.snapshot.resources.cpu_cores,
                            p.snapshot.resources.available_ram_mb,
                            p.snapshot.resources.total_ram_mb,
                            p.snapshot.health
                        );
                    }
                }
                ControlResponse::Err { message } => return Err(anyhow!(message)),
                other => return Err(anyhow!("unexpected response: {other:?}")),
            }
        }
        Commands::Stop => {
            let addr = resolve_control_addr().await?;
            let _ = control_request(addr, ControlRequest::Stop).await?;
            println!("stop requested (daemon process still needs Ctrl-C if foreground)");
        }
    }
    Ok(())
}
