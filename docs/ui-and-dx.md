# Nex — User Interface & Developer Experience (`nex-ui`)

Nex combines an **embedded local Web Dashboard** with a **VS Code Extension** (for 1-click `.ipynb`-style execution), backed by the same local Rust daemon.

## 1. Embedded Local Web Dashboard (Cluster Control Center)
- **Zero-Install Delivery:** Served directly by the `nex` binary on `http://127.0.0.1:7070` via `axum` + WebSockets.
- **Live Cluster View:** Real-time topology of all 10–12+ connected devices (macOS, Windows, Linux), LAN/WAN latency, and link status.
- **Thermal & Resource Telemetry:** Live charts for CPU, RAM, GPU VRAM, and **device temperatures** with instant thermal-throttling alerts.
- **RBAC & Storage Controls:** Manage node permissions, resource quotas, and encrypted storage backends (local, S3, Hugging Face).

## 2. VS Code Extension (1-Click Notebook / Script Execution)
- **`.ipynb`-Style Experience:** Adds a **"Run on Nex"** button on notebook cells, Python scripts, and AI model configs inside VS Code.
- **Live Inline Telemetry:** Streams job output, allocated GPUs across the mesh, and thermal/VRAM status directly in the VS Code status bar and panel.

## 3. Optional Native Desktop App (Tauri)
- Because `nex` is built in Rust, the Web Dashboard can also be wrapped with **Tauri** into a tiny (<10 MB) native macOS/Windows/Linux system-tray app for one-click start/stop and health notifications.
