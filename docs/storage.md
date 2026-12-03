# Nex — Pluggable Encrypted Storage (`nex-store`)

Nex abstracts storage behind a uniform Rust trait so any local or remote storage backend can be plugged in without changing application or compute logic.

## 1. Supported & Pluggable Backends
- **Local NVMe / Disk Pool:** Direct high-speed local block and chunk storage across cluster nodes.
- **Object Storage:** S3-compatible buckets (Cloudflare R2, AWS S3, MinIO, GCS).
- **Platform Storage:** Private Hugging Face repositories or dataset stores used as encrypted chunked object backends.

## 2. Zero-Knowledge Client-Side Encryption
- All chunks are encrypted **on the client** with **AES-256-GCM** or **XChaCha20-Poly1305** and verified with **BLAKE3** before upload.
- Keys remain strictly on authorized cluster nodes—storage providers only ever see opaque, content-addressed encrypted blobs.
