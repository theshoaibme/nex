# Nex — Distributed Resource Pooling & Compute Architecture

**Nex** is a high-performance, ultra-low-latency, cross-platform distributed resource-sharing system written in **Rust** (with **C++20 / CUDA / SIMD / Assembly** for compute hot paths). It unifies CPU, RAM, GPU, Network, and pluggable encrypted Storage across local PCs, remote machines, and cloud servers into a single logical cluster.

## System Architecture

```mermaid
flowchart TB
    subgraph Access["🎛️ Control & Distribution"]
        direction LR
        UI["🖥️ Web / Desktop UI"]
        CLI["⌨️ nex CLI"]
        DOC["🐳 nex-node"]
    end

    subgraph Cloud["☁️ Cloud Nodes · Training & GPU"]
        direction LR
        COLAB["📓 Google Colab"]
        KAGGLE["🧪 Kaggle"]
        VM["🖥️ Cloud VMs"]
    end

    subgraph Core["🧠 nex-core · Orchestration"]
        direction LR
        ROOT["👑 nex-root"]
        SCHED["⚡ Dynamic Scheduler"]
        API["🔌 HTTP / IPC Bridge"]
        WAL["📜 WAL & Checkpoints"]
    end

    subgraph Sec["🛡️ nex-sec · Zero-Trust"]
        direction LR
        ID["🔑 Ed25519 + Share Pin"]
        MTLS["🔒 mTLS + X25519"]
        RBAC["🛂 RBAC & Cap Tokens"]
        GUARD["🚨 Sandbox & Quarantine"]
    end

    subgraph Net["🌐 nex-net · P2P Mesh"]
        direction LR
        LAN["📡 mDNS / UDP LAN"]
        WAN["🕳️ QUIC NAT Punch"]
        CODEC["🗜️ rkyv + LZ4/Zstd"]
    end

    subgraph Resources["⚙️ Resource Pool & Telemetry"]
        direction LR
        MEM["🧬 nex-mem · RAM Pool"]
        PRE["🔄 Preempt & Spill"]
        COMP["🚀 C++20 / CUDA / SIMD"]
        HEALTH["🌡️ nex-health · Thermal"]
    end

    subgraph Store["💾 nex-store · Encrypted Storage"]
        direction LR
        ENC["🔐 AES-GCM / BLAKE3"]
        NVME["💿 Local NVMe"]
        OBJ["☁️ S3 / R2"]
        HF["🤗 Private HF"]
    end

    subgraph HAL["🧩 nex-hal · OS Primitives"]
        direction LR
        LNX["🐧 Linux · io_uring"]
        MAC["🍎 macOS · kqueue/Metal"]
        WIN["🪟 Windows · IOCP/DirectML"]
    end

    Access --> API
    API --> Core
    Cloud -->|Outbound QUIC + Pin| WAN
    Core <--> Sec
    Core --> Net
    Net <--> Resources
    Core --> Resources
    HEALTH -.->|Throttle / Migrate| SCHED
    MEM <--> PRE
    PRE -.-> NVME
    Resources <--> ENC
    ENC --> NVME
    ENC --> OBJ
    ENC --> HF
    Resources --> HAL
    Net --> HAL
```

## Core Design Principles

1. **Serverless Local P2P & Control Separation**
   - **Zero-Server Local Mesh:** On a local network (LAN/Ethernet/Wi-Fi), PCs auto-discover each other via **mDNS / UDP broadcast** and form a direct peer-to-peer mesh—no central cloud server required.
   - **Dynamic Coordinator (`nex-root`) / Leader Election:** Any local PC can act as the lightweight scheduler/initiator (`tokio` + `io_uring` / `kqueue` / `IOCP`) for a job, while heavy tensor/data traffic flows **peer-to-peer** via **QUIC (`quinn`) / RDMA** with zero-copy serialization (`rkyv`).

2. **5 Resource Pillars (Trait-Based Pluggable Abstractions)**
   - **CPU:** Distributed task scheduling and async orchestration.
   - **RAM:** Unified memory pooling, local LRU/LFU caching, and async prefetching.
   - **GPU:** Distributed model inference/training (pipeline & tensor sharding via `candle` / `burn` / C++ CUDA/ROCm/Metal/DirectML).
   - **Storage (`nex-store`):** Pluggable virtual storage backends (local NVMe, S3, private Hugging Face repos, or any object store).
   - **Network (`nex-net`):** Cross-country WAN connectivity via **QUIC NAT traversal / hole-punching** and topology-aware routing.

3. **Top-Notch Zero-Trust Security (`nex-sec`)**
   - **Node Identity & Transport:** **Ed25519** node identity keys + mutual TLS (**mTLS**) for all control and P2P channels.
   - **Client-Side Encryption:** Data is encrypted *before* leaving the node using hardware-accelerated **AES-256-GCM (AES-NI / ARMv8)** or **XChaCha20-Poly1305**—ensuring remote storage providers only store encrypted chunks.
   - **Sandboxed Execution:** Isolated worker execution to protect host machines.

4. **Caching & Bandwidth Optimization**
   - **Content-Addressed Caching (`BLAKE3`):** Model weights and data blocks are hashed with SIMD-accelerated **BLAKE3** and cached in RAM/NVMe to eliminate redundant transfers.
   - **Adaptive Compression & Delta Sync:** **LZ4 / Zstd** compression (enabled dynamically on bandwidth-constrained WAN links, bypassed on ultra-fast LAN/RDMA) and block-level delta synchronization.

5. **Cross-Platform Single Binary (`nex-hal`)**
   - Single native executable (`nex root`, `nex join <token>`, `nex run`) supporting:
     - **Linux:** `io_uring` + CUDA / ROCm
     - **macOS:** `kqueue` + Apple Silicon **Metal** (Unified Memory)
     - **Windows:** `IOCP` + CUDA / DirectML

6. **Device Health & Thermal Telemetry (`nex-health`)**
   - Real-time monitoring of **CPU, GPU, and RAM temperatures**, thermal throttling states, fan/power draw, and memory pressure on every connected device.
   - If a device approaches thermal limits, `nex-agent` alerts `nex-root` to dynamically throttle or migrate workloads to cooler, healthy nodes.

