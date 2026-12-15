use nex_core::HealthStatus;

/// Configurable thermal thresholds (loaded from runtime config/env, never hardcoded).
#[derive(Debug, Clone, Copy)]
pub struct ThermalPolicy {
    pub warm_celsius: f32,
    pub critical_celsius: f32,
}

impl ThermalPolicy {
    /// Loads thresholds from environment variables or falls back to caller-supplied values.
    pub fn from_env(default_warm: f32, default_critical: f32) -> Self {
        let warm = std::env::var("NEX_WARM_TEMP_C")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(default_warm);
        let critical = std::env::var("NEX_CRITICAL_TEMP_C")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(default_critical);
        Self {
            warm_celsius: warm,
            critical_celsius: critical,
        }
    }
}

/// Evaluates node thermal health against `ThermalPolicy` for a sampled sensor reading.
pub fn evaluate_temperature(temp_celsius: Option<f32>, policy: ThermalPolicy) -> HealthStatus {
    match temp_celsius {
        Some(t) if t >= policy.critical_celsius => HealthStatus::OverheatedDraining,
        Some(t) if t >= policy.warm_celsius => HealthStatus::WarmThrottled,
        _ => HealthStatus::Healthy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermal_thresholds_work_as_configured() {
        let policy = ThermalPolicy {
            warm_celsius: 75.0,
            critical_celsius: 90.0,
        };
        assert_eq!(evaluate_temperature(Some(60.0), policy), HealthStatus::Healthy);
        assert_eq!(
            evaluate_temperature(Some(80.0), policy),
            HealthStatus::WarmThrottled
        );
        assert_eq!(
            evaluate_temperature(Some(92.0), policy),
            HealthStatus::OverheatedDraining
        );
    }
}
