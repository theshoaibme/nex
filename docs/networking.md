# Nex — Networking, Caching & Bandwidth Optimization

## 1. Serverless Local P2P & WAN Connectivity
- **Zero-Server LAN Discovery:** On local networks, `nex` nodes auto-discover each other via **mDNS / UDP broadcast** and form a direct peer-to-peer mesh with no central server required.
- **Share Pin join (implemented):** A host runs `nex start` then `nex pin create` to mint a short-lived **6-digit Share Pin**. A guest joins with `nex join --pin <code> [--peer host:discovery_port]`. Pin redeem happens over UDP discovery; admitted peers connect over **QUIC (`quinn`)**. Use `--peer` when broadcast/mDNS is blocked (VLAN / AP isolation).
- **WAN & Cross-Country Traversal:** Across networks and firewalls, nodes establish encrypted **QUIC (`quinn`)** tunnels using NAT hole-punching and optional relay fallback.
- **Zero-Copy Transport:** Messages and tensor metadata use zero-copy serialization (`rkyv`) on top of `io_uring` (Linux), `kqueue` (macOS), and `IOCP` (Windows).

## 2. Content-Addressed Caching (`BLAKE3`)
- Every model weight, tensor shard, and storage block is hashed with SIMD-accelerated **BLAKE3**.
- Nodes maintain a two-tier local cache (**RAM + NVMe**). If a block is already cached locally or on a LAN peer, it is never re-downloaded over WAN.

## 3. Bandwidth Optimization
- **Adaptive Compression:** Real-time **LZ4 / Zstd** compression is applied dynamically on bandwidth-constrained WAN links and bypassed on high-speed LAN/RDMA links.
- **Delta Sync:** Only modified blocks/chunks are transmitted during state or checkpoint updates.
- **Topology-Aware Routing:** The scheduler prioritizes low-latency, high-bandwidth LAN peers for tightly coupled compute and routes parallel/batch workloads to remote nodes with async prefetching.
