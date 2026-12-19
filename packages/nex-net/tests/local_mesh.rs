use nex_core::{
    DeviceKind, HealthStatus, NodeRole, NodeSnapshot, OperationalMode, ResourceSpec,
};
use nex_net::{join_with_pin, start_host, MeshConfig};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

fn snap(label: &str) -> NodeSnapshot {
    NodeSnapshot {
        node_id: label.into(),
        display_name: Some(label.into()),
        device_type: DeviceKind::Pc,
        cloud_provider: None,
        auto_control: true,
        cpu_quota_pct: 100,
        ram_quota_mb: None,
        os_name: "test".into(),
        io_backend: "test".into(),
        gpu_backend: "none".into(),
        role: NodeRole::Worker,
        mode: OperationalMode::Balanced,
        resources: ResourceSpec {
            cpu_cores: 4,
            total_ram_mb: 8192,
            available_ram_mb: 4096,
            gpu_name: None,
            vram_mb: 0,
        },
        max_temp_celsius: Some(55.0),
        health: HealthStatus::Healthy,
    }
}

fn cfg(home: std::path::PathBuf) -> MeshConfig {
    MeshConfig {
        home,
        discovery_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
        quic_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
        control_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
        peer_ttl_secs: 60,
        broadcast: false,
    }
}

#[tokio::test]
async fn share_pin_joins_two_local_daemons() {
    let host_home = tempfile::tempdir().unwrap();
    let guest_home = tempfile::tempdir().unwrap();

    let host = start_host(cfg(host_home.path().to_path_buf()), snap("host"))
        .await
        .expect("start host");
    let (pin, _) = host.create_pin(600).await.expect("create pin");
    let discovery = host.discovery_addr().await;

    let guest = join_with_pin(
        cfg(guest_home.path().to_path_buf()),
        snap("guest"),
        &pin,
        Some(discovery),
    )
    .await
    .expect("join with pin");

    // Allow QUIC heartbeat / registry sync
    tokio::time::sleep(Duration::from_millis(500)).await;

    let guest_id = guest.node_id().await;
    let host_peers = host.peers().await;
    let guest_peers = guest.peers().await;

    assert!(
        host_peers.iter().any(|p| p.node_id == guest_id),
        "host should list guest, got {host_peers:?}"
    );
    assert!(
        !guest_peers.is_empty(),
        "guest should list at least the host, got {guest_peers:?}"
    );

    host.stop().await.unwrap();
    guest.stop().await.unwrap();
}

#[tokio::test]
async fn wrong_pin_is_rejected() {
    let host_home = tempfile::tempdir().unwrap();
    let guest_home = tempfile::tempdir().unwrap();

    let host = start_host(cfg(host_home.path().to_path_buf()), snap("host"))
        .await
        .expect("start host");
    let (_pin, _) = host.create_pin(600).await.expect("create pin");
    let discovery = host.discovery_addr().await;

    let err = join_with_pin(
        cfg(guest_home.path().to_path_buf()),
        snap("guest"),
        "000000",
        Some(discovery),
    )
    .await;

    assert!(err.is_err(), "wrong pin must fail");
    host.stop().await.unwrap();
}
