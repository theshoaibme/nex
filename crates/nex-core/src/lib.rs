/// Role-based access control levels enforced by the cluster leader/root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeRole {
    Admin,
    Operator,
    Worker,
    StorageOnly,
}

/// Configurable operational profile controlling resource aggressiveness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalMode {
    Eco,
    Balanced,
    Turbo,
    RamFocus,
    GpuFocus,
}

/// Hardware and resource capabilities advertised by a node.
#[derive(Debug, Clone)]
pub struct ResourceSpec {
    pub cpu_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub gpu_name: Option<String>,
    pub vram_mb: u64,
}

/// Thermal and health state used for proactive workload throttling/migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    Healthy,
    WarmThrottled,
    OverheatedDraining,
}

/// Snapshot of a connected node in the Nex mesh.
#[derive(Debug, Clone)]
pub struct NodeSnapshot {
    pub node_id: String,
    pub os_name: String,
    pub io_backend: String,
    pub gpu_backend: String,
    pub role: NodeRole,
    pub mode: OperationalMode,
    pub resources: ResourceSpec,
    pub max_temp_celsius: Option<f32>,
    pub health: HealthStatus,
}
