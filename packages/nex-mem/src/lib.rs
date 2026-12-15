use nex_core::OperationalMode;
use std::collections::HashMap;

/// Action taken when a local node's free RAM drops below its safety watermark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreemptionAction {
    /// Migrate cold pages to a peer node with higher headroom.
    MigrateToPeer { page_id: u64, target_node: String },
    /// Compress and spill pages to local NVMe WAL if no peer has spare RAM.
    SpillToNvme { page_id: u64 },
}

/// Distributed memory pool manager with soft-reservation and local-user preemption.
#[derive(Debug, Default)]
pub struct MemoryPool {
    local_pages: HashMap<u64, Vec<u8>>,
    spilled_pages: HashMap<u64, Vec<u8>>,
    pub safety_watermark_mb: u64,
}

impl MemoryPool {
    pub fn new(safety_watermark_mb: u64) -> Self {
        Self {
            local_pages: HashMap::new(),
            spilled_pages: HashMap::new(),
            safety_watermark_mb,
        }
    }

    pub fn allocate_page(&mut self, page_id: u64, data: Vec<u8>) {
        self.local_pages.insert(page_id, data);
    }

    /// Computes allocation aggressiveness multiplier based on operational mode.
    pub fn mode_budget_ratio(mode: OperationalMode) -> f32 {
        match mode {
            OperationalMode::Eco => 0.35,
            OperationalMode::Balanced => 0.65,
            OperationalMode::Turbo | OperationalMode::RamFocus => 0.90,
            OperationalMode::GpuFocus => 0.55,
        }
    }

    /// Triggered when local user RAM usage spikes below `safety_watermark_mb`.
    pub fn preempt_for_local_user(
        &mut self,
        local_free_mb: u64,
        best_peer_id: Option<&str>,
    ) -> Vec<PreemptionAction> {
        if local_free_mb >= self.safety_watermark_mb {
            return Vec::new();
        }
        let mut actions = Vec::new();
        let page_ids: Vec<u64> = self.local_pages.keys().copied().collect();
        for pid in page_ids {
            if let Some(bytes) = self.local_pages.remove(&pid) {
                if let Some(peer) = best_peer_id {
                    actions.push(PreemptionAction::MigrateToPeer {
                        page_id: pid,
                        target_node: peer.to_string(),
                    });
                } else {
                    self.spilled_pages.insert(pid, bytes);
                    actions.push(PreemptionAction::SpillToNvme { page_id: pid });
                }
            }
        }
        actions
    }

    pub fn local_page_count(&self) -> usize {
        self.local_pages.len()
    }

    pub fn spilled_page_count(&self) -> usize {
        self.spilled_pages.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preemption_migrates_or_spills_when_local_ram_low() {
        let mut pool = MemoryPool::new(4096);
        pool.allocate_page(1, vec![0u8; 64]);
        pool.allocate_page(2, vec![1u8; 64]);

        let actions = pool.preempt_for_local_user(2048, Some("peer-node-02"));
        assert_eq!(actions.len(), 2);
        assert_eq!(pool.local_page_count(), 0);
    }
}
