use nex_core::{HealthStatus, NodeSnapshot, OperationalMode};
use std::net::UdpSocket;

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

/// Serverless LAN discovery socket binder (UDP port configured at runtime).
pub fn bind_discovery_socket(bind_addr: &str) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind(bind_addr)?;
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
