use std::time::Duration;

/// Thermal severity mapped from Android `PowerManager.getCurrentThermalStatus()`
/// and `PowerManager.getThermalHeadroom(10)` on Galaxy Tab S8 (Snapdragon 8 Gen 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThermalTier {
    Cool = 0,     // THERMAL_STATUS_NONE / LIGHT (headroom < 0.55)
    Warm = 1,     // THERMAL_STATUS_MODERATE (headroom 0.55..0.80)
    Hot = 2,      // THERMAL_STATUS_SEVERE (headroom 0.80..0.95)
    Critical = 3, // THERMAL_STATUS_CRITICAL+ (headroom >= 0.95)
}

impl ThermalTier {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Cool,
            1 => Self::Warm,
            2 => Self::Hot,
            _ => Self::Critical,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cool => "COOL",
            Self::Warm => "WARM",
            Self::Hot => "HOT",
            Self::Critical => "CRITICAL",
        }
    }
}

/// User-selectable performance/thermal profile tuned for Galaxy Tab S8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PowerProfile {
    Eco = 0,      // Max battery & cool chassis: 60 Hz cap, 0.85x scale, max 4 threads
    Balanced = 1, // Default S8 sweet spot: 120 Hz when cool, smooth step-down on warmth
    Turbo = 2,    // 120 Hz priority, full 1.0x scale until Hot/Critical
}

impl PowerProfile {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Eco,
            2 => Self::Turbo,
            _ => Self::Balanced,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThermalGovernor {
    pub tier: ThermalTier,
    pub profile: PowerProfile,
    pub headroom: f32, // 0.0 (cool) .. 1.0+ (throttling)
    pub last_frame_ms: f32,
    pub ema_frame_ms: f32,
    pub rendered_frames: u64,
}

impl Default for ThermalGovernor {
    fn default() -> Self {
        Self {
            tier: ThermalTier::Cool,
            profile: PowerProfile::Balanced,
            headroom: 0.15,
            last_frame_ms: 0.0,
            ema_frame_ms: 4.0,
            rendered_frames: 0,
        }
    }
}

impl ThermalGovernor {
    pub fn update_android_thermal(&mut self, status_code: i32, headroom: f32) {
        self.headroom = if headroom.is_finite() && headroom >= 0.0 {
            headroom
        } else {
            self.headroom
        };
        let by_status = match status_code {
            0 | 1 => ThermalTier::Cool,
            2 => ThermalTier::Warm,
            3 => ThermalTier::Hot,
            _ => ThermalTier::Critical,
        };
        let by_headroom = if self.headroom >= 0.95 {
            ThermalTier::Critical
        } else if self.headroom >= 0.80 {
            ThermalTier::Hot
        } else if self.headroom >= 0.55 {
            ThermalTier::Warm
        } else {
            ThermalTier::Cool
        };
        self.tier = if (by_headroom as u8) > (by_status as u8) {
            by_headroom
        } else {
            by_status
        };
    }

    /// Target FPS when actively drawing or interacting (0 FPS when idle via Condvar!).
    pub fn target_fps(&self) -> u32 {
        match (self.profile, self.tier) {
            (PowerProfile::Eco, ThermalTier::Cool | ThermalTier::Warm) => 60,
            (PowerProfile::Eco, ThermalTier::Hot) => 45,
            (PowerProfile::Eco, ThermalTier::Critical) => 30,

            (PowerProfile::Balanced, ThermalTier::Cool) => 120,
            (PowerProfile::Balanced, ThermalTier::Warm) => 90,
            (PowerProfile::Balanced, ThermalTier::Hot) => 60,
            (PowerProfile::Balanced, ThermalTier::Critical) => 30,

            (PowerProfile::Turbo, ThermalTier::Cool | ThermalTier::Warm) => 120,
            (PowerProfile::Turbo, ThermalTier::Hot) => 90,
            (PowerProfile::Turbo, ThermalTier::Critical) => 60,
        }
    }

    pub fn min_frame_interval(&self) -> Duration {
        let fps = self.target_fps().max(1);
        Duration::from_micros(1_000_000 / u64::from(fps))
    }

    /// Dynamic Vulkan canvas render scale (Flutter UI always stays native crisp 1.0x).
    pub fn canvas_render_scale(&self) -> f32 {
        match (self.profile, self.tier) {
            (PowerProfile::Eco, ThermalTier::Cool) => 0.85,
            (PowerProfile::Eco, ThermalTier::Warm) => 0.75,
            (PowerProfile::Eco, _) => 0.65,

            (PowerProfile::Balanced, ThermalTier::Cool) => 1.0,
            (PowerProfile::Balanced, ThermalTier::Warm) => 0.88,
            (PowerProfile::Balanced, ThermalTier::Hot) => 0.75,
            (PowerProfile::Balanced, ThermalTier::Critical) => 0.65,

            (PowerProfile::Turbo, ThermalTier::Cool | ThermalTier::Warm) => 1.0,
            (PowerProfile::Turbo, ThermalTier::Hot) => 0.85,
            (PowerProfile::Turbo, ThermalTier::Critical) => 0.72,
        }
    }

    /// Cap rayon threads to avoid pinning Snapdragon 8 Gen 1's hot Cortex-X2 prime core.
    pub fn worker_thread_budget(&self) -> usize {
        match (self.profile, self.tier) {
            (PowerProfile::Eco, ThermalTier::Cool) => 4,
            (PowerProfile::Eco, _) => 2,
            (PowerProfile::Balanced, ThermalTier::Cool) => 6,
            (PowerProfile::Balanced, ThermalTier::Warm) => 4,
            (PowerProfile::Balanced, ThermalTier::Hot) => 2,
            (PowerProfile::Balanced, ThermalTier::Critical) => 1,
            (PowerProfile::Turbo, ThermalTier::Cool) => 6,
            (PowerProfile::Turbo, ThermalTier::Warm) => 5,
            (PowerProfile::Turbo, ThermalTier::Hot) => 3,
            (PowerProfile::Turbo, ThermalTier::Critical) => 2,
        }
    }

    pub fn record_frame_time_ms(&mut self, ms: f32) {
        self.last_frame_ms = ms;
        self.ema_frame_ms = self.ema_frame_ms * 0.85 + ms * 0.15;
        self.rendered_frames = self.rendered_frames.saturating_add(1);
    }
}
