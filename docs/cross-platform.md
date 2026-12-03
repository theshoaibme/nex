# Nex — Cross-Platform Compatibility (`nex-hal`)

Nex compiles to a **single native binary** with zero runtime VM overhead, delivering smooth native performance across **macOS**, **Windows**, and **Linux**.

| Platform | Async I/O | GPU / Compute Backend | Sandboxing |
| :--- | :--- | :--- | :--- |
| **macOS** | `kqueue` | Apple Silicon **Metal** (Unified Memory) | macOS Sandbox |
| **Windows** | `IOCP` | **CUDA** / **DirectML** / Vulkan | Job Objects / AppContainer |
| **Linux** | `io_uring` | **CUDA** / **ROCm** / Vulkan | `namespaces` + `seccomp` + `cgroups` |

- **Uniform Trait Layer:** Networking, memory allocation, thermal sensors, and GPU compute are abstracted behind clean Rust traits so mixed clusters (e.g., a MacBook, a Windows gaming PC, and Linux servers) work together seamlessly.
