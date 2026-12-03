use nex_core::ResourceSpec;

/// Describes the OS kernel async I/O and compute/rendering backends.
#[derive(Debug, Clone)]
pub struct HalCapabilities {
    pub os_name: String,
    pub io_backend: String,
    pub gpu_backend: String,
}

/// Probes the host OS for kernel I/O primitives, GPU/CPU fallback, and CPU core count.
pub fn probe_host() -> (HalCapabilities, ResourceSpec) {
    let (os_name, io_backend, gpu_backend) = detect_platform_backends();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let caps = HalCapabilities {
        os_name,
        io_backend,
        gpu_backend,
    };
    let resources = ResourceSpec {
        cpu_cores,
        total_ram_mb: 0,
        available_ram_mb: 0,
        gpu_name: None,
        vram_mb: 0,
    };
    (caps, resources)
}

fn detect_platform_backends() -> (String, String, String) {
    #[cfg(target_os = "macos")]
    {
        (
            "macOS".to_string(),
            "kqueue".to_string(),
            "Metal (CPU software fallback ready)".to_string(),
        )
    }
    #[cfg(target_os = "linux")]
    {
        (
            "Linux".to_string(),
            "io_uring".to_string(),
            "CUDA/ROCm/Vulkan (CPU software fallback ready)".to_string(),
        )
    }
    #[cfg(target_os = "windows")]
    {
        (
            "Windows".to_string(),
            "IOCP".to_string(),
            "CUDA/DirectML (CPU software fallback ready)".to_string(),
        )
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        (
            std::env::consts::OS.to_string(),
            "posix-poll".to_string(),
            "CPU software fallback".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_host_cores() {
        let (caps, res) = probe_host();
        assert!(!caps.io_backend.is_empty());
        assert!(res.cpu_cores >= 1);
    }
}
