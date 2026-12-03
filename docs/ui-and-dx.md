# Nex — Native Desktop App & CLI (`nex-ui`)

Nex delivers a **fast, Rust-based native desktop application** alongside a lightweight **CLI** (`nex`), with zero browser or IDE dependencies required.

## 1. Native Rust Desktop App
- **Recommended Stack:** **Tauri (Rust backend) + SolidJS** (zero Virtual DOM, fine-grained reactivity) or **100% Pure Rust GPU-rendered UI (`Iced` / `Slint`)** for maximum speed and minimal RAM footprint.
- **Instant Cluster Control:** One-click connect/join (`nex join`), live topology map of all 10–12+ connected devices (macOS, Windows, Linux).
- **Live Health & Thermal Telemetry:** Real-time CPU, RAM, GPU VRAM, and **device temperature** gauges with thermal-throttle alerts.
- **Permissions & Storage:** Manage RBAC roles, per-device resource quotas, and pluggable encrypted storage backends (local, S3, Hugging Face).

## 2. Lightweight CLI (`nex`)
- Headless mode for power users and automated servers: `nex start`, `nex join <token>`, `nex status`, `nex run`.
