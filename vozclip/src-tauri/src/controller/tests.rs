use super::*;
use crate::audio::wav::write_file;
use crate::overlay::theme::brand;
use crate::secrets::MemoryStore;
use std::time::Duration;

#[derive(Default)]
struct Log(Mutex<Vec<String>>);
impl Log {
    fn push(&self, s: impl Into<String>) {
        self.0.lock().unwrap().push(s.into());
    }
    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
    fn has(&self, prefix: &str) -> bool {
        self.all().iter().any(|l| l.starts_with(prefix))
    }
}

struct FakeOverlay(Arc<Log>);
impl OverlayView for FakeOverlay {
    fn show(&self, _: &OverlayTheme) {
        self.0.push("show");
    }
    fn hide(&self) {
        self.0.push("hide");
    }
    fn closing(&self, ms: u32) {
        self.0.push(format!("closing {ms}"));
    }
    fn frame(&self, _: &AudioFrame) {}
    fn error(&self, c: ErrorCode) {
        self.0.push(format!("overlay-error {c}"));
    }
}

struct FakeRecording {
    path: PathBuf,
    no_speech: bool,
    log: Arc<Log>,
}
impl Recording for FakeRecording {
    fn stop(self: Box<Self>) -> Result<RecordingResult, AudioError> {
        self.log.push("rec-stop");
        Ok(RecordingResult {
            path: self.path.clone(),
            duration_ms: 1500,
            no_speech: self.no_speech,
            interrupted: None,
        })
    }
    fn cancel(self: Box<Self>) {
        self.log.push("rec-cancel");
        let _ = std::fs::remove_file(&self.path);
    }
}

struct FakeAudio {
    dir: PathBuf,
    fail: Option<AudioError>,
    no_speech: bool,
    interrupt: Option<AudioError>,
    log: Arc<Log>,
}
impl AudioInput for FakeAudio {
    fn start(
        &self,
        _: &str,
        _: u32,
        ev: Sender<RecorderEvent>,
    ) -> Result<Box<dyn Recording>, AudioError> {
        if let Some(e) = &self.fail {
            return Err(e.clone());
        }
        let path = self.dir.join(format!("{}.wav", uuid::Uuid::new_v4()));
        write_file(&path, &[1, 2, 3]).unwrap();
        self.log.push("rec-start");
        if let Some(e) = self.interrupt.clone() {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(30));
                let _ = ev.send(RecorderEvent::Interrupted(e));
            });
        }
        Ok(Box::new(FakeRecording {
            path,
            no_speech: self.no_speech,
            log: self.log.clone(),
        }))
    }
}

struct FakeTx {
    result: Result<String, TxError>,
    delay: Duration,
}
impl Transcriber for FakeTx {
    fn prewarm(&self) {}
    fn transcribe(&self, _: &ApiKey, _: Vec<u8>, _: &str, _: &str) -> Result<String, TxError> {
        std::thread::sleep(self.delay);
        self.result.clone()
    }
}

struct FakeOutput(Arc<Log>);
impl Output for FakeOutput {
    fn active_window(&self) -> Option<String> {
        Some("0xaa".into())
    }
    fn restore_focus_later(&self, _: Option<String>) {}
    fn deliver(
        &self,
        text: &str,
        rec: Option<&str>,
        _: bool,
        _: u32,
    ) -> Result<Outcome, ErrorCode> {
        self.0
            .push(format!("deliver {text} -> {}", rec.unwrap_or("-")));
        Ok(Outcome::Typed)
    }
    fn notify(&self, m: &str) {
        self.0.push(format!("notify {m}"));
    }
}

struct Setup {
    _t: tempfile::TempDir,
    log: Arc<Log>,
    ctrl: Arc<Controller>,
    paths: Paths,
    rec_dir: PathBuf,
}

fn setup_with_keys(
    keys: Arc<MemoryStore>,
    tx: Result<String, TxError>,
    delay_ms: u64,
    audio_fail: Option<AudioError>,
    no_speech: bool,
    interrupt: Option<AudioError>,
    with_key: bool,
) -> Setup {
    let t = tempfile::tempdir().unwrap();
    let paths = Paths::under(t.path());
    let rec_dir = t.path().join("rec");
    std::fs::create_dir_all(&rec_dir).unwrap();
    let log = Arc::new(Log::default());
    set_tail(&paths, TEST_TAIL_MS);
    if with_key {
        keys.set(&ApiKey::new("dg-0123456789").unwrap()).unwrap();
    }
    let ctrl = Controller::new(Deps {
        overlay: Arc::new(FakeOverlay(log.clone())),
        audio: Arc::new(FakeAudio {
            dir: rec_dir.clone(),
            fail: audio_fail,
            no_speech,
            interrupt,
            log: log.clone(),
        }),
        transcriber: Arc::new(FakeTx {
            result: tx,
            delay: Duration::from_millis(delay_ms),
        }),
        output: Arc::new(FakeOutput(log.clone())),
        keys,
        paths: paths.clone(),
        theme: Arc::new(brand),
    });
    Setup {
        _t: t,
        log,
        ctrl,
        paths,
        rec_dir,
    }
}

/// Short stop tail so the tests stay fast but exercise the tail path.
const TEST_TAIL_MS: u32 = 40;

fn set_tail(paths: &Paths, ms: u32) {
    let mut st = settings::load(paths);
    st.stop_tail_ms = ms;
    settings::save(paths, &st).unwrap();
}

fn ok(text: &str) -> Result<String, TxError> {
    Ok(text.to_string())
}

fn wait_idle(c: &Controller) {
    for _ in 0..200 {
        if c.state() == DaemonState::Idle {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("controller never returned to idle: {:?}", c.state());
}

fn wavs_left(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).unwrap().count()
}

#[test]
fn start_stop_delivers_prepared_text_and_records_history() {
    let s = setup(ok("Run git status."), 0, None, false, None, true);
    assert!(s.ctrl.handle(Request::Start).ok);
    assert_eq!(s.ctrl.state(), DaemonState::Recording);
    assert!(s.ctrl.handle(Request::Stop).ok);
    wait_idle(&s.ctrl);
    let log = s.log.all();
    assert_eq!(log[0], "show");
    assert!(log.contains(&"hide".to_string()));
    assert!(s.log.has("deliver run git status -> 0xaa"));
    let h = history::load(&s.paths);
    assert_eq!((h.len(), h[0].text.as_str()), (1, "run git status"));
    assert_eq!(wavs_left(&s.rec_dir), 0);
}

#[test]
fn start_is_ignored_while_recording_and_busy_while_transcribing() {
    let s = setup(ok("hello"), 300, None, false, None, true);
    s.ctrl.handle(Request::Start);
    assert!(s.ctrl.handle(Request::Start).ok);
    s.ctrl.handle(Request::Stop);
    std::thread::sleep(Duration::from_millis(50));
    let r = s.ctrl.handle(Request::Start);
    assert_eq!((r.ok, r.code), (false, Some(ErrorCode::Busy)));
    wait_idle(&s.ctrl);
}

#[test]
fn stop_and_cancel_when_idle_do_nothing() {
    let s = setup(ok("x"), 0, None, false, None, true);
    assert!(s.ctrl.handle(Request::Stop).ok);
    assert!(s.ctrl.handle(Request::Cancel).ok);
    assert!(s.log.all().is_empty());
}

#[test]
fn cancel_while_recording_discards() {
    let s = setup(ok("x"), 0, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Cancel);
    assert_eq!(s.ctrl.state(), DaemonState::Idle);
    assert!(s.log.has("rec-cancel") && s.log.has("hide"));
    assert!(!s.log.has("deliver"));
    assert_eq!(wavs_left(&s.rec_dir), 0);
}

#[test]
fn cancel_while_transcribing_drops_the_result() {
    let s = setup(ok("hello"), 200, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(s.ctrl.state(), DaemonState::Transcribing);
    s.ctrl.handle(Request::Cancel);
    assert_eq!(s.ctrl.state(), DaemonState::Idle);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!s.log.has("deliver"));
    assert_eq!(wavs_left(&s.rec_dir), 0);
}

#[test]
fn missing_key_fails_fast_without_showing_the_overlay() {
    let s = setup(ok("hello"), 0, None, false, None, false);
    let r = s.ctrl.handle(Request::Start);
    assert_eq!((r.ok, r.code), (false, Some(ErrorCode::MissingKey)));
    assert_eq!(s.ctrl.state(), DaemonState::Idle);
    assert!(s.log.has("notify Set up your Deepgram API key"));
    assert!(!s.log.has("show") && !s.log.has("rec-start"));
    assert_eq!(wavs_left(&s.rec_dir), 0);
}

#[test]
fn no_speech_and_empty_transcript_notify() {
    for (no_speech, text) in [(true, "hello"), (false, "   ")] {
        let s = setup(ok(text), 0, None, no_speech, None, true);
        s.ctrl.handle(Request::Start);
        s.ctrl.handle(Request::Stop);
        wait_idle(&s.ctrl);
        assert!(s.log.has("notify No speech detected"));
        assert!(!s.log.has("deliver"));
    }
}

#[test]
fn transcription_errors_notify_the_message() {
    let err = TxError {
        code: ErrorCode::RateLimited,
        status: Some(429),
        retry_after_s: Some(5),
    };
    let s = setup(Err(err), 0, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    wait_idle(&s.ctrl);
    assert!(
        s.log
            .has("notify Deepgram is rate limiting requests. Try again in 5 s.")
    );
}

#[test]
fn audio_start_failure_returns_the_code_and_hides() {
    let s = setup(ok("x"), 0, Some(AudioError::NoDevice), false, None, true);
    let r = s.ctrl.handle(Request::Start);
    assert_eq!((r.ok, r.code), (false, Some(ErrorCode::NoDevice)));
    assert_eq!(s.ctrl.state(), DaemonState::Idle);
    assert!(s.log.has("hide") && s.log.has("notify No microphone available"));
}

#[test]
fn max_duration_stops_and_delivers() {
    let s = setup(
        ok("long"),
        0,
        None,
        false,
        Some(AudioError::MaxDuration),
        true,
    );
    s.ctrl.handle(Request::Start);
    std::thread::sleep(Duration::from_millis(100));
    wait_idle(&s.ctrl);
    assert!(s.log.has("deliver long"));
}

#[test]
fn device_lost_cancels_with_overlay_error() {
    let s = setup(ok("x"), 0, None, false, Some(AudioError::DeviceLost), true);
    s.ctrl.handle(Request::Start);
    std::thread::sleep(Duration::from_millis(100));
    wait_idle(&s.ctrl);
    assert!(s.log.has("overlay-error E_DEVICE_LOST") && s.log.has("rec-cancel"));
    assert!(!s.log.has("deliver"));
}

#[test]
fn toggle_and_status() {
    let s = setup(ok("hello"), 0, None, false, None, true);
    s.ctrl.handle(Request::Toggle);
    assert_eq!(s.ctrl.state(), DaemonState::Recording);
    let st = s.ctrl.handle(Request::Status);
    assert_eq!(
        (st.state, st.has_key),
        (Some(DaemonState::Recording), Some(true))
    );
    s.ctrl.handle(Request::Toggle);
    wait_idle(&s.ctrl);
    assert!(s.log.has("deliver hello"));
}

fn setup(
    tx: Result<String, TxError>,
    delay_ms: u64,
    audio_fail: Option<AudioError>,
    no_speech: bool,
    interrupt: Option<AudioError>,
    with_key: bool,
) -> Setup {
    setup_with_keys(
        Arc::new(MemoryStore::default()),
        tx,
        delay_ms,
        audio_fail,
        no_speech,
        interrupt,
        with_key,
    )
}

#[test]
fn unreadable_keyring_is_not_reported_as_missing_key() {
    let keys = Arc::new(MemoryStore::with_unloaded(&["Default_keyring.keyring"]));
    let s = setup_with_keys(keys, ok("x"), 0, None, false, None, false);
    let r = s.ctrl.handle(Request::Start);
    assert_eq!((r.ok, r.code), (false, Some(ErrorCode::KeyringUnreadable)));
    assert!(s.log.has("notify Could not read the system keyring"));
    assert!(!s.log.has("notify Set up your Deepgram API key") && !s.log.has("show"));
}

#[test]
fn stop_keeps_recording_during_the_tail_then_hides_and_transcribes() {
    let s = setup(ok("hello"), 0, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    assert_eq!(s.ctrl.state(), DaemonState::Transcribing);
    // Inside the tail: closing animation, recorder still capturing.
    assert!(s.log.has(&format!("closing {TEST_TAIL_MS}")));
    assert!(!s.log.has("rec-stop") && !s.log.has("hide"));
    wait_idle(&s.ctrl);
    let log = s.log.all();
    let at = |e: &str| log.iter().position(|l| l.starts_with(e)).unwrap();
    assert!(at("closing") < at("hide") && at("hide") < at("rec-stop"));
    assert!(at("rec-stop") < at("deliver hello"));
}

#[test]
fn zero_tail_hides_at_once_without_closing_animation() {
    let s = setup(ok("hello"), 0, None, false, None, true);
    set_tail(&s.paths, 0);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    assert!(s.log.has("hide"));
    wait_idle(&s.ctrl);
    assert!(!s.log.has("closing") && s.log.has("deliver hello"));
}

#[test]
fn cancel_during_the_tail_discards_the_recording() {
    let s = setup(ok("hello"), 0, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    s.ctrl.handle(Request::Cancel);
    assert_eq!(s.ctrl.state(), DaemonState::Idle);
    assert!(s.log.has("hide") && s.log.has("rec-cancel"));
    std::thread::sleep(Duration::from_millis(u64::from(TEST_TAIL_MS) + 60));
    assert!(!s.log.has("rec-stop") && !s.log.has("deliver"));
    assert_eq!(s.log.all().iter().filter(|l| *l == "hide").count(), 1);
    assert_eq!(wavs_left(&s.rec_dir), 0);
}

#[test]
fn cancel_and_restart_during_the_tail_does_not_touch_the_new_session() {
    let s = setup(ok("hello"), 0, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    s.ctrl.handle(Request::Cancel);
    s.ctrl.handle(Request::Start);
    std::thread::sleep(Duration::from_millis(u64::from(TEST_TAIL_MS) + 60));
    assert_eq!(s.ctrl.state(), DaemonState::Recording);
    assert_eq!(s.log.all().iter().filter(|l| *l == "hide").count(), 1);
    s.ctrl.handle(Request::Cancel);
}

#[test]
fn second_stop_during_the_tail_is_ignored() {
    let s = setup(ok("hello"), 0, None, false, None, true);
    s.ctrl.handle(Request::Start);
    s.ctrl.handle(Request::Stop);
    assert!(s.ctrl.handle(Request::Stop).ok);
    wait_idle(&s.ctrl);
    let log = s.log.all();
    assert_eq!(log.iter().filter(|l| l.starts_with("closing")).count(), 1);
    assert_eq!(log.iter().filter(|l| *l == "rec-stop").count(), 1);
}
