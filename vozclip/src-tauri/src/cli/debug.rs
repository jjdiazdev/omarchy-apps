//! `vozclip debug …` — developer commands, only with `--features dev`.

use std::process::ExitCode;
use std::time::Instant;

use super::Outcome;
use super::args::DebugCommand;
use crate::secrets::{ApiKey, KeyringStore, SecretStore};
use crate::storage::{Paths, settings};
use crate::transcription::deepgram::DeepgramClient;

/// Key from `DEEPGRAM_API_KEY` (dev convenience) or from the Secret Service.
fn key() -> Option<ApiKey> {
    std::env::var("DEEPGRAM_API_KEY")
        .ok()
        .and_then(|k| ApiKey::new(&k).ok())
        .or_else(|| KeyringStore::default().get().ok().flatten())
}

pub fn run(cmd: DebugCommand) -> ExitCode {
    let DebugCommand::Transcribe { wav } = cmd;
    let outcome = (|| {
        let paths = Paths::from_env().map_err(|e| e.to_string())?;
        let s = settings::load(&paths);
        let bytes = std::fs::read(&wav).map_err(|e| format!("{}: {e}", wav.display()))?;
        let key = key().ok_or("No API key (neither DEEPGRAM_API_KEY nor the keyring).")?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let client = DeepgramClient::new().map_err(|e| e.to_string())?;
        let t = Instant::now();
        let text = rt
            .block_on(client.transcribe(key.expose(), bytes, &s.language, &s.vocabulary))
            .map_err(|e| e.message())?;
        Ok::<String, String>(format!(
            "{text}\n[{} ms, idioma {}]",
            t.elapsed().as_millis(),
            s.language
        ))
    })();
    match outcome {
        Ok(m) => Outcome::ok(m),
        Err(e) => Outcome::fail(e),
    }
    .print()
}
