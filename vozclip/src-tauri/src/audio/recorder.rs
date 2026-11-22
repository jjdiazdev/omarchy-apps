//! Microphone recorder (Phase 00 S3 findings F10/F11).
//!
//! The device callback only copies samples into a bounded channel. A worker
//! thread owns the stream, writes the WAV (16 kHz mono PCM16, `0600`) and
//! sends one [`AudioFrame`] (level + 24-band spectrum) per 528-sample block.
//! At `max_duration` it stops writing and reports one interrupt; a stream
//! error reports `device_lost`. `stop` finishes and trims the WAV.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::level::LevelMeter;
use super::spectrum::{BANDS, Spectrum};
use super::trim;
use super::wav::{SAMPLE_RATE, WavWriter};

/// Samples per block / audio event (33 ms at 16 kHz).
pub const BLOCK: usize = 528;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioFrame {
    pub level: f32,
    pub bands: [f32; BANDS],
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AudioError {
    #[error("no microphone available")]
    NoDevice,
    #[error("the microphone is busy or could not be opened")]
    MicBusy,
    #[error("the microphone does not support 16 kHz mono")]
    UnsupportedDevice,
    #[error("the microphone was lost while recording")]
    DeviceLost,
    #[error("maximum duration reached")]
    MaxDuration,
    #[error("recording file error: {0}")]
    Io(String),
}

impl AudioError {
    /// Contract error code (`docs/api/errors.md`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoDevice => "E_NO_DEVICE",
            Self::MicBusy => "E_MIC_BUSY",
            Self::UnsupportedDevice => "E_UNSUPPORTED_DEVICE",
            Self::DeviceLost => "E_DEVICE_LOST",
            Self::MaxDuration => "E_MAX_DURATION",
            Self::Io(_) => "E_STORAGE",
        }
    }
}

/// What the recorder sends while recording.
#[derive(Debug, Clone, PartialEq)]
pub enum RecorderEvent {
    Frame(AudioFrame),
    /// Sent once; recording stops writing (`MaxDuration`, `DeviceLost`).
    Interrupted(AudioError),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingResult {
    pub path: PathBuf,
    pub duration_ms: u64,
    pub no_speech: bool,
    pub interrupted: Option<AudioError>,
}

/// A source of 16 kHz mono i16 samples. `open` runs on the worker thread and
/// returns a guard that keeps the stream alive until dropped.
pub trait InputSource: Send + 'static {
    fn open(
        &self,
        device: &str,
        data: SyncSender<Vec<i16>>,
        errors: Sender<()>,
    ) -> Result<Box<dyn Any>, AudioError>;
}

/// A running recording.
pub struct Session {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Result<RecordingResult, AudioError>>,
    path: PathBuf,
}

impl Session {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Stop, finish and trim the WAV.
    pub fn stop(self) -> Result<RecordingResult, AudioError> {
        self.stop.store(true, Ordering::SeqCst);
        let res = self
            .handle
            .join()
            .map_err(|_| AudioError::Io("the recording thread failed".into()))?;
        let mut rec = res?;
        let t = trim::trim(&rec.path).map_err(|e| AudioError::Io(e.to_string()))?;
        rec.no_speech = t.no_speech;
        Ok(rec)
    }

    /// Stop and delete the WAV.
    pub fn cancel(self) {
        let path = self.path.clone();
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.handle.join();
        let _ = std::fs::remove_file(path);
    }
}

/// Start recording `device` into `dir/<uuid>.wav`. Fails fast (before
/// returning) if the device cannot be opened.
pub fn start(
    source: Box<dyn InputSource>,
    device: &str,
    dir: &Path,
    max_duration_s: u32,
    events: Sender<RecorderEvent>,
) -> Result<Session, AudioError> {
    crate::storage::paths::ensure_private_dir(dir).map_err(|e| AudioError::Io(e.to_string()))?;
    let path = dir.join(format!("{}.wav", uuid::Uuid::new_v4()));
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), AudioError>>();
    let (worker_stop, worker_path, device) = (stop.clone(), path.clone(), device.to_string());
    let max_samples = max_duration_s as u64 * SAMPLE_RATE as u64;
    let handle = std::thread::Builder::new()
        .name("vozclip-recorder".into())
        .spawn(move || {
            run(
                source,
                &device,
                &worker_path,
                max_samples,
                worker_stop,
                ready_tx,
                events,
            )
        })
        .map_err(|e| AudioError::Io(e.to_string()))?;
    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(Session { stop, handle, path }),
        Ok(Err(e)) => {
            let _ = handle.join();
            let _ = std::fs::remove_file(&path);
            Err(e)
        }
        Err(_) => {
            stop.store(true, Ordering::SeqCst);
            Err(AudioError::MicBusy)
        }
    }
}

fn run(
    source: Box<dyn InputSource>,
    device: &str,
    path: &Path,
    max_samples: u64,
    stop: Arc<AtomicBool>,
    ready: Sender<Result<(), AudioError>>,
    events: Sender<RecorderEvent>,
) -> Result<RecordingResult, AudioError> {
    let (data_tx, data_rx): (SyncSender<Vec<i16>>, Receiver<Vec<i16>>) = mpsc::sync_channel(256);
    let (err_tx, err_rx) = mpsc::channel::<()>();
    let guard = match source.open(device, data_tx, err_tx) {
        Ok(g) => g,
        Err(e) => {
            let _ = ready.send(Err(e.clone()));
            return Err(e);
        }
    };
    let mut wav = match WavWriter::create(path) {
        Ok(w) => w,
        Err(e) => {
            let err = AudioError::Io(e.to_string());
            let _ = ready.send(Err(err.clone()));
            return Err(err);
        }
    };
    let _ = ready.send(Ok(()));

    let (mut meter, mut spectrum) = (LevelMeter::default(), Spectrum::new());
    let mut pending: Vec<i16> = Vec::with_capacity(BLOCK * 4);
    let (mut written, mut interrupted) = (0u64, None::<AudioError>);
    while !stop.load(Ordering::SeqCst) {
        if interrupted.is_none() && err_rx.try_recv().is_ok() {
            interrupted = Some(AudioError::DeviceLost);
            let _ = events.send(RecorderEvent::Interrupted(AudioError::DeviceLost));
        }
        let Ok(chunk) = data_rx.recv_timeout(Duration::from_millis(50)) else {
            continue;
        };
        if interrupted.is_some() {
            continue;
        }
        pending.extend_from_slice(&chunk);
        while pending.len() >= BLOCK {
            let block: Vec<i16> = pending.drain(..BLOCK).collect();
            let room = max_samples.saturating_sub(written) as usize;
            let take = room.min(block.len());
            wav.write(&block[..take])
                .map_err(|e| AudioError::Io(e.to_string()))?;
            written += take as u64;
            let frame = AudioFrame {
                level: meter.push(&block),
                bands: spectrum.push(&block),
            };
            let _ = events.send(RecorderEvent::Frame(frame));
            if written >= max_samples {
                interrupted = Some(AudioError::MaxDuration);
                let _ = events.send(RecorderEvent::Interrupted(AudioError::MaxDuration));
                pending.clear();
                break;
            }
        }
    }
    drop(guard);
    wav.finish().map_err(|e| AudioError::Io(e.to_string()))?;
    Ok(RecordingResult {
        path: path.to_path_buf(),
        duration_ms: written * 1000 / SAMPLE_RATE as u64,
        no_speech: false,
        interrupted,
    })
}

/// Delete every leftover recording in `dir` (daemon start, guardrail 6).
pub fn sweep(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x == "wav" || x == "tmp")
        })
        .filter(|e| std::fs::remove_file(e.path()).is_ok())
        .count()
}

/// Test source: a generator thread that sends `BLOCK`-sized chunks of a sine
/// at real-time pace, and can simulate a device error.
pub struct TestSource {
    pub fail_open: Option<AudioError>,
    pub lose_after: Option<Duration>,
    pub amplitude: f32,
}

impl Default for TestSource {
    fn default() -> Self {
        Self {
            fail_open: None,
            lose_after: None,
            amplitude: 8_000.0,
        }
    }
}

struct TestGuard(Arc<AtomicBool>);
impl Drop for TestGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl InputSource for TestSource {
    fn open(
        &self,
        _device: &str,
        data: SyncSender<Vec<i16>>,
        errors: Sender<()>,
    ) -> Result<Box<dyn Any>, AudioError> {
        if let Some(e) = &self.fail_open {
            return Err(e.clone());
        }
        let done = Arc::new(AtomicBool::new(false));
        let (flag, amp, lose) = (done.clone(), self.amplitude, self.lose_after);
        std::thread::spawn(move || {
            let start = Instant::now();
            let mut n = 0u64;
            while !flag.load(Ordering::SeqCst) {
                if lose.is_some_and(|d| start.elapsed() >= d) {
                    let _ = errors.send(());
                    return;
                }
                let chunk: Vec<i16> = (0..BLOCK)
                    .map(|i| {
                        let t = (n + i as u64) as f32 / SAMPLE_RATE as f32;
                        ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * amp) as i16
                    })
                    .collect();
                n += BLOCK as u64;
                if data.try_send(chunk).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_micros(33_000));
            }
        });
        Ok(Box::new(TestGuard(done)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::wav::read_samples;

    fn collect(rx: &Receiver<RecorderEvent>) -> (usize, Vec<AudioError>) {
        let (mut frames, mut ints) = (0, vec![]);
        while let Ok(e) = rx.try_recv() {
            match e {
                RecorderEvent::Frame(_) => frames += 1,
                RecorderEvent::Interrupted(x) => ints.push(x),
            }
        }
        (frames, ints)
    }

    #[test]
    fn records_expected_length_and_frame_rate() {
        let t = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let s = start(Box::new(TestSource::default()), "default", t.path(), 60, tx).unwrap();
        std::thread::sleep(Duration::from_millis(1000));
        let r = s.stop().unwrap();
        let (frames, ints) = collect(&rx);
        assert!(ints.is_empty());
        assert!((24..=36).contains(&frames), "{frames} frames in 1 s");
        assert!(
            (800..=1200).contains(&r.duration_ms),
            "duration {}",
            r.duration_ms
        );
        assert!(!r.no_speech);
        assert!(!read_samples(&r.path).unwrap().is_empty());
    }

    #[test]
    fn max_duration_interrupts_once_and_caps_the_file() {
        let t = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let s = start(Box::new(TestSource::default()), "default", t.path(), 0, tx).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let r = s.stop().unwrap();
        let (_, ints) = collect(&rx);
        assert_eq!(ints, vec![AudioError::MaxDuration]);
        assert_eq!(r.interrupted, Some(AudioError::MaxDuration));
        assert_eq!(r.duration_ms, 0);
    }

    #[test]
    fn device_loss_is_reported() {
        let t = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let src = TestSource {
            lose_after: Some(Duration::from_millis(150)),
            ..Default::default()
        };
        let s = start(Box::new(src), "default", t.path(), 60, tx).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let r = s.stop().unwrap();
        assert_eq!(collect(&rx).1, vec![AudioError::DeviceLost]);
        assert_eq!(r.interrupted, Some(AudioError::DeviceLost));
    }

    #[test]
    fn open_failure_is_returned_and_leaves_no_file() {
        let t = tempfile::tempdir().unwrap();
        let (tx, _rx) = mpsc::channel();
        let src = TestSource {
            fail_open: Some(AudioError::NoDevice),
            ..Default::default()
        };
        let e = start(Box::new(src), "default", t.path(), 60, tx)
            .err()
            .unwrap();
        assert_eq!(e, AudioError::NoDevice);
        assert_eq!(e.code(), "E_NO_DEVICE");
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 0);
    }

    #[test]
    fn cancel_deletes_and_sweep_cleans() {
        let t = tempfile::tempdir().unwrap();
        let (tx, _rx) = mpsc::channel();
        let s = start(Box::new(TestSource::default()), "default", t.path(), 60, tx).unwrap();
        let p = s.path().to_path_buf();
        std::thread::sleep(Duration::from_millis(100));
        s.cancel();
        assert!(!p.exists());
        std::fs::write(t.path().join("old.wav"), b"x").unwrap();
        std::fs::write(t.path().join("keep.txt"), b"x").unwrap();
        assert_eq!(sweep(t.path()), 1);
        assert!(t.path().join("keep.txt").exists());
    }

    #[test]
    fn silent_recording_reports_no_speech() {
        let t = tempfile::tempdir().unwrap();
        let (tx, _rx) = mpsc::channel();
        let src = TestSource {
            amplitude: 0.0,
            ..Default::default()
        };
        let s = start(Box::new(src), "default", t.path(), 60, tx).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(s.stop().unwrap().no_speech);
    }
}
