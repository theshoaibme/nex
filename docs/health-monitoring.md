# Nex — Device Health & Thermal Telemetry (`nex-health`)

Every device running `nex-agent` continuously monitors its hardware health to prevent thermal damage, silent throttling, and unexpected crashes.

## 1. Monitored Metrics (Cross-Platform)
- **CPU:** Core temperatures, package thermal throttling flags, per-core utilization, and load average.
- **GPU:** VRAM temperature, core temperature, power draw (Watts), fan speed, and utilization (`nvml-wrapper` on NVIDIA, ROCm/Metal/DirectML backends on AMD/Apple/Windows).
- **RAM:** Memory pressure, swap usage, and DIMM/SoC thermal sensors where exposed by the OS/hardware.

## 2. Proactive Thermal Protection
- **Soft Threshold (Warning / Throttle):** When a device approaches its thermal limit, `nex-agent` reduces local concurrency and signals peers/coordinator to pause new job assignments.
- **Hard Threshold (Auto-Migration):** If temperatures continue rising, active workloads are checkpointed and seamlessly migrated to cooler, healthy nodes in the mesh.
