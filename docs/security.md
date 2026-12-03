# Nex — Zero-Trust Security & Compromise Resilience

Nex is designed under a **zero-trust, breach-containment** model: no node is trusted implicitly, and a compromise of any single device or network segment must not expose data or allow lateral movement to other nodes.

## 1. Identity, Transport & Forward Secrecy
- **Node Identity (`Ed25519`):** Every node generates a hardware-backed or OS-keystore-protected Ed25519 keypair.
- **Mutual TLS (`mTLS`) over QUIC:** All control and P2P data channels require mutual authentication.
- **Perfect Forward Secrecy (PFS):** Session keys are negotiated via ephemeral **X25519** key exchange and rotated automatically, so compromising a long-term key cannot decrypt past traffic.

## 2. Data & Storage Encryption
- **Client-Side AEAD:** All data, model shards, and storage chunks are encrypted *before* leaving the source node using hardware-accelerated **AES-256-GCM (AES-NI / ARMv8)** or **XChaCha20-Poly1305**.
- **Integrity Verification (`BLAKE3`):** Every block and tensor chunk is verified against its **BLAKE3** content hash to detect tampering or corruption immediately.
- **Zero-Knowledge Remote Storage:** External backends (e.g., private Hugging Face repos, S3) only ever store encrypted, content-addressed chunks.

## 3. Breach Containment & Blast-Radius Reduction
- **Least-Privilege Capability Tokens:** Nodes only receive scoped, time-bound capability tokens for the specific job/shard they are assigned—never cluster-wide admin access.
- **Compromise Isolation & Auto-Quarantine:** If a node fails heartbeat attestation, runtime integrity checks, or exhibits anomalous behavior, peers immediately revoke its Ed25519 identity from the cluster allowlist, drop its connections, and rotate active session keys.
- **OS-Level Sandboxing:** Worker workloads run inside strict sandboxes (Linux `namespaces`/`seccomp`, macOS Sandbox, Windows Job Objects/AppContainer) so untrusted compute cannot access host files or credentials.

## 4. Runtime & Supply-Chain Integrity
- **Binary Attestation:** Nodes verify signed `nex` binary hashes before joining the mesh.
- **Continuous Vulnerability Scanning:** Automated `cargo audit` and `cargo deny` checks in CI/CD to catch vulnerable Rust/C++ dependencies early.
