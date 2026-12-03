use nex_core::{NodeRole, NodeSnapshot, OperationalMode};
use nex_hal::probe_host;
use nex_health::{evaluate_temperature, ThermalPolicy};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("probe");

    match cmd {
        "probe" => {
            let (caps, resources) = probe_host();
            let policy = ThermalPolicy::from_env(78.0, 90.0);
            let sampled_temp = std::env::var("NEX_SAMPLED_TEMP_C")
                .ok()
                .and_then(|v| v.parse::<f32>().ok());
            let health = evaluate_temperature(sampled_temp, policy);

            let snapshot = NodeSnapshot {
                node_id: std::env::var("NEX_NODE_ID").unwrap_or_else(|_| "local-node".into()),
                os_name: caps.os_name,
                io_backend: caps.io_backend,
                gpu_backend: caps.gpu_backend,
                role: NodeRole::Worker,
                mode: OperationalMode::Balanced,
                resources,
                max_temp_celsius: sampled_temp,
                health,
            };
            println!("{snapshot:#?}");
        }
        _ => {
            println!("Usage: nex probe");
        }
    }
}
