//! Voice spectrum for the overlay (Phase 00 finding F11, ported from the spike).
//!
//! 512-point radix-2 FFT with a Hann window over the latest 512 samples,
//! 24 mel-spaced bands (100–5000 Hz), +6 dB/octave tilt above 250 Hz (speech
//! energy falls with frequency; without it the upper bands stay at 0),
//! −80..−15 dBFS mapped to 0..1, per-band attack/release smoothing.

use std::f32::consts::PI;

use super::wav::SAMPLE_RATE;

pub const FFT_N: usize = 512;
pub const BANDS: usize = 24;
const LOW_HZ: f32 = 100.0;
const HIGH_HZ: f32 = 5000.0;
const FLOOR_DB: f32 = -80.0;
const RANGE_DB: f32 = 65.0;
const ATTACK: f32 = 0.6;
const RELEASE: f32 = 0.25;

pub struct Spectrum {
    window: [f32; FFT_N],
    edges: [usize; BANDS + 1],
    tilt: [f32; BANDS],
    state: [f32; BANDS],
}

impl Default for Spectrum {
    fn default() -> Self {
        Self::new()
    }
}

impl Spectrum {
    pub fn new() -> Self {
        let rate = SAMPLE_RATE as f32;
        let mut window = [0.0f32; FFT_N];
        for (i, w) in window.iter_mut().enumerate() {
            *w = 0.5 - 0.5 * (2.0 * PI * i as f32 / (FFT_N as f32 - 1.0)).cos();
        }
        let mel = |f: f32| 2595.0 * (1.0 + f / 700.0).log10();
        let inv = |m: f32| 700.0 * (10f32.powf(m / 2595.0) - 1.0);
        let (lo, hi) = (mel(LOW_HZ), mel(HIGH_HZ));
        let mut edges = [0usize; BANDS + 1];
        for (i, e) in edges.iter_mut().enumerate() {
            let f = inv(lo + (hi - lo) * i as f32 / BANDS as f32);
            *e = (f * FFT_N as f32 / rate).round() as usize;
        }
        for i in 1..=BANDS {
            if edges[i] <= edges[i - 1] {
                edges[i] = edges[i - 1] + 1; // at least one FFT bin per band
            }
        }
        let mut tilt = [0.0f32; BANDS];
        for (b, t) in tilt.iter_mut().enumerate() {
            let centre = (edges[b] + edges[b + 1]) as f32 / 2.0 * rate / FFT_N as f32;
            *t = 6.0 * (centre / 250.0).max(1.0).log2();
        }
        Self {
            window,
            edges,
            tilt,
            state: [0.0; BANDS],
        }
    }

    pub fn reset(&mut self) {
        self.state = [0.0; BANDS];
    }

    /// Analyse the latest `FFT_N` samples of `block` (zero-padded if shorter)
    /// and return the smoothed bands, low → high, each 0..1.
    pub fn push(&mut self, block: &[i16]) -> [f32; BANDS] {
        let mut re = [0.0f32; FFT_N];
        let mut im = [0.0f32; FFT_N];
        let src = &block[block.len().saturating_sub(FFT_N)..];
        for ((r, &s), w) in re.iter_mut().zip(src).zip(self.window.iter()) {
            *r = s as f32 / 32768.0 * w;
        }
        fft(&mut re, &mut im);
        let full = (FFT_N as f32 / 4.0).powi(2); // power of a full-scale sine with Hann
        for b in 0..BANDS {
            let (a, z) = (self.edges[b], self.edges[b + 1]);
            let p: f32 =
                (a..z).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f32>() / (z - a) as f32;
            let db = 10.0 * (p / full + 1e-12).log10() + self.tilt[b];
            let v = ((db - FLOOR_DB) / RANGE_DB).clamp(0.0, 1.0);
            let k = if v > self.state[b] { ATTACK } else { RELEASE };
            self.state[b] += k * (v - self.state[b]);
        }
        self.state
    }
}

/// In-place iterative radix-2 FFT.
fn fft(re: &mut [f32; FFT_N], im: &mut [f32; FFT_N]) {
    let n = FFT_N;
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wi, wr) = (ang * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amp: f32) -> Vec<i16> {
        (0..528)
            .map(|i| ((2.0 * PI * hz * i as f32 / SAMPLE_RATE as f32).sin() * amp) as i16)
            .collect()
    }

    fn settle(s: &mut Spectrum, x: &[i16]) -> [f32; BANDS] {
        let mut out = [0.0; BANDS];
        for _ in 0..20 {
            out = s.push(x);
        }
        out
    }

    fn top_band(out: &[f32; BANDS]) -> usize {
        out.iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    #[test]
    fn sine_lands_in_its_band() {
        for hz in [300.0, 1000.0, 3000.0] {
            let mut s = Spectrum::new();
            let out = settle(&mut s, &tone(hz, 16_000.0));
            let top = top_band(&out);
            let bin = (hz * FFT_N as f32 / SAMPLE_RATE as f32).round() as usize;
            assert!(
                s.edges[top] <= bin && bin < s.edges[top + 1],
                "{hz} Hz → band {top}, edges {:?}",
                s.edges
            );
            assert!(out[top] > 0.8);
        }
    }

    #[test]
    fn silence_is_all_zero() {
        let mut s = Spectrum::new();
        assert!(settle(&mut s, &[0; 528]).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn bands_cover_the_voice_range_with_at_least_one_bin() {
        let s = Spectrum::new();
        for b in 0..BANDS {
            assert!(s.edges[b + 1] > s.edges[b]);
        }
        let hz = |bin: usize| bin as f32 * SAMPLE_RATE as f32 / FFT_N as f32;
        assert!(hz(s.edges[0]) <= 110.0);
        assert!(hz(s.edges[BANDS]) >= 4900.0);
    }

    #[test]
    fn tilt_grows_with_frequency() {
        let s = Spectrum::new();
        assert!(s.tilt.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(s.tilt[0], 0.0);
    }

    #[test]
    fn release_is_slower_than_attack() {
        let mut s = Spectrum::new();
        let up = s.push(&tone(1000.0, 16_000.0));
        let peak = up.iter().cloned().fold(0.0, f32::max);
        let down = s.push(&[0; 528]);
        let after = down.iter().cloned().fold(0.0, f32::max);
        assert!(after > peak * 0.5, "release too fast: {peak} → {after}");
        s.reset();
        assert!(s.push(&[0; 528]).iter().all(|v| *v == 0.0));
    }
}
