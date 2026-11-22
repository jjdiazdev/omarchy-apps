//! Ported from VozClip android/app/src/main/java/com/vozclip/audio/LevelMeter.kt @ v1.4.0.
//!
//! RMS → dBFS (floor −60 dB) → linear 0..1 → exponential smoothing.

pub const FLOOR_DB: f64 = -60.0;
pub const SMOOTHING: f32 = 0.3;

pub fn rms(samples: &[i16]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|&s| {
            let v = s as f64 / 32768.0;
            v * v
        })
        .sum();
    (sum / samples.len() as f64).sqrt()
}

pub fn dbfs(samples: &[i16]) -> f64 {
    let v = rms(samples);
    if v <= 0.0 {
        FLOOR_DB
    } else {
        (20.0 * v.log10()).max(FLOOR_DB)
    }
}

pub fn normalize(db: f64) -> f32 {
    (((db - FLOOR_DB) / -FLOOR_DB) as f32).clamp(0.0, 1.0)
}

/// Smoothed level, one `push` per audio block.
#[derive(Debug, Clone)]
pub struct LevelMeter {
    smoothing: f32,
    smoothed: f32,
}

impl Default for LevelMeter {
    fn default() -> Self {
        Self::new(SMOOTHING)
    }
}

impl LevelMeter {
    pub fn new(smoothing: f32) -> Self {
        Self {
            smoothing,
            smoothed: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.smoothed = 0.0;
    }

    pub fn push(&mut self, samples: &[i16]) -> f32 {
        let level = normalize(dbfs(samples));
        self.smoothed += self.smoothing * (level - self.smoothed);
        self.smoothed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud(n: usize) -> Vec<i16> {
        (0..n)
            .map(|i| if i % 2 == 0 { i16::MAX } else { -i16::MAX })
            .collect()
    }

    #[test]
    fn silence_is_zero_and_full_scale_is_one() {
        assert!((normalize(dbfs(&[0; 320])) - 0.0).abs() < 1e-4);
        assert!((normalize(dbfs(&loud(320))) - 1.0).abs() < 0.01);
    }

    #[test]
    fn normalize_is_linear_in_db() {
        assert!((normalize(-30.0) - 0.5).abs() < 1e-4);
        assert!((normalize(-90.0) - 0.0).abs() < 1e-4);
    }

    #[test]
    fn meter_smooths_and_resets() {
        let mut m = LevelMeter::default();
        let first = m.push(&loud(320));
        assert!((first - 0.3).abs() < 0.02);
        let mut level = first;
        for _ in 0..30 {
            level = m.push(&loud(320));
        }
        assert!(level > 0.95);
        m.reset();
        assert!((m.push(&[0; 320]) - 0.0).abs() < 1e-4);
    }
}
