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
