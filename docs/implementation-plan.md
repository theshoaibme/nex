# Nex — Phased Implementation Plan

This plan covers the complete end-to-end build of **Nex** before any production code is written.

## Phase 1: Rust Workspace, HAL & Health Telemetry
- Set up Cargo workspace (`nex-core`, `nex-hal`, `nex-health`, `nex-cli`).
- Implement cross-platform hardware probing (CPU, RAM, GPU, NVMe) on macOS (`kqueue`/Metal), Windows (`IOCP`/CUDA/DirectML), and Linux (`io_uring`/CUDA/ROCm).
- Implement real-time thermal & memory-pressure monitoring (`nex-health`) with soft/hard threshold events.

## Phase 2: Serverless P2P Mesh & Zero-Trust Security
- Implement LAN auto-discovery via **mDNS / UDP broadcast** (`nex-net`) with zero central server.
- Add **QUIC (`quinn`)** transport with WAN NAT hole-punching and zero-copy serialization (`rkyv`).
- Implement **Ed25519** node identity, **mTLS** + **X25519** forward secrecy, **RBAC** capability tokens, and compromise auto-quarantine (`nex-sec`).

## Phase 3: Encrypted Pluggable Storage & Smart Caching
- Define uniform `StorageBackend` trait (`nex-store`) for local NVMe, S3, and private Hugging Face repos.
- Add client-side **AES-256-GCM / XChaCha20-Poly1305** encryption and **BLAKE3** content-addressed RAM/NVMe caching.
- Add adaptive **LZ4 / Zstd** compression and block-level delta sync.

## Phase 4: Ultra-Low-Latency Compute & Dynamic Scheduler
- Build **C++20 / CUDA / SIMD** compute hot-path bindings via `cxx` FFI (`nex-runtime`).
- Implement latency-aware, thermal-aware dynamic scheduler (`nex-root` / leader election) supporting 10–12+ simultaneous nodes and seamless checkpoint migration.
- Enforce OS-level worker sandboxing (`namespaces`/`seccomp`, macOS Sandbox, Windows Job Objects).

## Phase 5: Native Rust Desktop App, Hardening, Docker & Packaging
- Build **Ultra-Low-Footprint Native Rust Desktop App** (**Pure Rust `Slint`/`Iced`** or **Tauri + SolidJS**) connected directly to the local `nex` daemon via IPC.
- Apply release binary hardening (`lto = "fat"`, `strip = "symbols"`, `panic = "abort"`, string obfuscation, anti-debugging, and OS code signing).
- Finalize `nex` headless CLI (`start`, `join`, `status`, `run`).
- Create multi-arch **Docker** image (`nex-node`) with GPU passthrough (`--gpus all`).
- Package native installers (`.dmg`, `.msi`, `.deb`/`.AppImage`) and standalone binaries for macOS, Windows, and Linux.

## Risk Mitigation & Architectural Fixes

| Risk / Failure Mode | Crate | Architectural Fix & Mitigation Plan |
| :--- | :--- | :--- |
| **LAN mDNS Blocked (VLAN / AP Isolation)** | `nex-net` | Add fallback **direct peer IP/token join** (`nex join <ip:port> <token>`), LAN subnet unicast probing, and cached peer list reconnection. |
| **WAN Symmetric NAT / Relay Latency** | `nex-net` | Implement **ICE-like QUIC hole-punching** with multi-path probing + lightweight encrypted **TURN-style QUIC relay fallback** and adaptive Zstd compression. |
| **Leader Failover & Split-Brain** | `nex-core` | Use **Raft-lite / lease-based leader election** with monotonic fencing tokens (`epoch`) on every job/WAL entry so stale leaders cannot commit or duplicate tasks. |
| **RAM Preemption Page-In Latency** | `nex-mem` | Add **predictive watermark pre-migration** (start streaming cold pages at 75% local RAM before 90% spike), asynchronous prefetching, and **ZRAM/LZ4** fast spill before NVMe. |
| **Heterogeneous GPU & FFI Mismatches** | `nex-hal` | Enforce **canonical FP16/BF16/FP32 tensor contracts** at the scheduler boundary, capability-tag nodes by backend (`CUDA`/`ROCm`/`Metal`/`DirectML`), and isolate C++20 `cxx` FFI behind feature flags. |
| **Thermal Ping-Pong Migration** | `nex-health` | Apply **hysteresis thresholds + cooldown windows** (e.g., throttle at 80°C, migrate only if sustained >88°C for N seconds, and block re-assignment until <70°C). |
| **Quarantine False Positives & OS Flags** | `nex-sec` | Replace single-miss drops with **reputation/grace-window scoring** (N consecutive failed attestations or RTT-adjusted timeouts) and use **official OS code signing + notarization** instead of invasive anti-debug tricks that trigger AV/Gatekeeper. |
