# Nex — Core Execution Lifecycle (`nex-core`)

This document describes how **Nex** operates from the core—tying together discovery, zero-trust security, thermal health, caching, and ultra-low-latency execution into one continuous loop.

## End-to-End Core Flow

1. **Boot & Hardware Probe (`nex-hal` + `nex-health`):**
   - A single native binary (`nex`) starts on macOS (`kqueue`/Metal), Windows (`IOCP`/CUDA/DirectML), or Linux (`io_uring`/CUDA/ROCm).
   - It immediately probes available CPU cores, RAM, GPU VRAM, local NVMe cache, and baseline thermal sensors.
2. **Zero-Server Discovery & Mesh Join (`nex-net`):**
   - On LAN, peers auto-discover via **mDNS / UDP broadcast** with zero central server.
   - Across WAN/countries, nodes connect via **QUIC** NAT hole-punching.
3. **Zero-Trust Handshake & RBAC (`nex-sec`):**
   - Peers authenticate using **Ed25519** keys + **mTLS** with ephemeral **X25519** session keys.
   - The root/leader checks the node's **RBAC role**, resource quotas, and binary integrity hash before admitting it to the active pool (10–12+ simultaneous devices).
4. **Telemetry & Thermal Loop:**
   - Every node streams lightweight async heartbeats containing live free RAM/VRAM, network RTT, and **CPU/RAM/GPU temperatures**.
   - Overheating or anomalous nodes are throttled, drained, or quarantined automatically.
5. **Job Submission & Dynamic Scheduling:**
   - When a user runs a job (e.g., an AI model or compute task), `nex-root` / leader splits it based on real-time capacity, thermal headroom, and network topology (LAN first, WAN with prefetching).
   - Scoped, short-lived capability tokens are issued to selected workers.
6. **Cached, Encrypted P2P Execution & Storage (`nex-store`):**
   - Required model/data chunks are checked in local **BLAKE3** RAM/NVMe cache first.
   - Missing chunks are fetched P2P or from encrypted pluggable storage (local, S3, Hugging Face) using **AES-256-GCM / XChaCha20-Poly1305** and adaptive **LZ4 / Zstd** compression.
   - Compute kernels run inside OS sandboxes using **C++20 / CUDA / SIMD / Assembly** hot paths, streaming results back in real time.
