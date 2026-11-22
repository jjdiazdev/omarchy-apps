//! Real implementations of the controller's interfaces.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::audio::devices::CpalSource;
use crate::audio::recorder::{
    self, AudioError, AudioFrame, RecorderEvent, RecordingResult, Session,
};
use crate::controller::{AudioInput, Output, OverlayView, Recording, Transcriber};
use crate::delivery::Deliverer;
use crate::errors::ErrorCode;
use crate::overlay::theme::OverlayTheme;
use crate::overlay::{
    Closing, EVENT_AUDIO_FRAME, EVENT_CLOSING, EVENT_ERROR, EVENT_SESSION_START, EVENT_THEME,
    OverlayError,
};
use crate::secrets::ApiKey;
use crate::storage::history::Outcome;
use crate::transcription::deepgram::{DeepgramClient, TxError};

pub const WINDOW: &str = "dictation";

/// Set by the page (`overlay_ready`) once it has loaded and listens to events.
#[derive(Default)]
pub struct PageReady {
    ready: std::sync::Mutex<bool>,
    cond: std::sync::Condvar,
}

impl PageReady {
    pub fn set(&self) {
        if let Ok(mut r) = self.ready.lock() {
            *r = true;
            self.cond.notify_all();
        }
    }

    /// Wait until the page is ready (only blocks on the very first show).
    pub fn wait(&self, timeout: std::time::Duration) -> bool {
        let Ok(guard) = self.ready.lock() else {
            return false;
        };
        self.cond
            .wait_timeout_while(guard, timeout, |r| !*r)
            .map(|(r, _)| *r)
            .unwrap_or(false)
    }
}

pub struct TauriOverlay {
    pub app: AppHandle,
    pub ready: std::sync::Arc<PageReady>,
}

#[derive(Serialize, Clone)]
struct FramePayload {
    level: f32,
    bands: Vec<f32>,
}

impl OverlayView for TauriOverlay {
    fn show(&self, theme: &OverlayTheme) {
        // Cold start: showing before the page has loaded loses the theme event
        // and the first fullscreen request.
        if !self.ready.wait(std::time::Duration::from_secs(2)) {
            log::info!("overlay page not ready after 2 s; showing anyway");
        }
        let (app, theme) = (self.app.clone(), theme.clone());
        let _ = self.app.run_on_main_thread(move || {
            let Some(w) = app.get_webview_window(WINDOW) else {
                return;
            };
            let _ = w.emit(EVENT_THEME, &theme);
            let _ = w.emit(EVENT_SESSION_START, ());
            let _ = w.show();
            let _ = w.set_fullscreen(true);
            let _ = w.set_focus();
        });
    }

    fn hide(&self) {
        let app = self.app.clone();
        let _ = self.app.run_on_main_thread(move || {
            let Some(w) = app.get_webview_window(WINDOW) else {
                return;
            };
            // Stops the page loop (a no-op after a played closing animation).
            let _ = w.emit(EVENT_CLOSING, Closing { duration_ms: 0 });
            // Unfullscreen before hiding (F6).
            let _ = w.set_fullscreen(false);
            let _ = w.hide();
        });
    }

    fn closing(&self, duration_ms: u32) {
        let _ = self
            .app
            .emit_to(WINDOW, EVENT_CLOSING, Closing { duration_ms });
    }

    fn frame(&self, f: &AudioFrame) {
        let _ = self.app.emit_to(
            WINDOW,
            EVENT_AUDIO_FRAME,
            FramePayload {
                level: f.level,
                bands: f.bands.to_vec(),
            },
        );
    }

    fn error(&self, code: ErrorCode) {
        let _ = self.app.emit_to(
            WINDOW,
            EVENT_ERROR,
            OverlayError {
                code,
                message: code.message(None),
            },
        );
    }
}

impl Recording for Session {
    fn stop(self: Box<Self>) -> Result<RecordingResult, AudioError> {
        Session::stop(*self)
    }
    fn cancel(self: Box<Self>) {
        Session::cancel(*self)
    }
}

pub struct MicInput {
    pub dir: PathBuf,
}

impl AudioInput for MicInput {
    fn start(
        &self,
        device: &str,
        max_duration_s: u32,
        events: Sender<RecorderEvent>,
    ) -> Result<Box<dyn Recording>, AudioError> {
        recorder::start(
            Box::new(CpalSource),
            device,
            &self.dir,
            max_duration_s,
            events,
        )
        .map(|s| Box::new(s) as Box<dyn Recording>)
    }
}

pub struct DeepgramTranscriber {
    pub client: DeepgramClient,
}

impl Transcriber for DeepgramTranscriber {
    fn prewarm(&self) {
        tauri::async_runtime::block_on(self.client.prewarm());
    }

    fn transcribe(
        &self,
        key: &ApiKey,
        wav: Vec<u8>,
        language: &str,
        vocabulary: &str,
    ) -> Result<String, TxError> {
        tauri::async_runtime::block_on(self.client.transcribe(
            key.expose(),
            wav,
            language,
            vocabulary,
        ))
    }
}

impl Output for Deliverer {
    fn active_window(&self) -> Option<String> {
        Deliverer::active_window(self)
    }
    fn restore_focus_later(&self, recorded: Option<String>) {
        Deliverer::restore_focus_later(self, recorded)
    }
    fn deliver(
        &self,
        text: &str,
        recorded: Option<&str>,
        auto_insert: bool,
        delay_ms: u32,
    ) -> Result<Outcome, ErrorCode> {
        Deliverer::deliver(self, text, recorded, auto_insert, delay_ms)
    }
    fn notify(&self, message: &str) {
        Deliverer::notify(self, message)
    }
}
