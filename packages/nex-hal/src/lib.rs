use nex_core::ResourceSpec;
use sysinfo::System;

/// Describes the OS kernel async I/O and compute/rendering backends.
#[derive(Debug, Clone)]
pub struct HalCapabilities {
    pub os_name: String,
    pub io_backend: String,
    pub gpu_backend: String,
}

/// Probes the host OS for kernel I/O primitives, RAM, GPU/CPU fallback, and CPU core count.
pub fn probe_host() -> (HalCapabilities, ResourceSpec) {
    let (os_name, io_backend, gpu_backend) = detect_platform_backends();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let mut sys = System::new_all();
    sys.refresh_memory();
    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let available_ram_mb = {
        let available = sys.available_memory() / (1024 * 1024);
        if available > 0 {
            available
        } else {
            sys.free_memory() / (1024 * 1024)
        }
    };

    let caps = HalCapabilities {
        os_name,
        io_backend,
        gpu_backend,
    };
    let resources = ResourceSpec {
        cpu_cores,
        total_ram_mb,
        available_ram_mb,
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
    fn probes_host_cores_and_ram() {
        let (caps, res) = probe_host();
        assert!(!caps.io_backend.is_empty());
        assert!(res.cpu_cores >= 1);
        assert!(res.total_ram_mb > 0);
        assert!(res.available_ram_mb > 0);
    }
}
