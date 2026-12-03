# Nex — Zero-Trust Security & Compromise Resilience

Nex is designed under a **zero-trust, breach-containment** model: no node is trusted implicitly, and a compromise of any single device or network segment must not expose data or allow lateral movement to other nodes.

## 1. Identity, Transport & Forward Secrecy
- **Node Identity (`Ed25519`):** Every node generates a hardware-backed or OS-keystore-protected Ed25519 keypair.
- **Mobile Passkey / Secure Enclave Auth:** Admin authorization and cluster join approvals support **FIDO2 / Passkey** hardware-backed keys stored on the user's phone/device.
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

## 5. Binary Hardening & Anti-Reverse-Engineering
- **Compile-Time Stripping & Obfuscation:** Release builds use `strip = "symbols"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` (eliminating debug/panic string tables), and compile-time string/literal obfuscation for sensitive protocol paths.
- **Anti-Debugging & Self-Integrity:** Runtime debugger/ptrace detection and **BLAKE3** self-integrity checks before loading keys.
- **Zero Embedded Secrets:** No master keys or static credentials are ever compiled into the binary; all cluster access relies on OS keystore-backed **Ed25519** keys and short-lived peer-issued capability tokens, so reverse-engineering the binary reveals no user data or cluster access.
- **OS Code Signing:** Binaries are signed and notarized on macOS, Windows, and Linux.
