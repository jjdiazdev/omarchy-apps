//! Background runtime: the only module that starts Tauri (ADR-0001).
//!
//! Creates the hidden, pre-warmed `dictation` window, the controller with the
//! real adapters, the IPC server on `$XDG_RUNTIME_DIR/vozclip.sock`,
//! the log file, and sweeps leftover recordings.

mod adapters;
mod logger;

use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::Manager;

use crate::controller::{Controller, Deps};
use crate::delivery::Deliverer;
use crate::ipc::protocol::{Request, Response};
use crate::ipc::server::{ServeError, ServerHandle, serve};
use crate::platform::{Runner, SystemRunner, hyprland};
use crate::secrets::KeyringStore;
use crate::storage::Paths;
use crate::transcription::deepgram::DeepgramClient;

/// Keeps the socket alive for the life of the app.
struct ServerSlot(Mutex<Option<ServerHandle>>);

#[tauri::command]
fn overlay_stop(ctrl: tauri::State<'_, Arc<Controller>>) {
    ctrl.handle(Request::Stop);
}

#[tauri::command]
fn overlay_ready(ready: tauri::State<'_, Arc<adapters::PageReady>>) {
    ready.set();
}

#[tauri::command]
fn overlay_cancel(ctrl: tauri::State<'_, Arc<Controller>>) {
    ctrl.handle(Request::Cancel);
}

pub fn run() -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error: {e}");
            return ExitCode::from(crate::cli::exit::FAILED);
        }
    };
    if std::os::unix::net::UnixStream::connect(paths.socket_file()).is_ok() {
        eprintln!("VozClip is already running.");
        return ExitCode::from(crate::cli::exit::FAILED);
    }
    logger::init(&paths.logs_dir());
    let swept = crate::audio::recorder::sweep(&paths.recordings_dir());
    log::info!(
        "daemon starting (v{}), swept {swept} recordings",
        env!("CARGO_PKG_VERSION")
    );

    let runner: Arc<dyn Runner> = Arc::new(SystemRunner);
    if hyprland::is_hyprland() {
        let ok = hyprland::eval(runner.as_ref(), hyprland::WINDOW_RULE_LUA);
        log::info!("hyprland window rule applied ok={ok}");
    }
    let client = match DeepgramClient::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {}", e.message());
            return ExitCode::from(crate::cli::exit::FAILED);
        }
    };

    let setup_paths = paths.clone();
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            overlay_stop,
            overlay_cancel,
            overlay_ready
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let ready = Arc::new(adapters::PageReady::default());
            app.manage(ready.clone());
            let ctrl = Controller::new(Deps {
                overlay: Arc::new(adapters::TauriOverlay {
                    app: handle.clone(),
                    ready,
                }),
                audio: Arc::new(adapters::MicInput {
                    dir: setup_paths.recordings_dir(),
                }),
                transcriber: Arc::new(adapters::DeepgramTranscriber { client }),
                output: Arc::new(Deliverer::new(runner.clone())),
                keys: Arc::new(KeyringStore::default()),
                paths: setup_paths.clone(),
                theme: Arc::new(crate::overlay::theme::load),
            });
            app.manage(ctrl.clone());
            let quit_handle = handle.clone();
            let handler = Arc::new(move |req: Request| -> Response {
                let r = ctrl.handle(req);
                if req == Request::Quit {
                    let h = quit_handle.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(100));
                        log::info!("daemon quitting");
                        h.exit(0);
                    });
                }
                r
            });
            let server = serve(&setup_paths.socket_file(), handler).map_err(|e| match e {
                ServeError::AlreadyRunning => "VozClip is already running.".to_string(),
                other => other.to_string(),
            })?;
            app.manage(ServerSlot(Mutex::new(Some(server))));
            log::info!("daemon ready");
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match app {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: could not start the interface: {e}");
            return ExitCode::from(crate::cli::exit::FAILED);
        }
    };
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(slot) = handle.try_state::<ServerSlot>()
            && let Ok(mut s) = slot.0.lock()
        {
            s.take();
        }
    });
    ExitCode::from(crate::cli::exit::OK)
}
