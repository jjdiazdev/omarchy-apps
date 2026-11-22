//! Overlay theme and the event names shared with the overlay page
//! (`docs/api/ipc.md` §2). The page never receives the key, WAV paths or
//! transcripts.

pub mod theme;

pub const EVENT_THEME: &str = "vozclip://overlay-theme";
pub const EVENT_SESSION_START: &str = "vozclip://session-start";
pub const EVENT_AUDIO_FRAME: &str = "vozclip://audio-frame";
pub const EVENT_ERROR: &str = "vozclip://overlay-error";
pub const EVENT_CLOSING: &str = "vozclip://closing";

/// Payload of `vozclip://overlay-error`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct OverlayError {
    pub code: crate::errors::ErrorCode,
    pub message: String,
}

/// Payload of `vozclip://closing`: animate the close over `duration_ms`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Closing {
    pub duration_ms: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_payload_matches_the_contract() {
        let v = serde_json::to_value(Closing { duration_ms: 300 }).unwrap();
        assert_eq!(v, serde_json::json!({ "durationMs": 300 }));
    }
}
