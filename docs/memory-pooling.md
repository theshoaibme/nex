# Nex — Distributed RAM Pooling & Local-User Preemption (`nex-mem`)

When a task requires more RAM (e.g., 10–24 GB) than a single PC has available, Nex pools memory across multiple connected PCs while guaranteeing the local machine owner never experiences freezes or Out-Of-Memory (OOM) crashes.

## 1. Soft-Reservation & Safety Watermarks
- Nodes advertise **available headroom** rather than hard-locking all physical RAM, always reserving a configurable local safety buffer (via runtime config, never hardcoded).
- `nex-health` continuously monitors local memory pressure alongside thermal sensors.

## 2. Handling Sudden Local RAM Spikes (Preemption Protocol)
If a local PC user suddenly consumes more RAM while remote pages are allocated on that machine:

1. **Live Peer-to-Peer Page Migration:** `nex-agent` detects the memory-pressure watermark and immediately streams cold/LRU allocated pages over **QUIC** to another healthy peer in the mesh with spare RAM.
2. **LZ4 Compression & Atomic NVMe Spill:** Pages that cannot migrate fast enough are compressed in-memory with **LZ4** or spilled atomically to the **WAL / local NVMe** cache—freeing physical RAM for the local user within milliseconds.
3. **Transparent Page-In:** If the distributed task later accesses a migrated or spilled page, `nex-mem` fetches it transparently by **BLAKE3** page ID from the new peer or NVMe cache—preventing crashes or data loss.

## 3. Headroom-First Auto-Allocation & Operational Modes
- **Headroom-First Balancing:** The scheduler continuously ranks nodes by free RAM/VRAM and thermal headroom, automatically drawing more resources from the idlest nodes.
- **Configurable Operational Modes:**
  - `Eco`: Uses only idle headroom with strict thermal/power caps.
  - `Balanced`: Auto-balances across nodes with instant local-user preemption.
  - `Turbo`: Maximizes pooled GPU/RAM/CPU throughput for heavy AI workloads.
  - `RamFocus` / `GpuFocus`: Prioritizes either memory-heavy or VRAM-heavy allocation.
