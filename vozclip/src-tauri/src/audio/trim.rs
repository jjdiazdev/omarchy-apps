//! Ported from VozClip android/app/src/main/java/com/vozclip/audio/SilenceTrimmer.kt @ v1.4.0.
//!
//! Drops leading and trailing silence (frames below −45 dBFS) with 200 ms of
//! padding. When no frame has speech, the file is left unchanged and
//! `no_speech` is reported.

use std::io;
use std::ops::Range;
use std::path::Path;

use super::level::dbfs;
use super::wav::{SAMPLE_RATE, read_samples, write_file};

pub const THRESHOLD_DB: f64 = -45.0;
pub const FRAME_MS: u32 = 20;
const PADDING_MS: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimResult {
    pub kept_samples: usize,
    pub no_speech: bool,
}

/// Sample range that contains speech, padded and clamped; `None` if silent.
pub fn speech_range(samples: &[i16], sample_rate: u32, threshold_db: f64) -> Option<Range<usize>> {
    let frame = (sample_rate * FRAME_MS / 1000) as usize;
    if samples.is_empty() || frame == 0 {
        return None;
    }
    let (mut first, mut last) = (None, 0usize);
    for (i, block) in samples.chunks(frame).enumerate() {
        if dbfs(block) > threshold_db {
            let start = i * frame;
            first.get_or_insert(start);
            last = start + block.len();
        }
    }
    let first = first?;
    let padding = (sample_rate * PADDING_MS / 1000) as usize;
    Some(first.saturating_sub(padding)..(last + padding).min(samples.len()))
}

/// Trim the WAV at `path` in place (atomic rewrite).
pub fn trim(path: &Path) -> io::Result<TrimResult> {
    let samples = read_samples(path)?;
    let Some(range) = speech_range(&samples, SAMPLE_RATE, THRESHOLD_DB) else {
        return Ok(TrimResult {
            kept_samples: samples.len(),
            no_speech: true,
        });
    };
    if range.start == 0 && range.end == samples.len() {
        return Ok(TrimResult {
            kept_samples: samples.len(),
            no_speech: false,
        });
    }
    let kept = &samples[range];
    write_file(path, kept)?;
    Ok(TrimResult {
        kept_samples: kept.len(),
        no_speech: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 16_000;

    /// Silence with a loud tone between `from` and `to` (sample indices).
    fn speech_between(len: usize, from: usize, to: usize) -> Vec<i16> {
        (0..len)
            .map(|i| {
                if (from..to).contains(&i) {
                    ((i as f32 * 0.3).sin() * 12_000.0) as i16
                } else {
                    0
                }
            })
            .collect()
    }

    #[test]
    fn finds_speech_with_padding() {
        let s = speech_between(2 * RATE, RATE, RATE + RATE / 2);
        let r = speech_range(&s, RATE as u32, THRESHOLD_DB).unwrap();
        assert_eq!(r.start, 16_000 - 3_200);
        assert_eq!(r.end - 1, 24_000 + 3_200 - 1);
    }

    #[test]
    fn silence_has_no_range() {
        assert!(speech_range(&vec![0; RATE], RATE as u32, THRESHOLD_DB).is_none());
    }

    #[test]
    fn trims_the_file() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("s.wav");
        write_file(&p, &speech_between(2 * RATE, 8_000, 12_800)).unwrap();
        let r = trim(&p).unwrap();
        assert!(!r.no_speech);
        assert_eq!(r.kept_samples, 4_800 + 2 * 3_200);
        assert_eq!(read_samples(&p).unwrap().len(), r.kept_samples);
    }

    #[test]
    fn silent_file_is_left_unchanged() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("q.wav");
        write_file(&p, &vec![0; RATE]).unwrap();
        let r = trim(&p).unwrap();
        assert!(r.no_speech);
        assert_eq!(read_samples(&p).unwrap().len(), RATE);
    }
}
