use nex_core::{NodeRole, NodeSnapshot, OperationalMode};
use nex_hal::probe_host;
use nex_health::{evaluate_temperature, ThermalPolicy};
use nex_mem::MemoryPool;
use nex_net::select_best_node;
use nex_sec::{issue_token, verify_token};
use nex_store::{LocalCasStore, StorageBackend};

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
        "verify-all" => {
            let (caps, resources) = probe_host();
            let local = NodeSnapshot {
                node_id: "local-node".into(),
                os_name: caps.os_name,
                io_backend: caps.io_backend,
                gpu_backend: caps.gpu_backend,
                role: NodeRole::Admin,
                mode: OperationalMode::Balanced,
                resources,
                max_temp_celsius: Some(55.0),
                health: evaluate_temperature(Some(55.0), ThermalPolicy::from_env(78.0, 90.0)),
            };
            let selected = select_best_node(&[local], OperationalMode::Balanced)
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
                "selected={selected} token_ok={tok_ok} preempted={} store_ok={}",
                preempted.len(),
                loaded.as_deref() == Some(&b"nex-wal-ok"[..])
            );
        }
        _ => {
            println!("Usage: nex [probe|verify-all]");
        }
    }
}
