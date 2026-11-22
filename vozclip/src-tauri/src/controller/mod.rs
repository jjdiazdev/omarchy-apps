//! Dictation state machine (ADR-0003, `docs/api/ipc.md` §1 trigger table).
//!
//! `Idle → Recording → Transcribing → Delivering → Idle`, with `cancel` from
//! Recording/Transcribing and error exits. `stop` keeps recording for the
//! `stopTailMs` tail while the overlay plays its closing animation, then hides
//! it; transcription and delivery run on a worker thread. The WAV is deleted in
//! every path (guardrail 6).

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::audio::recorder::{AudioError, AudioFrame, RecorderEvent, RecordingResult};
use crate::delivery::text;
use crate::errors::ErrorCode;
use crate::ipc::protocol::{DaemonState, Request, Response};
use crate::overlay::theme::OverlayTheme;
use crate::secrets::{ApiKey, SecretStore};
use crate::storage::history::{self, Entry, Outcome};
use crate::storage::{Paths, settings};
use crate::transcription::deepgram::TxError;

pub trait OverlayView: Send + Sync {
    fn show(&self, theme: &OverlayTheme);
    fn hide(&self);
    /// Play the closing animation for `duration_ms`; `hide` follows.
    fn closing(&self, duration_ms: u32);
    fn frame(&self, frame: &AudioFrame);
    fn error(&self, code: ErrorCode);
}

pub trait Recording: Send {
    fn stop(self: Box<Self>) -> Result<RecordingResult, AudioError>;
    fn cancel(self: Box<Self>);
}

pub trait AudioInput: Send + Sync {
    fn start(
        &self,
        device: &str,
        max_duration_s: u32,
        events: Sender<RecorderEvent>,
    ) -> Result<Box<dyn Recording>, AudioError>;
}

pub trait Transcriber: Send + Sync {
    fn prewarm(&self);
    fn transcribe(
        &self,
        key: &ApiKey,
        wav: Vec<u8>,
        language: &str,
        vocabulary: &str,
    ) -> Result<String, TxError>;
}

pub trait Output: Send + Sync {
    fn active_window(&self) -> Option<String>;
    fn restore_focus_later(&self, recorded: Option<String>);
    fn deliver(
        &self,
        text: &str,
        recorded: Option<&str>,
        auto_insert: bool,
        delay_ms: u32,
    ) -> Result<Outcome, ErrorCode>;
    fn notify(&self, message: &str);
}

pub type ThemeLoader = Arc<dyn Fn(Option<f64>) -> OverlayTheme + Send + Sync>;

pub struct Deps {
    pub overlay: Arc<dyn OverlayView>,
    pub audio: Arc<dyn AudioInput>,
    pub transcriber: Arc<dyn Transcriber>,
    pub output: Arc<dyn Output>,
    pub keys: Arc<dyn SecretStore>,
    pub paths: Paths,
    pub theme: ThemeLoader,
}

struct Inner {
    state: DaemonState,
    recording: Option<Box<dyn Recording>>,
    recorded: Option<String>,
    generation: u64,
}

pub struct Controller {
    deps: Deps,
    inner: Mutex<Inner>,
    started: Instant,
}

/// Map an audio failure to its contract code.
pub fn audio_code(e: &AudioError) -> ErrorCode {
    match e {
        AudioError::NoDevice => ErrorCode::NoDevice,
        AudioError::MicBusy => ErrorCode::MicBusy,
        AudioError::UnsupportedDevice => ErrorCode::UnsupportedDevice,
        AudioError::DeviceLost => ErrorCode::DeviceLost,
        AudioError::MaxDuration => ErrorCode::MaxDuration,
        AudioError::Io(_) => ErrorCode::Storage,
    }
}

/// Deletes the recording when dropped.
struct WavGuard(PathBuf);
impl Drop for WavGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Controller {
    pub fn new(deps: Deps) -> Arc<Self> {
        Arc::new(Self {
            deps,
            inner: Mutex::new(Inner {
                state: DaemonState::Idle,
                recording: None,
                recorded: None,
                generation: 0,
            }),
            started: Instant::now(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn state(&self) -> DaemonState {
        self.lock().state
    }

    pub fn handle(self: &Arc<Self>, req: Request) -> Response {
        match req {
            Request::Start => self.start(),
            Request::Stop => self.stop(),
            Request::Cancel => self.cancel(),
            Request::Toggle => match self.state() {
                DaemonState::Idle => self.start(),
                DaemonState::Recording => self.stop(),
                _ => Response::error(ErrorCode::Busy),
            },
            Request::Status => Response {
                state: Some(self.state()),
                uptime_s: Some(self.started.elapsed().as_secs()),
                has_key: Some(matches!(self.deps.keys.get(), Ok(Some(_)))),
                language: Some(settings::load(&self.deps.paths).language),
                ..Response::ok()
            },
            Request::ReloadSettings | Request::Quit => Response::ok(),
        }
    }

    fn start(self: &Arc<Self>) -> Response {
        let mut inner = self.lock();
        match inner.state {
            DaemonState::Idle => {}
            DaemonState::Recording => return Response::ok(),
            _ => return Response::error(ErrorCode::Busy),
        }
        // Fail fast without a key: do not let the user speak for nothing.
        match self.deps.keys.get() {
            Ok(Some(_)) => {}
            Ok(None) => {
                drop(inner);
                log::info!("start refused: {}", ErrorCode::MissingKey);
                self.deps
                    .output
                    .notify(&ErrorCode::MissingKey.message(None));
                return Response::error(ErrorCode::MissingKey);
            }
            Err(e) => {
                drop(inner);
                log::info!("start refused: {}", e.code());
                self.deps.output.notify(&e.code().message(None));
                return Response::error(e.code());
            }
        }
        let s = settings::load(&self.deps.paths);
        let recorded = self.deps.output.active_window();
        self.deps
            .overlay
            .show(&(self.deps.theme)(s.overlay_opacity));
        let (tx, rx) = mpsc::channel();
        let recording = match self.deps.audio.start(&s.input_device, s.max_duration_s, tx) {
            Ok(r) => r,
            Err(e) => {
                let code = audio_code(&e);
                drop(inner);
                self.deps.overlay.hide();
                self.deps.output.notify(&code.message(None));
                log::info!("start failed: {code}");
                return Response::error(code);
            }
        };
        inner.state = DaemonState::Recording;
        inner.recording = Some(recording);
        inner.recorded = recorded;
        let generation = inner.generation;
        drop(inner);
        let t = self.deps.transcriber.clone();
        std::thread::spawn(move || t.prewarm());
        let me = self.clone();
        std::thread::spawn(move || {
            for ev in rx {
                match ev {
                    RecorderEvent::Frame(f) => me.deps.overlay.frame(&f),
                    RecorderEvent::Interrupted(AudioError::MaxDuration) => {
                        log::info!("max duration reached; stopping");
                        if me.lock().generation == generation {
                            me.stop();
                        }
                    }
                    RecorderEvent::Interrupted(e) => {
                        let code = audio_code(&e);
                        log::info!("recording interrupted: {code}");
                        me.deps.overlay.error(code);
                        me.deps.output.notify(&code.message(None));
                        if me.lock().generation == generation {
                            me.cancel();
                        }
                    }
                }
            }
        });
        log::info!("session started");
        Response::ok()
    }

    fn stop(self: &Arc<Self>) -> Response {
        let mut inner = self.lock();
        if inner.state != DaemonState::Recording {
            return Response::ok();
        }
        if inner.recording.is_none() {
            inner.state = DaemonState::Idle;
            return Response::ok();
        }
        inner.state = DaemonState::Transcribing;
        let recorded = inner.recorded.take();
        let generation = inner.generation;
        let tail_ms = settings::load(&self.deps.paths).stop_tail_ms;
        if tail_ms == 0 {
            let recording = inner.recording.take();
            drop(inner);
            self.finish_recording(recording, recorded, generation);
            return Response::ok();
        }
        // The recording stays in `inner` during the tail so `cancel` can
        // discard it; the recorder keeps capturing the last word.
        drop(inner);
        self.deps.overlay.closing(tail_ms);
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(u64::from(tail_ms)));
            let recording = {
                let mut inner = me.lock();
                if inner.generation != generation {
                    return; // cancelled during the tail
                }
                inner.recording.take()
            };
            me.finish_recording(recording, recorded, generation);
        });
        Response::ok()
    }

    /// Hide the overlay, restore focus and run the pipeline on a worker.
    fn finish_recording(
        self: &Arc<Self>,
        recording: Option<Box<dyn Recording>>,
        recorded: Option<String>,
        generation: u64,
    ) {
        self.deps.overlay.hide();
        let Some(recording) = recording else {
            self.advance(generation, DaemonState::Idle);
            return;
        };
        self.deps.output.restore_focus_later(recorded.clone());
        let me = self.clone();
        std::thread::spawn(move || me.pipeline(recording, recorded, generation));
    }

    fn cancel(self: &Arc<Self>) -> Response {
        let mut inner = self.lock();
        match inner.state {
            DaemonState::Recording => {
                let rec = inner.recording.take();
                inner.state = DaemonState::Idle;
                inner.recorded = None;
                inner.generation += 1;
                drop(inner);
                self.deps.overlay.hide();
                if let Some(r) = rec {
                    r.cancel();
                }
                log::info!("session cancelled while recording");
            }
            DaemonState::Transcribing => {
                // During the stop tail the recording is still here.
                let rec = inner.recording.take();
                inner.state = DaemonState::Idle;
                inner.generation += 1;
                drop(inner);
                if let Some(r) = rec {
                    self.deps.overlay.hide();
                    r.cancel();
                }
                log::info!("session cancelled while transcribing");
            }
            DaemonState::Idle | DaemonState::Delivering => {}
        }
        Response::ok()
    }

    /// Set `state` only if the session was not cancelled meanwhile.
    fn advance(&self, generation: u64, state: DaemonState) -> bool {
        let mut inner = self.lock();
        if inner.generation != generation {
            return false;
        }
        inner.state = state;
        true
    }

    fn fail(&self, generation: u64, code: ErrorCode, retry_after_s: Option<u32>) {
        log::info!("session failed: {code}");
        if self.advance(generation, DaemonState::Idle) {
            self.deps.output.notify(&code.message(retry_after_s));
        }
    }

    fn pipeline(&self, recording: Box<dyn Recording>, recorded: Option<String>, generation: u64) {
        let s = settings::load(&self.deps.paths);
        let rec = match recording.stop() {
            Ok(r) => r,
            Err(e) => return self.fail(generation, audio_code(&e), None),
        };
        let _guard = WavGuard(rec.path.clone());
        if rec.no_speech {
            return self.fail(generation, ErrorCode::NoSpeech, None);
        }
        let wav = match std::fs::read(&rec.path) {
            Ok(b) => b,
            Err(_) => return self.fail(generation, ErrorCode::Storage, None),
        };
        let key = match self.deps.keys.get() {
            Ok(Some(k)) => k,
            Ok(None) => return self.fail(generation, ErrorCode::MissingKey, None),
            Err(e) => return self.fail(generation, e.code(), None),
        };
        let raw = match self
            .deps
            .transcriber
            .transcribe(&key, wav, &s.language, &s.vocabulary)
        {
            Ok(t) => t,
            Err(e) => return self.fail(generation, e.code, e.retry_after_s),
        };
        let prepared = text::prepare(&raw, s.command_mode);
        if prepared.is_empty() {
            return self.fail(generation, ErrorCode::NoSpeech, None);
        }
        if !self.advance(generation, DaemonState::Delivering) {
            log::info!("transcript discarded (cancelled)");
            return;
        }
        match self.deps.output.deliver(
            &prepared,
            recorded.as_deref(),
            s.auto_insert,
            s.insert_delay_ms,
        ) {
            Ok(outcome) => {
                let entry = Entry::new(&prepared, &s.language, rec.duration_ms, outcome);
                if history::add(&self.deps.paths, entry, s.history_limit).is_err() {
                    log::info!("history write failed");
                }
                self.advance(generation, DaemonState::Idle);
                log::info!("session done");
            }
            Err(code) => self.fail(generation, code, None),
        }
    }
}

#[cfg(test)]
mod tests;
