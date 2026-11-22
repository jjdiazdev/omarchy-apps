//! Ported from VozClip android/app/src/main/java/com/vozclip/audio/WavWriter.kt @ v1.4.0.
//!
//! 16 kHz, mono, PCM16 WAV with a 44-byte header. The header is written with a
//! zero size on create and patched on `finish`. Files are created `0600`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub const SAMPLE_RATE: u32 = 16_000;
pub const HEADER_BYTES: usize = 44;
const BUFFER_BYTES: usize = 8_192;

pub struct WavWriter {
    out: BufWriter<File>,
    data_bytes: u64,
    finished: bool,
}

impl WavWriter {
    /// Create (or truncate) `path` with mode `0600` and write a placeholder header.
    pub fn create(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        let mut out = BufWriter::with_capacity(BUFFER_BYTES, file);
        out.write_all(&header(0))?;
        Ok(Self {
            out,
            data_bytes: 0,
            finished: false,
        })
    }

    pub fn bytes_written(&self) -> u64 {
        self.data_bytes
    }

    pub fn write(&mut self, samples: &[i16]) -> io::Result<()> {
        for s in samples {
            self.out.write_all(&s.to_le_bytes())?;
        }
        self.data_bytes += samples.len() as u64 * 2;
        Ok(())
    }

    /// Flush and patch the RIFF/data sizes. Idempotent.
    pub fn finish(&mut self) -> io::Result<()> {
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        self.out.flush()?;
        let file = self.out.get_mut();
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&header(self.data_bytes))?;
        file.sync_all()
    }
}

impl Drop for WavWriter {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn header(data_size: u64) -> [u8; HEADER_BYTES] {
    let data = data_size.min(u32::MAX as u64 - 36) as u32;
    let byte_rate = SAMPLE_RATE * 2;
    let mut h = [0u8; HEADER_BYTES];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data).to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(b"fmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    h[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes()); // block align
    h[34..36].copy_from_slice(&16u16.to_le_bytes()); // bits per sample
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data.to_le_bytes());
    h
}

/// Read the PCM16 samples after the 44-byte header (empty when header-only).
pub fn read_samples(path: &Path) -> io::Result<Vec<i16>> {
    let bytes = fs::read(path)?;
    if bytes.len() <= HEADER_BYTES {
        return Ok(Vec::new());
    }
    Ok(bytes[HEADER_BYTES..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c))
        .collect())
}

/// Write `samples` as a complete WAV file, atomically (temp file + rename).
pub fn write_file(path: &Path, samples: &[i16]) -> io::Result<()> {
    let tmp = path.with_extension("wav.tmp");
    {
        let mut w = WavWriter::create(&tmp)?;
        w.write(samples)?;
        w.finish()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    }
    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[i], b[i + 1]])
    }

    #[test]
    fn writes_a_valid_header() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.wav");
        let mut w = WavWriter::create(&p).unwrap();
        w.write(&vec![0i16; 1600]).unwrap();
        w.finish().unwrap();
        let b = fs::read(&p).unwrap();
        assert_eq!(b.len(), 44 + 3200);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32_at(&b, 4), 36 + 3200);
        assert_eq!(&b[8..12], b"WAVE");
        assert_eq!(&b[12..16], b"fmt ");
        assert_eq!(u32_at(&b, 16), 16);
        assert_eq!(u16_at(&b, 20), 1);
        assert_eq!(u16_at(&b, 22), 1);
        assert_eq!(u32_at(&b, 24), 16_000);
        assert_eq!(u32_at(&b, 28), 32_000);
        assert_eq!(u16_at(&b, 32), 2);
        assert_eq!(u16_at(&b, 34), 16);
        assert_eq!(&b[36..40], b"data");
        assert_eq!(u32_at(&b, 40), 3200);
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn round_trips_samples_across_writes() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("b.wav");
        let first: Vec<i16> = (0..100).collect();
        let second: Vec<i16> = (0..100).map(|i| -i * 300).collect();
        let mut w = WavWriter::create(&p).unwrap();
        w.write(&first).unwrap();
        w.write(&second).unwrap();
        w.finish().unwrap();
        let mut all = first;
        all.extend(second);
        assert_eq!(read_samples(&p).unwrap(), all);
    }

    #[test]
    fn empty_file_is_header_only() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("c.wav");
        WavWriter::create(&p).unwrap().finish().unwrap();
        assert_eq!(fs::metadata(&p).unwrap().len(), 44);
        assert!(read_samples(&p).unwrap().is_empty());
    }

    #[test]
    fn hound_parses_the_output() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("d.wav");
        write_file(&p, &[1, -1, 32767, -32768]).unwrap();
        let r = hound::WavReader::open(&p).unwrap();
        let spec = r.spec();
        assert_eq!(
            (spec.channels, spec.sample_rate, spec.bits_per_sample),
            (1, 16_000, 16)
        );
        assert_eq!(r.len(), 4);
    }
}
