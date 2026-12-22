use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThermalTier {
    Cool = 0,
    Warm = 1,
    Hot = 2,
    Critical = 3,
}

impl ThermalTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cool => "COOL",
            Self::Warm => "WARM",
            Self::Hot => "HOT",
            Self::Critical => "CRITICAL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PowerProfile {
    Eco = 0,
    Balanced = 1,
    Turbo = 2,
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
    pub headroom: f32,
    pub ema_frame_ms: f32,
    pub rendered_frames: u64,
}

impl Default for ThermalGovernor {
    fn default() -> Self {
        Self {
            tier: ThermalTier::Cool,
            profile: PowerProfile::Balanced,
            headroom: 0.14,
            ema_frame_ms: 2.2,
            rendered_frames: 0,
        }
    }
}

impl ThermalGovernor {
    pub fn update_android_thermal(&mut self, status_code: i32, headroom: f32) {
        if headroom.is_finite() && headroom >= 0.0 {
            self.headroom = headroom;
        }
        let s = match status_code {
            0 | 1 => ThermalTier::Cool,
            2 => ThermalTier::Warm,
            3 => ThermalTier::Hot,
            _ => ThermalTier::Critical,
        };
        let h = if self.headroom >= 0.95 {
            ThermalTier::Critical
        } else if self.headroom >= 0.80 {
            ThermalTier::Hot
        } else if self.headroom >= 0.55 {
            ThermalTier::Warm
        } else {
            ThermalTier::Cool
        };
        self.tier = if (h as u8) > (s as u8) { h } else { s };
    }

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
        Duration::from_micros(1_000_000 / u64::from(self.target_fps().max(1)))
    }

    pub fn canvas_render_scale(&self) -> f32 {
        match (self.profile, self.tier) {
            (PowerProfile::Eco, ThermalTier::Cool) => 0.85,
            (PowerProfile::Eco, _) => 0.75,
            (PowerProfile::Balanced, ThermalTier::Cool) => 1.0,
            (PowerProfile::Balanced, ThermalTier::Warm) => 0.90,
            (PowerProfile::Balanced, ThermalTier::Hot) => 0.78,
            (PowerProfile::Balanced, ThermalTier::Critical) => 0.68,
            (PowerProfile::Turbo, ThermalTier::Cool | ThermalTier::Warm) => 1.0,
            (PowerProfile::Turbo, ThermalTier::Hot) => 0.88,
            (PowerProfile::Turbo, ThermalTier::Critical) => 0.75,
        }
    }

    /// Adaptive Lyon tessellation tolerance (tighter when cool, slightly relaxed when hot to save CPU).
    pub fn tessellation_tolerance(&self, zoom: f32) -> f32 {
        let base = match self.tier {
            ThermalTier::Cool => 0.25,
            ThermalTier::Warm => 0.35,
            ThermalTier::Hot => 0.55,
            ThermalTier::Critical => 0.80,
        };
        (base / zoom.max(0.25)).clamp(0.02, 2.0)
    }

    pub fn record_frame_time_ms(&mut self, ms: f32) {
        self.ema_frame_ms = self.ema_frame_ms * 0.85 + ms * 0.15;
        self.rendered_frames = self.rendered_frames.saturating_add(1);
    }
}
