# Nex — Implementation Status Report

**Date:** 2026-12-14  
**Scope:** Core backend local mesh + Share Pin (backend-first pass)

## How to exercise the core path

```bash
# Terminal A (host)
export NEX_HOME=/tmp/nex-host
cargo run -p nex-cli -- start --discovery-port 47822

# Terminal B
export NEX_HOME=/tmp/nex-host
cargo run -p nex-cli -- pin create

# Terminal C (guest — separate identity home)
export NEX_HOME=/tmp/nex-guest
cargo run -p nex-cli -- join --pin <CODE> --peer 127.0.0.1:47822

# Status (against host home)
export NEX_HOME=/tmp/nex-host
cargo run -p nex-cli -- status
```

Integration coverage: `cargo test -p nex-net --test local_mesh`

## Status matrix (docs vs code)

| Area | Docs intent | Status | Notes |
|------|-------------|--------|-------|
| Workspace crates | Phase 1 | **Implemented** | 8 members + real deps |
| HAL probe (CPU/RAM) | Phase 1 | **Partial** | Real cores + RAM via `sysinfo`; GPU/NVMe still stub |
| Thermal thresholds | Phase 1 | **Implemented** | Env-driven; heartbeats refresh health |
| Share Pin join | Invented + documented | **Implemented** | 6-digit pin, TTL, redeem limit |
| LAN UDP discovery | Phase 2 | **Partial** | Announce + pin offer/redeem; not full mDNS |
| QUIC mesh | Phase 2 | **Partial** | Local QUIC + heartbeats; no WAN/NAT/relay |
| Ed25519 identity | Phase 2 | **Implemented** | Persisted under `$NEX_HOME` |
| BLAKE3 tokens | Phase 2/3 | **Partial** | Real BLAKE3 keyed MAC; chunk seal still XOR demo |
| Peer registry + TTL | Core | **Implemented** | `PeerRegistry` + expire |
| Daemon CLI | Phase 5 | **Partial** | `start` / `pin create` / `join` / `status` / `stop`; no `run` jobs |
| Desktop UI / topology map | Phase 5 | **Missing** | Deferred (no Figma; backend-first) |
| WAN NAT / TURN | Phase 2 risk | **Missing** | Deferred |
| `nex-runtime` / CUDA | Phase 4 | **Missing** | Deferred |
| S3/HF storage | Phase 3 | **Missing** | Local CAS only |
| Raft-lite leader | Phase 4 | **Missing** | Deferred |
| Docker / installers | Phase 5 | **Missing** | Deferred |

## Test results (this pass)

- Unit tests across workspace: **pass**
- E2E `share_pin_joins_two_local_daemons`: **pass**
- E2E `wrong_pin_is_rejected`: **pass**

## Remaining gaps (next passes)

1. Desktop Share Pin UI + live PC topology graph (`nex-ui`)
2. mDNS (in addition to UDP broadcast) and WAN hole-punch/relay
3. Job scheduler / `nex run`, WAL checkpoints, Raft-lite
4. Production AEAD for storage chunks; GPU/NVMe HAL depth
5. Packaging (Docker, `.dmg` / `.msi`)
