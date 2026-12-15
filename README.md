# Nex

Ultra-low-latency, zero-trust distributed resource pooling system in **Rust** (+ C++/SIMD).

## Quick start (local mesh)

```bash
cargo run -p nex-cli -- start
# other terminal (same NEX_HOME):
cargo run -p nex-cli -- pin create
# guest (different NEX_HOME):
cargo run -p nex-cli -- join --pin <CODE> --peer 127.0.0.1:47822
cargo run -p nex-cli -- status
```

See [Implementation Status](docs/implementation-status.md) for what is implemented vs deferred.

## Documentation

- [Implementation Status](docs/implementation-status.md)
- [Master Technical Blueprint (Concise)](docs/blueprint.md)
- [Phased Implementation Plan](docs/implementation-plan.md)
- [Architecture Overview](docs/architecture.md)
- [Core Execution Lifecycle](docs/core-execution.md)
- [Native Desktop App & CLI (`nex-ui`)](docs/ui-and-dx.md)
- [Zero-Trust Security & Compromise Resilience](docs/security.md)
- [Root Permissions, RBAC & Multi-Device Tracking](docs/permissions-and-devices.md)
- [Cross-Platform Compatibility (`nex-hal`)](docs/cross-platform.md)
- [Networking, Caching & Bandwidth Optimization](docs/networking.md)
- [Device Health & Thermal Telemetry](docs/health-monitoring.md)
- [Distributed RAM Pooling & Preemption](docs/memory-pooling.md)
- [Pluggable Encrypted Storage](docs/storage.md)
