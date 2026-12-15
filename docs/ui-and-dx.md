# Nex — Native Desktop App, CLI & Docker Distribution (`nex-ui`)

Nex supports flexible distribution across desktop, headless CLI, and containerized environments:

## 1. Native Rust Desktop App (Ultra-Low Footprint)
- **Minimal-Resource UI:** Built with **100% Pure Rust GPU UI (`Slint` / `Iced`)** or **Tauri + SolidJS**—no bundled Chromium, minimal RAM overhead, and tiny binary size (few MBs via `lto = "fat"`, `strip = true`, `panic = "abort"`).
- **Native Installers:** Packaged as `.dmg` (macOS), `.msi`/`.exe` (Windows), and `.deb`/`.AppImage` (Linux).
- **Capabilities:** One-click cluster join, live topology map (10–12+ devices), CPU/RAM/GPU thermal gauges, RBAC permissions, and encrypted storage controls.

## 2. Standalone Headless Binary (`nex`)
- Single static Rust binary for minimal-footprint headless nodes (`nex start`, `nex pin create`, `nex join --pin <code> [--peer host:port]`, `nex status`, `nex probe`, `nex verify-all`).
- **Share Pin** is the lightweight local join path (no desktop UI required). Desktop topology / one-click join remains a future `nex-ui` surface that will consume the same daemon control socket.

## 3. Docker Container (`nex-node`)
- Lightweight distroless/Alpine-based Docker image for instant, reproducible deployment on Linux hosts, servers, or isolated worker sandboxes.
- Supports **NVIDIA Container Toolkit (`--gpus all`)** and host-network/QUIC port mapping for near-native P2P and GPU performance.
