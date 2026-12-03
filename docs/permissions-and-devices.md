# Nex — Root Permissions, RBAC & Multi-Device Tracking

## 1. Root Permission Management & RBAC
From the root/coordinator interface (`nex-root` or local cluster leader), administrators control exact permissions for every connected device and user:

- **Role-Based Access Control (RBAC):**
  - `admin`: Full cluster control, node admission/revocation, key rotation, and global scheduling policy.
  - `operator`: Submit jobs, deploy models, and inspect cluster telemetry without modifying security keys.
  - `worker`: Contribute local CPU/RAM/GPU/Storage within strict resource quotas; cannot view or access other nodes' jobs.
  - `storage-only`: Provide encrypted chunk storage without executing compute workloads.
- **Per-Device Resource Quotas:** Each device owner can cap how much CPU, RAM, GPU VRAM, disk, and bandwidth their machine shares with the cluster.
- **Scoped Capability Tokens:** Every job execution uses short-lived, Ed25519-signed capability tokens—if a permission is revoked at the root, active tasks on that node terminate immediately.

## 2. Simultaneous Multi-Device Connectivity (10–12+ Devices & Beyond)
- **Concurrent QUIC Mesh:** `nex` handles **10–12+ simultaneous devices** (and scales to hundreds) using non-blocking async I/O (`tokio` + `quinn`) with multiplexed streams per peer.
- **Live Device Registry:** Tracks every connected device in real time:
  - Device ID (Ed25519 public key) & OS (`macOS`, `Windows`, `Linux`)
  - Available vs. allocated CPU, RAM, GPU VRAM, and Storage
  - Network RTT latency & link type (LAN Ethernet, Wi-Fi, WAN)
  - Live thermal health state (`Healthy`, `Warm/Throttled`, `Overheated/Draining`)
